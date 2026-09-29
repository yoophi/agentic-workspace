//! Isolated manifest-parser heap measurements; input is built before accounting.
//! No source snapshot/OS RSS/control responsiveness evidence.
use sha2::{Digest, Sha256};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use workbench_core::application::backup_verification::{ArchiveDecoder, ArchiveFailure};
use workbench_core::domain::backup::StoreId;
use workbench_core::domain::backup::{CheckedManifest, ManifestFailure, ManifestLimits};

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}
fn add(size: usize) {
    if ENABLED.try_with(Cell::get).unwrap_or(false) {
        LIVE.with(|live| {
            let next = live.get().saturating_add(size);
            live.set(next);
            PEAK.with(|peak| peak.set(peak.get().max(next)));
        });
    }
}
fn remove(size: usize) {
    if ENABLED.try_with(Cell::get).unwrap_or(false) {
        LIVE.with(|live| live.set(live.get().saturating_sub(size)));
    }
}
struct MeasuredAllocator;
// SAFETY: pointer/layout handling is forwarded unchanged to System; thread-local
// counters only observe allocation sizes and never touch allocated memory.
unsafe impl GlobalAlloc for MeasuredAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller supplies System's required valid allocation layout.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            add(layout.size());
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        remove(layout.size());
        // SAFETY: the original pointer/layout pair is forwarded unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller supplies the valid live pointer and requested size.
        let next = unsafe { System.realloc(ptr, layout, size) };
        if !next.is_null() {
            remove(layout.size());
            add(size);
        }
        next
    }
}
#[global_allocator]
static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;

