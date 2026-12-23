pub mod auth;
pub mod backup;
pub mod commands;
pub mod content;
pub mod discord;
pub mod download;
pub mod error;
pub mod instances;
pub mod java;
pub mod loaders;
pub mod logs;
pub mod lunex_account;
pub mod media;
pub mod minecraft;
pub mod process;
pub mod skins_service;
pub mod state;

use state::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

#[derive(Default)]
struct WindowStartup {
    shown: AtomicBool,
}

fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("lunex=info,tauri=warn,tauri_plugin_updater=warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

#[cfg(desktop)]
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let english = app
        .state::<AppState>()
        .settings()
        .language
        .eq_ignore_ascii_case("en");
    let show_label = if english { "Open Lunex" } else { "Открыть Lunex" };
    let quit_label = if english { "Quit" } else { "Выход" };

    let show = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("Lunex")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app, "tray-menu"),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle(), "tray-click");
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn fit_main_window<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    if window.is_maximized().unwrap_or(false) || window.is_fullscreen().unwrap_or(false) {
        return;
    }

    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };

    let area = monitor.work_area();
    let area_pos = area.position;
    let area_size = area.size;
    if area_size.width == 0 || area_size.height == 0 {
        return;
    }

    let outer_size = window
        .outer_size()
        .unwrap_or(tauri::PhysicalSize::new(area_size.width, area_size.height));
    let inner_size = window.inner_size().unwrap_or(outer_size);
    let border_width = outer_size.width.saturating_sub(inner_size.width);
    let border_height = outer_size.height.saturating_sub(inner_size.height);

    let outer_width = outer_size.width.min(area_size.width);
    let outer_height = outer_size.height.min(area_size.height);
    let target_width = outer_width.saturating_sub(border_width).max(1);
    let target_height = outer_height.saturating_sub(border_height).max(1);
    if target_width != inner_size.width || target_height != inner_size.height {
        let _ = window.set_size(tauri::PhysicalSize::new(target_width, target_height));
    }

    let current_pos = window
        .outer_position()
        .unwrap_or(tauri::PhysicalPosition::new(area_pos.x, area_pos.y));
    let max_x = (area_pos.x + area_size.width as i32 - outer_width as i32).max(area_pos.x);
    let max_y = (area_pos.y + area_size.height as i32 - outer_height as i32).max(area_pos.y);
    let x = current_pos.x.clamp(area_pos.x, max_x);
    let y = current_pos.y.clamp(area_pos.y, max_y);
    if x != current_pos.x || y != current_pos.y {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

fn activity_log(line: &str) {
    use std::io::Write;

    let Ok(dir) = crate::state::paths::Paths::default_data_dir() else {
        return;
    };
    let logs = dir.join("logs");
    if std::fs::create_dir_all(&logs).is_err() {
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join("window.log"))
    {
        let _ = writeln!(file, "{stamp} {line}");
    }
}

fn nudge_repaint<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    if window.is_maximized().unwrap_or(false) || window.is_fullscreen().unwrap_or(false) {
        return;
    }
    let Ok(size) = window.inner_size() else {
        return;
    };
    if size.width < 2 || size.height < 2 {
        return;
    }
    let _ = window.set_size(tauri::PhysicalSize::new(size.width - 1, size.height));
    let _ = window.set_size(size);
}

fn apply_window_background<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    let theme = window
        .app_handle()
        .state::<AppState>()
        .settings()
        .theme;
    let dark = match theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => matches!(window.theme(), Ok(tauri::Theme::Dark)),
    };
    // Keep the native window and webview surfaces on the launcher palette so
    // DWM's minimize/close animation never exposes a bright strip.
    let color = if dark {
        tauri::window::Color(18, 18, 18, 255)
    } else {
        tauri::window::Color(244, 248, 241, 255)
    };
    let _ = window.set_background_color(Some(color));
}

