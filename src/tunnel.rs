use crate::config::TunnelConfig;
use anyhow::Result;
use russh::client::{self, Msg};
use russh::keys::*;
use russh::{Channel, ChannelMsg};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{error, info, warn};

struct ClientHandler;

impl client::Handler for ClientHandler {
    type Error = anyhow::Error;

    fn check_server_key(
        &mut self,
        _server_public_key: &ssh_key::PublicKey,
    ) -> impl std::future::Future<Output = Result<bool, Self::Error>> + Send {
        async { Ok(true) }
    }
}

pub struct Tunnel {
    config: TunnelConfig,
    reconnect_delay: std::time::Duration,
}

impl Tunnel {
    pub fn new(config: TunnelConfig) -> Self {
        Self {
            config,
            reconnect_delay: std::time::Duration::from_secs(5),
        }
    }

    async fn connect(&self) -> Result<client::Handle<ClientHandler>> {
        let addr: SocketAddr = format!("{}:{}", self.config.ssh_host, self.config.ssh_port)
            .parse()
            .map_err(|e| anyhow::anyhow!("Invalid SSH address: {}", e))?;

        let mut config = client::Config::default();
        config.inactivity_timeout = Some(std::time::Duration::from_secs(30));
        config.nodelay = true;
        let config = Arc::new(config);

        let sh = ClientHandler;
        let mut session = client::connect(config, addr, sh).await?;

        // Authenticate
        if let Some(ref key_path) = self.config.ssh_key_path {
            let key_pair = load_secret_key(Path::new(key_path), None)?;
            let auth_res = session
                .authenticate_publickey(
                    &self.config.ssh_user,
                    PrivateKeyWithHashAlg::new(
                        Arc::new(key_pair),
                        session.best_supported_rsa_hash().await?.flatten(),
                    ),
                )
                .await?;
            if !auth_res.success() {
                anyhow::bail!("Key authentication failed for {}", self.config.name);
            }
        } else if let Some(ref password) = self.config.ssh_password {
            let auth_res = session
                .authenticate_password(&self.config.ssh_user, password.as_str())
                .await?;
            if !auth_res.success() {
                anyhow::bail!("Password authentication failed for {}", self.config.name);
            }
        } else {
            anyhow::bail!(
                "No authentication method configured for {}",
                self.config.name
            );
        }

        info!("[{}] SSH authenticated successfully", self.config.name);
        Ok(session)
    }

    async fn forward(&self, session: &client::Handle<ClientHandler>) -> Result<()> {
        let listen_addr = format!("127.0.0.1:{}", self.config.local_port);
        let listener = TcpListener::bind(&listen_addr).await?;
        info!(
            "[{}] Listening on 127.0.0.1:{} -> {}:{}",
            self.config.name,
            self.config.local_port,
            self.config.remote_host,
            self.config.remote_port
        );

        loop {
            let (stream, peer) = listener.accept().await?;
            info!("[{}] New connection from {}", self.config.name, peer);

            let remote_host = self.config.remote_host.clone();
            let remote_port = self.config.remote_port;
            let name = self.config.name.clone();

            // Open a new channel for each incoming connection
            let channel = session
                .channel_open_direct_tcpip(
                    remote_host.clone(),
                    remote_port as u32,
                    "127.0.0.1",
                    0,
                )
                .await?;

            tokio::spawn(async move {
                if let Err(e) = handle_connection(channel, stream).await {
                    error!("[{}] Connection error: {}", name, e);
                }
            });
        }
    }

    pub async fn run(&self) -> Result<()> {
        loop {
            info!(
                "[{}] Connecting to {}:{}...",
                self.config.name, self.config.ssh_host, self.config.ssh_port
            );
            match self.connect().await {
                Ok(session) => {
                    info!("[{}] Connected, starting port forwarding", self.config.name);
                    if let Err(e) = self.forward(&session).await {
                        error!("[{}] Forward error: {}", self.config.name, e);
                    }
                }
                Err(e) => {
                    error!("[{}] Connection failed: {}", self.config.name, e);
                }
            }
            warn!(
                "[{}] Reconnecting in {} seconds...",
                self.config.name,
                self.reconnect_delay.as_secs()
            );
            tokio::time::sleep(self.reconnect_delay).await;
        }
    }
}

async fn handle_connection(
    mut channel: Channel<Msg>,
    mut local_stream: TcpStream,
) -> Result<()> {
    let mut stream_closed = false;
    let mut buf = vec![0u8; 65536];

    loop {
        tokio::select! {
            r = local_stream.read(&mut buf), if !stream_closed => {
                match r {
                    Ok(0) => {
                        stream_closed = true;
                        channel.eof().await?;
                    }
                    Ok(n) => {
                        channel.data(&buf[..n]).await?;
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            Some(msg) = channel.wait() => {
                match msg {
                    ChannelMsg::Data { ref data } => {
                        local_stream.write_all(data).await?;
                    }
                    ChannelMsg::Eof => {
                        if !stream_closed {
                            channel.eof().await?;
                        }
                        break;
                    }
                    ChannelMsg::WindowAdjusted { .. } => {}
                    _ => {}
                }
            }
        }
    }

    Ok(())
}
