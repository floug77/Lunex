
use crate::auth;
use crate::error::{AppError, Result};
use crate::instances;
use crate::java;
use crate::loaders::{self, LoaderVersion};
use crate::minecraft::arguments::split_args;
use crate::minecraft::install::install_version;
use crate::minecraft::launch::{launch_game, LaunchAuth, LaunchRequest};
use crate::minecraft::manifest::{self, VersionManifest};
use crate::state::AppState;
use serde::Serialize;
use std::path::Path;
use std::process::Stdio;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDetails {
    pub id: String,
    pub kind: Option<String>,
    pub main_class: Option<String>,
    pub inherits_from: Option<String>,
    pub assets: Option<String>,
    pub release_time: Option<String>,
    pub java_major: Option<u32>,
    pub library_count: usize,
    pub has_client: bool,
    pub modern_arguments: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub version_id: String,
    pub base_id: String,
    pub java_major: u32,
    pub libraries: usize,
    pub assets: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    pub running: bool,
    pub instance_id: Option<String>,
    pub pid: u32,
}

#[tauri::command]
pub async fn get_version_manifest(state: State<'_, AppState>) -> Result<VersionManifest> {
    manifest::fetch_manifest(&state.client(), &state.paths()).await
}

#[tauri::command]
pub async fn get_version_details(
    state: State<'_, AppState>,
    version_id: String,
) -> Result<VersionDetails> {
    let json = manifest::fetch_version_json(
        &state.client(),
        &state.paths(),
        &version_id,
        None,
    )
    .await?;
    Ok(VersionDetails {
        id: json.id,
        kind: json.kind,
        main_class: json.main_class,
        inherits_from: json.inherits_from,
        assets: json.assets,
        release_time: json.release_time,
        java_major: json.java_version.as_ref().map(|java| java.major_version),
        library_count: json.libraries.len(),
        has_client: json
            .downloads
            .as_ref()
            .and_then(|downloads| downloads.client.as_ref())
            .is_some(),
        modern_arguments: json.arguments.is_some(),
    })
}

#[tauri::command]
pub async fn install_game_version(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    instance_id: Option<String>,
) -> Result<InstallResult> {
    let paths = state.paths();
    let settings = state.settings();
    let game_dir = match instance_id.as_deref() {
        Some(id) => Some(instances::load_instance(&paths, id)?.game_dir(&paths)),
        None => None,
    };
    let resolved = install_version(
        &app,
        &state.client(),
        &state.downloads,
        &paths,
        &settings,
        &version_id,
        game_dir.as_deref(),
    )
    .await?;
    let java_major = java::required_java(&resolved, &version_id);
    Ok(InstallResult {
        version_id: resolved.id,
        base_id: resolved.base_id,
        java_major,
        libraries: resolved.libraries.len(),
        assets: resolved.assets,
    })
}

#[tauri::command]
pub async fn get_loader_versions(
    state: State<'_, AppState>,
    kind: String,
    game_version: String,
) -> Result<Vec<LoaderVersion>> {
    loaders::list_loader_versions(&state.client(), &kind, &game_version).await
}

#[tauri::command]
pub fn game_status(state: State<'_, AppState>) -> Result<GameStatus> {
    Ok(GameStatus {
        running: state.game.is_running(),
        instance_id: state.game.current_instance(),
        pid: state.game.pid.load(std::sync::atomic::Ordering::SeqCst),
    })
}

#[tauri::command]
pub fn stop_game(state: State<'_, AppState>) -> Result<()> {
    state.game.stop()
}

#[tauri::command]
pub async fn launch_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    quick_join: Option<String>,
    safe_mode: Option<bool>,
) -> Result<u32> {
    let target = quick_join
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| instances::servers::split_address(&value));
    launch_internal(app, state.inner(), instance_id, target, safe_mode.unwrap_or(false)).await
}

#[tauri::command]
pub async fn quick_join(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    server_index: Option<usize>,
    address: Option<String>,
) -> Result<u32> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let target = match address.filter(|value| !value.trim().is_empty()) {
        Some(address) => instances::servers::split_address(&address),
        None => {
            let servers = instances::servers::list_servers(&instance, &paths)?;
            let index = server_index.unwrap_or(0);
            let server = servers.get(index).ok_or_else(|| {
                AppError::not_found("В списке серверов нет записи с таким номером")
            })?;
            instances::servers::split_address(&server.ip)
        }
    };
    launch_internal(app, state.inner(), instance_id, Some(target), false).await
}