fn show_main_window(app: &tauri::AppHandle, reason: &str) {
    let Some(window) = app.get_webview_window("main") else {
        activity_log(&format!("show skipped reason={reason} error=no-window"));
        return;
    };
    let _ = window.set_skip_taskbar(false);
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    fit_main_window(&window);
    apply_window_background(&window);
    let _ = window.show();
    nudge_repaint(&window);
    let _ = window.set_focus();
    let _ = window.eval(
        "if (document.readyState === 'complete' && (!document.getElementById('root') || document.getElementById('root').childElementCount === 0)) { window.location.reload(); }",
    );
    activity_log(&format!("show reason={reason}"));
}

#[tauri::command]
fn show_launcher_window(app: tauri::AppHandle, startup: tauri::State<'_, WindowStartup>) {
    if startup.shown.swap(true, Ordering::SeqCst) {
        activity_log("show command skipped (already shown)");
        return;
    }
    show_main_window(&app, "frontend-ready");
}

#[tauri::command]
fn hide_launcher_window(app: tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.set_skip_taskbar(true);
    let _ = window.minimize();
    activity_log("hide reason=menu");
}

#[tauri::command]
fn restore_launcher_window(app: tauri::AppHandle) {
    show_main_window(&app, "restore-requested");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();

    let app_state = match AppState::initialize() {
        Ok(state) => state,
        Err(error) => {
            eprintln!("Не удалось запустить Lunex: {}", error.log_line());
            std::process::exit(1);
        }
    };

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            show_main_window(app, "single-instance");
            let _ = app.emit("single-instance:args", argv);
        }))
        .plugin(

            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        & !tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .build(),
        )
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(app_state)
        .manage(WindowStartup::default())
        .setup(|app| {
            #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if let Err(error) = app.deep_link().register_all() {
                    tracing::warn!("Не удалось зарегистрировать deep-link: {error}");
                }
            }

            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    let urls: Vec<String> =
                        event.urls().iter().map(|url| url.to_string()).collect();
                    let _ = handle.emit("deep-link:url", urls);
                });
            }

            tracing::info!("Lunex запущен");
            if let Err(error) = setup_tray(app) {
                tracing::warn!("Не удалось создать иконку в трее: {error}");
            }

            media::set_enabled(app.state::<AppState>().settings().music_integration);
            media::start(app.handle().clone());

            if let Some(window) = app.get_webview_window("main") {
                fit_main_window(&window);
                apply_window_background(&window);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main"
                    && window.app_handle().tray_by_id("main-tray").is_some()
                {
                    api.prevent_close();
                    let _ = window.set_skip_taskbar(true);
                    let _ = window.minimize();
                    activity_log("hide reason=close-requested");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            show_launcher_window,
            hide_launcher_window,
            restore_launcher_window,
            commands::app::bootstrap,
            commands::app::get_settings,
            commands::app::save_settings,
            commands::app::get_system_info,
            commands::app::set_data_dir,
            commands::app::open_path,
            commands::app::open_url,
            commands::app::reveal_path,
            commands::app::read_image,
            commands::app::read_text_file,
            commands::app::save_text_file,
            commands::app::save_data_url,
            commands::app::export_diagnostics,
            commands::app::export_launcher_backup,
            commands::app::import_launcher_backup,
            commands::app::clear_cache,
            commands::app::check_integrity,
            commands::app::check_app_update,
            commands::app::install_app_update,
            commands::app::list_app_releases,
            commands::app::install_app_version,
            commands::app::active_account,

            commands::auth::list_accounts,
            commands::auth::create_offline_account,
            commands::auth::rename_offline_account,
            commands::auth::lunex_register,
            commands::auth::lunex_login,
            commands::auth::lunex_gate_status,
            commands::auth::lunex_forgot_password,
            commands::auth::lunex_resend_verification,
            commands::auth::lunex_set_email,
            commands::auth::lunex_logout,
            commands::auth::lunex_account_info,
            commands::auth::lunex_rename,
            commands::auth::lunex_delete_account,
            commands::auth::lunex_sync_accounts,
            commands::auth::lunex_gallery,
            commands::auth::apply_gallery_skin,
            commands::auth::set_active_account,
            commands::auth::remove_account,
            commands::auth::ms_device_start,
            commands::auth::ms_browser_login,
            commands::auth::refresh_account,
            commands::auth::get_skin_data,
            commands::auth::upload_skin,
            commands::auth::apply_skin_data,
            commands::auth::lookup_skin,
            commands::auth::set_cape,
            commands::auth::keyring_available,

            commands::java::list_java,
            commands::java::download_java,
            commands::java::list_runtime_java,
            commands::java::delete_runtime_java,
            commands::java::verify_runtime_java,

            commands::downloads::cancel_downloads,
            commands::downloads::cancel_download,
            commands::downloads::download_status,

            commands::instances::list_instances,
            commands::instances::get_instance,
            commands::instances::create_instance,
            commands::instances::update_instance,
            commands::instances::delete_instance,
            commands::instances::copy_instance,
            commands::instances::instances_disk_usage,
            commands::instances::rename_instance,
            commands::instances::open_instance_folder,
            commands::instances::set_instance_icon,
            commands::instances::set_instance_loader,
            commands::instances::list_groups,
            commands::instances::add_group,
            commands::instances::remove_group,
            commands::instances::rename_group,
            commands::instances::list_mods,
            commands::instances::toggle_mod,
            commands::instances::delete_mod,
            commands::instances::add_mods,
            commands::instances::migrate_mods,
            commands::instances::list_mod_backups,
            commands::instances::create_mod_backup,
            commands::instances::restore_mod_backup,
            commands::instances::delete_mod_backup,
            commands::instances::list_mod_versions,
            commands::instances::rollback_mod_version,
            commands::instances::get_mod_update_state,
            commands::instances::set_mod_update_pref,
            commands::instances::check_mod_updates,
            commands::instances::update_mod,
            commands::instances::update_all_mods,
            commands::instances::update_all_mods_everywhere,
            commands::instances::list_packs,
            commands::instances::toggle_pack,
            commands::instances::delete_pack,
            commands::instances::add_packs,
            commands::instances::list_worlds,
            commands::instances::get_world_details,
            commands::instances::update_world,
            commands::instances::duplicate_world,
            commands::instances::rename_world_folder,
            commands::instances::export_world,
            commands::instances::import_world,
            commands::instances::set_world_icon,
            commands::instances::get_game_options,
            commands::instances::save_game_options,
            commands::instances::apply_game_options_preset,
            commands::instances::reset_game_options,
            commands::instances::backup_world,
            commands::instances::delete_world,
            commands::instances::list_world_backups,
            commands::instances::restore_world_backup,
            commands::instances::delete_world_backup,
            commands::instances::analyze_mods,
            commands::instances::recommend_memory,
            commands::instances::list_servers,
            commands::instances::save_servers,
            commands::instances::upsert_server,
            commands::instances::delete_server,
            commands::instances::ping_server,
            commands::instances::list_screenshots,
            commands::instances::screenshot_thumbnail,
            commands::instances::list_logs,
            commands::instances::read_log,
            commands::instances::delete_log,
            commands::instances::upload_log,
            commands::instances::latest_crash_report,
            commands::instances::export_crash_report,
            commands::instances::scan_other_launchers,
            commands::instances::import_other_instance,

            commands::minecraft::get_version_manifest,
            commands::minecraft::get_version_details,
            commands::minecraft::install_game_version,
            commands::minecraft::get_loader_versions,
            commands::minecraft::launch_instance,
            commands::minecraft::stop_game,
            commands::minecraft::game_status,
            commands::minecraft::quick_join,
            commands::minecraft::install_performance_mods,
            commands::minecraft::repair_instance,

            commands::content::search_content,
            commands::content::get_project,
            commands::content::get_project_versions,
            commands::content::install_content,
            commands::content::install_modpack,
            commands::content::install_modpack_file,
            commands::content::export_modpack,
            commands::content::inspect_modpack,
            commands::content::pickup_downloads,

            commands::media::media_status,
            commands::media::media_control,
            commands::media::media_set_volume,
            commands::media::media_set_muted,
            commands::media::media_seek,
            commands::media::media_select_session,
            commands::media::media_refresh
        ]);

    if let Err(error) = builder.run(tauri::generate_context!()) {
        eprintln!("Критическая ошибка Tauri: {error}");
        std::process::exit(1);
    }
}
