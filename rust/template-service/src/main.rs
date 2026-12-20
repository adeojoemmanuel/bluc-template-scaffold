use std::sync::Arc;
use std::time::Duration;

use template_service::config::AppConfig;
use template_service::events::{EventPublisher, KafkaPublisher, LogPublisher};
use template_service::kit::db;
use template_service::kit::kafka::{KafkaConsumer, KafkaProducer};
use template_service::kit::{telemetry, Shutdown};
use template_service::{consumer, http_server, worker, AppState, MIGRATOR};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = AppConfig::from_env()?;
    let telemetry = telemetry::init(&config.kit)?;
    tracing::info!(
        service = config.kit.service.name,
        version = config.kit.service.version,
        "starting"
    );

    let pool = db::connect_and_migrate(&config.db, &MIGRATOR).await?;

    let producer = config.kafka.as_ref().map(KafkaProducer::new).transpose()?;
    let events: Arc<dyn EventPublisher> = match &producer {
        Some(p) => Arc::new(KafkaPublisher::new(p.clone())),
        None => {
            tracing::warn!("KAFKA_BROKERS not set: events are logged, not published");
            Arc::new(LogPublisher)
        }
    };

    let state = AppState {
        pool: pool.clone(),
        events,
    };

    let shutdown = Shutdown::new();
    shutdown.listen_for_signals();

    worker::spawn(&shutdown, state.clone(), config.worker_interval);

    if let (Some(kafka), false) = (&config.kafka, config.consume_topics.is_empty()) {
        let topics: Vec<&str> = config.consume_topics.iter().map(String::as_str).collect();
        let kafka_consumer = KafkaConsumer::new(kafka, &topics)?;
        let token = shutdown.token();
        let handler = consumer::ExampleHandler::new(state.clone());
        shutdown.spawn("kafka-consumer", kafka_consumer.run(handler, token));
    }

    let mut server = http_server(&config, &telemetry, state);
    if let Some(p) = &producer {
        server = server.readiness_check(p.readiness_check());
    }

    let served = server.serve(shutdown.clone()).await;

    // The server also returns on a bind or I/O error; stop the workers too.
    shutdown.trigger();
    shutdown.wait_for_tasks(config.kit.shutdown.timeout).await;
    if let Some(p) = producer {
        p.flush(Duration::from_secs(5));
    }
    pool.close().await;
    tracing::info!("stopped");

    served?;
    Ok(())
}
