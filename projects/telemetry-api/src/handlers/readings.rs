use crate::auth::verifier::AuthUser;
use crate::error::AppError;
use crate::models::readings::{ListParams, NewReading, Reading, Stats};
use crate::repo;
use crate::state::AppState;
use axum::extract::{Path, Query};
use axum::{Json, extract::State, http::StatusCode};

pub async fn stats(
    State(state): State<AppState>,
    user: AuthUser,
    Path(sensor_id): Path<i64>,
) -> Result<Json<Stats>, AppError> {
    user.require_scope("readings:read")?;
    if !repo::access::sensor_visible(&state.pool, &user.client_id, sensor_id).await? {
        return Err(AppError::NotFound("sensor not found".into()));
    }

    let reading_stats = repo::readings::stats(&state.pool, sensor_id).await?;
    Ok(Json(Stats {
        total_readings: reading_stats.total,
        average: reading_stats.avg,
    }))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Path(sensor_id): Path<i64>,
    Json(reading): Json<NewReading>,
) -> Result<StatusCode, AppError> {
    user.require_scope("readings:write")?;
    if reading.value < 0.0 {
        return Err(AppError::BadRequest("reading cannot be negative".into()));
    }

    if !repo::access::sensor_visible(&state.pool, &user.client_id, sensor_id).await? {
        return Err(AppError::NotFound("sensor not found".into()));
    }

    repo::readings::insert(&state.pool, reading.value, sensor_id).await?;
    Ok(StatusCode::CREATED)
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Path(sensor_id): Path<i64>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<Reading>>, AppError> {
    user.require_scope("readings:read")?;
    let limit = params.limit.unwrap_or(100);
    if limit <= 0 {
        return Err(AppError::BadRequest(
            "limit must be a positive number".into(),
        ));
    }
    let limit = limit.min(1000);
    let filter = repo::readings::ReadingFilter {
        since: params.since,
    };

    if !repo::access::sensor_visible(&state.pool, &user.client_id, sensor_id).await? {
        return Err(AppError::NotFound("sensor not found".into()));
    }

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
