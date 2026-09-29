//! Decidable fixture policy versus unresolved runtime/production admission.
#[allow(dead_code)]
#[path = "common/backup_graph.rs"]
mod graph;
#[path = "common/backup_admission_owner.rs"]
mod owned;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use workbench_core::{
    domain::{
        agent_run_settings::{APP_COMMAND_OVERRIDE_SETTINGS_KEY, BUILT_IN_AGENT_TYPES},
        backup::StoreId,
    },
    infrastructure::backup::{
        fixture_payloads::ImmutableFixturePayloads, schema_verifier::FixtureFailure,
        BoundAdmissionFixtureReport, FixturePolicyDecision as D, FixtureRequirementKind as K,
        ProductionPrerequisite,
    },
};

fn check(owner: &ImmutableFixturePayloads) -> BoundAdmissionFixtureReport<'_> {
    let before: Vec<_> = StoreId::ALL
        .iter()
        .map(|id| owner.payload(*id).map(Sha256::digest))
        .collect();
    let report = owner.assess_admission_requirements().unwrap();
    assert_eq!(report.archive_digest(), owner.structural().digest());
    assert_eq!(
        report.production_prerequisites(),
        ProductionPrerequisite::ALL
    );
    assert_eq!(
        before,
        StoreId::ALL
            .iter()
            .map(|id| owner.payload(*id).map(Sha256::digest))
            .collect::<Vec<_>>()
    );
    assert!(!format!("{report:?}").contains("private"));
    report
}
fn count(r: &BoundAdmissionFixtureReport<'_>, kind: K) -> u64 {
    r.requirements()
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| r.observations)
        .sum()
}
fn settings(value: Value) -> ImmutableFixturePayloads {
    owned::owner(Some(value), None, [0, 0], &[], 3)
}

#[test]
fn original_legacy_defaults_are_compatible_but_absent_ledger_is_explicit_migration() {
    let o = settings(
        json!([{"workingDirectory":APP_COMMAND_OVERRIDE_SETTINGS_KEY,"commandOverrides":{"agentCommands":{"codex":"private legacy command"}}},{"workingDirectory":"worktree","agentId":"codex"}]),
    );
    let r = check(&o);
    assert_eq!(count(&r, K::SelectedAgentResolution), 1);
    assert_eq!(count(&r, K::MissingSelectedProfile), 0);
    assert_eq!(count(&r, K::SettingsNormalizationDecision), 0);
    // Ledger absence is declared legacy compatibility, not a v3 success.
    assert_eq!(r.independent_policy_decision(), D::CompatibilityRequired);
    assert_eq!(
        r.requirements()
            .iter()
            .filter(|r| r.decision != D::Compatible)
            .map(|r| (r.store, r.kind))
            .collect::<Vec<_>>(),
        vec![(StoreId::Ledger, K::LegacyAbsentStore)]
    );
}

#[test]
fn original_save_invariant_and_blank_directory_are_rejected_without_auto_repair() {
    let disabled: Vec<_> = BUILT_IN_AGENT_TYPES
        .iter()
        .map(|id| json!({"id":id,"agentType":id,"builtIn":true,"enabled":false}))
        .collect();
    let o = settings(
        json!([{"workingDirectory":APP_COMMAND_OVERRIDE_SETTINGS_KEY,"commandOverrides":{"profiles":disabled}}]),
    );
    let r = check(&o);
    assert_eq!(r.independent_policy_decision(), D::Rejected);
    assert_eq!(count(&r, K::SettingsInvariantRepair), 1);
    let o = settings(json!([{"workingDirectory":" "}]));
    assert!(matches!(
        o.assess_admission_requirements(),
        Err(FixtureFailure::InvalidReferences)
    ));
}

#[test]
fn missing_disabled_duplicate_and_normalized_profile_choices_need_explicit_compatibility() {
    let custom = json!({"id":"custom","agentType":"codex","enabled":true,"builtIn":false});
    for (profiles, selected, expected) in [
        (json!([]), "deleted", K::MissingSelectedProfile),
        (
            json!([{"id":"custom","agentType":"codex","enabled":false}]),
            "custom",
            K::DisabledSelectedProfile,
        ),
        (
            json!([custom.clone(), custom.clone()]),
            "custom",
            K::AmbiguousSelectedProfile,
        ),
        (
            json!([custom]),
            " custom ",
            K::SettingsNormalizationDecision,
        ),
    ] {
        let o = settings(
            json!([{"workingDirectory":APP_COMMAND_OVERRIDE_SETTINGS_KEY,"commandOverrides":{"profiles":profiles}},{"workingDirectory":"worktree","agentId":selected}]),
        );
        let r = check(&o);
        assert!(count(&r, expected) > 0);
        assert_eq!(r.independent_policy_decision(), D::CompatibilityRequired);
        assert!(r
            .requirements()
            .iter()
            .any(|r| r.kind == expected && r.decision == D::CompatibilityRequired));
        // Neither default-agent replacement nor catalog probing is performed.
        assert_eq!(count(&r, K::SelectedAgentResolution), 1);
    }
}

