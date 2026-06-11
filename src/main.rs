mod config;
mod tunnel;

use clap::{Parser, Subcommand};
use config::Config;
use std::path::PathBuf;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "ssh-tunnel-cli")]
#[command(version = "0.1.0")]
#[command(about = "Manage and batch-start SSH tunnels (local port forwarding)")]
struct Cli {
    /// Path to config file
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start all tunnels defined in the config file
    Start,
    /// List all tunnels defined in the config file
    List,
    /// Validate the config file
    Validate,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let cli = Cli::parse();
    let config = Config::load(&cli.config)?;

    match cli.command {
        Commands::Start => {
            config.validate()?;
            info!("Starting {} tunnel(s)...", config.tunnels.len());

            let mut handles = Vec::new();
            for tunnel_config in config.tunnels {
                let tunnel = tunnel::Tunnel::new(tunnel_config);
                handles.push(tokio::spawn(async move {
                    if let Err(e) = tunnel.run().await {
                        tracing::error!("Tunnel error: {}", e);
                    }
                }));
            }

            for handle in handles {
                handle.await?;
            }
        }
        Commands::List => {
            println!("Tunnels ({}):\n", config.tunnels.len());
            for (i, t) in config.tunnels.iter().enumerate() {
                println!(
                    "  #{} [{}]\n    Local:  127.0.0.1:{}\n    SSH:    {}@{}:{}\n    Remote: {}:{}\n",
                    i + 1,
                    t.name,
                    t.local_port,
                    t.ssh_user,
                    t.ssh_host,
                    t.ssh_port,
                    t.remote_host,
                    t.remote_port
                );
            }
        }
        Commands::Validate => {
            config.validate()?;
            println!("✓ Config is valid ({} tunnel(s))", config.tunnels.len());
        }
    }

    Ok(())
}
