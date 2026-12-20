//! Configuration from the environment.
//!
//! Each service keeps its own `AppConfig` and embeds a [`KitConfig`] for the
//! parts every service has (HTTP listener, logging, metrics, shutdown). Values
//! come from environment variables; a `.env` file in the working directory is
//! loaded first for local runs (see [`load_dotenv`]).

use std::env;
use std::fmt::Display;
use std::net::SocketAddr;
use std::str::FromStr;
use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Required environment variable {0} is not set")]
    Missing(String),

    #[error("Invalid value {value:?} for {key}: {reason}")]
    Invalid {
        key: String,
        value: String,
        reason: String,
    },
}

impl ConfigError {
    pub fn invalid(key: &str, value: impl Into<String>, reason: impl Display) -> Self {
        Self::Invalid {
            key: key.to_string(),
            value: value.into(),
            reason: reason.to_string(),
        }
    }
}

/// Name and version of the running service, normally from
/// [`service_info!`](crate::service_info).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceInfo {
    pub name: &'static str,
    pub version: &'static str,
}

impl ServiceInfo {
    /// `payments-service` -> `PAYMENTS_SERVICE`: the prefix for service-specific env vars.
    pub fn env_prefix(&self) -> String {
        self.name.replace('-', "_").to_ascii_uppercase()
    }

    /// `payments-service` -> `payments_service`: the crate/target name used in log filters.
    pub fn crate_name(&self) -> String {
        self.name.replace('-', "_")
    }
}

/// Loads `.env` from the working directory if there is one. Variables already
/// set in the environment win.
pub fn load_dotenv() {
    let _ = dotenvy::dotenv();
}

/// The variable's value, or `None` if it is unset or blank.
pub fn var(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The first of `keys` that is set and not blank.
pub fn first_var(keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| var(k))
}

pub fn var_or(key: &str, default: &str) -> String {
    var(key).unwrap_or_else(|| default.to_string())
}

pub fn required(key: &str) -> Result<String, ConfigError> {
    var(key).ok_or_else(|| ConfigError::Missing(key.to_string()))
}

/// Parses the variable if it is set.
pub fn parse<T>(key: &str) -> Result<Option<T>, ConfigError>
where
    T: FromStr,
    T::Err: Display,
{
    match var(key) {
        None => Ok(None),
        Some(raw) => raw
            .parse()
            .map(Some)
            .map_err(|e| ConfigError::invalid(key, raw, e)),
    }
}

pub fn parse_or<T>(key: &str, default: T) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: Display,
{
    Ok(parse(key)?.unwrap_or(default))
}

/// Accepts true/false, 1/0, yes/no, on/off (any case).
pub fn bool_or(key: &str, default: bool) -> Result<bool, ConfigError> {
    match var(key) {
        None => Ok(default),
        Some(raw) => match raw.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(ConfigError::invalid(key, raw, "expected true or false")),
        },
    }
}

/// A duration given in whole seconds.
pub fn secs_or(key: &str, default_secs: u64) -> Result<Duration, ConfigError> {
    parse_or(key, default_secs).map(Duration::from_secs)
}

/// A duration given in milliseconds.
pub fn millis_or(key: &str, default_ms: u64) -> Result<Duration, ConfigError> {
    parse_or(key, default_ms).map(Duration::from_millis)
}

