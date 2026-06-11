use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub tunnels: Vec<TunnelConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TunnelConfig {
    pub name: String,
    pub local_port: u16,
    pub ssh_host: String,
    #[serde(default = "default_ssh_port")]
    pub ssh_port: u16,
    pub ssh_user: String,
    #[serde(default)]
    pub ssh_password: Option<String>,
    #[serde(default)]
    pub ssh_key_path: Option<String>,
    pub remote_host: String,
    pub remote_port: u16,
}

fn default_ssh_port() -> u16 {
    22
}

impl Config {
    pub fn load(path: &PathBuf) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        for (i, tunnel) in self.tunnels.iter().enumerate() {
            if tunnel.ssh_password.is_none() && tunnel.ssh_key_path.is_none() {
                anyhow::bail!(
                    "Tunnel #{} '{}': must specify either ssh_password or ssh_key_path",
                    i + 1,
                    tunnel.name
                );
            }
            if tunnel.local_port == 0 {
                anyhow::bail!(
                    "Tunnel #{} '{}': local_port cannot be 0",
                    i + 1,
                    tunnel.name
                );
            }
            if tunnel.remote_port == 0 {
                anyhow::bail!(
                    "Tunnel #{} '{}': remote_port cannot be 0",
                    i + 1,
                    tunnel.name
                );
            }
        }
        Ok(())
    }
}
