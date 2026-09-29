//! Read-only admission requirements, not a successful admission/capability.
//! Original permitted history/defaults are retained. Resolving these requirements
//! is deliberately separate from inspecting their immutable fixture evidence.
use super::{
    fixture_payloads::ImmutableFixturePayloads,
    schema_verifier::{FixtureFailure, RunReferenceLifecycle},
};
use crate::domain::backup::StoreId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureRequirementKind {
    LegacyAbsentStore,
    DeclaredEnvMismatch,
    LegacyLedgerMigration,
    IgnoredMemberCompatibility,
    UnknownReplayCompatibility,
    SettingsNormalizationDecision,
    SettingsInvariantRepair,
    ProfileIdentifierDecision,
    SelectedAgentResolution,
    LegacyDefaultSelection,
    MissingSelectedProfile,
    DisabledSelectedProfile,
    AmbiguousSelectedProfile,
    CatalogAgentTypeVerification,
    NativeReaderAndDisplayPolicy,
    NativeReaderNormalizationCompatibility,
    OrchestrationReaderNormalizationCompatibility,
    StartingRunResolution,
    ActiveRunResolution,
    RunAssociationCompatibility,
    PendingCommandReconciliation,
    StaleCommandReconciliation,
    PendingNotificationReconciliation,
    LegacyAcceptedNotificationReconciliation,
    LedgerContractCompatibility,
    LedgerResultReplayAdmission,
    OpaqueLedgerProjection,
}

/// Fixed unmet production boundary, including for an empty/clean fixture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProductionPrerequisite {
    TrustedCaptureProvenance,
    AllWriterFences,
    MacosProcessQuiescence,
    CredentialProjectionAndOmissionProof,
    ReconfigurationRequiredCas,
    VersionedRestoredResultReplay,
}
impl ProductionPrerequisite {
    pub const ALL: [Self; 6] = [
        Self::TrustedCaptureProvenance,
        Self::AllWriterFences,
        Self::MacosProcessQuiescence,
        Self::CredentialProjectionAndOmissionProof,
        Self::ReconfigurationRequiredCas,
        Self::VersionedRestoredResultReplay,
    ];
}

/// Selected independent fixture policy only. Compatible never means semantic,
/// restorable, idle or launch-ready. Rejected describes this policy, not a claim
/// that the original load reader cannot deserialize the bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FixturePolicyDecision {
    Compatible,
    CompatibilityRequired,
    Rejected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixtureAdmissionRequirement {
    pub store: StoreId,
    pub kind: FixtureRequirementKind,
    /// Count of observations, not unique defects, lost records, or affected runs.
    pub observations: u64,
    pub decision: FixturePolicyDecision,
}

impl FixtureAdmissionRequirement {
    /// Reader-compatible metadata still cannot satisfy these runtime policies.
    pub fn requires_external_proof(&self) -> bool {
        use FixtureRequirementKind::*;
        matches!(
            self.kind,
            SelectedAgentResolution
                | NativeReaderAndDisplayPolicy
                | StartingRunResolution
                | ActiveRunResolution
                | RunAssociationCompatibility
                | PendingCommandReconciliation
                | StaleCommandReconciliation
                | PendingNotificationReconciliation
                | LegacyAcceptedNotificationReconciliation
                | LedgerResultReplayAdmission
        )
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleFixtureDisposition {
    NoReferencedRuns,
    RetainedHistoryCompatible,
    RuntimeProofRequired,
    DeliveryReconciliationRequired,
}

#[derive(Debug)]
pub struct BoundAdmissionFixtureReport<'a> {
    owner: &'a ImmutableFixturePayloads,
    requirements: Vec<FixtureAdmissionRequirement>,
    retained_run_references: usize,
    lifecycle_disposition: LifecycleFixtureDisposition,
}
impl BoundAdmissionFixtureReport<'_> {
    pub fn lifecycle_disposition(&self) -> LifecycleFixtureDisposition {
        self.lifecycle_disposition
    }
    pub fn archive_digest(&self) -> [u8; 32] {
        self.owner.structural().digest()
    }
    pub fn independent_policy_decision(&self) -> FixturePolicyDecision {
        self.requirements
            .iter()
            .map(|r| r.decision)
            .max()
            .unwrap_or(FixturePolicyDecision::Compatible)
    }
    pub fn requirements(&self) -> &[FixtureAdmissionRequirement] {
        &self.requirements
    }
    pub fn production_prerequisites(&self) -> &[ProductionPrerequisite] {
        &ProductionPrerequisite::ALL
    }
    /// Retained history is permitted, including missing/historical ACP records.
    /// This count cannot prove a process dead or make an archive idle/restorable.
    pub fn retained_run_references(&self) -> usize {
        self.retained_run_references
    }
}

