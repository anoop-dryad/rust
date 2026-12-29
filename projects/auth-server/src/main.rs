use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Start the HTTP server (default when no subcommand is given)
    Serve,
    /// Register a client and print its secret once
    RegisterClient {
        client_id: String,
        #[arg(long = "scope")]
        scopes: Vec<String>,
        #[arg(long = "audience", required = true)]
        audiences: Vec<String>,
    },
}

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
