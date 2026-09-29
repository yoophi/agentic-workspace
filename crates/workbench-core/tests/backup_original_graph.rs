//! Original service-generated serialized graph/replay fixtures; no agent engine,
//! filesystem migration, production root or process bootstrap is involved.
use serde_json::{json, Value};
use workbench_core::{
    domain::{agent_orchestration::*, backup::StoreId},
    infrastructure::backup::schema_verifier::{inspect_json_fixture, FixtureFailure},
};
#[path = "common/backup_graph.rs"]
mod fixture_setup;
fn fixture() -> Value {
    fixture_setup::graph_fixture(None)
}
fn fixture_action(action: Option<&str>) -> Value {
    fixture_setup::graph_fixture(action)
}
fn check(f: &Value) -> Result<usize, FixtureFailure> {
    let bytes = serde_json::to_vec(f).unwrap();
    let before = bytes.clone();
    let result =
        inspect_json_fixture(StoreId::OrchestrationSessions, Some(&bytes)).map(|r| r.records());
    assert_eq!(bytes, before);
    result
}
#[test]
fn original_service_reassignment_preserves_history_and_reciprocal_current_binding() {
    let (before, after) = fixture_setup::reassignment_fixture();
    assert_eq!(check(&before), Ok(1));
    assert_eq!(check(&after), Ok(1));
    let old_node = before[0]["tasks"][0]["assignedNodeId"].clone();
    let new_node = after[0]["tasks"][0]["assignedNodeId"].clone();
    assert_ne!(old_node, new_node);
    let nodes = after[0]["nodes"].as_array().unwrap();
    let old = nodes.iter().find(|n| n["id"] == old_node).unwrap();
    let new = nodes.iter().find(|n| n["id"] == new_node).unwrap();
    assert_eq!(old["assignedTaskId"], Value::Null);
    assert_eq!(old["currentRunId"], Value::Null);
    assert_eq!(new["assignedTaskId"], after[0]["tasks"][0]["id"]);
    assert_eq!(
        after[0]["tasks"][0]["attempt"].as_u64().unwrap(),
        before[0]["tasks"][0]["attempt"].as_u64().unwrap() + 1
    );
    for field in [
        "reports",
        "dispatches",
        "idempotencyRecords",
        "coordinatorNotifications",
    ] {
        assert_eq!(after[0][field], before[0][field], "{field}");
    }
    assert_eq!(after[0]["reports"][0]["reporterNodeId"], old_node);
    assert_eq!(after[0]["reports"][0]["reporterRunId"], json!("child-run"));
    assert_eq!(after[0]["dispatches"][0]["targets"][0]["panelId"], old_node);
    assert!(after[0]["idempotencyRecords"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["operation"] == "createChildTask"
            && r["resultRef"]
                .as_str()
                .unwrap()
                .ends_with(old_node.as_str().unwrap())));
}
#[test]
fn one_sided_current_child_assignments_are_rejected_without_rewriting_history() {
    let (before, after) = fixture_setup::reassignment_fixture();
    for mutation in [
        "clear-node",
        "change-task",
        "clear-new-node",
        "child-to-main",
    ] {
        let mut f = if mutation == "clear-new-node" {
            after.clone()
        } else {
            before.clone()
        };
        match mutation {
            "clear-node" => f[0]["nodes"][1]["assignedTaskId"] = Value::Null,
            "change-task" => f[0]["tasks"][0]["assignedNodeId"] = json!("new-child"),
            "child-to-main" => {
                f[0]["nodes"][1]["assignedTaskId"] = Value::Null;
                f[0]["tasks"][0]["assignedNodeId"] = json!(MAIN_AGENT_NODE_ID);
            }
            _ => f[0]["nodes"][2]["assignedTaskId"] = Value::Null,
        }
        assert_eq!(
            check(&f),
            Err(FixtureFailure::InvalidReferences),
            "{mutation}"
        );
    }
}
#[test]
fn main_assignment_requires_original_delegated_root_origin_and_no_exclusive_slot() {
    let normal = fixture_action(Some("delegateGoal"));
    assert_eq!(check(&normal), Ok(1));
    for mutation in ["missing-origin", "non-root", "exclusive-main-slot"] {
        let mut f = normal.clone();
        let index = f[0]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .position(|t| t["assignedNodeId"] == MAIN_AGENT_NODE_ID)
            .unwrap();
        match mutation {
            "missing-origin" => f[0]["idempotencyRecords"]
                .as_array_mut()
                .unwrap()
                .retain(|r| r["operation"] != "delegateGoal"),
            "non-root" => f[0]["tasks"][index]["parentTaskId"] = f[0]["tasks"][0]["id"].clone(),
            _ => f[0]["nodes"][0]["assignedTaskId"] = f[0]["tasks"][index]["id"].clone(),
        }
        assert_eq!(
            check(&f),
            Err(FixtureFailure::InvalidReferences),
            "{mutation}"
        );
    }
}
#[test]
fn dispatch_target_and_generation_root_references_use_original_consumers() {
    for path in [
        "generation-main",
        "target-node",
        "duplicate-target",
        "duplicate-dispatch",
    ] {
        let mut f = fixture();
        match path {
            "generation-main" => {
                f[0]["generations"][0]["mainNodeId"] = f[0]["nodes"][1]["id"].clone()
            }
            "target-node" => f[0]["dispatches"][0]["targets"][0]["panelId"] = json!("missing"),
            "duplicate-target" => {
                let t = f[0]["dispatches"][0]["targets"][0].clone();
                f[0]["dispatches"][0]["targets"]
                    .as_array_mut()
                    .unwrap()
                    .push(t);
            }
            _ => {
                let d = f[0]["dispatches"][0].clone();
                f[0]["dispatches"].as_array_mut().unwrap().push(d);
            }
        }
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences), "{path}");
    }
}
#[test]
fn original_replay_namespace_and_result_references_cannot_point_to_missing_rows() {
    for operation in [
        "bindMainRun",
        "createChildTask",
        "dispatchPrompt",
        "setPresentation",
    ] {
        let mut f = fixture();
        let records = f[0]["idempotencyRecords"].as_array_mut().unwrap();
        let r = records
            .iter_mut()
            .find(|r| r["operation"] == operation)
            .unwrap();
        r["resultRef"] = json!("missing");
        assert_eq!(
            check(&f),
            Err(FixtureFailure::InvalidReferences),
            "{operation}"
        );
    }
    let mut f = fixture();
    let r = f[0]["idempotencyRecords"][0].clone();
    f[0]["idempotencyRecords"].as_array_mut().unwrap().push(r);
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
}
#[test]
fn report_numeric_contract_and_request_replay_uniqueness_are_checked() {
    for (field, value) in [
        ("progressPercent", json!(101)),
        ("confidence", json!(-0.1)),
        ("confidence", json!(1.1)),
        ("summary", json!(" ")),
    ] {
        let mut f = fixture();
        f[0]["reports"][0][field] = value;
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences), "{field}");
    }
    let mut f = fixture();
    let mut r = f[0]["reports"][0].clone();
    r["id"] = json!("another-id");
    f[0]["reports"].as_array_mut().unwrap().push(r);
    assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
}

