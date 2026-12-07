
use crate::auth::offline::normalize_uuid;
use crate::auth::storage::StoredTokens;
use crate::error::{AppError, Result};
use crate::state::db::AccountRecord;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::time::Duration;

const DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const AUTHORIZE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const SCOPE: &str = "XboxLive.signin offline_access";
const XBOX_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const MC_SKIN_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const MC_CAPES_URL: &str = "https://api.minecraftservices.com/minecraft/profile/capes";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skin {
    pub id: String,
    pub state: String,
    pub url: String,
    pub variant: String,
    #[serde(default)]
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cape {
    pub id: String,
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<Skin>,
    #[serde(default)]
    pub capes: Vec<Cape>,
}

impl MinecraftProfile {
    pub fn active_skin(&self) -> Option<&Skin> {
        self.skins
            .iter()
            .find(|skin| skin.state.eq_ignore_ascii_case("ACTIVE"))
            .or_else(|| self.skins.first())
    }

    pub fn skin_url(&self) -> Option<String> {
        self.active_skin().map(|skin| skin.url.clone())
    }
}

#[derive(Debug, Clone)]
pub struct LoginResult {
    pub account: AccountRecord,
    pub tokens: StoredTokens,
    pub profile: MinecraftProfile,
}

pub fn resolve_client_id(settings_client_id: &str) -> Result<String> {
    if !settings_client_id.trim().is_empty() {
        return Ok(settings_client_id.trim().to_string());
    }
    if let Ok(value) = std::env::var("LUNEX_MS_CLIENT_ID") {
        if !value.trim().is_empty() {
            return Ok(value.trim().to_string());
        }
    }
    Err(AppError::new(
        "client_id_missing",
        "Не задан Microsoft Client ID. Создайте приложение в Azure Portal (Mobile and desktop applications), включите публичные клиентские потоки и укажите Client ID в настройках.",
    ))
}

pub async fn start_device_code(
    http: &reqwest::Client,
    client_id: &str,
) -> Result<DeviceCodeInfo> {
    let params = [("client_id", client_id), ("scope", SCOPE)];
    let response = http
        .post(DEVICE_CODE_URL)
        .form(&params)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось начать вход Microsoft", e))?;
    let status = response.status();
    let value: serde_json::Value = response.json().await?;
    if !status.is_success() {
        let description = value["error_description"]
            .as_str()
            .unwrap_or("Проверьте Client ID и настройки приложения в Azure");
        return Err(AppError::new(
            "ms_device_start",
            format!("Microsoft отклонил запрос: {description}"),
        ));
    }
    Ok(DeviceCodeInfo {
        device_code: value["device_code"].as_str().unwrap_or_default().to_string(),
        user_code: value["user_code"].as_str().unwrap_or_default().to_string(),
        verification_uri: value["verification_uri"]
            .as_str()
            .unwrap_or("https://microsoft.com/link")
            .to_string(),
        expires_in: value["expires_in"].as_u64().unwrap_or(900),
        interval: value["interval"].as_u64().unwrap_or(5),
        message: value["message"].as_str().unwrap_or_default().to_string(),
    })
}

pub async fn wait_for_device_login(
    http: &reqwest::Client,
    client_id: &str,
    device_code: &str,
    interval: u64,
    expires_in: u64,
) -> Result<LoginResult> {
    let deadline = std::time::Instant::now() + Duration::from_secs(expires_in);
    let mut interval = interval.max(1);

    loop {
        if std::time::Instant::now() > deadline {
            return Err(AppError::new(
                "device_expired",
                "Время ожидания кода истекло. Начните вход заново.",
            ));
        }
        tokio::time::sleep(Duration::from_secs(interval)).await;

        let params = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id),
            ("device_code", device_code),
        ];
        let response = http
            .post(TOKEN_URL)
            .form(&params)
            .send()
            .await
            .map_err(|e| AppError::http("Ожидание подтверждения входа", e))?;
        let status = response.status();
        let value: serde_json::Value = response.json().await?;

        if status.is_success() {
            let access = value["access_token"]
                .as_str()
                .ok_or_else(|| AppError::auth("ms_token", "Microsoft не вернул access token"))?;
            let refresh = value["refresh_token"]
                .as_str()
                .ok_or_else(|| AppError::auth("ms_token", "Microsoft не вернул refresh token"))?;
            return complete_login(http, client_id, access, refresh).await;
        }

        match value["error"].as_str().unwrap_or_default() {
            "authorization_pending" => continue,
            "slow_down" => {
                interval += 5;
                continue;
            }
            "authorization_declined" => {
                return Err(AppError::new(
                    "declined",
                    "Вход отменён на странице Microsoft.",
                ))
            }
            "expired_token" | "bad_verification_code" => {
                return Err(AppError::new(
                    "device_expired",
                    "Код устарел. Начните вход заново.",
                ))
            }
            other => {
                let description = value["error_description"]
                    .as_str()
                    .unwrap_or(other);
                return Err(AppError::auth(
                    "ms_token",
                    format!("Ошибка входа Microsoft: {description}"),
                ));
            }
        }
    }
}

