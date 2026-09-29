//! Manifest wire decoding belongs to application; domain holds only typed data.
use crate::domain::backup::{
    CheckedManifest, DeclaredPayload, DeclaredStore, ManifestFailure, ManifestLimits,
    ProducerDescription, Projection, ProjectionDescription, ProjectionKind, SnapshotDescription,
    SnapshotSource, StoreId,
};
use serde::Deserialize;

// All valid manifest keys fit 64 bytes and string values fit 128 bytes.
// Check borrowed strings before derived unknown-field/variant diagnostics can
// format an attacker-sized name. The visitor retains no JSON Content/Value.
struct ManifestStrings;
impl<'de> serde::de::DeserializeSeed<'de> for ManifestStrings {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> serde::de::Visitor<'de> for ManifestStrings {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bounded manifest strings")
    }
    fn visit_unit<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<(), E> {
        if text.len() > 128 {
            Err(E::custom("invalid manifest string length"))
        } else {
            Ok(())
        }
    }
    fn visit_seq<S: serde::de::SeqAccess<'de>>(self, mut seq: S) -> Result<(), S::Error> {
        while seq.next_element_seed(ManifestStrings)?.is_some() {}
        Ok(())
    }
    fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<(), M::Error> {
        while map.next_key::<ManifestKey>()?.is_some() {
            map.next_value_seed(ManifestStrings)?;
        }
        Ok(())
    }
}
struct ManifestKey;
impl<'de> Deserialize<'de> for ManifestKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Key;
        impl serde::de::Visitor<'_> for Key {
            type Value = ManifestKey;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("bounded manifest key")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<ManifestKey, E> {
                if text.len() > 64 {
                    Err(E::custom("invalid manifest key length"))
                } else {
                    Ok(ManifestKey)
                }
            }
        }
        d.deserialize_str(Key)
    }
}
fn check_manifest_strings(bytes: &[u8]) -> Result<(), ManifestFailure> {
    use serde::de::DeserializeSeed;
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    ManifestStrings
        .deserialize(&mut parser)
        .map_err(|_| ManifestFailure::InvalidManifest)?;
    parser.end().map_err(|_| ManifestFailure::InvalidManifest)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    format_version: u32,
    source: SnapshotSource,
    producer: ProducerDescription,
    snapshot: SnapshotDescription,
    stores: [RawStore; 10],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStore {
    id: StoreId,
    revision: Option<u64>,
    projection: ProjectionDescription,
    payload: RawPayload,
}
// Custom streaming map avoids internally tagged serde Content buffering. A
// state-last payload is checked without storing unrelated/nested values.
enum RawPayload {
    Absent,
    Present {
        bytes: u64,
        sha256: [u8; 32],
        schema: u32,
    },
}
impl<'de> Deserialize<'de> for RawPayload {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{self, MapAccess, Visitor};
        struct Payload;
        impl<'de> Visitor<'de> for Payload {
            type Value = RawPayload;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("strict payload description")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<RawPayload, M::Error> {
                let mut seen = 0u8;
                let (mut state, mut bytes, mut hash, mut schema) = (None, None, None, None);
                while let Some(key) = map.next_key::<PayloadField>()? {
                    let bit = match key {
                        PayloadField::State => 1,
                        PayloadField::Bytes => 2,
                        PayloadField::Hash => 4,
                        PayloadField::Schema => 8,
                    };
                    if seen & bit != 0 {
                        return Err(de::Error::custom("duplicate payload member"));
                    }
                    seen |= bit;
                    match key {
                        PayloadField::State => state = Some(map.next_value::<PayloadState>()?),
                        PayloadField::Bytes => bytes = Some(map.next_value::<u64>()?),
                        PayloadField::Hash => hash = Some(map.next_value::<HashDescription>()?.0),
                        PayloadField::Schema => schema = Some(map.next_value::<u32>()?),
                    }
                }
                match state {
                    Some(PayloadState::Absent) if seen == 1 => Ok(RawPayload::Absent),
                    Some(PayloadState::Present) if seen == 15 => Ok(RawPayload::Present {
                        bytes: bytes.ok_or_else(|| de::Error::custom("missing payload length"))?,
                        sha256: hash.ok_or_else(|| de::Error::custom("missing payload hash"))?,
                        schema: schema
                            .ok_or_else(|| de::Error::custom("missing payload schema"))?,
                    }),
                    _ => Err(de::Error::custom("invalid payload members")),
                }
            }
        }
        deserializer.deserialize_map(Payload)
    }
}
enum PayloadField {
    State,
    Bytes,
    Hash,
    Schema,
}
impl<'de> Deserialize<'de> for PayloadField {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Keys;
        impl serde::de::Visitor<'_> for Keys {
            type Value = PayloadField;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("known payload member")
            }
            fn visit_str<E: serde::de::Error>(self, key: &str) -> Result<PayloadField, E> {
                match key {
                    "state" => Ok(PayloadField::State),
                    "bytes" => Ok(PayloadField::Bytes),
                    "sha256" => Ok(PayloadField::Hash),
                    "schema" => Ok(PayloadField::Schema),
                    _ => Err(E::custom("unknown payload member")),
                }
            }
        }
        deserializer.deserialize_identifier(Keys)
    }
}
enum PayloadState {
    Absent,
    Present,
}
impl<'de> Deserialize<'de> for PayloadState {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct States;
        impl serde::de::Visitor<'_> for States {
            type Value = PayloadState;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("payload state")
            }
            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<PayloadState, E> {
                match value {
                    "absent" => Ok(PayloadState::Absent),
                    "present" => Ok(PayloadState::Present),
                    _ => Err(E::custom("invalid payload state")),
                }
            }
        }
        deserializer.deserialize_str(States)
    }
}
struct HashDescription([u8; 32]);
impl<'de> Deserialize<'de> for HashDescription {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Hash;
        impl serde::de::Visitor<'_> for Hash {
            type Value = HashDescription;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("lowercase SHA256 digest")
            }
            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<HashDescription, E> {
                parse_hash(value)
                    .map(HashDescription)
                    .map_err(|_| E::custom("invalid payload digest"))
            }
        }
        deserializer.deserialize_str(Hash)
    }
}

