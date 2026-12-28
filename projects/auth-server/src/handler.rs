use crate::discovery::Discovery;
use crate::state::AppState;
use axum::{Json, extract::State};
use jsonwebtoken::jwk::JwkSet;

pub async fn jwks(State(state): State<AppState>) -> Json<JwkSet> {
    Json(state.keys.jwks.clone())
}

pub async fn openid_configuration(State(state): State<AppState>) -> Json<Discovery> {
    Json(Discovery::new(&state.issuer))
}
