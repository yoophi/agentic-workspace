//! ACP 에이전트를 실행하는 Agentic Workbench 서버와의 연결.

use crate::infrastructure::workbench_server::server_executable;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use workbench_desktop_client::{
    DesktopConnection, DesktopConnectionConfig, EXIT_FLUSH_LIMIT, WindowConnection, WindowIdentity,
};

pub struct Desktop {
    server: Arc<DesktopConnection>,
    /// 창 label은 한 번의 앱 실행 안에서 재사용되지 않으므로 실행마다 하나면 된다.
    incarnation: String,
}

impl Desktop {
    pub fn new(app: &AppHandle) -> tauri::Result<Self> {
        Ok(Self {
            server: DesktopConnection::new(DesktopConnectionConfig {
                // 서버와 provider 로그인은 Agentic Workbench와 함께 쓴다.
                data_dir: app.path().data_dir()?.join("com.yoophi.agentic-workbench"),
                executable: server_executable(),
                runtime: tauri::async_runtime::handle().inner().clone(),
                shutdown_limit: EXIT_FLUSH_LIMIT,
            }),
            incarnation: uuid::Uuid::new_v4().to_string(),
        })
    }

    fn identity<'a>(&'a self, label: &'a str, origin: &'a str) -> WindowIdentity<'a> {
        WindowIdentity {
            label,
            incarnation: &self.incarnation,
            origin,
        }
    }

    /// 창의 작업대를 닫는다. 그 창의 에이전트 세션도 함께 끝난다.
    pub async fn retire(&self, label: &str) {
        let _ = self
            .server
            .retire_window(self.identity(label, "tauri://localhost"), true)
            .await;
    }

    pub async fn shutdown(&self) {
        self.server.shutdown().await;
    }
}

#[tauri::command]
pub async fn agent_connection(
    window: WebviewWindow,
    state: State<'_, Desktop>,
) -> Result<WindowConnection, String> {
    let url = window.url().map_err(|error| error.to_string())?;
    // 서버는 토큰 발급 때와 브라우저 호출마다 origin을 확인한다.
    let origin = match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) => "tauri://localhost",
        ("http", Some("tauri.localhost"), None) => "http://tauri.localhost",
        ("http", Some("localhost"), Some(1421)) if cfg!(debug_assertions) => {
            "http://localhost:1421"
        }
        _ => return Err("이 창은 에이전트 서버에 연결할 수 없습니다.".into()),
    };
    state
        .server
        .window_connection(state.identity(window.label(), origin))
        .await
}
