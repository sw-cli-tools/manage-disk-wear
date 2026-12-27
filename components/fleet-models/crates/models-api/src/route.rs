//! `GET /v1/models` and `GET /v1/gpu`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use gpu_facts::GpuFacts;
use model_inventory::{Inventory, ModelsConfig};

/// How long a finished inventory scan is served before the next
/// request scans again. Model directories change rarely and a
/// scan of a large library reads many directories.
const KEEP: Duration = Duration::from_secs(300);

/// What the routes need: this node's models configuration, if it
/// has one, and the last inventory.
#[derive(Clone, Default)]
pub struct Models {
    config: Option<Arc<ModelsConfig>>,
    last: Arc<Mutex<Option<(Instant, Inventory)>>>,
}

impl Models {
    /// For a node with this models configuration, or without one.
    pub fn new(config: Option<ModelsConfig>) -> Self {
        Self {
            config: config.map(Arc::new),
            last: Arc::default(),
        }
    }
}

/// The state for a node whose models configuration is the file
/// at `path`, or that has none.
pub fn load(path: Option<&std::path::Path>) -> Result<Models, String> {
    let config = path.map(model_inventory::config::load).transpose()?;
    Ok(Models::new(config))
}

/// The model routes of a node manager.
pub fn router(models: Models) -> Router {
    Router::new()
        .route("/v1/models", get(inventory))
        .route("/v1/gpu", get(gpu))
        .with_state(models)
}

/// `GET /v1/models`: the inventory, from the last scan if it is
/// recent; `?refresh=1` scans now. A node without a models
/// configuration answers `configured: false`.
async fn inventory(
    State(models): State<Models>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let Some(config) = models.config.clone() else {
        return Json(Inventory::default()).into_response();
    };
    let fresh = query.contains_key("refresh");
    let held = models
        .last
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if let Some((at, inventory)) = held.filter(|(at, _)| !fresh && at.elapsed() < KEEP) {
        let _ = at;
        return Json(inventory).into_response();
    }
    match tokio::task::spawn_blocking(move || model_inventory::scan(&config)).await {
        Ok(inventory) => {
            let mut last = models.last.lock().unwrap_or_else(|e| e.into_inner());
            *last = Some((Instant::now(), inventory.clone()));
            Json(inventory).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /v1/gpu`: GPU telemetry now.
async fn gpu(State(models): State<Models>) -> Response {
    let program = models.config.as_ref().map_or_else(
        || ModelsConfig::default().gpu.nvidia_smi,
        |c| c.gpu.nvidia_smi.clone(),
    );
    match tokio::task::spawn_blocking(move || gpu_facts::collect(&program)).await {
        Ok(facts) => Json::<GpuFacts>(facts).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
