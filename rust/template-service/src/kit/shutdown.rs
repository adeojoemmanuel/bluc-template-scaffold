//! Graceful shutdown.
//!
//! [`Shutdown`] is one cancellation token plus a task tracker, cloned into
//! everything that needs to stop: the HTTP server, background workers, Kafka
//! consumers. On SIGTERM or Ctrl-C the token is cancelled; `/ready` starts
//! answering 503, the server drains, workers finish their current unit of work
//! and return, and `main` waits for them (bounded by a timeout) before exiting.

use std::future::Future;
use std::time::Duration;

use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

#[derive(Clone, Default)]
pub struct Shutdown {
    token: CancellationToken,
    tracker: TaskTracker,
}

impl Shutdown {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels the token on SIGINT (Ctrl-C) or SIGTERM (what Kubernetes sends).
    pub fn listen_for_signals(&self) {
        let token = self.token.clone();
        tokio::spawn(async move {
            tokio::select! {
                signal = wait_for_signal() => {
                    tracing::info!(signal, "shutdown signal received");
                    token.cancel();
                }
                _ = token.cancelled() => {}
            }
        });
    }

    /// Starts shutdown programmatically (e.g. a fatal worker error).
    pub fn trigger(&self) {
        self.token.cancel();
    }

    pub fn is_triggered(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Resolves once shutdown has started.
    pub async fn cancelled(&self) {
        self.token.cancelled().await
    }

    /// The token itself, for code that takes a `CancellationToken`.
    pub fn token(&self) -> CancellationToken {
        self.token.clone()
    }

    /// Spawns a tracked task. [`wait_for_tasks`](Self::wait_for_tasks) waits
    /// for it. The task should watch [`cancelled`](Self::cancelled) and return
    /// when shutdown starts.
    pub fn spawn<F>(&self, name: &'static str, task: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.tracker.spawn(async move {
            task.await;
            tracing::debug!(task = name, "task finished");
        });
    }

    /// Spawns a tracked task that calls `tick` every `period` until shutdown.
    /// A tick in progress finishes before the task stops. Errors are logged and
    /// the loop goes on, so each tick must be safe to retry.
    pub fn spawn_periodic<F, Fut, E>(&self, name: &'static str, period: Duration, mut tick: F)
    where
        F: FnMut() -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), E>> + Send,
        E: std::fmt::Display,
    {
        let token = self.token.clone();
        self.spawn(name, async move {
            let mut interval = tokio::time::interval(period);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            tracing::info!(worker = name, ?period, "worker started");
            loop {
                tokio::select! {
                    _ = token.cancelled() => break,
                    _ = interval.tick() => {
                        if let Err(e) = tick().await {
                            metrics::counter!("worker_tick_failures_total", "worker" => name).increment(1);
                            tracing::error!(worker = name, error = %e, "tick failed");
                        }
                    }
                }
            }
            tracing::info!(worker = name, "worker stopped");
        });
    }

    /// Closes the tracker and waits for every tracked task, up to `timeout`.
    /// Returns false if some tasks were still running when it gave up.
    pub async fn wait_for_tasks(&self, timeout: Duration) -> bool {
        self.tracker.close();
        if self.tracker.is_empty() {
            return true;
        }
        tracing::info!(
            tasks = self.tracker.len(),
            ?timeout,
            "waiting for background tasks"
        );
        match tokio::time::timeout(timeout, self.tracker.wait()).await {
            Ok(()) => true,
            Err(_) => {
                tracing::warn!(
                    tasks = self.tracker.len(),
                    "background tasks still running after shutdown timeout"
                );
                false
            }
        }
    }
}

async fn wait_for_signal() -> &'static str {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
        "SIGINT"
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
        "SIGTERM"
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<&'static str>();

    tokio::select! {
        s = ctrl_c => s,
        s = terminate => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    #[tokio::test]
    async fn periodic_worker_stops_on_trigger() {
        let shutdown = Shutdown::new();
        let ticks = Arc::new(AtomicU32::new(0));
        let t = ticks.clone();
        shutdown.spawn_periodic("test", Duration::from_millis(5), move || {
            let t = t.clone();
            async move {
                t.fetch_add(1, Ordering::SeqCst);
                Ok::<_, String>(())
            }
        });
        tokio::time::sleep(Duration::from_millis(30)).await;
        shutdown.trigger();
        assert!(shutdown.wait_for_tasks(Duration::from_secs(1)).await);
        assert!(ticks.load(Ordering::SeqCst) >= 1);
    }

    #[tokio::test]
    async fn wait_times_out_on_stuck_task() {
        let shutdown = Shutdown::new();
        shutdown.spawn("stuck", std::future::pending());
        shutdown.trigger();
        assert!(!shutdown.wait_for_tasks(Duration::from_millis(20)).await);
    }
}
