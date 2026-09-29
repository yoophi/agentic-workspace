//! Manifest checks do not establish source consistency, sanitized bytes, or restore admission.
use serde_json::{json, Value};
use workbench_core::domain::backup::{CheckedManifest, ManifestFailure, ManifestLimits, StoreId};

fn manifest() -> Value {
    json!({"format_version":1,"source":"current-generation","producer":{"artifact":"fixture-v1","protocol_revision":"fixture-protocol","storage_schema":3},"snapshot":{"id":"fixture-epoch","server_epoch":"fixture-server","ledger_cursor":0},
        "stores":StoreId::ALL.iter().map(|id| json!({"id":id,"revision":null,"projection":{"kind":match id {StoreId::AgentRunSettings=>"agent-env-excluded",StoreId::Ledger=>"typed-ledger-env-excluded",_=>"private-metadata"},"omitted_values":0,"requires_reconfiguration":false},"payload":{"state":"present","bytes":0,"sha256":"0".repeat(64),"schema":if *id==StoreId::Ledger {3}else{0}}})).collect::<Vec<_>>()})
}
fn parse(value: Value) -> Result<CheckedManifest, ManifestFailure> {
    CheckedManifest::parse(
        &serde_json::to_vec(&value).unwrap(),
        ManifestLimits::default(),
    )
}
#[test]
fn manifest_is_only_a_checked_description_not_a_restore_capability() {
    let checked = parse(manifest()).unwrap();
    assert_eq!(checked.stores().len(), 10);
    assert_eq!(checked.total_payload_bytes(), 0);
    assert!(!format!("{checked:?}").contains("fixture-epoch"));
}
#[test]
fn closed_inventory_duplicate_unknown_and_missing_members_are_rejected() {
    let mut v = manifest();
    v["stores"][1] = v["stores"][0].clone();
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::DuplicateStore);
    let mut v = manifest();
    v["stores"][0]["id"] = json!("../outside");
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::InvalidManifest);
    let mut v = manifest();
    v["stores"].as_array_mut().unwrap().pop();
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::InvalidManifest);
    let mut v = manifest();
    v["unknown"] = json!(true);
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::InvalidManifest);
}
#[test]
fn current_ledger_presence_and_legacy_schema_are_distinct() {
    let mut v = manifest();
    v["stores"][6]["payload"] = json!({"state":"absent"});
    assert_eq!(
        parse(v.clone()).unwrap_err(),
        ManifestFailure::MissingLedger
    );
    v["source"] = json!("legacy-import");
    assert!(parse(v).is_ok());
    let mut v = manifest();
    v["stores"][6]["payload"]["schema"] = json!(2);
    assert_eq!(
        parse(v.clone()).unwrap_err(),
        ManifestFailure::UnsupportedSchema
    );
    v["source"] = json!("legacy-import");
    assert!(parse(v).is_ok());
    let mut v = manifest();
    v["stores"][6]["payload"]["schema"] = json!(4);
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::UnsupportedSchema);
}
#[test]
fn quotas_and_declared_length_overflow_fail_without_partial_success() {
    let mut v = manifest();
    v["stores"][0]["payload"]["bytes"] = json!(128 * 1024 * 1024 + 1u64);
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::QuotaExceeded);
    let bytes = serde_json::to_vec(&manifest()).unwrap();
    let limits =
        ManifestLimits::new(bytes.len() - 1, 128 * 1024 * 1024, 1024 * 1024 * 1024).unwrap();
    assert_eq!(
        CheckedManifest::parse(&bytes, limits).unwrap_err(),
        ManifestFailure::QuotaExceeded
    );
    assert_eq!(
        ManifestLimits::new(usize::MAX, 1, 1).unwrap_err(),
        ManifestFailure::InvalidLimits
    );
    assert_eq!(
        ManifestLimits::new(0, 1, 1).unwrap_err(),
        ManifestFailure::InvalidLimits
    );
    let mut v = manifest();
    v["stores"][0]["payload"]["bytes"] = json!(u64::MAX);
    v["stores"][1]["payload"]["bytes"] = json!(1);
    let limits = ManifestLimits::new(1024 * 1024, u64::MAX, u64::MAX).unwrap();
    assert_eq!(
        CheckedManifest::parse(&serde_json::to_vec(&v).unwrap(), limits).unwrap_err(),
        ManifestFailure::LengthOverflow
    );
}
#[test]
fn invalid_digest_version_schema_and_duplicate_json_fields_are_fatal() {
    let mut v = manifest();
    v["stores"][0]["payload"]["sha256"] = json!("not-a-hash");
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::InvalidManifest);
    let mut v = manifest();
    v["format_version"] = json!(2);
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::UnsupportedVersion);
    let mut v = manifest();
    v["stores"][0]["payload"]["schema"] = json!(1);
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::UnsupportedSchema);
    let raw =
        serde_json::to_string(&manifest())
            .unwrap()
            .replacen('{', "{\"format_version\":1,", 1);
    assert_eq!(
        CheckedManifest::parse(raw.as_bytes(), ManifestLimits::default()).unwrap_err(),
        ManifestFailure::InvalidManifest
    );
}

