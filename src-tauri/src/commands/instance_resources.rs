use crate::config::{current_instance, manager::ConfigManager};
use pcl_core::io::download::DownloadManager;
use pcl_core::io::files::open_directory;
use pcl_core::minecraft::instance::files::{self as instance_files, Kind};

/// Re-download missing or broken instance files (CE "补全文件").
#[tauri::command]
pub async fn repair_instance_files(
    manager: tauri::State<'_, DownloadManager>,
    instance_directory: std::path::PathBuf,
) -> Result<(), String> {
    let info = crate::config::java::prepare(instance_directory.clone()).await?;
    let arch = info
        .runtime
        .as_ref()
        .map(|runtime| runtime.architecture.clone());
    let (instance, game_directory) = tauri::async_runtime::spawn_blocking(move || {
        ConfigManager::instance().ensure_instance_isolation(&instance_directory)?;
        let state = ConfigManager::instance().app_state.blocking_lock();
        let instance = current_instance(&state, &instance_directory).map_err(|e| e.to_string())?;
        let game_directory = crate::config::isolation::directory(instance)?;
        Ok::<_, String>((instance.clone(), game_directory))
    })
    .await
    .map_err(|error| error.to_string())??;
    let context = match arch {
        Some(arch) => pcl_core::minecraft::version::McRuleContext::for_java(&arch)
            .map_err(|error| error.to_string())?,
        None => pcl_core::minecraft::version::McRuleContext::current(),
    };
    instance
        .repair_files(&game_directory, &context, &manager)
        .await
        .map_err(|error| format!("{error:#}"))
}
/// Game directory that owns the instance resource folders (isolation aware).
pub(crate) fn instance_game_directory(
    instance_directory: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    ConfigManager::instance().ensure_instance_isolation(instance_directory)?;
    let state = ConfigManager::instance().app_state.blocking_lock();
    let instance =
        current_instance(&state, instance_directory).map_err(|error| error.to_string())?;
    Ok(crate::config::isolation::directory(instance)?)
}

#[tauri::command]
pub async fn instance_resource_destination(
    instance_directory: std::path::PathBuf,
    kind: String,
    filename: String,
    save: Option<String>,
) -> Result<std::path::PathBuf, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let kind = Kind::parse(&kind)?;
        let root = instance_game_directory(&instance_directory)?;
        instance_files::resolve_resource_destination(&root, kind, &filename, save.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn save_directory(
    instance_directory: &std::path::Path,
    save: &str,
) -> Result<std::path::PathBuf, String> {
    let game = instance_game_directory(instance_directory)?;
    instance_files::resolve_save_dir(&game, save)
}

#[tauri::command]
pub async fn copy_save_folder(
    instance_directory: std::path::PathBuf,
    save: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = save_directory(&instance_directory, &save)?;
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("osascript")
            .args([
                "-e",
                "on run argv\nset the clipboard to POSIX file (item 1 of argv)\nend run",
                "--",
            ])
            .arg(&folder)
            .status();
        #[cfg(windows)]
        let status = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Sta",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $files = New-Object System.Collections.Specialized.StringCollection; [void]$files.Add($env:PCL_SAVE_FOLDER); [System.Windows.Forms.Clipboard]::SetFileDropList($files)",
            ])
            .env("PCL_SAVE_FOLDER", &folder)
            .status();
        #[cfg(all(unix, not(target_os = "macos")))]
        let status = {
            use std::io::Write;
            use std::process::Stdio;
            let uri = tauri::Url::from_file_path(&folder).map_err(|_| "Invalid save path")?;
            let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
            let mut command = if wayland {
                std::process::Command::new("wl-copy")
            } else {
                std::process::Command::new("xclip")
            };
            if wayland {
                command.args(["--type", "text/uri-list"]);
            } else {
                command.args(["-selection", "clipboard", "-t", "text/uri-list", "-i"]);
            }
            let mut child = command
                .stdin(Stdio::piped())
                .spawn()
                .map_err(|e| e.to_string())?;
            write!(
                child.stdin.take().ok_or("Clipboard unavailable")?,
                "{}\r\n",
                uri
            )
            .map_err(|e| e.to_string())?;
            child.wait()
        };
        let status = status.map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("Clipboard command failed: {status}"));
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_save_info(
    instance_directory: std::path::PathBuf,
    save: String,
) -> Result<pcl_core::minecraft::saves::SaveInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pcl_core::minecraft::saves::read(&save_directory(&instance_directory, &save)?)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn update_save_info(
    instance_directory: std::path::PathBuf,
    save: String,
    changes: pcl_core::minecraft::saves::SaveChanges,
) -> Result<pcl_core::minecraft::saves::SaveInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pcl_core::minecraft::saves::apply(&save_directory(&instance_directory, &save)?, changes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceEntry {
    #[serde(flatten)]
    entry: pcl_core::minecraft::instance::files::Entry,
    /// Scoped `pclinstance://` protocol token for webview image rendering.
    token: Option<String>,
}

#[tauri::command]
pub async fn list_instance_resources(
    instance_directory: std::path::PathBuf,
    kind: String,
    save: Option<String>,
) -> Result<Vec<ResourceEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let kind = pcl_core::minecraft::instance::files::Kind::parse(&kind)?;
        let game_directory = instance_game_directory(&instance_directory)?;
        let directory = pcl_core::minecraft::instance::files::directory(
            kind,
            &game_directory,
            save.as_deref(),
        )?;
        let entries = pcl_core::minecraft::instance::files::list(kind, &directory)?;
        Ok(entries
            .into_iter()
            .map(|entry| {
                let picture = match kind {
                    pcl_core::minecraft::instance::files::Kind::Screenshot => {
                        Some(entry.path.as_path())
                    }
                    _ => entry.icon.as_deref(),
                };
                let token = picture.map(crate::protocol::register);
                ResourceEntry { entry, token }
            })
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_instance_resource_folder(
    instance_directory: std::path::PathBuf,
    kind: String,
    save: Option<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let kind = pcl_core::minecraft::instance::files::Kind::parse(&kind)?;
        let game_directory = instance_game_directory(&instance_directory)?;
        let directory = pcl_core::minecraft::instance::files::directory(
            kind,
            &game_directory,
            save.as_deref(),
        )?;
        std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        open_directory(&directory)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_instance_path(
    instance_directory: std::path::PathBuf,
    path: std::path::PathBuf,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let game_directory = instance_game_directory(&instance_directory)?;
        instance_files::ensure_inside(&game_directory, &path)?;
        open_directory(&path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_instance_resources_enabled(
    instance_directory: std::path::PathBuf,
    paths: Vec<std::path::PathBuf>,
    enabled: bool,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let game_directory = instance_game_directory(&instance_directory)?;
        for path in &paths {
            instance_files::ensure_inside(&game_directory, path)?;
        }
        instance_files::set_enabled(&paths, enabled)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn delete_instance_resources(
    instance_directory: std::path::PathBuf,
    paths: Vec<std::path::PathBuf>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let game_directory = instance_game_directory(&instance_directory)?;
        for path in &paths {
            instance_files::ensure_inside(&game_directory, path)?;
        }
        instance_files::delete(&paths)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn import_instance_resources(
    instance_directory: std::path::PathBuf,
    kind: String,
    save: Option<String>,
    sources: Vec<std::path::PathBuf>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let kind = Kind::parse(&kind)?;
        let game_directory = instance_game_directory(&instance_directory)?;
        let directory = instance_files::directory(kind, &game_directory, save.as_deref())?;
        instance_files::import(&sources, kind, &directory)
    })
    .await
    .map_err(|error| error.to_string())?
}
