//! 联机运行时（Npcap）IPC 包装；探测与安装逻辑由 `pcl_core::link::runtime` 提供。

use pcl_core::events::event_sink;
use pcl_core::io::download::DownloadManager;
use pcl_core::link::runtime::{self, LinkRuntimeEvent, LinkRuntimeStatus};

#[tauri::command]
pub fn get_link_runtime_status() -> LinkRuntimeStatus {
    runtime::status()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_link_runtime(
    manager: tauri::State<'_, DownloadManager>,
    on_event: tauri::ipc::Channel<LinkRuntimeEvent>,
) -> Result<LinkRuntimeStatus, String> {
    let cache_dir = crate::config::manager::ConfigManager::instance()
        .config_dir()
        .join("runtime")
        .join("link");
    let sink = event_sink(move |event| {
        let _ = on_event.send(event);
    });
    runtime::install(&manager, &cache_dir, sink).await
}
