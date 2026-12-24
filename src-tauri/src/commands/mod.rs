//! IPC adapters grouped by business responsibility; command names stay stable.

use std::io::Read;
use std::path::Path;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use pcl_core::events::EventSink;

pub mod account;
pub mod config;
pub mod download;
pub mod export;
pub mod homepage;
pub mod installer;
pub mod instance_metadata;
pub mod instance_resources;
pub mod instances;
pub mod java;
pub mod launch;
pub mod launch_settings;
pub mod link;
pub mod link_runtime;
pub mod logs;
pub mod memory;
pub mod network;
pub mod repositories;
pub mod servers;
pub mod session;
pub mod skin;
pub mod sources;
pub mod system;
pub mod title_logo;
pub mod versions;

/// 把 Tauri 的进度通道包装成核心库认识的普通回调；界面关闭后事件被丢弃。
pub(crate) fn channel_sink<T: serde::Serialize + Send + Sync + 'static>(
    channel: tauri::ipc::Channel<T>,
) -> EventSink<T> {
    pcl_core::events::event_sink(move |event| {
        let _ = channel.send(event);
    })
}

/// Detect image MIME type by magic bytes (PNG, JPEG, GIF, WEBP).
pub(crate) fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// Read an image file up to `max_bytes`, validate its magic-byte format, and return a `data:` URL.
pub(crate) fn read_image_data_url(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<String, String> {
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(|error| error.to_string())?;
    if data.len() as u64 > max_bytes {
        return Err(format!("{label} exceeds {} MiB", max_bytes / (1024 * 1024)));
    }
    let mime = detect_image_mime(&data).ok_or_else(|| format!("Unsupported {label} format"))?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(data)))
}

/// Atomically copy `source` into `destination` via a sibling `NamedTempFile`.
pub(crate) fn atomic_copy_file(source: &Path, destination: &Path) -> Result<(), String> {
    let parent = destination
        .parent()
        .ok_or_else(|| "Invalid destination path".to_string())?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    let mut input = std::fs::File::open(source).map_err(|error| error.to_string())?;
    std::io::copy(&mut input, &mut temp).map_err(|error| error.to_string())?;
    temp.persist(destination)
        .map(|_| ())
        .map_err(|error| error.to_string())
}
