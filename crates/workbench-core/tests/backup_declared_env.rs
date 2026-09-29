//! Declared env policy evidence only: no projection/export/restore/capability.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use workbench_core::{
    application::backup_verification::ArchiveDecoder,
    domain::backup::{ManifestLimits, StoreId},
    infrastructure::{
        backup::{fixture_payloads::ImmutableFixturePayloads, schema_verifier::FixtureFailure},
        data_paths::DataPaths,
        sqlite_ledger::SqliteOperationLedger,
    },
    ports::operation_ledger::{LedgerKey, NewLedgerEntry, OperationLedger},
};
use workbench_protocol::{IdempotencyKey, OperationId, PrincipalKind, RequestId};
fn image(output: Option<(OperationId, Value, bool)>, publication: bool) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path());
    fs::create_dir_all(paths.ledger_file().parent().unwrap()).unwrap();
    let store = SqliteOperationLedger::open(&paths).unwrap();
    store.migrate().unwrap();
    if let Some((operation, result, failed)) = output {
        let id = store
            .begin(NewLedgerEntry {
                key: LedgerKey {
                    principal_kind: PrincipalKind::Owner,
                    operation,
                    contract_revision: 1,
                    idempotency_key: IdempotencyKey::new("key").unwrap(),
                },
                input_fingerprint: "private fingerprint".into(),
                aggregate: "fixture".into(),
                reserved_resource_id: None,
                request_id: RequestId::new("request").unwrap(),
            })
            .unwrap();
        if failed {
            store.fail(&id, &result).unwrap();
        } else {
            store.complete(&id, &result).unwrap();
        }
    }
    drop(store);
    if publication {
        let db = rusqlite::Connection::open(paths.ledger_file()).unwrap();
        db.execute_batch("INSERT INTO process_publication VALUES('attempt','published','{}','now','now'); INSERT INTO process_publication_outbox VALUES('attempt:started','attempt','started','{}','now',NULL)").unwrap();
        db.close().unwrap();
    }
    fs::read(paths.ledger_file()).unwrap()
}
fn owner(
    settings: Option<Value>,
    ledger: Option<Vec<u8>>,
    omitted: [u64; 2],
) -> ImmutableFixturePayloads {
    let mut bodies: [Option<Box<[u8]>>; 10] = std::array::from_fn(|i| {
        Some(
            if i == 7 {
                b"{}".to_vec()
            } else {
                b"[]".to_vec()
            }
            .into_boxed_slice(),
        )
    });
    bodies[3] = settings.map(|v| serde_json::to_vec(&v).unwrap().into_boxed_slice());
    bodies[6] = ledger.map(Vec::into_boxed_slice);
    let stores:Vec<_>=StoreId::ALL.iter().zip(bodies.iter()).map(|(id,b)|{
        let count=match id {StoreId::AgentRunSettings=>omitted[0],StoreId::Ledger=>omitted[1],_=>0};
        let payload=match b {Some(b)=>json!({"state":"present","bytes":b.len(),"sha256":format!("{:x}",Sha256::digest(b)),"schema":if *id==StoreId::Ledger {3} else {0}}),None=>json!({"state":"absent"})};
        json!({"id":id,"projection":{"kind":match id {StoreId::AgentRunSettings=>"agent-env-excluded",StoreId::Ledger=>"typed-ledger-env-excluded",_=>"private-metadata"},"omitted_values":count,"requires_reconfiguration":count>0},"payload":payload})
    }).collect();
    let manifest=serde_json::to_vec(&json!({"format_version":1,"source":"legacy-import","producer":{"artifact":"fixture","protocol_revision":"v1","storage_schema":3},"snapshot":{"id":"fixture","server_epoch":"fixture","ledger_cursor":0},"stores":stores})).unwrap();
    let mut decoder = ArchiveDecoder::new(ManifestLimits::default()).unwrap();
    let mut header = b"AWBKP001".to_vec();
    header.extend((manifest.len() as u64).to_le_bytes());
    header.extend(manifest);
    decoder.push(&header, false, |_, _| Ok(())).unwrap();
    for (i, b) in bodies.iter().enumerate() {
        if let Some(b) = b {
            let mut header = vec![i as u8];
            header.extend((b.len() as u64).to_le_bytes());
            decoder.push(&header, false, |_, _| Ok(())).unwrap();
            for chunk in b.chunks(64 * 1024) {
                decoder.push(chunk, false, |_, _| Ok(())).unwrap();
            }
        }
    }
    ImmutableFixturePayloads::bind(decoder.finish().unwrap(), bodies, 16 * 1024 * 1024).unwrap()
}
fn inspect(owner: &ImmutableFixturePayloads) -> Result<(), FixtureFailure> {
    let before: Vec<_> = StoreId::ALL
        .iter()
        .map(|id| owner.payload(*id).map(|b| Sha256::digest(b).to_vec()))
        .collect();
    let result = owner.inspect_declared_env_exclusion().map(|r| {
        assert_eq!(r.archive_digest(), owner.structural().digest());
        assert!(!format!("{r:?}").contains("private"));
    });
    let after: Vec<_> = StoreId::ALL
        .iter()
        .map(|id| owner.payload(*id).map(|b| Sha256::digest(b).to_vec()))
        .collect();
    assert_eq!(before, after);
    result
}
#[test]
fn raw_global_profile_and_blank_key_env_values_cannot_match_exclusion_declaration() {
    for overrides in [
        json!({"globalEnv":{"PRIVATE_KEY":"private"}}),
        json!({"globalEnv":{"":""}}),
        json!({"profiles":[{"id":"unused","agentType":"codex","enabled":false,"env":{"PRIVATE_KEY":"private"}}]}),
    ] {
        let o = owner(
            Some(json!([{"workingDirectory":"worktree","commandOverrides":overrides}])),
            Some(image(None, false)),
            [0, 0],
        );
        o.inspect_json_stores().unwrap();
        assert_eq!(inspect(&o), Err(FixtureFailure::InvalidProjection));
    }
}
#[test]
fn saved_settings_results_are_checked_without_rewriting_applied_replay() {
    for overrides in [
        json!({"globalEnv":{"PRIVATE_KEY":"private"}}),
        json!({"globalEnv":{"":""}}),
        json!({"profiles":[{"id":"unused","agentType":"codex","enabled":false,"env":{"PRIVATE_KEY":"private"}}]}),
    ] {
        let output = json!({"workingDirectory":"worktree","commandOverrides":overrides});
        let o = owner(
            Some(json!([])),
            Some(image(
                Some((OperationId::AgentRunSettingsSave, output, false)),
                false,
            )),
            [0, 0],
        );
        let r = o.inspect_ledger().unwrap();
        assert_eq!(r.typed_result_rows(), 1);
        assert_eq!(r.unvalidated_result_rows(), 1);
        assert_eq!(r.known_environment_entries(), 1);
        assert_eq!(inspect(&o), Err(FixtureFailure::InvalidProjection));
    }
}
#[test]
fn ignored_members_unknown_contracts_and_opaque_fault_publication_are_not_env_proof() {
    let o = owner(
        Some(json!([{"workingDirectory":"worktree","privateUnknown":1}])),
        Some(image(None, false)),
        [0, 0],
    );
    assert_eq!(inspect(&o), Err(FixtureFailure::UnsupportedSchema));
    let fault =
        workbench_protocol::WorkbenchFault::internal(RequestId::new("request").unwrap(), "private")
            .with_details(json!({"opaque":"private"}));
    let o = owner(
        Some(json!([])),
        Some(image(
            Some((
                OperationId::ProjectCreate,
                serde_json::to_value(fault).unwrap(),
                true,
            )),
            false,
        )),
        [0, 0],
    );
    assert_eq!(inspect(&o), Err(FixtureFailure::UnsupportedSchema));
    let o = owner(Some(json!([])), Some(image(None, true)), [0, 0]);
    o.inspect_ledger().unwrap();
    assert_eq!(inspect(&o), Err(FixtureFailure::UnsupportedSchema));
}
#[test]
fn absent_store_omissions_are_rejected_while_empty_known_env_is_only_fixture_evidence() {
    for omitted in [[1, 0], [0, 1]] {
        assert_eq!(
            inspect(&owner(None, None, omitted)),
            Err(FixtureFailure::InvalidProjection)
        );
    }
    inspect(&owner(None, None, [0, 0])).unwrap();
    let o = owner(
        Some(json!([{"workingDirectory":"worktree"}])),
        Some(image(None, false)),
        [2, 0],
    );
    let r = o.inspect_declared_env_exclusion().unwrap();
    assert_eq!(
        r.declared_omitted_values(StoreId::AgentRunSettings),
        Some(2)
    );
    inspect(&o).unwrap(); // This declaration is not source-omission/provenance verification.
}

