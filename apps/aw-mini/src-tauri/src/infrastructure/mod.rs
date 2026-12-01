use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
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

#[derive(Default)]
pub struct Folder(pub Mutex<Option<PathBuf>>);
#[derive(Serialize)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
}
impl Folder {
    pub fn entries(&self, relative: &Path) -> Result<Vec<Entry>, String> {
        let root = self
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .clone()
            .ok_or("먼저 작업 폴더를 선택하세요.")?;
        let dir = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !dir.starts_with(&root) {
            return Err("작업 폴더 밖의 경로입니다.".into());
        }
        let mut entries = Vec::new();
        for entry in dir.read_dir().map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_symlink() || entry.file_name() == ".git" {
                continue;
            }
            entries.push(Entry {
                path: entry.path().strip_prefix(&root).unwrap().into(),
                directory: kind.is_dir(),
            });
        }
        entries.sort_by(|a, b| {
            b.directory
                .cmp(&a.directory)
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(entries)
    }
}
