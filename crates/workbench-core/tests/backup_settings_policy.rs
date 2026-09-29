//! Original pure settings normalization/effective-profile evidence, never writes.
use serde_json::{json, Value};
use workbench_core::{
    application::agent_run_settings_service::{effective_profiles, normalize_settings},
    domain::{
        agent_run_settings::{
            AgentRunSettings, APP_COMMAND_OVERRIDE_SETTINGS_KEY, BUILT_IN_AGENT_TYPES,
        },
        backup::StoreId,
    },
    infrastructure::backup::schema_verifier::inspect_json_fixture,
};
fn audit(
    rows: Value,
) -> workbench_core::infrastructure::backup::schema_verifier::JsonFixtureReport {
    let bytes = serde_json::to_vec(&rows).unwrap();
    let before = bytes.clone();
    let report = inspect_json_fixture(StoreId::AgentRunSettings, Some(&bytes)).unwrap();
    assert_eq!(bytes, before);
    report
}
#[test]
fn legacy_missing_fields_and_command_only_profiles_keep_original_defaults() {
    let rows = json!([{"workingDirectory":APP_COMMAND_OVERRIDE_SETTINGS_KEY,"commandOverrides":{"agentCommands":{"codex":"private-command"}}}]);
    let original: Vec<AgentRunSettings> = serde_json::from_value(rows.clone()).unwrap();
    let profiles = effective_profiles(&original[0].command_overrides);
    assert_eq!(profiles.len(), 5);
    assert_eq!(
        profiles
            .iter()
            .find(|p| p.id == "codex")
            .unwrap()
            .command
            .as_deref(),
        Some("private-command")
    );
    let report = audit(rows);
    let evidence = report.settings_policy().unwrap();
    assert_eq!(evidence.seeded_builtin_profiles(), 5);
    assert_eq!(evidence.normalization_rejected_rows(), 0);
    assert_eq!(evidence.missing_selected_profiles(), 0);
    assert!(!format!("{report:?}").contains("private-command"));
}
#[test]
fn deleted_profile_selection_is_preserved_as_evidence_not_rewritten_to_a_builtin() {
    let report = audit(
        json!([{"workingDirectory":"retained-worktree","agentId":"deleted-private-profile"}]),
    );
    assert_eq!(
        report
            .settings_policy()
            .unwrap()
            .missing_selected_profiles(),
        1
    );
    assert!(!format!("{report:?}").contains("deleted-private-profile"));
}
#[test]
fn selected_custom_profile_uses_app_global_inventory_not_local_override_data() {
    let custom = json!({"id":"custom","agentType":"codex","enabled":true,"builtIn":false});
    let rows = json!([{"workingDirectory":APP_COMMAND_OVERRIDE_SETTINGS_KEY,"commandOverrides":{"profiles":[custom]}},{"workingDirectory":"retained-worktree","agentId":"custom"}]);
    assert_eq!(
        audit(rows)
            .settings_policy()
            .unwrap()
            .missing_selected_profiles(),
        0
    );
    let local = json!([{"workingDirectory":"retained-worktree","agentId":"custom","commandOverrides":{"profiles":[custom]}}]);
    assert_eq!(
        audit(local)
            .settings_policy()
            .unwrap()
            .missing_selected_profiles(),
        1
    );
}
#[test]
fn original_builtin_save_invariant_failure_does_not_trigger_restore_normalization() {
    let profiles: Vec<_> = BUILT_IN_AGENT_TYPES
        .iter()
        .map(|id| json!({"id":id,"agentType":id,"enabled":false,"builtIn":true}))
        .collect();
    let rows = json!([{"workingDirectory":APP_COMMAND_OVERRIDE_SETTINGS_KEY,"commandOverrides":{"profiles":profiles}}]);
    let original: Vec<AgentRunSettings> = serde_json::from_value(rows.clone()).unwrap();
    assert!(normalize_settings(original[0].clone()).is_err());
    let report = audit(rows);
    assert_eq!(
        report
            .settings_policy()
            .unwrap()
            .normalization_rejected_rows(),
        1
    );
}
#[test]
fn original_normalization_changes_and_duplicate_profile_ids_are_explicit_not_silent() {
    let rows = json!([{"workingDirectory":" worktree ","agentId":" codex ","commandOverrides":{"profiles":[{"id":" custom ","agentType":"codex","name":""},{"id":"custom","agentType":"codex","name":"Different"},{"id":" ","agentType":"future-agent"}]}}]);
    let original: Vec<AgentRunSettings> = serde_json::from_value(rows.clone()).unwrap();
    let normalized = normalize_settings(original[0].clone()).unwrap();
    assert_ne!(normalized, original[0]);
    let report = audit(rows);
    let evidence = report.settings_policy().unwrap();
    assert_eq!(evidence.normalization_changed_rows(), 1);
    assert_eq!(evidence.duplicate_profile_ids(), 1);
    assert_eq!(evidence.blank_profile_ids(), 1);
    assert_eq!(evidence.unknown_agent_types(), 1);
}
