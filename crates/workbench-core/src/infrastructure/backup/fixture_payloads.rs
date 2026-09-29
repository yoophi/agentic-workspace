//! Immutable fixture bytes bound to one structural manifest. This is not a
//! SemanticArchive: schema/reference/projection admission is still separate.
use super::schema_verifier::{
    audit_run_references, inspect_json_fixture, inspect_ledger_image, FixtureFailure,
    JsonFixtureReport, LedgerFixtureReport, RunReferenceAudit,
};
use crate::{
    application::backup_verification::StructuralArchive,
    domain::backup::{DeclaredPayload, StoreId},
};
use sha2::{Digest, Sha256};

/// Owns all payloads with read-only access. No path/reopen or detached mutable
/// byte source is accepted. Caller construction/decoder/sink memory is separate
/// from the explicit retained-payload limit; binding itself does not copy bytes.
pub struct ImmutableFixturePayloads {
    structural: StructuralArchive,
    payloads: [Option<Box<[u8]>>; 10],
    retained_bytes: u64,
}
impl std::fmt::Debug for ImmutableFixturePayloads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImmutableFixturePayloads")
            .field("store_count", &self.payloads.len())
            .field("retained_bytes", &self.retained_bytes)
            .finish()
    }
}
impl ImmutableFixturePayloads {
    /// Closed, same-owner unresolved admission requirements. Never a semantic,
    /// restore, idle or launch approval; all production prerequisites remain.
    pub fn assess_admission_requirements(
        &self,
    ) -> Result<super::BoundAdmissionFixtureReport<'_>, FixtureFailure> {
        super::admission_policy::assess(self)
    }
    /// Selected known env-map exclusion against declarations on this owner only.
    /// No source omission/projection/reconfiguration/replay/provenance proof.
    pub fn inspect_declared_env_exclusion(
        &self,
    ) -> Result<super::BoundDeclaredEnvFixtureReport<'_>, FixtureFailure> {
        super::declared_env::inspect(self)
    }
    pub fn bind(
        structural: StructuralArchive,
        payloads: [Option<Box<[u8]>>; 10],
        max_retained_bytes: u64,
    ) -> Result<Self, FixtureFailure> {
        if max_retained_bytes == 0 {
            return Err(FixtureFailure::InvalidLimits);
        }
        let retained_bytes = structural.manifest().total_payload_bytes();
        if retained_bytes > max_retained_bytes {
            return Err(FixtureFailure::QuotaExceeded);
        }
        for (store, body) in structural.manifest().stores().iter().zip(payloads.iter()) {
            match (store.payload, body.as_deref()) {
                (DeclaredPayload::Absent, None) => {}
                (DeclaredPayload::Present { bytes, sha256, .. }, Some(body))
                    if u64::try_from(body.len()).ok() == Some(bytes)
                        && <[u8; 32]>::from(Sha256::digest(body)) == sha256 => {}
                _ => return Err(FixtureFailure::PayloadMismatch),
            }
        }
        Ok(Self {
            structural,
            payloads,
            retained_bytes,
        })
    }
    /// Selected schema/reference report for this owner's exact immutable image.
    /// SQLite uses a bounded private read-only copy; no live path is reopened.
    pub fn inspect_ledger(&self) -> Result<BoundLedgerFixtureReport<'_>, FixtureFailure> {
        let store = self
            .structural
            .manifest()
            .stores()
            .iter()
            .find(|s| s.id == StoreId::Ledger)
            .ok_or(FixtureFailure::PayloadMismatch)?;
        let DeclaredPayload::Present { schema, .. } = store.payload else {
            return Err(FixtureFailure::PayloadMismatch);
        };
        let bytes = self
            .payload(StoreId::Ledger)
            .ok_or(FixtureFailure::PayloadMismatch)?;
        let report = inspect_ledger_image(bytes, schema)?;
        Ok(BoundLedgerFixtureReport {
            owner: self,
            report,
        })
    }
    /// Inspect every JSON body from the same immutable owner before joining run
    /// references. Missing/historical ACP records are explicit dispositions,
    /// never assertions that a process is alive or an archive is restorable.
    pub fn inspect_json_stores(&self) -> Result<BoundJsonFixtureReport<'_>, FixtureFailure> {
        let mut stores = Vec::with_capacity(9);
        for id in StoreId::ALL {
            if id != StoreId::Ledger {
                stores.push((id, inspect_json_fixture(id, self.payload(id))?));
            }
        }
        let runs = audit_run_references(
            self.payload(StoreId::AcpSessions),
            self.payload(StoreId::OrchestrationSessions),
        )?;
        Ok(BoundJsonFixtureReport {
            owner: self,
            stores,
            runs,
        })
    }
    pub fn structural(&self) -> &StructuralArchive {
        &self.structural
    }
    pub fn retained_bytes(&self) -> u64 {
        self.retained_bytes
    }
    pub fn payload(&self, id: StoreId) -> Option<&[u8]> {
        StoreId::ALL
            .iter()
            .zip(self.payloads.iter())
            .find(|(known, _)| **known == id)
            .and_then(|(_, body)| body.as_deref())
    }
}

/// Cannot outlive or detach from the owner of the inspected archive bytes.
#[derive(Debug)]
pub struct BoundLedgerFixtureReport<'a> {
    owner: &'a ImmutableFixturePayloads,
    report: LedgerFixtureReport,
}
impl BoundLedgerFixtureReport<'_> {
    pub fn schema_version(&self) -> u32 {
        self.report.schema_version()
    }
    pub fn operation_rows(&self) -> u64 {
        self.report.operation_rows()
    }
    pub fn known_environment_entries(&self) -> u64 {
        self.report.known_environment_entries()
    }
    pub fn opaque_result_surfaces(&self) -> u64 {
        self.report.opaque_result_surfaces()
    }
    pub fn ignored_result_member_values(&self) -> u64 {
        self.report.ignored_result_member_values()
    }
    pub fn typed_result_rows(&self) -> u64 {
        self.report.typed_result_rows()
    }
    pub fn unsupported_contract_rows(&self) -> u64 {
        self.report.unsupported_contract_rows()
    }
    pub fn unvalidated_result_rows(&self) -> u64 {
        self.report.unvalidated_result_rows()
    }
    pub fn archive_digest(&self) -> [u8; 32] {
        self.owner.structural.digest()
    }
}

#[derive(Debug)]
pub struct BoundJsonFixtureReport<'a> {
    owner: &'a ImmutableFixturePayloads,
    stores: Vec<(StoreId, JsonFixtureReport)>,
    runs: RunReferenceAudit,
}
impl BoundJsonFixtureReport<'_> {
    pub fn store(&self, id: StoreId) -> Option<&JsonFixtureReport> {
        self.stores
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, report)| report)
    }
    pub fn run_references(&self) -> &RunReferenceAudit {
        &self.runs
    }
    pub fn archive_digest(&self) -> [u8; 32] {
        self.owner.structural.digest()
    }
}