impl CheckedManifest {
    pub fn parse(bytes: &[u8], limits: ManifestLimits) -> Result<Self, ManifestFailure> {
        if bytes.len() > limits.manifest_bytes {
            return Err(ManifestFailure::QuotaExceeded);
        }
        check_manifest_strings(bytes)?;
        // Fixed ten-entry array avoids unbounded Vec growth for tiny records.
        // serde errors are intentionally discarded: member names/values may be private.
        let raw: RawManifest =
            serde_json::from_slice(bytes).map_err(|_| ManifestFailure::InvalidManifest)?;
        if raw.format_version != 1 {
            return Err(ManifestFailure::UnsupportedVersion);
        }
        if !valid_label(&raw.producer.artifact, 64)
            || !valid_label(&raw.producer.protocol_revision, 64)
            || !valid_label(&raw.snapshot.id, 128)
            || !valid_label(&raw.snapshot.server_epoch, 128)
        {
            return Err(ManifestFailure::InvalidManifest);
        }
        if raw.producer.storage_schema > 3 {
            return Err(ManifestFailure::UnsupportedSchema);
        }
        let mut seen = std::collections::HashSet::new();
        let mut total = 0u64;
        let mut stores = [DeclaredStore {
            id: StoreId::Projects,
            payload: DeclaredPayload::Absent,
            revision: None,
            projection: ProjectionDescription {
                kind: ProjectionKind::PrivateMetadata,
                omitted_values: 0,
                requires_reconfiguration: false,
            },
        }; 10];
        for (index, store) in raw.stores.into_iter().enumerate() {
            if !seen.insert(store.id) {
                return Err(ManifestFailure::DuplicateStore);
            }
            if store.id != StoreId::ALL[index] {
                return Err(ManifestFailure::InvalidManifest);
            }
            let expected = match store.id.descriptor().projection {
                Projection::PrivateMetadata => ProjectionKind::PrivateMetadata,
                Projection::AgentSettings => ProjectionKind::AgentEnvExcluded,
                Projection::TypedLedgerResults => ProjectionKind::TypedLedgerEnvExcluded,
            };
            if store.projection.kind != expected
                || store.projection.requires_reconfiguration
                    != (store.projection.omitted_values > 0)
                || (expected == ProjectionKind::PrivateMetadata
                    && store.projection.omitted_values != 0)
            {
                return Err(ManifestFailure::InvalidManifest);
            }
            let payload = match store.payload {
                RawPayload::Absent => {
                    if store.id == StoreId::Ledger
                        && matches!(raw.source, SnapshotSource::CurrentGeneration)
                    {
                        return Err(ManifestFailure::MissingLedger);
                    }
                    DeclaredPayload::Absent
                }
                RawPayload::Present {
                    bytes,
                    sha256,
                    schema,
                } => {
                    if bytes > limits.store_bytes {
                        return Err(ManifestFailure::QuotaExceeded);
                    }
                    total = total
                        .checked_add(bytes)
                        .ok_or(ManifestFailure::LengthOverflow)?;
                    if total > limits.total_bytes {
                        return Err(ManifestFailure::QuotaExceeded);
                    }
                    let supported = if store.id == StoreId::Ledger {
                        schema == 3
                            || (matches!(raw.source, SnapshotSource::LegacyImport)
                                && (1..=2).contains(&schema))
                    } else {
                        schema == 0
                    };
                    if !supported {
                        return Err(ManifestFailure::UnsupportedSchema);
                    }
                    DeclaredPayload::Present {
                        bytes,
                        sha256,
                        schema,
                    }
                }
            };
            stores[index] = DeclaredStore {
                id: store.id,
                payload,
                revision: store.revision,
                projection: store.projection,
            };
        }
        Ok(Self {
            source: raw.source,
            producer: raw.producer,
            snapshot: raw.snapshot,
            stores,
            total,
        })
    }
}
fn valid_label(label: &str, max: usize) -> bool {
    !label.is_empty()
        && label.len() <= max
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_')
}
fn parse_hash(text: &str) -> Result<[u8; 32], ManifestFailure> {
    if text.len() != 64 {
        return Err(ManifestFailure::InvalidManifest);
    }
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }
    let mut hash = [0; 32];
    for (slot, pair) in hash.iter_mut().zip(text.as_bytes().as_chunks::<2>().0) {
        *slot = nibble(pair[0]).ok_or(ManifestFailure::InvalidManifest)? * 16
            + nibble(pair[1]).ok_or(ManifestFailure::InvalidManifest)?;
    }
    Ok(hash)
}
