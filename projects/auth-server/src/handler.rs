use crate::state::AppState;
use axum::{Json, extract::State};
use jsonwebtoken::jwk::JwkSet;

pub async fn jwks(State(state): State<AppState>) -> Json<JwkSet> {
    Json(state.keys.jwks.clone())
}
