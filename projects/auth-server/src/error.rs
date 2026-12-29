use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use serde_json::json;
pub enum OAuthError {
    UnsupportedGrantType,
    InvalidRequest,
    InvalidClient,
    InvalidScope,
    InvalidTarget,
    Internal(String), // database errors etc.: logged, never shown to the client
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            OAuthError::UnsupportedGrantType => (StatusCode::BAD_REQUEST, "unsupported_grant_type"),
            OAuthError::InvalidRequest => (StatusCode::BAD_REQUEST, "invalid_request"),
            OAuthError::InvalidClient => (StatusCode::UNAUTHORIZED, "invalid_client"),
            OAuthError::InvalidScope => (StatusCode::BAD_REQUEST, "invalid_scope"),
            OAuthError::InvalidTarget => (StatusCode::BAD_REQUEST, "invalid_target"),
            OAuthError::Internal(msg) => {
                tracing::error!("token endpoint error: {msg}");
                (StatusCode::INTERNAL_SERVER_ERROR, "server_error")
            }
        };
        (status, Json(json!({ "error": code }))).into_response()
    }
}

impl From<sqlx::Error> for OAuthError {
    fn from(e: sqlx::Error) -> Self {
        OAuthError::Internal(e.to_string())
    }
}
