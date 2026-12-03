
use crate::error::{AppError, Result};
use crate::instances::Instance;
use crate::minecraft::nbt::{self, NbtValue};
use crate::state::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub name: String,
    pub ip: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default = "default_true")]
    pub accept_textures: bool,
    #[serde(default)]
    pub hidden: bool,
}

fn default_true() -> bool {
    true
}

fn servers_file(instance: &Instance, paths: &Paths) -> std::path::PathBuf {
    instance.game_dir(paths).join("servers.dat")
}

pub fn list_servers(instance: &Instance, paths: &Paths) -> Result<Vec<ServerEntry>> {
    let file = servers_file(instance, paths);
    if !file.is_file() {
        return Ok(Vec::new());
    }
    let root = nbt::read_nbt_file(&file)?;
    let Some(list) = root.get("servers").and_then(|value| value.as_list()) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for item in list {
        let Some(compound) = item.as_compound() else {
            continue;
        };
        let name = compound
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("Сервер")
            .to_string();
        let ip = compound
            .get("ip")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        if ip.is_empty() {
            continue;
        }
        let icon = compound
            .get("icon")
            .and_then(|value| value.as_str())
            .filter(|value| !value.is_empty())
            .map(|value| value.to_string());
        let accept_textures = compound
            .get("acceptTextures")
            .and_then(|value| value.as_i64())
            .map(|value| value != 0)
            .unwrap_or(true);
        let hidden = compound
            .get("hidden")
            .and_then(|value| value.as_i64())
            .map(|value| value != 0)
            .unwrap_or(false);
        result.push(ServerEntry {
            name,
            ip,
            icon,
            accept_textures,
            hidden,
        });
    }
    Ok(result)
}

pub fn save_servers(instance: &Instance, paths: &Paths, servers: &[ServerEntry]) -> Result<()> {
    let file = servers_file(instance, paths);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let list: Vec<NbtValue> = servers
        .iter()
        .map(|server| {
            let mut map = BTreeMap::new();
            map.insert("name".to_string(), NbtValue::String(server.name.clone()));
            map.insert("ip".to_string(), NbtValue::String(server.ip.clone()));
            if let Some(icon) = &server.icon {
                if !icon.is_empty() {
                    map.insert("icon".to_string(), NbtValue::String(icon.clone()));
                }
            }
            map.insert(
                "acceptTextures".to_string(),
                NbtValue::Byte(if server.accept_textures { 1 } else { 0 }),
            );
            if server.hidden {
                map.insert("hidden".to_string(), NbtValue::Byte(1));
            }
            NbtValue::Compound(map)
        })
        .collect();

    let mut root = BTreeMap::new();
    root.insert("servers".to_string(), NbtValue::List(list));
    nbt::write_nbt_file(&file, &NbtValue::Compound(root))
}

pub fn upsert_server(
    instance: &Instance,
    paths: &Paths,
    server: &ServerEntry,
    index: Option<usize>,
) -> Result<Vec<ServerEntry>> {
    let mut servers = list_servers(instance, paths)?;
    match index {
        Some(index) if index < servers.len() => servers[index] = server.clone(),
        _ => servers.push(server.clone()),
    }
    save_servers(instance, paths, &servers)?;
    Ok(servers)
}

pub fn delete_server(
    instance: &Instance,
    paths: &Paths,
    index: usize,
) -> Result<Vec<ServerEntry>> {
    let mut servers = list_servers(instance, paths)?;
    if index >= servers.len() {
        return Err(AppError::not_found("Сервер не найден"));
    }
    servers.remove(index);
    save_servers(instance, paths, &servers)?;
    Ok(servers)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub address: String,
    pub online: bool,
    pub motd: Option<String>,
    pub players_online: u32,
    pub players_max: u32,
    pub latency_ms: Option<u64>,
    pub version: Option<String>,
    pub favicon: Option<String>,
    pub error: Option<String>,
}

impl ServerStatus {
    fn offline(address: &str, error: String) -> Self {
        Self {
            address: address.to_string(),
            online: false,
            motd: None,
            players_online: 0,
            players_max: 0,
            latency_ms: None,
            version: None,
            favicon: None,
            error: Some(error),
        }
    }
}

pub async fn ping_server(address: &str) -> Result<ServerStatus> {
    let (host, port) = split_address(address);
    let started = Instant::now();
    let mut status = match timeout(Duration::from_secs(4), ping_inner(&host, port)).await {
        Ok(Ok(mut status)) => {
            status.address = address.to_string();
            status
        }
        Ok(Err(message)) => ServerStatus::offline(address, message),
        Err(_) => ServerStatus::offline(address, "Превышено время ожидания".into()),
    };
    if status.online {
        status.latency_ms = Some(started.elapsed().as_millis() as u64);
    }
    Ok(status)
}