#[test]
fn unsupported_and_ignored_result_shapes_are_preserved_while_known_empty_results_stay_unvalidated()
{
    let base = json!({"id":"deleted-project","name":"Private","workingDirectory":"removed-worktree","description":null});
    let mut output = base.clone();
    output["privateFutureField"] = json!(1);
    let o = owner(
        Some(json!([])),
        Some(image(
            Some((OperationId::ProjectCreate, output, false)),
            false,
        )),
        [0, 0],
    );
    assert_eq!(inspect(&o), Err(FixtureFailure::UnsupportedSchema));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("closed.sqlite");
    fs::write(
        &path,
        image(
            Some((OperationId::ProjectCreate, base.clone(), false)),
            false,
        ),
    )
    .unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "UPDATE operation_ledger SET operation='future.operation'",
        [],
    )
    .unwrap();
    db.close().unwrap();
    let o = owner(Some(json!([])), Some(fs::read(&path).unwrap()), [0, 0]);
    assert_eq!(o.inspect_ledger().unwrap().unsupported_contract_rows(), 1);
    assert_eq!(inspect(&o), Err(FixtureFailure::UnsupportedSchema));
    let o = owner(
        Some(json!([])),
        Some(image(
            Some((OperationId::ProjectCreate, base, false)),
            false,
        )),
        [0, 0],
    );
    let r = o.inspect_ledger().unwrap();
    assert_eq!(r.unvalidated_result_rows(), 1);
    assert_eq!(r.known_environment_entries(), 0);
    inspect(&o).unwrap();
    let fault =
        workbench_protocol::WorkbenchFault::internal(RequestId::new("request").unwrap(), "private");
    let o = owner(
        Some(json!([])),
        Some(image(
            Some((
                OperationId::ProjectCreate,
                serde_json::to_value(fault).unwrap(),
                true,
            )),
            false,
        )),
        [0, 0],
    );
    inspect(&o).unwrap();
}
