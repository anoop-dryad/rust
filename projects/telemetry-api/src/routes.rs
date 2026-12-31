use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    auth::verifier::AuthUser,
    handlers::{health, readings, sensors},
    state::AppState,
};

pub fn router(state: AppState) -> Router<AppState> {
    let protected = Router::new()
        .route("/sensors/{sensor_id}/stats", get(readings::stats))
        .route(
            "/sensors/{sensor_id}/readings",
            post(readings::create).get(readings::list),
        )
        .route("/sensors", post(sensors::create))
        .route_layer(middleware::from_extractor_with_state::<AuthUser, AppState>(
            state,
        ));

    Router::new()
        .route("/health", get(health::health))
        .merge(protected)
}
