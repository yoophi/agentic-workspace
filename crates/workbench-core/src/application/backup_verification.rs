//! Isolated structural verification. Never opens stores or starts maintenance.
//! Sink bytes are provisional: callers must discard them on failure and cannot
//! publish or restore them until separate semantic/provenance/admission checks.
use crate::domain::backup::{
    CheckedManifest, DeclaredPayload, ManifestFailure, ManifestLimits, StoreId,
};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchiveFailure {
    InvalidLimits,
    AllocationFailed,
    ChunkTooLarge,
    InvalidHeader,
    QuotaExceeded,
    Manifest(ManifestFailure),
    InvalidEntry,
    ChecksumMismatch,
    IncompleteArchive,
    TrailingBytes,
    Cancelled,
    SinkClosed,
}

enum Stage {
    Header([u8; 16], usize),
    Manifest(Vec<u8>, usize),
    EntryHeader([u8; 9], usize, usize),
    Payload(Sha256, u64, usize),
    Done,
    Taken,
}

pub struct ArchiveDecoder {
    limits: ManifestLimits,
    stage: Stage,
    manifest: Option<CheckedManifest>,
    digest: Sha256,
    failure: Option<ArchiveFailure>,
    heap_budget: usize,
}
/// Fully checked framing/hash only; domain validity/credential projection,
/// source snapshot consistency and restore admission are deliberately absent.
pub struct StructuralArchive {
    manifest: CheckedManifest,
    digest: [u8; 32],
}
impl std::fmt::Debug for StructuralArchive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StructuralArchive")
            .field("manifest", &self.manifest)
            .finish()
    }
}
impl StructuralArchive {
    pub fn manifest(&self) -> &CheckedManifest {
        &self.manifest
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
}
impl ArchiveDecoder {
    pub fn new(limits: ManifestLimits) -> Result<Self, ArchiveFailure> {
        let heap_budget = limits
            .max_manifest_bytes()
            .checked_add(limits.parser_heap_budget_bytes())
            .ok_or(ArchiveFailure::InvalidLimits)?;
        Ok(Self {
            limits,
            stage: Stage::Header([0; 16], 0),
            manifest: None,
            digest: Sha256::new(),
            failure: None,
            heap_budget,
        })
    }
    /// Parser heap plus exact retained manifest; borrowed caller chunks and sink
    /// retention are separate. The future adapter must account for those too.
    pub fn heap_budget_bytes(&self) -> usize {
        self.heap_budget
    }
    fn fail<T>(&mut self, err: ArchiveFailure) -> Result<T, ArchiveFailure> {
        self.failure = Some(err);
        self.stage = Stage::Taken;
        self.manifest = None;
        Err(err)
    }
    fn next_entry(&self, from: usize) -> Stage {
        self.manifest
            .as_ref()
            .and_then(|m| {
                m.stores()
                    .iter()
                    .enumerate()
                    .skip(from)
                    .find(|(_, s)| matches!(s.payload, DeclaredPayload::Present { .. }))
            })
            .map_or(Stage::Done, |(index, _)| {
                Stage::EntryHeader([0; 9], 0, index)
            })
    }
    fn expected(&self, index: usize) -> Result<(StoreId, u64, [u8; 32]), ArchiveFailure> {
        let store = self
            .manifest
            .as_ref()
            .and_then(|m| m.stores().get(index))
            .ok_or(ArchiveFailure::InvalidEntry)?;
        match store.payload {
            DeclaredPayload::Present { bytes, sha256, .. } => Ok((store.id, bytes, sha256)),
            _ => Err(ArchiveFailure::InvalidEntry),
        }
    }
    pub fn push(
        &mut self,
        mut bytes: &[u8],
        cancel: bool,
        mut sink: impl FnMut(StoreId, &[u8]) -> Result<(), ()>,
    ) -> Result<(), ArchiveFailure> {
        if let Some(err) = self.failure {
            return Err(err);
        }
        if cancel {
            return self.fail(ArchiveFailure::Cancelled);
        }
        if bytes.len() > 64 * 1024 {
            return self.fail(ArchiveFailure::ChunkTooLarge);
        }
        self.digest.update(bytes);
        while !bytes.is_empty() {
            let stage = std::mem::replace(&mut self.stage, Stage::Taken);
            match stage {
                Stage::Header(mut buffer, mut used) => {
                    let count = (16 - used).min(bytes.len());
                    buffer[used..used + count].copy_from_slice(&bytes[..count]);
                    used += count;
                    bytes = &bytes[count..];
                    if used < 16 {
                        self.stage = Stage::Header(buffer, used);
                        continue;
                    }
                    if &buffer[..8] != b"AWBKP001" {
                        return self.fail(ArchiveFailure::InvalidHeader);
                    }
                    let length = u64::from_le_bytes(
                        buffer[8..16]
                            .try_into()
                            .map_err(|_| ArchiveFailure::InvalidHeader)?,
                    );
                    let Ok(length) = usize::try_from(length) else {
                        return self.fail(ArchiveFailure::QuotaExceeded);
                    };
                    if length == 0 || length > self.limits.max_manifest_bytes() {
                        return self.fail(ArchiveFailure::QuotaExceeded);
                    }
                    let mut manifest = Vec::new();
                    if manifest.try_reserve_exact(length).is_err() {
                        return self.fail(ArchiveFailure::AllocationFailed);
                    }
                    self.stage = Stage::Manifest(manifest, length);
                }
                Stage::Manifest(mut buffer, length) => {
                    let count = (length - buffer.len()).min(bytes.len());
                    buffer.extend_from_slice(&bytes[..count]);
                    bytes = &bytes[count..];
                    if buffer.len() < length {
                        self.stage = Stage::Manifest(buffer, length);
                        continue;
                    }
                    match CheckedManifest::parse(&buffer, self.limits) {
                        Ok(manifest) => self.manifest = Some(manifest),
                        Err(err) => return self.fail(ArchiveFailure::Manifest(err)),
                    }
                    self.stage = self.next_entry(0);
                }
                Stage::EntryHeader(mut buffer, mut used, index) => {
                    let count = (9 - used).min(bytes.len());
                    buffer[used..used + count].copy_from_slice(&bytes[..count]);
                    used += count;
                    bytes = &bytes[count..];
                    if used < 9 {
                        self.stage = Stage::EntryHeader(buffer, used, index);
                        continue;
                    }
                    let expected = match self.expected(index) {
                        Ok(e) => e,
                        Err(err) => return self.fail(err),
                    };
                    let length = u64::from_le_bytes(
                        buffer[1..9]
                            .try_into()
                            .map_err(|_| ArchiveFailure::InvalidEntry)?,
                    );
                    if usize::from(buffer[0]) != index || length != expected.1 {
                        return self.fail(ArchiveFailure::InvalidEntry);
                    }
                    if length == 0 {
                        if <[u8; 32]>::from(Sha256::digest([])) != expected.2 {
                            return self.fail(ArchiveFailure::ChecksumMismatch);
                        }
                        self.stage = self.next_entry(index + 1);
                    } else {
                        self.stage = Stage::Payload(Sha256::new(), length, index);
                    }
                }
                Stage::Payload(mut hash, remaining, index) => {
                    let count = usize::try_from(remaining)
                        .unwrap_or(usize::MAX)
                        .min(bytes.len());
                    let expected = match self.expected(index) {
                        Ok(e) => e,
                        Err(err) => return self.fail(err),
                    };
                    let chunk = &bytes[..count];
                    hash.update(chunk);
                    if sink(expected.0, chunk).is_err() {
                        return self.fail(ArchiveFailure::SinkClosed);
                    }
                    bytes = &bytes[count..];
                    let remaining = remaining - count as u64;
                    if remaining == 0 {
                        if <[u8; 32]>::from(hash.finalize()) != expected.2 {
                            return self.fail(ArchiveFailure::ChecksumMismatch);
                        }
                        self.stage = self.next_entry(index + 1);
                    } else {
                        self.stage = Stage::Payload(hash, remaining, index);
                    }
                }
                Stage::Done => return self.fail(ArchiveFailure::TrailingBytes),
                Stage::Taken => return self.fail(ArchiveFailure::InvalidHeader),
            }
        }
        Ok(())
    }
    pub fn finish(self) -> Result<StructuralArchive, ArchiveFailure> {
        if let Some(err) = self.failure {
            return Err(err);
        }
        if !matches!(self.stage, Stage::Done) {
            return Err(ArchiveFailure::IncompleteArchive);
        }
        let manifest = self.manifest.ok_or(ArchiveFailure::IncompleteArchive)?;
        Ok(StructuralArchive {
            manifest,
            digest: self.digest.finalize().into(),
        })
    }
}
