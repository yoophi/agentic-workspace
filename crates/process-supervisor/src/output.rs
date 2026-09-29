//! Pure byte policies: no process, transport, clock, or task ownership.
//!
//! Callers provide monotonic milliseconds and control state. A future OS adapter
//! must independently prove drain scheduling, termination and reap. Payloads
//! are never included in diagnostics. Each ingress call is bounded to 64 KiB;
//! protocol delivery uses a borrowed callback rather than accumulating frames.
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

const MAX_CHUNK: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    InvalidPolicy,
    AllocationFailed,
    ChunkTooLarge,
    ClockRegressed,
    FrameTooLarge,
    MalformedFrame,
    IncompleteFrame,
    ProtocolProgressTimeout,
    RuntimeTimeout,
    Cancelled,
    SinkClosed,
    CaptureTooLarge,
    InvalidEncoding,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    Continue,
    Cancel,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub frame_ms: u64,
    pub interval_ms: u64,
    pub min_bytes: usize,
}

pub struct ProtocolFrames {
    max: usize,
    progress: Progress,
    runtime_deadline: Option<u64>,
    last_now: u64,
    frame_start: Option<u64>,
    interval_start: u64,
    interval_bytes: usize,
    buffer: Vec<u8>,
    failure: Option<Failure>,
}

impl fmt::Debug for ProtocolFrames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProtocolFrames")
            .field("buffered_bytes", &self.buffer.len())
            .field("failure", &self.failure)
            .finish()
    }
}

impl ProtocolFrames {
    pub fn new(
        max: usize,
        progress: Progress,
        runtime_deadline: Option<u64>,
    ) -> Result<Self, Failure> {
        if max == 0
            || progress.frame_ms == 0
            || progress.interval_ms == 0
            || progress.min_bytes == 0
        {
            return Err(Failure::InvalidPolicy);
        }
        let mut buffer = Vec::new();
        buffer
            .try_reserve_exact(max)
            .map_err(|_| Failure::AllocationFailed)?;
        Ok(Self {
            max,
            progress,
            runtime_deadline,
            last_now: 0,
            frame_start: None,
            interval_start: 0,
            interval_bytes: 0,
            buffer,
            failure: None,
        })
    }

    fn fail<T>(&mut self, failure: Failure) -> Result<T, Failure> {
        self.failure = Some(failure);
        self.buffer.clear();
        Err(failure)
    }

    pub fn allocated_bytes(&self) -> usize {
        self.buffer.capacity()
    }

    pub fn validation_budget_bytes(&self) -> usize {
        self.max.saturating_mul(3).saturating_add(8192)
    }

    pub fn buffered_bytes(&self) -> usize {
        self.buffer.len()
    }

    /// Must also be polled during silence/backpressure by the eventual adapter.
    pub fn check(&mut self, now: u64, control: Control) -> Result<(), Failure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if now < self.last_now {
            return self.fail(Failure::ClockRegressed);
        }
        self.last_now = now;
        if control == Control::Cancel {
            return self.fail(Failure::Cancelled);
        }
        if self
            .runtime_deadline
            .is_some_and(|deadline| now >= deadline)
        {
            return self.fail(Failure::RuntimeTimeout);
        }
        if let Some(start) = self.frame_start {
            if now - start >= self.progress.frame_ms {
                return self.fail(Failure::ProtocolProgressTimeout);
            }
            let elapsed = now - self.interval_start;
            if elapsed >= self.progress.interval_ms {
                let required = u128::from(elapsed / self.progress.interval_ms)
                    * self.progress.min_bytes as u128;
                if (self.interval_bytes as u128) < required {
                    return self.fail(Failure::ProtocolProgressTimeout);
                }
                self.interval_start = now;
                self.interval_bytes = 0;
            }
        }
        Ok(())
    }

    /// Newline is a delimiter and is excluded from the frame byte limit. A
    /// frame is delivered exactly once, unchanged, only after validation.
    pub fn push(
        &mut self,
        bytes: &[u8],
        now: u64,
        control: Control,
        mut emit: impl FnMut(&[u8]) -> Result<(), ()>,
    ) -> Result<(), Failure> {
        self.check(now, control)?;
        if bytes.len() > MAX_CHUNK {
            return self.fail(Failure::ChunkTooLarge);
        }
        for &byte in bytes {
            if byte == b'\n' {
                if !valid_json_rpc(&self.buffer) {
                    return self.fail(Failure::MalformedFrame);
                }
                if emit(&self.buffer).is_err() {
                    return self.fail(Failure::SinkClosed);
                }
                self.buffer.clear();
                self.frame_start = None;
                self.interval_bytes = 0;
            } else {
                if self.buffer.len() == self.max {
                    return self.fail(Failure::FrameTooLarge);
                }
                if self.frame_start.is_none() {
                    self.frame_start = Some(now);
                    self.interval_start = now;
                }
                self.buffer.push(byte);
                self.interval_bytes = self.interval_bytes.saturating_add(1);
            }
        }
        Ok(())
    }

    pub fn finish(&mut self, now: u64, control: Control) -> Result<(), Failure> {
        self.check(now, control)?;
        if !self.buffer.is_empty() {
            return self.fail(Failure::IncompleteFrame);
        }
        Ok(())
    }
}

