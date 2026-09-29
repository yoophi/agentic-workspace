//! Closed original-store result/state fixtures, no engine or live storage root.
use serde_json::{json, Value};
use std::fs;
use workbench_core::{
    infrastructure::{
        backup::schema_verifier::{inspect_ledger_fixture, FixtureFailure},
        data_paths::DataPaths,
        sqlite_ledger::SqliteOperationLedger,
    },
    ports::operation_ledger::{LedgerKey, NewLedgerEntry, OperationLedger},
};
use workbench_protocol::{
    operations::{common::EmptyOutput, OPERATIONS},
    IdempotencyKey, IdempotencyScope, OperationId, PrincipalKind, RequestId,
};
fn fixture(id: OperationId, result: &Value, failed: bool) -> (tempfile::TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path());
    fs::create_dir_all(paths.ledger_file().parent().unwrap()).unwrap();
    let store = SqliteOperationLedger::open(&paths).unwrap();
    store.migrate().unwrap();
    let execution = store
        .begin(NewLedgerEntry {
            key: LedgerKey {
                principal_kind: PrincipalKind::Owner,
                operation: id,
                contract_revision: 1,
                idempotency_key: IdempotencyKey::new("key").unwrap(),
            },
            input_fingerprint: "private-fingerprint".into(),
            aggregate: "fixture".into(),
            reserved_resource_id: None,
            request_id: RequestId::new("request").unwrap(),
        })
        .unwrap();
    if failed {
        store.fail(&execution, result).unwrap();
    } else {
        store.complete(&execution, result).unwrap();
    }
    drop(store);
    (dir, paths)
}
fn original_output(id: OperationId) -> Value {
    match id {
        OperationId::ProjectCreate | OperationId::ProjectUpdate => {
            json!({"id":"deleted-project","name":"Private","workingDirectory":"removed-worktree","description":null})
        }
        OperationId::SavedPromptCreate | OperationId::SavedPromptUpdate => {
            json!({"id":"deleted-prompt","label":"Private","prompt":"private"})
        }
        OperationId::GoalCreate | OperationId::GoalUpdate | OperationId::GoalRecordProgress => {
            json!({"workingDirectory":"removed-worktree","objective":"Private","status":"active","tokenBudget":null,"tokensUsed":0,"timeUsedSeconds":0,"createdAt":"now","updatedAt":"now"})
        }
        OperationId::AgentRunSettingsSave => {
            json!({"workingDirectory":"removed-worktree","agentId":"deleted-custom-profile","commandOverrides":{"globalEnv":{"FIXTURE":"private-value"}}})
        }
        OperationId::RunStart => {
            json!({"id":"retained-run","goal":"Private","agentId":"deleted-custom-profile"})
        }
        OperationId::ProjectDelete
        | OperationId::SavedPromptDelete
        | OperationId::GoalClear
        | OperationId::GitCreateWorktree
        | OperationId::GitDeleteWorktree => serde_json::to_value(EmptyOutput).unwrap(),
        _ => panic!("new Durable operation must gain an explicit original result fixture"),
    }
}
fn inspect(paths: &DataPaths) -> Result<(), FixtureFailure> {
    let before = fs::read(paths.ledger_file()).unwrap();
    let result = inspect_ledger_fixture(&paths.ledger_file(), 3).map(|report| {
        assert_eq!(report.typed_result_rows(), 1);
        assert_eq!(report.unvalidated_result_rows(), 1);
    });
    assert_eq!(fs::read(paths.ledger_file()).unwrap(), before);
    result
}
#[test]
fn every_original_durable_operation_has_positive_and_wrong_shape_result_fixtures() {
    let specs: Vec<_> = OPERATIONS
        .iter()
        .filter(|s| s.idempotency_scope == Some(IdempotencyScope::Durable))
        .collect();
    assert_eq!(specs.len(), 14);
    for spec in specs {
        let (_dir, paths) = fixture(spec.id, &original_output(spec.id), false);
        inspect(&paths).unwrap();
        let (_dir, paths) = fixture(spec.id, &json!("wrong typed result"), false);
        assert_eq!(
            inspect(&paths),
            Err(FixtureFailure::InvalidDatabase),
            "{}",
            spec.id
        );
    }
}
#[test]
fn failed_rows_require_original_fault_shape_while_preserving_private_details() {
    let fault = workbench_protocol::WorkbenchFault::internal(
        RequestId::new("original-request").unwrap(),
        "private message",
    )
    .with_details(json!({"opaque":"private details"}));
    let (_dir, paths) = fixture(
        OperationId::ProjectCreate,
        &serde_json::to_value(fault).unwrap(),
        true,
    );
    inspect(&paths).unwrap();
    let (_dir, paths) = fixture(
        OperationId::ProjectCreate,
        &json!({"code":"internal"}),
        true,
    );
    assert_eq!(inspect(&paths), Err(FixtureFailure::InvalidDatabase));
}
#[test]
fn stored_state_result_and_aggregate_revision_must_match_original_transactions() {
    for mutation in [
        "UPDATE operation_ledger SET state='pending'",
        "UPDATE operation_ledger SET state='unknown'",
        "UPDATE operation_ledger SET revision=NULL",
        "UPDATE operation_ledger SET revision=0",
        "DELETE FROM aggregate_revision",
        "UPDATE aggregate_revision SET revision=0",
    ] {
        let (_dir, paths) = fixture(
            OperationId::ProjectCreate,
            &original_output(OperationId::ProjectCreate),
            false,
        );
        let db = rusqlite::Connection::open(paths.ledger_file()).unwrap();
        db.execute_batch(mutation).unwrap();
        db.close().unwrap();
        assert_eq!(
            inspect(&paths),
            Err(FixtureFailure::InvalidReferences),
            "{mutation}"
        );
    }
}

#[test]
fn original_output_and_fault_ignored_members_remain_unvalidated_without_private_diagnostics() {
    let mut output = original_output(OperationId::AgentRunSettingsSave);
    output["privateOutputField"] = json!({"privateNested":[1,2,3]});
    output["commandOverrides"]["privateNestedField"] = json!(1);
    let (_dir, paths) = fixture(OperationId::AgentRunSettingsSave, &output, false);
    let before = fs::read(paths.ledger_file()).unwrap();
    let report = inspect_ledger_fixture(&paths.ledger_file(), 3).unwrap();
    assert_eq!(report.ignored_result_member_values(), 2);
    assert_eq!(report.typed_result_rows(), 1);
    assert_eq!(report.unvalidated_result_rows(), 1);
    assert_eq!(fs::read(paths.ledger_file()).unwrap(), before);
    assert!(!format!("{report:?}").contains("private"));
    let mut fault = serde_json::to_value(
        workbench_protocol::WorkbenchFault::internal(RequestId::new("request").unwrap(), "private")
            .with_details(json!({"privateOpaqueDetail":{"privateNested":1}})),
    )
    .unwrap();
    fault["privateFutureFaultField"] = json!(1);
    let (_dir, paths) = fixture(OperationId::ProjectCreate, &fault, true);
    let report = inspect_ledger_fixture(&paths.ledger_file(), 3).unwrap();
    assert_eq!(report.ignored_result_member_values(), 1); // details is original opaque Value, not ignored.
    assert_eq!(report.unvalidated_result_rows(), 1);
    assert!(!format!("{report:?}").contains("private"));
}
