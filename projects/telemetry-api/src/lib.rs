mod config;
mod error;
mod state;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use config::Config;
use error::AppError;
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

    let listener = TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[derive(Serialize)]
struct Stats {
    total_readings: usize,
    average: f64,
}

#[derive(Serialize)]
struct CreatedSensor {
    id: i64,
}

#[derive(Deserialize)]
struct NewReading {
    value: f64,
}

#[derive(Deserialize)]
struct NewSensor {
    #[serde(with = "hex")]
    eui: [u8; 8],
    serial_id: String,
}

async fn health() -> String {
    String::from("Server is up and running")
}

async fn stats(
    Path(sensor_id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Json<Stats>, error::AppError> {
    let exists = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM sensors WHERE id = $1) AS "exists!""#,
        sensor_id
    )
    .fetch_one(&state.pool)
    .await?;

    if !exists {
        return Err(error::AppError::NotFound(format!(
            "sensor {sensor_id} not found"
        )));
    }

    // alias name 'total!', ! SQLx's macro to treat that column as never NULL, so it generates i64 instead of Option<i64>
    let row = sqlx::query!(
        r#"SELECT COUNT(*) as "total!", AVG(value) as avg FROM readings WHERE sensor_id = $1"#,
        sensor_id
    )
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(Stats {
        total_readings: row.total as usize,
        average: row.avg.unwrap_or(0.0),
    }))
}

// curl -X POST localhost:3000/sensors/42/readings -H 'content-type: application/json' -d '{"value":20}'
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
    sqlx::query!(
        "INSERT INTO readings (value, sensor_id) VALUES ($1, $2)",
        reading.value,
        sensor_id
    )
    .execute(&state.pool)
    .await?;

    Ok(StatusCode::CREATED)
}

#[axum::debug_handler]
async fn add_sensor(
    State(state): State<AppState>,
    Json(sensor): Json<NewSensor>,
) -> Result<(StatusCode, Json<CreatedSensor>), error::AppError> {
    let id = sqlx::query_scalar!(
        "INSERT INTO sensors (eui, serial_id) VALUES ($1, $2) RETURNING id",
        sensor.eui.as_slice(),
        sensor.serial_id
    )
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(CreatedSensor { id })))
}

/*
B='-H content-type:application/json'
curl -i -X POST localhost:3000/sensors $B -d '{"eui":"70b3d57ed0001234","serial_id":"SN-1"}'  # 201
curl -i -X POST localhost:3000/sensors $B -d '{"eui":"70b3d57ed0001234","serial_id":"SN-2"}'  # 409
curl -i -X POST localhost:3000/sensors/999/readings $B -d '{"value":5}'                       # 404
curl -i localhost:3000/sensors/999/stats
*/
