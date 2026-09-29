//! Original closed private ledger fixtures; no live root or production recovery.
use rusqlite::Connection;
use std::fs;
use workbench_core::{
    infrastructure::{
        backup::schema_verifier::{inspect_ledger_fixture, FixtureFailure},
        data_paths::DataPaths,
        sqlite_ledger::SqliteOperationLedger,
    },
    ports::{operation_ledger::OperationLedger, process_publication_store::*},
};
fn original() -> (tempfile::TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path());
    fs::create_dir_all(paths.ledger_file().parent().unwrap()).unwrap();
    let store = SqliteOperationLedger::open(&paths).unwrap();
    store.migrate().unwrap();
    drop(store);
    (dir, paths)
}
fn inspect_unchanged(paths: &DataPaths) -> Result<(), FixtureFailure> {
    let before = fs::read(paths.ledger_file()).unwrap();
    let result = inspect_ledger_fixture(&paths.ledger_file(), 3).map(|_| ());
    assert_eq!(fs::read(paths.ledger_file()).unwrap(), before);
    result
}
#[test]
fn original_schema_indexes_constraints_and_unknown_objects_are_not_selected_column_proof() {
    for mutation in [
        "DROP INDEX operation_ledger_reserved_pending",
        "DROP INDEX operation_ledger_expiry",
        "DROP INDEX process_publication_outbox_pending",
        "ALTER TABLE operation_ledger ADD COLUMN future_field TEXT",
        "CREATE TRIGGER private_trigger AFTER INSERT ON aggregate_revision BEGIN SELECT 1; END",
    ] {
        let (_dir, paths) = original();
        let db = Connection::open(paths.ledger_file()).unwrap();
        db.execute_batch(mutation).unwrap();
        db.close().unwrap();
        assert_eq!(
            inspect_unchanged(&paths),
            Err(FixtureFailure::UnsupportedSchema),
            "{mutation}"
        );
    }
}
#[test]
fn publication_winner_requires_atomic_result_and_exactly_one_retained_outbox() {
    for mutation in [
        "INSERT INTO process_publication VALUES('a','published','{}','now','now')",
        "INSERT INTO process_publication VALUES('a','pending','{}','now','now')",
        "INSERT INTO process_publication VALUES('a','withdrawn','{}','now','now')",
    ] {
        let (_dir, paths) = original();
        let db = Connection::open(paths.ledger_file()).unwrap();
        db.execute_batch(mutation).unwrap();
        db.close().unwrap();
        assert_eq!(
            inspect_unchanged(&paths),
            Err(FixtureFailure::InvalidReferences),
            "{mutation}"
        );
    }
}
#[test]
fn original_publication_replay_pending_and_acknowledged_events_remain_read_only() {
    let (_dir, paths) = original();
    let store = SqliteOperationLedger::open(&paths).unwrap();
    store.reserve("pending").unwrap();
    store.reserve("withdrawn").unwrap();
    store.withdraw("withdrawn").unwrap();
    store.reserve("published").unwrap();
    let request = PublishRequest {
        attempt_id: "published".into(),
        kind: PublicationKind::Started,
        result: serde_json::json!({"runId":"run"}),
        payload: serde_json::json!({"runId":"run"}),
    };
    store.publish(&request).unwrap();
    drop(store);
    inspect_unchanged(&paths).unwrap();
    let store = SqliteOperationLedger::open(&paths).unwrap();
    assert!(matches!(
        store.publish(&request).unwrap(),
        PublishOutcome::Replayed(_)
    ));
    store.acknowledge_event("published:started").unwrap();
    drop(store);
    inspect_unchanged(&paths).unwrap();
}