/// Comma-separated list, blanks dropped.
pub fn list(key: &str) -> Vec<String> {
    var(key)
        .map(|raw| {
            raw.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// HTTP listener settings.
#[derive(Debug, Clone)]
pub struct HttpConfig {
    pub host: String,
    pub port: u16,
    /// Requests running longer than this get `408 Request Timeout`.
    pub request_timeout: Duration,
}

impl HttpConfig {
    /// Reads `{PREFIX}_HOST` / `{PREFIX}_PORT`, then `HTTP_HOST` / `HTTP_PORT`,
    /// then `HOST` / `PORT`. The service-specific names come first so existing
    /// deployments (`PAYMENTS_SERVICE_PORT`, ...) keep working.
    pub fn from_env(prefix: &str, default_port: u16) -> Result<Self, ConfigError> {
        let host_key = format!("{prefix}_HOST");
        let port_key = format!("{prefix}_PORT");
        let host = first_var(&[&host_key, "HTTP_HOST", "HOST"]).unwrap_or_else(|| "0.0.0.0".into());
        let port = match first_var(&[&port_key, "HTTP_PORT", "PORT"]) {
            None => default_port,
            Some(raw) => raw
                .parse()
                .map_err(|e| ConfigError::invalid(&port_key, raw, e))?,
        };
        Ok(Self {
            host,
            port,
            request_timeout: secs_or("HTTP_REQUEST_TIMEOUT_SECS", 30)?,
        })
    }

    pub fn addr(&self) -> Result<SocketAddr, ConfigError> {
        let raw = format!("{}:{}", self.host, self.port);
        raw.parse()
            .map_err(|e| ConfigError::invalid("HTTP_HOST", raw, e))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// One JSON object per line, for log shipping (staging/production).
    Json,
    /// Human-readable, for local runs.
    Pretty,
}

impl FromStr for LogFormat {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "pretty" | "text" | "plain" => Ok(Self::Pretty),
            other => Err(format!(
                "unknown log format '{other}' (expected json or pretty)"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    /// `LOG_FORMAT`: `json` or `pretty` (default).
    pub log_format: LogFormat,
    /// Used when `RUST_LOG` is unset, e.g. `info,payments_service=info,tower_http=info`.
    pub default_log_filter: String,
    /// `METRICS_ENABLED` (default true): serve Prometheus metrics on `/metrics`.
    pub metrics_enabled: bool,
}

impl TelemetryConfig {
    pub fn from_env(service: &ServiceInfo) -> Result<Self, ConfigError> {
        Ok(Self {
            log_format: parse_or("LOG_FORMAT", LogFormat::Pretty)?,
            default_log_filter: format!("info,{}=info,tower_http=info", service.crate_name()),
            metrics_enabled: bool_or("METRICS_ENABLED", true)?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ShutdownConfig {
    /// `SHUTDOWN_DRAIN_SECS` (default 0): after SIGTERM, keep serving while
    /// `/ready` reports 503 so the load balancer stops sending traffic. In
    /// Kubernetes set it a little above the readiness probe period.
    pub drain: Duration,
    /// `SHUTDOWN_TIMEOUT_SECS` (default 20): how long in-flight requests and
    /// background tasks get to finish before the process exits anyway. Keep
    /// `drain + timeout` below the pod's `terminationGracePeriodSeconds`.
    pub timeout: Duration,
}

impl ShutdownConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            drain: secs_or("SHUTDOWN_DRAIN_SECS", 0)?,
            timeout: secs_or("SHUTDOWN_TIMEOUT_SECS", 20)?,
        })
    }
}

/// The settings every service has.
#[derive(Debug, Clone)]
pub struct KitConfig {
    pub service: ServiceInfo,
    pub http: HttpConfig,
    pub telemetry: TelemetryConfig,
    pub shutdown: ShutdownConfig,
}

impl KitConfig {
    /// Loads `.env`, then reads the shared settings. `default_port` is used
    /// when no port variable is set.
    pub fn from_env(service: ServiceInfo, default_port: u16) -> Result<Self, ConfigError> {
        load_dotenv();
        Ok(Self {
            service,
            http: HttpConfig::from_env(&service.env_prefix(), default_port)?,
            telemetry: TelemetryConfig::from_env(&service)?,
            shutdown: ShutdownConfig::from_env()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_prefix_and_crate_name() {
        let s = ServiceInfo {
            name: "payments-service",
            version: "0.1.0",
        };
        assert_eq!(s.env_prefix(), "PAYMENTS_SERVICE");
        assert_eq!(s.crate_name(), "payments_service");
    }

    #[test]
    fn log_format_parses() {
        assert_eq!("JSON".parse::<LogFormat>().unwrap(), LogFormat::Json);
        assert_eq!("pretty".parse::<LogFormat>().unwrap(), LogFormat::Pretty);
        assert!("xml".parse::<LogFormat>().is_err());
    }

    #[test]
    fn missing_and_invalid_values() {
        assert!(matches!(
            required("KIT_TEST_SURELY_UNSET"),
            Err(ConfigError::Missing(_))
        ));
        assert_eq!(parse_or("KIT_TEST_SURELY_UNSET", 7u16).unwrap(), 7);
        assert!(bool_or("KIT_TEST_SURELY_UNSET", true).unwrap());
    }
}
