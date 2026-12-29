use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Start the HTTP server (default when no subcommand is given)
    Serve,
    /// Register a new client and print its secret once
    ///
    /// The secret is stored only as an argon2 hash and can never be shown again.
    /// Save it immediately in a secret store.
    #[command(
        after_help = "Example:\n  auth-server register-client uplinks-worker --scope readings:write --audience telemetry-api"
    )]
    RegisterClient {
        /// Unique client id, chosen by the operator (e.g. uplinks-worker)
        #[arg(value_name = "CLIENT_ID")]
        client_id: String,
        /// Scope the client may request; repeat for several
        #[arg(long = "scope", value_name = "SCOPE")]
        scopes: Vec<String>,
        /// Audience (API name) the client may request tokens for; repeat for several
        #[arg(long = "audience", value_name = "AUDIENCE", required = true)]
        audiences: Vec<String>,
    },
}
