//! Shared original producer fixtures. No runtime/process/storage bootstrap.
use serde_json::Value;
use workbench_core::{
    application::orchestration::{
        command_service::{DeliverTaskCommandRequest, OrchestrationCommandService},
        service::*,
    },
    domain::agent_orchestration::*,
    infrastructure::orchestration::memory_store::InMemoryOrchestrationRepository,
    ports::{
        agent_worker::*,
        orchestration_event_sink::{OrchestrationEvent, OrchestrationEventSink},
        orchestration_repository::OrchestrationRepository,
    },
};
#[derive(Default)]
struct Sink;
impl OrchestrationEventSink for Sink {
    fn emit(&self, _: &str, _: OrchestrationEvent) -> Result<(), OrchestrationError> {
        Ok(())
    }
}
pub fn graph_fixture(action: Option<&str>) -> Value {
    let service = OrchestrationService::new(InMemoryOrchestrationRepository::default(), Sink);
    let s = service.bootstrap("/fixture", "bench", None).unwrap();
    let s = service
        .bind_main_run(
            "bench",
            BindMainRunRequest {
                request_id: "bind".into(),
                panel_id: MAIN_AGENT_NODE_ID.into(),
                run_id: "main-run".into(),
                state: MainRunBindingState::Active,
                expected_revision: s.revision,
            },
        )
        .unwrap();
    let child = service
        .create_child_task(
            "bench",
            s.active_coordinator_generation_id.as_deref().unwrap(),
            CreateChildTaskRequest {
                request_id: "child".into(),
                title: "title".into(),
                role: AgentRoleProfile::new("role", "Role", "work", "result").unwrap(),
                objective: "objective".into(),
                constraints: vec![],
                expected_result: "result".into(),
                dependency_task_ids: vec![],
                preferred_node_id: None,
            },
        )
        .unwrap();
    service
        .bind_child_run("bench", &child.task_id, &child.node_id, "child-run")
        .unwrap();
    service
        .report_task(
            "bench",
            ReportTaskRequest {
                request_id: "report".into(),
                task_id: child.task_id.clone(),
                reporter_node_id: child.node_id.clone(),
                reporter_run_id: "child-run".into(),
                report_type: TaskReportType::Progress,
                progress_percent: Some(50),
                summary: "private progress".into(),
                findings: vec![],
                artifact_refs: vec![],
                unresolved: vec![],
                confidence: Some(0.5),
            },
        )
        .unwrap();
    let s = service.get_for_bench("bench").unwrap().unwrap();
    service
        .record_prompt_dispatch(
            "bench",
            DispatchPromptRequest {
                request_id: "dispatch".into(),
                intent: PromptDispatchIntent::Direct,
                target_mode: PromptTargetMode::Selected,
                message: "private message".into(),
                delivery: PromptDelivery::Queue,
                panel_ids: vec![child.node_id.clone()],
                expected_revision: s.revision,
            },
        )
        .unwrap();
    let s = service.get_for_bench("bench").unwrap().unwrap();
    let s = service
        .set_presentation(
            "bench",
            SetPresentationRequest {
                request_id: "present".into(),
                node_id: child.node_id.clone(),
                presentation_status: PresentationStatus::Background,
                expected_revision: s.revision,
            },
        )
        .unwrap();
    let s = match action {
        Some("delegateGoal") => {
            service
                .delegate_goal(
                    "bench",
                    DelegateGoalRequest {
                        request_id: "goal".into(),
                        goal: "long goal ".repeat(1000),
                        expected_revision: s.revision,
                    },
                )
                .unwrap();
            service.get_for_bench("bench").unwrap().unwrap()
        }
        Some("cancelTask") => service
            .cancel_task(
                "bench",
                TaskActionRequest {
                    request_id: "cancel".into(),
                    task_id: child.task_id.clone(),
                    expected_revision: s.revision,
                    message: None,
                    target_node_id: None,
                },
            )
            .unwrap(),
        Some("respondInput" | "retryTask") => {
            service
                .report_task(
                    "bench",
                    ReportTaskRequest {
                        request_id: "action-report".into(),
                        task_id: child.task_id.clone(),
                        reporter_node_id: child.node_id.clone(),
                        reporter_run_id: "child-run".into(),
                        report_type: if action == Some("retryTask") {
                            TaskReportType::Blocked
                        } else {
                            TaskReportType::InputRequest
                        },
                        progress_percent: None,
                        summary: "state transition".into(),
                        findings: vec![],
                        artifact_refs: vec![],
                        unresolved: vec![],
                        confidence: None,
                    },
                )
                .unwrap();
            let current = service.get_for_bench("bench").unwrap().unwrap();
            let request = TaskActionRequest {
                request_id: "action".into(),
                task_id: child.task_id.clone(),
                expected_revision: current.revision,
                message: Some("answer".into()),
                target_node_id: None,
            };
            if action == Some("retryTask") {
                service.retry_task("bench", request).unwrap()
            } else {
                service.respond_to_input("bench", request).unwrap()
            }
        }
        Some("handoff") => service
            .handoff_coordinator(
                "bench",
                CoordinatorHandoffRequest {
                    request_id: "handoff".into(),
                    successor_run_id: "next-main-run".into(),
                    summary: "handoff".into(),
                    confirmed: true,
                    expected_revision: s.revision,
                },
            )
            .unwrap(),
        _ => s,
    };
    serde_json::to_value(vec![s]).unwrap()
}
struct FakeWorker;
impl AgentWorkerPort for FakeWorker {
    async fn start_worker(
        &self,
        _: WorkerAssignment,
    ) -> Result<StartWorkerOutcome, OrchestrationError> {
        panic!("fixture must never launch a worker")
    }
    async fn send_prompt(
        &self,
        _: &WorkerBinding,
        _: &str,
        _: PromptDelivery,
    ) -> Result<WorkerCommandOutcome, OrchestrationError> {
        Ok(WorkerCommandOutcome {
            accepted: true,
            reason: None,
        })
    }
    async fn interrupt_worker(
        &self,
        _: &WorkerBinding,
    ) -> Result<WorkerCommandOutcome, OrchestrationError> {
        panic!("no interrupt in graph fixture")
    }
    async fn cancel_worker(
        &self,
        _: &WorkerBinding,
    ) -> Result<WorkerCommandOutcome, OrchestrationError> {
        panic!("no cancellation in graph fixture")
    }
    async fn is_active(&self, _: &WorkerBinding) -> bool {
        true
    }
}
pub async fn command_fixture(input: bool) -> Value {
    let mut rows: Vec<OrchestrationSession> = serde_json::from_value(graph_fixture(None)).unwrap();
    rows[0].bound_bench_id = Some("bench".into()); // Ephemeral binding, not archive data.
    let task = rows[0].tasks[0].id.clone();
    let node = rows[0].nodes[1].id.clone();
    let repo = InMemoryOrchestrationRepository::from_sessions(rows);
    let input_report = if input {
        Some(
            OrchestrationService::new(repo.clone(), Sink)
                .report_task(
                    "bench",
                    ReportTaskRequest {
                        request_id: "input".into(),
                        task_id: task.clone(),
                        reporter_node_id: node,
                        reporter_run_id: "child-run".into(),
                        report_type: TaskReportType::InputRequest,
                        progress_percent: None,
                        summary: "question".into(),
                        findings: vec![],
                        artifact_refs: vec![],
                        unresolved: vec![],
                        confidence: None,
                    },
                )
                .unwrap()
                .id,
        )
    } else {
        None
    };
    let service = OrchestrationCommandService::new(repo.clone(), FakeWorker);
    let request = DeliverTaskCommandRequest {
        request_id: "command".into(),
        task_id: task,
        kind: if input {
            TaskCommandKind::InputResponse
        } else {
            TaskCommandKind::Message
        },
        message: Some("answer".into()),
        input_report_id: input_report,
        delivery: PromptDelivery::Queue,
        source: TaskCommandSource::User,
        expected_task_revision: None,
    };
    let first = service.deliver("bench", request.clone()).await.unwrap();
    let replay = service.deliver("bench", request).await.unwrap();
    assert_eq!(first.id, replay.id);
    serde_json::to_value(repo.snapshot().unwrap()).unwrap()
}

