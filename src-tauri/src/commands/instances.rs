use crate::config::{current_instance, manager::ConfigManager, states::AppState};
use pcl_core::{
    io::files::open_directory,
    minecraft::instance::{McInstance, McInstanceFolder},
};
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;

#[tauri::command]
pub async fn get_isolation_default() -> crate::config::isolation::IsolationDefault {
    ConfigManager::instance()
        .app_state
        .lock()
        .await
        .isolation_default
}

#[tauri::command]
pub async fn set_isolation_default(
    value: crate::config::isolation::IsolationDefault,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance()
            .update(|state| crate::config::isolation::set_default(state, value))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_instance_isolation(
    instance_directory: std::path::PathBuf,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().ensure_instance_isolation(&instance_directory)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_instance_isolation(
    instance_directory: std::path::PathBuf,
    value: bool,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().update_instance(&instance_directory, |config| {
            config.set("VersionArgumentIndieV2", value)
        })
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command]
pub async fn open_instance_folder(
    instance_directory: std::path::PathBuf,
    kind: McInstanceFolder,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().ensure_instance_isolation(&instance_directory)?;
        let state = ConfigManager::instance().app_state.blocking_lock();
        let instance =
            current_instance(&state, &instance_directory).map_err(|error| error.to_string())?;
        let game_directory = crate::config::isolation::directory(instance)?;
        let directory = pcl_core::minecraft::instance::prepare_shortcut_directory(
            instance,
            &game_directory,
            kind,
        )
        .map_err(|error| error.to_string())?;
        open_directory(&directory)
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command(rename_all = "snake_case")]
pub async fn instance_folder_action(
    repository_index: usize,
    instance_name: String,
    instance_directory: std::path::PathBuf,
    delete: bool,
) -> Result<(), String> {
    pcl_core::io::files::validate_file_name(&instance_name).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let manager = ConfigManager::instance();
        let repo = manager
            .app_state
            .blocking_lock()
            .repositories
            .get(repository_index)
            .cloned()
            .ok_or("Minecraft folder index is out of range")?;
        let instance = repo
            .game_instance_named(&instance_name)
            .ok_or("Minecraft instance was not found")?;
        if instance.directory != instance_directory {
            return Err("Minecraft folder changed; try again".into());
        }
        if !delete {
            let path = repo.verify_instance_directory(&instance)?;
            return open_directory(&path);
        }
        repo.delete_instance(&instance)?;
        manager.update(|state| {
            if state
                .active_game_instance
                .as_ref()
                .is_some_and(|active| active.directory == instance.directory)
            {
                state.active_game_instance = None;
            }
            Ok(())
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn get_instance_description(
    instance_directory: std::path::PathBuf,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().read_instance(&instance_directory, |config| {
            config.get("CustomInfo", String::new())
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_instance_launch_count(
    instance_directory: std::path::PathBuf,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().read_instance(&instance_directory, |config| {
            config.get("VersionLaunchCount", 0)
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_instance_description(
    instance_directory: std::path::PathBuf,
    description: String,
) -> Result<String, String> {
    if description.len() > 4096 || description.contains('\0') {
        return Err("Invalid instance description".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().update_instance(&instance_directory, |config| {
            config.set("CustomInfo", &description)?;
            Ok(description)
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn rename_instance(
    instance_directory: std::path::PathBuf,
    new_name: String,
) -> Result<McInstance, String> {
    pcl_core::io::files::validate_file_name(&new_name).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        rename_instance_inner(instance_directory, new_name)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn rename_instance_inner(
    instance_directory: std::path::PathBuf,
    new_name: String,
) -> Result<McInstance, String> {
    let manager = ConfigManager::instance();
    let (instance, repo) = {
        let state = manager.app_state.blocking_lock();
        let instance = current_instance(&state, &instance_directory)
            .map_err(|error| error.to_string())?
            .clone();
        let repo = state
            .repositories
            .iter()
            .find(|repo| repo.path == instance.global_dir)
            .cloned()
            .ok_or("Minecraft folder was not found")?;
        (instance, repo)
    };
    let old_name = instance.name.clone();
    if new_name == old_name {
        return Ok(instance);
    }
    let refreshed = repo.rename_instance(&instance, &new_name)?;
    let new_directory = refreshed.directory.clone();
    let saved = manager.update(|state| {
        if state
            .active_game_instance
            .as_ref()
            .is_some_and(|active| active.directory == instance.directory)
        {
            state.active_game_instance = Some(Arc::new(refreshed.clone()));
        }
        Ok(())
    });
    if let Err(error) = saved {
        // Restore the folder when saving the selected instance fails.
        if let Err(rollback) = pcl_core::minecraft::instance::rename_instance_files(
            &new_directory,
            &instance.directory,
            &new_name,
            &old_name,
        ) {
            return Err(format!(
                "{error}; cannot roll back instance rename: {rollback}"
            ));
        }
        return Err(error);
    }
    Ok(refreshed)
}
#[tauri::command(rename_all = "snake_case")]
pub async fn get_active_instance(
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<Option<McInstance>, String> {
    let Some(active_instance) = state.lock().await.active_game_instance.clone() else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        active_instance
            .refresh()
            .unwrap_or_else(|_| (*active_instance).clone())
    })
    .await
    .map(Some)
    .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn select_instance(
    state: State<'_, Arc<Mutex<AppState>>>,
    repository_index: usize,
    instance_name: String,
) -> Result<McInstance, String> {
    pcl_core::io::files::validate_file_name(&instance_name).map_err(|error| error.to_string())?;
    let repo = state
        .lock()
        .await
        .repositories
        .get(repository_index)
        .cloned()
        .ok_or("Minecraft folder index is out of range")?;
    let repo_path = repo.path.clone();
    let instance =
        tauri::async_runtime::spawn_blocking(move || repo.game_instance_named(&instance_name))
            .await
            .map_err(|error| error.to_string())?
            .ok_or("Minecraft instance was not found")?;
    tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().select_instance(
            repository_index,
            &repo_path,
            instance.clone(),
        )?;
        Ok(instance)
    })
    .await
    .map_err(|error| error.to_string())?
}