async fn launch_internal(
    app: AppHandle,
    state: &AppState,
    instance_id: String,
    quick_join: Option<(String, u16)>,
    safe_mode: bool,
) -> Result<u32> {
    if state.game.is_running() {
        let current = state.game.current_instance().unwrap_or_default();
        return Err(AppError::new(
            "already_running",
            format!("Игра уже запущена (сборка {current}). Остановите её перед новым запуском."),
        ));
    }

    let paths = state.paths();
    let settings = state.settings();
    let instance = instances::load_instance(&paths, &instance_id)?;
    let game_dir = instance.game_dir(&paths);
    crate::minecraft::launch::recover_safe_mode(&game_dir);
    instances::ensure_layout(&paths, &instance.id)?;

    if let Err(error) = crate::minecraft::options::prepare_options(&game_dir, &settings.language) {
        tracing::warn!("Не удалось подготовить options.txt: {}", error.log_line());
    }

    let account_id = settings.active_account.clone().ok_or_else(|| {
        AppError::new(
            "no_account",
            "Сначала добавьте аккаунт на вкладке «Аккаунты» — без него игра не запустится.",
        )
    })?;
    let session = auth::ensure_session(state, &account_id).await?;
    let is_offline = session.account.kind == "offline";
    let xuid = session.tokens.as_ref().and_then(|tokens| tokens.xuid.clone());
    let client_id = session
        .tokens
        .as_ref()
        .map(|tokens| tokens.client_id.clone())
        .filter(|value| !value.is_empty());
    let auth = LaunchAuth {
        username: session.account.username.clone(),
        uuid: session.account.uuid.clone(),
        access_token: session.access_token.clone(),
        user_type: if is_offline { "legacy" } else { "msa" }.to_string(),
        xuid,
        client_id,
    };

    let mut lunex_service: Option<String> = None;
    let mut lunex_available = false;
    let mut skin_agent: Option<crate::minecraft::launch::SkinAgent> = None;

    if is_offline && settings.lunex_skins {
        if let Some(url) = crate::skins_service::resolve(&state.client(), &settings).await {
            lunex_service = Some(url.clone());
            if crate::skins_service::is_reachable(&state.client(), &url).await {
                lunex_available = true;
                match crate::skins_service::ensure_agent(&state.client(), &paths).await {
                    Ok(jar) => {
                        skin_agent = Some(crate::minecraft::launch::SkinAgent { jar, api: url });
                    }
                    Err(error) => {
                        tracing::warn!("authlib-injector: {}", error.log_line());
                    }
                }
            } else {
                tracing::warn!("Lunex Skins недоступен: {url}");
            }
        }
    }

    if is_offline {
        let skin_file = crate::commands::auth::local_skin_file(&paths, &account_id);
        let active_lunex = if lunex_available {
            lunex_service.as_deref()
        } else {
            None
        };
        if !instance.loader.is_vanilla() {
            if let Err(error) = crate::commands::auth::sync_offline_skin_for_instance(
                &skin_file,
                &game_dir,
                &session.account.username,
                active_lunex,
            ) {
                tracing::warn!("Не удалось обновить локальный скин: {}", error.log_line());
            }
        }
        if lunex_available {
            if let Some(url) = &lunex_service {
                let lunex_session =
                    crate::lunex_account::load_session(&paths, &session.account.id);
                if let Err(error) = crate::skins_service::ensure_published(
                    &state.client(),
                    &paths,
                    url,
                    &session.account.username,
                    &session.account.skin_model,
                    &skin_file,
                    lunex_session.as_deref(),
                )
                .await
                {
                    tracing::warn!("Публикация скина: {}", error.log_line());
                }
            }
        }
    }

    if instance.settings.auto_backup_saves {
        let backup_instance = instance.clone();
        let backup_paths = paths.clone();
        let keep = instance.settings.backup_keep.max(1) as usize;
        let _ = app.emit(
            "task:progress",
            serde_json::json!({
                "id": "auto-backup",
                "title": "Резервная копия миров",
                "message": "Архивируем сохранения…",
                "progress": 0.0
            }),
        );
        let backup = tokio::task::spawn_blocking(move || {
            let created =
                crate::instances::worlds::backup_all_worlds(&backup_instance, &backup_paths)?;
            crate::instances::worlds::prune_auto_backups(
                &backup_instance,
                &backup_paths,
                keep,
            )?;
            Ok::<Option<String>, AppError>(created)
        })
        .await;
        match backup {
            Ok(Ok(Some(path))) => {
                use tauri_plugin_notification::NotificationExt;
                tracing::info!("Авто-бэкап миров создан: {path}");
                let name = path
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("backup.zip")
                    .to_string();
                let _ = app
                    .notification()
                    .builder()
                    .title("Lunex")
                    .body(format!("Резервная копия миров создана: {name}"))
                    .show();
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => tracing::warn!("Авто-бэкап миров: {}", error.log_line()),
            Err(error) => tracing::warn!("Авто-бэкап миров: {error}"),
        }
        let _ = app.emit(
            "task:progress",
            serde_json::json!({
                "id": "auto-backup",
                "title": "Резервная копия миров",
                "message": "Готово",
                "progress": 1.0
            }),
        );
    }

    let resolved = install_version(
        &app,
        &state.client(),
        &state.downloads,
        &paths,
        &settings,
        &instance.version_id,
        Some(&game_dir),
    )
    .await?;

    let required = java::required_java(&resolved, &instance.game_version);
    let java_path = java::ensure_java(
        &app,
        &state.client(),
        &paths,
        &settings,
        required,
        Some(&instance.settings.java_path),
    )
    .await?;

    if !instance.settings.pre_launch.trim().is_empty() {
        run_hook(
            &app,
            &instance.id,
            &instance.settings.pre_launch,
            &game_dir,
            "pre",
        )
        .await?;
    }

    let logging_file = resolved
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
        .map(|client| {
            paths
                .assets()
                .join("log_configs")
                .join(format!("{}.xml", client.file.id))
        })
        .filter(|path| path.is_file());

    let memory_max = instance.settings.memory_max_mb.max(512);
    let memory_min = instance.settings.memory_min_mb.min(memory_max);
    let mut request = LaunchRequest {
        instance_id: instance.id.clone(),
        instance_name: instance.name.clone(),
        instance_dir: instance.dir(&paths),
        game_dir: game_dir.clone(),
        version_id: instance.version_id.clone(),
        memory_min_mb: memory_min,
        memory_max_mb: memory_max,
        jvm_preset: instance.settings.performance_preset.clone(),
        jvm_args: split_args(&instance.settings.jvm_args),
        game_args: split_args(&instance.settings.game_args),
        java_path,
        width: instance.settings.width,
        height: instance.settings.height,
        fullscreen: instance.settings.fullscreen,
        quick_join,
        auth,
        logging_file,
        skin_agent,
        restore_dirs: Vec::new(),
    };

    let mut restore_dirs = Vec::new();
    if safe_mode {
        restore_dirs = crate::minecraft::launch::enable_safe_mode(&game_dir);
        tracing::info!("Безопасный запуск: отключено папок {}", restore_dirs.len());
    }
    request.restore_dirs = restore_dirs.clone();

    let pid = match launch_game(app.clone(), state, &paths, &resolved, request).await {
        Ok(pid) => pid,
        Err(error) => {
            crate::minecraft::launch::restore_safe_mode(&restore_dirs);
            return Err(error);
        }
    };

    if let Some(window) = app.get_webview_window("main") {
        if settings.close_on_launch {
            let _ = window.close();
        } else if settings.minimize_on_launch {
            let _ = window.minimize();
        }
    }

    if settings.discord_rpc {
        let presence_app = app.clone();
        let client_id = crate::discord::DISCORD_CLIENT_ID.to_string();
        let name = instance.name.clone();
        tokio::spawn(async move {
            crate::discord::run_presence(presence_app, client_id, name).await;
        });
    }

    let post_launch = instance.settings.post_launch.trim().to_string();
    if !post_launch.is_empty() {
        let post_app = app.clone();
        let post_instance = instance.id.clone();
        let post_dir = game_dir.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                let running = {
                    let state = post_app.state::<AppState>();
                    state.game.is_running()
                };
                if !running {
                    break;
                }
            }
            if let Err(error) = run_hook(
                &post_app,
                &post_instance,
                &post_launch,
                &post_dir,
                "post",
            )
            .await
            {
                tracing::warn!("Команда после запуска: {}", error.log_line());
            }
        });
    }

    Ok(pid)
}