#[test]
fn ignored_legacy_fields_block_selected_compatibility_and_env_mismatch_is_rejected() {
    let o = settings(json!([{"workingDirectory":"worktree","privateFutureField":{"nested":1}}]));
    let r = check(&o);
    assert_eq!(count(&r, K::IgnoredMemberCompatibility), 1);
    assert_eq!(r.independent_policy_decision(), D::CompatibilityRequired);
    let o =
        settings(json!([{"workingDirectory":"worktree","commandOverrides":{"globalEnv":{"":""}}}]));
    let r = check(&o);
    assert_eq!(count(&r, K::DeclaredEnvMismatch), 1);
    assert_eq!(r.independent_policy_decision(), D::Rejected);
    // Original reader shape rejection precedes any successful policy report.
    let o = settings(json!([{"workingDirectory":"worktree","sessionMode":"future"}]));
    assert!(matches!(
        o.assess_admission_requirements(),
        Err(FixtureFailure::InvalidJson)
    ));
}

#[test]
fn retained_missing_history_is_permitted_but_active_and_starting_need_runtime_resolution() {
    for status in ["active", "starting", "stopped"] {
        let mut f = graph::graph_fixture(None);
        for node in f[0]["nodes"].as_array_mut().unwrap() {
            node["executionStatus"] = json!(status);
        }
        if status == "stopped" {
            for g in f[0]["generations"].as_array_mut().unwrap() {
                g["status"] = json!("superseded");
            }
            f[0]["activeCoordinatorGenerationId"] = Value::Null;
        }
        let o = owned::owner(
            Some(json!([])),
            None,
            [0, 0],
            &[(StoreId::OrchestrationSessions, f)],
            3,
        );
        let r = check(&o);
        let runs = o.inspect_json_stores().unwrap();
        assert!(runs.run_references().missing_record() > 0);
        if status == "stopped" {
            assert!(r.retained_run_references() > 0);
            assert_eq!(count(&r, K::ActiveRunResolution), 0);
            assert_eq!(count(&r, K::StartingRunResolution), 0);
        } else {
            assert!(
                count(
                    &r,
                    if status == "starting" {
                        K::StartingRunResolution
                    } else {
                        K::ActiveRunResolution
                    }
                ) > 0
            );
        }
        assert!(r
            .production_prerequisites()
            .contains(&ProductionPrerequisite::MacosProcessQuiescence));
    }
}

#[test]
fn historical_sqlite_versions_are_compatible_images_with_explicit_migration_not_rewrite() {
    use workbench_core::infrastructure::sqlite_ledger::historical_fixture_ddl;
    for version in [1, 2, 3] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.sqlite");
        let db = rusqlite::Connection::open(&path).unwrap();
        for ddl in historical_fixture_ddl(version).unwrap() {
            db.execute_batch(ddl).unwrap();
        }
        db.execute("INSERT INTO schema_version VALUES(?1,'fixture')", [version])
            .unwrap();
        db.close().unwrap();
        let o = owned::owner(
            Some(json!([])),
            Some(std::fs::read(path).unwrap()),
            [0, 0],
            &[],
            version,
        );
        let r = check(&o);
        assert_eq!(count(&r, K::LegacyLedgerMigration), u64::from(version < 3));
        assert_eq!(
            r.independent_policy_decision(),
            if version < 3 {
                D::CompatibilityRequired
            } else {
                D::Compatible
            }
        );
    }
}

