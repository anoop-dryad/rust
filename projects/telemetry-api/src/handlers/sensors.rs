use axum::{Json, extract::State, http::StatusCode};

use crate::error::AppError;
use crate::models::sensors::{CreatedSensor, NewSensor};
use crate::repo;
use crate::state::AppState;

pub async fn create(
    State(state): State<AppState>,
    Json(sensor): Json<NewSensor>,
) -> Result<(StatusCode, Json<CreatedSensor>), AppError> {
    let id = repo::sensors::create(&state.pool, &sensor.eui, &sensor.serial_id).await?;
    Ok((StatusCode::CREATED, Json(CreatedSensor { id })))
}
