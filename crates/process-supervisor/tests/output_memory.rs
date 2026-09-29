//! An isolated one-test binary measures parser allocations on its test thread.
//! Input is built before the measured window; only reader-owned allocations
//! are created/freed inside it. This is not OS RSS or process-pressure evidence.
use process_supervisor::output::{Control, Progress, ProtocolFrames};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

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

#[test]
fn dense_json_validation_peak_fits_explicit_parser_budget() {
    let frame = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":[{}]}}\n",
        vec!["0"; 4096].join(",")
    );
    let max = frame.len() - 1;
    ENABLED.with(|flag| flag.set(true));
    let mut reader = ProtocolFrames::new(
        max,
        Progress {
            frame_ms: 100,
            interval_ms: 10,
            min_bytes: 1,
        },
        None,
    )
    .unwrap();
    let budget = reader.validation_budget_bytes();
    let mut delivered = 0;
    reader
        .push(frame.as_bytes(), 0, Control::Continue, |_| {
            delivered += 1;
            Ok(())
        })
        .unwrap();
    drop(reader);
    ENABLED.with(|flag| flag.set(false));
    let peak = PEAK.with(Cell::get);
    assert_eq!(delivered, 1);
    assert!(peak <= budget, "peak={peak} budget={}", budget);
}
