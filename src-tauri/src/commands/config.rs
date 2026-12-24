//! 启动器设置类命令：窗口、可见性、版本说明和日志行数。

use crate::config::WindowSettings;
use crate::config::launch_settings::{self, GlobalLaunchPreferences};
use crate::config::manager::{AppState, ConfigManager, valid_loaded_state};
use crate::config::system::SystemPreferences;
use crate::window::LauncherVisibility;

#[tauri::command]
pub async fn get_launch_preferences() -> GlobalLaunchPreferences {
    GlobalLaunchPreferences::from(&*ConfigManager::instance().app_state.lock().await)
}

#[tauri::command]
pub async fn set_launch_preferences(
    preferences: GlobalLaunchPreferences,
) -> Result<GlobalLaunchPreferences, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().update_launch_preferences(preferences)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_system_preferences() -> SystemPreferences {
    SystemPreferences::from(&*ConfigManager::instance().app_state.lock().await)
}

#[tauri::command]
pub async fn set_system_preferences(
    preferences: SystemPreferences,
) -> Result<SystemPreferences, String> {
    ConfigManager::instance()
        .update_async(move |state| {
            preferences.apply(state);
            Ok(preferences)
        })
        .await
}

#[tauri::command]
pub async fn get_window_settings() -> Option<WindowSettings> {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .window_settings
        .clone()
}

#[tauri::command]
pub async fn set_window_settings(settings: WindowSettings) -> Result<WindowSettings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().update_window_settings(settings)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_launcher_visibility() -> LauncherVisibility {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .launcher_visibility
}

#[tauri::command]
pub async fn set_launcher_visibility(mode: LauncherVisibility) -> Result<(), String> {
    ConfigManager::instance()
        .update_async(move |state| {
            state.launcher_visibility = mode;
            Ok(())
        })
        .await
}

#[tauri::command]
pub async fn get_version_info() -> String {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .version_info
        .clone()
}

#[tauri::command]
pub async fn set_version_info(value: String) -> Result<String, String> {
    ConfigManager::instance()
        .update_async(move |state| {
            launch_settings::validate_info(&value)?;
            state.version_info = value.clone();
            Ok(value)
        })
        .await
}

#[tauri::command]
pub async fn get_log_max_lines() -> Option<u32> {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .log_max_lines
}

#[tauri::command]
pub async fn set_log_max_lines(lines: u32) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().update_log_max_lines(lines)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 读取用户放在配置目录下的 `hints.txt`（CE 的 `PCL/hints.txt`），用于启动页「你知道吗」。
#[tauri::command]
pub async fn read_launch_hints() -> Option<String> {
    let path = ConfigManager::instance().config_dir().join("hints.txt");
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).ok()?;
        Some(String::from_utf8_lossy(crate::config::strip_bom(&bytes)).into_owned())
    })
    .await
    .ok()
    .flatten()
}

/// 导出整份 `config.yml`，与 CE「导出设置」一致。
#[tauri::command]
pub async fn export_launcher_settings(path: std::path::PathBuf) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let source = ConfigManager::instance().config_path();
        std::fs::copy(source, &path)
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 覆盖当前 `config.yml` 并重启启动器，与 CE「导入设置」一致。
#[tauri::command]
pub async fn import_launcher_settings(
    app: tauri::AppHandle,
    path: std::path::PathBuf,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        let state: AppState = serde_yaml::from_slice(crate::config::strip_bom(&bytes))
            .map_err(|error| format!("Invalid launcher configuration: {error}"))?;
        if !valid_loaded_state(&state) {
            return Err("Invalid launcher configuration".into());
        }
        super::atomic_copy_file(&path, ConfigManager::instance().config_path())
    })
    .await
    .map_err(|error| error.to_string())??;
    app.restart()
}
