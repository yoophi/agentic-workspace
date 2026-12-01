use super::{
    Desktop,
    infrastructure::{Entry, Folder},
};
use std::path::Path;
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use workbench_desktop_client::WindowConnection;

#[tauri::command]
pub async fn connection(
    window: WebviewWindow,
    state: State<'_, Desktop>,
) -> Result<WindowConnection, String> {
    let url = window.url().map_err(|e| e.to_string())?;
    let origin = match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) => "tauri://localhost",
        ("http", Some("tauri.localhost"), None) => "http://tauri.localhost",
        ("http", Some("localhost"), Some(1420)) if cfg!(debug_assertions) => {
            "http://localhost:1420"
        }
        _ => return Err("알 수 없는 창입니다.".into()),
    };
    state.server.window_connection(state.identity(origin)).await
}
#[tauri::command]
pub async fn choose_folder(
    window: WebviewWindow,
    folder: State<'_, Folder>,
) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        window
            .dialog()
            .file()
            .set_parent(&window)
            .blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|e| e.to_string())?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let name = path
        .to_str()
        .ok_or("폴더 이름을 읽을 수 없습니다.")?
        .to_owned();
    *folder.0.lock().map_err(|e| e.to_string())? = Some(path);
    Ok(Some(name))
}
#[tauri::command]
pub async fn list_folder(
    folder: State<'_, Folder>,
    relative: String,
) -> Result<Vec<Entry>, String> {
    folder.entries(Path::new(&relative))
}
