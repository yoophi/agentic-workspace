//! Read-only, caller-owned immutable fixtures. Compiled with test-hooks only.
//! No runtime migration/recovery/GC, snapshot provenance, credential projection,
//! SemanticArchive or RestorableBackup issuance. A live/mutable database is not
//! an admissible input: immutable=1 intentionally omits SQLite change detection.
use rusqlite::{Connection, OpenFlags};
use std::{path::Path, time::Duration};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureFailure {
    InvalidLimits,
    PayloadMismatch,
    Unavailable,
    QuotaExceeded,
    InvalidDatabase,
    InvalidJson,
    UnsupportedSchema,
    SchemaMismatch,
    InvalidReferences,
    InvalidProjection,
}
#[derive(Debug)]
pub struct LedgerFixtureReport {
    version: u32,
    operations: u64,
    unsupported_contract_rows: u64,
    unvalidated_result_rows: u64,
    typed_result_rows: u64,
    ignored_result_member_values: u64,
    known_environment_entries: u64,
    opaque_result_surfaces: u64,
}
impl LedgerFixtureReport {
    pub fn known_environment_entries(&self) -> u64 {
        self.known_environment_entries
    }
    /// Known fault.details plus arbitrary publication result/outbox Value surfaces.
    pub fn opaque_result_surfaces(&self) -> u64 {
        self.opaque_result_surfaces
    }
    /// Original known-result reader discarded these member values; unknown
    /// contracts and opaque fault details remain separately unvalidated.
    pub fn ignored_result_member_values(&self) -> u64 {
        self.ignored_result_member_values
    }
    pub fn schema_version(&self) -> u32 {
        self.version
    }
    pub fn operation_rows(&self) -> u64 {
        self.operations
    }
    /// Unknown principal/operation/revision or non-durable kind is preserved,
    /// but cannot pass full replay/projection admission.
    pub fn unsupported_contract_rows(&self) -> u64 {
        self.unsupported_contract_rows
    }
    /// All non-null rows remain unvalidated for projection/restored replay,
    /// including rows whose known output/fault Deserialize shape was checked.
    pub fn unvalidated_result_rows(&self) -> u64 {
        self.unvalidated_result_rows
    }
    /// Original output/fault Deserialize shape only; projection/replay admission
    /// is still unvalidated even for a typed result row.
    pub fn typed_result_rows(&self) -> u64 {
        self.typed_result_rows
    }
}
fn invalid(_: rusqlite::Error) -> FixtureFailure {
    FixtureFailure::InvalidDatabase
}
fn fixture_uri(path: &Path) -> Result<String, FixtureFailure> {
    if !path.is_absolute() {
        return Err(FixtureFailure::Unavailable);
    }
    let text = path.to_str().ok_or(FixtureFailure::Unavailable)?;
    let mut uri = String::from("file:");
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.".contains(&b) {
            uri.push(char::from(b));
        } else {
            uri.push('%');
            uri.push(char::from(HEX[usize::from(b >> 4)]));
            uri.push(char::from(HEX[usize::from(b & 15)]));
        }
    }
    uri.push_str("?mode=ro&immutable=1");
    Ok(uri)
}
/// Only call for an exclusively owned, closed immutable fixture. This path
/// preflight is not a production no-follow/identity-safe open implementation.
/// WAL/SHM/journal fixtures are rejected rather than silently ignoring state.
/// Report proves selected schema shape/integrity/references, not replay results
/// or credential exclusion; it cannot be upgraded into any archive capability.
pub fn inspect_ledger_fixture(
    path: &Path,
    declared_schema: u32,
) -> Result<LedgerFixtureReport, FixtureFailure> {
    if !(1..=3).contains(&declared_schema) {
        return Err(FixtureFailure::UnsupportedSchema);
    }
    let metadata = std::fs::symlink_metadata(path).map_err(|_| FixtureFailure::Unavailable)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(FixtureFailure::Unavailable);
    }
    if metadata.len() > 16 * 1024 * 1024 {
        return Err(FixtureFailure::QuotaExceeded);
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        if Path::new(&sidecar)
            .try_exists()
            .map_err(|_| FixtureFailure::Unavailable)?
        {
            return Err(FixtureFailure::InvalidDatabase);
        }
    }
    let db = Connection::open_with_flags(
        fixture_uri(path)?,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(invalid)?;
    inspect_connection(db, declared_schema)
}