fn invalid_manifest(payload: &str) -> String {
    format!(
        r#"{{"format_version":1,"source":"current-generation","producer":{{"artifact":"fixture","protocol_revision":"v1","storage_schema":3}},"snapshot":{{"id":"fixture","server_epoch":"fixture","ledger_cursor":0}},"stores":[{{"id":"projects","revision":null,"projection":{{"kind":"private-metadata","omitted_values":0,"requires_reconfiguration":false}},"payload":{payload}}}]}}"#
    )
}
#[test]
fn state_last_dense_invalid_payload_stays_within_declared_parser_heap_budget() {
    let cases = [
        (
            "dense-state-last",
            format!(
                r#"{{"padding":[{}],"state":"absent"}}"#,
                vec!["0"; 8192].join(",")
            ),
        ),
        (
            "large-known-hash-state-last",
            format!(
                r#"{{"bytes":0,"schema":0,"sha256":"{}","state":"present"}}"#,
                r#"\u0030"#.repeat(8192)
            ),
        ),
        ("absent-extra", r#"{"state":"absent","extra":true}"#.into()),
        (
            "nested-duplicate",
            r#"{"extra":{"x":1,"x":2},"state":"absent"}"#.into(),
        ),
    ];
    for (case, payload) in cases {
        let input = invalid_manifest(&payload);
        let limits =
            ManifestLimits::new(input.len(), 128 * 1024 * 1024, 1024 * 1024 * 1024).unwrap();
        let budget = limits.parser_heap_budget_bytes();
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        ENABLED.with(|v| v.set(true));
        let result = CheckedManifest::parse(input.as_bytes(), limits);
        drop(result);
        ENABLED.with(|v| v.set(false));
        let peak = PEAK.with(Cell::get);
        println!("case={case} peak={peak} budget={budget}");
        assert!(peak <= budget, "case={case} peak={peak} budget={budget}");
        assert_eq!(
            CheckedManifest::parse(input.as_bytes(), limits).unwrap_err(),
            ManifestFailure::InvalidManifest
        );
        let mut archive = b"AWBKP001".to_vec();
        archive.extend((input.len() as u64).to_le_bytes());
        archive.extend(input.as_bytes());
        let mut decoder = ArchiveDecoder::new(limits).unwrap();
        let budget = decoder.heap_budget_bytes();
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        ENABLED.with(|v| v.set(true));
        let outcome = decoder.push(&archive, false, |_, _| panic!("invalid payload delivery"));
        drop(decoder);
        ENABLED.with(|v| v.set(false));
        let peak = PEAK.with(Cell::get);
        assert_eq!(
            outcome,
            Err(ArchiveFailure::Manifest(ManifestFailure::InvalidManifest))
        );
        println!("case={case}-decoder peak={peak} budget={budget}");
        assert!(peak <= budget);
    }
}

#[test]
fn exact_limit_valid_manifest_and_streamed_payload_have_bounded_heap() {
    let chunk = [b'x'; 64 * 1024];
    let payload_bytes = chunk.len() * 16;
    let mut hash = Sha256::new();
    for _ in 0..16 {
        hash.update(chunk);
    }
    let hash = format!("{:x}", hash.finalize());
    let stores = StoreId::ALL.iter().map(|id| {
        let projection = match id {
            StoreId::AgentRunSettings => "agent-env-excluded",
            StoreId::Ledger => "typed-ledger-env-excluded",
            _ => "private-metadata",
        };
        // Explicit state-last grammar, not serde_json's sorted map ordering.
        format!(r#"{{"id":{},"revision":null,"projection":{{"kind":"{projection}","omitted_values":0,"requires_reconfiguration":false}},"payload":{{"bytes":{payload_bytes},"sha256":"{hash}","schema":{},"state":"present"}}}}"#,
            serde_json::to_string(id).unwrap(), if *id == StoreId::Ledger {3} else {0})
    }).collect::<Vec<_>>().join(",");
    let input = format!(
        r#"{{"format_version":1,"source":"current-generation","producer":{{"artifact":"fixture","protocol_revision":"v1","storage_schema":3}},"snapshot":{{"id":"fixture","server_epoch":"fixture","ledger_cursor":0}},"stores":[{stores}]}}"#
    );
    let limits = ManifestLimits::new(
        input.len(),
        payload_bytes as u64,
        (payload_bytes * 10) as u64,
    )
    .unwrap();
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    ENABLED.with(|v| v.set(true));
    let parsed = CheckedManifest::parse(input.as_bytes(), limits);
    let success = parsed.is_ok();
    drop(parsed);
    ENABLED.with(|v| v.set(false));
    let peak = PEAK.with(Cell::get);
    println!(
        "case=valid-state-last peak={peak} budget={}",
        limits.parser_heap_budget_bytes()
    );
    assert!(success);
    assert!(peak <= limits.parser_heap_budget_bytes());

    let mut prefix = b"AWBKP001".to_vec();
    prefix.extend((input.len() as u64).to_le_bytes());
    prefix.extend(input.as_bytes());
    let mut decoder = ArchiveDecoder::new(limits).unwrap();
    let budget = decoder.heap_budget_bytes();
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    ENABLED.with(|v| v.set(true));
    let mut delivered = 0usize;
    decoder
        .push(&prefix, false, |_, _| panic!("header body"))
        .unwrap();
    for index in 0..10u8 {
        let mut header = [0u8; 9];
        header[0] = index;
        header[1..].copy_from_slice(&(payload_bytes as u64).to_le_bytes());
        decoder
            .push(&header, false, |_, _| panic!("entry header body"))
            .unwrap();
        for _ in 0..16 {
            decoder
                .push(&chunk, false, |_, bytes| {
                    delivered += bytes.len();
                    Ok(())
                })
                .unwrap();
        }
    }
    let result = decoder.finish();
    let success = result.is_ok();
    drop(result);
    ENABLED.with(|v| v.set(false));
    let peak = PEAK.with(Cell::get);
    println!("case=valid-streamed-10MiB peak={peak} budget={budget}");
    assert!(success);
    assert_eq!(delivered, payload_bytes * 10);
    assert!(peak <= budget);
}

#[test]
fn escaped_unknown_key_and_enum_errors_do_not_amplify_past_parser_budget() {
    // Last escape forces serde's scratch growth; derived unknown-field/variant
    // diagnostics may additionally format the large private string before the
    // public parser discards their content. Build input outside accounting.
    let long = format!("{}{}", "a".repeat(256 * 1024), r#"\u0061"#);
    let cases = [
        ("unknown-key", format!(r#"{{"{long}":0}}"#)),
        ("unknown-source", format!(r#"{{"source":"{long}"}}"#)),
    ];
    let mut measurements = Vec::new();
    for (case, input) in cases {
        let limits =
            ManifestLimits::new(input.len(), 128 * 1024 * 1024, 1024 * 1024 * 1024).unwrap();
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        ENABLED.with(|v| v.set(true));
        let result = CheckedManifest::parse(input.as_bytes(), limits);
        let rejected = matches!(result, Err(ManifestFailure::InvalidManifest));
        drop(result);
        ENABLED.with(|v| v.set(false));
        let peak = PEAK.with(Cell::get);
        let budget = limits.parser_heap_budget_bytes();
        println!("case={case} peak={peak} budget={budget}");
        measurements.push((case, rejected, peak, budget));
    }
    for (case, rejected, peak, budget) in measurements {
        assert!(rejected);
        assert!(peak <= budget, "case={case} peak={peak} budget={budget}");
    }
}