#[test]
fn projection_declarations_and_metadata_are_checked_without_claiming_sanitized_payload() {
    let mut v = manifest();
    v["stores"][3]["projection"]["omitted_values"] = json!(1);
    assert_eq!(
        parse(v.clone()).unwrap_err(),
        ManifestFailure::InvalidManifest
    );
    v["stores"][3]["projection"]["requires_reconfiguration"] = json!(true);
    assert!(parse(v).is_ok());
    let mut v = manifest();
    v["stores"][6]["projection"]["kind"] = json!("private-metadata");
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::InvalidManifest);
    let mut v = manifest();
    v["snapshot"]["id"] = json!("PRIVATE SENTINEL");
    let err = parse(v).unwrap_err();
    assert_eq!(err, ManifestFailure::InvalidManifest);
    assert!(!format!("{err:?}").contains("SENTINEL"));
}

#[test]
fn absent_unknown_nested_duplicate_and_state_last_members_are_strict() {
    let mut v = manifest();
    v["stores"][0]["payload"] = json!({"state":"absent","extra":true});
    assert_eq!(parse(v).unwrap_err(), ManifestFailure::InvalidManifest);
    let original = serde_json::to_string(&manifest()).unwrap();
    let needle = serde_json::to_string(&manifest()["stores"][0]["payload"]).unwrap();
    for payload in [
        r#"{"state":"present","bytes":0,"bytes":0,"schema":0,"sha256":"0000000000000000000000000000000000000000000000000000000000000000"}"#,
        r#"{"state":"absent","state":"absent"}"#,
        r#"{"extra":{"x":1,"x":2},"state":"absent"}"#,
    ] {
        let raw = original.replacen(&needle, payload, 1);
        assert_eq!(
            CheckedManifest::parse(raw.as_bytes(), ManifestLimits::default()).unwrap_err(),
            ManifestFailure::InvalidManifest
        );
    }
    let state_last = format!(
        r#"{{"bytes":0,"schema":0,"sha256":"{}","state":"present"}}"#,
        "0".repeat(64)
    );
    assert!(CheckedManifest::parse(
        original.replacen(&needle, &state_last, 1).as_bytes(),
        ManifestLimits::default()
    )
    .is_ok());
}

#[test]
fn nested_metadata_duplicates_are_not_silently_last_wins() {
    let original = serde_json::to_string(&manifest()).unwrap();
    for (needle, replacement) in [
        (
            r#""artifact":"fixture-v1""#,
            r#""artifact":"fixture-v1","artifact":"fixture-v2""#,
        ),
        (
            r#""omitted_values":0"#,
            r#""omitted_values":0,"omitted_values":1"#,
        ),
        (
            r#""ledger_cursor":0"#,
            r#""ledger_cursor":0,"ledger_cursor":1"#,
        ),
    ] {
        assert!(original.contains(needle));
        assert_eq!(
            CheckedManifest::parse(
                original.replacen(needle, replacement, 1).as_bytes(),
                ManifestLimits::default()
            )
            .unwrap_err(),
            ManifestFailure::InvalidManifest
        );
    }
}
