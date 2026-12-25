use crate::error::AppError;
use crate::models::readings::{ListParams, NewReading, Reading, Stats};
use crate::repo;
use crate::state::AppState;
use axum::extract::{Path, Query};
use axum::{Json, extract::State, http::StatusCode};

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
        total_readings: reading_stats.total,
        average: reading_stats.avg,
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

pub async fn list(
    Path(sensor_id): Path<i64>,
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<Reading>>, AppError> {
    let limit = params.limit.unwrap_or(100);
    if limit <= 0 {
        return Err(AppError::BadRequest(
            "limit must be a positive number".into(),
        ));
    }
    let limit = limit.min(1000);
    let exists = repo::sensors::exists(&state.pool, sensor_id).await?;
    if !exists {
        return Err(AppError::NotFound(format!("sensor {sensor_id} not found")));
    }

    let filter = repo::readings::ReadingFilter {
        since: params.since,
    };

    let readings = repo::readings::list(&state.pool, sensor_id, &filter, limit)
        .await?
        .into_iter()
        .map(|rr| Reading {
            id: rr.id,
            value: rr.value,
            received_at: rr.received_at,
        })
        .collect();

    Ok(Json(readings))
}
