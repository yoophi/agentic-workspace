//! 외부 서버 모드의 데스크톱 쪽 서버 연결(044 T028, research R5·R6·R9, contracts/desktop-client.md §1–§3).
//!
//! - `connect`: 안내 파일로 서버를 찾거나 띄운다(`workbench-lifecycle` `ensure`: 신원 증명 뒤 자격 증명). 처음 붙을 때 임대를
//!   잡고 10초마다 갱신한다. 서버가 바뀌면(재기동) 다음 호출이 다시 `ensure`한다.
//! - 창 토큰: 소유자 자격 증명으로 `desktop.issueWindowToken`(창 주체·WebView 출처 묶음).
//! - 작업대: 창 토큰(+ 그 출처)으로 `bench.open` — 작업대는 창 주체 소유다.
//! - 창 폐기: `desktop.retireWindow{closeBench}`. 진행 중 폐기 수를 세어 종료 경로가 짧은 상한 안에 흘려보낸다.
//!
//! HTTP 호출은 루프백 blocking 클라이언트라 blocking pool에서 돈다.

mod agent_windows;

pub use agent_windows::{
    AgentWindows, WORKBENCH_DATA_DIR, installed_server_executable, own_origin,
};
pub use url::Url;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use tokio::sync::{Mutex, Notify};
use workbench_lifecycle::{
    calls::{CallError, call, call_with_idempotency_key},
    client::{verify, verify_instance},
    descriptor::{Descriptor, descriptor_path, read_descriptor},
    ensure::{EnsureOptions, ensure},
    lock::server_dir,
};

pub const SERVER_EXECUTABLE: &str = "agentic-workbench-server";
pub const LEASE_RENEW_EVERY: Duration = Duration::from_secs(10);
/// 종료 경로가 폐기·임대 해제를 기다리는 상한(contracts/desktop-client.md §3).
pub const EXIT_FLUSH_LIMIT: Duration = Duration::from_secs(2);

/// 서버 실행 파일 탐색(contracts/desktop-client.md §1): `AW_WORKBENCH_SERVER_PATH` → 앱 실행 파일 옆 → 개발 빌드 산출물.
pub fn discover_server_executable(dev_target: &Path) -> PathBuf {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(SERVER_EXECUTABLE)));
    let dev = [
        dev_target
            .join(if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            })
            .join(SERVER_EXECUTABLE),
        dev_target
            .join(if cfg!(debug_assertions) {
                "release"
            } else {
                "debug"
            })
            .join(SERVER_EXECUTABLE),
    ];
    pick_executable(
        std::env::var_os("AW_WORKBENCH_SERVER_PATH").map(PathBuf::from),
        sibling,
        &dev,
    )
}

/// 순수 선택: 명시 경로(있으면 존재와 상관없이 — 틀리면 기동 오류로 드러난다) → 존재하는 옆 파일 → 존재하는 개발 산출물 →
/// 옆 경로(없음, 기동 오류가 이유를 보여 준다).
fn pick_executable(
    explicit: Option<PathBuf>,
    sibling: Option<PathBuf>,
    dev: &[PathBuf],
) -> PathBuf {
    if let Some(path) = explicit {
        return path;
    }
    if let Some(path) = sibling.as_ref().filter(|path| path.is_file()) {
        return path.clone();
    }
    if let Some(path) = dev.iter().find(|path| path.is_file()) {
        return path.clone();
    }
    sibling.unwrap_or_else(|| PathBuf::from(SERVER_EXECUTABLE))
}

struct Connected {
    descriptor: Descriptor,
    lease_id: Option<String>,
}

/// 임대 갱신 한 번의 결과에 따른 다음 단계(OCR H1). 한 번의 실패로 연결을 잊지 않는다 — 잊으면 창 폐기가 조용히 빠지고
/// 임대가 끊겨 서버가 유휴 종료할 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenewalStep {
    Renewed,
    /// 전송 오류·일시 거절: 다음 주기에 다시 갱신한다.
    Retry,
    /// 서버가 임대를 모른다(TTL 만료 등): 새로 잡는다.
    Reacquire,
}

/// 안내 파일이 정말 없는가(확실한 "없음"). 메타데이터조차 읽지 못하면 없다고 단정하지 않는다.
fn descriptor_is_absent(server_dir: &std::path::Path) -> bool {
    matches!(
        std::fs::symlink_metadata(descriptor_path(server_dir)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    )
}

fn renewal_step(result: &Result<Value, CallError>) -> RenewalStep {
    match result {
        Ok(_) => RenewalStep::Renewed,
        Err(CallError::Fault { code, .. }) if code == "notFound" => RenewalStep::Reacquire,
        Err(_) => RenewalStep::Retry,
    }
}

/// 데스크톱 shell이 소유하는 실행 환경. runtime은 연결보다 오래 살아 있어야 한다.
pub struct DesktopConnectionConfig {
    pub data_dir: PathBuf,
    pub executable: PathBuf,
    pub runtime: tokio::runtime::Handle,
    pub shutdown_limit: Duration,
}

/// shell에서 확인한 창 신원과 WebView 출처. 브라우저 입력으로 구성하지 않는다.
/// incarnation은 창 생성 시 UUID 등으로 새로 발급하며 앱·창 사이에서 재사용하지 않는다.
pub struct WindowIdentity<'a> {
    pub label: &'a str,
    pub incarnation: &'a str,
    pub origin: &'a str,
}

/// 브라우저에 전달할 짧은 창 자격 증명. owner token은 이 Interface에 없다.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowConnection {
    pub base_url: String,
    pub token: String,
    pub expires_at: String,
    pub incarnation: String,
}

pub struct DesktopConnection {
    runtime: tokio::runtime::Handle,
    shutdown_limit: Duration,
    data_dir: PathBuf,
    executable: PathBuf,
    client_id: String,
    /// 확인된 연결. `ensure`(최대 수십 초) 동안 쥐지 않는다 — 종료 경로가 짧은 상한 안에 읽어야 한다(OCR M1).
    connected: Mutex<Option<Connected>>,
    /// `connect`의 단일 실행(동시에 불러도 `ensure`는 한 번).
    connecting: Mutex<()>,
    /// 한 번이라도 붙었는지. 붙은 적이 있으면 연결을 잃은 뒤의 창 폐기가 떠 있는 서버에 다시 붙는다(OCR H1).
    ever_connected: AtomicBool,
    /// 종료 경로가 시작됐다. 이후 폐기는 다시 붙지 않는다.
    exiting: AtomicBool,
    pending: AtomicUsize,
    settled: Notify,
    /// 시험 전용 실패 주입(Codex r5): 이 operation의 **다음 응답 하나**를 잃는다. 요청은 실제 서버에 가서 처리되고, 클라이언트가
    /// 응답만 버리고 전송 오류로 만든다(응답 유실·시간 초과와 같은 모양).
    #[cfg(test)]
    drop_next_response: std::sync::Mutex<Option<&'static str>>,
    /// 시험 전용: 다음 operation을 서버에 보내기 전에 전송 실패시킨다.
    #[cfg(test)]
    fail_next_before_send: std::sync::Mutex<Option<&'static str>>,
}

impl DesktopConnection {
    pub fn new(config: DesktopConnectionConfig) -> Arc<Self> {
        let DesktopConnectionConfig {
            data_dir,
            executable,
            runtime,
            shutdown_limit,
        } = config;
        Arc::new(Self {
            runtime,
            shutdown_limit,
            data_dir,
            executable,
            client_id: uuid::Uuid::new_v4().to_string(),
            connected: Mutex::new(None),
            connecting: Mutex::new(()),
            ever_connected: AtomicBool::new(false),
            exiting: AtomicBool::new(false),
            pending: AtomicUsize::new(0),
            settled: Notify::new(),
            #[cfg(test)]
            drop_next_response: std::sync::Mutex::new(None),
            #[cfg(test)]
            fail_next_before_send: std::sync::Mutex::new(None),
        })
    }

