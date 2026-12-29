use axum::{
    Router,
    routing::{get, post},
};

use crate::handler;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/.well-known/jwks.json", get(handler::jwks))
        .route("/.well-known/openid-configuration", get(handler::document))
        .route("/token", post(handler::token))
}
