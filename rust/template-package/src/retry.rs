//! Exponential backoff with jitter for any fallible async operation.
//!
//! Needs the `retry` feature (on by default) and a Tokio runtime.

use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many times to try, and how long to wait in between.
#[derive(Debug, Clone, PartialEq)]
pub struct RetryPolicy {
    /// Total attempts including the first one. `1` means no retries.
    pub max_attempts: u32,
    /// Delay before the first retry.
    pub initial_backoff: Duration,
    /// Upper bound for any single delay.
    pub max_backoff: Duration,
    /// Growth factor between delays.
    pub multiplier: f64,
}

impl Default for RetryPolicy {
    /// 5 attempts, 200 ms doubling up to 10 s.
    fn default() -> Self {
        Self {
            max_attempts: 5,
            initial_backoff: Duration::from_millis(200),
            max_backoff: Duration::from_secs(10),
            multiplier: 2.0,
        }
    }
}

impl RetryPolicy {
    /// The default policy with `max_attempts` (at least 1) and `initial_backoff`.
    pub fn new(max_attempts: u32, initial_backoff: Duration) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            initial_backoff,
            ..Self::default()
        }
    }

    /// Delay before retry number `attempt` (1-based): grows by `multiplier`,
    /// capped at `max_backoff`, then reduced by up to 20% jitter so clients
    /// that failed together don't retry together.
    pub fn backoff(&self, attempt: u32) -> Duration {
        let exp = self
            .multiplier
            .powi(attempt.saturating_sub(1).min(i32::MAX as u32) as i32);
        let base = self.initial_backoff.as_secs_f64() * exp;
        let capped = base.min(self.max_backoff.as_secs_f64());
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let jitter = 1.0 - 0.2 * f64::from(nanos % 1000) / 1000.0;
        Duration::from_secs_f64(capped * jitter)
    }
}

/// Runs `op` until it succeeds, `is_retryable` returns false, or attempts
/// run out, and returns the last result. `op` gets the 1-based attempt number.
///
/// ```
/// use std::time::Duration;
/// use template_package::{RetryPolicy, retry_if};
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() {
/// #[derive(Debug, PartialEq)]
/// enum FetchError { Unavailable, NotFound }
///
/// let policy = RetryPolicy::new(3, Duration::from_millis(1));
/// let result: Result<&str, FetchError> = retry_if(
///     &policy,
///     |e| *e == FetchError::Unavailable,
///     |attempt| async move { if attempt < 2 { Err(FetchError::Unavailable) } else { Ok("item") } },
/// )
/// .await;
/// assert_eq!(result, Ok("item"));
/// # }
/// ```
pub async fn retry_if<T, E, F, Fut, P>(
    policy: &RetryPolicy,
    mut is_retryable: P,
    mut op: F,
) -> Result<T, E>
where
    F: FnMut(u32) -> Fut,
    Fut: Future<Output = Result<T, E>>,
    P: FnMut(&E) -> bool,
{
    let mut attempt = 1;
    loop {
        match op(attempt).await {
            Ok(value) => return Ok(value),
            Err(e) if attempt < policy.max_attempts && is_retryable(&e) => {
                tokio::time::sleep(policy.backoff(attempt)).await;
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

/// [`retry_if`] that treats every error as retryable.
pub async fn retry<T, E, F, Fut>(policy: &RetryPolicy, op: F) -> Result<T, E>
where
    F: FnMut(u32) -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    retry_if(policy, |_| true, op).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn policy(max_attempts: u32) -> RetryPolicy {
        RetryPolicy {
            max_attempts,
            initial_backoff: Duration::from_millis(100),
            max_backoff: Duration::from_secs(1),
            multiplier: 2.0,
        }
    }

    // `start_paused` makes Tokio skip the sleeps, so these tests take no time.
    #[tokio::test(start_paused = true)]
    async fn succeeds_after_transient_failures() {
        let calls = AtomicU32::new(0);
        let out: Result<u32, &str> = retry(&policy(5), |n| {
            calls.fetch_add(1, Ordering::SeqCst);
            async move { if n < 3 { Err("transient") } else { Ok(n) } }
        })
        .await;
        assert_eq!(out, Ok(3));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn returns_the_last_error_when_exhausted() {
        let calls = AtomicU32::new(0);
        let out: Result<(), String> = retry(&policy(3), |n| {
            calls.fetch_add(1, Ordering::SeqCst);
            async move { Err(format!("fail {n}")) }
        })
        .await;
        assert_eq!(out, Err("fail 3".to_string()));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_at_once_on_a_non_retryable_error() {
        let calls = AtomicU32::new(0);
        let out: Result<(), &str> = retry_if(
            &policy(5),
            |e| *e != "fatal",
            |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                async { Err("fatal") }
            },
        )
        .await;
        assert_eq!(out, Err("fatal"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn backoff_grows_and_caps() {
        let p = policy(10);
        assert!(p.backoff(1) <= Duration::from_millis(100));
        assert!(p.backoff(1) >= Duration::from_millis(80));
        assert!(p.backoff(2) >= Duration::from_millis(160));
        assert!(p.backoff(20) <= Duration::from_secs(1));
        assert!(p.backoff(u32::MAX) <= Duration::from_secs(1));
    }

    #[test]
    fn new_allows_at_least_one_attempt() {
        assert_eq!(RetryPolicy::new(0, Duration::ZERO).max_attempts, 1);
    }
}