    /// 서버 ensure·임대 확보 후 창 전용 자격 증명만 반환한다.
    pub async fn window_connection(
        self: &Arc<Self>,
        identity: WindowIdentity<'_>,
    ) -> Result<WindowConnection, String> {
        let (base_url, token, expires_at) = self
            .issue_window_token(identity.label, identity.incarnation, identity.origin)
            .await?;
        Ok(WindowConnection {
            base_url,
            token,
            expires_at,
            incarnation: identity.incarnation.to_owned(),
        })
    }

    /// AW의 창-작업대 대응 표가 서버 교체를 식별하는 값. 자격 증명은 반환하지 않는다.
    pub async fn server_instance(self: &Arc<Self>) -> Result<String, String> {
        self.connect()
            .await
            .map(|descriptor| descriptor.instance_id)
    }

    pub async fn retire_window(
        self: &Arc<Self>,
        identity: WindowIdentity<'_>,
        close_bench: bool,
    ) -> Result<(), String> {
        self.retire_window_checked(identity.label, identity.incarnation, close_bench)
            .await
            .map(|_| ())
    }

    /// 창 종료 hook에서 먼저 retire_windows_for_exit로 맡긴 폐기를 기다린 뒤 자기 임대만 해제한다.
    pub async fn shutdown(self: &Arc<Self>) {
        self.release_for_exit(self.shutdown_limit).await;
    }

    /// 확인된 서버의 안내. 없으면 `ensure`(서버 기동 포함)하고 임대를 잡는다. 동시에 부르면 한 번만 `ensure`한다.
    async fn connect(self: &Arc<Self>) -> Result<Descriptor, String> {
        if let Some(existing) = self.snapshot().await {
            return Ok(existing);
        }
        let _flight = self.connecting.lock().await;
        if let Some(existing) = self.snapshot().await {
            return Ok(existing);
        }
        let data_dir = self.data_dir.clone();
        let executable = self.executable.clone();
        let descriptor = self
            .runtime
            .spawn_blocking(move || ensure(&data_dir, &executable, &EnsureOptions::default()))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
        let lease = self
            .owner_call(
                &descriptor,
                "lease.acquire",
                json!({ "clientKind": "desktop", "clientId": self.client_id }),
                true,
            )
            .await
            .map_err(|error| error.to_string())?;
        let lease_id = lease["leaseId"].as_str().map(str::to_owned);
        *self.connected.lock().await = Some(Connected {
            descriptor: descriptor.clone(),
            lease_id: lease_id.clone(),
        });
        self.ever_connected.store(true, Ordering::SeqCst);
        if lease_id.is_some() {
            self.spawn_renewal(descriptor.instance_id.clone());
        }
        Ok(descriptor)
    }

    async fn snapshot(&self) -> Option<Descriptor> {
        self.connected
            .lock()
            .await
            .as_ref()
            .map(|state| state.descriptor.clone())
    }

    /// 현재 붙은 서버 인스턴스(없으면 `None`).
    #[cfg(test)]
    pub async fn current_instance(&self) -> Option<String> {
        self.snapshot()
            .await
            .map(|descriptor| descriptor.instance_id)
    }

    fn spawn_renewal(self: &Arc<Self>, instance_id: String) {
        let server = Arc::downgrade(self);
        self.runtime.spawn(async move {
            loop {
                tokio::time::sleep(LEASE_RENEW_EVERY).await;
                let Some(server) = server.upgrade() else {
                    return;
                };
                // 다른 서버로 바뀌었거나 연결을 잊었으면 끝낸다(다음 `connect`가 새 갱신을 띄운다).
                if server.renew_once(&instance_id).await.is_none() {
                    return;
                }
            }
        });
    }

    /// 임대 갱신 한 번. 그 인스턴스에 더는 붙어 있지 않으면 `None`. 실패는 연결을 잊지 않고 다음 주기에 다시 한다. 서버가
    /// 임대를 모르면(만료) 새로 잡아 연결 상태에 적는다.
    async fn renew_once(&self, instance_id: &str) -> Option<RenewalStep> {
        let (descriptor, lease_id) = {
            let connected = self.connected.lock().await;
            let state = connected
                .as_ref()
                .filter(|state| state.descriptor.instance_id == instance_id)?;
            (state.descriptor.clone(), state.lease_id.clone()?)
        };
        let result = self
            .owner_call(
                &descriptor,
                "lease.renew",
                json!({ "leaseId": lease_id }),
                true,
            )
            .await;
        let step = renewal_step(&result);
        match step {
            RenewalStep::Renewed => {}
            RenewalStep::Retry => {
                if let Err(error) = &result {
                    eprintln!("[workbench-server] lease renewal failed (retrying): {error}");
                }
                // OCR 2차 H1: 재시도는 **같은 살아 있는 인스턴스**에 대해서만 한다. 안내 파일이 없거나, 다른 인스턴스이거나,
                // 확인을 통과하지 않으면 그 서버는 끝났다 — 잊고 멈춘다(다음 `connect`가 다시 붙는다). 잊지 않으면 낡은
                // 인스턴스의 작업대 대응과 폐기 경로가 계속 쓰인다.
                if !self.instance_is_live(instance_id).await {
                    eprintln!(
                        "[workbench-server] server instance {instance_id} is gone; forgetting it"
                    );
                    self.forget(instance_id).await;
                    return None;
                }
            }
            RenewalStep::Reacquire => {
                match self
                    .owner_call(
                        &descriptor,
                        "lease.acquire",
                        json!({ "clientKind": "desktop", "clientId": self.client_id }),
                        true,
                    )
                    .await
                {
                    Ok(lease) => {
                        let mut connected = self.connected.lock().await;
                        if let Some(state) = connected
                            .as_mut()
                            .filter(|state| state.descriptor.instance_id == instance_id)
                        {
                            state.lease_id = lease["leaseId"].as_str().map(str::to_owned);
                        }
                    }
                    Err(error) => {
                        eprintln!("[workbench-server] lease re-acquire failed (retrying): {error}");
                    }
                }
            }
        }
        Some(step)
    }

    /// 안내 파일이 그 인스턴스를 가리키고 확인(신원 증명·서빙)을 통과하는가.
    /// 그 인스턴스가 아직 있는가. **확실한 증거가 있을 때만** "없다"고 답한다(OCR 3차 M2): 안내 파일이 없음, 다른
    /// 인스턴스의 안내 파일, 또는 확인이 실패하고 소유 잠금이 비어 있음(서버 프로세스 없음 — ensure와 같은 기준). 확인만
    /// 실패하고 잠금을 누가 쥐고 있으면(부하·절전 복귀로 잠시 응답 없음) 살아 있는 것으로 보고 다시 시도한다.
    async fn instance_is_live(&self, instance_id: &str) -> bool {
        let dir = server_dir(&self.data_dir);
        let data = self.data_dir.clone();
        let instance = instance_id.to_owned();
        self.runtime
            .spawn_blocking(move || {
                // 읽기 실패(권한·EMFILE·I/O)나 읽었지만 해석할 수 없는 파일은 "없음"의 증거가 아니다(Codex r6): 파일이 정말
                // 없을 때만 확실하고, 나머지는 소유 잠금으로 판단한다.
                match read_descriptor(&dir) {
                    Ok(Some(descriptor)) => {
                        if descriptor.instance_id != instance {
                            return false;
                        }
                        if verify_instance(&descriptor).is_ok() {
                            return true;
                        }
                    }
                    Ok(None) if descriptor_is_absent(&dir) => return false,
                    Ok(None) | Err(_) => {}
                }
                // 잠금을 잡을 수 있으면 서버가 없다(잡은 잠금은 곧바로 놓는다).
                !matches!(
                    workbench_lifecycle::lock::try_owner_lock(&data),
                    Ok(Some(_))
                )
            })
            .await
            .unwrap_or(true)
    }

    /// 그 인스턴스와의 연결을 잊는다(다음 호출이 다시 `ensure`한다).
    async fn forget(&self, instance_id: &str) {
        let mut connected = self.connected.lock().await;
        if connected
            .as_ref()
            .is_some_and(|state| state.descriptor.instance_id == instance_id)
        {
            *connected = None;
        }
    }

