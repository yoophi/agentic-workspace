//! Immutable nested references; retained historical runs are not current bindings.
use serde_json::{json, Value};
use workbench_core::{
    domain::{agent_orchestration::OrchestrationSession, backup::StoreId},
    infrastructure::backup::schema_verifier::{inspect_json_fixture, FixtureFailure},
};
fn fixture() -> Value {
    let mut s = serde_json::to_value(OrchestrationSession::new(
        "session", "fixture", "bench", "now",
    ))
    .unwrap();
    s["generations"] = json!([{"id":"g","ordinal":1,"mainNodeId":"main-agent-run","runId":"old-main","previousGenerationId":null,"status":"ended","startedAt":"now","endedAt":"later","handoffSummary":null,"successorGenerationId":null}]);
    s["tasks"] = json!([{"id":"t","parentTaskId":null,"coordinatorGenerationId":"g","assignedNodeId":"main-agent-run","title":"t","objective":"o","constraints":[],"expectedResult":"r","dependencyTaskIds":[],"status":"completed","awaitingHandoff":false,"accessPolicy":"readOnly","attempt":1,"latestResultReportId":"r","failure":null,"revision":1,"createdAt":"now","startedAt":"now","completedAt":"later","updatedAt":"later"}]);
    s["reports"] = json!([{"id":"r","requestId":"request","taskId":"t","reporterNodeId":"main-agent-run","reporterRunId":"historical-run","type":"result","progressPercent":null,"summary":"private","findings":[],"artifactRefs":[],"unresolved":[],"confidence":null,"createdAt":"now"}]);
    // Retained Main root from the original delegateGoal shape. Main does not
    // have a child's exclusive assignedTaskId slot, but origin must be explicit.
    s["dispatches"] = json!([{"id":"d","intent":"delegate","targetMode":"coordinator","message":"goal","delivery":"send","targets":[{"panelId":"main-agent-run","runId":"old-main","requestId":"goal-target","status":"accepted","failureCode":null,"failureReason":null}],"createdBy":"user","createdAt":"now","updatedAt":"now"}]);
    s["idempotencyRecords"] = json!([{"actorKey":"bench","operation":"delegateGoal","requestId":"goal","payloadFingerprint":"fp","resultRef":"t|g|d","createdAt":"now"}]);
    json!([s])
}
fn check(value: &Value) -> Result<(), FixtureFailure> {
    inspect_json_fixture(
        StoreId::OrchestrationSessions,
        Some(&serde_json::to_vec(value).unwrap()),
    )
    .map(|_| ())
}
#[test]
fn coherent_historical_report_does_not_require_a_current_runtime() {
    check(&fixture()).unwrap();
}
#[test]
fn latest_and_partial_reports_must_belong_to_the_referencing_task() {
    let mut f = fixture();
    let mut other = f[0]["tasks"][0].clone();
    other["id"] = json!("other");
    other["latestResultReportId"] = Value::Null;
    f[0]["tasks"].as_array_mut().unwrap().push(other);
    f[0]["reports"][0]["taskId"] = json!("other");
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    let mut f = fixture();
    f[0]["tasks"][0]["failure"] = json!({"code":"runtimeLost","message":"private","retryable":true,"partialResultReportIds":["missing"]});
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
}
#[test]
fn notifications_must_preserve_the_report_task_and_type() {
    let mut f = fixture();
    f[0]["coordinatorNotifications"] = json!([{"id":"n","reportId":"r","taskId":"t","reportType":"progress","generationId":"g","mainRunId":null,"status":"pending","attemptCount":0,"deliveryFailureCount":0,"failure":null,"createdAt":"now","updatedAt":"now"}]);
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    f[0]["coordinatorNotifications"][0]["reportType"] = json!("result");
    check(&f).unwrap();
}

#[test]
fn retained_notification_generation_survives_task_handoff() {
    let mut f = fixture();
    let mut successor = f[0]["generations"][0].clone();
    successor["id"] = json!("g2");
    successor["ordinal"] = json!(2);
    successor["previousGenerationId"] = json!("g");
    f[0]["generations"].as_array_mut().unwrap().push(successor);
    f[0]["tasks"][0]["coordinatorGenerationId"] = json!("g2");
    f[0]["coordinatorNotifications"] = json!([{"id":"n","reportId":"r","taskId":"t","reportType":"result","generationId":"g","mainRunId":null,"status":"superseded","attemptCount":0,"failure":null,"createdAt":"now","updatedAt":"now"}]);
    check(&f).unwrap();
}
#[test]
fn input_response_requires_its_own_input_request_but_message_metadata_is_retained() {
    let mut f = fixture();
    f[0]["commands"] = json!([{"id":"c","requestId":"cmd","payloadFingerprint":"fp","taskId":"t","nodeId":"main-agent-run","runId":"historical-run","attempt":1,"kind":"inputResponse","message":"response","inputReportId":"r","delivery":"queue","source":"user","status":"accepted","failure":null,"createdAt":"now","updatedAt":"now"}]);
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    f[0]["reports"][0]["type"] = json!("inputRequest");
    f[0]["tasks"][0]["latestResultReportId"] = Value::Null;
    check(&f).unwrap();
    f[0]["commands"][0]["inputReportId"] = Value::Null;
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    f[0]["commands"][0]["kind"] = json!("message");
    f[0]["commands"][0]["inputReportId"] = json!("opaque-unvalidated-message-metadata");
    check(&f).unwrap();
}

#[test]
fn parent_dependency_and_generation_cycles_are_rejected_without_runtime_recovery() {
    for field in ["parentTaskId", "dependencyTaskIds"] {
        let mut f = fixture();
        f[0]["tasks"][0][field] = if field == "parentTaskId" {
            json!("t")
        } else {
            json!(["t"])
        };
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    }
    for field in ["previousGenerationId", "successorGenerationId"] {
        let mut f = fixture();
        f[0]["generations"][0][field] = json!("g");
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    }
    let mut f = fixture();
    let mut other = f[0]["tasks"][0].clone();
    other["id"] = json!("other");
    other["latestResultReportId"] = Value::Null;
    other["dependencyTaskIds"] = json!(["t"]);
    f[0]["tasks"][0]["dependencyTaskIds"] = json!(["other"]);
    f[0]["tasks"].as_array_mut().unwrap().push(other);
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
}
#[test]
fn bidirectional_generation_history_is_not_mistaken_for_a_cycle() {
    let mut f = fixture();
    let mut next = f[0]["generations"][0].clone();
    next["id"] = json!("g2");
    next["ordinal"] = json!(2);
    next["previousGenerationId"] = json!("g");
    f[0]["generations"][0]["successorGenerationId"] = json!("g2");
    f[0]["generations"].as_array_mut().unwrap().push(next);
    check(&f).unwrap();
}
