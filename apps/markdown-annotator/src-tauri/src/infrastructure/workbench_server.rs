use std::path::{Path, PathBuf};

/// 에이전트를 실행하는 Agentic Workbench 서버: 이 저장소에서 빌드한 것, 없으면 설치된 앱의 것.
pub fn server_executable() -> PathBuf {
    let discovered = workbench_desktop_client::discover_server_executable(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../target"),
    );
    if discovered.is_file() || std::env::var_os("AW_WORKBENCH_SERVER_PATH").is_some() {
        return discovered;
    }
    let installed =
        Path::new("/Applications/Agentic Workbench.app/Contents/MacOS/agentic-workbench-server");
    if installed.is_file() {
        installed.into()
    } else {
        discovered
    }
}