    async fn owner_call(
        &self,
        descriptor: &Descriptor,
        operation: &'static str,
        input: Value,
        command: bool,
    ) -> Result<Value, CallError> {
        let base = descriptor.base_url.clone();
        let token = descriptor.owner_token.clone();
        let result = self
            .runtime
            .spawn_blocking(move || call(&base, &token, None, operation, input, command))
            .await
            .map_err(|error| CallError::Transport(error.to_string()))?;
        #[cfg(test)]
        {
            let mut drop = self.drop_next_response.lock().unwrap();
            if *drop == Some(operation) {
                *drop = None;
                return Err(CallError::Transport(format!(
                    "injected: the {operation} response was lost"
                )));
            }
        }
        result
    }

    async fn owner_command_with_key(
        &self,
        descriptor: &Descriptor,
        operation: &'static str,
        input: Value,
        idempotency_key: String,
    ) -> Result<Value, CallError> {
        #[cfg(test)]
        {
            let mut fail = self.fail_next_before_send.lock().unwrap();
            if *fail == Some(operation) {
                *fail = None;
                return Err(CallError::Transport(format!(
                    "injected: the {operation} request did not reach the server"
                )));
            }
        }
        let base = descriptor.base_url.clone();
        let token = descriptor.owner_token.clone();
        let result = self
            .runtime
            .spawn_blocking(move || {
                call_with_idempotency_key(&base, &token, None, operation, input, &idempotency_key)
            })
            .await
            .map_err(|error| CallError::Transport(error.to_string()))?;
        #[cfg(test)]
        {
            let mut drop = self.drop_next_response.lock().unwrap();
            if *drop == Some(operation) {
                *drop = None;
                return Err(CallError::Transport(format!(
                    "injected: the {operation} response was lost"
                )));
            }
        }
        result
    }

    async fn owner_call_with_key_if(
        &self,
        descriptor: &Descriptor,
        operation: &'static str,
        input: Value,
        idempotency_key: Option<String>,
    ) -> Result<Value, CallError> {
        match idempotency_key {
            Some(key) => {
                self.owner_command_with_key(descriptor, operation, input, key)
                    .await
            }
            None => self.owner_call(descriptor, operation, input, false).await,
        }
    }

    /// 시험 전용: `operation`의 다음 응답 하나를 잃게 한다.
    #[cfg(test)]
    fn drop_next_response_of(&self, operation: &'static str) {
        *self.drop_next_response.lock().unwrap() = Some(operation);
    }

    #[cfg(test)]
    fn fail_next_before_send_of(&self, operation: &'static str) {
        *self.fail_next_before_send.lock().unwrap() = Some(operation);
    }

    #[cfg(test)]
    fn response_drop_pending(&self) -> bool {
        self.drop_next_response.lock().unwrap().is_some()
    }

