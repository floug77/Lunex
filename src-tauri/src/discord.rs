
use crate::state::AppState;
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const DISCORD_CLIENT_ID: &str = "1577292330707198003";

#[cfg(windows)]
type DiscordPipe = tokio::net::windows::named_pipe::NamedPipeClient;
#[cfg(unix)]
type DiscordPipe = tokio::net::UnixStream;

struct Connection {
    pipe: DiscordPipe,
}

async fn connect_pipe(index: u32) -> std::io::Result<DiscordPipe> {
    #[cfg(windows)]
    {
        tokio::net::windows::named_pipe::ClientOptions::new()
            .open(format!(r"\\.\pipe\discord-ipc-{index}"))
    }
    #[cfg(unix)]
    {
        let base = std::env::var("XDG_RUNTIME_DIR")
            .or_else(|_| std::env::var("TMPDIR"))
            .unwrap_or_else(|_| "/tmp".to_string());
        tokio::net::UnixStream::connect(format!("{base}/discord-ipc-{index}")).await
    }
}

impl Connection {
    async fn connect(client_id: &str) -> Option<Self> {
        for index in 0..10 {
            let Ok(pipe) = connect_pipe(index).await else {
                continue;
            };
            let mut connection = Self { pipe };
            if connection.handshake(client_id).await.is_ok() {
                return Some(connection);
            }
        }
        None
    }

    async fn handshake(&mut self, client_id: &str) -> std::io::Result<()> {
        let payload = json!({ "v": 1, "client_id": client_id });
        self.write_frame(0, &payload).await?;
        let _ = self.read_frame().await?;
        Ok(())
    }

    async fn set_activity(&mut self, instance_name: &str) -> std::io::Result<()> {
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": {
                    "details": "Minecraft: Java Edition",
                    "state": format!("Сборка: {instance_name}"),
                    "timestamps": { "start": chrono::Utc::now().timestamp_millis() }
                }
            },
            "nonce": uuid::Uuid::new_v4().to_string()
        });
        self.write_frame(1, &payload).await
    }

    async fn clear(&mut self) -> std::io::Result<()> {
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": null },
            "nonce": uuid::Uuid::new_v4().to_string()
        });
        self.write_frame(1, &payload).await
    }

    async fn write_frame(
        &mut self,
        opcode: u32,
        payload: &serde_json::Value,
    ) -> std::io::Result<()> {
        let body = serde_json::to_vec(payload)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        let mut header = [0u8; 8];
        header[..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..].copy_from_slice(&(body.len() as u32).to_le_bytes());
        self.pipe.write_all(&header).await?;
        self.pipe.write_all(&body).await?;
        self.pipe.flush().await
    }

    async fn read_frame(&mut self) -> std::io::Result<(u32, Vec<u8>)> {
        let mut header = [0u8; 8];
        tokio::time::timeout(Duration::from_secs(5), self.pipe.read_exact(&mut header))
            .await
            .map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::TimedOut, "Discord IPC timeout")
            })??;
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let length =
            u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if length > 1024 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Discord IPC frame too large",
            ));
        }
        let mut body = vec![0u8; length];
        tokio::time::timeout(Duration::from_secs(5), self.pipe.read_exact(&mut body))
            .await
            .map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::TimedOut, "Discord IPC timeout")
            })??;
        Ok((opcode, body))
    }
}

pub async fn run_presence(app: AppHandle, client_id: String, instance_name: String) {
    let Some(mut connection) = Connection::connect(&client_id).await else {
        tracing::debug!("Discord не запущен или IPC недоступен");
        return;
    };
    if connection.set_activity(&instance_name).await.is_err() {
        return;
    }
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let running = {
            let state = app.state::<AppState>();
            state.game.is_running()
        };
        if !running {
            break;
        }
    }
    let _ = connection.clear().await;
}
