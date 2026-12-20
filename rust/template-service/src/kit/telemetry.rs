//! Logs and metrics.
//!
//! - Logs: `tracing` with `RUST_LOG` filtering, JSON (`LOG_FORMAT=json`) or
//!   human-readable output.
//! - Metrics: a global Prometheus recorder. Anything recorded with the
//!   `metrics` macros (`counter!`, `histogram!`, `gauge!`) shows up on
//!   `/metrics`, labelled with `service="<name>"`.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{fmt, EnvFilter};

use crate::kit::config::{KitConfig, LogFormat};
use crate::kit::error::Error;

/// Histogram buckets (seconds) for request and handler latencies.
const LATENCY_BUCKETS: &[f64] = &[
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

static PROMETHEUS: OnceLock<PrometheusHandle> = OnceLock::new();
static INSTALL: Mutex<()> = Mutex::new(());

/// Handle to the installed telemetry. Pass it to
/// [`HttpServer::new`](crate::kit::http::HttpServer::new) so `/metrics` can render.
#[derive(Clone, Default)]
pub struct Telemetry {
    prometheus: Option<PrometheusHandle>,
}

impl Telemetry {
    /// Telemetry with no metrics recorder (`/metrics` answers 404). For tests.
    pub fn disabled() -> Self {
        Self::default()
    }

    pub fn prometheus(&self) -> Option<&PrometheusHandle> {
        self.prometheus.as_ref()
    }

    /// Current metrics in the Prometheus text format.
    pub fn render_metrics(&self) -> Option<String> {
        self.prometheus.as_ref().map(|h| h.render())
    }
}

/// Installs the global log subscriber and, if enabled, the Prometheus
/// recorder. Safe to call more than once (later calls reuse what the first
/// installed), so tests can call it freely.
pub fn init(kit: &KitConfig) -> Result<Telemetry, Error> {
    init_logging(kit);

    if !kit.telemetry.metrics_enabled {
        return Ok(Telemetry::default());
    }

    let _guard = INSTALL.lock().unwrap_or_else(|e| e.into_inner());
    let handle = match PROMETHEUS.get() {
        Some(h) => h.clone(),
        None => {
            let handle = PrometheusBuilder::new()
                .add_global_label("service", kit.service.name)
                .set_buckets_for_metric(Matcher::Suffix("_seconds".into()), LATENCY_BUCKETS)
                .map_err(|e| Error::Telemetry(e.to_string()))?
                .install_recorder()
                .map_err(|e| Error::Telemetry(e.to_string()))?;
            let handle = PROMETHEUS.get_or_init(|| handle).clone();
            spawn_upkeep(handle.clone());
            describe_metrics();
            metrics::gauge!("service_info", "version" => kit.service.version).set(1.0);
            handle
        }
    };

    Ok(Telemetry {
        prometheus: Some(handle),
    })
}

fn init_logging(kit: &KitConfig) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&kit.telemetry.default_log_filter));
    let registry = tracing_subscriber::registry().with(filter);
    // try_init: a second call (tests, or a service that set up its own
    // subscriber) is not an error.
    let _ = match kit.telemetry.log_format {
        LogFormat::Json => registry
            .with(
                fmt::layer()
                    .json()
                    .flatten_event(true)
                    .with_current_span(true)
                    .with_span_list(false),
            )
            .try_init(),
        LogFormat::Pretty => registry.with(fmt::layer().with_target(true)).try_init(),
    };
}

/// Histograms are drained by upkeep; without it memory grows over time.
fn spawn_upkeep(handle: PrometheusHandle) {
    if let Ok(rt) = tokio::runtime::Handle::try_current() {
        rt.spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(5));
            loop {
                every.tick().await;
                handle.run_upkeep();
            }
        });
    }
}

fn describe_metrics() {
    use metrics::{describe_counter, describe_gauge, describe_histogram, Unit};
    describe_gauge!(
        "service_info",
        "Always 1; the version label carries the build version"
    );
    describe_counter!(
        "http_requests_total",
        "HTTP requests by method, route and status"
    );
    describe_histogram!(
        "http_request_duration_seconds",
        Unit::Seconds,
        "HTTP request latency by method, route and status"
    );
    describe_gauge!(
        "readiness_check_up",
        "1 if the named readiness check passed on the last /ready call"
    );
    describe_counter!(
        "worker_tick_failures_total",
        "Background worker ticks that returned an error"
    );
}
