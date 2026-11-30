//! `server.status`·`lease.*`·`desktop.*`·`bench.list` handler(044, contracts/server-lifecycle.md §4). 소유자 전용 operation은
//! scope(`server:admin`·`server:read`)로 막는다 — 창·agent principal은 dispatcher에서 `forbidden`을 받는다.
//! `server.stop`(T041)은 `ServerControl::request_stop`에 맡긴다.

use std::sync::Arc;

use workbench_protocol::{
    operations::{
        bench::{BenchListInput, BenchRunDto, BenchSummaryDto},
        desktop::{
            DesktopIssueWindowTokenInput, DesktopIssueWindowTokenOutput, DesktopRetireWindowInput,
            DesktopRetireWindowOutput,
        },
        lease::{
            LeaseAcquireInput, LeaseAcquireOutput, LeaseReleaseInput, LeaseReleaseOutput,
            LeaseRenewInput, LeaseRenewOutput,
        },
        server::{
            ServerStateDto, ServerStatusInput, ServerStatusOutput, ServerStopInput,
            ServerStopOutput,
        },
    },
    AuthenticatedPrincipal, FaultCode, OperationId, RequestId, WorkbenchFault,
};

use crate::{
    application::{
        bench_service::is_owner,
        handlers::epoch::{async_query_handler, epoch_handler, to_json, Scope},
        registry::Registry,
        server_control::{ServerControl, StopOutcome},
        work_gate::{DrainMode, GateState},
    },
    ports::server_host::{ServerHost, WindowTokenError},
};

pub const MESSAGE_NO_SERVER_HOST: &str = "Workbench server host is not attached.";
pub const MESSAGE_UNKNOWN_LEASE: &str = "Lease is not active.";
pub const MESSAGE_WINDOW_IDENTITY: &str =
    "Window label and incarnation must be non-empty and must not contain ':'.";

pub const MESSAGE_ACTIVE_WORK: &str =
    "server has active work; use wait or force to stop (see details.activeWork).";

/// 아직 파생하지 않는 `server.status` 필드. 이 필드는 `null`·부재로 싣고 목록에 올린다 — 정지 판정은 모르는 값을 활동
/// 작업으로 본다(`ActiveWorkDto::blocks_stop`). T041에서 모두 파생해 비었다(형태는 유지).
pub const NOT_YET_DERIVED: [&str; 0] = [];

fn host<'a>(
    control: &'a ServerControl,
    request_id: &RequestId,
) -> Result<&'a Arc<dyn ServerHost>, WorkbenchFault> {
    control
        .host()
        .ok_or_else(|| WorkbenchFault::unavailable(request_id.clone(), MESSAGE_NO_SERVER_HOST))
}

/// 창 주체. label·incarnation에 `:`가 있으면 다른 창의 주체 문자열을 흉내 낼 수 있으므로 거절한다.
fn window_principal(
    request_id: &RequestId,
    label: &str,
    incarnation: &str,
) -> Result<AuthenticatedPrincipal, WorkbenchFault> {
    let valid = |part: &str| !part.trim().is_empty() && !part.contains(':');
    if !valid(label) {
        return Err(WorkbenchFault::invalid_argument(
            request_id.clone(),
            MESSAGE_WINDOW_IDENTITY,
            Some("/input/label"),
        ));
    }
    if !valid(incarnation) {
        return Err(WorkbenchFault::invalid_argument(
            request_id.clone(),
            MESSAGE_WINDOW_IDENTITY,
            Some("/input/incarnation"),
        ));
    }
    Ok(AuthenticatedPrincipal::desktop_window(label, incarnation))
}

fn state_dto(state: GateState) -> ServerStateDto {
    match state {
        GateState::Serving => ServerStateDto::Serving,
        GateState::Draining(DrainMode::Idle) => ServerStateDto::DrainingIdle,
        GateState::Draining(DrainMode::Wait) => ServerStateDto::DrainingWait,
        GateState::Stopping => ServerStateDto::Stopping,
    }
}

/// 작업대의 살아 있는 run(엔진이 아직 이 작업대 소유로 두는 run)과 상태. 끝난 run(journal만 남음)은 뺀다.
async fn bench_runs(control: &ServerControl, bench_id: &str) -> Vec<BenchRunDto> {
    let services = control.benches();
    let mut runs = Vec::new();
    for run_id in services.hub.runs_of_bench(bench_id) {
        if services.engine.active_owner_of(&run_id).await.as_deref() != Some(bench_id) {
            continue;
        }
        let state = if control.work_gate().busy_run_count(&run_id) > 0 {
            "busy"
        } else {
            "idle"
        };
        let (agent_id, provider_session_id) =
            services.engine.provider_session(&run_id).await.unzip();
        runs.push(BenchRunDto {
            agent_id,
            provider_session_id,
            run_id,
            state: state.to_owned(),
        });
    }
    runs
}