/// Original reassignment transaction, with a normal manual idle child target.
pub fn reassignment_fixture() -> (Value, Value) {
    let mut rows: Vec<OrchestrationSession> = serde_json::from_value(graph_fixture(None)).unwrap();
    rows[0].bound_bench_id = Some("bench".into());
    let task = rows[0].tasks[0].id.clone();
    let old_node = rows[0].nodes[1].id.clone();
    let repo = InMemoryOrchestrationRepository::from_sessions(rows);
    let service = OrchestrationService::new(repo, Sink);
    service
        .report_task(
            "bench",
            ReportTaskRequest {
                request_id: "reassign-blocked".into(),
                task_id: task.clone(),
                reporter_node_id: old_node,
                reporter_run_id: "child-run".into(),
                report_type: TaskReportType::Blocked,
                progress_percent: None,
                summary: "reassignment required".into(),
                findings: vec![],
                artifact_refs: vec![],
                unresolved: vec![],
                confidence: None,
            },
        )
        .unwrap();
    let before = service
        .adopt_manual_child("bench", "new-child", "New child")
        .unwrap();
    let after = service
        .reassign_task(
            "bench",
            TaskActionRequest {
                request_id: "reassign".into(),
                task_id: task,
                expected_revision: before.revision,
                message: None,
                target_node_id: Some("new-child".into()),
            },
        )
        .unwrap();
    (
        serde_json::to_value(vec![before]).unwrap(),
        serde_json::to_value(vec![after]).unwrap(),
    )
}
