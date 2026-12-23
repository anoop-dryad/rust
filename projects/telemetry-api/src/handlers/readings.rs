use axum::{Json, extract::State, http::StatusCode};

use crate::error::AppError;
use crate::models::readings::{NewReading, Stats};
use crate::repo;
use crate::state::AppState;
use axum::extract::Path;

pub async fn stats(
    Path(sensor_id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<Stats>, AppError> {
    let exists = repo::sensors::exists(&state.pool, sensor_id).await?;
    if !exists {
        return Err(AppError::NotFound(format!("sensor {sensor_id} not found")));
    }

    let reading_stats = repo::readings::stats(&state.pool, sensor_id).await?;
    Ok(Json(Stats {
        total_readings: reading_stats.total as usize,
        average: reading_stats.avg.unwrap_or(0.0),
    }))
}

pub async fn create(
    Path(sensor_id): Path<i64>,
    State(state): State<AppState>,
    Json(reading): Json<NewReading>,
) -> Result<StatusCode, AppError> {
    if reading.value < 0.0 {
        return Err(AppError::BadRequest("reading cannot be negative".into()));
    }
    repo::readings::insert(&state.pool, reading.value, sensor_id).await?;
    Ok(StatusCode::CREATED)
}
