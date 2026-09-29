//! Immutable fixture bytes bound to one structural manifest. This is not a
//! SemanticArchive: schema/reference/projection admission is still separate.
use super::schema_verifier::FixtureFailure;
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