pub async fn refresh_login(
    http: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<LoginResult> {
    let params = [
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token),
        ("scope", SCOPE),
    ];
    let response = http
        .post(TOKEN_URL)
        .form(&params)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось обновить токен Microsoft", e))?;
    let status = response.status();
    let value: serde_json::Value = response.json().await?;
    if !status.is_success() {
        let code = value["error"].as_str().unwrap_or("invalid_grant");
        return Err(AppError::new(
            "reauth_required",
            format!(
                "Сессия аккаунта истекла ({code}). Войдите в аккаунт Microsoft заново."
            ),
        ));
    }
    let access = value["access_token"]
        .as_str()
        .ok_or_else(|| AppError::auth("ms_token", "Нет access token в ответе"))?;
    let new_refresh = value["refresh_token"]
        .as_str()
        .unwrap_or(refresh_token);
    complete_login(http, client_id, access, new_refresh).await
}

async fn complete_login(
    http: &reqwest::Client,
    client_id: &str,
    ms_access_token: &str,
    refresh_token: &str,
) -> Result<LoginResult> {
    let xbox_payload = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let response = http
        .post(XBOX_AUTH_URL)
        .json(&xbox_payload)
        .send()
        .await
        .map_err(|e| AppError::http("Xbox Live недоступен", e))?;
    let status = response.status();
    let xbox: serde_json::Value = response.json().await?;
    if !status.is_success() {
        return Err(AppError::auth(
            "xbox_auth",
            format!(
                "Xbox Live отклонил вход: {}",
                xbox["Message"].as_str().unwrap_or("неизвестная ошибка")
            ),
        ));
    }
    let xbox_token = xbox["Token"]
        .as_str()
        .ok_or_else(|| AppError::auth("xbox_auth", "Xbox Live не вернул токен"))?;
    let uhs = xbox["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or_else(|| AppError::auth("xbox_auth", "Xbox Live не вернул идентификатор пользователя"))?;

    let xsts_payload = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbox_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let response = http
        .post(XSTS_URL)
        .json(&xsts_payload)
        .send()
        .await
        .map_err(|e| AppError::http("XSTS недоступен", e))?;
    let status = response.status();
    let xsts: serde_json::Value = response.json().await?;
    if !status.is_success() {
        return Err(map_xsts_error(&xsts));
    }
    let xsts_token = xsts["Token"]
        .as_str()
        .ok_or_else(|| AppError::auth("xsts", "XSTS не вернул токен"))?;
    let xuid = xsts["DisplayClaims"]["xui"][0]["xid"]
        .as_str()
        .map(|value| value.to_string());

    let login_payload = serde_json::json!({
        "identityToken": format!("XBL3.0 x={uhs};{xsts_token}")
    });
    let response = http
        .post(MC_LOGIN_URL)
        .json(&login_payload)
        .send()
        .await
        .map_err(|e| AppError::http("Minecraft Services недоступен", e))?;
    let status = response.status();
    let login: serde_json::Value = response.json().await?;
    if !status.is_success() {
        return Err(AppError::auth(
            "mc_login",
            format!(
                "Minecraft Services отклонил вход: {}",
                login["errorMessage"]
                    .as_str()
                    .or_else(|| login["error"].as_str())
                    .unwrap_or("попробуйте позже")
            ),
        ));
    }
    let access_token = login["access_token"]
        .as_str()
        .ok_or_else(|| AppError::auth("mc_login", "Нет access token Minecraft"))?;
    let expires_in = login["expires_in"].as_i64().unwrap_or(86_400);
    let expires_at = chrono::Utc::now().timestamp() + expires_in - 60;

    let entitlements = http
        .get(MC_ENTITLEMENTS_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось проверить покупку игры", e))?;
    if entitlements.status().is_success() {
        let value: serde_json::Value = entitlements.json().await?;
        let has_game = value["items"]
            .as_array()
            .map(|items| {
                items.iter().any(|item| {
                    item["name"]
                        .as_str()
                        .map(|name| name.starts_with("product_minecraft") || name.starts_with("game_minecraft"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if !has_game {
            return Err(AppError::new(
                "not_purchased",
                "На этом аккаунте не найдена Minecraft: Java Edition. Проверьте покупку или войдите другим аккаунтом.",
            ));
        }
    }

    let response = http
        .get(MC_PROFILE_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::http("Не удалось получить профиль Minecraft", e))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::new(
            "no_profile",
            "У аккаунта нет профиля Minecraft: Java Edition. Создайте профиль в лаунчере Minecraft или проверьте покупку.",
        ));
    }
    if !response.status().is_success() {
        return Err(AppError::auth(
            "profile",
            format!("Minecraft не вернул профиль (HTTP {})", response.status()),
        ));
    }
    let profile: MinecraftProfile = response.json().await?;
    let uuid = normalize_uuid(&profile.id);
    let now = chrono::Utc::now().timestamp();
    let skin_model = profile
        .active_skin()
        .map(|skin| {
            if skin.variant.eq_ignore_ascii_case("SLIM") {
                "slim"
            } else {
                "classic"
            }
        })
        .unwrap_or("classic")
        .to_string();

    let account = AccountRecord {
        id: uuid.clone(),
        username: profile.name.clone(),
        uuid,
        kind: "microsoft".into(),
        skin_model,
        created_at: now,
        last_used: now,
        lunex_account_id: None,
    };
    let tokens = StoredTokens {
        access_token: access_token.to_string(),
        refresh_token: refresh_token.to_string(),
        expires_at,
        xuid,
        client_id: client_id.to_string(),
        username: profile.name.clone(),
        uuid: account.uuid.clone(),
    };
    Ok(LoginResult {
        account,
        tokens,
        profile,
    })
}

fn map_xsts_error(value: &serde_json::Value) -> AppError {
    let code = value["XErr"].as_i64().unwrap_or(0);
    let message = value["Message"].as_str().unwrap_or("Xbox Live отклонил запрос");
    match code {
        2148916233 => AppError::new(
            "no_xbox_profile",
            "У аккаунта Microsoft нет профиля Xbox. Создайте его на xbox.com, затем повторите вход.",
        ),
        2148916238 => AppError::new(
            "child_account",
            "Аккаунт ребёнка: добавьте его в семейную группу Microsoft и разрешите доступ к Minecraft, либо используйте взрослый аккаунт.",
        ),
        2148916227 => AppError::new(
            "xbox_banned",
            "Аккаунт Xbox заблокирован. Проверьте статус на enforcement.xbox.com.",
        ),
        2148916235 => AppError::new(
            "region_unsupported",
            "Xbox Live недоступен в регионе аккаунта. Смените регион Microsoft или используйте другой аккаунт.",
        ),
        2148916236 | 2148916237 => AppError::new(
            "adult_verification",
            "Требуется подтверждение возраста (взрослый аккаунт). Завершите проверку на account.microsoft.com.",
        ),
        _ => AppError::auth(
            "xsts",
            format!("Xbox Live отклонил запрос (XErr {code}): {message}"),
        ),
    }
}

pub async fn browser_login(
    app: &tauri::AppHandle,
    http: &reqwest::Client,
    client_id: &str,
) -> Result<LoginResult> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .map_err(|e| {
            AppError::new(
                "port_busy",
                format!(
                    "Порт 3000 занят ({e}). Закройте программу, использующую его, или используйте вход по коду."
                ),
            )
        })?;
    let redirect_uri = "http://localhost:3000/callback";

    let verifier = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    use sha2::{Digest, Sha256};
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(Sha256::digest(verifier.as_bytes()));
    let state = uuid::Uuid::new_v4().simple().to_string();

    let auth_url = format!(
        "{AUTHORIZE_URL}?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        urlencoding::encode(client_id),
        urlencoding::encode(redirect_uri),
        urlencoding::encode(SCOPE),
        state,
        challenge
    );
    tauri_plugin_opener::open_url(auth_url, None::<&str>)
        .map_err(|e| AppError::msg(format!("Не удалось открыть браузер: {e}")))?;

    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(300), listener.accept())
        .await
        .map_err(|_| {
            AppError::new(
                "browser_timeout",
                "Браузер не завершил вход за 5 минут. Попробуйте снова или используйте вход по коду.",
            )
        })??;

    let mut buffer = vec![0u8; 8192];
    let read = socket.read(&mut buffer).await.unwrap_or(0);
    let request = String::from_utf8_lossy(&buffer[..read]).to_string();
    let first_line = request.lines().next().unwrap_or_default();
    let path = first_line.split_whitespace().nth(1).unwrap_or("/");

    let mut code: Option<String> = None;
    let mut returned_state: Option<String> = None;
    let mut error: Option<String> = None;
    if let Some(query) = path.split_once('?').map(|(_, q)| q) {
        for pair in query.split('&') {
            let mut parts = pair.splitn(2, '=');
            let key = parts.next().unwrap_or_default();
            let value = urlencoding::decode(parts.next().unwrap_or_default())
                .map(|v| v.to_string())
                .unwrap_or_default();
            match key {
                "code" => code = Some(value),
                "state" => returned_state = Some(value),
                "error" => error = Some(value),
                _ => {}
            }
        }
    }

    let body = if code.is_some() {
        "<html><body style=\"font-family:sans-serif;padding:40px\"><h2>Lunex</h2><p>Вход выполнен. Это окно можно закрыть.</p></body></html>"
    } else {
        "<html><body style=\"font-family:sans-serif;padding:40px\"><h2>Lunex</h2><p>Не удалось войти. Вернитесь в лаунчер.</p></body></html>"
    };
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = socket.write_all(response.as_bytes()).await;
    let _ = socket.flush().await;

    if let Some(error) = error {
        return Err(AppError::auth(
            "browser_denied",
            format!("Вход отменён в браузере ({error})"),
        ));
    }
    if returned_state.as_deref() != Some(state.as_str()) {
        return Err(AppError::auth(
            "browser_state",
            "Проверка безопасности входа не пройдена (state не совпал). Попробуйте снова.",
        ));
    }
    let code = code.ok_or_else(|| AppError::auth("browser_code", "Браузер не вернул код входа"))?;

    let params = [
        ("client_id", client_id),
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier.as_str()),
        ("scope", SCOPE),
    ];
    let response = http.post(TOKEN_URL).form(&params).send().await?;
    let status = response.status();
    let value: serde_json::Value = response.json().await?;
    if !status.is_success() {
        let description = value["error_description"].as_str().unwrap_or("ошибка обмена кода");
        return Err(AppError::auth(
            "browser_token",
            format!("Microsoft отклонил вход: {description}"),
        ));
    }
    let access = value["access_token"]
        .as_str()
        .ok_or_else(|| AppError::auth("browser_token", "Нет access token"))?;
    let refresh = value["refresh_token"]
        .as_str()
        .ok_or_else(|| AppError::auth("browser_token", "Нет refresh token"))?;
    let _ = app;
    complete_login(http, client_id, access, refresh).await
}

pub async fn upload_skin(
    http: &reqwest::Client,
    access_token: &str,
    file_path: &std::path::Path,
    variant: &str,
) -> Result<()> {
    if !file_path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("png"))
        .unwrap_or(false)
    {
        return Err(AppError::new("skin_format", "Скин должен быть PNG-файлом"));
    }
    let bytes = std::fs::read(file_path)
        .map_err(|e| AppError::io("Не удалось прочитать файл скина", e))?;
    let file_name = file_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "skin.png".into());
    upload_skin_bytes_named(http, access_token, bytes, variant, Some(file_name)).await
}

pub async fn upload_skin_bytes(
    http: &reqwest::Client,
    access_token: &str,
    bytes: Vec<u8>,
    variant: &str,
) -> Result<()> {
    upload_skin_bytes_named(http, access_token, bytes, variant, None).await
}

async fn upload_skin_bytes_named(
    http: &reqwest::Client,
    access_token: &str,
    bytes: Vec<u8>,
    variant: &str,
    file_name: Option<String>,
) -> Result<()> {
    if bytes.is_empty() {
        return Err(AppError::new("skin_format", "Файл скина пуст"));
    }
    if bytes.len() > 2 * 1024 * 1024 {
        return Err(AppError::new(
            "skin_too_large",
            "Файл скина слишком большой (максимум 2 МБ)",
        ));
    }
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name(file_name.unwrap_or_else(|| "skin.png".into()))
        .mime_str("image/png")
        .map_err(|e| AppError::msg(format!("Ошибка подготовки файла: {e}")))?;
    let form = reqwest::multipart::Form::new()
        .text("variant", variant.to_string())
        .part("file", part);
    let response = http
        .post(MC_SKIN_URL)
        .bearer_auth(access_token)
        .multipart(form)
        .send()
        .await?;
    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(AppError::new(
            "skin_upload",
            format!("Не удалось загрузить скин: {text}"),
        ));
    }
    Ok(())
}