#[tauri::command]
pub async fn repair_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<InstallResult> {
    let paths = state.paths();
    let settings = state.settings();
    let mut instance = instances::load_instance(&paths, &instance_id)?;
    let game_dir = instance.game_dir(&paths);
    instances::ensure_layout(&paths, &instance.id)?;

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "repair",
            "title": "Починка сборки",
            "message": "Проверка загрузчика",
            "progress": 0.05
        }),
    );

    if !instance.loader.is_vanilla() {
        let loader_version = crate::loaders::resolve_loader_version(
            &state.client(),
            &instance.loader.kind,
            &instance.game_version,
            &instance.loader.version,
        )
        .await?;
        instance.loader.version = loader_version.clone();
        let version_id = crate::loaders::install_loader(
            &app,
            state.inner(),
            &paths,
            &settings,
            &instance.loader.kind,
            &instance.game_version,
            &loader_version,
            &game_dir,
        )
        .await?;
        instance.version_id = version_id;
    }

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "repair",
            "title": "Починка сборки",
            "message": "Проверка клиента, библиотек и ресурсов",
            "progress": 0.3
        }),
    );

    let resolved = install_version(
        &app,
        &state.client(),
        &state.downloads,
        &paths,
        &settings,
        &instance.version_id,
        Some(&game_dir),
    )
    .await?;
    if instance.version_id != resolved.id {
        instance.version_id = resolved.id.clone();
    }
    instances::save_instance(&paths, &instance)?;

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "repair",
            "title": "Починка сборки",
            "message": "Готово",
            "progress": 1.0
        }),
    );
    let _ = app.emit("instances:changed", ());

    Ok(InstallResult {
        version_id: resolved.id.clone(),
        base_id: resolved.base_id.clone(),
        java_major: java::required_java(&resolved, &instance.game_version),
        libraries: resolved.libraries.len(),
        assets: resolved.assets.clone(),
    })
}

