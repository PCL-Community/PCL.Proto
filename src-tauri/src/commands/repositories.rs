use crate::config::{manager::ConfigManager, states::AppState};
use pcl_core::minecraft::instance::{McInstance, folder::McFolder};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

#[tauri::command]
pub async fn get_repositories() -> Vec<McFolder> {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .repositories
        .clone()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn select_repository(repository_index: usize) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().select_repository(repository_index)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_new_repository(
    new_repo_path: String,
    new_repo_name: String,
) -> Result<Vec<McFolder>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().add_repository(&new_repo_name, &PathBuf::from(&new_repo_path))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_instances_in_repository(
    state: State<'_, Arc<Mutex<AppState>>>,
    repository_index: usize,
) -> Result<Vec<McInstance>, String> {
    let repo = state
        .lock()
        .await
        .repositories
        .get(repository_index)
        .cloned()
        .ok_or("Minecraft folder index is out of range")?;
    tauri::async_runtime::spawn_blocking(move || repo.game_instances())
        .await
        .map_err(|error| error.to_string())
}
