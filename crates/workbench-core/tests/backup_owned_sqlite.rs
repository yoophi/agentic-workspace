//! Owned immutable image/report binding; setup writes only private fixtures.
use serde_json::json;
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
    ports::operation_ledger::OperationLedger,
};
fn db_image(version: u32) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path());
    fs::create_dir_all(paths.ledger_file().parent().unwrap()).unwrap();
    let db = SqliteOperationLedger::open(&paths).unwrap();
    db.migrate().unwrap();
    drop(db);
    if version != 3 {
        let db = rusqlite::Connection::open(paths.ledger_file()).unwrap();
        db.execute("DELETE FROM schema_version", []).unwrap();
        db.execute("INSERT INTO schema_version VALUES(?1,'fixture')", [version])
            .unwrap();
        if version == 2 {
            db.execute_batch(
                "DROP TABLE process_publication_outbox; DROP TABLE process_publication;",
            )
            .unwrap();
        }
        db.close().unwrap();
    }
    fs::read(paths.ledger_file()).unwrap()
}
fn archive(image: Vec<u8>, declared: u32) -> ImmutableFixturePayloads {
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
    bodies[6] = Some(image.into_boxed_slice());
    archive_bodies(bodies, declared)
}
fn archive_bodies(bodies: [Option<Box<[u8]>>; 10], declared: u32) -> ImmutableFixturePayloads {
    let manifest=serde_json::to_vec(&json!({"format_version":1,"source":if declared==3{"current-generation"}else{"legacy-import"},"producer":{"artifact":"fixture","protocol_revision":"v1","storage_schema":3},"snapshot":{"id":"fixture","server_epoch":"fixture","ledger_cursor":0},"stores":StoreId::ALL.iter().zip(bodies.iter()).map(|(id,body)|{let body=body.as_deref().unwrap();json!({"id":id,"projection":{"kind":match id{StoreId::AgentRunSettings=>"agent-env-excluded",StoreId::Ledger=>"typed-ledger-env-excluded",_=>"private-metadata"},"omitted_values":0,"requires_reconfiguration":false},"payload":{"state":"present","bytes":body.len(),"sha256":format!("{:x}",Sha256::digest(body)),"schema":if *id==StoreId::Ledger{declared}else{0}}})}).collect::<Vec<_>>() })).unwrap();
    let mut decoder = ArchiveDecoder::new(ManifestLimits::default()).unwrap();
    let mut header = b"AWBKP001".to_vec();
    header.extend((manifest.len() as u64).to_le_bytes());
    header.extend(manifest);
    decoder.push(&header, false, |_, _| Ok(())).unwrap();
    for (i, body) in bodies.iter().enumerate() {
        let body = body.as_deref().unwrap();
        let mut header = vec![i as u8];
        header.extend((body.len() as u64).to_le_bytes());
        decoder.push(&header, false, |_, _| Ok(())).unwrap();
        for chunk in body.chunks(64 * 1024) {
            decoder.push(chunk, false, |_, _| Ok(())).unwrap();
        }
    }
    ImmutableFixturePayloads::bind(decoder.finish().unwrap(), bodies, 16 * 1024 * 1024).unwrap()
}
#[test]
fn owned_v2_v3_wal_images_are_inspected_read_only_and_report_is_bound_to_owner() {
    for version in [2, 3] {
        let image = db_image(version);
        assert_eq!(&image[18..20], &[2, 2]);
        let original_hash = Sha256::digest(&image);
        let owner = archive(image, version);
        let digest = owner.structural().digest();
        for _ in 0..2 {
            let report = owner.inspect_ledger().unwrap();
            assert_eq!(report.schema_version(), version);
            assert_eq!(report.operation_rows(), 0);
            assert_eq!(report.archive_digest(), digest);
        }
        assert_eq!(
            Sha256::digest(owner.payload(StoreId::Ledger).unwrap()),
            original_hash
        );
        assert_eq!(&owner.payload(StoreId::Ledger).unwrap()[18..20], &[2, 2]);
    }
}
#[test]
fn corrupt_newer_skew_and_invalid_journal_header_do_not_mutate_owned_bytes() {
    for (image, declared, expected) in [
        (
            b"PRIVATE SENTINEL".to_vec(),
            3,
            FixtureFailure::InvalidDatabase,
        ),
        (db_image(4), 3, FixtureFailure::UnsupportedSchema),
        (db_image(2), 3, FixtureFailure::SchemaMismatch),
    ] {
        let original = Sha256::digest(&image);
        let owner = archive(image, declared);
        let err = owner.inspect_ledger().unwrap_err();
        assert_eq!(err, expected);
        assert!(!format!("{err:?}").contains("SENTINEL"));
        assert_eq!(
            Sha256::digest(owner.payload(StoreId::Ledger).unwrap()),
            original
        );
    }
    let mut image = db_image(3);
    image[18] = 9;
    let owner = archive(image, 3);
    assert_eq!(
        owner.inspect_ledger().unwrap_err(),
        FixtureFailure::InvalidDatabase
    );
}