    /// 소유자 호출. 전송 오류면 그 인스턴스가 정말 없어졌는지 먼저 본다(Codex r5, `renew_once`와 같은 확실한 증거 규칙).
    /// 살아 있으면(응답 유실·일시 불응, 비우는 중 포함) 연결과 임대를 그대로 두고 같은 인스턴스에 한 번 다시 부른다. 없어졌거나
    /// 바뀌었을 때만 잊고 다시 `ensure`한다(서버 재기동) — 비우는 서버를 잊으면 `ensure`가 그 서버를 거절해 되돌아오지 못한다.
    async fn owner_call_reconnecting(
        self: &Arc<Self>,
        operation: &'static str,
        input: Value,
        command: bool,
    ) -> Result<(Descriptor, Value), String> {
        let descriptor = self.connect().await?;
        let idempotency_key = command.then(|| format!("desktop_{}", uuid::Uuid::new_v4().simple()));
        match self
            .owner_call_with_key_if(
                &descriptor,
                operation,
                input.clone(),
                idempotency_key.clone(),
            )
            .await
        {
            Ok(output) => Ok((descriptor, output)),
            Err(CallError::Transport(error))
                if self.instance_is_live(&descriptor.instance_id).await =>
            {
                eprintln!(
                    "[workbench-server] {operation} failed on a live instance (retrying once): {error}"
                );
                self.owner_call_with_key_if(&descriptor, operation, input, idempotency_key.clone())
                    .await
                    .map(|output| (descriptor, output))
                    .map_err(|error| error.to_string())
            }
            Err(CallError::Transport(_)) => {
                self.forget(&descriptor.instance_id).await;
                let descriptor = self.connect().await?;
                self.owner_call_with_key_if(&descriptor, operation, input, idempotency_key)
                    .await
                    .map(|output| (descriptor, output))
                    .map_err(|error| error.to_string())
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// 창 토큰(`desktop.issueWindowToken`). `(base_url, token, expires_at)`.
    async fn issue_window_token(
        self: &Arc<Self>,
        label: &str,
        incarnation: &str,
        origin: &str,
    ) -> Result<(String, String, String), String> {
        let (descriptor, output) = self
            .owner_call_reconnecting(
                "desktop.issueWindowToken",
                json!({ "label": label, "incarnation": incarnation, "origin": origin }),
                true,
            )
            .await?;
        let token = output["token"]
            .as_str()
            .ok_or("the server returned no window token")?
            .to_owned();
        let expires_at = output["expiresAt"].as_str().unwrap_or_default().to_owned();
        Ok((descriptor.base_url, token, expires_at))
    }

    /// 창 주체로 작업대를 연다(창 토큰 + 출처).
    #[cfg(test)]
    pub async fn open_bench(
        self: &Arc<Self>,
        label: &str,
        incarnation: &str,
        origin: &str,
        working_directory: &str,
    ) -> Result<String, String> {
        self.open_bench_on(label, incarnation, origin, working_directory)
            .await
            .map(|(bench, _)| bench)
    }

    /// `open_bench`와 같되 작업대를 연 서버 인스턴스도 돌려준다(데스크톱 대응 표가 인스턴스에 묶는다, OCR H2).
    pub async fn open_bench_on(
        self: &Arc<Self>,
        label: &str,
        incarnation: &str,
        origin: &str,
        working_directory: &str,
    ) -> Result<(String, String), String> {
        let (descriptor, output) = self
            .owner_call_reconnecting(
                "desktop.issueWindowToken",
                json!({ "label": label, "incarnation": incarnation, "origin": origin }),
                true,
            )
            .await?;
        let instance = descriptor.instance_id.clone();
        let base = descriptor.base_url;
        let token = output["token"]
            .as_str()
            .ok_or("the server returned no window token")?
            .to_owned();
        let origin = origin.to_owned();
        let input = json!({ "workingDirectory": working_directory });
        let output = self
            .runtime
            .spawn_blocking(move || call(&base, &token, Some(&origin), "bench.open", input, true))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
        output["benchId"]
            .as_str()
            .map(|bench| (bench.to_owned(), instance))
            .ok_or_else(|| "the server returned no bench id".to_owned())
    }

    /// 창 폐기(`desktop.retireWindow`). 진행 중 수를 세어 `flush`가 기다릴 수 있게 한다. 서버에 붙은 적이 없으면
    /// 새로 띄우지 않는다(닫는 창 때문에 서버를 기동하지 않음). 앱은 분리 실행판(`retire_window_detached`)을 쓴다.
    async fn retire_window_checked(
        self: &Arc<Self>,
        label: &str,
        incarnation: &str,
        close_bench: bool,
    ) -> Result<Value, String> {
        self.pending.fetch_add(1, Ordering::SeqCst);
        let result = self.retire_inner(label, incarnation, close_bench).await;
        self.settle_one();
        result
    }

    async fn retire_inner(
        &self,
        label: &str,
        incarnation: &str,
        close_bench: bool,
    ) -> Result<Value, String> {
        let descriptor = match self.snapshot().await {
            Some(descriptor) => descriptor,
            None => match self.reattach().await {
                Some(descriptor) => descriptor,
                None => return Ok(Value::Null),
            },
        };
        self.retire_on(&descriptor, label, incarnation, close_bench)
            .await
    }

    async fn retire_on(
        &self,
        descriptor: &Descriptor,
        label: &str,
        incarnation: &str,
        close_bench: bool,
    ) -> Result<Value, String> {
        let input =
            json!({ "label": label, "incarnation": incarnation, "closeBench": close_bench });
        let key = format!("retire-window:{label}:{incarnation}:{close_bench}");
        match self
            .owner_command_with_key(
                descriptor,
                "desktop.retireWindow",
                input.clone(),
                key.clone(),
            )
            .await
        {
            Ok(output) => Ok(output),
            Err(CallError::Transport(error))
                if self.instance_is_live(&descriptor.instance_id).await =>
            {
                eprintln!(
                    "[workbench-server] desktop.retireWindow failed on a live instance (retrying same key): {error}"
                );
                self.owner_command_with_key(descriptor, "desktop.retireWindow", input, key)
                    .await
                    .map_err(|error| error.to_string())
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// 연결을 잃은 뒤 떠 있는 서버에 다시 붙는다(창 폐기용). 서버를 띄우지 않는다: 붙은 적이 없거나 종료 중이면, 또는
    /// 안내 파일의 서버가 확인을 통과하지 않으면(서버가 끝났으면 그 작업대도 없다) `None`.
    async fn reattach(&self) -> Option<Descriptor> {
        if self.exiting.load(Ordering::SeqCst) {
            return None;
        }
        self.reattach_for_retire().await
    }

    /// `reattach`와 같되 종료 표시를 보지 않는다 — 종료 **전에** 맡은 종료 폐기가 쓴다(OCR 2차 M1). 서버를 띄우지 않는다.
    async fn reattach_for_retire(&self) -> Option<Descriptor> {
        if !self.ever_connected.load(Ordering::SeqCst) {
            return None;
        }
        let dir = server_dir(&self.data_dir);
        self.runtime
            .spawn_blocking(move || {
                let descriptor = read_descriptor(&dir).ok().flatten()?;
                verify(&descriptor).ok().map(|_| descriptor)
            })
            .await
            .ok()
            .flatten()
    }

    /// 종료 경로: 진행 중 폐기를 상한 안에서 기다리고 임대를 푼다. `close_all_benches`는 부르지 않는다(앱 종료 ≠ 창 닫기).
    /// 연결 상태 잠금도 상한 안에서만 기다린다(OCR M1).
    async fn release_for_exit(self: &Arc<Self>, limit: Duration) {
        self.exiting.store(true, Ordering::SeqCst);
        let deadline = tokio::time::Instant::now() + limit;
        let _ = tokio::time::timeout_at(deadline, async {
            loop {
                let settled = self.settled.notified();
                tokio::pin!(settled);
                settled.as_mut().enable();
                if self.pending.load(Ordering::SeqCst) == 0 {
                    return;
                }
                settled.await;
            }
        })
        .await;
        let state = match tokio::time::timeout_at(deadline, self.connected.lock()).await {
            Ok(mut connected) => connected.take(),
            Err(_) => None,
        };
        if let Some(Connected {
            descriptor,
            lease_id: Some(lease_id),
        }) = state
        {
            let _ = tokio::time::timeout_at(
                deadline.max(tokio::time::Instant::now() + Duration::from_millis(200)),
                self.owner_call(
                    &descriptor,
                    "lease.release",
                    json!({ "leaseId": lease_id }),
                    true,
                ),
            )
            .await;
        }
    }

    /// 창 `Destroyed`에서 부른다: 진행 중 수를 **곧바로** 올린 뒤 폐기를 띄운다. 종료 경로의 `release_for_exit`가 task의
    /// 첫 poll보다 먼저 돌아도 이 폐기를 기다린다.
    pub fn retire_window_detached(
        self: &Arc<Self>,
        label: String,
        incarnation: String,
        close_bench: bool,
    ) {
        self.pending.fetch_add(1, Ordering::SeqCst);
        let server = self.clone();
        self.runtime.spawn(async move {
            let result = server.retire_inner(&label, &incarnation, close_bench).await;
            if let Err(error) = result {
                eprintln!("[workbench-server] failed to retire window {label}: {error}");
            }
            server.settle_one();
        });
    }

    /// 종료 경로(Codex 코드 리뷰): 살아 있는 창을 모두 `closeBench:false`로 폐기해 둔다(`release_for_exit`가 상한 안에서
    /// 기다린다). 정상 Quit은 `Destroyed` 없이 `Exit`만 오므로(R8) 이것이 없으면 창 토큰이 만료까지 유효하다.
    ///
    /// OCR 2차 M1: 이미 연결을 잃었어도 거두도록, 안내를 한 번(스냅샷 또는 다시 붙기, 서버 기동 없음) 구하고 그 서버에 모든
    /// 창을 폐기한다. 진행 중 수는 곧바로 올려 `release_for_exit`가 기다리게 하고, 종료 표시는 이 폐기를 막지 않는다.
    pub fn retire_windows_for_exit(self: &Arc<Self>, windows: Vec<(String, String)>) {
        if windows.is_empty() {
            return;
        }
        let count = windows.len();
        self.pending.fetch_add(count, Ordering::SeqCst);
        let server = self.clone();
        self.runtime.spawn(async move {
            let descriptor = match server.snapshot().await {
                Some(descriptor) => Some(descriptor),
                None => server.reattach_for_retire().await,
            };
            for (label, incarnation) in windows {
                if let Some(descriptor) = &descriptor
                    && let Err(error) = server
                        .retire_on(descriptor, &label, &incarnation, false)
                        .await
                {
                    eprintln!(
                        "[workbench-server] failed to retire window {label} at exit: {error}"
                    );
                }
                server.settle_one();
            }
        });
    }

    fn settle_one(&self) {
        if self.pending.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.settled.notify_waiters();
        }
    }

    pub fn pending_retirements(&self) -> usize {
        self.pending.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use workbench_core::application::workbench_runtime::RuntimeAdapters;
    use workbench_host::{
        assembly::{HostAssembly, HostOptions, assemble},
        lifecycle::{
            descriptor::write_descriptor, identity::OwnerIdentity, lock::ensure_server_dir,
        },
    };

    use super::*;

    const ORIGIN: &str = "tauri://localhost";

    struct Running {
        runtime: tokio::runtime::Runtime,
        host: HostAssembly,
        dir: tempfile::TempDir,
        work: String,
    }

    /// 프로세스 안의 host 조립 + 안내 파일: `ensure`는 확인을 통과한 안내로 붙고 서버를 띄우지 않는다.
    fn running_server() -> Running {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let work = dir.path().join("work");
        std::fs::create_dir_all(&work).unwrap();
        let identity = OwnerIdentity::generate();
        let mut options = HostOptions::new(
            data.clone(),
            RuntimeAdapters::production(),
            "test",
            runtime.handle().clone(),
        );
        options.owner = Some(identity.identity().clone());
        let host = assemble(options).unwrap();
        let descriptor = Descriptor::for_endpoint(
            "server",
            &identity,
            identity.token(),
            host.runtime.epoch(),
            host.http.as_ref().unwrap().base_url(),
            "test",
        );
        write_descriptor(&ensure_server_dir(&data).unwrap(), &descriptor).unwrap();
        Running {
            runtime,
            host,
            dir,
            work: std::fs::canonicalize(work)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        }
    }

    #[test]
    fn shared_interface_retires_from_a_sync_hook_and_preserves_another_client() {
        let server = running_server();
        let make_client = || {
            DesktopConnection::new(DesktopConnectionConfig {
                data_dir: server.dir.path().join("data"),
                executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
                runtime: server.runtime.handle().clone(),
                shutdown_limit: EXIT_FLUSH_LIMIT,
            })
        };
        let first = make_client();
        let other = make_client();
        let identity = || WindowIdentity {
            label: "main",
            incarnation: "i1",
            origin: ORIGIN,
        };
        let other_identity = || WindowIdentity {
            label: "main",
            incarnation: "other-i1",
            origin: ORIGIN,
        };
        let (first_connection, other_connection, other_bench) = server.runtime.block_on(async {
            let first_connection = first.window_connection(identity()).await.unwrap();
            let other_connection = other.window_connection(other_identity()).await.unwrap();
            // Native shells create a fresh incarnation even when their window labels match.
            assert_ne!(first_connection.token, other_connection.token);
            let (bench, _) = other
                .open_bench_on("main", "other-i1", ORIGIN, &server.work)
                .await
                .unwrap();
            (first_connection, other_connection, bench)
        });
        let serialized = serde_json::to_value(&first_connection).unwrap();
        assert_eq!(serialized.as_object().unwrap().len(), 4);
        assert!(serialized.get("ownerToken").is_none());
        assert_eq!(serialized["incarnation"], "i1");

        assert!(tokio::runtime::Handle::try_current().is_err());
        // The native Destroyed hook runs outside Tokio; the injected handle must still spawn it.
        first.retire_window_detached("main".into(), "i1".into(), false);
        server.runtime.block_on(first.shutdown());
        assert_eq!(first.pending_retirements(), 0);

        let handshake = |connection: &WindowConnection| {
            call(
                &connection.base_url,
                &connection.token,
                Some(ORIGIN),
                "bench.list",
                json!({}),
                false,
            )
        };
        assert!(
            handshake(&first_connection).is_err(),
            "retired credentials cannot be used"
        );
        assert!(
            handshake(&other_connection).is_ok(),
            "other client credentials remain valid"
        );
        server.runtime.block_on(async {
            let descriptor = other.connect().await.unwrap();
            let status = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "server.status",
                json!({}),
                false,
            )
            .unwrap();
            assert_eq!(status["leases"], json!(1));
            let benches = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "bench.list",
                json!({}),
                false,
            )
            .unwrap();
            assert!(benches.to_string().contains(&other_bench));
            other.retire_window(other_identity(), false).await.unwrap();
            other.shutdown().await;
            server.host.shutdown().await;
        });
    }

    #[test]
    fn the_desktop_attaches_leases_opens_a_window_bench_and_retires_it() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client
                .connect()
                .await
                .expect("attach to the running server");
            let status = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "server.status",
                json!({}),
                false,
            )
            .unwrap();
            assert_eq!(
                status["leases"],
                json!(1),
                "the desktop holds one lease: {status}"
            );

            let (_, token, _) = client
                .issue_window_token("session-a", "i1", ORIGIN)
                .await
                .unwrap();
            assert!(!token.is_empty());
            let bench = client
                .open_bench("session-a", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            let listed = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "bench.list",
                json!({}),
                false,
            )
            .unwrap();
            assert!(listed.to_string().contains(&bench), "{listed}");

            let retired = client
                .retire_window_checked("session-a", "i1", true)
                .await
                .unwrap();
            assert_eq!(retired["closedBenches"], json!([bench]), "{retired}");
            assert_eq!(client.pending_retirements(), 0);
            // 폐기한 창에는 더 발급하지 않는다(tombstone).
            assert!(
                client
                    .issue_window_token("session-a", "i1", ORIGIN)
                    .await
                    .is_err()
            );

            client.release_for_exit(EXIT_FLUSH_LIMIT).await;
            let status = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "server.status",
                json!({}),
                false,
            )
            .unwrap();
            assert_eq!(
                status["leases"],
                json!(0),
                "exit released the lease: {status}"
            );
        });
        server.runtime.block_on(server.host.shutdown());
    }

    #[test]
    fn a_lost_retire_response_is_retried_with_the_same_idempotency_key() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let bench = client
                .open_bench("session-retry", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            client.drop_next_response_of("desktop.retireWindow");
            let replay = client
                .retire_window_checked("session-retry", "i1", true)
                .await
                .expect("same-key retry returns the stored result");
            assert_eq!(replay["closedBenches"], json!([bench]), "{replay}");
            assert_eq!(client.pending_retirements(), 0);
            assert!(
                client
                    .issue_window_token("session-retry", "i1", ORIGIN)
                    .await
                    .is_err(),
                "the retired subject stays retired"
            );
            let listed = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "bench.list",
                json!({}),
                false,
            )
            .unwrap();
            assert!(!listed.to_string().contains(&bench), "{listed}");
        });
        server.runtime.block_on(server.host.shutdown());
    }

    #[test]
    fn a_retire_that_did_not_reach_the_server_keeps_its_detached_intent_and_retries_on_the_same_instance()
     {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let bench = client
                .open_bench("session-not-applied", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            client.fail_next_before_send_of("desktop.retireWindow");
            client.retire_window_detached("session-not-applied".to_owned(), "i1".to_owned(), true);
            client.release_for_exit(EXIT_FLUSH_LIMIT).await;
            assert_eq!(client.pending_retirements(), 0);
            let after = read_descriptor(&server_dir(&server.dir.path().join("data")))
                .unwrap()
                .unwrap();
            assert_eq!(
                after.instance_id, descriptor.instance_id,
                "retirement retries the already verified instance instead of ensuring a new server"
            );
            assert_eq!(after.pid, descriptor.pid);
            let listed = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "bench.list",
                json!({}),
                false,
            )
            .unwrap();
            assert!(
                !listed.to_string().contains(&bench),
                "the preserved detached close intent eventually closes its bench: {listed}"
            );
            assert!(
                client
                    .issue_window_token("session-not-applied", "i1", ORIGIN)
                    .await
                    .is_err(),
                "the retried retirement sets the subject tombstone"
            );
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// 창 `Destroyed` 직후 앱이 끝나도(종료 경로가 폐기 task의 첫 poll보다 먼저 돌아도) 폐기는 흘려보내진다.
    #[test]
    fn an_exit_right_after_a_window_destroy_still_retires_that_window() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let bench = client
                .open_bench("session-b", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            client.retire_window_detached("session-b".into(), "i1".into(), true);
            assert_eq!(
                client.pending_retirements(),
                1,
                "counted before the task runs"
            );
            client.release_for_exit(EXIT_FLUSH_LIMIT).await;
            assert_eq!(client.pending_retirements(), 0);
            let listed = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "bench.list",
                json!({}),
                false,
            )
            .unwrap();
            assert!(
                !listed.to_string().contains(&bench),
                "the retired window's bench is closed: {listed}"
            );
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// OCR M1: 종료 경로는 연결 상태 잠금이 붙잡혀 있어도(느린 `ensure`가 쥐고 있는 경우) 상한 안에 끝난다.
    #[test]
    fn an_exit_is_bounded_while_the_connection_lock_is_held() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: dir.path().to_path_buf(),
            executable: PathBuf::from("/nonexistent/server"),
            runtime: runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        runtime.block_on(async {
            let held = client.connected.lock().await;
            let started = std::time::Instant::now();
            let finished = tokio::time::timeout(
                Duration::from_secs(5),
                client.release_for_exit(Duration::from_millis(200)),
            )
            .await;
            drop(held);
            assert!(
                finished.is_ok(),
                "the exit waited on the connection lock beyond its cap"
            );
            assert!(started.elapsed() < Duration::from_secs(2));
        });
    }

    /// OCR H1: 연결 상태를 잃은 뒤(갱신 실패·전송 오류)에도 창 폐기는 떠 있는 서버에 다시 붙어 작업대를 닫는다.
    #[test]
    fn a_retire_after_a_lost_connection_reattaches_to_the_running_server() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let bench = client
                .open_bench("session-c", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            client.forget(&descriptor.instance_id).await;
            let retired = client
                .retire_window_checked("session-c", "i1", true)
                .await
                .unwrap();
            assert_eq!(retired["closedBenches"], json!([bench]), "{retired}");
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// Codex 코드 리뷰: 정상 Quit(Cmd+Q·Dock·AppleScript)은 `Exit`만 오고 `Destroyed`가 없다. 종료 경로가 살아 있는 창을
    /// 모두 `closeBench:false`로 폐기해야, 앱이 끝난 뒤 그 창 토큰이 거절된다. 작업대(run)는 남는다.
    #[test]
    fn an_exit_retires_the_open_windows_without_closing_their_benches() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let bench = client
                .open_bench("session-q", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            let (base, token, _) = client
                .issue_window_token("session-q", "i1", ORIGIN)
                .await
                .unwrap();
            let handshake = |token: String, base: String| async move {
                tokio::task::spawn_blocking(move || {
                    workbench_host::lifecycle::client::request_with_origin(
                        &base,
                        "POST",
                        "/v1/system/handshake",
                        Some(&json!({ "supportedProtocolVersions": [1], "client": { "name": "t", "version": "0" } })),
                        Some(&token),
                        Some(ORIGIN),
                    )
                    .unwrap()
                    .0
                })
                .await
                .unwrap()
            };
            assert_eq!(handshake(token.clone(), base.clone()).await, 200);

            client.retire_windows_for_exit(vec![("session-q".to_owned(), "i1".to_owned())]);
            client.release_for_exit(EXIT_FLUSH_LIMIT).await;

            assert_eq!(
                handshake(token, base).await,
                401,
                "the quitting app's window token is rejected"
            );
            let benches = tokio::task::spawn_blocking(move || {
                workbench_host::lifecycle::calls::call(
                    &descriptor.base_url,
                    &descriptor.owner_token,
                    None,
                    "bench.list",
                    json!({}),
                    false,
                )
                .unwrap()
            })
            .await
            .unwrap();
            assert!(
                benches.to_string().contains(&bench),
                "the bench stays on the server: {benches}"
            );
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// OCR 2차 H1: 서버가 끝났거나 다른 인스턴스가 안내 파일을 차지했으면, 갱신의 재시도 단계가 안내 파일을 다시 확인해
    /// 옛 인스턴스를 잊는다. 다음 `connect`는 새 인스턴스에 붙는다(낡은 작업대 대응을 쓰지 않게).
    #[test]
    fn a_renewal_against_a_replaced_server_forgets_the_old_instance() {
        let old = running_server();
        let data = old.dir.path().join("data");
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: data.clone(),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: old.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        let old_instance = old
            .runtime
            .block_on(async { client.connect().await.unwrap().instance_id });
        old.runtime.block_on(old.host.shutdown());
        // 다른 서버가 같은 데이터 디렉터리의 안내 파일을 차지한다(새 인스턴스).
        let new = running_server();
        let replaced = read_descriptor(&server_dir(&new.dir.path().join("data")))
            .unwrap()
            .unwrap();
        write_descriptor(&ensure_server_dir(&data).unwrap(), &replaced).unwrap();
        new.runtime.block_on(async {
            let step = client.renew_once(&old_instance).await;
            assert_eq!(step, None, "the renewal stops for the replaced instance");
            assert_eq!(
                client.current_instance().await,
                None,
                "the old instance is forgotten"
            );
            let attached = client.connect().await.unwrap();
            assert_eq!(attached.instance_id, replaced.instance_id);
        });
        new.runtime.block_on(new.host.shutdown());
    }

    /// OCR 2차 H1: 안내 파일이 없어졌으면(서버가 끝남) 옛 인스턴스를 잊는다.
    #[test]
    fn a_renewal_after_the_server_is_gone_forgets_the_instance() {
        let server = running_server();
        let data = server.dir.path().join("data");
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: data.clone(),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let instance = client.connect().await.unwrap().instance_id;
            server.host.shutdown().await;
            std::fs::remove_file(server_dir(&data).join("server.json")).unwrap();
            assert_eq!(client.renew_once(&instance).await, None);
            assert_eq!(client.current_instance().await, None);
        });
    }

    /// Codex r5(apps high): 창 토큰 발급의 응답 하나를 잃어도(전송 오류) 살아 있는 같은 인스턴스를 잊지 않는다. 서버가
    /// `drainingWait`이면 잊은 뒤의 `connect`→`ensure`가 서빙이 아닌 그 서버를 거절해 토큰 발급이 다시 되지 않고, 갱신
    /// task도 끝나 임대가 만료된다(임대가 없으면 미소비 교환이 정지를 막지 않음). 실패 주입: 요청은 실제 서버가 처리하고
    /// 클라이언트가 응답만 버린다.
    #[test]
    fn a_lost_token_response_from_a_draining_server_keeps_the_connection() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            // 활동 작업(예약)이 있어 wait 비우기가 끝나지 않는다.
            let _work = server
                .host
                .runtime
                .server_control()
                .work_gate()
                .reserve(
                    workbench_core::application::work_gate::ReservationKind::Call,
                    None,
                )
                .unwrap();
            let drained = client
                .owner_call(&descriptor, "server.stop", json!({ "mode": "wait" }), true)
                .await
                .unwrap();
            assert_eq!(drained["state"], "drainingWait", "{drained}");

            client.drop_next_response_of("desktop.issueWindowToken");
            let issued = client.issue_window_token("session-r5", "i1", ORIGIN).await;
            assert!(!client.response_drop_pending(), "the injected loss happened");
            let (base, token, _) =
                issued.expect("the token is issued again on the same live instance");
            assert_eq!(
                client.current_instance().await,
                Some(descriptor.instance_id.clone()),
                "the draining server is not forgotten"
            );
            assert_eq!(
                client.renew_once(&descriptor.instance_id).await,
                Some(RenewalStep::Renewed),
                "the lease keeps renewing on the same instance"
            );
            let status = tokio::task::spawn_blocking(move || {
                workbench_host::lifecycle::client::request_with_origin(
                    &base,
                    "POST",
                    "/v1/system/handshake",
                    Some(&json!({ "supportedProtocolVersions": [1], "client": { "name": "t", "version": "0" } })),
                    Some(&token),
                    Some(ORIGIN),
                )
                .unwrap()
                .0
            })
            .await
            .unwrap();
            assert_eq!(status, 200, "the reissued window token works");
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// 대조: 서버가 실제로 없어졌으면(끝점 불응 + 소유 잠금 빔) 전송 오류 뒤 잊는다.
    #[test]
    fn a_transport_error_from_a_gone_server_forgets_it() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            server.host.shutdown().await;
            assert!(
                client
                    .issue_window_token("session-r5g", "i1", ORIGIN)
                    .await
                    .is_err()
            );
            assert_ne!(
                client.current_instance().await,
                Some(descriptor.instance_id),
                "a gone server is forgotten"
            );
        });
    }

    /// OCR 3차 M2: 살아 있는 서버(소유 잠금을 쥔 채)가 잠시 응답하지 않을 때(부하·절전 복귀) 한 번의 실패로 잊지 않는다.
    /// 잊으면 갱신이 영원히 멈추고, 임대가 만료돼 서버가 유휴 정지할 수 있다. 확실한 증거(안내 파일 없음·다른 인스턴스·
    /// 소유 잠금이 비어 있음)일 때만 잊는다.
    #[test]
    fn a_transient_failure_of_a_live_server_keeps_the_connection() {
        let server = running_server();
        let data = server.dir.path().join("data");
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: data.clone(),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let instance = client.connect().await.unwrap().instance_id;
            // 살아 있는 서버 = 소유 잠금을 쥔 프로세스. 끝점만 잠시 응답하지 않게 한다(안내 파일은 그대로).
            let _owner = workbench_host::lifecycle::lock::try_owner_lock(&data)
                .unwrap()
                .expect("owner lock");
            server.host.shutdown().await;
            assert_eq!(
                client.renew_once(&instance).await,
                Some(RenewalStep::Retry),
                "a transient failure is retried"
            );
            assert_eq!(client.current_instance().await, Some(instance));
        });
    }

    /// Codex r6(apps high): 안내 파일을 **읽지 못함**(권한·EMFILE·I/O 오류)은 서버 소멸의 증거가 아니다. 살아 있는 서버(소유
    /// 잠금 보유)가 잠시 응답하지 않는데 안내 파일 읽기도 실패하면, 갱신과 토큰 재발급 경로 모두 같은 인스턴스를 유지하고
    /// `ensure`로 가지 않는다. 주입: 안내 파일 권한을 000으로 바꿔 실제 OS 읽기 오류(EACCES)를 낸다.
    #[test]
    fn a_descriptor_read_error_on_a_live_server_keeps_the_connection() {
        use std::os::unix::fs::PermissionsExt;
        let server = running_server();
        let data = server.dir.path().join("data");
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: data.clone(),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        let descriptor_file = server_dir(&data).join("server.json");
        server.runtime.block_on(async {
            let instance = client.connect().await.unwrap().instance_id;
            let _owner = workbench_host::lifecycle::lock::try_owner_lock(&data)
                .unwrap()
                .expect("owner lock");
            server.host.shutdown().await;
            std::fs::set_permissions(&descriptor_file, std::fs::Permissions::from_mode(0o000))
                .unwrap();
            assert!(
                std::fs::read(&descriptor_file).is_err(),
                "the injected read error is real"
            );
            let renewed = client.renew_once(&instance).await;
            let issued = client.issue_window_token("session-r", "i1", ORIGIN).await;
            std::fs::set_permissions(&descriptor_file, std::fs::Permissions::from_mode(0o600))
                .unwrap();
            assert_eq!(renewed, Some(RenewalStep::Retry), "renewal keeps retrying");
            let error = issued.expect_err("the endpoint is down");
            assert!(
                !error.contains("agentic-workbench-server") && !error.contains("No such file"),
                "the token path does not fall back to ensure: {error}"
            );
            assert_eq!(
                client.current_instance().await,
                Some(instance),
                "the live instance is kept"
            );
        });
    }

    /// 비정상 종료한 서버(안내 파일은 남았지만 소유 잠금이 비어 있음)는 잊는다.
    #[test]
    fn a_renewal_after_a_crash_forgets_the_instance() {
        let server = running_server();
        let data = server.dir.path().join("data");
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: data.clone(),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let instance = client.connect().await.unwrap().instance_id;
            server.host.shutdown().await;
            assert_eq!(client.renew_once(&instance).await, None);
            assert_eq!(client.current_instance().await, None);
        });
    }

    /// OCR 2차 M1: 종료 때 이미 연결을 잃었어도(갱신 실패 등) 종료 폐기는 떠 있는 서버에 다시 붙어 창 토큰을 거둔다.
    /// 서버를 띄우지는 않는다. 작업대는 남는다.
    #[test]
    fn an_exit_after_a_lost_connection_still_retires_the_open_windows() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let bench = client
                .open_bench("session-x", "i1", ORIGIN, &server.work)
                .await
                .unwrap();
            let (base, token, _) = client
                .issue_window_token("session-x", "i1", ORIGIN)
                .await
                .unwrap();
            client.forget(&descriptor.instance_id).await;
            client.retire_windows_for_exit(vec![("session-x".to_owned(), "i1".to_owned())]);
            client.release_for_exit(EXIT_FLUSH_LIMIT).await;
            let status = tokio::task::spawn_blocking(move || {
                workbench_host::lifecycle::client::request_with_origin(
                    &base,
                    "POST",
                    "/v1/system/handshake",
                    Some(&json!({ "supportedProtocolVersions": [1], "client": { "name": "t", "version": "0" } })),
                    Some(&token),
                    Some(ORIGIN),
                )
                .unwrap()
                .0
            })
            .await
            .unwrap();
            assert_eq!(status, 401, "the window token is rejected after the exit");
            let benches = tokio::task::spawn_blocking(move || {
                workbench_host::lifecycle::calls::call(
                    &descriptor.base_url,
                    &descriptor.owner_token,
                    None,
                    "bench.list",
                    json!({}),
                    false,
                )
                .unwrap()
            })
            .await
            .unwrap();
            assert!(benches.to_string().contains(&bench), "{benches}");
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// 종료 뒤 늦게 온 폐기는 서버에 다시 붙지 않는다(종료 중 서버 기동·재연결 없음).
    #[test]
    fn a_retire_after_the_exit_does_not_reconnect() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            client.connect().await.unwrap();
            client.release_for_exit(EXIT_FLUSH_LIMIT).await;
            let retired = client.retire_window_checked("session-d", "i1", true).await;
            assert_eq!(retired, Ok(Value::Null));
        });
        server.runtime.block_on(server.host.shutdown());
    }

    /// OCR H1: 갱신 한 번의 실패는 연결을 잊지 않는다. 임대가 없어졌으면(`notFound`) 다시 잡는다.
    #[test]
    fn a_renewal_failure_is_retried_and_an_expired_lease_is_reacquired() {
        assert_eq!(
            renewal_step(&Ok(json!({ "ttlSeconds": 30 }))),
            RenewalStep::Renewed
        );
        assert_eq!(
            renewal_step(&Err(CallError::Transport("timed out".into()))),
            RenewalStep::Retry
        );
        assert_eq!(
            renewal_step(&Err(CallError::Fault {
                status: 503,
                code: "draining".into(),
                message: String::new(),
            })),
            RenewalStep::Retry
        );
        assert_eq!(
            renewal_step(&Err(CallError::Fault {
                status: 404,
                code: "notFound".into(),
                message: String::new(),
            })),
            RenewalStep::Reacquire
        );
    }

    #[test]
    fn a_lost_lease_is_acquired_again_by_the_renewal() {
        let server = running_server();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: server.dir.path().join("data"),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: server.runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        server.runtime.block_on(async {
            let descriptor = client.connect().await.unwrap();
            let lease = client
                .connected
                .lock()
                .await
                .as_ref()
                .and_then(|state| state.lease_id.clone())
                .unwrap();
            // 서버가 임대를 거둔 상태(TTL 만료와 같다).
            call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "lease.release",
                json!({ "leaseId": lease }),
                true,
            )
            .unwrap();
            let step = client.renew_once(&descriptor.instance_id).await;
            assert_eq!(step, Some(RenewalStep::Reacquire));
            let status = call(
                &descriptor.base_url,
                &descriptor.owner_token,
                None,
                "server.status",
                json!({}),
                false,
            )
            .unwrap();
            assert_eq!(
                status["leases"],
                json!(1),
                "the lease is held again: {status}"
            );
            assert_eq!(
                client.current_instance().await,
                Some(descriptor.instance_id.clone()),
                "the connection is kept"
            );
            // 다시 잡은 임대가 이어서 갱신된다.
            assert_eq!(
                client.renew_once(&descriptor.instance_id).await,
                Some(RenewalStep::Renewed)
            );
        });
        server.runtime.block_on(server.host.shutdown());
    }

    #[test]
    fn retiring_without_a_server_connection_never_starts_a_server() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: dir.path().to_path_buf(),
            executable: PathBuf::from("/nonexistent/server"),
            runtime: runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        let result = runtime.block_on(client.retire_window_checked("session-x", "i1", true));
        assert_eq!(result, Ok(Value::Null));
        assert!(
            !dir.path().join("workbench").exists(),
            "no server directory was created"
        );
    }

    #[test]
    fn a_missing_server_executable_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let client = DesktopConnection::new(DesktopConnectionConfig {
            data_dir: dir.path().to_path_buf(),
            executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
            runtime: runtime.handle().clone(),
            shutdown_limit: EXIT_FLUSH_LIMIT,
        });
        let error = runtime.block_on(client.connect()).unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn executable_discovery_prefers_explicit_then_sibling_then_dev_output() {
        let dir = tempfile::tempdir().unwrap();
        let sibling = dir.path().join("sibling");
        let dev = dir.path().join("dev");
        std::fs::write(&dev, b"").unwrap();
        let explicit = PathBuf::from("/explicit/server");
        assert_eq!(
            pick_executable(
                Some(explicit.clone()),
                Some(sibling.clone()),
                std::slice::from_ref(&dev)
            ),
            explicit
        );
        assert_eq!(
            pick_executable(None, Some(sibling.clone()), std::slice::from_ref(&dev)),
            dev,
            "missing sibling falls back to dev output"
        );
        std::fs::write(&sibling, b"").unwrap();
        assert_eq!(
            pick_executable(None, Some(sibling.clone()), std::slice::from_ref(&dev)),
            sibling
        );
        let none = dir.path().join("none");
        assert_eq!(
            pick_executable(None, Some(none.clone()), &[]),
            none,
            "nothing found: report the sibling path"
        );
    }

    /// Codex r5(apps high) 종단 시나리오: 비우는 서버에서 창 토큰 응답 하나를 잃어도, 데스크톱은 같은 인스턴스와 임대를
    /// 유지하고 **다시 받은 창 토큰**으로 대기 교환을 이어 가기(K)로 전달하며, 서버는 감시 루프로 멈춘다.
    ///
    /// 실제: host 조립(런타임 + HTTP) + 감시 루프(`run_until_stopped`), 가짜 ACP agent 두 run(r2는 turn 문으로 바쁨),
    /// 교환 원장(동기화·보내기·확인), 소유자 `server.stop{wait}`, 임대 갱신, 창 토큰으로 `run.sendPrompt`.
    /// 주입: 클라이언트가 `desktop.issueWindowToken`의 응답 하나를 **서버가 처리한 뒤** 버린다(응답 유실 모양, 네트워크 단절 아님).
    /// 대신하는 것: 패널 대기열의 라우팅·전송은 시험이 한다(키·continuation은 043 화면 계약 그대로).
    mod exchange_after_a_lost_token {
        use std::time::{Duration, Instant};

        use workbench_host::lifecycle::monitor::{MonitorOptions, run_until_stopped};

        use super::*;

        const BOUND: Duration = Duration::from_secs(20);

        fn agent_command(log: &std::path::Path, extra: &str) -> String {
            format!(
                "python3 {} --log {} {extra}",
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../workbench-core/tests/support/agents/fake_acp_permission_agent.py")
                    .display(),
                log.display()
            )
        }

        async fn owner(
            client: &DesktopConnection,
            descriptor: &Descriptor,
            operation: &'static str,
            input: Value,
            command: bool,
        ) -> Value {
            client
                .owner_call(descriptor, operation, input, command)
                .await
                .unwrap_or_else(|error| panic!("{operation}: {error:?}"))
        }

        async fn until(what: &str, mut ready: impl AsyncFnMut() -> bool) {
            let deadline = Instant::now() + BOUND;
            while !ready().await {
                assert!(Instant::now() < deadline, "timed out waiting for {what}");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }

        #[test]
        fn a_lost_token_response_during_a_wait_stop_still_delivers_the_exchange_and_stops() {
            let server = running_server();
            let client = DesktopConnection::new(DesktopConnectionConfig {
                data_dir: server.dir.path().join("data"),
                executable: PathBuf::from("/nonexistent/agentic-workbench-server"),
                runtime: server.runtime.handle().clone(),
                shutdown_limit: EXIT_FLUSH_LIMIT,
            });
            let control = std::sync::Arc::clone(server.host.runtime.server_control());
            server.runtime.spawn(run_until_stopped(
                std::sync::Arc::clone(&control),
                MonitorOptions {
                    idle_timeout: Duration::from_secs(3600),
                    tick: Duration::from_millis(20),
                },
            ));
            let gate = server.dir.path().join("r2-end-turn");
            let (log1, log2) = (
                server.dir.path().join("agent-r1.log"),
                server.dir.path().join("agent-r2.log"),
            );
            server.runtime.block_on(async {
                // 1. 연결(데스크톱 임대) + 창 토큰으로 작업대 열기 + run 둘(r2는 첫 turn이 문에서 바쁨).
                let descriptor = client.connect().await.unwrap();
                let (bench, _) = client.open_bench_on("session-e2e", "i1", ORIGIN, &server.work).await.unwrap();
                for (run, log, extra) in [("r1", &log1, String::new()), ("r2", &log2, format!("--end-turn-gate {}", gate.display()))] {
                    owner(&client, &descriptor, "run.start", json!({ "benchId": bench, "request": {
                        "goal": "g", "agentId": "fake-acp", "runId": run, "autoAllow": true,
                        "agentCommand": agent_command(log, &extra), "cwd": server.work } }), true).await;
                }
                let gate_state = control.work_gate();
                until("r2 busy in its first turn", async || gate_state.busy_run_count("r2") > 0).await;

                // 2. 교환: 동기화 → 보내기(queue) → 확인(화면 원장처럼 확인이 전송보다 먼저).
                owner(&client, &descriptor, "exchange.syncWorkspace", json!({ "benchId": bench, "request": {
                    "worktreePath": server.work, "revision": 1, "focusedPanelId": "main",
                    "panels": [
                        {"panelId": "main", "title": "Main", "runId": "r1", "status": "running"},
                        {"panelId": "extra", "title": "Extra", "runId": "r2", "status": "running"} ] } }), true).await;
                owner(&client, &descriptor, "exchange.send", json!({ "benchId": bench, "request": {
                    "requestId": "q1", "sourcePanelId": "main", "sourceRunId": "r1",
                    "targetPanelId": "extra", "targetRunId": "r2", "message": "hello peer", "delivery": "queue" } }), true).await;
                owner(&client, &descriptor, "exchange.acknowledge", json!({ "benchId": bench, "request": {
                    "requestId": "q1", "targetPanelId": "extra", "outcome": "delivered", "reason": null } }), true).await;

                // 3. wait 비우기: 데스크톱 임대가 있어 미소비 교환이 활동 작업이다.
                let drained = owner(&client, &descriptor, "server.stop", json!({ "mode": "wait" }), true).await;
                assert_eq!(drained["state"], "drainingWait", "{drained}");
                let status = owner(&client, &descriptor, "server.status", json!({}), false).await;
                assert_eq!(status["activeWork"]["pendingExchanges"], 1, "{status}");
                assert!(!*control.stopped().borrow(), "not stopping while the exchange is pending");

                // 4. 주입: 창 토큰 응답 하나 유실 → 같은 인스턴스에서 다시 받고, 임대도 갱신된다.
                client.drop_next_response_of("desktop.issueWindowToken");
                let (base, token, _) = client
                    .issue_window_token("session-e2e", "i1", ORIGIN)
                    .await
                    .expect("the window token is reissued on the same instance");
                assert!(!client.response_drop_pending(), "the injected loss happened");
                assert_eq!(client.current_instance().await, Some(descriptor.instance_id.clone()));
                assert_eq!(client.renew_once(&descriptor.instance_id).await, Some(RenewalStep::Renewed));

                // 5. 권한·turn 끝(제어) → 다시 받은 창 토큰으로 이어 가기 전달(K, 전달 키 + continuation).
                std::fs::write(&gate, b"").unwrap();
                let log2_view = log2.clone();
                let deadline = Instant::now() + BOUND;
                while gate_state.busy_run_count("r2") != 0 {
                    assert!(
                        Instant::now() < deadline,
                        "timed out waiting for r2 to finish its turn; agent log: {}",
                        std::fs::read_to_string(&log2_view).unwrap_or_default()
                    );
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                assert!(!*control.stopped().borrow(), "the exchange still holds the stop");
                let (base2, token2) = (base.clone(), token.clone());
                let bench2 = bench.clone();
                let delivered = tokio::task::spawn_blocking(move || {
                    let envelope = json!({
                        "protocolVersion": workbench_protocol::PROTOCOL_VERSION,
                        "operation": "run.sendPrompt", "requestId": "req-delivery-q1",
                        "idempotencyKey": "exchange-delivery:q1",
                        "input": { "benchId": bench2, "runId": "r2", "prompt": "hello peer",
                            "continuation": { "exchangeRequestId": "q1" } } });
                    workbench_host::lifecycle::client::request_with_origin(&base2, "POST", "/v1/calls", Some(&envelope), Some(&token2), Some(ORIGIN))
                })
                .await
                .unwrap()
                .expect("reachable");
                assert_eq!(delivered.0, 200, "the continuation is accepted during the drain: {}", delivered.1);

                // 6. 소비 → 활동 0 → 감시 루프가 멈춘다.
                let mut stopped = control.stopped();
                tokio::time::timeout(BOUND, stopped.wait_for(|stopped| *stopped))
                    .await
                    .expect("the monitor stops the server after the delivery")
                    .unwrap();
            });
            let lines = std::fs::read_to_string(&log2).unwrap_or_default();
            assert!(
                lines.contains("hello peer"),
                "the exchange prompt reached the agent: {lines}"
            );
            server.runtime.block_on(server.host.shutdown());
        }
    }
}