/// Non-failing exact reader over already-owned, bounded bytes. SQLite's safe
/// deserializer owns the copy; only that copy's journal-mode header is changed.
/// The original hashed image is never modified. This does not prove checkpoint
/// provenance or that a live WAL's contents were captured.
struct RollbackImageReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl std::io::Read for RollbackImageReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let count = out.len().min(self.bytes.len() - self.offset);
        out[..count].copy_from_slice(&self.bytes[self.offset..self.offset + count]);
        for position in [18, 19] {
            if (self.offset..self.offset + count).contains(&position) {
                out[position - self.offset] = 1;
            }
        }
        self.offset += count;
        Ok(count)
    }
}
pub(super) fn inspect_ledger_image(
    bytes: &[u8],
    declared_schema: u32,
) -> Result<LedgerFixtureReport, FixtureFailure> {
    if !(1..=3).contains(&declared_schema) {
        return Err(FixtureFailure::UnsupportedSchema);
    }
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(FixtureFailure::QuotaExceeded);
    }
    if bytes.len() < 100
        || &bytes[..16] != b"SQLite format 3\0"
        || !matches!(&bytes[18..20], [1, 1] | [2, 2])
    {
        return Err(FixtureFailure::InvalidDatabase);
    }
    let mut db = Connection::open_in_memory().map_err(invalid)?;
    db.execute_batch("PRAGMA temp_store=MEMORY;")
        .map_err(invalid)?;
    // sz equals the reader's exact immutable length, so read_exact cannot fail.
    // No arbitrary caller reader or filesystem access is admitted here.
    db.deserialize_read_exact(
        rusqlite::MAIN_DB,
        RollbackImageReader { bytes, offset: 0 },
        bytes.len(),
        true,
    )
    .map_err(invalid)?;
    inspect_connection(db, declared_schema)
}
fn inspect_connection(
    db: Connection,
    declared_schema: u32,
) -> Result<LedgerFixtureReport, FixtureFailure> {
    db.busy_timeout(Duration::from_millis(100))
        .map_err(invalid)?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA cache_size=-2048;")
        .map_err(invalid)?;
    let integrity: String = db
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .map_err(invalid)?;
    if integrity != "ok" {
        return Err(FixtureFailure::InvalidDatabase);
    }
    let bad_versions: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM schema_version WHERE typeof(version) <> 'integer' OR typeof(applied_at) <> 'text')", [], |r| r.get(0)
    ).map_err(invalid)?;
    if bad_versions {
        return Err(FixtureFailure::InvalidDatabase);
    }
    let (minimum, maximum): (Option<i64>, Option<i64>) = db
        .query_row(
            "SELECT MIN(version),MAX(version) FROM schema_version",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(invalid)?;
    let (Some(minimum), Some(version)) = (minimum, maximum) else {
        return Err(FixtureFailure::InvalidDatabase);
    };
    if minimum < 1 || version > 3 {
        return Err(FixtureFailure::UnsupportedSchema);
    }
    if version != i64::from(declared_schema) {
        return Err(FixtureFailure::SchemaMismatch);
    }
    // Constant statements validate the real column names, without loading private results.
    db.prepare("SELECT execution_id,principal_kind,operation,contract_revision,idempotency_key,input_fingerprint,aggregate,reserved_resource_id,state,result_json,revision,request_id,created_at,updated_at,expires_at FROM operation_ledger LIMIT 0").map_err(invalid)?;
    db.prepare("SELECT aggregate,revision,updated_at FROM aggregate_revision LIMIT 0")
        .map_err(invalid)?;
    let operations: i64 = db
        .query_row("SELECT COUNT(*) FROM operation_ledger", [], |r| r.get(0))
        .map_err(invalid)?;
    let operations = u64::try_from(operations).map_err(|_| FixtureFailure::InvalidDatabase)?;
    if operations > 10_000 {
        return Err(FixtureFailure::QuotaExceeded);
    }
    let invalid_rows: bool=db.query_row("SELECT EXISTS(SELECT 1 FROM operation_ledger WHERE state IS NULL OR state NOT IN ('pending','unknown','applied','failed') OR contract_revision IS NULL OR contract_revision < 1 OR (revision IS NOT NULL AND revision < 0))",[],|r|r.get(0)).map_err(invalid)?;
    if invalid_rows {
        return Err(FixtureFailure::InvalidDatabase);
    }
    // SQLite affinity/PRIMARY KEY declarations alone do not reject NULL keys
    // or fractional numeric values. Validate actual stored scalar shape before
    // a report can be produced; retain unknown operation/result kinds for the
    // separate typed replay/projection admission stage.
    let bad_shape: bool = db.query_row(r"SELECT EXISTS(SELECT 1 FROM operation_ledger WHERE
        typeof(execution_id) <> 'text' OR typeof(principal_kind) <> 'text'
        OR typeof(operation) <> 'text' OR typeof(idempotency_key) <> 'text'
        OR typeof(input_fingerprint) <> 'text' OR typeof(aggregate) <> 'text'
        OR typeof(request_id) <> 'text' OR typeof(created_at) <> 'text' OR typeof(updated_at) <> 'text'
        OR typeof(contract_revision) <> 'integer' OR contract_revision > 4294967295
        OR (reserved_resource_id IS NOT NULL AND typeof(reserved_resource_id) <> 'text')
        OR (expires_at IS NOT NULL AND typeof(expires_at) <> 'text')
        OR (revision IS NOT NULL AND typeof(revision) <> 'integer')
        OR (result_json IS NOT NULL AND (typeof(result_json) <> 'text' OR NOT json_valid(result_json)))
        OR (state IN ('applied','failed') AND result_json IS NULL)
    ) OR EXISTS(SELECT 1 FROM aggregate_revision WHERE typeof(aggregate) <> 'text'
        OR typeof(revision) <> 'integer' OR revision < 0 OR typeof(updated_at) <> 'text')", [], |r| r.get(0)).map_err(invalid)?;
    if bad_shape {
        return Err(FixtureFailure::InvalidDatabase);
    }
    if version == 3 {
        db.prepare("SELECT attempt_id,state,result_json,created_at,updated_at FROM process_publication LIMIT 0").map_err(invalid)?;
        db.prepare("SELECT event_id,attempt_id,event_kind,payload_json,created_at,delivered_at FROM process_publication_outbox LIMIT 0").map_err(invalid)?;
        let broken: bool=db.query_row("SELECT EXISTS(SELECT 1 FROM process_publication_outbox o LEFT JOIN process_publication p ON p.attempt_id=o.attempt_id WHERE o.event_id IS NULL OR o.attempt_id IS NULL OR o.event_kind IS NULL OR p.attempt_id IS NULL OR p.state IS NULL OR p.state <> 'published' OR o.event_kind NOT IN ('accepted','started') OR o.event_id <> o.attempt_id || ':' || o.event_kind)",[],|r|r.get(0)).map_err(invalid)?;
        if broken {
            return Err(FixtureFailure::InvalidReferences);
        }
        let bad_publication_shape: bool = db.query_row(r"SELECT EXISTS(SELECT 1 FROM process_publication WHERE
            typeof(attempt_id) <> 'text' OR typeof(state) <> 'text' OR state NOT IN ('pending','published','withdrawn')
            OR typeof(created_at) <> 'text' OR typeof(updated_at) <> 'text'
            OR (result_json IS NOT NULL AND (typeof(result_json) <> 'text' OR NOT json_valid(result_json)))
            OR (state = 'published' AND result_json IS NULL)
        ) OR EXISTS(SELECT 1 FROM process_publication_outbox WHERE typeof(payload_json) <> 'text'
            OR NOT json_valid(payload_json) OR typeof(created_at) <> 'text'
            OR (delivered_at IS NOT NULL AND typeof(delivered_at) <> 'text'))", [], |r|r.get(0)).map_err(invalid)?;
        if bad_publication_shape {
            return Err(FixtureFailure::InvalidDatabase);
        }
    }
    super::ledger_schema::verify(&db, declared_schema)?;
    if version == 3 {
        let broken_winner: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM process_publication p WHERE (p.state IN ('pending','withdrawn') AND p.result_json IS NOT NULL) OR (p.state = 'published' AND (SELECT COUNT(*) FROM process_publication_outbox o WHERE o.attempt_id=p.attempt_id) <> 1))", [], |r| r.get(0)).map_err(invalid)?;
        if broken_winner {
            return Err(FixtureFailure::InvalidReferences);
        }
    }
    let broken_operation: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM operation_ledger o WHERE (o.state IN ('pending','unknown') AND (o.result_json IS NOT NULL OR o.revision IS NOT NULL)) OR (o.state = 'failed' AND o.revision IS NOT NULL) OR (o.state = 'applied' AND (o.revision IS NULL OR o.revision < 1 OR NOT EXISTS(SELECT 1 FROM aggregate_revision a WHERE a.aggregate=o.aggregate AND a.revision>=o.revision))))", [], |r| r.get(0)).map_err(invalid)?;
    if broken_operation {
        return Err(FixtureFailure::InvalidReferences);
    }
    let audit = inspect_ledger_identifiers(&db)?;
    let publication_surfaces: u64 = if version == 3 {
        let count:i64=db.query_row("SELECT (SELECT COUNT(*) FROM process_publication WHERE result_json IS NOT NULL)+(SELECT COUNT(*) FROM process_publication_outbox)",[],|r|r.get(0)).map_err(invalid)?;
        u64::try_from(count).map_err(|_| FixtureFailure::InvalidDatabase)?
    } else {
        0
    };
    db.close().map_err(|_| FixtureFailure::InvalidDatabase)?;
    Ok(LedgerFixtureReport {
        version: declared_schema,
        operations,
        unsupported_contract_rows: audit.unsupported,
        unvalidated_result_rows: audit.unvalidated,
        typed_result_rows: audit.typed_results,
        ignored_result_member_values: audit.ignored_results,
        known_environment_entries: audit.environment_entries,
        opaque_result_surfaces: audit.opaque_results + publication_surfaces,
    })
}