#[test]
fn same_owner_cross_store_run_audit_preserves_explicit_non_admission_dispositions() {
    use workbench_core::domain::agent_orchestration::OrchestrationSession;
    let mut sessions = Vec::new();
    for (workspace, run) in [
        ("w1", "matched"),
        ("w2", "adopted"),
        ("w3", "unscoped"),
        ("w4", "prelaunch"),
    ] {
        let mut session = OrchestrationSession::new(workspace, "fixture", "bench", "now");
        session.nodes[0].current_run_id = Some(run.into());
        sessions.push(session);
    }
    let acp=serde_json::to_vec(&json!([
        {"runId":"matched","workspaceId":"w1","sessionId":"s1","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"},
        {"runId":"adopted","workspaceId":"old-workspace","sessionId":"s2","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"},
        {"runId":"unscoped","workspaceId":null,"sessionId":"s3","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"}
    ])).unwrap();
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
    bodies[4] = Some(acp.into_boxed_slice());
    bodies[5] = Some(serde_json::to_vec(&sessions).unwrap().into_boxed_slice());
    bodies[6] = Some(db_image(3).into_boxed_slice());
    let owner = archive_bodies(bodies, 3);
    let report = owner.inspect_json_stores().unwrap();
    assert_eq!(report.archive_digest(), owner.structural().digest());
    assert_eq!(report.store(StoreId::AcpSessions).unwrap().records(), 3);
    assert_eq!(
        report
            .store(StoreId::OrchestrationSessions)
            .unwrap()
            .records(),
        4
    );
    assert!(report.store(StoreId::Ledger).is_none());
    let audit = report.run_references();
    assert_eq!(
        (
            audit.matched_workspace(),
            audit.different_workspace(),
            audit.unscoped(),
            audit.missing_record()
        ),
        (1, 1, 1, 1)
    );
    assert!(!format!("{report:?}").contains("old-workspace"));
    assert!(!format!("{report:?}").contains("private"));
    owner.inspect_ledger().unwrap();
}
#[test]
fn hash_valid_but_invalid_json_cannot_issue_an_owned_json_report() {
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
    bodies[4] = Some(b"PRIVATE INVALID JSON".to_vec().into_boxed_slice());
    bodies[6] = Some(db_image(3).into_boxed_slice());
    let owner = archive_bodies(bodies, 3);
    assert_eq!(
        owner.inspect_json_stores().unwrap_err(),
        FixtureFailure::InvalidJson
    );
}

#[test]
fn cross_store_lifecycle_distinguishes_prelaunch_active_and_retained_absence() {
    use workbench_core::domain::agent_orchestration::{ExecutionStatus, OrchestrationSession};
    use workbench_core::infrastructure::backup::schema_verifier::RunReferenceLifecycle;
    let mut sessions = Vec::new();
    for (workspace, run, state) in [
        ("launch", "planned", ExecutionStatus::Starting),
        ("live", "live-run", ExecutionStatus::Active),
        ("history", "old-run", ExecutionStatus::Stopped),
    ] {
        let mut session = OrchestrationSession::new(workspace, "fixture", "bench", "now");
        session.nodes[0].current_run_id = Some(run.into());
        session.nodes[0].execution_status = state;
        sessions.push(session);
    }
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
    bodies[5] = Some(serde_json::to_vec(&sessions).unwrap().into_boxed_slice());
    bodies[6] = Some(db_image(3).into_boxed_slice());
    let owner = archive_bodies(bodies, 3);
    let report = owner.inspect_json_stores().unwrap();
    let audit = report.run_references();
    assert_eq!(audit.missing_record(), 3);
    for lifecycle in [
        RunReferenceLifecycle::Starting,
        RunReferenceLifecycle::Active,
        RunReferenceLifecycle::Retained,
    ] {
        assert_eq!(audit.lifecycle_references(lifecycle), 1);
        assert_eq!(audit.missing_for_lifecycle(lifecycle), 1);
    }
    // Presence is metadata evidence, never proof of live/dead processes or idle readiness.
    assert_eq!(report.archive_digest(), owner.structural().digest());
}

