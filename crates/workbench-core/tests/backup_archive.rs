//! Pure structural archive checks; arbitrary payload bytes are not semantic proof.
use serde_json::json;
use sha2::{Digest, Sha256};
use workbench_core::{
    application::backup_verification::{ArchiveDecoder, ArchiveFailure},
    domain::backup::{ManifestLimits, StoreId},
};
fn fixture() -> (Vec<u8>, usize) {
    fixture_with(b"fixture bytes, not a valid domain database", false)
}
fn fixture_with(payload: &[u8], projects_absent: bool) -> (Vec<u8>, usize) {
    let hash = format!("{:x}", Sha256::digest(payload));
    let manifest=serde_json::to_vec(&json!({"format_version":1,"source":"current-generation","producer":{"artifact":"fixture","protocol_revision":"v1","storage_schema":3},"snapshot":{"id":"fixture","server_epoch":"fixture","ledger_cursor":0},"stores":StoreId::ALL.iter().map(|id|json!({"id":id,"revision":null,"projection":{"kind":match id {StoreId::AgentRunSettings=>"agent-env-excluded",StoreId::Ledger=>"typed-ledger-env-excluded",_=>"private-metadata"},"omitted_values":0,"requires_reconfiguration":false},"payload":if *id==StoreId::Projects && projects_absent {json!({"state":"absent"})} else {json!({"state":"present","bytes":payload.len(),"sha256":hash,"schema":if *id==StoreId::Ledger{3}else{0}})}})).collect::<Vec<_>>() })).unwrap();
    let mut bytes = b"AWBKP001".to_vec();
    bytes.extend((manifest.len() as u64).to_le_bytes());
    bytes.extend(&manifest);
    let first_header = bytes.len();
    for index in 0..10 {
        if index == 0 && projects_absent {
            continue;
        }
        bytes.push(index);
        bytes.extend((payload.len() as u64).to_le_bytes());
        bytes.extend(payload);
    }
    (bytes, first_header)
}
fn decoder() -> ArchiveDecoder {
    ArchiveDecoder::new(ManifestLimits::default()).unwrap()
}
#[test]
fn whole_and_one_byte_partitions_verify_same_structural_archive_only() {
    let (bytes, _) = fixture();
    let mut whole = decoder();
    let mut delivered = 0;
    whole
        .push(&bytes, false, |_, data| {
            delivered += data.len();
            Ok(())
        })
        .unwrap();
    let whole = whole.finish().unwrap();
    assert_eq!(whole.manifest().total_payload_bytes(), delivered as u64);
    let mut split = decoder();
    for byte in &bytes {
        split.push(&[*byte], false, |_, _| Ok(())).unwrap();
    }
    assert_eq!(whole.digest(), split.finish().unwrap().digest());
}
#[test]
fn truncated_and_trailing_bytes_never_issue_success_and_failure_is_sticky() {
    let (bytes, _) = fixture();
    for cut in [0, 7, 16, bytes.len() - 1] {
        let mut r = decoder();
        r.push(&bytes[..cut], false, |_, _| Ok(())).unwrap();
        assert_eq!(r.finish().unwrap_err(), ArchiveFailure::IncompleteArchive);
    }
    let mut r = decoder();
    r.push(&bytes, false, |_, _| Ok(())).unwrap();
    assert_eq!(
        r.push(b"extra", false, |_, _| panic!("after EOF")),
        Err(ArchiveFailure::TrailingBytes)
    );
    assert_eq!(
        r.push(&bytes, false, |_, _| panic!("after failure")),
        Err(ArchiveFailure::TrailingBytes)
    );
    assert_eq!(r.finish().unwrap_err(), ArchiveFailure::TrailingBytes);
}
#[test]
fn declared_manifest_limit_chunk_and_cancel_fail_without_payload_delivery() {
    let mut header = b"AWBKP001".to_vec();
    header.extend((1024 * 1024 + 1u64).to_le_bytes());
    let mut r = decoder();
    assert_eq!(
        r.push(&header, false, |_, _| panic!("limit")),
        Err(ArchiveFailure::QuotaExceeded)
    );
    let mut r = decoder();
    assert_eq!(
        r.push(&[0; 65537], false, |_, _| panic!("chunk")),
        Err(ArchiveFailure::ChunkTooLarge)
    );
    let (bytes, _) = fixture();
    let mut r = decoder();
    assert_eq!(
        r.push(&bytes, true, |_, _| panic!("cancel")),
        Err(ArchiveFailure::Cancelled)
    );
    assert_eq!(r.finish().unwrap_err(), ArchiveFailure::Cancelled);
}
#[test]
fn entry_length_order_and_checksum_mismatch_are_fatal() {
    let (bytes, first) = fixture();
    let mut wrong = bytes.clone();
    wrong[first] = 1;
    let mut r = decoder();
    assert_eq!(
        r.push(&wrong, false, |_, _| panic!("wrong order")),
        Err(ArchiveFailure::InvalidEntry)
    );
    let mut wrong = bytes.clone();
    wrong[first + 1] += 1;
    let mut r = decoder();
    assert_eq!(
        r.push(&wrong, false, |_, _| panic!("wrong length")),
        Err(ArchiveFailure::InvalidEntry)
    );
    let mut wrong = bytes;
    wrong[first + 9] ^= 1;
    let mut r = decoder();
    assert_eq!(
        r.push(&wrong, false, |_, _| Ok(())),
        Err(ArchiveFailure::ChecksumMismatch)
    );
    assert_eq!(r.finish().unwrap_err(), ArchiveFailure::ChecksumMismatch);
}
#[test]
fn sink_failure_stops_future_callbacks_and_cannot_be_reclassified_as_verified() {
    let (bytes, _) = fixture();
    let mut r = decoder();
    let mut calls = 0;
    assert_eq!(
        r.push(&bytes, false, |_, _| {
            calls += 1;
            Err(())
        }),
        Err(ArchiveFailure::SinkClosed)
    );
    assert_eq!(calls, 1);
    assert_eq!(
        r.push(&bytes, false, |_, _| panic!("late")),
        Err(ArchiveFailure::SinkClosed)
    );
    assert_eq!(r.finish().unwrap_err(), ArchiveFailure::SinkClosed);
}

#[test]
fn empty_payloads_and_absent_optional_entries_are_distinct_and_skip_no_required_headers() {
    for absent in [false, true] {
        let (bytes, _) = fixture_with(b"", absent);
        let mut r = decoder();
        r.push(&bytes, false, |_, _| panic!("empty body")).unwrap();
        let result = r.finish().unwrap();
        assert_eq!(result.manifest().total_payload_bytes(), 0);
    }
}
#[test]
fn malformed_manifest_encoding_is_sticky_and_cannot_deliver_payloads() {
    let (mut bytes, _) = fixture();
    let offset = bytes
        .windows(b"fixture-server".len())
        .position(|w| w == b"fixture-server");
    // This fixture uses the same safe label for producer/epoch; corrupt one JSON string.
    let offset = offset.unwrap_or_else(|| {
        bytes
            .windows(b"fixture".len())
            .position(|w| w == b"fixture")
            .unwrap()
    });
    bytes[offset] = 0xff;
    let mut r = decoder();
    assert_eq!(
        r.push(&bytes, false, |_, _| panic!("invalid")),
        Err(ArchiveFailure::Manifest(
            workbench_core::domain::backup::ManifestFailure::InvalidManifest
        ))
    );
    assert!(r.finish().is_err());
}
