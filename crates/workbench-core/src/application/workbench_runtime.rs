//! `Workbench` 구현체. protocol 검사 → authorization → handler dispatch.
//! 기동 순서(`bootstrap`): 디렉터리 → ledger open·migrate → GC → coordinator → reconcile → revision 캐시.

use std::sync::Arc;

use acp_agent_core::domain::events::{LifecycleStatus, RunEvent};
use async_trait::async_trait;
use chrono::Utc;
use workbench_protocol::{
    events::{parse_stream_id, StreamKind},
    operations::spec_for,
    AuthenticatedPrincipal, CallReply, CallRequest, EventEnvelope, EventStream, FaultCode,
    OperationKind, RequestId, Subscription, Workbench, WorkbenchFault, PROTOCOL_VERSION,
};

pub const MESSAGE_KEY_ON_QUERY: &str = "idempotencyKey is only accepted for command operations.";
use crate::application::drain::MESSAGE_STOPPING;

use crate::{
    application::{
        authorization,
        bench_service::{BenchServices, MESSAGE_BENCH_FORBIDDEN, MESSAGE_BENCH_NOT_FOUND},
        epoch_idempotency::{EpochIdempotency, EpochIdempotencyLimits},
        orchestration::{
            binding::{BindingChange, OrchestrationBindings},
            runtime::{OrchestrationConfig, OrchestrationRuntime, OrchestrationTerminalHook},
        },
        reconcilers::ReconcilerRegistry,
        registry::{CallContext, Registry},
    },
    domain::project_error::ProjectError,
    infrastructure::event_hub::{EventHub, EventHubLimits},
    infrastructure::{
        bench::in_memory_bench_registry::{BenchLimits, InMemoryBenchRegistry},
        fs::{
            acp_session_store::JsonAcpSessionStore,
            orchestration_store::JsonOrchestrationRepository,
        },
        orchestration::{
            bound_repository::BoundOrchestrationRepository,
            delivery_sink::DeliveryOrchestrationSink, worktree_guard::WorktreeGuards,
        },
        run::acp_run_engine::AcpRunEngine,
    },
    infrastructure::{
        data_paths::DataPaths,
        sqlite_ledger::SqliteOperationLedger,
        storage_coordinator::{Repositories, StorageCoordinator, STORE_AGGREGATES},
    },
    ports::{
        agent_catalog_reader::AgentCatalogReader,
        agent_usage_reader::AgentUsageReader,
        desktop_bridge::{DesktopBridge, RunLaunchDecorator, RunTerminalHook},
        event_publisher::RunEventPublisher,
        operation_ledger::{LedgerError, OperationLedger},
        provider_session_repository::ProviderSessionRepository,
        run_engine::RunEngine,
    },
};

/// 실행 환경을 읽는 어댑터(038 US3). 운영은 `production()`, 테스트는 stub을 넣는다.
#[derive(Clone)]
pub struct RuntimeAdapters {
    pub agent_catalog: Arc<dyn AgentCatalogReader>,
    pub agent_usage: Arc<dyn AgentUsageReader>,
    pub provider_sessions: Arc<dyn ProviderSessionRepository>,
    /// 이벤트 hub 한도(039). 테스트는 낮춘 값으로 overflow·정리를 재현한다.
    pub event_limits: EventHubLimits,
    /// run 기계(040). `None`이면 bootstrap이 acp-agent-core 기반 `AcpRunEngine`을 만든다. 테스트는 가짜 엔진.
    pub run_engine: Option<Arc<dyn RunEngine>>,
    /// 데스크톱 전달·run 종료 후처리·`run.start` 보강(040). 없으면 no-op.
    pub desktop: Option<Arc<dyn DesktopBridge>>,
    pub terminal_hook: Option<Arc<dyn RunTerminalHook>>,
    pub launch_decorator: Option<Arc<dyn RunLaunchDecorator>>,
    pub bench_limits: BenchLimits,
    pub idempotency_limits: EpochIdempotencyLimits,
    /// orchestration 동시 자식 수·자식 프로필(041). 운영은 환경 변수, 테스트는 직접 지정.
    pub orchestration: OrchestrationConfig,
    /// 작업 관문(044, research R14). 엔진·호출 입구·생명주기가 같은 관문을 쓴다.
    pub work_gate: Arc<crate::application::work_gate::WorkGate>,
}

