use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};
use lavalink_rs::{config::Config, run};

#[derive(Debug, Parser)]
#[command(
    name = "lavalink-rs",
    version,
    about = "Lavalink v4-compatible audio node"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the server.
    Start {
        /// YAML configuration path.
        #[arg(long, default_value = "application.yml", env = "LAVALINK_CONFIG")]
        config: PathBuf,
    },
    /// Validate a configuration file and exit.
    Validate {
        /// YAML configuration path.
        #[arg(long, default_value = "application.yml", env = "LAVALINK_CONFIG")]
        config: PathBuf,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Start {
        config: PathBuf::from("application.yml"),
    }) {
        Command::Start { config } => {
            let config = Config::load(&config)
                .with_context(|| format!("failed to load {}", config.display()))?;
            run(config).await
        }
        Command::Validate { config } => {
            let config = Config::load(&config)
                .with_context(|| format!("failed to load {}", config.display()))?;
            println!("configuration is valid: {}", config.server.address);
            Ok(())
        }
    }
}
