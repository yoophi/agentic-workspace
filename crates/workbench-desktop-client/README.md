# workbench-desktop-client

Connects the windows of a desktop app to a local Agentic Workbench server, which runs ACP agents. The app never holds the owner credential in a webview: each window gets a short-lived token bound to its origin.

```rust
use workbench_desktop_client::{AgentWindows, WindowConnection};

// Once, at startup. The last two arguments matter in development only.
let agents = AgentWindows::new(
    &app.path().data_dir()?,
    tauri::async_runtime::handle().inner().clone(),
    Path::new("vendor/agentic-workspace/target"),
    1420,
);

#[tauri::command]
async fn agent_connection(window: WebviewWindow, agents: State<'_, AgentWindows>) -> Result<WindowConnection, String> {
    let url = window.url().map_err(|error| error.to_string())?;
    agents.connect(window.label(), &url).await
}
```

Call `retire(label)` when a window is destroyed and `shutdown().await` before the app exits. A session left open keeps its conversation locked, so the next launch could not continue it.

The server executable is looked up in this order: `AW_WORKBENCH_SERVER_PATH`, next to the app, the development build, the installed Agentic Workbench app, Homebrew (`/opt/homebrew/bin`, then `/usr/local/bin`). This crate does not include the server; `brew install yoophi/tap/agentic-workbench-server` installs it alone. The server also keeps its own list of allowed development ports (`WEBVIEW_ORIGINS`).

Use `DesktopConnection` directly for control over window incarnations or retirement. macOS and Linux only.