#[test]
fn original_native_normalization_is_compatibility_not_silent_geometry_rewrite() {
    for (id, value) in [
        (StoreId::Appearance, json!({"fontSizeStep":12})),
        (
            StoreId::SessionWindows,
            json!([{"workingDirectory":"worktree","x":-9000,"y":0,"width":0,"height":600}]),
        ),
        (
            StoreId::WorkspaceLayouts,
            json!([{"workingDirectory":"worktree","outerPanelWidthPx":0,"panelWidthsPx":{" ":200}}]),
        ),
    ] {
        let o = owned::owner(Some(json!([])), None, [0, 0], &[(id, value)], 3);
        let r = check(&o);
        assert_eq!(count(&r, K::NativeReaderNormalizationCompatibility), 1);
        assert!(r.requirements().iter().any(|r| r.store == id
            && r.kind == K::NativeReaderNormalizationCompatibility
            && r.decision == D::CompatibilityRequired));
    }
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[(
            StoreId::SessionWindows,
            json!([{"workingDirectory":"worktree","x":-9000,"y":0,"width":800,"height":600}]),
        )],
        3,
    );
    let r = check(&o);
    assert_eq!(count(&r, K::NativeReaderNormalizationCompatibility), 0);
    assert_eq!(count(&r, K::NativeReaderAndDisplayPolicy), 2); // appearance and window
}

#[tokio::test]
async fn pending_stale_and_legacy_accepted_require_reconciliation_without_retry_or_erase() {
    let mut f = graph::command_fixture(false).await;
    f[0]["commands"][0]["status"] = json!("pending");
    f[0]["nodes"][1]["currentRunId"] = json!("replacement-run");
    f[0]["coordinatorNotifications"][0]["status"] = json!("accepted");
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[(StoreId::OrchestrationSessions, f.clone())],
        3,
    );
    let r = check(&o);
    assert_eq!(r.lifecycle_disposition(), workbench_core::infrastructure::backup::LifecycleFixtureDisposition::DeliveryReconciliationRequired);
    assert!(r
        .requirements()
        .iter()
        .any(|r| r.kind == K::PendingCommandReconciliation && r.requires_external_proof()));
    assert_eq!(count(&r, K::PendingCommandReconciliation), 1);
    assert_eq!(count(&r, K::StaleCommandReconciliation), 1);
    assert_eq!(count(&r, K::LegacyAcceptedNotificationReconciliation), 1);
    assert_eq!(
        o.payload(StoreId::OrchestrationSessions).unwrap(),
        serde_json::to_vec(&f).unwrap()
    );
    f[0]["commands"][0]["status"] = json!("accepted");
    f[0]["coordinatorNotifications"][0]["status"] = json!("delivered");
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[(StoreId::OrchestrationSessions, f)],
        3,
    );
    let r = check(&o);
    assert_eq!(count(&r, K::PendingCommandReconciliation), 0);
    assert_eq!(count(&r, K::LegacyAcceptedNotificationReconciliation), 0);
}

#[test]
fn matching_acp_records_do_not_resolve_active_runtime_proof_or_historical_adoption() {
    let f = graph::graph_fixture(Some("handoff"));
    let workspace = f[0]["id"].as_str().unwrap();
    let acp = json!([
        {"runId":"main-run","workspaceId":workspace,"sessionId":"old","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"},
        {"runId":"next-main-run","workspaceId":workspace,"sessionId":"new","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"},
        {"runId":"child-run","workspaceId":"previous-workspace","sessionId":"child","agentId":"codex","task":"private","createdAt":"now","updatedAt":"now"}
    ]);
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[
            (StoreId::OrchestrationSessions, f),
            (StoreId::AcpSessions, acp),
        ],
        3,
    );
    let r = check(&o);
    assert_eq!(r.lifecycle_disposition(), workbench_core::infrastructure::backup::LifecycleFixtureDisposition::DeliveryReconciliationRequired); // pending handoff notification
    assert!(r
        .requirements()
        .iter()
        .any(|r| r.kind == K::ActiveRunResolution && r.requires_external_proof()));
    assert_eq!(count(&r, K::ActiveRunResolution), 2);
    assert_eq!(r.retained_run_references(), 1);
    assert_eq!(count(&r, K::RunAssociationCompatibility), 1);
    assert!(r
        .production_prerequisites()
        .contains(&ProductionPrerequisite::MacosProcessQuiescence));
}

