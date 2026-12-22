mod app_error;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::postgres::{PgPool, PgPoolOptions};
use tokio::net::TcpListener;

#[derive(Serialize)]
struct Stats {
    total_readings: usize,
    average: f64,
}

#[derive(Deserialize)]
struct NewReading {
    value: f64,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let databse_url = std::env::var("DATABASE_URL").expect("Database url not found");
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&databse_url)
        .await
        .expect("failed to connect to DATABASE_URL");

    sqlx::migrate!().run(&pool).await.expect("migration failed");

    let app = Router::new()
        .route("/", get(health))
        .route("/stats", get(stats))
        .route("/readings", post(add_reading))
        .with_state(pool);

    let listener = TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> String {
    String::from("Server is up and running")
}

async fn stats(State(pool): State<PgPool>) -> Result<Json<Stats>, app_error::AppError> {
    // alias name 'total!', ! tells the compiler that this value is mandatory and cannot be an Option
    let row = sqlx::query!(r#"SELECT COUNT(*) as "total!", AVG(value) FROM readings"#)
        .fetch_one(&pool)
        .await?;

    Ok(Json(Stats {
        total_readings: row.total as usize,
        average: row.avg.unwrap_or(0.0),
    }))
}

// curl -X POST localhost:3000/readings -H 'content-type: application/json' -d '{"value":20}'
#[axum::debug_handler]
async fn add_reading(
    State(pool): State<PgPool>,
    Json(reading): Json<NewReading>,
) -> Result<StatusCode, app_error::AppError> {
    if reading.value < 0.0 {
        return Err(app_error::AppError::InvalidReading(
            "reading cannot be negative".into(),
        ));
    }
    sqlx::query!("INSERT INTO readings (value) VALUES ($1)", reading.value)
        .execute(&pool)
        .await?;

    Ok(StatusCode::CREATED)
}
