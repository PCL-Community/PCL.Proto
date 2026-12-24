use std::{fs, path::PathBuf};

const MAX_LOGO_BYTES: u64 = 10 * 1024 * 1024;
const LOGO_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

fn logo_directory() -> PathBuf {
    crate::config::manager::ConfigManager::instance()
        .config_dir()
        .to_owned()
}

#[tauri::command]
pub async fn get_title_logo() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = logo_directory();
        for extension in LOGO_EXTENSIONS {
            let path = directory.join(format!("Logo.{extension}"));
            if path.is_file() {
                return super::read_image_data_url(&path, MAX_LOGO_BYTES, "Title logo").map(Some);
            }
        }
        Ok(None)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_title_logo(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let source = PathBuf::from(&path);
        let metadata = fs::metadata(&source).map_err(|error| error.to_string())?;
        if !metadata.is_file() || metadata.len() > MAX_LOGO_BYTES {
            return Err("Title logo must be an image smaller than 10 MiB".into());
        }
        let extension = source
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !LOGO_EXTENSIONS.contains(&extension.as_str()) {
            return Err("Unsupported title logo format".into());
        }
        // Validate actual image magic bytes before replacing the stored logo.
        let url = super::read_image_data_url(&source, MAX_LOGO_BYTES, "Title logo")?;
        let directory = logo_directory();
        let destination = directory.join(format!("Logo.{extension}"));
        super::atomic_copy_file(&source, &destination)?;
        for previous_extension in LOGO_EXTENSIONS {
            let previous = directory.join(format!("Logo.{previous_extension}"));
            if previous != destination && previous.exists() {
                fs::remove_file(previous).map_err(|error| error.to_string())?;
            }
        }
        Ok(url)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_title_logo() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = logo_directory();
        for extension in LOGO_EXTENSIONS {
            let path = directory.join(format!("Logo.{extension}"));
            if path.exists() {
                fs::remove_file(path).map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}