#[tauri::command]
pub async fn install_performance_mods(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<crate::content::InstallOutcome> {
    let paths = state.paths();
    let instance = instances::load_instance(&paths, &instance_id)?;
    if instance.loader.is_vanilla() {
        return Err(AppError::new(
            "vanilla_loader",
            "Моды производительности требуют Fabric, Quilt, Forge или NeoForge. Сначала смените загрузчик сборки.",
        ));
    }
    let slugs = crate::minecraft::optimize::recommended_mods(&instance.loader.kind);
    if slugs.is_empty() {
        return Err(AppError::new(
            "no_perf_mods",
            "Для этого загрузчика нет готового набора модов производительности.",
        ));
    }

    let settings = state.settings();
    let http = state.client();
    let provider = crate::content::provider(&http, &settings, "modrinth")?;

    let mut outcome = crate::content::InstallOutcome {
        installed: Vec::new(),
        manual: Vec::new(),
        skipped: Vec::new(),
    };
    let total = slugs.len();

    for (index, slug) in slugs.iter().enumerate() {
        let _ = app.emit(
            "task:progress",
            serde_json::json!({
                "id": "perf-mods",
                "title": "Моды производительности",
                "message": format!("Установка {slug}…"),
                "progress": index as f64 / total as f64
            }),
        );
        let project_id = match provider.project(slug).await {
            Ok(project) => project.project.id,
            Err(error) => {
                outcome
                    .skipped
                    .push(format!("{slug}: {}", error.log_line()));
                continue;
            }
        };
        match crate::content::install_project(
            &app,
            state.inner(),
            &instance,
            &paths,
            "modrinth",
            &project_id,
            None,
            "mod",
            None,
        )
        .await
        {
            Ok(result) => {
                outcome.installed.extend(result.installed);
                outcome.manual.extend(result.manual);
                outcome.skipped.extend(result.skipped);
            }
            Err(error) => {
                outcome
                    .skipped
                    .push(format!("{slug}: {}", error.log_line()));
            }
        }
    }

    let _ = app.emit(
        "task:progress",
        serde_json::json!({
            "id": "perf-mods",
            "title": "Моды производительности",
            "message": format!("Готово: установлено {}", outcome.installed.len()),
            "progress": 1.0
        }),
    );
    let _ = app.emit("mods:changed", &instance_id);
    Ok(outcome)
}

async fn run_hook(
    app: &AppHandle,
    instance_id: &str,
    command: &str,
    cwd: &Path,
    phase: &str,
) -> Result<()> {
    if command.trim().is_empty() {
        return Ok(());
    }
    let mut process = if cfg!(windows) {
        let mut cmd = tokio::process::Command::new("cmd");
        cmd.arg("/C").arg(command);
        cmd
    } else {
        let mut cmd = tokio::process::Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    };
    process
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::process::hide_console(&mut process);
    let output = process.output().await.map_err(|e| {
        AppError::new(
            "hook",
            format!("Не удалось выполнить команду ({phase}): {e}"),
        )
    })?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for line in text.lines().filter(|line| !line.trim().is_empty()).take(200) {
        let _ = app.emit(
            "game:log",
            serde_json::json!({
                "instanceId": instance_id,
                "line": format!("[Lunex/{phase}] {line}"),
                "level": "info"
            }),
        );
    }
    if !output.status.success() && phase == "pre" {
        return Err(AppError::new(
            "hook",
            format!(
                "Команда перед запуском завершилась с кодом {:?}",
                output.status.code()
            ),
        ));
    }
    Ok(())
}
