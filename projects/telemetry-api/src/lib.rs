mod auth;
mod config;
mod error;
mod handlers;
mod models;
mod repo;
mod retry;
mod routes;
mod state;

use axum::Router;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use auth::discovery::Discovery;
pub use auth::{jwks::JwksCache, verifier::Verifier};
use config::Config;
use retry::with_retries;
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
    let client: reqwest::Client = reqwest::Client::new();
    let discovery = with_retries("auth-server discovery", 5, async || {
        Discovery::fetch(&client, &config.auth_issuer).await
    })
    .await
    .expect("could not reach auth-server's discovery document");

    if discovery.issuer != config.auth_issuer {
        tracing::error!(
            configured = %config.auth_issuer,
            advertised = %discovery.issuer,
            "AUTH_ISSUER does not match the issuer auth-server advertises"
        );
        std::process::exit(1);
    }

    let jwks = JwksCache::load(&discovery.jwks_uri)
        .await
        .expect("could not load JWKS");
    let verifier = Verifier::new(jwks, &config.auth_issuer, &config.auth_audience);

    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&config.database_url)
        .await
        .expect("failed to connect to DATABASE_URL");
    sqlx::migrate!().run(&pool).await.expect("migration failed");

    let app = app(pool.clone(), verifier);
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .expect("failed to bind port");

    tracing::info!("listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");

    pool.close().await; // let Postgres know we're leaving, instead of dropping connections
    tracing::info!("shutdown complete");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install ctrl_c");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {}
    }

    tracing::info!("shutdown signal received, finishing in-flight requests");
}
