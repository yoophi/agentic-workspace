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