#[derive(Default)]
struct LedgerIdentifierAudit {
    unsupported: u64,
    unvalidated: u64,
    typed_results: u64,
    ignored_results: u64,
    environment_entries: u64,
    opaque_results: u64,
}
fn inspect_ledger_identifiers(db: &Connection) -> Result<LedgerIdentifierAudit, FixtureFailure> {
    use workbench_protocol::{
        operations::spec_for, IdempotencyKey, IdempotencyScope, OperationId, PrincipalKind,
        RequestId, CONTRACT_REVISION,
    };
    let mut statement = db.prepare("SELECT principal_kind,operation,contract_revision,idempotency_key,request_id,result_json IS NOT NULL,state,result_json FROM operation_ledger").map_err(invalid)?;
    let mut rows = statement.query([]).map_err(invalid)?;
    let mut audit = LedgerIdentifierAudit::default();
    while let Some(row) = rows.next().map_err(invalid)? {
        let text = |index| {
            row.get_ref(index)
                .map_err(invalid)?
                .as_str()
                .map_err(|_| FixtureFailure::InvalidDatabase)
        };
        let key = text(3)?;
        let request = text(4)?;
        // Bound owned newtype construction before allocation, using the same
        // Unicode character count as the original identifier contract.
        if !(1..=128).contains(&key.chars().count())
            || !(1..=128).contains(&request.chars().count())
        {
            return Err(FixtureFailure::InvalidDatabase);
        }
        IdempotencyKey::new(key).map_err(|_| FixtureFailure::InvalidDatabase)?;
        RequestId::new(request).map_err(|_| FixtureFailure::InvalidDatabase)?;
        let kind = OperationId::parse(text(1)?);
        let known = PrincipalKind::parse(text(0)?).is_some()
            && row.get::<_, u32>(2).map_err(invalid)? == CONTRACT_REVISION
            && kind.is_some_and(|id| {
                spec_for(id).idempotency_scope == Some(IdempotencyScope::Durable)
            });
        if !known {
            audit.unsupported += 1;
        }
        if row.get::<_, bool>(5).map_err(invalid)? {
            audit.unvalidated += 1;
            if known {
                let evidence = super::ledger_results::verify(
                    kind.ok_or(FixtureFailure::UnsupportedSchema)?,
                    text(6)?,
                    text(7)?.as_bytes(),
                )?;
                audit.ignored_results += u64::try_from(evidence.ignored_members)
                    .map_err(|_| FixtureFailure::QuotaExceeded)?;
                audit.environment_entries += u64::try_from(evidence.environment_entries)
                    .map_err(|_| FixtureFailure::QuotaExceeded)?;
                audit.opaque_results += u64::try_from(evidence.opaque_surfaces)
                    .map_err(|_| FixtureFailure::QuotaExceeded)?;
                audit.typed_results += 1;
            }
        }
    }
    Ok(audit)
}