async fn bench_list(
    control: &ServerControl,
    principal: &AuthenticatedPrincipal,
) -> Vec<BenchSummaryDto> {
    let services = control.benches();
    let owner = is_owner(principal);
    let mut open = services.registry.open_benches();
    open.retain(|(_, opened_by)| owner || opened_by == &principal.subject);
    open.sort_by(|a, b| a.0.cmp(&b.0));
    let mut summaries = Vec::new();
    for (bench_id, opened_by) in open {
        // 목록을 뜬 뒤 닫힌 작업대는 뺀다.
        let Ok(view) = services.registry.resolve_any(&bench_id) else {
            continue;
        };
        summaries.push(BenchSummaryDto {
            runs: bench_runs(control, &bench_id).await,
            bench_id,
            working_directory: view.working_directory,
            owner: opened_by.as_str().to_owned(),
        });
    }
    summaries
}

async fn server_status(control: &ServerControl) -> ServerStatusOutput {
    let gate = control.work_gate();
    let derived = control.derive().await;
    let mut active_work = control.active_work(&derived);
    // 보고용: 전송 계층이 받은 호출(HTTP·MCP, 이 조회 자신 포함)이 있으면 그 수를 싣는다. 정지 판정은 관문 예약을 쓴다.
    if let Some(host) = control.host() {
        active_work.accepted_calls = active_work.accepted_calls.max(host.accepted_calls());
    }
    let mut idle_runs = 0u64;
    for (bench_id, _) in control.benches().registry.open_benches() {
        idle_runs += bench_runs(control, &bench_id)
            .await
            .iter()
            .filter(|run| run.state == "idle")
            .count() as u64;
    }
    ServerStatusOutput {
        state: state_dto(gate.state()),
        instance_id: control
            .host()
            .and_then(|host| host.instance_id())
            .unwrap_or_default(),
        server_epoch: control.epoch().to_owned(),
        active_work,
        idle_runs,
        leases: control.leases().count() as u64,
        // ledger `unknown`은 활동 작업이 아니다(R7) — 여기에만 보고한다.
        // 읽지 못했으면 `null`(모름)이다(Codex r8).
        unresolved_operations: (!derived.unresolved_operations_unknown)
            .then_some(derived.unresolved_operations),
        undeliverable_exchanges: Some(derived.undeliverable_exchanges),
        failed_exchange_deliveries: Some(gate.failed_deliveries()),
        deferred_tasks: Some(derived.deferred_tasks),
        stalled_notifications: Some(derived.stalled_notifications),
        idle_since: control.idle_since(),
        not_yet_derived: NOT_YET_DERIVED
            .iter()
            .map(|path: &&str| (*path).to_owned())
            .collect(),
    }
}

