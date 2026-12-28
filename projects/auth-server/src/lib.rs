mod config;
mod discovery;
mod handler;
mod keys;
mod routes;
mod state;
use crate::config::Config;
pub use crate::keys::Keys;
use crate::state::AppState;
use axum::Router;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

pub fn app(keys: Keys, issuer: &str) -> Router {
    let issuer = issuer.trim_end_matches("/");
    routes::router()
        .layer(TraceLayer::new_for_http())
        .with_state(AppState {
            keys: Arc::new(keys),
            issuer: Arc::from(issuer),
        })
}

pub async fn run() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config::from_env();
    let keys = Keys::load(&config.signing_key_path);
    let issuer = config.issuer.as_str();
    let app = app(keys, issuer);
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .expect("failed to bind port");

    tracing::info!("listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.unwrap();
}