// No Value tree is built. Every nested key/value uses the validating visitor,
// including strings: ignored-value parsing would accept invalid UTF-8/escapes.
// The declared heap budget, including frame and parser scratch, is 3*max+8 KiB.
// Recursive traversal also has serde_json's default nesting limit (128);
// its call stack is separate from the measured heap budget.
// Domain-specific payload semantics remain the eventual ACP adapter's job.
fn valid_json_rpc(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Envelope>(bytes).is_ok_and(|envelope| envelope.0)
}

#[derive(Clone, Copy)]
enum Field {
    Version,
    Method,
    Id,
    Params,
    Result,
    Error,
    Code,
    Message,
    Other,
}
impl<'de> Deserialize<'de> for Field {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl Visitor<'_> for Fields {
            type Value = Field;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("member name")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Field, E> {
                Ok(match value {
                    "jsonrpc" => Field::Version,
                    "method" => Field::Method,
                    "id" => Field::Id,
                    "params" => Field::Params,
                    "result" => Field::Result,
                    "error" => Field::Error,
                    "code" => Field::Code,
                    "message" => Field::Message,
                    _ => Field::Other,
                })
            }
        }
        deserializer.deserialize_identifier(Fields)
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Null,
    String(bool),
    Integer,
    Number,
    Object,
    Array,
    Bool,
}
impl<'de> Deserialize<'de> for Kind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Types;
        impl<'de> Visitor<'de> for Types {
            type Value = Kind;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON value")
            }
            fn visit_unit<E: de::Error>(self) -> Result<Kind, E> {
                Ok(Kind::Null)
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Kind, E> {
                Ok(Kind::String(value == "2.0"))
            }
            fn visit_bool<E: de::Error>(self, _: bool) -> Result<Kind, E> {
                Ok(Kind::Bool)
            }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Kind, E> {
                Ok(Kind::Integer)
            }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Kind, E> {
                Ok(Kind::Integer)
            }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Kind, E> {
                Ok(Kind::Number)
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Kind, M::Error> {
                while map.next_key::<Kind>()?.is_some() {
                    map.next_value::<Kind>()?;
                }
                Ok(Kind::Object)
            }
            fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Kind, S::Error> {
                while seq.next_element::<Kind>()?.is_some() {}
                Ok(Kind::Array)
            }
        }
        deserializer.deserialize_any(Types)
    }
}

