use axum::{
    Router,
    routing::{get, post},
};

use crate::handlers::{health, readings, sensors};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(health::health))
        .route("/sensors/{sensor_id}/stats", get(readings::stats))
        .route(
            "/sensors/{sensor_id}/readings",
            post(readings::create).get(readings::list),
        )
        .route("/sensors", post(sensors::create))
}