async fn ping_inner(host: &str, port: u16) -> std::result::Result<ServerStatus, String> {
    let mut stream = TcpStream::connect((host, port))
        .await
        .map_err(|error| format!("Не удалось подключиться: {error}"))?;
    let _ = stream.set_nodelay(true);

    let mut handshake = Vec::new();
    write_varint(&mut handshake, 0x00);
    write_varint(&mut handshake, 767);
    write_varint(&mut handshake, host.len() as i32);
    handshake.extend_from_slice(host.as_bytes());
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1);

    let mut framed = Vec::new();
    write_varint(&mut framed, handshake.len() as i32);
    framed.extend_from_slice(&handshake);
    stream
        .write_all(&framed)
        .await
        .map_err(|error| format!("Не удалось отправить запрос: {error}"))?;

    stream
        .write_all(&[0x01, 0x00])
        .await
        .map_err(|error| format!("Не удалось запросить статус: {error}"))?;

    let length = read_varint(&mut stream).await?;
    if length <= 0 || length > 2 * 1024 * 1024 {
        return Err("Некорректный ответ сервера".into());
    }
    let mut data = vec![0u8; length as usize];
    stream
        .read_exact(&mut data)
        .await
        .map_err(|error| format!("Ответ оборвался: {error}"))?;

    let mut cursor = std::io::Cursor::new(&data);
    let packet_id = read_varint_sync(&mut cursor)?;
    if packet_id != 0 {
        return Err("Неожиданный пакет статуса".into());
    }
    let json_length = read_varint_sync(&mut cursor)?;
    if json_length <= 0 {
        return Err("Пустой ответ статуса".into());
    }
    let position = cursor.position() as usize;
    let end = position.saturating_add(json_length as usize);
    if end > data.len() {
        return Err("Ответ статуса повреждён".into());
    }
    let json: serde_json::Value =
        serde_json::from_slice(&data[position..end]).map_err(|error| error.to_string())?;

    let motd = {
        let text = flatten_text(&json["description"]);
        let plain = strip_formatting(&text);
        if plain.trim().is_empty() {
            None
        } else {
            Some(plain)
        }
    };

    Ok(ServerStatus {
        address: String::new(),
        online: true,
        motd,
        players_online: json["players"]["online"].as_u64().unwrap_or(0) as u32,
        players_max: json["players"]["max"].as_u64().unwrap_or(0) as u32,
        latency_ms: None,
        version: json["version"]["name"].as_str().map(|value| value.to_string()),
        favicon: json["favicon"].as_str().map(|value| value.to_string()),
        error: None,
    })
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut value = value as u32;
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

async fn read_varint<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> std::result::Result<i32, String> {
    let mut result: u32 = 0;
    let mut shift = 0;
    loop {
        let mut byte = [0u8; 1];
        reader
            .read_exact(&mut byte)
            .await
            .map_err(|error| format!("Не удалось прочитать ответ: {error}"))?;
        result |= ((byte[0] & 0x7F) as u32) << shift;
        if byte[0] & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err("Слишком длинный VarInt".into());
        }
    }
    Ok(result as i32)
}

fn read_varint_sync<R: std::io::Read>(
    reader: &mut R,
) -> std::result::Result<i32, String> {
    let mut result: u32 = 0;
    let mut shift = 0;
    loop {
        let mut byte = [0u8; 1];
        reader
            .read_exact(&mut byte)
            .map_err(|error| format!("Не удалось прочитать пакет: {error}"))?;
        result |= ((byte[0] & 0x7F) as u32) << shift;
        if byte[0] & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err("Слишком длинный VarInt".into());
        }
    }
    Ok(result as i32)
}

fn flatten_text(value: &serde_json::Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_string();
    }
    let Some(object) = value.as_object() else {
        return String::new();
    };
    let mut out = String::new();
    if let Some(text) = object.get("text").and_then(|text| text.as_str()) {
        out.push_str(text);
    }
    if let Some(extra) = object.get("extra").and_then(|extra| extra.as_array()) {
        for part in extra {
            out.push_str(&flatten_text(part));
        }
    }
    out
}

fn strip_formatting(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            chars.next();
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

pub fn split_address(address: &str) -> (String, u16) {
    let address = address.trim();
    if let Some(rest) = address.strip_prefix('[') {
        if let Some((host, port)) = rest.split_once("]:") {
            return (host.to_string(), port.parse().unwrap_or(25565));
        }
        return (rest.trim_end_matches(']').to_string(), 25565);
    }
    match address.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => {
            (host.to_string(), port.parse().unwrap_or(25565))
        }
        _ => (address.to_string(), 25565),
    }
}