use crate::domain::{
    agent_orchestration::OrchestrationSession, agent_run_settings::AgentRunSettings,
    backup::StoreId, goal::ThreadGoal, project::Project, saved_prompt::SavedPrompt,
};
use acp_agent_core::domain::acp_session::AcpSessionRecord;
use serde::{
    de::{self, DeserializeOwned, DeserializeSeed, MapAccess, SeqAccess, Visitor},
    Deserialize, Serialize,
};
use std::collections::{BTreeSet, HashMap, HashSet};

pub use super::settings_policy::SettingsFixtureAudit;

/// Original typed schema and selected in-store reference checks only. Native
/// shapes are mirrored wire DTOs, not a dependency on a Tauri application.
/// Unknown legacy fields, typed credential projection, cross-store references,
/// immutable ownership/provenance and full archive promotion remain separate.
#[derive(Debug)]
pub struct JsonFixtureReport {
    native_reader_adjustments: usize,
    orchestration_reader_adjustments: usize,
    ignored_member_values: usize,
    records: usize,
    font_size_step: Option<i8>,
    unsupported_replay_records: usize,
    settings_policy: Option<super::settings_policy::SettingsFixtureAudit>,
}
impl JsonFixtureReport {
    /// Deterministic original read_all clone changes: one per legacy session
    /// version and one per Accepted notification. No persistence or retry occurs.
    pub fn orchestration_reader_adjustments(&self) -> usize {
        self.orchestration_reader_adjustments
    }
    /// Original native font normalization/window save no-op/layout normalization
    /// differences only, not current display fit or installed restore parity.
    pub fn native_reader_adjustments(&self) -> usize {
        self.native_reader_adjustments
    }
    /// Original reader discarded member values only. Names/contents are not
    /// retained here; nonzero counts require a compatible full admission policy.
    pub fn ignored_member_values(&self) -> usize {
        self.ignored_member_values
    }
    pub fn settings_policy(&self) -> Option<&SettingsFixtureAudit> {
        self.settings_policy.as_ref()
    }
    /// Unknown replay operation metadata is retained, but must block any full
    /// semantic admission until a compatible operation-specific policy exists.
    pub fn unsupported_replay_records(&self) -> usize {
        self.unsupported_replay_records
    }

