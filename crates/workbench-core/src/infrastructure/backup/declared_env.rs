//! Same-owner declared known-env policy evidence, not source omission proof,
//! credential projection, reconfiguration/replay admission, or a capability.
use super::{fixture_payloads::ImmutableFixturePayloads, schema_verifier::FixtureFailure};
use crate::domain::backup::{DeclaredPayload, StoreId};
#[derive(Debug)]
pub struct BoundDeclaredEnvFixtureReport<'a> {
    owner: &'a ImmutableFixturePayloads,
}
impl BoundDeclaredEnvFixtureReport<'_> {
    pub fn archive_digest(&self) -> [u8; 32] {
        self.owner.structural().digest()
    }
    /// Manifest declaration only. Projected bytes cannot prove source omissions.
    pub fn declared_omitted_values(&self, id: StoreId) -> Option<u64> {
        if !matches!(id, StoreId::AgentRunSettings | StoreId::Ledger) {
            return None;
        }
        self.owner
            .structural()
            .manifest()
            .stores()
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.projection.omitted_values())
    }
}
pub(super) fn inspect(
    owner: &ImmutableFixturePayloads,
) -> Result<BoundDeclaredEnvFixtureReport<'_>, FixtureFailure> {
    for store in owner.structural().manifest().stores() {
        if matches!(store.id, StoreId::AgentRunSettings | StoreId::Ledger)
            && store.payload == DeclaredPayload::Absent
            && store.projection.omitted_values() != 0
        {
            return Err(FixtureFailure::InvalidProjection);
        }
    }
    let json = owner.inspect_json_stores()?;
    let settings = json
        .store(StoreId::AgentRunSettings)
        .ok_or(FixtureFailure::PayloadMismatch)?;
    if settings.ignored_member_values() != 0 {
        return Err(FixtureFailure::UnsupportedSchema);
    }
    if settings
        .settings_policy()
        .ok_or(FixtureFailure::PayloadMismatch)?
        .raw_environment_entries()
        != 0
    {
        return Err(FixtureFailure::InvalidProjection);
    }
    if owner.payload(StoreId::Ledger).is_some() {
        let ledger = owner.inspect_ledger()?;
        if ledger.unsupported_contract_rows() != 0
            || ledger.ignored_result_member_values() != 0
            || ledger.opaque_result_surfaces() != 0
        {
            return Err(FixtureFailure::UnsupportedSchema);
        }
        if ledger.known_environment_entries() != 0 {
            return Err(FixtureFailure::InvalidProjection);
        }
    }
    Ok(BoundDeclaredEnvFixtureReport { owner })
}
