//! The axum HTTP server every service runs.
//!
//! [`HttpServer`] merges the service's routes with the operational endpoints
//! and wraps everything in the standard middleware:
//!
//! | Route      | Purpose |
//! |------------|---------|
//! | `/health`  | Liveness: the process is up (a service may replace it with [`HttpServer::health_route`]) |
//! | `/livez`   | Liveness, always the built-in one: use this for Kubernetes liveness probes |
//! | `/ready`, `/readyz` | Readiness: every registered [`ReadinessCheck`] passes and shutdown has not started |
//! | `/metrics` | Prometheus metrics |
//!
//! Middleware (outermost first): panic catcher and `x-request-id` (generated
//! if absent, echoed back) on everything; then, on the service's own routes
//! only, a tracing span, HTTP metrics and the request timeout.

mod auth;
mod metrics;
mod probes;

pub use auth::{api_key_matches, RouterExt};
pub use probes::{check_fn, ReadinessCheck};

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::http::{HeaderName, Request, StatusCode};
use axum::routing::{get, MethodRouter};
use axum::Router;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::kit::config::{HttpConfig, KitConfig, ServiceInfo, ShutdownConfig};
use crate::kit::error::Error;
use crate::kit::shutdown::Shutdown;
use crate::kit::telemetry::Telemetry;

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

pub(crate) struct ProbeState {
    pub service: ServiceInfo,
    pub started: Instant,
    pub checks: Vec<Arc<dyn ReadinessCheck>>,
    pub shutdown: Shutdown,
    pub telemetry: Telemetry,
}

pub struct HttpServer {
    service: ServiceInfo,
    http: HttpConfig,
    shutdown_cfg: ShutdownConfig,
    telemetry: Telemetry,
    routes: Router,
    health: Option<MethodRouter<Arc<ProbeState>>>,
    checks: Vec<Arc<dyn ReadinessCheck>>,
}

impl HttpServer {
    pub fn new(kit: &KitConfig, telemetry: &Telemetry) -> Self {
        Self {
            service: kit.service,
            http: kit.http.clone(),
            shutdown_cfg: kit.shutdown.clone(),
            telemetry: telemetry.clone(),
            routes: Router::new(),
            health: None,
            checks: Vec::new(),
        }
    }

    /// Adds the service's routes. Call `.with_state(..)` on them first. May be
    /// called more than once; the routers are merged.
    pub fn routes(mut self, routes: Router) -> Self {
        self.routes = self.routes.merge(routes);
        self
    }

    /// Replaces the built-in `/health` handler, for services whose clients
    /// depend on an existing `/health` response. `/livez` stays the built-in
    /// liveness check.
    pub fn health_route(mut self, route: MethodRouter) -> Self {
        self.health = Some(route.with_state(()));
        self
    }

    /// Adds a check that must pass for `/ready` to answer 200.
    pub fn readiness_check(mut self, check: impl ReadinessCheck + 'static) -> Self {
        self.checks.push(Arc::new(check));
        self
    }

    /// The complete router, without binding a socket. Useful in tests.
    pub fn into_router(self, shutdown: &Shutdown) -> Router {
        let state = Arc::new(ProbeState {
            service: self.service,
            started: Instant::now(),
            checks: self.checks,
            shutdown: shutdown.clone(),
            telemetry: self.telemetry,
        });

        let health = self.health.unwrap_or_else(|| get(probes::liveness));
        let ops = Router::new()
            .route("/health", health)
            .route("/livez", get(probes::liveness))
            .route("/ready", get(probes::readiness))
            .route("/readyz", get(probes::readiness))
            .route("/metrics", get(probes::metrics))
            .with_state(state);

        // Tracing, metrics and the timeout wrap only the service's routes:
        // probes are polled every few seconds and would drown the logs (a
        // failing readiness probe would log an error per poll).
        let service_name = self.service.name;
        let api = self
            .routes
            .layer(TimeoutLayer::with_status_code(
                StatusCode::REQUEST_TIMEOUT,
                self.http.request_timeout,
            ))
            .layer(axum::middleware::from_fn(metrics::track_http))
            .layer(
                TraceLayer::new_for_http().make_span_with(move |req: &Request<_>| {
                    let request_id = req
                        .headers()
                        .get(&REQUEST_ID)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("-");
                    tracing::info_span!(
                        "http",
                        service = service_name,
                        method = %req.method(),
                        uri = %req.uri(),
                        request_id,
                    )
                }),
            );

        ops.merge(api)
            .layer(PropagateRequestIdLayer::new(REQUEST_ID))
            .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
            .layer(CatchPanicLayer::new())
    }

    /// Binds, serves until shutdown starts, then drains and returns.
    ///
    /// When the shutdown token is cancelled `/ready` answers 503 right away;
    /// the server keeps serving for `SHUTDOWN_DRAIN_SECS` so load balancers
    /// stop routing to it, then stops accepting connections and lets
    /// in-flight requests finish for up to `SHUTDOWN_TIMEOUT_SECS`.
    pub async fn serve(self, shutdown: Shutdown) -> Result<(), Error> {
        let addr = self.http.addr()?;
        let drain = self.shutdown_cfg.drain;
        let grace = self.shutdown_cfg.timeout;
        let service = self.service;
        let app = self.into_router(&shutdown);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        tracing::info!(
            service = service.name,
            version = service.version,
            %addr,
            "HTTP server listening"
        );

        let token = shutdown.token();
        let server = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            token.cancelled().await;
            if !drain.is_zero() {
                tracing::info!(?drain, "draining: /ready now reports 503");
                tokio::time::sleep(drain).await;
            }
            tracing::info!("HTTP server no longer accepting connections");
        });

        let deadline = shutdown.token();
        tokio::select! {
            res = server => res?,
            _ = async move {
                deadline.cancelled().await;
                tokio::time::sleep(drain + grace).await;
            } => {
                tracing::warn!(?grace, "in-flight requests did not finish before the shutdown timeout");
            }
        }
        tracing::info!("HTTP server stopped");
        Ok(())
    }
}
