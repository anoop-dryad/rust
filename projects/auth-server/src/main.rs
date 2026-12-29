mod cli;
use clap::Parser;
use cli::{Cli, Command};

#[tokio::main]
async fn main() {
    match Cli::parse().command {
        None | Some(Command::Serve) => auth_server::run().await,
        Some(Command::RegisterClient {
            client_id,
            scopes,
            audiences,
        }) => auth_server::register_client(&client_id, &scopes, &audiences).await,
    }
}