struct ErrorShape(bool);
impl<'de> Deserialize<'de> for ErrorShape {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ErrorMembers;
        impl<'de> Visitor<'de> for ErrorMembers {
            type Value = ErrorShape;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("RPC error object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<ErrorShape, M::Error> {
                let mut seen = 0;
                let mut valid = true;
                while let Some(field) = map.next_key::<Field>()? {
                    let bit = match field {
                        Field::Code => 1,
                        Field::Message => 2,
                        _ => 0,
                    };
                    if seen & bit != 0 {
                        return Err(de::Error::custom("duplicate RPC error member"));
                    }
                    seen |= bit;
                    match field {
                        Field::Code => valid &= matches!(map.next_value::<Kind>()?, Kind::Integer),
                        Field::Message => {
                            valid &= matches!(map.next_value::<Kind>()?, Kind::String(_))
                        }
                        _ => {
                            map.next_value::<Kind>()?;
                        }
                    }
                }
                Ok(ErrorShape(valid && seen == 3))
            }
        }
        deserializer.deserialize_map(ErrorMembers)
    }
}

struct Envelope(bool);
impl<'de> Deserialize<'de> for Envelope {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Members;
        impl<'de> Visitor<'de> for Members {
            type Value = Envelope;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("RPC envelope")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Envelope, M::Error> {
                let mut seen = 0u8;
                let mut valid = true;
                while let Some(field) = map.next_key::<Field>()? {
                    let bit = match field {
                        Field::Version => 1,
                        Field::Method => 2,
                        Field::Id => 4,
                        Field::Params => 8,
                        Field::Result => 16,
                        Field::Error => 32,
                        _ => 0,
                    };
                    if seen & bit != 0 {
                        return Err(de::Error::custom("duplicate RPC envelope member"));
                    }
                    seen |= bit;
                    match field {
                        Field::Version => {
                            valid &= matches!(map.next_value::<Kind>()?, Kind::String(true))
                        }
                        Field::Method => {
                            valid &= matches!(map.next_value::<Kind>()?, Kind::String(_))
                        }
                        Field::Id => {
                            valid &= matches!(
                                map.next_value::<Kind>()?,
                                Kind::Null | Kind::String(_) | Kind::Integer | Kind::Number
                            )
                        }
                        Field::Params => {
                            valid &= matches!(map.next_value::<Kind>()?, Kind::Object | Kind::Array)
                        }
                        Field::Error => valid &= map.next_value::<ErrorShape>()?.0,
                        _ => {
                            map.next_value::<Kind>()?;
                        }
                    }
                }
                let request = seen & 2 != 0 && seen & 48 == 0;
                let response =
                    seen & 4 != 0 && seen & 10 == 0 && (seen & 48 == 16 || seen & 48 == 32);
                Ok(Envelope(valid && seen & 1 != 0 && (request || response)))
            }
        }
        deserializer.deserialize_map(Members)
    }
}

pub struct Capture {
    max: usize,
    buffer: Vec<u8>,
    failure: Option<Failure>,
}

impl fmt::Debug for Capture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Capture")
            .field("buffered_bytes", &self.buffer.len())
            .field("failure", &self.failure)
            .finish()
    }
}

impl Capture {
    pub fn new(max: usize) -> Result<Self, Failure> {
        let mut buffer = Vec::new();
        buffer
            .try_reserve_exact(max)
            .map_err(|_| Failure::AllocationFailed)?;
        Ok(Self {
            max,
            buffer,
            failure: None,
        })
    }
    pub fn allocated_bytes(&self) -> usize {
        self.buffer.capacity()
    }