#[test]
fn pure_historical_lifecycle_is_compatible_while_starting_and_active_require_runtime_proof() {
    use workbench_core::{
        domain::agent_orchestration::{ExecutionStatus, OrchestrationSession},
        infrastructure::backup::LifecycleFixtureDisposition as L,
    };
    for (state, expected) in [
        (ExecutionStatus::Stopped, L::RetainedHistoryCompatible),
        (ExecutionStatus::Starting, L::RuntimeProofRequired),
        (ExecutionStatus::Active, L::RuntimeProofRequired),
    ] {
        let mut session = OrchestrationSession::new("workspace", "fixture", "bench", "now");
        session.nodes[0].current_run_id = Some("private historical run".into());
        session.nodes[0].execution_status = state;
        let o = owned::owner(
            Some(json!([])),
            None,
            [0, 0],
            &[(
                StoreId::OrchestrationSessions,
                serde_json::to_value(vec![session]).unwrap(),
            )],
            3,
        );
        assert_eq!(check(&o).lifecycle_disposition(), expected);
    }
    let o = settings(json!([]));
    assert_eq!(check(&o).lifecycle_disposition(), L::NoReferencedRuns);
}

#[test]
fn appearance_value_canonical_comparison_matches_original_read_time_rewrite() {
    for (value, changed) in [
        (json!({}), true),
        (json!({"fontSizeStep":0}), false),
        (json!({"fontSizeStep":-2}), false),
        (json!({"fontSizeStep":2}), false),
        (json!({"fontSizeStep":12}), true),
        (
            json!({"fontSizeStep":0,"privateLegacyMember":{"nested":1}}),
            true,
        ),
    ] {
        let o = owned::owner(
            Some(json!([])),
            None,
            [0, 0],
            &[(StoreId::Appearance, value.clone())],
            3,
        );
        let before = o.payload(StoreId::Appearance).unwrap().to_vec();
        let r = check(&o);
        assert_eq!(
            count(&r, K::NativeReaderNormalizationCompatibility),
            u64::from(changed),
            "canonical case {changed}"
        );
        if changed {
            assert!(r
                .requirements()
                .iter()
                .any(|r| r.store == StoreId::Appearance
                    && r.kind == K::NativeReaderNormalizationCompatibility
                    && r.decision == D::CompatibilityRequired));
        }
        assert_eq!(o.payload(StoreId::Appearance).unwrap(), before);
        assert_eq!(serde_json::from_slice::<Value>(&before).unwrap(), value);
    }
}

#[tokio::test]
async fn legacy_orchestration_reader_changes_are_static_compatibility_without_delivery() {
    use workbench_core::{
        domain::agent_orchestration::{
            CoordinatorNotificationStatus, ORCHESTRATION_SCHEMA_VERSION,
        },
        infrastructure::fs::orchestration_store::JsonOrchestrationRepository,
        ports::orchestration_repository::OrchestrationRepository,
    };
    for version in [0, 1, ORCHESTRATION_SCHEMA_VERSION] {
        for accepted in [false, true] {
            let mut f = graph::command_fixture(false).await;
            f[0]["schemaVersion"] = json!(version);
            f[0]["coordinatorNotifications"][0]["status"] =
                json!(if accepted { "accepted" } else { "delivered" });
            let bytes = serde_json::to_vec(&f).unwrap();
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("private-orchestration.json");
            std::fs::write(&path, &bytes).unwrap();
            let original = JsonOrchestrationRepository::from_path(path.clone())
                .snapshot()
                .unwrap();
            assert_eq!(original[0].schema_version, ORCHESTRATION_SCHEMA_VERSION);
            let notification = &original[0].coordinator_notifications[0];
            assert_eq!(
                notification.status,
                if accepted {
                    CoordinatorNotificationStatus::Pending
                } else {
                    CoordinatorNotificationStatus::Delivered
                }
            );
            if accepted {
                assert!(notification.failure.as_ref().unwrap().retryable);
            }
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            let o = owned::owner(
                Some(json!([])),
                None,
                [0, 0],
                &[(StoreId::OrchestrationSessions, f)],
                3,
            );
            let r = check(&o);
            assert_eq!(
                count(&r, K::OrchestrationReaderNormalizationCompatibility),
                u64::from(version != ORCHESTRATION_SCHEMA_VERSION) + u64::from(accepted)
            );
            if accepted {
                assert!(r
                    .requirements()
                    .iter()
                    .any(|r| r.kind == K::LegacyAcceptedNotificationReconciliation
                        && r.decision == D::CompatibilityRequired
                        && r.requires_external_proof()));
            }
            assert_eq!(o.payload(StoreId::OrchestrationSessions).unwrap(), bytes);
        }
    }
}