#[test]
fn original_delegate_task_actions_and_handoff_replay_metadata_are_preserved() {
    for action in [
        "delegateGoal",
        "cancelTask",
        "respondInput",
        "retryTask",
        "handoff",
    ] {
        let mut f = fixture_action(Some(action));
        assert_eq!(check(&f), Ok(1), "{action}");
        if action != "handoff" {
            let records = f[0]["idempotencyRecords"].as_array_mut().unwrap();
            let record = records
                .iter_mut()
                .find(|r| r["operation"] == action)
                .unwrap();
            record["resultRef"] = json!("missing");
            assert_eq!(
                check(&f),
                Err(FixtureFailure::InvalidReferences),
                "{action}"
            );
        }
    }
}
#[test]
fn unknown_replay_metadata_is_retained_as_unsupported_without_semantic_promotion() {
    let mut f = fixture();
    f[0]["idempotencyRecords"][0]["operation"] = json!("futureOperation");
    f[0]["idempotencyRecords"][0]["resultRef"] = json!("opaque private future reference");
    let bytes = serde_json::to_vec(&f).unwrap();
    let before = bytes.clone();
    let report = inspect_json_fixture(StoreId::OrchestrationSessions, Some(&bytes)).unwrap();
    assert_eq!(report.unsupported_replay_records(), 1);
    assert_eq!(bytes, before);
    assert!(!format!("{report:?}").contains("private"));
}
#[test]
fn request_namespace_keeps_accepted_empty_ids_and_separate_operation_keys() {
    let mut f = fixture();
    f[0]["reports"][0]["requestId"] = json!("");
    let first = f[0]["idempotencyRecords"][0]["requestId"].clone();
    f[0]["idempotencyRecords"][2]["requestId"] = first;
    assert_eq!(check(&f), Ok(1));
}
#[test]
fn relative_file_artifact_shape_is_checked_without_probing_external_git() {
    for path in ["../escape", "/absolute", "nested/../../escape"] {
        let mut f = fixture();
        f[0]["reports"][0]["artifactRefs"] =
            json!([{"kind":"file","uri":path,"label":"private","description":null}]);
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    }
    let mut f = fixture();
    f[0]["reports"][0]["artifactRefs"] = json!([{"kind":"file","uri":"not-restored-external-file.md","label":"private","description":null},{"kind":"text","uri":"opaque text preserved","label":"text","description":null}]);
    assert_eq!(check(&f), Ok(1));
}

#[test]
fn both_original_prompt_producers_share_the_byte_limit() {
    for intent in ["direct", "delegate"] {
        let mut f = fixture();
        f[0]["dispatches"][0]["intent"] = json!(intent);
        f[0]["dispatches"][0]["message"] = json!("x".repeat(MAX_PROMPT_BYTES + 1));
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
        f[0]["dispatches"][0]["message"] = json!("x".repeat(MAX_PROMPT_BYTES));
        assert_eq!(check(&f), Ok(1));
    }
}

#[tokio::test]
async fn original_command_producer_replay_and_input_response_graph_are_checked() {
    for input in [false, true] {
        let mut f = fixture_setup::command_fixture(input).await;
        assert_eq!(check(&f), Ok(1));
        let mut duplicate = f[0]["commands"][0].clone();
        duplicate["id"] = json!("different-id");
        f[0]["commands"].as_array_mut().unwrap().push(duplicate);
        assert_eq!(check(&f), Err(FixtureFailure::InvalidReferences));
    }
}
