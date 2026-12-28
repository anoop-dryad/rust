use axum::{Router, routing::get};

use crate::handler;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/.well-known/jwks.json", get(handler::jwks))
        .route(
            "/.well-known/openid-configuration",
            get(handler::openid_configuration),
        )
}
