//! Pure in-memory policy tests. These do not prove OS drain or cancellation latency.
use process_supervisor::output::{
    Capture, Control, DisplayLimits, DisplayLog, Failure, Progress, ProtocolFrames,
};

fn frame() -> Vec<u8> {
    br#"{"jsonrpc":"2.0","method":"tick"}"#.to_vec()
}
fn reader(limit: usize) -> ProtocolFrames {
    ProtocolFrames::new(
        limit,
        Progress {
            frame_ms: 100,
            interval_ms: 10,
            min_bytes: 3,
        },
        Some(200),
    )
    .unwrap()
}

#[test]
fn invalid_payload_strings_are_fatal_before_any_following_frame() {
    for invalid in [
        b"{\"jsonrpc\":\"2.0\",\"method\":\"tick\",\"params\":[\"\xff\"]}".as_slice(),
        br#"{"jsonrpc":"2.0","method":"tick","params":["\ud800"]}"#,
        br#"{"jsonrpc":"2.0","id":1,"result":{"\ud800":true}}"#,
        br#"{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"bad","data":"\ud800"}}"#,
        br#"{"jsonrpc":"2.0","method":"tick","extra":"\ud800"}"#,
    ] {
        let mut r = reader(256);
        let mut stream = invalid.to_vec();
        stream.push(b'\n');
        stream.extend(frame());
        stream.push(b'\n');
        let mut delivered = 0;
        assert_eq!(
            r.push(&stream, 0, Control::Continue, |_| {
                delivered += 1;
                Ok(())
            }),
            Err(Failure::MalformedFrame)
        );
        assert_eq!(delivered, 0);
        assert_eq!(r.finish(1, Control::Continue), Err(Failure::MalformedFrame));
    }
}

#[test]
fn exact_frame_is_delivered_unchanged_across_chunks() {
    let bytes = frame();
    let mut r = reader(bytes.len());
    let mut got = Vec::new();
    r.push(&bytes[..8], 0, Control::Continue, |b| {
        got.push(b.to_vec());
        Ok(())
    })
    .unwrap();
    r.push(&bytes[8..], 1, Control::Continue, |b| {
        got.push(b.to_vec());
        Ok(())
    })
    .unwrap();
    r.push(b"\n", 2, Control::Continue, |b| {
        got.push(b.to_vec());
        Ok(())
    })
    .unwrap();
    assert_eq!(got, vec![bytes]);
    r.finish(3, Control::Continue).unwrap();
}

#[test]
fn overflow_is_sticky_and_never_delivers_a_following_frame() {
    let bytes = frame();
    let mut r = reader(bytes.len() - 1);
    let mut delivered = 0;
    assert_eq!(
        r.push(&bytes, 0, Control::Continue, |_| {
            delivered += 1;
            Ok(())
        }),
        Err(Failure::FrameTooLarge)
    );
    assert_eq!(
        r.push(
            b"\n{\"jsonrpc\":\"2.0\",\"method\":\"next\"}\n",
            1,
            Control::Continue,
            |_| {
                delivered += 1;
                Ok(())
            }
        ),
        Err(Failure::FrameTooLarge)
    );
    assert_eq!(delivered, 0);
    assert_eq!(r.buffered_bytes(), 0);
}

#[test]
fn malformed_json_rpc_and_mid_frame_eof_are_fatal_without_payload_diagnostics() {
    for invalid in [
        b"{not-json}\n".as_slice(),
        b"{\"jsonrpc\":\"1.0\",\"method\":\"tick\"}\n",
        b"{}\n",
    ] {
        let mut r = reader(128);
        assert_eq!(
            r.push(invalid, 0, Control::Continue, |_| panic!(
                "invalid delivery"
            )),
            Err(Failure::MalformedFrame)
        );
    }
    let mut r = reader(128);
    r.push(b"SECRET_SENTINEL", 0, Control::Continue, |_| {
        panic!("partial delivery")
    })
    .unwrap();
    assert!(!format!("{r:?}").contains("SECRET_SENTINEL"));
    assert_eq!(
        r.finish(1, Control::Continue),
        Err(Failure::IncompleteFrame)
    );
    assert_eq!(
        r.finish(2, Control::Continue),
        Err(Failure::IncompleteFrame)
    );
}