    pub fn records(&self) -> usize {
        self.records
    }
    pub fn font_size_step(&self) -> Option<i8> {
        self.font_size_step
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Appearance {
    #[serde(default)]
    font_size_step: i8,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    working_directory: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    working_directory: String,
    #[serde(default)]
    outer_panel_width_px: Option<u32>,
    #[serde(default)]
    panel_widths_px: std::collections::BTreeMap<String, u32>,
}
struct Budget {
    nodes: usize,
    quota_exceeded: bool,
}
struct JsonShape<'a> {
    budget: &'a mut Budget,
    depth: usize,
}
impl<'de> DeserializeSeed<'de> for JsonShape<'_> {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        if self.depth > 32 || self.budget.nodes >= 8192 {
            self.budget.quota_exceeded = true;
            return Err(de::Error::custom("fixture structural quota"));
        }
        self.budget.nodes += 1;
        deserializer.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for JsonShape<'_> {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bounded JSON fixture")
    }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<(), E> {
        if value.len() > 256 * 1024 {
            self.budget.quota_exceeded = true;
            Err(E::custom("fixture string quota"))
        } else {
            Ok(())
        }
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<(), S::Error> {
        while seq
            .next_element_seed(JsonShape {
                budget: self.budget,
                depth: self.depth + 1,
            })?
            .is_some()
        {}
        Ok(())
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<(), M::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if key.len() > 256 || keys.len() >= 128 {
                self.budget.quota_exceeded = true;
                return Err(de::Error::custom("fixture member quota"));
            }
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate fixture member"));
            }
            map.next_value_seed(JsonShape {
                budget: self.budget,
                depth: self.depth + 1,
            })?;
        }
        Ok(())
    }
}
fn typed<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, FixtureFailure> {
    serde_json::from_slice(bytes).map_err(|_| FixtureFailure::InvalidJson)
}
fn unique<'a>(keys: impl Iterator<Item = &'a str>) -> Result<(), FixtureFailure> {
    let mut seen = HashSet::new();
    if keys
        .into_iter()
        .any(|k| k.trim().is_empty() || !seen.insert(k))
    {
        Err(FixtureFailure::InvalidReferences)
    } else {
        Ok(())
    }
}
fn optional_exists(value: &Option<String>, ids: &HashSet<&str>) -> bool {
    value.as_deref().is_none_or(|id| ids.contains(id))
}
/// Iterative O(vertices + edges) cycle check: no recursion on untrusted data.
/// Previous and successor generation links are separate directed graphs; a
/// legitimate bidirectional history link is not itself a cycle.
fn acyclic<'a>(rows: impl Iterator<Item = (&'a str, Vec<&'a str>)>) -> Result<(), FixtureFailure> {
    let graph: HashMap<_, _> = rows.collect();
    let mut incoming: HashMap<_, usize> = graph.keys().map(|id| (*id, 0)).collect();
    for edges in graph.values() {
        for target in edges {
            *incoming
                .get_mut(target)
                .ok_or(FixtureFailure::InvalidReferences)? += 1;
        }
    }
    let mut ready: Vec<_> = incoming
        .iter()
        .filter_map(|(id, count)| (*count == 0).then_some(*id))
        .collect();
    let mut visited = 0;
    while let Some(id) = ready.pop() {
        visited += 1;
        for target in &graph[id] {
            let count = incoming
                .get_mut(target)
                .ok_or(FixtureFailure::InvalidReferences)?;
            *count -= 1;
            if *count == 0 {
                ready.push(*target);
            }
        }
    }
    if visited == graph.len() {
        Ok(())
    } else {
        Err(FixtureFailure::InvalidReferences)
    }
}
fn orchestration_references(s: &OrchestrationSession) -> Result<usize, FixtureFailure> {
    s.validate()
        .map_err(|_| FixtureFailure::InvalidReferences)?;
    unique(s.generations.iter().map(|g| g.id.as_str()))?;
    unique(s.tasks.iter().map(|t| t.id.as_str()))?;
    unique(s.reports.iter().map(|r| r.id.as_str()))?;
    unique(s.commands.iter().map(|c| c.id.as_str()))?;
    unique(s.coordinator_notifications.iter().map(|n| n.id.as_str()))?;
    let nodes: HashSet<_> = s.nodes.iter().map(|n| n.id.as_str()).collect();
    let generations: HashSet<_> = s.generations.iter().map(|g| g.id.as_str()).collect();
    let tasks: HashSet<_> = s.tasks.iter().map(|t| t.id.as_str()).collect();
    let node_by_id: HashMap<_, _> = s.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let task_by_id: HashMap<_, _> = s.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    let report_by_id: HashMap<_, _> = s.reports.iter().map(|r| (r.id.as_str(), r)).collect();
    let own_report = |id: &str, task: &str| report_by_id.get(id).is_some_and(|r| r.task_id == task);
    // Only delegateGoal creates Main-assigned root tasks. Its retained replay
    // record proves the origin; generation may differ after a later handoff.
    let delegated_roots: HashSet<_> = s
        .idempotency_records
        .iter()
        .filter(|r| r.operation == "delegateGoal")
        .filter_map(|r| r.result_ref.split('|').next())
        .collect();
    let valid = optional_exists(&s.active_coordinator_generation_id, &generations)
        && s.nodes.iter().all(|n| {
            if n.id == s.main_node_id {
                return n.assigned_task_id.is_none();
            }
            n.assigned_task_id.as_deref().is_none_or(|task| {
                task_by_id
                    .get(task)
                    .is_some_and(|t| t.assigned_node_id.as_deref() == Some(n.id.as_str()))
            })
        })
        && s.generations.iter().all(|g| {
            g.main_node_id == s.main_node_id
                && nodes.contains(g.main_node_id.as_str())
                && optional_exists(&g.previous_generation_id, &generations)
                && optional_exists(&g.successor_generation_id, &generations)
        })
        && s.tasks.iter().all(|t| {
            generations.contains(t.coordinator_generation_id.as_str())
                && optional_exists(&t.parent_task_id, &tasks)
                && t.assigned_node_id.as_deref().is_none_or(|node| {
                    node_by_id.get(node).is_some_and(|n| {
                        // Original delegateGoal assigns root tasks to Main
                        // without its exclusive child assigned_task_id slot.
                        if n.id == s.main_node_id {
                            t.parent_task_id.is_none() && delegated_roots.contains(t.id.as_str())
                        } else {
                            n.assigned_task_id.as_deref() == Some(t.id.as_str())
                        }
                    })
                })
                && t.latest_result_report_id.as_deref().is_none_or(|id| {
                    report_by_id.get(id).is_some_and(|r| {
                        r.task_id == t.id
                            && r.report_type
                                == crate::domain::agent_orchestration::TaskReportType::Result
                    })
                })
                && t.failure.as_ref().is_none_or(|failure| {
                    failure
                        .partial_result_report_ids
                        .iter()
                        .all(|id| own_report(id, &t.id))
                })
                && t.dependency_task_ids
                    .iter()
                    .all(|id| tasks.contains(id.as_str()))
        })
        && s.reports.iter().all(|r| {
            tasks.contains(r.task_id.as_str())
                && nodes.contains(r.reporter_node_id.as_str())
                && !r.summary.trim().is_empty()
                && r.progress_percent.is_none_or(|p| p <= 100)
                && r.confidence.is_none_or(|c| (0.0..=1.0).contains(&c))
                && r.artifact_refs.iter().all(|a| {
                    // Same lexical rule as validate_for_workspace, but external
                    // Git presence/symlinks are deferred rather than probed.
                    a.kind != crate::domain::agent_orchestration::ArtifactKind::File || {
                        let path = std::path::Path::new(&a.uri);
                        !path.is_absolute()
                            && !path.components().any(|c| {
                                matches!(
                                    c,
                                    std::path::Component::ParentDir
                                        | std::path::Component::RootDir
                                        | std::path::Component::Prefix(_)
                                )
                            })
                    }
                })
        })
        && s.commands.iter().all(|c| {
            tasks.contains(c.task_id.as_str())
                && nodes.contains(c.node_id.as_str())
                && (c.kind != crate::domain::agent_orchestration::TaskCommandKind::InputResponse
                    || c.input_report_id.as_deref().is_some_and(|id| {
                        report_by_id.get(id).is_some_and(|r| {
                            r.task_id == c.task_id
                            && r.report_type
                                == crate::domain::agent_orchestration::TaskReportType::InputRequest
                        })
                    }))
        })
        && s.coordinator_notifications.iter().all(|n| {
            tasks.contains(n.task_id.as_str())
                && report_by_id
                    .get(n.report_id.as_str())
                    .is_some_and(|r| r.task_id == n.task_id && r.report_type == n.report_type)
                && generations.contains(n.generation_id.as_str())
        });
    if !valid {
        return Err(FixtureFailure::InvalidReferences);
    }
    acyclic(s.tasks.iter().map(|t| {
        (
            t.id.as_str(),
            t.parent_task_id.as_deref().into_iter().collect(),
        )
    }))?;
    acyclic(s.tasks.iter().map(|t| {
        (
            t.id.as_str(),
            t.dependency_task_ids.iter().map(String::as_str).collect(),
        )
    }))?;
    acyclic(s.generations.iter().map(|g| {
        (
            g.id.as_str(),
            g.previous_generation_id.as_deref().into_iter().collect(),
        )
    }))?;
    acyclic(s.generations.iter().map(|g| {
        (
            g.id.as_str(),
            g.successor_generation_id.as_deref().into_iter().collect(),
        )
    }))?;
    replay_references(s, &nodes, &tasks, &generations)
}
fn distinct<T: Eq + std::hash::Hash>(items: impl Iterator<Item = T>) -> Result<(), FixtureFailure> {
    let mut seen = HashSet::new();
    if items.into_iter().any(|item| !seen.insert(item)) {
        Err(FixtureFailure::InvalidReferences)
    } else {
        Ok(())
    }
}
fn replay_references(
    s: &OrchestrationSession,
    nodes: &HashSet<&str>,
    tasks: &HashSet<&str>,
    generations: &HashSet<&str>,
) -> Result<usize, FixtureFailure> {
    // Request ids use the original global-within-session namespace. Empty user
    // request ids were accepted by the original API, so only duplicates fail.
    distinct(s.reports.iter().map(|r| r.request_id.as_str()))?;
    distinct(s.commands.iter().map(|c| c.request_id.as_str()))?;
    distinct(s.idempotency_records.iter().map(|r| {
        (
            r.actor_key.as_str(),
            r.operation.as_str(),
            r.request_id.as_str(),
        )
    }))?;
    unique(s.dispatches.iter().map(|d| d.id.as_str()))?;
    let dispatches: HashSet<_> = s.dispatches.iter().map(|d| d.id.as_str()).collect();
    for dispatch in &s.dispatches {
        unique(dispatch.targets.iter().map(|t| t.panel_id.as_str()))?;
        unique(dispatch.targets.iter().map(|t| t.request_id.as_str()))?;
        if dispatch.targets.is_empty()
            || dispatch.message.trim().is_empty()
            || dispatch.message.len() > crate::domain::agent_orchestration::MAX_PROMPT_BYTES
            || dispatch
                .targets
                .iter()
                .any(|t| !nodes.contains(t.panel_id.as_str()))
        {
            return Err(FixtureFailure::InvalidReferences);
        }
        // Historical target runs need not equal the node's current run.
    }
    let mut unsupported = 0;
    for record in &s.idempotency_records {
        let valid = match record.operation.as_str() {
            "bindMainRun" => generations.contains(record.result_ref.as_str()),
            "createChildTask" => record
                .result_ref
                .split_once('|')
                .is_some_and(|(task, node)| {
                    tasks.contains(task)
                        && nodes.contains(node)
                        && generations.contains(record.actor_key.as_str())
                }),
            "delegateGoal" => {
                let mut parts = record.result_ref.split('|');
                match (parts.next(), parts.next(), parts.next(), parts.next()) {
                    (Some(task), Some(generation), Some(dispatch), None) => {
                        tasks.contains(task)
                            && generations.contains(generation)
                            && dispatches.contains(dispatch)
                    }
                    _ => false,
                }
            }
            "setPresentation" => nodes.contains(record.result_ref.as_str()),
            "dispatchPrompt" => dispatches.contains(record.result_ref.as_str()),
            "respondInput" | "cancelTask" | "retryTask" => {
                tasks.contains(record.result_ref.as_str())
            }
            _ => {
                unsupported += 1;
                true
            }
        };
        if !valid {
            return Err(FixtureFailure::InvalidReferences);
        }
        // Retained create/delegate results refer to their original node and
        // generation, which may differ after reassignment/handoff.
    }
    Ok(unsupported)
}
pub(super) fn inspect_json_shape(bytes: &[u8]) -> Result<(), FixtureFailure> {
    if bytes.len() > 1024 * 1024 {
        return Err(FixtureFailure::QuotaExceeded);
    }
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    let mut budget = Budget {
        nodes: 0,
        quota_exceeded: false,
    };
    let shape = JsonShape {
        budget: &mut budget,
        depth: 0,
    }
    .deserialize(&mut parser);
    shape.map_err(|_| {
        if budget.quota_exceeded {
            FixtureFailure::QuotaExceeded
        } else {
            FixtureFailure::InvalidJson
        }
    })?;
    parser.end().map_err(|_| FixtureFailure::InvalidJson)?;
    Ok(())
}
/// Borrowed, immutable test bytes. This reports original parser shape, default
/// behavior and selected references; no JSON filesystem adapter/recovery runs.
/// Whole-fixture1MiB/nodes8192/depth32/member128/string256KiB limits bound the
/// fixture workload, not a measured semantic-stage heap or production latency.
pub fn inspect_json_fixture(
    id: StoreId,
    bytes: Option<&[u8]>,
) -> Result<JsonFixtureReport, FixtureFailure> {
    if id == StoreId::Ledger {
        return Err(FixtureFailure::InvalidJson);
    }
    let Some(bytes) = bytes else {
        return Ok(JsonFixtureReport {
            orchestration_reader_adjustments: 0,
            native_reader_adjustments: 0,
            unsupported_replay_records: 0,
            ignored_member_values: 0,
            settings_policy: (id == StoreId::AgentRunSettings).then(SettingsFixtureAudit::default),
            records: usize::from(id == StoreId::Appearance),
            font_size_step: if id == StoreId::Appearance {
                Some(0)
            } else {
                None
            },
        });
    };
    inspect_json_shape(bytes)?;
    let mut native_reader_adjustments = 0;
    let mut orchestration_reader_adjustments = 0;
    let mut unsupported_replay_records = 0;
    let mut settings_policy = None;
    let mut ignored_member_values = 0;
    let records = match id {
        StoreId::Projects => {
            let rows: Vec<Project> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.id.as_str()))?;
            rows.len()
        }
        StoreId::SavedPrompts => {
            let rows: Vec<SavedPrompt> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.id.as_str()))?;
            rows.len()
        }
        StoreId::Goals => {
            let rows: Vec<ThreadGoal> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.working_directory.as_str()))?;
            rows.len()
        }
        StoreId::AgentRunSettings => {
            let rows: Vec<AgentRunSettings> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.working_directory.as_str()))?;
            settings_policy = Some(super::settings_policy::inspect(&rows));
            rows.len()
        }
        StoreId::AcpSessions => {
            let rows: Vec<AcpSessionRecord> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.run_id.as_str()))?;
            rows.len()
        }
        StoreId::OrchestrationSessions => {
            let rows: Vec<OrchestrationSession> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.id.as_str()))?;
            for session in &rows {
                if session.schema_version
                    > crate::domain::agent_orchestration::ORCHESTRATION_SCHEMA_VERSION
                {
                    return Err(FixtureFailure::UnsupportedSchema);
                }
                // Mirror read_all's deterministic clone transformation only.
                // Never call its recovery/write adapter on an archive source.
                orchestration_reader_adjustments += usize::from(
                    session.schema_version
                        != crate::domain::agent_orchestration::ORCHESTRATION_SCHEMA_VERSION,
                );
                orchestration_reader_adjustments += session.coordinator_notifications.iter()
                    .filter(|n| n.status == crate::domain::agent_orchestration::CoordinatorNotificationStatus::Accepted).count();
                unsupported_replay_records += orchestration_references(session)?;
            }
            rows.len()
        }
        StoreId::Appearance => {
            let row: Appearance =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            // Original is_canonical compares parsed Value with serialized prefs,
            // not just the normalized scalar. Missing fields and extra legacy
            // members also cause a deterministic read-time rewrite. Workload
            // preflight already passed; this semantic Value allocation is not a
            // measured parser/semantic heap guarantee. Never rewrite owner bytes.
            let stored: serde_json::Value = typed(bytes)?;
            let font_size_step = if (-2..=2).contains(&row.font_size_step) {
                row.font_size_step
            } else {
                0
            };
            let canonical = serde_json::to_value(Appearance { font_size_step })
                .map_err(|_| FixtureFailure::InvalidJson)?;
            return Ok(JsonFixtureReport {
                orchestration_reader_adjustments: 0,
                native_reader_adjustments: usize::from(stored != canonical),
                records: 1,
                ignored_member_values,
                unsupported_replay_records: 0,
                settings_policy: None,
                font_size_step: Some(font_size_step),
            });
        }
        StoreId::SessionWindows => {
            let rows: Vec<Window> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.working_directory.as_str()))?; // Type-check all original scalar fields without normalization or writes.
            for r in &rows {
                // save_bounds trims the key and ignores zero-sized input; get/
                // monitor-fit can still read old geometry. Preserve, don't drop.
                native_reader_adjustments += usize::from(
                    r.working_directory != r.working_directory.trim()
                        || r.width == 0
                        || r.height == 0,
                );
                let _ = (r.x, r.y);
            }
            rows.len()
        }
        StoreId::WorkspaceLayouts => {
            let rows: Vec<Layout> =
                super::fixture_deserialization::parse(bytes, &mut ignored_member_values)
                    .map_err(|_| FixtureFailure::InvalidJson)?;
            unique(rows.iter().map(|r| r.working_directory.as_str()))?;
            for r in &rows {
                // Exact normalize_layout pure conditions; no merge/write/fit.
                native_reader_adjustments += usize::from(
                    r.working_directory != r.working_directory.trim()
                        || r.outer_panel_width_px == Some(0)
                        || r.panel_widths_px
                            .iter()
                            .any(|(k, w)| k.trim().is_empty() || *w == 0),
                );
            }
            rows.len()
        }
        StoreId::Ledger => return Err(FixtureFailure::InvalidJson),
    };
    Ok(JsonFixtureReport {
        orchestration_reader_adjustments,
        native_reader_adjustments,
        unsupported_replay_records,
        ignored_member_values,
        settings_policy,
        records,
        font_size_step: None,
    })
}

