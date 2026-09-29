//! Closed metadata inventory. These descriptors do not open stores, capture a
//! snapshot, or prove writer fencing, semantic validity, or restore admission.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StoreId {
    Projects,
    SavedPrompts,
    Goals,
    AgentRunSettings,
    AcpSessions,
    OrchestrationSessions,
    Ledger,
    Appearance,
    SessionWindows,
    WorkspaceLayouts,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreOwner {
    Server,
    Desktop,
}

/// Format family, not a claim that an existing JSON has a version envelope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceFormat {
    LegacyJson,
    Sqlite,
}

/// Export must implement these projections before it can claim credentials are
/// excluded. Merely selecting a descriptor never sanitizes payload bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Projection {
    PrivateMetadata,
    AgentSettings,
    TypedLedgerResults,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Presence {
    Absent,
    Present,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoreDescriptor {
    pub owner: StoreOwner,
    pub relative_path: &'static str,
    pub format: SourceFormat,
    pub projection: Projection,
}

impl StoreId {
    pub const ALL: [Self; 10] = [
        Self::Projects,
        Self::SavedPrompts,
        Self::Goals,
        Self::AgentRunSettings,
        Self::AcpSessions,
        Self::OrchestrationSessions,
        Self::Ledger,
        Self::Appearance,
        Self::SessionWindows,
        Self::WorkspaceLayouts,
    ];

    pub const fn descriptor(self) -> StoreDescriptor {
        let relative_path = match self {
            Self::Projects => "projects.json",
            Self::SavedPrompts => "saved-prompts.json",
            Self::Goals => "goals.json",
            Self::AgentRunSettings => "agent-run-settings.json",
            Self::AcpSessions => "acp-sessions.json",
            Self::OrchestrationSessions => "orchestration-sessions.json",
            Self::Ledger => "workbench/ledger.sqlite",
            Self::Appearance => "appearance-preferences.json",
            Self::SessionWindows => "session-window-states.json",
            Self::WorkspaceLayouts => "worktree-workspace-layouts.json",
        };
        let owner = match self {
            Self::Appearance | Self::SessionWindows | Self::WorkspaceLayouts => StoreOwner::Desktop,
            _ => StoreOwner::Server,
        };
        let format = match self {
            Self::Ledger => SourceFormat::Sqlite,
            _ => SourceFormat::LegacyJson,
        };
        let projection = match self {
            Self::AgentRunSettings => Projection::AgentSettings,
            Self::Ledger => Projection::TypedLedgerResults,
            _ => Projection::PrivateMetadata,
        };
        StoreDescriptor {
            owner,
            relative_path,
            format,
            projection,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManifestFailure {
    InvalidLimits,
    InvalidManifest,
    UnsupportedVersion,
    UnsupportedSchema,
    DuplicateStore,
    MissingLedger,
    QuotaExceeded,
    LengthOverflow,
}

#[derive(Clone, Copy, Debug)]
pub struct ManifestLimits {
    pub(crate) manifest_bytes: usize,
    pub(crate) store_bytes: u64,
    pub(crate) total_bytes: u64,
}
impl ManifestLimits {
    pub fn new(
        manifest_bytes: usize,
        store_bytes: u64,
        total_bytes: u64,
    ) -> Result<Self, ManifestFailure> {
        if manifest_bytes == 0
            || store_bytes == 0
            || total_bytes == 0
            || store_bytes > total_bytes
            || manifest_bytes
                .checked_mul(3)
                .and_then(|n| n.checked_add(8192))
                .is_none()
        {
            return Err(ManifestFailure::InvalidLimits);
        }
        Ok(Self {
            manifest_bytes,
            store_bytes,
            total_bytes,
        })
    }
    /// Borrowed input bytes are outside this parser-only heap budget. Future
    /// framing retention must be added separately; this is not OS RSS.
    pub fn max_manifest_bytes(self) -> usize {
        self.manifest_bytes
    }
    pub fn parser_heap_budget_bytes(self) -> usize {
        self.manifest_bytes * 3 + 8192
    }
}
impl Default for ManifestLimits {
    fn default() -> Self {
        Self {
            manifest_bytes: 1024 * 1024,
            store_bytes: 128 * 1024 * 1024,
            total_bytes: 1024 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SnapshotSource {
    CurrentGeneration,
    LegacyImport,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProducerDescription {
    pub(crate) artifact: String,
    pub(crate) protocol_revision: String,
    pub(crate) storage_schema: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotDescription {
    pub(crate) id: String,
    pub(crate) server_epoch: String,
    pub(crate) ledger_cursor: u64,
}
#[derive(Clone, Copy, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectionKind {
    PrivateMetadata,
    AgentEnvExcluded,
    TypedLedgerEnvExcluded,
}
#[derive(Clone, Copy, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProjectionDescription {
    pub(crate) kind: ProjectionKind,
    pub(crate) omitted_values: u64,
    pub(crate) requires_reconfiguration: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeclaredPayload {
    Absent,
    Present {
        bytes: u64,
        sha256: [u8; 32],
        schema: u32,
    },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeclaredStore {
    pub id: StoreId,
    pub payload: DeclaredPayload,
    pub revision: Option<u64>,
    pub projection: ProjectionDescription,
}

/// A description checked for grammar, declarations and quotas only. No payload
/// bytes/hash, source epoch, credential projection, or semantic checks are done.
/// It is deliberately not StructuralArchive/SemanticArchive/RestorableBackup.
pub struct CheckedManifest {
    pub(crate) source: SnapshotSource,
    pub(crate) producer: ProducerDescription,
    pub(crate) snapshot: SnapshotDescription,
    pub(crate) stores: [DeclaredStore; 10],
    pub(crate) total: u64,
}
impl std::fmt::Debug for CheckedManifest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckedManifest")
            .field("store_count", &self.stores.len())
            .field("declared_bytes", &self.total)
            .finish()
    }
}
impl CheckedManifest {
    pub fn stores(&self) -> &[DeclaredStore; 10] {
        &self.stores
    }
    pub fn total_payload_bytes(&self) -> u64 {
        self.total
    }
    pub fn source(&self) -> SnapshotSource {
        self.source
    }
    pub fn producer_artifact(&self) -> &str {
        &self.producer.artifact
    }
    pub fn producer_protocol_revision(&self) -> &str {
        &self.producer.protocol_revision
    }
    pub fn producer_storage_schema(&self) -> u32 {
        self.producer.storage_schema
    }
    pub fn snapshot_id(&self) -> &str {
        &self.snapshot.id
    }
    pub fn server_epoch(&self) -> &str {
        &self.snapshot.server_epoch
    }
    pub fn ledger_cursor(&self) -> u64 {
        self.snapshot.ledger_cursor
    }
}
impl std::fmt::Debug for ProjectionDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectionDescription")
            .field("omitted_values", &self.omitted_values)
            .field("requires_reconfiguration", &self.requires_reconfiguration)
            .finish()
    }
}

impl ProjectionDescription {
    pub fn kind(self) -> ProjectionKind {
        self.kind
    }
    pub fn omitted_values(self) -> u64 {
        self.omitted_values
    }
    pub fn requires_reconfiguration(self) -> bool {
        self.requires_reconfiguration
    }
}