#[test]
fn minimum_progress_and_absolute_frame_deadline_are_independent() {
    let mut r = reader(128);
    r.push(b"{", 0, Control::Continue, |_| Ok(())).unwrap();
    assert_eq!(
        r.check(10, Control::Continue),
        Err(Failure::ProtocolProgressTimeout)
    );
    let mut r = reader(128);
    for now in (0..100).step_by(5) {
        r.push(b"   ", now, Control::Continue, |_| Ok(())).unwrap();
    }
    assert_eq!(
        r.check(100, Control::Continue),
        Err(Failure::ProtocolProgressTimeout)
    );
}

#[test]
fn endless_valid_frames_do_not_override_owner_deadline_or_cancel() {
    let mut r = reader(128);
    let mut bytes = frame();
    bytes.push(b'\n');
    let mut delivered = 0;
    for now in 0..200 {
        r.push(&bytes, now, Control::Continue, |_| {
            delivered += 1;
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(delivered, 200);
    assert_eq!(
        r.push(&bytes, 200, Control::Continue, |_| panic!("after timeout")),
        Err(Failure::RuntimeTimeout)
    );
    let mut r = reader(128);
    assert_eq!(
        r.push(&bytes, 0, Control::Cancel, |_| panic!("after cancel")),
        Err(Failure::Cancelled)
    );
}

#[test]
fn sink_failure_chunk_bound_and_clock_regression_fail_closed() {
    let mut r = reader(128);
    let mut bytes = frame();
    bytes.push(b'\n');
    assert_eq!(
        r.push(&bytes, 0, Control::Continue, |_| Err(())),
        Err(Failure::SinkClosed)
    );
    let mut r = reader(128);
    assert_eq!(
        r.push(&vec![0; 65537], 0, Control::Continue, |_| Ok(())),
        Err(Failure::ChunkTooLarge)
    );
    let mut r = reader(128);
    r.check(10, Control::Continue).unwrap();
    assert_eq!(r.check(9, Control::Continue), Err(Failure::ClockRegressed));
}

#[test]
fn capture_overflow_or_encoding_error_never_returns_partial_success() {
    let mut c = Capture::new(3).unwrap();
    c.push(b"abc").unwrap();
    assert_eq!(c.finish_utf8().unwrap(), "abc");
    let mut c = Capture::new(3).unwrap();
    c.push(b"ab").unwrap();
    assert_eq!(c.push(b"cd"), Err(Failure::CaptureTooLarge));
    assert_eq!(c.finish_utf8(), Err(Failure::CaptureTooLarge));
    let mut c = Capture::new(3).unwrap();
    c.push(&[0xff]).unwrap();
    assert_eq!(c.finish_utf8(), Err(Failure::InvalidEncoding));
}

fn display() -> DisplayLog {
    DisplayLog::new(DisplayLimits {
        retained_bytes: 64,
        retained_events: 4,
        event_bytes: 16,
        window_ms: 10,
        window_bytes: 32,
        window_events: 2,
    })
    .unwrap()
}

#[test]
fn hundred_mebibytes_without_newline_remains_bounded_with_exact_drop_counters() {
    let mut d = display();
    let chunk = [b'x'; 8192];
    for _ in 0..12800 {
        d.push(&chunk, 0).unwrap();
    }
    assert_eq!(d.stats().received_bytes, 100 * 1024 * 1024);
    assert_eq!(d.stats().retained_bytes, 32);
    assert_eq!(d.stats().dropped_bytes, 100 * 1024 * 1024 - 32);
    assert_eq!(d.events().len(), 2);
    assert!(d.events().iter().all(|b| b.len() <= 16));
    assert!(d.take_truncation_marker());
    assert!(!d.take_truncation_marker());
}

#[test]
fn display_rate_window_does_not_reset_retention_budget() {
    let mut d = display();
    d.push(&[b'x'; 48], 0).unwrap();
    d.push(&[b'y'; 48], 10).unwrap();
    d.push(&[b'z'; 48], 20).unwrap();
    assert_eq!(d.stats().retained_bytes, 64);
    assert_eq!(d.events().len(), 4);
    assert_eq!(d.stats().dropped_bytes, 80);
    assert!(d.stats().dropped_events > 0);
}

#[test]
fn display_invalid_utf8_is_preserved_as_bounded_bytes_not_reparsed_or_logged() {
    let mut d = display();
    d.push(b"SECRET_SENTINEL\n\xff\n", 0).unwrap();
    assert!(!format!("{d:?}").contains("SECRET_SENTINEL"));
    assert!(d.events().iter().any(|e| e.contains(&0xff)));
    assert_eq!(d.push(b"x", 1), Ok(()));
}

#[test]
fn invalid_policy_limits_are_rejected() {
    assert_eq!(
        ProtocolFrames::new(
            0,
            Progress {
                frame_ms: 1,
                interval_ms: 1,
                min_bytes: 1
            },
            None
        )
        .err(),
        Some(Failure::InvalidPolicy)
    );
    let mut limits = DisplayLimits {
        retained_bytes: 1,
        retained_events: 1,
        event_bytes: 1,
        window_ms: 1,
        window_bytes: 1,
        window_events: 1,
    };
    limits.event_bytes = 0;
    assert_eq!(DisplayLog::new(limits).err(), Some(Failure::InvalidPolicy));
}

#[test]
fn invalid_json_rpc_ids_params_and_error_shape_are_rejected() {
    for invalid in [
        r#"{"jsonrpc":"2.0","method":"tick","id":true}"#,
        r#"{"jsonrpc":"2.0","method":"tick","params":"bad"}"#,
        r#"{"jsonrpc":"2.0","id":{},"result":null}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":"bad"}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":"bad","message":1}}"#,
    ] {
        let mut r = reader(256);
        let mut bytes = invalid.as_bytes().to_vec();
        bytes.push(b'\n');
        assert_eq!(
            r.push(&bytes, 0, Control::Continue, |_| Ok(())),
            Err(Failure::MalformedFrame)
        );
    }
}

#[test]
fn byte_storage_allocation_stays_within_non_power_of_two_policy_budget() {
    let bytes = frame();
    let mut r = reader(bytes.len());
    r.push(&bytes, 0, Control::Continue, |_| Ok(())).unwrap();
    assert!(r.allocated_bytes() <= bytes.len());
    let mut c = Capture::new(33).unwrap();
    c.push(&[0; 33]).unwrap();
    assert!(c.allocated_bytes() <= 33);
    assert_eq!(
        Capture::new(usize::MAX).err(),
        Some(Failure::AllocationFailed)
    );
    assert_eq!(
        ProtocolFrames::new(
            usize::MAX,
            Progress {
                frame_ms: 1,
                interval_ms: 1,
                min_bytes: 1
            },
            None
        )
        .err(),
        Some(Failure::AllocationFailed)
    );
}

#[test]
fn duplicate_envelope_members_are_fatal_and_cannot_deliver_next_frame() {
    for invalid in [
        r#"{"jsonrpc":"1.0","jsonrpc":"2.0","method":"tick"}"#,
        r#"{"jsonrpc":"2.0","method":"first","method":"second"}"#,
        r#"{"jsonrpc":"2.0","id":1,"id":2,"result":null}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":0,"result":1}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":0,"code":1,"message":"x"}}"#,
    ] {
        let mut r = reader(256);
        let bytes = format!("{invalid}\n{{\"jsonrpc\":\"2.0\",\"method\":\"next\"}}\n");
        assert_eq!(
            r.push(bytes.as_bytes(), 0, Control::Continue, |_| panic!(
                "duplicate frame delivered"
            )),
            Err(Failure::MalformedFrame)
        );
    }
}

#[test]
fn display_stream_partition_does_not_change_retention_or_event_counters() {
    let limits = DisplayLimits {
        retained_bytes: 16,
        retained_events: 1,
        event_bytes: 16,
        window_ms: 10,
        window_bytes: 16,
        window_events: 1,
    };
    let mut whole = DisplayLog::new(limits).unwrap();
    whole.push(b"ab\n", 0).unwrap();
    let mut split = DisplayLog::new(limits).unwrap();
    split.push(b"a", 0).unwrap();
    split.push(b"b\n", 0).unwrap();
    assert_eq!(split.events(), whole.events());
    assert_eq!(split.stats(), whole.stats());
}

#[test]
fn display_eof_flush_and_event_byte_boundary_are_partition_independent() {
    let bytes = b"abcdefghi\nx";
    let limits = DisplayLimits {
        retained_bytes: 64,
        retained_events: 8,
        event_bytes: 4,
        window_ms: 10,
        window_bytes: 64,
        window_events: 8,
    };
    let mut whole = DisplayLog::new(limits).unwrap();
    whole.push(bytes, 0).unwrap();
    whole.finish();
    let mut split = DisplayLog::new(limits).unwrap();
    for byte in bytes {
        split.push(&[*byte], 0).unwrap();
    }
    assert_eq!(split.pending_bytes(), 1);
    split.finish();
    assert_eq!(split.pending_bytes(), 0);
    assert_eq!(split.events(), whole.events());
    assert_eq!(split.stats(), whole.stats());
    assert_eq!(split.events().concat(), bytes);
}