impl RuntimeAdapters {
    /// 환경 변수 기반 agent catalog와 provider 로컬 세션 파일(오늘 command가 쓰던 구현).
    pub fn production() -> Self {
        Self {
            agent_catalog: Arc::new(
                acp_agent_core::infrastructure::agent_catalog::ConfigurableAgentCatalog::from_env(),
            ),
            agent_usage: Arc::new(crate::ports::agent_usage_reader::CliAgentUsageReader),
            provider_sessions: Arc::new(
                crate::infrastructure::fs::provider_session_repository::FsProviderSessionRepository::new(),
            ),
            event_limits: EventHubLimits::default(),
            run_engine: None,
            desktop: None,
            terminal_hook: None,
            launch_decorator: None,
            bench_limits: BenchLimits::default(),
            idempotency_limits: EpochIdempotencyLimits::default(),
            orchestration: OrchestrationConfig::from_env(),
            work_gate: crate::application::work_gate::WorkGate::new(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BootstrapError {
    #[error("Failed to create app data directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Ledger(#[from] LedgerError),
    #[error("{0}")]
    Storage(#[from] ProjectError),
}

/// 테스트 전용 주입점. `test-hooks` feature가 꺼진 빌드에서는 항상 no-op이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashPoint {
    AfterPending,
    AfterJsonSave,
    BeforeApplied,
}

impl CrashPoint {
    /// 부작용(JSON 저장 또는 Git 명령) 직후. Git 변경 테스트에서 의미가 드러나도록 붙인 이름이다.
    pub const AFTER_SIDE_EFFECT: CrashPoint = CrashPoint::AfterJsonSave;
}

/// 프로세스는 살아 있지만 특정 저장 단계가 실패하는 상황을 주입한다(crash와 달리 handler가 계속 실행된다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailPoint {
    /// JSON 저장은 성공했지만 ledger `complete` 트랜잭션이 실패한다.
    LedgerComplete,
}

#[derive(Default)]
pub struct TestHooks {
    #[cfg(feature = "test-hooks")]
    crash_point: std::sync::Mutex<Option<CrashPoint>>,
    #[cfg(feature = "test-hooks")]
    fail_point: std::sync::Mutex<Option<FailPoint>>,
    /// 042: 지점에서 멈출 시간(프로세스는 산다). 효과 뒤·기록 전 구간을 늘려 연결 단절을 재현한다.
    #[cfg(feature = "test-hooks")]
    pause: std::sync::Mutex<Option<(CrashPoint, std::time::Duration)>>,
    /// 042: 멈춤 구간에 들어간 요청의 멱등성 키.
    #[cfg(feature = "test-hooks")]
    paused: std::sync::Mutex<Vec<String>>,
    #[cfg(feature = "test-hooks")]
    paused_notify: tokio::sync::Notify,
}

impl TestHooks {
    #[cfg(feature = "test-hooks")]
    pub fn set_crash_point(&self, point: Option<CrashPoint>) {
        *self.crash_point.lock().unwrap() = point;
    }

    #[cfg(feature = "test-hooks")]
    pub fn set_fail_point(&self, point: Option<FailPoint>) {
        *self.fail_point.lock().unwrap() = point;
    }

    #[cfg(feature = "test-hooks")]
    pub fn set_pause(&self, pause: Option<(CrashPoint, std::time::Duration)>) {
        *self.pause.lock().unwrap() = pause;
    }

    /// `key` 요청이 멈춤 구간에 들어갈 때까지 기다린다.
    #[cfg(feature = "test-hooks")]
    pub async fn wait_paused(&self, key: &str, wait: std::time::Duration) {
        tokio::time::timeout(wait, async {
            loop {
                let notified = self.paused_notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if self
                    .paused
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|entered| entered == key)
                {
                    return;
                }
                notified.await;
            }
        })
        .await
        .expect("request reached the pause point");
    }

    /// 설정된 지점이면 표지를 남기고 그 시간만큼 멈춘다(blocking 구간에서 부른다).
    pub fn pause_at(&self, point: CrashPoint, key: Option<&str>) {
        #[cfg(feature = "test-hooks")]
        {
            let pause = *self.pause.lock().unwrap();
            if let Some((at, duration)) = pause {
                if at == point {
                    self.paused
                        .lock()
                        .unwrap()
                        .push(key.unwrap_or_default().to_owned());
                    self.paused_notify.notify_waiters();
                    std::thread::sleep(duration);
                }
            }
        }
        let _ = (point, key);
    }

    /// 설정된 지점이면 true. handler는 해당 저장 단계를 실패한 것으로 처리한다.
    pub fn should_fail(&self, point: FailPoint) -> bool {
        #[cfg(feature = "test-hooks")]
        {
            return *self.fail_point.lock().unwrap() == Some(point);
        }
        #[allow(unreachable_code)]
        {
            let _ = point;
            false
        }
    }

    /// 설정된 지점이면 `Err`를 돌려주어 handler를 그 자리에서 중단시킨다(프로세스 종료 흉내).
    pub fn crash_if(&self, point: CrashPoint) -> Result<(), CrashInjected> {
        #[cfg(feature = "test-hooks")]
        {
            if *self.crash_point.lock().unwrap() == Some(point) {
                return Err(CrashInjected(point));
            }
        }
        let _ = point;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrashInjected(pub CrashPoint);

/// 모르는 orchestration 묶임 스트림(041).
pub const MESSAGE_ORCHESTRATION_STREAM_NOT_FOUND: &str = "orchestration stream not found.";
/// 소유가 등록되지 않은 run 스트림(041 research R17): 기동되지 않은 id는 기다릴 수 없다.
pub const MESSAGE_RUN_STREAM_NOT_FOUND: &str = "run stream not found.";

pub struct WorkbenchRuntime {
    paths: DataPaths,
    events: Arc<EventHub>,
    ledger: Arc<SqliteOperationLedger>,
    coordinator: Arc<StorageCoordinator>,
    registry: Registry,
    reconcilers: ReconcilerRegistry,
    hooks: Arc<TestHooks>,
    benches: Arc<BenchServices>,
    orchestration: Arc<OrchestrationRuntime>,
    work_gate: Arc<crate::application::work_gate::WorkGate>,
    server_control: Arc<crate::application::server_control::ServerControl>,
}

/// run 종료 hook 여러 개를 차례로 부른다.
struct ChainedTerminalHook(Vec<Arc<dyn RunTerminalHook>>);

impl RunTerminalHook for ChainedTerminalHook {
    fn on_terminal(&self, run_id: &str) {
        for hook in &self.0 {
            hook.on_terminal(run_id);
        }
    }
}

struct RevokeRunOnTerminal(Arc<dyn RunLaunchDecorator>);

impl RunTerminalHook for RevokeRunOnTerminal {
    fn on_terminal(&self, run_id: &str) {
        self.0.revoke_run(run_id);
    }
}

impl WorkbenchRuntime {
    pub fn bootstrap(paths: DataPaths) -> Result<Arc<Self>, BootstrapError> {
        Self::bootstrap_with(paths, RuntimeAdapters::production())
    }

    pub fn bootstrap_with(
        paths: DataPaths,
        adapters: RuntimeAdapters,
    ) -> Result<Arc<Self>, BootstrapError> {
        paths.ensure_dirs()?;

        let ledger = Arc::new(SqliteOperationLedger::open(&paths)?);
        ledger.migrate()?;
        ledger.gc_expired(Utc::now())?;

        let coordinator = Arc::new(StorageCoordinator::new(Repositories::json(&paths)));
        for aggregate in STORE_AGGREGATES {
            coordinator.set_revision_of(aggregate, ledger.current_revision(aggregate)?);
        }

        // 세대: 기동마다 새로 만든다. 모든 이벤트·gap·describe가 같은 값을 싣는다(ADR core 0002).
        let epoch = uuid::Uuid::new_v4().to_string();
        let events = EventHub::with_watcher(
            epoch.clone(),
            adapters.event_limits,
            Some(crate::infrastructure::fs::worktree_watcher::start_watch()),
        );

        let engine: Arc<dyn RunEngine> = match adapters.run_engine.clone() {
            Some(engine) => engine,
            None => Arc::new(AcpRunEngine::new(
                acp_agent_core::infrastructure::agent_session_registry::AppState::default(),
                Arc::new(JsonAcpSessionStore::from_paths(&paths)),
            )),
        };
        // 044: 엔진이 prompt 실행을 작업 관문에 예약한다(실행 수명 계약, research R14).
        let work_gate = adapters.work_gate.clone();
        engine.attach_work_gate(work_gate.clone());
        // orchestration(041): run 종료 hook은 core가 소유한다(worktree 감시). AW가 넘긴 hook이 있으면 뒤에 잇는다.
        let orchestration_hook = Arc::new(OrchestrationTerminalHook::new());
        let mut terminal_hooks = vec![orchestration_hook.clone() as Arc<dyn RunTerminalHook>];
        if let Some(decorator) = adapters.launch_decorator.clone() {
            terminal_hooks.push(Arc::new(RevokeRunOnTerminal(decorator)));
        }
        if let Some(extra) = adapters.terminal_hook.clone() {
            terminal_hooks.push(extra);
        }
        let terminal_hook: Arc<dyn RunTerminalHook> = Arc::new(ChainedTerminalHook(terminal_hooks));
        let benches = Arc::new(BenchServices::new(
            Arc::new(InMemoryBenchRegistry::new(adapters.bench_limits)),
            engine,
            Arc::clone(&events),
            adapters.desktop.clone(),
            Some(terminal_hook),
            adapters.launch_decorator.clone(),
            Arc::new(EpochIdempotency::new(adapters.idempotency_limits)),
        ));
        benches.attach_work_gate(Arc::clone(&work_gate));
        let bindings = Arc::new(OrchestrationBindings::default());
        let repository = BoundOrchestrationRepository::new(
            JsonOrchestrationRepository::from_paths(&paths),
            Arc::clone(&bindings),
        );
        {
            // 묶임이 풀리면 그 묶임의 스트림을 지운다(구독자에게 `Gap(evicted)`, research R10). commit 안에서 불리므로
            // hub만 만진다.
            let hub = Arc::clone(&events);
            repository.set_observer(Arc::new(move |changes: &[BindingChange]| {
                for change in changes {
                    if let BindingChange::Unbound { binding, .. } = change {
                        hub.remove_stream(StreamKind::Orchestration, &binding.binding_id);
                    }
                }
            }));
        }
        let orchestration = Arc::new(OrchestrationRuntime::new(
            repository,
            DeliveryOrchestrationSink::new(
                Arc::clone(&events),
                Arc::clone(&bindings),
                adapters.desktop.clone(),
            ),
            Arc::clone(&benches),
            Arc::new(WorktreeGuards::default()),
            adapters.orchestration.clone(),
        ));
        orchestration.attach_self();
        orchestration_hook.attach(&orchestration);
        {
            // 작업대 닫기 → 묶인 작업 영역 복구 가능 전환(research R3). 동기 파일 입출력이라 blocking pool에서.
            let orchestration = Arc::downgrade(&orchestration);
            benches.add_close_hook(Arc::new(move |bench_id: String| {
                let orchestration = orchestration.clone();
                Box::pin(async move {
                    if let Some(orchestration) = orchestration.upgrade() {
                        let _ =
                            tokio::task::spawn_blocking(move || orchestration.release(&bench_id))
                                .await;
                    }
                })
            }));
        }

        let server_control = Arc::new(crate::application::server_control::ServerControl::new(
            Arc::clone(&work_gate),
            epoch.clone(),
            Arc::clone(&benches),
            Arc::clone(&ledger),
            Arc::clone(&orchestration),
        ));
        let hooks = Arc::new(TestHooks::default());
        let (registry, reconcilers) = crate::application::handlers::build_registry(
            Arc::clone(&ledger),
            Arc::clone(&coordinator),
            Arc::clone(&hooks),
            &adapters,
            &epoch,
            &orchestration,
            &server_control,
        );

        // 중단된 변경의 적용 여부를 operation별 reconciler로 판정한다. 자동 재실행은 하지 않는다(FR-009).
        // 등록되지 않은 operation(upsert·수정)은 unknown이다(research R6).
        ledger.reconcile_pending(&mut |record| reconcilers.resolve(record))?;
        for aggregate in STORE_AGGREGATES {
            coordinator.set_revision_of(aggregate, ledger.current_revision(aggregate)?);
        }

        Ok(Arc::new(Self {
            paths,
            events,
            ledger,
            coordinator,
            registry,
            reconcilers,
            hooks,
            benches,
            orchestration,
            work_gate,
            server_control,
        }))
    }

    /// 작업 관문(044, research R14).
    pub fn work_gate(&self) -> &Arc<crate::application::work_gate::WorkGate> {
        &self.work_gate
    }

    /// 서버 제어 상태(044): 임대 표와 조립이 넣는 서버 host port.
    pub fn server_control(&self) -> &Arc<crate::application::server_control::ServerControl> {
        &self.server_control
    }

    /// 조립(`workbench-host`)이 창 토큰 발급기·이벤트 표·인스턴스 식별자를 넣는다. 한 번만.
    pub fn attach_server_host(&self, host: Arc<dyn crate::ports::server_host::ServerHost>) -> bool {
        self.server_control.attach_host(host)
    }

    /// 서버 상태(작업 관문).
    pub fn server_state(&self) -> crate::application::work_gate::GateState {
        self.work_gate.state()
    }

    /// 활동 작업 중 관문 예약에서 파생하는 부분(data-model ActiveWork). 저장소·ledger에서 파생하는 수(`orchestrationTasks`·
    /// `queuedTasks`·`pendingExchanges`·`pendingOperations`)는 서버 조립(`server.status`)이 채운다.
    pub fn active_work(&self) -> crate::application::work_gate::GateActiveWork {
        self.work_gate.active_work()
    }

    /// orchestration 런타임(041).
    pub fn orchestration(&self) -> &Arc<OrchestrationRuntime> {
        &self.orchestration
    }

    /// 작업대·run·교환 서비스(040).
    /// 서버 종료(042): 열린 작업대를 모두 닫는다(소유 run 취소·권한 대기 제거). 새 호출 수락을 닫은 뒤, 받아들인
    /// 호출 drain 전에 부른다.
    pub async fn close_all_benches(&self) -> usize {
        self.benches.close_all().await
    }

    pub fn benches(&self) -> &Arc<BenchServices> {
        &self.benches
    }

    /// run 기계(040). 서버 안(handler·orchestration)과 테스트만 쓴다 — 041에서 AW 과도기 접근자는 없앴다.
    pub fn run_engine(&self) -> &Arc<dyn RunEngine> {
        &self.benches.engine
    }

    /// 작업대에 속한 스트림(`exchange:<id>`·`bench:<id>`)은 작업대를 연 주체만 구독한다(040). hub의 scope 검사는
    /// 스트림 종류만 보므로, 등록 전에 cursor 전부를 여기서 검사한다. agent principal은 구독하지 않는다 — MCP 도구는
    /// 요청·응답만 쓰고 주체가 작업대를 연 주체와 다르다. 닫힌 작업대(제거 표식)는 hub가 `Gap(evicted)`로 답하게
    /// 두고, 한 번도 없던 id는 나중에 열릴 스트림에 미리 붙지 않도록 거절한다.
    fn authorize_bench_streams(
        &self,
        principal: &AuthenticatedPrincipal,
        request: &Subscription,
    ) -> Result<(), WorkbenchFault> {
        for cursor in &request.cursors {
            let Some((kind, bench_id)) = parse_stream_id(&cursor.stream_id) else {
                continue;
            };
            match kind {
                StreamKind::Exchange | StreamKind::Bench => {}
                StreamKind::Orchestration => {
                    self.authorize_orchestration_stream(principal, bench_id, &cursor.stream_id)?;
                    continue;
                }
                StreamKind::Run => {
                    self.authorize_run_stream(principal, bench_id, &cursor.stream_id)?;
                    continue;
                }
                _ => continue,
            }
            match self.benches.registry.owner(bench_id) {
                // 044: 소유자 주체는 작업대 소유 판정을 우회한다(우회 지점 2: 스트림 구독 판정).
                Some(_) if crate::application::bench_service::is_owner(principal) => {}
                Some(owner) if owner == principal.subject => {}
                Some(_) => {
                    return Err(WorkbenchFault::new(
                        FaultCode::Forbidden,
                        RequestId::random(),
                        MESSAGE_BENCH_FORBIDDEN,
                    ))
                }
                None if self.events.is_evicted(&cursor.stream_id) => {}
                None => {
                    return Err(WorkbenchFault::new(
                        FaultCode::NotFound,
                        RequestId::random(),
                        MESSAGE_BENCH_NOT_FOUND,
                    ))
                }
            }
        }
        Ok(())
    }

    fn owns_bench(&self, principal: &AuthenticatedPrincipal, bench_id: &str) -> bool {
        self.benches.registry.owner(bench_id).is_some_and(|owner| {
            owner == principal.subject || crate::application::bench_service::is_owner(principal)
        })
    }

    /// `orchestration:<bindingId>`(041): 그 묶임의 작업대를 연 주체만. 풀린 묶임(제거 표식)은 `Gap(evicted)`로 보낸다.
    fn authorize_orchestration_stream(
        &self,
        principal: &AuthenticatedPrincipal,
        binding_id: &str,
        stream_id: &str,
    ) -> Result<(), WorkbenchFault> {
        match self.orchestration.bindings().bench_of_binding(binding_id) {
            Some(bench) if self.owns_bench(principal, &bench) => Ok(()),
            Some(_) => Err(WorkbenchFault::new(
                FaultCode::Forbidden,
                RequestId::random(),
                MESSAGE_BENCH_FORBIDDEN,
            )),
            None if self.events.is_evicted(stream_id) => Ok(()),
            None => Err(WorkbenchFault::new(
                FaultCode::NotFound,
                RequestId::random(),
                MESSAGE_ORCHESTRATION_STREAM_NOT_FOUND,
            )),
        }
    }

    /// `run:<id>`(041 research R17): 소유 작업대를 연 주체, 또는 그 run이 주체 작업대에 지금 묶인 작업 영역의 노드
    /// run이면 허용. 보관 한도로 제거된 run은 내용이 없어 `Gap(evicted)`로 보낸다. 소유가 등록되지 않은 run(발행 전
    /// 기동도 안 된 id)은 기다릴 수 없다.
    fn authorize_run_stream(
        &self,
        principal: &AuthenticatedPrincipal,
        run_id: &str,
        stream_id: &str,
    ) -> Result<(), WorkbenchFault> {
        if self.events.is_evicted(stream_id) {
            return Ok(());
        }
        let owner = self.events.run_owner(run_id);
        if owner
            .as_deref()
            .is_some_and(|bench| self.owns_bench(principal, bench))
        {
            return Ok(());
        }
        if self
            .orchestration
            .bench_with_workspace_run(run_id)
            .is_some_and(|bench| self.owns_bench(principal, &bench))
        {
            return Ok(());
        }
        Err(match owner {
            Some(_) => WorkbenchFault::new(
                FaultCode::Forbidden,
                RequestId::random(),
                crate::application::orchestration::runtime::MESSAGE_RUN_OWNED_BY_OTHER_BENCH,
            ),
            None => WorkbenchFault::new(
                FaultCode::NotFound,
                RequestId::random(),
                MESSAGE_RUN_STREAM_NOT_FOUND,
            ),
        })
    }

    /// 이벤트 hub(039). 발행은 `publish_run`을, 구독은 `Workbench::events`를 쓴다.
    pub fn events_hub(&self) -> &Arc<EventHub> {
        &self.events
    }

    pub fn epoch(&self) -> &str {
        self.events.epoch()
    }

    pub fn reconcilers(&self) -> &ReconcilerRegistry {
        &self.reconcilers
    }

    pub fn paths(&self) -> &DataPaths {
        &self.paths
    }

    pub fn ledger(&self) -> &Arc<SqliteOperationLedger> {
        &self.ledger
    }

    pub fn coordinator(&self) -> &Arc<StorageCoordinator> {
        &self.coordinator
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn hooks(&self) -> &Arc<TestHooks> {
        &self.hooks
    }
}

/// 호출 처리 동안 C-call 예약을 잡는가. 조회와 서버 관리 호출(정지·임대·창 토큰 발급)은 잡지 않는다 — 정지 요청이 자기
/// 호출을 활동 작업으로 세지 않게.
fn holds_call_reservation(operation: workbench_protocol::OperationId) -> bool {
    use workbench_protocol::OperationId;
    !matches!(spec_for(operation).kind, OperationKind::Query)
        && !matches!(
            operation,
            OperationId::ServerStop
                | OperationId::LeaseAcquire
                | OperationId::LeaseRenew
                | OperationId::LeaseRelease
                | OperationId::DesktopIssueWindowToken
        )
}

#[async_trait]
impl Workbench for WorkbenchRuntime {
    async fn call(
        &self,
        principal: AuthenticatedPrincipal,
        request: CallRequest,
    ) -> Result<CallReply, WorkbenchFault> {
        if request.protocol_version != PROTOCOL_VERSION {
            return Err(WorkbenchFault::unsupported_protocol(
                request.request_id,
                request.protocol_version,
                PROTOCOL_VERSION,
            ));
        }
        if let Some(timeout) = request.timeout_ms {
            if !(1..=600_000).contains(&timeout) {
                return Err(WorkbenchFault::invalid_argument(
                    request.request_id,
                    "timeoutMs는 1..=600000 범위여야 합니다.",
                    Some("/timeoutMs"),
                ));
            }
        }

        let operation =
            authorization::resolve_operation(&request.request_id, &principal, &request.operation)?;
        // 폐기된 창 주체(044 Codex 구현 리뷰): 전송 계층이 폐기 전에 인증한 요청(본문을 기다리던 호출 등)이 폐기 뒤에
        // 도착하면 거절한다 — 폐기된 토큰과 같은 뜻이다.
        if self.benches.registry.is_retired(&principal.subject) {
            return Err(WorkbenchFault::unauthenticated(request.request_id));
        }
        // 비우기·정지 입구 판정과 C-call 예약(044 T040·R14, OCR 구현 리뷰): 정지 중이면 모든 새 호출을, 비우기 중이면 새
        // 작업(N)을 입력을 보기 전에 거절한다. 이어 가기(K)는 handler가 조건을 본다(교환 전달·대기 task 배정). 조회·서버
        // 관리 호출이 아니면 처리 끝까지 관문에 예약한다 — 정지 판정이 진행 중인 호출과 그 호출이 만드는 파생 상태(저장된
        // 알림·확인된 교환)를 놓치지 않는다. 판정과 예약은 관문의 한 잠금 아래에서 한다(따로면 서빙 중 판정을 통과한 새
        // 작업이 뒤이은 비우기 안에서 돈다).
        let new_work = crate::application::drain::drain_class(operation)
            == crate::application::drain::DrainClass::NewWork;
        let _call = match self
            .work_gate
            .admit(new_work, holds_call_reservation(operation))
        {
            Ok(reservation) => reservation,
            Err(crate::application::work_gate::AdmitRefused::Stopping) => {
                return Err(WorkbenchFault::unavailable(
                    request.request_id,
                    MESSAGE_STOPPING,
                ));
            }
            Err(crate::application::work_gate::AdmitRefused::Draining) => {
                return Err(crate::application::drain::draining_fault(
                    &request.request_id,
                ));
            }
        };
        // 조회에 멱등성 키를 실어 보내는 것은 계약 위반이다(contracts §1 규칙 1). 조용히 무시하면 호출자가
        // 재시도 중복 제거가 되는 줄 오해한다.
        if matches!(spec_for(operation).kind, OperationKind::Query)
            && request.idempotency_key.is_some()
        {
            return Err(WorkbenchFault::invalid_argument(
                request.request_id,
                MESSAGE_KEY_ON_QUERY,
                Some("/idempotencyKey"),
            ));
        }
        let handler = self.registry.handler_for(operation).ok_or_else(|| {
            WorkbenchFault::internal(
                request.request_id.clone(),
                format!("operation {operation}의 handler가 등록되지 않았습니다."),
            )
        })?;

        let ctx = CallContext {
            principal,
            request_id: request.request_id,
            idempotency_key: request.idempotency_key,
            expected_revision: request.expected_revision,
        };
        handler.handle(&ctx, request.input).await
    }

    fn events(
        &self,
        principal: AuthenticatedPrincipal,
        request: Subscription,
    ) -> Result<EventStream, WorkbenchFault> {
        // 호출과 같은 폐기 경계: 인증 뒤 retire가 먼저 선형화됐으면 새 구독을 만들지 않는다.
        if self.benches.registry.is_retired(&principal.subject) {
            return Err(WorkbenchFault::unauthenticated(
                RequestId::new("events").unwrap(),
            ));
        }
        self.authorize_bench_streams(&principal, &request)?;
        self.events.subscribe(&principal, request)
    }
}

impl RunEventPublisher for WorkbenchRuntime {
    fn publish_run(
        &self,
        run_id: &str,
        event: &RunEvent,
        terminal: bool,
        deliver: &mut dyn FnMut(&EventEnvelope),
    ) -> Option<EventEnvelope> {
        let body = serde_json::to_value(event).expect("run event serializes");
        self.events.publish_state(
            StreamKind::Run,
            run_id,
            workbench_protocol::events::RUN_EVENT_V1,
            body,
            terminal,
            deliver,
        )
    }
}

/// 오늘과 같은 terminal 판정: `Lifecycle Completed | Cancelled`.
pub fn is_terminal_run_event(event: &RunEvent) -> bool {
    matches!(
        event,
        RunEvent::Lifecycle {
            status: LifecycleStatus::Completed | LifecycleStatus::Cancelled,
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use workbench_protocol::{FaultCode, OperationId, RequestId};

    use super::*;

    fn runtime() -> (tempfile::TempDir, Arc<WorkbenchRuntime>) {
        let dir = tempfile::tempdir().unwrap();
        let runtime = WorkbenchRuntime::bootstrap(DataPaths::new(dir.path())).unwrap();
        (dir, runtime)
    }

    fn request(operation: &str, protocol_version: u16) -> CallRequest {
        CallRequest {
            protocol_version,
            operation: operation.into(),
            request_id: RequestId::new("r1").unwrap(),
            input: json!({}),
            idempotency_key: None,
            expected_revision: None,
            timeout_ms: None,
        }
    }

    #[tokio::test]
    async fn rejects_unsupported_protocol_before_anything_else() {
        let (_dir, runtime) = runtime();
        let fault = runtime
            .call(
                AuthenticatedPrincipal::desktop(),
                request("project.list", 2),
            )
            .await
            .unwrap_err();
        assert_eq!(fault.code, FaultCode::UnsupportedProtocol);
        assert_eq!(
            fault.details.unwrap()["supportedProtocolRevisions"],
            json!([1])
        );
    }

    #[tokio::test]
    async fn unknown_operation_is_not_found_and_forbidden_needs_scope() {
        let (_dir, runtime) = runtime();
        let fault = runtime
            .call(
                AuthenticatedPrincipal::desktop(),
                request("project.rename", 1),
            )
            .await
            .unwrap_err();
        assert_eq!(fault.code, FaultCode::NotFound);
        let fault = runtime
            .call(
                AuthenticatedPrincipal::test_readonly(),
                request("project.create", 1),
            )
            .await
            .unwrap_err();
        assert_eq!(fault.code, FaultCode::Forbidden);
    }

    /// 039: `events`가 구독을 연다. 041: orchestration 스트림은 묶임 id로 찾고, 모르는 묶임은 `notFound`다.
    #[tokio::test]
    async fn events_reject_unknown_orchestration_binding_and_describe_carries_epoch() {
        let (_dir, runtime) = runtime();
        let fault = runtime
            .events(
                AuthenticatedPrincipal::desktop(),
                Subscription {
                    cursors: vec![workbench_protocol::StreamCursor {
                        stream_id: "orchestration:w1".into(),
                        epoch: runtime.epoch().into(),
                        after_sequence: 0,
                    }],
                },
            )
            .unwrap_err();
        assert_eq!(
            (fault.code, fault.message.as_str()),
            (FaultCode::NotFound, MESSAGE_ORCHESTRATION_STREAM_NOT_FOUND)
        );
        assert!(!runtime.epoch().is_empty());
    }

    #[tokio::test]
    async fn events_reject_a_window_retired_after_authentication() {
        let (_dir, runtime) = runtime();
        let principal = AuthenticatedPrincipal::desktop();
        runtime.benches.registry.retire_subject(&principal.subject);

        let fault = runtime
            .events(
                principal,
                Subscription {
                    cursors: Vec::new(),
                },
            )
            .unwrap_err();

        assert_eq!(fault.code, FaultCode::Unauthenticated);
        assert_eq!(runtime.events_hub().subscription_count(), 0);
    }

    #[tokio::test]
    async fn bootstrap_creates_ledger_and_zero_revision() {
        let (_dir, runtime) = runtime();
        assert!(runtime.paths().ledger_file().exists());
        assert_eq!(runtime.coordinator().revision(), 0);
        assert!(runtime
            .registry()
            .handler_for(OperationId::ProjectList)
            .is_some());
    }
}
