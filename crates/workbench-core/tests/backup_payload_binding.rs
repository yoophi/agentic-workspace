//! Ownership/hash binding only; no semantic/restore capability or DB open.
use serde_json::json;
use sha2::{Digest, Sha256};
use workbench_core::{
    application::backup_verification::{ArchiveDecoder, StructuralArchive},
    domain::backup::{ManifestLimits, StoreId},
    infrastructure::backup::{
        fixture_payloads::ImmutableFixturePayloads, schema_verifier::FixtureFailure,
    },
};
fn structural(absent_projects: bool) -> StructuralArchive {
    let payload = b"fixture-data";
    let hash = format!("{:x}", Sha256::digest(payload));
    let manifest=serde_json::to_vec(&json!({"format_version":1,"source":"current-generation","producer":{"artifact":"fixture","protocol_revision":"v1","storage_schema":3},"snapshot":{"id":"fixture","server_epoch":"fixture","ledger_cursor":0},"stores":StoreId::ALL.iter().map(|id|json!({"id":id,"projection":{"kind":match id {StoreId::AgentRunSettings=>"agent-env-excluded",StoreId::Ledger=>"typed-ledger-env-excluded",_=>"private-metadata"},"omitted_values":0,"requires_reconfiguration":false},"payload":if *id==StoreId::Projects && absent_projects {json!({"state":"absent"})}else {json!({"state":"present","bytes":payload.len(),"sha256":hash,"schema":if *id==StoreId::Ledger{3}else{0}})}})).collect::<Vec<_>>() })).unwrap();
    let mut bytes = b"AWBKP001".to_vec();
    bytes.extend((manifest.len() as u64).to_le_bytes());
    bytes.extend(&manifest);
    for i in 0..10u8 {
        if i == 0 && absent_projects {
            continue;
        }
        bytes.push(i);
        bytes.extend((payload.len() as u64).to_le_bytes());
        bytes.extend(payload);
    }
    let mut decoder = ArchiveDecoder::new(ManifestLimits::default()).unwrap();
    decoder.push(&bytes, false, |_, _| Ok(())).unwrap();
    decoder.finish().unwrap()
}
fn bodies() -> [Option<Box<[u8]>>; 10] {
    std::array::from_fn(|_| Some(b"fixture-data".to_vec().into_boxed_slice()))
}
#[test]
fn moved_owned_payloads_are_bound_to_structural_digest_without_semantic_promotion() {
    let structural = structural(false);
    let digest = structural.digest();
    let checked = ImmutableFixturePayloads::bind(structural, bodies(), 120).unwrap();
    assert_eq!(checked.structural().digest(), digest);
    assert_eq!(
        checked.payload(StoreId::Projects),
        Some(&b"fixture-data"[..])
    );
    assert_eq!(checked.retained_bytes(), 120);
    assert!(!format!("{checked:?}").contains("fixture-data"));
}
#[test]
fn wrong_length_or_same_length_wrong_bytes_cannot_bind() {
    for payload in [b"short".to_vec(), b"fixture-DATA".to_vec()] {
        let mut bodies = bodies();
        bodies[0] = Some(payload.into_boxed_slice());
        assert_eq!(
            ImmutableFixturePayloads::bind(structural(false), bodies, 120).unwrap_err(),
            FixtureFailure::PayloadMismatch
        );
    }
}
#[test]
fn presence_bijection_and_retained_byte_quota_are_exact() {
    let mut payloads = bodies();
    payloads[0] = None;
    assert_eq!(
        ImmutableFixturePayloads::bind(structural(false), payloads, 120).unwrap_err(),
        FixtureFailure::PayloadMismatch
    );
    assert_eq!(
        ImmutableFixturePayloads::bind(structural(true), bodies(), 120).unwrap_err(),
        FixtureFailure::PayloadMismatch
    );
    let mut payloads = bodies();
    payloads[0] = None;
    assert_eq!(
        ImmutableFixturePayloads::bind(structural(true), payloads, 108)
            .unwrap()
            .retained_bytes(),
        108
    );
    assert_eq!(
        ImmutableFixturePayloads::bind(structural(false), bodies(), 119).unwrap_err(),
        FixtureFailure::QuotaExceeded
    );
    assert_eq!(
        ImmutableFixturePayloads::bind(structural(false), bodies(), 0).unwrap_err(),
        FixtureFailure::InvalidLimits
    );
}