#[test]
fn unknown_replay_is_rejected_by_static_policy_without_erasing_history() {
    let mut f = graph::graph_fixture(None);
    f[0]["idempotencyRecords"][0]["operation"] = json!("private.future.operation");
    let bytes = serde_json::to_vec(&f).unwrap();
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[(StoreId::OrchestrationSessions, f)],
        3,
    );
    let r = check(&o);
    assert!(r
        .requirements()
        .iter()
        .any(|r| r.kind == K::UnknownReplayCompatibility
            && r.decision == D::Rejected
            && !r.requires_external_proof()));
    assert_eq!(r.independent_policy_decision(), D::Rejected);
    assert_eq!(o.payload(StoreId::OrchestrationSessions).unwrap(), bytes);
}

fn original_collection<T: serde::de::DeserializeOwned + serde::Serialize>(value: &Value) -> Vec<T> {
    use workbench_core::infrastructure::json_collection_store::JsonCollectionStore;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private-original.json");
    let bytes = serde_json::to_vec(value).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let rows = JsonCollectionStore::<T>::new(path.clone(), "private fixture")
        .load()
        .unwrap();
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    rows
}
#[test]
fn original_collection_readers_preserve_history_instead_of_applying_create_normalization() {
    use workbench_core::{
        application::{goal_service, project_service, saved_prompt_service},
        domain::{
            goal::{GoalDraft, ThreadGoal},
            project::{Project, ProjectDraft},
            saved_prompt::{SavedPrompt, SavedPromptDraft},
        },
    };
    let project = json!([{"id":"project","name":"  ","workingDirectory":"removed-worktree","description":"  "}]);
    let rows = original_collection::<Project>(&project);
    assert_eq!(rows[0].name, "  ");
    assert!(project_service::normalize_draft(ProjectDraft {
        name: rows[0].name.clone(),
        working_directory: rows[0].working_directory.clone(),
        description: rows[0].description.clone()
    })
    .is_err());
    let prompt = json!([{"id":"prompt","label":"  ","prompt":"  "}]);
    let rows = original_collection::<SavedPrompt>(&prompt);
    assert!(saved_prompt_service::normalize_draft(SavedPromptDraft {
        label: rows[0].label.clone(),
        prompt: rows[0].prompt.clone()
    })
    .is_err());
    let goal = json!([{"workingDirectory":"removed-worktree","objective":"  ","status":"active","tokenBudget":0,"tokensUsed":999,"timeUsedSeconds":7,"createdAt":"legacy","updatedAt":"legacy"}]);
    let rows = original_collection::<ThreadGoal>(&goal);
    assert!(goal_service::normalize_draft(GoalDraft {
        working_directory: rows[0].working_directory.clone(),
        objective: rows[0].objective.clone(),
        token_budget: rows[0].token_budget
    })
    .is_err());
    assert_eq!(rows[0].token_budget, Some(0));
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[
            (StoreId::Projects, project),
            (StoreId::SavedPrompts, prompt),
            (StoreId::Goals, goal),
        ],
        3,
    );
    let r = check(&o);
    assert!(r
        .requirements()
        .iter()
        .filter(|r| matches!(
            r.store,
            StoreId::Projects | StoreId::SavedPrompts | StoreId::Goals
        ))
        .all(|r| r.decision == D::Compatible));
    for id in [StoreId::Projects, StoreId::SavedPrompts, StoreId::Goals] {
        assert_eq!(
            o.inspect_json_stores()
                .unwrap()
                .store(id)
                .unwrap()
                .records(),
            1
        );
    }
}
#[tokio::test]
async fn original_acp_reader_accepts_legacy_time_and_lossy_commands_without_launch_or_rewrite() {
    use acp_agent_core::{
        domain::acp_session::AcpSessionListQuery, ports::acp_session_store::AcpSessionStore,
    };
    use workbench_core::infrastructure::fs::acp_session_store::JsonAcpSessionStore;
    let value = json!([{"runId":"historical","sessionId":"old","agentId":"deleted-agent","agentCommand":"private 'unterminated","task":"private","createdAt":"old","updatedAt":"not-a-number"}]);
    let bytes = serde_json::to_vec(&value).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private-acp.json");
    std::fs::write(&path, &bytes).unwrap();
    let rows = JsonAcpSessionStore::new(path.clone())
        .list_sessions(AcpSessionListQuery::default())
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].updated_at, "not-a-number");
    assert_eq!(
        rows[0].agent_command.as_deref(),
        Some("private 'unterminated")
    );
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    let o = owned::owner(
        Some(json!([])),
        None,
        [0, 0],
        &[(StoreId::AcpSessions, value)],
        3,
    );
    let r = check(&o);
    assert!(!r
        .requirements()
        .iter()
        .any(|r| r.store == StoreId::AcpSessions));
    assert_eq!(o.payload(StoreId::AcpSessions).unwrap(), bytes);
}
fn ledger_image(fault: bool, publication: bool, mutation: Option<&str>) -> Vec<u8> {
    use workbench_core::{
        infrastructure::{data_paths::DataPaths, sqlite_ledger::SqliteOperationLedger},
        ports::operation_ledger::{LedgerKey, NewLedgerEntry, OperationLedger},
    };
    use workbench_protocol::{IdempotencyKey, OperationId, PrincipalKind, RequestId};
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path());
    std::fs::create_dir_all(paths.ledger_file().parent().unwrap()).unwrap();
    let store = SqliteOperationLedger::open(&paths).unwrap();
    store.migrate().unwrap();
    let execution = store
        .begin(NewLedgerEntry {
            key: LedgerKey {
                principal_kind: PrincipalKind::Owner,
                operation: OperationId::ProjectCreate,
                contract_revision: 1,
                idempotency_key: IdempotencyKey::new("preserved-key").unwrap(),
            },
            input_fingerprint: "private-fingerprint".into(),
            aggregate: "fixture".into(),
            reserved_resource_id: None,
            request_id: RequestId::new("request").unwrap(),
        })
        .unwrap();
    if fault {
        let result = workbench_protocol::WorkbenchFault::internal(
            RequestId::new("request").unwrap(),
            "private",
        )
        .with_details(json!({"private":"opaque"}));
        store
            .fail(&execution, &serde_json::to_value(result).unwrap())
            .unwrap();
    } else {
        store.complete(&execution,&json!({"id":"deleted-project","name":"private","workingDirectory":"removed-worktree"})).unwrap();
    }
    drop(store);
    let db = rusqlite::Connection::open(paths.ledger_file()).unwrap();
    if publication {
        db.execute_batch("INSERT INTO process_publication VALUES('attempt','published','{}','now','now'); INSERT INTO process_publication_outbox VALUES('attempt:started','attempt','started','{}','now',NULL)").unwrap();
    }
    if let Some(sql) = mutation {
        db.execute_batch(sql).unwrap();
    }
    db.close().unwrap();
    std::fs::read(paths.ledger_file()).unwrap()
}
#[test]
fn unknown_contract_and_projection_sensitive_opaque_surfaces_fail_closed_without_rewriting_keys_or_results(
) {
    for (fault, publication, mutation, kind, observations) in [
        (
            false,
            false,
            Some("UPDATE operation_ledger SET operation='private.future'"),
            K::LedgerContractCompatibility,
            1,
        ),
        (
            false,
            false,
            Some("UPDATE operation_ledger SET contract_revision=2"),
            K::LedgerContractCompatibility,
            1,
        ),
        (
            false,
            false,
            Some("UPDATE operation_ledger SET principal_kind='private.future'"),
            K::LedgerContractCompatibility,
            1,
        ),
        (
            false,
            false,
            Some("UPDATE operation_ledger SET operation='project.list'"),
            K::LedgerContractCompatibility,
            1,
        ),
        (true, false, None, K::OpaqueLedgerProjection, 1),
        (false, true, None, K::OpaqueLedgerProjection, 2),
    ] {
        let bytes = ledger_image(fault, publication, mutation);
        let before = Sha256::digest(&bytes);
        let o = owned::owner(Some(json!([])), Some(bytes), [0, 0], &[], 3);
        let r = check(&o);
        assert!(r.requirements().iter().any(|r| r.kind == kind
            && r.observations == observations
            && r.decision == D::Rejected
            && !r.requires_external_proof()));
        assert_eq!(r.independent_policy_decision(), D::Rejected);
        assert_eq!(o.inspect_ledger().unwrap().unvalidated_result_rows(), 1);
        assert_eq!(Sha256::digest(o.payload(StoreId::Ledger).unwrap()), before);
    }
    let o = owned::owner(
        Some(json!([])),
        Some(ledger_image(false, false, None)),
        [0, 0],
        &[],
        3,
    );
    let r = check(&o);
    assert_eq!(r.independent_policy_decision(), D::Compatible);
    assert!(r
        .requirements()
        .iter()
        .any(|r| r.kind == K::LedgerResultReplayAdmission && r.requires_external_proof()));
}
