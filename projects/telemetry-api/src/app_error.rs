use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use serde::Serialize;
pub enum AppError {
    InvalidReading(String),
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::InvalidReading(m) => (StatusCode::BAD_REQUEST, m),
        };
        (status, Json(ErrorBody { error: msg })).into_response()
    }
}
