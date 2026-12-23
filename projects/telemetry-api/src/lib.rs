mod config;
mod error;
mod models;
mod repo;
mod state;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use config::Config;
use error::AppError;
use models::readings::{NewReading, Stats};
use models::sensors::{CreatedSensor, NewSensor};
use state::AppState;

pub async fn run() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt() // 2. then set up logging, which reads RUST_LOG now
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config::from_env();
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&config.database_url)
        .await
        .expect("failed to connect to DATABASE_URL");
    sqlx::migrate!().run(&pool).await.expect("migration failed");

    let state = AppState { pool };
    let app = Router::new()
        .route("/", get(health))
        .route("/sensors/{sensor_id}/stats", get(stats))
        .route("/sensors/{sensor_id}/readings", post(add_reading))
        .route("/sensors", post(add_sensor))
        .layer(TraceLayer::new_for_http()) // for request logs
        .with_state(state);

    let listener = TcpListener::bind(format!("0.0.0.0:{}", config.port))
        .await
        .unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> String {
    String::from("Server is up and running")
}

async fn stats(
    Path(sensor_id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<Stats>, AppError> {
    let exists = repo::sensors::exists(&state.pool, sensor_id).await?;
    if !exists {
        return Err(error::AppError::NotFound(format!(
            "sensor {sensor_id} not found"
        )));
    }

    let reading_stats = repo::readings::stats(&state.pool, sensor_id).await?;
    Ok(Json(Stats {
        total_readings: reading_stats.total as usize,
        average: reading_stats.avg.unwrap_or(0.0),
    }))
}

#[axum::debug_handler]
async fn add_reading(
    Path(sensor_id): Path<i64>,
    State(state): State<AppState>,
    Json(reading): Json<NewReading>,
) -> Result<StatusCode, AppError> {
    if reading.value < 0.0 {
        return Err(error::AppError::BadRequest(
            "reading cannot be negative".into(),
        ));
    }
    repo::readings::insert(&state.pool, reading.value, sensor_id).await?;
    Ok(StatusCode::CREATED)
}

#[axum::debug_handler]
async fn add_sensor(
    State(state): State<AppState>,
    Json(sensor): Json<NewSensor>,
) -> Result<(StatusCode, Json<CreatedSensor>), AppError> {
    let id = repo::sensors::create(&state.pool, &sensor.eui, &sensor.serial_id).await?;
    Ok((StatusCode::CREATED, Json(CreatedSensor { id })))
}

/*

curl -X POST localhost:3000/sensors/42/readings -H 'content-type: application/json' -d '{"value":20}'
curl -i -X POST localhost:3000/sensors -H content-type:application/json -d '{"eui":"70b3d57ed0001234","serial_id":"SN-1"}'  # 201
curl -i -X POST localhost:3000/sensors -H content-type:application/json -d '{"eui":"70b3d57ed0001234","serial_id":"SN-2"}'  # 409
curl -i -X POST localhost:3000/sensors/999/readings -H content-type:application/json -d '{"value":5}'                       # 404
curl -i localhost:3000/sensors/999/stats

*/
