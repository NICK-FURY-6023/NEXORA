use clap::Parser;
use rust_lavalink::{run, Config};
use tracing::error;

/// rust-lavalink - A production-ready Lavalink v4 compatible audio streaming node for Discord.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Path to configuration file
    #[arg(short, long, default_value = "application.yml")]
    config: String,

    /// Validate configuration and exit
    #[arg(long)]
    validate: bool,

    /// Print version information
    #[arg(short, long)]
    version: bool,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    if cli.version {
        println!("rust-lavalink {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    // Load configuration
    let config = match Config::load(&cli.config) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Failed to load configuration: {}", e);
            std::process::exit(1);
        }
    };

    if cli.validate {
        match config.validate() {
            Ok(()) => println!("Configuration is valid"),
            Err(e) => {
                eprintln!("Configuration validation failed: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    // Run the node
    if let Err(e) = run(config).await {
        error!("Fatal error: {}", e);
        std::process::exit(1);
    }
}