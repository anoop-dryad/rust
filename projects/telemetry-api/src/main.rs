use axum::{Router, routing::get};
use tokio;

#[tokio::main]
async fn main() {
    let app = Router::new().route("/", get(health));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> String {
    String::from("Server is up and running")
}
