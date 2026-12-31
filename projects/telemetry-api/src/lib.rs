mod auth;
mod config;
mod error;
mod handlers;
mod models;
mod repo;
mod routes;
mod state;
use std::sync::Arc;

use axum::Router;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use auth::jwks::JwksCache;
use auth::verifier::Verifier;
use config::Config;
use state::AppState;

pub fn app(pool: PgPool, verifier: Verifier) -> Router {
    let verifier = Arc::new(verifier);
    let state = AppState { pool, verifier };
    routes::router(state.clone())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn run() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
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

    let jwks = JwksCache::load(&config.auth_jwks_url)
        .await
        .expect("could not load JWKS from auth-server");
    let verifier = Verifier::new(jwks, &config.auth_issuer, &config.auth_audience);

    let app = app(pool, verifier);
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .expect("failed to bind port");

    tracing::info!("listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.unwrap();
}