pub(super) fn assess(
    owner: &ImmutableFixturePayloads,
) -> Result<BoundAdmissionFixtureReport<'_>, FixtureFailure> {
    use FixtureRequirementKind::*;
    let json = owner.inspect_json_stores()?;
    let mut requirements = Vec::new();
    let mut add = |store, kind, observations: u64| {
        use FixturePolicyDecision::*;
        // Unknown replay contracts and projection-sensitive opaque Values fail closed
        // without rewriting state, keys, results, or unsupported historical bytes.
        // Original save invariants and a false declared exclusion are decidable
        // without runtime proof. No auto-repair/normalization/selection rewrite.
        let decision = match kind {
            SettingsInvariantRepair
            | DeclaredEnvMismatch
            | UnknownReplayCompatibility
            | LedgerContractCompatibility
            | OpaqueLedgerProjection => Rejected,
            IgnoredMemberCompatibility
            | SettingsNormalizationDecision
            | ProfileIdentifierDecision
            | MissingSelectedProfile
            | DisabledSelectedProfile
            | AmbiguousSelectedProfile
            | CatalogAgentTypeVerification
            | NativeReaderNormalizationCompatibility
            | OrchestrationReaderNormalizationCompatibility
            | LegacyAcceptedNotificationReconciliation => CompatibilityRequired,
            LegacyAbsentStore if store == StoreId::Ledger => CompatibilityRequired,
            LegacyLedgerMigration => CompatibilityRequired,
            // Matched/starting/missing/retained metadata and known profiles are
            // structurally reader-compatible. Their runtime prerequisites cannot
            // be fulfilled by this selected independent policy.
            _ => Compatible,
        };
        if observations != 0 {
            requirements.push(FixtureAdmissionRequirement {
                store,
                kind,
                observations,
                decision,
            });
        }
    };
    for id in StoreId::ALL {
        if owner.payload(id).is_none() {
            add(id, LegacyAbsentStore, 1);
        }
        if id == StoreId::Ledger {
            continue;
        }
        let row = json.store(id).ok_or(FixtureFailure::PayloadMismatch)?;
        add(
            id,
            IgnoredMemberCompatibility,
            row.ignored_member_values() as u64,
        );
        add(
            id,
            UnknownReplayCompatibility,
            row.unsupported_replay_records() as u64,
        );
        add(
            id,
            NativeReaderNormalizationCompatibility,
            row.native_reader_adjustments() as u64,
        );
        add(
            id,
            OrchestrationReaderNormalizationCompatibility,
            row.orchestration_reader_adjustments() as u64,
        );
        // Original appearance may canonically rewrite; windows require current
        // display geometry; layout save normalization/merge is not restore policy.
        // Do not execute these readers or discard legacy widths/positions here.
        if owner.payload(id).is_some()
            && matches!(
                id,
                StoreId::Appearance | StoreId::SessionWindows | StoreId::WorkspaceLayouts
            )
        {
            add(id, NativeReaderAndDisplayPolicy, row.records() as u64);
        }
    }
    for store in owner.structural().manifest().stores() {
        if matches!(store.id, StoreId::AgentRunSettings | StoreId::Ledger)
            && owner.payload(store.id).is_none()
            && store.projection.omitted_values() != 0
        {
            add(store.id, DeclaredEnvMismatch, 1);
        }
    }
    let s = json
        .store(StoreId::AgentRunSettings)
        .and_then(|r| r.settings_policy())
        .ok_or(FixtureFailure::PayloadMismatch)?;
    let id = StoreId::AgentRunSettings;
    add(id, DeclaredEnvMismatch, s.raw_environment_entries() as u64);
    add(
        id,
        SettingsNormalizationDecision,
        s.normalization_changed_rows() as u64,
    );
    add(
        id,
        SettingsInvariantRepair,
        s.normalization_rejected_rows() as u64,
    );
    add(
        id,
        ProfileIdentifierDecision,
        (s.duplicate_profile_ids() + s.blank_profile_ids()) as u64,
    );
    // Even known enabled profiles need actual command/provider availability and
    // omission/reconfiguration checks; explicit commands are not availability proof.
    add(id, SelectedAgentResolution, s.selected_rows() as u64);
    add(id, LegacyDefaultSelection, s.unselected_rows() as u64);
    add(
        id,
        MissingSelectedProfile,
        s.missing_selected_profiles() as u64,
    );
    add(
        id,
        DisabledSelectedProfile,
        s.disabled_selected_profiles() as u64,
    );
    add(
        id,
        AmbiguousSelectedProfile,
        s.ambiguous_selected_profiles() as u64,
    );
    add(
        id,
        CatalogAgentTypeVerification,
        s.unknown_agent_types() as u64,
    );
    let r = json.run_references();
    let id = StoreId::OrchestrationSessions;
    add(
        id,
        StartingRunResolution,
        r.lifecycle_references(RunReferenceLifecycle::Starting) as u64,
    );
    add(
        id,
        ActiveRunResolution,
        r.lifecycle_references(RunReferenceLifecycle::Active) as u64,
    );
    add(
        id,
        RunAssociationCompatibility,
        (r.different_workspace() + r.unscoped()) as u64,
    );
    add(
        id,
        PendingCommandReconciliation,
        r.pending_commands() as u64,
    );
    add(
        id,
        StaleCommandReconciliation,
        r.stale_pending_commands() as u64,
    );
    add(
        id,
        PendingNotificationReconciliation,
        r.pending_notifications() as u64,
    );
    add(
        id,
        LegacyAcceptedNotificationReconciliation,
        r.legacy_accepted_notifications() as u64,
    );
    if owner.payload(StoreId::Ledger).is_some() {
        let ledger = owner.inspect_ledger()?;
        let id = StoreId::Ledger;
        add(id, DeclaredEnvMismatch, ledger.known_environment_entries());
        if ledger.schema_version() < 3 {
            add(id, LegacyLedgerMigration, 1);
        }
        add(
            id,
            LedgerContractCompatibility,
            ledger.unsupported_contract_rows(),
        );
        add(
            id,
            IgnoredMemberCompatibility,
            ledger.ignored_result_member_values(),
        );
        add(
            id,
            LedgerResultReplayAdmission,
            ledger.unvalidated_result_rows(),
        );
        add(id, OpaqueLedgerProjection, ledger.opaque_result_surfaces());
    }
    use LifecycleFixtureDisposition::*;
    let lifecycle_disposition = if r.pending_commands()
        + r.pending_notifications()
        + r.legacy_accepted_notifications()
        != 0
    {
        DeliveryReconciliationRequired
    } else if r.lifecycle_references(RunReferenceLifecycle::Starting)
        + r.lifecycle_references(RunReferenceLifecycle::Active)
        != 0
    {
        RuntimeProofRequired
    } else if r.lifecycle_references(RunReferenceLifecycle::Retained) != 0 {
        RetainedHistoryCompatible
    } else {
        NoReferencedRuns
    };
    Ok(BoundAdmissionFixtureReport {
        lifecycle_disposition,
        owner,
        requirements,
        retained_run_references: r.lifecycle_references(RunReferenceLifecycle::Retained),
    })
}