pub fn register(registry: &mut Registry, control: &Arc<ServerControl>) {
    let services = control.benches();

    let c = Arc::clone(control);
    registry.register(
        OperationId::DesktopIssueWindowToken,
        epoch_handler(
            OperationId::DesktopIssueWindowToken,
            services,
            // owner 세대 메모리 안에서만 결과를 재생한다. 응답 유실 재시도가 새 bearer를 만들지 않는다.
            |_: &DesktopIssueWindowTokenInput| Scope::Open,
            move |_, ctx, input: DesktopIssueWindowTokenInput| {
                let control = Arc::clone(&c);
                async move {
                    let principal =
                        window_principal(&ctx.request_id, &input.label, &input.incarnation)?;
                    let issued = host(&control, &ctx.request_id)?
                        .issue_window_token(principal, &input.origin)
                        .map_err(|error| match error {
                            WindowTokenError::OriginNotAllowed | WindowTokenError::Retired => {
                                WorkbenchFault::new(
                                    FaultCode::Forbidden,
                                    ctx.request_id.clone(),
                                    error.to_string(),
                                )
                            }
                        })?;
                    Ok(to_json(DesktopIssueWindowTokenOutput {
                        token: issued.token,
                        expires_at: issued.expires_at,
                    }))
                }
            },
        ),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::DesktopRetireWindow,
        epoch_handler(
            OperationId::DesktopRetireWindow,
            services,
            // 창 로컬 대응을 먼저 지운 뒤 응답을 잃어도 같은 owner key로 원래 폐기 결과를 회수한다.
            |_: &DesktopRetireWindowInput| Scope::Open,
            move |_, ctx, input: DesktopRetireWindowInput| {
                let control = Arc::clone(&c);
                async move {
                    let principal =
                        window_principal(&ctx.request_id, &input.label, &input.incarnation)?;
                    // 먼저 주체를 폐기로 표시한다(작업대 등록과 같은 잠금): 폐기 전에 인증된 늦은 호출이 새 작업대를 열거나
                    // 호출을 넣지 못한다(Codex 구현 리뷰). `closeBench:false`(앱 종료)에도 표시한다.
                    control
                        .benches()
                        .registry
                        .retire_subject(&principal.subject);
                    // 토큰·표 폐기(tombstone은 이후 발급도 막는다).
                    let revoked_tokens =
                        host(&control, &ctx.request_id)?.retire_window(&principal.subject);
                    let closed_benches = if input.close_bench {
                        control
                            .benches()
                            .close_opened_by(&ctx.request_id, &principal.subject)
                            .await
                    } else {
                        Vec::new()
                    };
                    Ok(to_json(DesktopRetireWindowOutput {
                        revoked_tokens,
                        closed_benches,
                    }))
                }
            },
        ),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::LeaseAcquire,
        epoch_handler(
            OperationId::LeaseAcquire,
            services,
            // 같은 owner command 재시도는 원래 lease를 돌려줘 유휴 정지를 늦추는 도달 불가능 lease를 만들지 않는다.
            |_: &LeaseAcquireInput| Scope::Open,
            move |_, ctx, input: LeaseAcquireInput| {
                let control = Arc::clone(&c);
                async move {
                    let leases = control.leases();
                    // 유휴 비우기 중이면 서빙으로 돌아간다(R9). wait 비우기는 돌아가지 않는다. OCR 2차·Codex r6: 넣기 **전과
                    // 뒤** 모두 G 아래에서 세대를 올린다(서빙·유휴·wait 어느 상태든, `stopping` 제외) — 넣기 전에 읽은 세대로
                    // 진행 중인 정지 판정(default·wait·유휴)이 넣은 임대를 건너뛰지 못하고, 넣은 뒤 이미 `stopping`이면 임대를
                    // 되돌리고 거절한다(멈추는 서버의 임대를 내주지 않는다).
                    control.lease_acquired();
                    let lease_id = leases.acquire(input.client_kind, input.client_id);
                    control.lease_acquired();
                    if control.work_gate().is_stopping() {
                        leases.release(&lease_id);
                        return Err(WorkbenchFault::unavailable(
                            ctx.request_id.clone(),
                            crate::application::work_gate::MESSAGE_STOPPING,
                        ));
                    }
                    Ok(to_json(LeaseAcquireOutput {
                        lease_id,
                        ttl_seconds: leases.ttl().as_secs(),
                    }))
                }
            },
        ),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::LeaseRenew,
        epoch_handler(
            OperationId::LeaseRenew,
            services,
            |_: &LeaseRenewInput| Scope::None,
            move |_, ctx, input: LeaseRenewInput| {
                let control = Arc::clone(&c);
                async move {
                    let leases = control.leases();
                    if !leases.renew(&input.lease_id) {
                        return Err(WorkbenchFault::new(
                            FaultCode::NotFound,
                            ctx.request_id.clone(),
                            MESSAGE_UNKNOWN_LEASE,
                        ));
                    }
                    Ok(to_json(LeaseRenewOutput {
                        ttl_seconds: leases.ttl().as_secs(),
                    }))
                }
            },
        ),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::LeaseRelease,
        epoch_handler(
            OperationId::LeaseRelease,
            services,
            |_: &LeaseReleaseInput| Scope::None,
            move |_, _ctx, input: LeaseReleaseInput| {
                let control = Arc::clone(&c);
                async move {
                    Ok(to_json(LeaseReleaseOutput {
                        released: control.leases().release(&input.lease_id),
                    }))
                }
            },
        ),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::BenchList,
        async_query_handler(services, move |_, ctx, _: BenchListInput| {
            let control = Arc::clone(&c);
            async move { Ok(to_json(bench_list(&control, &ctx.principal).await)) }
        }),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::ServerStatus,
        async_query_handler(services, move |_, _ctx, _: ServerStatusInput| {
            let control = Arc::clone(&c);
            async move { Ok(to_json(server_status(&control).await)) }
        }),
    );

    let c = Arc::clone(control);
    registry.register(
        OperationId::ServerStop,
        epoch_handler(
            OperationId::ServerStop,
            services,
            |_: &ServerStopInput| Scope::None,
            move |_, ctx, input: ServerStopInput| {
                let control = Arc::clone(&c);
                async move {
                    match control.request_stop(input.mode).await {
                        StopOutcome::Blocked(active_work) => Err(WorkbenchFault::new(
                            FaultCode::Conflict,
                            ctx.request_id.clone(),
                            MESSAGE_ACTIVE_WORK,
                        )
                        .with_details(serde_json::json!({ "activeWork": active_work }))),
                        StopOutcome::Stopping | StopOutcome::Draining => {
                            Ok(to_json(ServerStopOutput {
                                state: state_dto(control.work_gate().state()),
                            }))
                        }
                    }
                }
            },
        ),
    );
}