#[path = "common/backup_graph.rs"]
mod fixture_setup;
fn json_owner(sessions: serde_json::Value, acp: serde_json::Value) -> ImmutableFixturePayloads {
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
    bodies[4] = Some(serde_json::to_vec(&acp).unwrap().into_boxed_slice());
    bodies[5] = Some(serde_json::to_vec(&sessions).unwrap().into_boxed_slice());
    bodies[6] = Some(db_image(3).into_boxed_slice());
    archive_bodies(bodies, 3)
}
#[tokio::test]
async fn pending_stale_and_legacy_delivery_metadata_are_preserved_for_resolution() {
    let mut graph = fixture_setup::command_fixture(false).await;
    graph[0]["commands"][0]["status"] = json!("pending");
    let owner = json_owner(graph.clone(), json!([]));
    let report = owner.inspect_json_stores().unwrap();
    assert_eq!(report.run_references().pending_commands(), 1);
    assert_eq!(report.run_references().stale_pending_commands(), 0);
    assert_eq!(report.run_references().pending_notifications(), 1);
    graph[0]["nodes"][1]["currentRunId"] = json!("replacement-run");
    graph[0]["coordinatorNotifications"][0]["status"] = json!("accepted");
    let owner = json_owner(graph.clone(), json!([]));
    let report = owner.inspect_json_stores().unwrap();
    let audit = report.run_references();
    assert_eq!(audit.pending_commands(), 1);
    assert_eq!(audit.stale_pending_commands(), 1);
    assert_eq!(audit.pending_notifications(), 0);
    assert_eq!(audit.legacy_accepted_notifications(), 1);
    assert_eq!(
        owner.payload(StoreId::OrchestrationSessions).unwrap(),
        serde_json::to_vec(&graph).unwrap()
    );
    graph[0]["commands"][0]["status"] = json!("accepted");
    graph[0]["coordinatorNotifications"][0]["status"] = json!("delivered");
    let owner = json_owner(graph, json!([]));
    let report = owner.inspect_json_stores().unwrap();
    assert_eq!(report.run_references().pending_commands(), 0);
    assert_eq!(report.run_references().legacy_accepted_notifications(), 0);
}
#[test]
fn handoff_and_reconnect_keep_old_scope_records_as_evidence_without_liveness_claims() {
    use workbench_core::infrastructure::backup::schema_verifier::RunReferenceLifecycle;
    let graph = fixture_setup::graph_fixture(Some("handoff"));
    let workspace = graph[0]["id"].as_str().unwrap();
    let acp = json!([
        {"runId":"main-run","workspaceId":workspace,"sessionId":"old-session","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"},
        {"runId":"next-main-run","workspaceId":workspace,"sessionId":"new-session","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"},
        {"runId":"child-run","workspaceId":"previous-workspace","sessionId":"adopted-session","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"}
    ]);
    let owner = json_owner(graph, acp);
    for _ in 0..2 {
        let report = owner.inspect_json_stores().unwrap();
        let audit = report.run_references();
        assert_eq!(audit.matched_workspace(), 2);
        assert_eq!(audit.different_workspace(), 1);
        assert_eq!(audit.missing_record(), 0);
        assert_eq!(audit.lifecycle_references(RunReferenceLifecycle::Active), 2);
        assert_eq!(
            audit.lifecycle_references(RunReferenceLifecycle::Retained),
            1
        );
        assert_eq!(audit.pending_notifications(), 1);
    }
}

#[test]
fn owned_reassignment_report_binds_current_and_historical_run_evidence() {
    let (_, after) = fixture_setup::reassignment_fixture();
    let owner = json_owner(after.clone(), json!([]));
    let report = owner.inspect_json_stores().unwrap();
    assert_eq!(report.run_references().missing_record(), 2);
    assert_eq!(
        owner.payload(StoreId::OrchestrationSessions).unwrap(),
        serde_json::to_vec(&after).unwrap()
    );
    assert_eq!(report.archive_digest(), owner.structural().digest());
}
