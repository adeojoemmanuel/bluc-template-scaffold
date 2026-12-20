//! Example background worker: refreshes a gauge with the number of items.
//!
//! Workers run on `Shutdown::spawn_periodic`: they stop at the next tick
//! boundary after SIGTERM, and `main` waits for them before exiting. Each
//! tick must be safe to repeat; a failed tick is logged and retried next time.

use std::time::Duration;

use crate::kit::Shutdown;

use crate::db::items;
use crate::AppState;

pub fn spawn(shutdown: &Shutdown, state: AppState, every: Duration) {
    shutdown.spawn_periodic("items-gauge", every, move || {
        let pool = state.pool.clone();
        async move {
            let n = items::count(&pool).await?;
            metrics::gauge!("template_service_items").set(n as f64);
            Ok::<_, sqlx::Error>(())
        }
    });
}
