//! 창마다 에이전트 채팅을 붙이는 데스크톱 앱의 공통 연결. Tauri에 의존하지 않으며, 앱은 창 label과 URL만 넘긴다.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use url::Url;

use crate::{
    DesktopConnection, DesktopConnectionConfig, EXIT_FLUSH_LIMIT, SERVER_EXECUTABLE,
    WindowConnection, WindowIdentity, discover_server_executable,
};

/// Agentic Workbench의 데이터 디렉터리 이름. 서버와 provider 로그인을 AW와 함께 쓴다.
pub const WORKBENCH_DATA_DIR: &str = "com.yoophi.agentic-workbench";

/// 데스크톱 앱과 Homebrew(`agentic-workbench-server` formula)가 서버를 두는 곳. 앞에 있는 것을 먼저 쓴다.
const INSTALLED_DIRS: [&str; 3] = [
    "/Applications/Agentic Workbench.app/Contents/MacOS",
    "/opt/homebrew/bin",
    "/usr/local/bin",
];

/// 앱이 띄운 창들의 에이전트 서버 연결. 앱에 하나만 둔다.
pub struct AgentWindows {
    server: Arc<DesktopConnection>,
    /// 창 label은 앱 실행 한 번 안에서 재사용하지 않으므로 실행마다 하나면 충분하다.
    incarnation: String,
    /// 연결을 요청했고 아직 폐기하지 않은 창.
    connected: Mutex<HashSet<String>>,
    dev_port: u16,
}

impl AgentWindows {
    /// `system_data_dir`는 OS의 사용자 데이터 디렉터리(Tauri의 `app.path().data_dir()`), `dev_target`은 개발할 때
    /// 서버를 빌드한 Cargo target 디렉터리, `dev_port`는 debug 빌드에서만 허용하는 앱 개발 서버의 포트다.
    pub fn new(
        system_data_dir: &Path,
        runtime: tokio::runtime::Handle,
        dev_target: &Path,
        dev_port: u16,
    ) -> Self {
        Self {
            server: DesktopConnection::new(DesktopConnectionConfig {
                data_dir: system_data_dir.join(WORKBENCH_DATA_DIR),
                executable: installed_server_executable(dev_target),
                runtime,
                shutdown_limit: EXIT_FLUSH_LIMIT,
            }),
            incarnation: uuid::Uuid::new_v4().to_string(),
            connected: Mutex::default(),
            dev_port,
        }
    }

    /// 창에 짧은 자격 증명을 발급한다. `url`은 shell이 확인한 창의 현재 주소여야 하며, 앱의 페이지가 아니면 거절한다.
    pub async fn connect(&self, label: &str, url: &Url) -> Result<WindowConnection, String> {
        // 서버도 발급할 때와 브라우저 호출마다 origin을 다시 확인한다.
        let origin = own_origin(url, self.dev_port)
            .ok_or("This window cannot connect to the agent server.")?;
        self.connected.lock().unwrap().insert(label.to_owned());
        self.server
            .window_connection(WindowIdentity {
                label,
                incarnation: &self.incarnation,
                origin: &origin,
            })
            .await
    }

    /// 창의 작업대를 닫아 에이전트 세션을 끝낸다. 동기 창 종료 hook에서 부르며 `shutdown`이 완료를 기다린다.
    pub fn retire(&self, label: &str) {
        if self.connected.lock().unwrap().remove(label) {
            self.server
                .retire_window_detached(label.to_owned(), self.incarnation.clone(), true);
        }
    }

    /// 앱을 끌 때는 창이 먼저 파괴되지 않으므로 여기서 세션을 끝낸다. 남은 세션은 대화를 잠가 다음 실행이 이어 갈 수 없다.
    pub async fn shutdown(&self) {
        let open: Vec<String> = self.connected.lock().unwrap().drain().collect();
        for label in open {
            self.server
                .retire_window_detached(label, self.incarnation.clone(), true);
        }
        self.server.shutdown().await;
    }
}

/// 이 앱에 속한 페이지의 origin. 다른 페이지면 `None`.
pub fn own_origin(url: &Url, dev_port: u16) -> Option<String> {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) => Some("tauri://localhost".into()),
        ("http", Some("tauri.localhost"), None) => Some("http://tauri.localhost".into()),
        ("http", Some("localhost"), Some(port)) if cfg!(debug_assertions) && port == dev_port => {
            Some(format!("http://localhost:{port}"))
        }
        _ => None,
    }
}

/// `discover_server_executable`에서 찾지 못하면 설치된 서버를 쓴다. 어디에도 없으면 존재하지 않는 경로를 돌려준다.
pub fn installed_server_executable(dev_target: &Path) -> PathBuf {
    let discovered = discover_server_executable(dev_target);
    if discovered.is_file() || std::env::var_os("AW_WORKBENCH_SERVER_PATH").is_some() {
        return discovered;
    }
    first_installed(&INSTALLED_DIRS.map(|dir| Path::new(dir).join(SERVER_EXECUTABLE)))
        .unwrap_or(discovered)
}

fn first_installed(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|path| path.is_file()).cloned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{first_installed, own_origin};

    #[test]
    fn the_desktop_app_wins_over_homebrew() {
        let dir = tempfile::tempdir().unwrap();
        let [app, brew] = ["app", "brew"].map(|name| dir.path().join(name));
        let candidates: [PathBuf; 2] = [app.clone(), brew.clone()];
        assert_eq!(first_installed(&candidates), None);
        std::fs::write(&brew, "").unwrap();
        assert_eq!(first_installed(&candidates), Some(brew));
        std::fs::write(&app, "").unwrap();
        assert_eq!(first_installed(&candidates), Some(app));
    }

    #[test]
    fn only_the_pages_of_this_app_are_its_own() {
        let own = |url: &str| own_origin(&url.parse().unwrap(), 1428);
        assert_eq!(
            own("tauri://localhost/index.html").as_deref(),
            Some("tauri://localhost")
        );
        assert_eq!(
            own("http://tauri.localhost/").as_deref(),
            Some("http://tauri.localhost")
        );
        assert_eq!(
            own("http://localhost:1428/").as_deref(),
            Some("http://localhost:1428")
        );
        for url in [
            "https://example.com/",
            "http://localhost.example.com:1428/",
            "http://localhost:3000/",
            "http://tauri.localhost:1428/",
            "file:///etc/hosts",
        ] {
            assert_eq!(own(url), None, "{url}");
        }
    }
}
