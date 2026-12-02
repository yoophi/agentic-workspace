mod inbound;
mod infrastructure;

use std::sync::Arc;
use tauri::Manager;
use workbench_desktop_client::{
    DesktopConnection, DesktopConnectionConfig, EXIT_FLUSH_LIMIT, WindowIdentity,
};

struct Desktop {
    server: Arc<DesktopConnection>,
    incarnation: String,
}
impl Desktop {
    fn identity(&self, origin: &str) -> WindowIdentity<'_> {
        // The server checks the origin at issuance and again on each browser call.
        WindowIdentity {
            label: "aw-mini",
            incarnation: &self.incarnation,
            origin: match origin {
                "http://localhost:1420" => "http://localhost:1420",
                "http://tauri.localhost" => "http://tauri.localhost",
                _ => "tauri://localhost",
            },
        }
    }
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(Desktop {
                server: DesktopConnection::new(DesktopConnectionConfig {
                    data_dir: app.path().data_dir()?.join("com.yoophi.agentic-workbench"),
                    executable: infrastructure::server_executable(),
                    runtime: tauri::async_runtime::handle().inner().clone(),
                    shutdown_limit: EXIT_FLUSH_LIMIT,
                }),
                incarnation: uuid::Uuid::new_v4().to_string(),
            });
            app.manage(infrastructure::Folder::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inbound::connection,
            inbound::choose_folder,
            inbound::list_folder
        ])
        .build(tauri::generate_context!())
        .expect("aw-mini")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let state = app.state::<Desktop>();
                tauri::async_runtime::block_on(async {
                    let _ = state
                        .server
                        .retire_window(state.identity("tauri://localhost"), true)
                        .await;
                    state.server.shutdown().await;
                });
            }
        });
}
