//! Closed inventory only: no filesystem writes, snapshot, or writer-fence proof.
use std::collections::HashSet;
use workbench_core::{
    domain::backup::{Projection, SourceFormat, StoreId, StoreOwner},
    infrastructure::data_paths::DataPaths,
};

#[test]
fn inventory_is_closed_unique_and_separates_seven_server_three_desktop_stores() {
    let paths: HashSet<_> = StoreId::ALL
        .iter()
        .map(|id| id.descriptor().relative_path)
        .collect();
    assert_eq!(paths.len(), 10);
    assert_eq!(
        StoreId::ALL
            .iter()
            .filter(|id| id.descriptor().owner == StoreOwner::Server)
            .count(),
        7
    );
    assert_eq!(
        StoreId::ALL
            .iter()
            .filter(|id| id.descriptor().owner == StoreOwner::Desktop)
            .count(),
        3
    );
    for id in StoreId::ALL {
        let encoded = serde_json::to_string(&id).unwrap();
        assert_eq!(serde_json::from_str::<StoreId>(&encoded).unwrap(), id);
    }
    for unknown in [
        "../projects.json",
        "workbench/server/server.json",
        "logs",
        "credentials",
        "git-repository",
        "cache",
    ] {
        assert!(serde_json::from_value::<StoreId>(serde_json::json!(unknown)).is_err());
    }
}

#[test]
fn server_inventory_paths_match_actual_data_paths_without_opening_stores() {
    let paths = DataPaths::new("fixture-root");
    for (id, actual) in [
        (StoreId::Projects, paths.projects_file()),
        (StoreId::SavedPrompts, paths.saved_prompts_file()),
        (StoreId::Goals, paths.goals_file()),
        (StoreId::AgentRunSettings, paths.agent_run_settings_file()),
        (StoreId::Ledger, paths.ledger_file()),
    ] {
        assert_eq!(
            actual,
            paths.app_data_dir().join(id.descriptor().relative_path)
        );
    }
}

#[test]
fn known_store_source_literals_match_inventory_but_do_not_prove_all_writer_coverage() {
    for (id, source, declaration) in [
        (StoreId::AcpSessions, include_str!("../src/infrastructure/fs/acp_session_store.rs"), "join(\"acp-sessions.json\")"),
        (StoreId::OrchestrationSessions, include_str!("../src/infrastructure/fs/orchestration_store.rs"), "join(\"orchestration-sessions.json\")"),
        (StoreId::Appearance, include_str!("../../../apps/agentic-workbench/src-tauri/src/infrastructure/json_appearance_preferences_repository.rs"), "const STORE_FILE: &str = \"appearance-preferences.json\";"),
        (StoreId::SessionWindows, include_str!("../../../apps/agentic-workbench/src-tauri/src/infrastructure/json_session_window_state_repository.rs"), "store_path: dir.join(\"session-window-states.json\")"),
        (StoreId::WorkspaceLayouts, include_str!("../../../apps/agentic-workbench/src-tauri/src/infrastructure/json_worktree_workspace_layout_repository.rs"), "store_path: dir.join(\"worktree-workspace-layouts.json\")"),
    ] {
        assert!(source.contains(declaration), "known literal changed: {id:?}");
        assert!(declaration.contains(id.descriptor().relative_path));
    }
}

#[test]
fn settings_and_ledger_require_distinct_credential_projection() {
    assert_eq!(
        StoreId::AgentRunSettings.descriptor().projection,
        Projection::AgentSettings
    );
    assert_eq!(
        StoreId::Ledger.descriptor().projection,
        Projection::TypedLedgerResults
    );
    assert_eq!(StoreId::Ledger.descriptor().format, SourceFormat::Sqlite);
    assert_eq!(
        StoreId::SavedPrompts.descriptor().projection,
        Projection::PrivateMetadata
    );
}
