//! Owned immutable fixtures only; no live root, runtime bootstrap or restore.
use rusqlite::Connection;
use std::{fs, path::Path};
use workbench_core::infrastructure::backup::schema_verifier::{
    inspect_ledger_fixture, FixtureFailure,
};

fn ledger(path: &Path, version: i64) {
    let db = Connection::open(path).unwrap();
    // Historical v2 table shape. The checker never runs this DDL or migration.
    db.execute_batch("CREATE TABLE schema_version(version INTEGER NOT NULL, applied_at TEXT NOT NULL);
        CREATE TABLE operation_ledger(execution_id TEXT PRIMARY KEY, principal_kind TEXT NOT NULL,
        operation TEXT NOT NULL, contract_revision INTEGER NOT NULL, idempotency_key TEXT NOT NULL,
        input_fingerprint TEXT NOT NULL, aggregate TEXT NOT NULL, reserved_resource_id TEXT,
        state TEXT NOT NULL, result_json TEXT, revision INTEGER, request_id TEXT NOT NULL,
        created_at TEXT NOT NULL, updated_at TEXT NOT NULL, expires_at TEXT,
        UNIQUE(principal_kind,operation,contract_revision,idempotency_key));
        CREATE TABLE aggregate_revision(aggregate TEXT PRIMARY KEY, revision INTEGER NOT NULL, updated_at TEXT NOT NULL);
        INSERT INTO operation_ledger VALUES('fixture','owner','fixture.operation',1,'key','fingerprint','fixture',NULL,'applied','{}',1,'request','now','now',NULL);").unwrap();
    db.execute(
        "INSERT INTO schema_version VALUES (?1,'fixture')",
        [version],
    )
    .unwrap();
    if version >= 3 {
        db.execute_batch("CREATE TABLE process_publication(attempt_id TEXT PRIMARY KEY,state TEXT NOT NULL,result_json TEXT,created_at TEXT NOT NULL,updated_at TEXT NOT NULL);
        CREATE TABLE process_publication_outbox(event_id TEXT PRIMARY KEY,attempt_id TEXT NOT NULL UNIQUE REFERENCES process_publication(attempt_id),event_kind TEXT NOT NULL,payload_json TEXT NOT NULL,created_at TEXT NOT NULL,delivered_at TEXT);").unwrap();
    }
    db.close().unwrap();
}
fn directory_bytes(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_name().unwrap().to_str().unwrap().to_string(),
                fs::read(path).unwrap(),
            )
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}
#[test]
fn file_backed_v2_v3_close_reopen_is_read_only_and_not_a_semantic_capability() {
    for version in [2, 3] {
        let dir = tempfile::tempdir().unwrap();
        // URI metacharacters must not select a different file or connection mode.
        let path = dir.path().join("fixture ?#%.sqlite");
        ledger(&path, version);
        let before = directory_bytes(dir.path());
        for _ in 0..2 {
            let report = inspect_ledger_fixture(&path, version as u32).unwrap();
            assert_eq!(report.schema_version(), version as u32);
            assert_eq!(report.operation_rows(), 1);
            assert!(!format!("{report:?}").contains("fingerprint"));
        }
        assert_eq!(directory_bytes(dir.path()), before);
    }
}
#[test]
fn unsupported_schema_corruption_and_declared_schema_skew_never_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.sqlite");
    ledger(&path, 4);
    let before = directory_bytes(dir.path());
    assert_eq!(
        inspect_ledger_fixture(&path, 4).unwrap_err(),
        FixtureFailure::UnsupportedSchema
    );
    assert_eq!(directory_bytes(dir.path()), before);
    fs::write(&path, b"not a SQLite database PRIVATE SENTINEL").unwrap();
    let before = directory_bytes(dir.path());
    let err = inspect_ledger_fixture(&path, 3).unwrap_err();
    assert_eq!(err, FixtureFailure::InvalidDatabase);
    assert!(!format!("{err:?}").contains("SENTINEL"));
    assert_eq!(directory_bytes(dir.path()), before);
    fs::remove_file(&path).unwrap();
    ledger(&path, 2);
    let before = directory_bytes(dir.path());
    assert_eq!(
        inspect_ledger_fixture(&path, 3).unwrap_err(),
        FixtureFailure::SchemaMismatch
    );
    assert_eq!(directory_bytes(dir.path()), before);
}
#[test]
fn missing_file_missing_columns_and_broken_outbox_references_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.sqlite");
    assert_eq!(
        inspect_ledger_fixture(&path, 3).unwrap_err(),
        FixtureFailure::Unavailable
    );
    assert!(directory_bytes(dir.path()).is_empty());
    ledger(&path, 3);
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO process_publication_outbox VALUES('missing:started','missing','started','{}','now',NULL)").unwrap();
    db.close().unwrap();
    let before = directory_bytes(dir.path());
    assert_eq!(
        inspect_ledger_fixture(&path, 3).unwrap_err(),
        FixtureFailure::InvalidReferences
    );
    assert_eq!(directory_bytes(dir.path()), before);
    let db = Connection::open(&path).unwrap();
    db.execute_batch("DELETE FROM process_publication_outbox; ALTER TABLE operation_ledger DROP COLUMN result_json;").unwrap();
    db.close().unwrap();
    let before = directory_bytes(dir.path());
    assert_eq!(
        inspect_ledger_fixture(&path, 3).unwrap_err(),
        FixtureFailure::InvalidDatabase
    );
    assert_eq!(directory_bytes(dir.path()), before);
}