    pub fn push(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        let failure = if bytes.len() > MAX_CHUNK {
            Some(Failure::ChunkTooLarge)
        } else if bytes.len() > self.max.saturating_sub(self.buffer.len()) {
            Some(Failure::CaptureTooLarge)
        } else {
            None
        };
        if let Some(failure) = failure {
            self.buffer.clear();
            self.failure = Some(failure);
            return Err(failure);
        }
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }
    pub fn finish(self) -> Result<Vec<u8>, Failure> {
        self.failure.map_or(Ok(self.buffer), Err)
    }
    pub fn finish_utf8(self) -> Result<String, Failure> {
        String::from_utf8(self.finish()?).map_err(|_| Failure::InvalidEncoding)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DisplayLimits {
    pub retained_bytes: usize,
    pub retained_events: usize,
    pub event_bytes: usize,
    pub window_ms: u64,
    pub window_bytes: usize,
    pub window_events: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DisplayStats {
    pub received_bytes: u64,
    pub retained_bytes: usize,
    pub dropped_bytes: u64,
    pub dropped_events: u64,
}

pub struct DisplayLog {
    limits: DisplayLimits,
    events: Vec<Vec<u8>>,
    stats: DisplayStats,
    last_now: u64,
    window_start: u64,
    window_bytes: usize,
    window_events: usize,
    marker_taken: bool,
    pending: Vec<u8>,
}

impl fmt::Debug for DisplayLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DisplayLog")
            .field("stats", &self.stats)
            .finish()
    }
}

impl DisplayLog {
    pub fn new(limits: DisplayLimits) -> Result<Self, Failure> {
        if limits.retained_bytes == 0
            || limits.retained_events == 0
            || limits.event_bytes == 0
            || limits.event_bytes > limits.retained_bytes
            || limits.window_ms == 0
            || limits.window_bytes == 0
            || limits.window_events == 0
        {
            return Err(Failure::InvalidPolicy);
        }
        let mut pending = Vec::new();
        pending
            .try_reserve_exact(limits.event_bytes)
            .map_err(|_| Failure::AllocationFailed)?;
        let mut events = Vec::new();
        events
            .try_reserve_exact(limits.retained_events)
            .map_err(|_| Failure::AllocationFailed)?;
        Ok(Self {
            limits,
            events,
            stats: DisplayStats::default(),
            last_now: 0,
            window_start: 0,
            window_bytes: 0,
            window_events: 0,
            marker_taken: false,
            pending,
        })
    }

    pub fn push(&mut self, bytes: &[u8], now: u64) -> Result<(), Failure> {
        if now < self.last_now {
            return Err(Failure::ClockRegressed);
        }
        if bytes.len() > MAX_CHUNK {
            return Err(Failure::ChunkTooLarge);
        }
        self.last_now = now;
        if now - self.window_start >= self.limits.window_ms {
            self.window_start = now;
            self.window_bytes = 0;
            self.window_events = 0;
        }
        self.stats.received_bytes = self.stats.received_bytes.saturating_add(bytes.len() as u64);
        for &byte in bytes {
            self.pending.push(byte);
            if byte == b'\n' || self.pending.len() == self.limits.event_bytes {
                self.flush_event();
            }
        }
        Ok(())
    }

    fn flush_event(&mut self) {
        let len = self.pending.len();
        if len == 0 {
            return;
        }
        let allowed = if self.events.len() >= self.limits.retained_events
            || self.window_events >= self.limits.window_events
        {
            0
        } else {
            len.min(self.limits.retained_bytes - self.stats.retained_bytes)
                .min(self.limits.window_bytes - self.window_bytes)
        };
        if allowed > 0 {
            self.events.push(self.pending[..allowed].to_vec());
            self.stats.retained_bytes += allowed;
            self.window_bytes += allowed;
            self.window_events += 1;
        }
        if allowed < len {
            self.stats.dropped_bytes = self
                .stats
                .dropped_bytes
                .saturating_add((len - allowed) as u64);
            self.stats.dropped_events = self.stats.dropped_events.saturating_add(1);
        }
        self.pending.clear();
    }

    /// Flush the final non-newline event at stream EOF. Time/rate accounting
    /// uses the last ingress time. The OS adapter owns EOF/wait scheduling.
    pub fn finish(&mut self) {
        self.flush_event();
    }
    pub fn pending_bytes(&self) -> usize {
        self.pending.len()
    }

    /// Raw bounded bytes; a UI may use lossy UTF-8, never diagnostics payload.
    pub fn events(&self) -> &[Vec<u8>] {
        &self.events
    }
    pub fn stats(&self) -> DisplayStats {
        self.stats
    }
    pub fn take_truncation_marker(&mut self) -> bool {
        if self.stats.dropped_bytes > 0 && !self.marker_taken {
            self.marker_taken = true;
            true
        } else {
            false
        }
    }
}

/// Null policy consumes no payload or allocation; scheduling is adapter-owned.
pub fn discard(_bytes: &[u8]) {}
