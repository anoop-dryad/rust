mod config;
mod credentials;
mod discovery;
mod error;
mod handler;
mod keys;
mod models;
mod repo;
mod routes;
mod state;
use crate::config::Config;
pub use crate::keys::Keys;
use crate::repo::NewClient;
use crate::state::AppState;
use axum::Router;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

pub fn app(keys: Keys, issuer: &str, pool: PgPool) -> Router {
    let issuer = issuer.trim_end_matches("/");
    routes::router()
        .layer(TraceLayer::new_for_http())
        .with_state(AppState {
            keys: Arc::new(keys),
            issuer: Arc::from(issuer),
            pool,
        })
}

pub async fn run() {
    dotenvy::dotenv().ok();
    let config = Config::from_env();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let pool = connect_db(&config.database_url).await;
    let keys = Keys::load(&config.signing_key_path);
    let issuer = config.issuer.as_str();

    let app = app(keys, issuer, pool);
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .expect("failed to bind port");

    tracing::info!("listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.unwrap();
}

pub async fn create_client(
    pool: &PgPool,
    client_id: &str,
    scopes: &[String],
    audiences: &[String],
) -> Result<String, sqlx::Error> {
    let secret = credentials::generate_secret();
    let hash = credentials::hash_secret(&secret);
    let client = NewClient {
        client_id: client_id.to_string(),
        secret_hash: hash,
        scopes: scopes.to_vec(),
        audiences: audiences.to_vec(),
    };

    repo::register(pool, &client).await?;
    Ok(secret)
}

/*
cargo run -- register-client uplinks-worker --scope readings:write --audience telemetry-api
*/
pub async fn register_client(client_id: &str, scopes: &[String], audiences: &[String]) {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = connect_db(&url).await;

    match create_client(&pool, client_id, scopes, audiences).await {
        Ok(secret) => handle_secret(client_id, &secret),
        Err(e) => {
            match e.as_database_error() {
                Some(db) if db.is_unique_violation() => {
                    eprintln!("client '{client_id}' already exists")
                }
                _ => eprintln!("failed to register client: {e}"),
            }
            std::process::exit(1);
        }
    };
}

fn handle_secret(client_id: &str, secret: &str) {
    println!("client_id: {}", client_id);
    println!("client_secret: {}", secret);
    println!("Store this secret now. It cannot be shown again.");
}

async fn connect_db(database_url: &str) -> PgPool {
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(database_url)
        .await
        .expect("failed to connect to DATABASE_URL");

    sqlx::migrate!().run(&pool).await.expect("migration failed");

    pool
}
