//! 下载任务与下载设置类命令。
use crate::config::download::DownloadSettings;

use std::path::PathBuf;

use crate::config::manager::ConfigManager;

use pcl_core::io::{
    download::{self, DownloadManager, TaskItemReport, tasks},
    net::http::resources::DownloadStats,
};
use pcl_core::minecraft::mod_loader::FabricFamily;

#[tauri::command(rename_all = "snake_case")]
pub async fn download_fabric_installer(
    manager: tauri::State<'_, DownloadManager>,
    family: FabricFamily,
    version: String,
    destination: PathBuf,
    task_id: i32,
    on_event: tauri::ipc::Channel<TaskItemReport>,
) -> Result<(), String> {
    download::download_fabric_installer(
        &manager,
        family,
        version,
        destination,
        task_id,
        super::channel_sink(on_event),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn download_custom_file(
    manager: tauri::State<'_, DownloadManager>,
    url: String,
    destination: PathBuf,
    task_id: i32,
    on_event: tauri::ipc::Channel<TaskItemReport>,
) -> Result<(), String> {
    let url = crate::external::validate(&url)?;
    download::download_custom_file(
        &manager,
        url,
        destination,
        task_id,
        super::channel_sink(on_event),
    )
    .await
}

#[tauri::command]
pub async fn open_custom_download_folder(directory: PathBuf) -> Result<(), String> {
    download::open_custom_download_folder(directory).await
}

#[tauri::command(rename_all = "snake_case")]
pub fn prepare_download_task(task_id: i32) -> Result<(), String> {
    tasks::prepare_download_task(task_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn cancel_download_task(task_id: i32) -> Result<(), String> {
    tasks::cancel_download_task(task_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn release_download_task(task_id: i32) {
    tasks::release_download_task(task_id)
}

#[tauri::command]
pub fn get_download_stats(manager: tauri::State<'_, DownloadManager>) -> DownloadStats {
    manager.stats()
}

#[tauri::command]
pub async fn set_download_settings(
    manager: tauri::State<'_, DownloadManager>,
    settings: DownloadSettings,
) -> Result<DownloadSettings, String> {
    let options = settings.options();
    let http_options = settings.http_options();
    let result = tokio::task::spawn_blocking(move || {
        ConfigManager::instance().update_download_settings(settings)
    })
    .await
    .map_err(|error| error.to_string())??;
    manager.resources().configure(options)?;
    manager.transport().configure_http(http_options);
    Ok(result)
}

#[tauri::command]
pub async fn get_download_settings() -> Option<DownloadSettings> {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .download_settings
        .clone()
}