use serde_json::json;
use workbench_core::{
    domain::{agent_orchestration::OrchestrationSession, backup::StoreId},
    infrastructure::backup::schema_verifier::inspect_json_fixture,
};
#[test]
fn original_json_shapes_and_absent_defaults_are_distinct_from_empty_or_corrupt_bytes() {
    let fixtures = [
        (
            StoreId::Projects,
            json!([{"id":"p","name":"project","workingDirectory":"fixture","description":null}]),
        ),
        (
            StoreId::SavedPrompts,
            json!([{"id":"prompt","label":"label","prompt":"private metadata"}]),
        ),
        (
            StoreId::Goals,
            json!([{"workingDirectory":"fixture","objective":"goal","status":"active","tokenBudget":null,"tokensUsed":0,"timeUsedSeconds":0,"createdAt":"now","updatedAt":"now"}]),
        ),
        (
            StoreId::AgentRunSettings,
            json!([{"workingDirectory":"fixture"}]),
        ),
        (
            StoreId::AcpSessions,
            json!([{"runId":"run","sessionId":"session","agentId":"codex","task":"private task","createdAt":"now","updatedAt":"now"}]),
        ),
        (
            StoreId::OrchestrationSessions,
            serde_json::to_value(vec![OrchestrationSession::new(
                "session", "fixture", "bench", "now",
            )])
            .unwrap(),
        ),
        (StoreId::Appearance, json!({})),
        (
            StoreId::SessionWindows,
            json!([{"workingDirectory":"fixture","x":0,"y":0,"width":800,"height":600}]),
        ),
        (
            StoreId::WorkspaceLayouts,
            json!([{"workingDirectory":"fixture"}]),
        ),
    ];
    for (id, value) in fixtures {
        let bytes = serde_json::to_vec(&value).unwrap();
        let report = inspect_json_fixture(id, Some(&bytes)).unwrap();
        assert_eq!(report.records(), 1);
        let default = inspect_json_fixture(id, None).unwrap();
        assert_eq!(
            default.records(),
            if id == StoreId::Appearance { 1 } else { 0 }
        );
        assert_eq!(
            inspect_json_fixture(id, Some(b"")).unwrap_err(),
            FixtureFailure::InvalidJson
        );
        assert_eq!(
            inspect_json_fixture(id, Some(b"{ PRIVATE SENTINEL")).unwrap_err(),
            FixtureFailure::InvalidJson
        );
        assert!(!format!("{report:?}").contains("private"));
    }
}
#[test]
fn original_appearance_normalization_and_duplicate_record_ids_are_checked() {
    let normalized =
        inspect_json_fixture(StoreId::Appearance, Some(br#"{"fontSizeStep":12}"#)).unwrap();
    assert_eq!(normalized.font_size_step(), Some(0));
    assert_eq!(
        inspect_json_fixture(StoreId::Appearance, Some(br#"{"fontSizeStep":128}"#)).unwrap_err(),
        FixtureFailure::InvalidJson
    );
    let duplicate =
        br#"[{"id":"same","label":"a","prompt":"a"},{"id":"same","label":"b","prompt":"b"}]"#;
    assert_eq!(
        inspect_json_fixture(StoreId::SavedPrompts, Some(duplicate)).unwrap_err(),
        FixtureFailure::InvalidReferences
    );
    let duplicate_field = br#"[{"id":"first","id":"second","label":"a","prompt":"a"}]"#;
    assert_eq!(
        inspect_json_fixture(StoreId::SavedPrompts, Some(duplicate_field)).unwrap_err(),
        FixtureFailure::InvalidJson
    );
}
#[test]
fn orchestration_node_reference_failure_does_not_run_recovery_or_rewrite_schema() {
    let mut session = OrchestrationSession::new("session", "fixture", "bench", "now");
    session.nodes[0].assigned_task_id = Some("missing-task".into());
    let bytes = serde_json::to_vec(&vec![session]).unwrap();
    let before = bytes.clone();
    assert_eq!(
        inspect_json_fixture(StoreId::OrchestrationSessions, Some(&bytes)).unwrap_err(),
        FixtureFailure::InvalidReferences
    );
    assert_eq!(bytes, before);
}

#[test]
fn actual_current_ledger_ddl_is_read_only_after_fixture_creation_and_close() {
    use workbench_core::{
        infrastructure::{data_paths::DataPaths, sqlite_ledger::SqliteOperationLedger},
        ports::operation_ledger::OperationLedger,
    };
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path());
    fs::create_dir_all(paths.ledger_file().parent().unwrap()).unwrap();
    // Fixture setup only. inspect_ledger_fixture does not call open/migrate.
    let db = SqliteOperationLedger::open(&paths).unwrap();
    db.migrate().unwrap();
    drop(db);
    let ledger_dir = paths.ledger_file().parent().unwrap().to_path_buf();
    let before = directory_bytes(&ledger_dir);
    assert_eq!(
        inspect_ledger_fixture(&paths.ledger_file(), 3)
            .unwrap()
            .operation_rows(),
        0
    );
    assert_eq!(directory_bytes(&ledger_dir), before);
}
#[test]
fn sidecars_oversized_and_json_structure_quotas_are_not_silently_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.sqlite");
    ledger(&path, 3);
    let sidecar = dir.path().join("fixture.sqlite-wal");
    fs::write(&sidecar, b"fixture WAL").unwrap();
    let before = directory_bytes(dir.path());
    assert_eq!(
        inspect_ledger_fixture(&path, 3).unwrap_err(),
        FixtureFailure::InvalidDatabase
    );
    assert_eq!(directory_bytes(dir.path()), before);
    fs::remove_file(&sidecar).unwrap();
    let oversized = dir.path().join("oversized.sqlite");
    fs::File::create(&oversized)
        .unwrap()
        .set_len(16 * 1024 * 1024 + 1)
        .unwrap();
    assert_eq!(
        inspect_ledger_fixture(&oversized, 3).unwrap_err(),
        FixtureFailure::QuotaExceeded
    );
    assert_eq!(
        fs::metadata(&oversized).unwrap().len(),
        16 * 1024 * 1024 + 1
    );
    let large = vec![b' '; 1024 * 1024 + 1];
    assert_eq!(
        inspect_json_fixture(StoreId::Appearance, Some(&large)).unwrap_err(),
        FixtureFailure::QuotaExceeded
    );
    let nested = format!("{}0{}", "[".repeat(34), "]".repeat(34));
    assert_eq!(
        inspect_json_fixture(StoreId::Appearance, Some(nested.as_bytes())).unwrap_err(),
        FixtureFailure::QuotaExceeded
    );
    let dense = format!("[{}]", vec!["0"; 8192].join(","));
    assert_eq!(
        inspect_json_fixture(StoreId::Appearance, Some(dense.as_bytes())).unwrap_err(),
        FixtureFailure::QuotaExceeded
    );
}

#[test]
fn nullable_counterfeit_outbox_identity_is_rejected_not_treated_as_valid() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.sqlite");
    ledger(&path, 3);
    let db = Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE process_publication_outbox;
        CREATE TABLE process_publication_outbox(event_id TEXT,attempt_id TEXT,event_kind TEXT,payload_json TEXT,created_at TEXT,delivered_at TEXT);
        INSERT INTO process_publication VALUES('attempt','published','{}','now','now');
        INSERT INTO process_publication_outbox VALUES(NULL,'attempt',NULL,'{}','now',NULL);").unwrap();
    db.close().unwrap();
    let before = directory_bytes(dir.path());
    assert_eq!(
        inspect_ledger_fixture(&path, 3).unwrap_err(),
        FixtureFailure::InvalidReferences
    );
    assert_eq!(directory_bytes(dir.path()), before);
}

#[test]
fn sqlite_scalar_types_and_json_results_are_validated_without_mutation() {
    for mutation in [
        "UPDATE operation_ledger SET execution_id=NULL",
        "UPDATE operation_ledger SET contract_revision=1.5",
        "UPDATE operation_ledger SET revision=1.5",
        "UPDATE operation_ledger SET result_json='PRIVATE invalid JSON'",
        "UPDATE operation_ledger SET result_json=NULL",
        "INSERT INTO aggregate_revision VALUES('bad',-1,'now')",
        "UPDATE schema_version SET version=2.5",
        "INSERT INTO process_publication VALUES('bad','unsupported',NULL,'now','now')",
        "INSERT INTO process_publication VALUES('bad','published','PRIVATE invalid JSON','now','now')",
    ] {
        let dir=tempfile::tempdir().unwrap();let path=dir.path().join("fixture.sqlite");
        ledger(&path,3);
        let db=Connection::open(&path).unwrap();db.execute_batch(mutation).unwrap();db.close().unwrap();
        let before=directory_bytes(dir.path());
        assert_eq!(inspect_ledger_fixture(&path,3).unwrap_err(),FixtureFailure::InvalidDatabase,"{mutation}");
        assert_eq!(directory_bytes(dir.path()),before);
    }
}

#[test]
fn contract_revision_lower_and_upper_bounds_use_the_complete_validation_path() {
    // Codex looked at the new upper-bound predicate; the pre-existing state
    // predicate already rejects revisions < 1. Exercise the complete path.
    for revision in [-1_i64, 0, 4_294_967_296] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.sqlite");
        ledger(&path, 3);
        let db = Connection::open(&path).unwrap();
        db.execute(
            "UPDATE operation_ledger SET contract_revision=?1",
            [revision],
        )
        .unwrap();
        db.close().unwrap();
        let before = directory_bytes(dir.path());
        assert_eq!(
            inspect_ledger_fixture(&path, 3).unwrap_err(),
            FixtureFailure::InvalidDatabase
        );
        assert_eq!(directory_bytes(dir.path()), before);
    }
    for revision in [1_i64, 4_294_967_295] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.sqlite");
        ledger(&path, 3);
        let db = Connection::open(&path).unwrap();
        db.execute(
            "UPDATE operation_ledger SET contract_revision=?1",
            [revision],
        )
        .unwrap();
        db.close().unwrap();
        let before = directory_bytes(dir.path());
        inspect_ledger_fixture(&path, 3).unwrap();
        assert_eq!(directory_bytes(dir.path()), before);
    }
}