#[test]
fn historical_versions_preserve_original_reservation_predicates_without_migration() {
    use workbench_core::infrastructure::sqlite_ledger::historical_fixture_ddl;
    for version in [1_u32, 2, 3] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.sqlite");
        let db = Connection::open(&path).unwrap();
        for ddl in historical_fixture_ddl(version).unwrap() {
            db.execute_batch(ddl).unwrap();
        }
        db.execute("INSERT INTO schema_version VALUES(?1,'fixture')", [version])
            .unwrap();
        db.close().unwrap();
        let before = fs::read(&path).unwrap();
        assert_eq!(
            inspect_ledger_fixture(&path, version)
                .unwrap()
                .schema_version(),
            version
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(if version==1 {
            "DROP INDEX operation_ledger_reserved; CREATE UNIQUE INDEX operation_ledger_reserved ON operation_ledger(aggregate,reserved_resource_id) WHERE reserved_resource_id IS NOT NULL AND state='pending';"
        } else {
            "DROP INDEX operation_ledger_reserved_pending; CREATE UNIQUE INDEX operation_ledger_reserved_pending ON operation_ledger(aggregate,reserved_resource_id) WHERE reserved_resource_id IS NOT NULL AND state='unknown';"
        }).unwrap();
        db.close().unwrap();
        let before = fs::read(&path).unwrap();
        assert_eq!(
            inspect_ledger_fixture(&path, version).unwrap_err(),
            FixtureFailure::UnsupportedSchema
        );
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
fn row(
    paths: &DataPaths,
    principal: &str,
    operation: &str,
    revision: u32,
    key: &str,
    request: &str,
) {
    let db = Connection::open(paths.ledger_file()).unwrap();
    db.execute("INSERT INTO operation_ledger VALUES('private-execution',?1,?2,?3,?4,'private-fingerprint','private-aggregate',NULL,'applied','{}',1,?5,'now','now',NULL)",rusqlite::params![principal,operation,revision,key,request]).unwrap();
    db.execute("UPDATE operation_ledger SET result_json=?1",[serde_json::json!({"id":"retained","name":"Private","workingDirectory":"removed","description":null}).to_string()]).unwrap();
    db.execute(
        "INSERT INTO aggregate_revision VALUES('private-aggregate',1,'now')",
        [],
    )
    .unwrap();
    db.close().unwrap();
}
#[test]
fn unknown_contracts_and_unvalidated_results_remain_explicit_without_key_or_state_loss() {
    for (principal, operation, revision, unsupported) in [
        ("owner", "project.create", 1, 0),
        ("future-principal", "project.create", 1, 1),
        ("owner", "future.operation", 1, 1),
        ("owner", "project.list", 1, 1),
        ("owner", "project.create", 2, 1),
    ] {
        let (_dir, paths) = original();
        row(&paths, principal, operation, revision, "key", "request");
        let before = fs::read(paths.ledger_file()).unwrap();
        let report = inspect_ledger_fixture(&paths.ledger_file(), 3).unwrap();
        assert_eq!(report.unsupported_contract_rows(), unsupported);
        assert_eq!(report.unvalidated_result_rows(), 1);
        assert_eq!(report.operation_rows(), 1);
        assert_eq!(fs::read(paths.ledger_file()).unwrap(), before);
        assert!(!format!("{report:?}").contains("private"));
    }
}
#[test]
fn original_unicode_identifier_contracts_reject_empty_and_overlong_keys_without_writes() {
    for (key, request, valid) in [
        ("".into(), "request".into(), false),
        ("key".into(), "".into(), false),
        ("한".repeat(129), "request".into(), false),
        ("key".into(), "한".repeat(129), false),
        ("한".repeat(128), "한".repeat(128), true),
    ] {
        let (_dir, paths) = original();
        row(&paths, "owner", "project.create", 1, &key, &request);
        if valid {
            inspect_unchanged(&paths).unwrap();
        } else {
            assert_eq!(
                inspect_unchanged(&paths),
                Err(FixtureFailure::InvalidDatabase)
            );
        }
    }
}

#[test]
fn original_check_and_foreign_key_policy_cannot_be_removed_from_compatible_layout() {
    use workbench_core::infrastructure::sqlite_ledger::historical_fixture_ddl;
    for removed in [
        " ON DELETE CASCADE",
        " CHECK (state IN ('pending','published','withdrawn'))",
        " CHECK (event_kind IN ('accepted','started'))",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.sqlite");
        let db = Connection::open(&path).unwrap();
        let mut changed = false;
        for ddl in historical_fixture_ddl(3).unwrap() {
            changed |= ddl.contains(removed);
            db.execute_batch(&ddl.replace(removed, "")).unwrap();
        }
        assert!(changed, "fixture must remove the intended original policy");
        db.execute("INSERT INTO schema_version VALUES(3,'fixture')", [])
            .unwrap();
        db.close().unwrap();
        let before = fs::read(&path).unwrap();
        assert_eq!(
            inspect_ledger_fixture(&path, 3).unwrap_err(),
            FixtureFailure::UnsupportedSchema
        );
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn complete_publication_scalar_path_rejects_blob_and_null_primary_keys() {
    // C-L1 missed the preceding typeof(attempt_id) guard. Exercise the complete
    // original-layout path, including the exact pending/no-outbox counterexample.
    for identity in ["X'707269766174652D6964'", "NULL"] {
        let (_dir, paths) = original();
        let db = Connection::open(paths.ledger_file()).unwrap();
        db.execute_batch(&format!(
            "INSERT INTO process_publication VALUES({identity},'pending',NULL,'now','now')"
        ))
        .unwrap();
        db.close().unwrap();
        assert_eq!(
            inspect_unchanged(&paths),
            Err(FixtureFailure::InvalidDatabase)
        );
    }
    let (_dir, paths) = original();
    let db = Connection::open(paths.ledger_file()).unwrap();
    db.execute_batch(
        "INSERT INTO process_publication VALUES('private-id','pending',NULL,'now','now')",
    )
    .unwrap();
    db.close().unwrap();
    inspect_unchanged(&paths).unwrap();
}