/// Stored lifecycle signals only: Active does not prove a process is alive,
/// Retained does not prove it is dead, and Starting may precede ACP persistence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RunReferenceLifecycle {
    Retained,
    Active,
    Starting,
}
impl RunReferenceLifecycle {
    fn index(self) -> usize {
        match self {
            Self::Retained => 0,
            Self::Active => 1,
            Self::Starting => 2,
        }
    }
}
/// Cross-store evidence classification, not semantic/idle/restore admission.
#[derive(Debug, Default)]
pub struct RunReferenceAudit {
    matched_workspace: usize,
    different_workspace: usize,
    unscoped: usize,
    missing_record: usize,
    lifecycle_references: [usize; 3],
    missing_for_lifecycle: [usize; 3],
    pending_commands: usize,
    stale_pending_commands: usize,
    pending_notifications: usize,
    legacy_accepted_notifications: usize,
}
impl RunReferenceAudit {
    pub fn matched_workspace(&self) -> usize {
        self.matched_workspace
    }
    pub fn different_workspace(&self) -> usize {
        self.different_workspace
    }
    pub fn unscoped(&self) -> usize {
        self.unscoped
    }
    pub fn missing_record(&self) -> usize {
        self.missing_record
    }
    pub fn lifecycle_references(&self, lifecycle: RunReferenceLifecycle) -> usize {
        self.lifecycle_references[lifecycle.index()]
    }
    pub fn missing_for_lifecycle(&self, lifecycle: RunReferenceLifecycle) -> usize {
        self.missing_for_lifecycle[lifecycle.index()]
    }
    pub fn pending_commands(&self) -> usize {
        self.pending_commands
    }
    pub fn stale_pending_commands(&self) -> usize {
        self.stale_pending_commands
    }
    pub fn pending_notifications(&self) -> usize {
        self.pending_notifications
    }
    pub fn legacy_accepted_notifications(&self) -> usize {
        self.legacy_accepted_notifications
    }
}
pub(super) fn audit_run_references(
    acp_bytes: Option<&[u8]>,
    orchestration_bytes: Option<&[u8]>,
) -> Result<RunReferenceAudit, FixtureFailure> {
    use crate::domain::agent_orchestration::{
        CoordinatorGenerationStatus, CoordinatorNotificationStatus, ExecutionStatus,
        TaskCommandStatus,
    };
    use RunReferenceLifecycle::{Active, Retained, Starting};
    // Both bodies have passed bounded original schema and reference checks.
    let acp: Vec<AcpSessionRecord> = acp_bytes.map(typed).transpose()?.unwrap_or_default();
    let sessions: Vec<OrchestrationSession> = orchestration_bytes
        .map(typed)
        .transpose()?
        .unwrap_or_default();
    let records: HashMap<_, _> = acp.iter().map(|r| (r.run_id.as_str(), r)).collect();
    let mut result = RunReferenceAudit::default();
    for session in &sessions {
        let mut runs: HashMap<&str, RunReferenceLifecycle> = HashMap::new();
        {
            let mut add = |run, lifecycle| {
                runs.entry(run)
                    .and_modify(|old| *old = (*old).max(lifecycle))
                    .or_insert(lifecycle);
            };
            for node in &session.nodes {
                if let Some(run) = node.current_run_id.as_deref() {
                    add(
                        run,
                        match node.execution_status {
                            ExecutionStatus::Starting => Starting,
                            ExecutionStatus::Active => Active,
                            _ => Retained,
                        },
                    );
                }
            }
            for generation in &session.generations {
                add(
                    generation.run_id.as_str(),
                    if generation.status == CoordinatorGenerationStatus::Active {
                        Active
                    } else {
                        Retained
                    },
                );
            }
            for report in &session.reports {
                add(report.reporter_run_id.as_str(), Retained);
            }
            for command in &session.commands {
                add(command.run_id.as_str(), Retained);
            }
            for notification in &session.coordinator_notifications {
                if let Some(run) = notification.main_run_id.as_deref() {
                    add(run, Retained);
                }
            }
            for target in session.dispatches.iter().flat_map(|d| &d.targets) {
                if let Some(run) = target.run_id.as_deref() {
                    add(run, Retained);
                }
            }
        }
        for (run, lifecycle) in runs {
            result.lifecycle_references[lifecycle.index()] += 1;
            match records.get(run) {
                Some(record) if record.workspace_id.as_deref() == Some(session.id.as_str()) => {
                    result.matched_workspace += 1
                }
                Some(record) if record.workspace_id.is_some() => result.different_workspace += 1,
                Some(_) => result.unscoped += 1,
                None => {
                    result.missing_record += 1;
                    result.missing_for_lifecycle[lifecycle.index()] += 1;
                }
            }
        }
        let tasks: HashMap<_, _> = session.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let nodes: HashMap<_, _> = session.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        for command in session.commands.iter().filter(|c| {
            matches!(
                c.status,
                TaskCommandStatus::Pending | TaskCommandStatus::Dispatching
            )
        }) {
            result.pending_commands += 1;
            let task = tasks
                .get(command.task_id.as_str())
                .ok_or(FixtureFailure::InvalidReferences)?;
            let node = nodes
                .get(command.node_id.as_str())
                .ok_or(FixtureFailure::InvalidReferences)?;
            if command.assert_current_binding(task, node).is_err() {
                result.stale_pending_commands += 1;
            }
        }
        for notification in &session.coordinator_notifications {
            match notification.status {
                CoordinatorNotificationStatus::Pending
                | CoordinatorNotificationStatus::Dispatching => result.pending_notifications += 1,
                CoordinatorNotificationStatus::Accepted => {
                    result.legacy_accepted_notifications += 1
                }
                _ => {}
            }
        }
    }
    // Pending/stale/legacy records are preserved for explicit future admission
    // and recovery policy. This inspection never cancels, retries, or bootstraps.
    Ok(result)
}