pub async fn get_capes(http: &reqwest::Client, access_token: &str) -> Result<Vec<Cape>> {
    let response = http
        .get(MC_CAPES_URL)
        .bearer_auth(access_token)
        .send()
        .await?;
    if !response.status().is_success() {
        return Ok(Vec::new());
    }
    let capes: Vec<Cape> = response.json().await.unwrap_or_default();
    Ok(capes)
}

pub async fn set_cape(
    http: &reqwest::Client,
    access_token: &str,
    cape_id: Option<&str>,
) -> Result<()> {
    let response = match cape_id {
        Some(cape_id) => {
            http.put(format!("{MC_CAPES_URL}/active"))
                .bearer_auth(access_token)
                .json(&serde_json::json!({ "capeId": cape_id }))
                .send()
                .await?
        }
        None => {
            http.delete(format!("{MC_CAPES_URL}/active"))
                .bearer_auth(access_token)
                .send()
                .await?
        }
    };
    if !response.status().is_success() {
        return Err(AppError::new(
            "cape",
            format!("Не удалось изменить плащ (HTTP {})", response.status()),
        ));
    }
    Ok(())
}

pub async fn fetch_profile(
    http: &reqwest::Client,
    access_token: &str,
) -> Result<MinecraftProfile> {
    let response = http
        .get(MC_PROFILE_URL)
        .bearer_auth(access_token)
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "profile",
            format!("Не удалось получить профиль (HTTP {})", response.status()),
        ));
    }
    Ok(response.json().await?)
}

pub fn write_debug_response(path: &std::path::Path, body: &str) -> Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(body.as_bytes())?;
    Ok(())
}
