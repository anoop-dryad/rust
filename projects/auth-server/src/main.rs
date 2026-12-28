#[tokio::main]
async fn main() {
    auth_server::run().await;
}
