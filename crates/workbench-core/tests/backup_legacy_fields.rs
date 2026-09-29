//! Original-reader ignored-field evidence, not schema/restore admission.
use serde_json::{json, Value};
use workbench_core::{
    domain::backup::StoreId,
    infrastructure::backup::schema_verifier::{inspect_json_fixture, FixtureFailure},
};
#[allow(dead_code)] // Shared original producer includes command/reassignment fixtures used by other targets.
#[path = "common/backup_graph.rs"]
mod fixture_setup;
fn check(id: StoreId, value: Value) -> usize {
    let bytes = serde_json::to_vec(&value).unwrap();
    let before = bytes.clone();
    let report = inspect_json_fixture(id, Some(&bytes)).unwrap();
    assert_eq!(bytes, before);
    assert!(!format!("{report:?}").contains("private"));
    report.ignored_member_values()
}
#[test]
fn original_reader_ignored_members_are_explicit_for_every_json_store() {
    let cases = [
        (
            StoreId::Projects,
            json!([{"id":"p","name":"Project","workingDirectory":"worktree","description":null}]),
        ),
        (
            StoreId::SavedPrompts,
            json!([{"id":"p","label":"Prompt","prompt":"text"}]),
        ),
        (
            StoreId::Goals,
            json!([{"workingDirectory":"worktree","objective":"goal","status":"active","tokenBudget":null,"tokensUsed":0,"timeUsedSeconds":0,"createdAt":"now","updatedAt":"now"}]),
        ),
        (
            StoreId::AgentRunSettings,
            json!([{"workingDirectory":"worktree"}]),
        ),
        (
            StoreId::AcpSessions,
            json!([{"runId":"run","sessionId":"session","agentId":"codex","task":"task","createdAt":"now","updatedAt":"now"}]),
        ),
        (
            StoreId::OrchestrationSessions,
            fixture_setup::graph_fixture(None),
        ),
        (StoreId::Appearance, json!({"fontSizeStep":0})),
        (
            StoreId::SessionWindows,
            json!([{"workingDirectory":"worktree","x":0,"y":0,"width":400,"height":300}]),
        ),
        (
            StoreId::WorkspaceLayouts,
            json!([{"workingDirectory":"worktree"}]),
        ),
    ];
    for (id, mut value) in cases {
        assert_eq!(check(id, value.clone()), 0, "{id:?}");
        let row = if id == StoreId::Appearance {
            &mut value
        } else {
            &mut value[0]
        };
        row["privateUnknownMember"] = json!({"privateNested":{"privateLeaf":[1,2,3]}});
        assert_eq!(check(id, value), 1, "{id:?}");
    }
}
#[test]
fn nested_profile_and_role_unknown_fields_are_counted_without_counting_dynamic_maps() {
    let settings = json!([{"workingDirectory":"worktree","commandOverrides":{"globalEnv":{"PRIVATE_KEY":"private value"},"agentCommands":{"codex":"private command"},"profiles":[{"id":"codex","agentType":"codex","env":{"PRIVATE_PROFILE_KEY":"private value"},"privateProfileField":1}],"privateOverrideField":1},"ralphLoop":{"enabled":false,"maxIterations":5,"delayMs":0,"stopOnError":true,"promptTemplate":"","privateLoopField":1}}]);
    assert_eq!(check(StoreId::AgentRunSettings, settings), 3);
    let mut graph = fixture_setup::graph_fixture(None);
    graph[0]["nodes"][1]["role"]["privateRoleField"] = json!(1);
    assert_eq!(check(StoreId::OrchestrationSessions, graph), 1);
}
#[test]
fn legacy_skipped_binding_and_original_optional_defaults_are_preserved() {
    let mut graph = fixture_setup::graph_fixture(None);
    graph[0]["boundWindowLabel"] = json!("private-old-window");
    graph[0]["boundBenchId"] = json!("private-old-bench");
    assert_eq!(check(StoreId::OrchestrationSessions, graph), 2);
    let settings = json!([{"workingDirectory":"worktree"}]);
    let original: Vec<workbench_core::domain::agent_run_settings::AgentRunSettings> =
        serde_json::from_value(settings.clone()).unwrap();
    assert_eq!(original[0].model_id, "providerDefault");
    assert_eq!(check(StoreId::AgentRunSettings, settings), 0);
}
#[test]
fn ignored_fields_do_not_bypass_duplicate_scalar_or_structural_rejection() {
    for bytes in [
        br#"[{"workingDirectory":"worktree","privateUnknown":{"x":1,"x":2}}]"#.as_slice(),
        br#"[{"workingDirectory":"worktree","permissionMode":"unknown-mode","privateUnknown":1}]"#.as_slice(),
        br#"[{"workingDirectory":"worktree","ralphLoop":{"enabled":false,"maxIterations":-1,"delayMs":0,"stopOnError":true,"promptTemplate":""}}]"#.as_slice(),
    ] {
        assert_eq!(inspect_json_fixture(StoreId::AgentRunSettings,Some(bytes)).unwrap_err(),FixtureFailure::InvalidJson);
    }
    let mut deep = json!(0);
    for _ in 0..34 {
        deep = json!([deep]);
    }
    let bytes = serde_json::to_vec(&json!([{"workingDirectory":"worktree","privateUnknown":deep}]))
        .unwrap();
    assert_eq!(
        inspect_json_fixture(StoreId::AgentRunSettings, Some(&bytes)).unwrap_err(),
        FixtureFailure::QuotaExceeded
    );
}
