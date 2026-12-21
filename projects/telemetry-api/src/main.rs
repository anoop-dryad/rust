use std::sync::{Arc, Mutex};

mod app_error;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

#[derive(Serialize)]
struct Stats {
    total_readings: usize,
    average: f64,
}

#[derive(Default)]
struct AppState {
    count: usize,
    sum: f64,
}

#[derive(Deserialize)]
struct NewReading {
    value: f64,
}

type SharedState = Arc<Mutex<AppState>>;

#[tokio::main]
async fn main() {
    let state: SharedState = Arc::new(Mutex::new(AppState::default()));
    let app = Router::new()
        .route("/", get(health))
        .route("/stats", get(stats))
        .route("/readings", post(add_reading))
        .with_state(state);

    let listener = TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> String {
    String::from("Server is up and running")
}

async fn stats(State(state): State<SharedState>) -> Json<Stats> {
    let s = state.lock().unwrap();
    let avg = if s.count > 0 {
        s.sum / s.count as f64
    } else {
        0.0
    };
    Json(Stats {
        total_readings: s.count,
        average: avg,
    })
}

// curl -X POST localhost:3000/readings -H 'content-type: application/json' -d '{"value":20}'
#[axum::debug_handler]
async fn add_reading(
    State(state): State<SharedState>,
    Json(reading): Json<NewReading>,
) -> Result<StatusCode, app_error::AppError> {
    if reading.value < 0.0 {
        return Err(app_error::AppError::InvalidReading(
            "reading cannot be negative".into(),
        ));
    }
    let mut s = state.lock().unwrap();
    s.count += 1;
    s.sum += reading.value;

    Ok(StatusCode::CREATED)
}
