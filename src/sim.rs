//! The transport simulation.
//!
//! # SPEC NOTE — no reimplementation
//!
//! The coalescing, the queue, the priority ordering, the overflow policy
//! and the packer are **`deadband-link 0.1.3` as published**, used as a
//! dependency. This module only *drives* that crate: it decides which
//! samples are offered, in which order, on which channel, at which time,
//! and it reads the frames back. Every rule that decides whether a row
//! survives is a rule inside `deadband_link` — nothing about the deadband
//! is re-implemented here.
//!
//! # The question
//!
//! The producer emits a telemetry stream: all but one record is a
//! steady-state repeat (the scalar value never moves), and exactly one
//! record is a first-divergence certificate. The certificate rides the
//! link in one of three ways:
//!
//! - `OfferTelemetry` — an ordinary record on the certificate channel
//!   (`offer_record`, `Priority::Telemetry`).
//! - `OfferAlarmPriority` — the same record with `Priority::Alarm`.
//!   Priority is the store-and-forward mechanism's *ordering* class; this
//!   module does not assume it does anything to the deadband.
//! - `Alarm` — `deadband_link::DeadbandLink::alarm`, the crate's
//!   alarm path.
//!
//! The receiver then asks the only question that matters: **did the
//! certificate arrive, byte for byte?**
//!
//! # Timing model
//!
//! A link window is `window_seconds` long with a byte and a packet budget.
//! Samples arrive once per second (or in a burst, sharing one timestamp).
//! Frames are packed under the README's batching rule: transmit when an
//! alarm is queued, when a full frame is available, or in the last seconds
//! of a window (flush partial). At the end of a window the link
//! reconnects: the budget resets and the queue survives.

use deadband_link::integrity::decode_frame;
use deadband_link::{DeadbandLink, OfferOutcome, Priority, Record};

use crate::cert::{self, Layout};
use crate::synth::{self, Stream};
use crate::verify;

/// Channels in the simulated link: 0 = telemetry, 1 = certificate.
pub const CH: usize = 2;
/// Queue capacity in records (the crate's documented default config).
pub const N: usize = 32;
/// Frame size cap in bytes.
pub const MTU: usize = 80;
/// Bytes a frame spends outside its records: header + integrity trailer.
pub const FRAME_OVERHEAD: usize = 8;

/// How the certificate record is offered to the link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertPath {
    /// `offer_record` with `Priority::Telemetry`.
    OfferTelemetry,
    /// `offer_record` with `Priority::Alarm`.
    OfferAlarmPriority,
    /// `alarm` — the crate's alarm path.
    Alarm,
}

impl CertPath {
    pub fn name(self) -> &'static str {
        match self {
            CertPath::OfferTelemetry => "offer/telemetry",
            CertPath::OfferAlarmPriority => "offer/alarm-priority",
            CertPath::Alarm => "alarm",
        }
    }
}

/// What drives the deadband gate for the certificate record.
///
/// The gate compares a scalar, not the payload. A certificate riding the
/// telemetry channel naturally presents the *certified* value (unchanged),
/// so the gate cannot see the event. A certificate on its own channel has
/// no such natural scalar, so the natural choice is the verdict code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertValueMode {
    /// The certified telemetry value (the value the certificate is about).
    CertifiedValue,
    /// The verdict code (ACCEPT = 0, REFUSE-* = 3..=12).
    VerdictCode,
}

impl CertValueMode {
    pub fn name(self) -> &'static str {
        match self {
            CertValueMode::CertifiedValue => "certified-value",
            CertValueMode::VerdictCode => "verdict-code",
        }
    }
}

/// What a telemetry record carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadPolicy {
    /// The canonical row bytes (12 bytes) — the receiver can replay.
    RowBytes,
    /// The honest-core chain head at that row (32 bytes).
    Digest32,
}

impl PayloadPolicy {
    pub fn name(self) -> &'static str {
        match self {
            PayloadPolicy::RowBytes => "rowbytes",
            PayloadPolicy::Digest32 => "digest32",
        }
    }
}

/// How the certificate survived, as seen by the receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertState {
    /// No certificate record reached the receiver.
    Absent,
    /// A record reached the receiver but its bytes are not the certificate's
    /// bytes (the record cap cut it).
    Truncated,
    /// The certificate arrived byte-identically.
    Exact,
}

impl CertState {
    pub fn name(self) -> &'static str {
        match self {
            CertState::Absent => "absent",
            CertState::Truncated => "truncated",
            CertState::Exact => "exact",
        }
    }
}

/// Everything the simulation needs.
#[derive(Clone, Debug)]
pub struct SimConfig {
    /// Samples in the stream.
    pub rows: usize,
    /// Sample index where the produced stream first diverges.
    pub divergence_index: usize,
    /// The constant scalar value of every sample.
    pub steady_value: i32,
    /// Deadband width on the telemetry channel.
    pub band_delta: i32,
    /// Heartbeat on the telemetry channel, in seconds.
    pub band_heartbeat_s: u32,
    /// Deadband width on the certificate channel.
    pub cert_band_delta: i32,
    /// Heartbeat on the certificate channel, in seconds.
    pub cert_band_heartbeat_s: u32,
    /// Channel the certificate rides.
    pub cert_channel: usize,
    /// How the certificate is offered.
    pub cert_path: CertPath,
    /// What drives the gate for the certificate.
    pub cert_value: CertValueMode,
    /// The certificate's wire layout.
    pub layout: Layout,
    /// The verdict the certificate carries.
    pub verdict: honest_core::Verdict,
    /// What the telemetry records carry.
    pub payload_policy: PayloadPolicy,
    /// Publish a steady "no divergence yet" verdict on the certificate
    /// channel first, so the channel has a last-sent reference to gate
    /// against.
    pub seed_cert_channel: bool,
    /// Also ship the divergent sample's telemetry row (so the only gaps in
    /// the received stream are the ones coalescing made).
    pub ship_divergent_row: bool,
    /// `(start, count)`: these samples share one timestamp — a burst.
    pub burst: Option<(usize, usize)>,
    /// Length of a link window, in seconds.
    pub window_seconds: u32,
    /// Packet budget per window.
    pub window_packets: u32,
    /// Byte budget per window.
    pub window_bytes: u32,
    /// How many link windows the run covers.
    pub windows: u32,
}

impl SimConfig {
    /// A configuration with the spike's defaults.
    pub fn new(rows: usize, divergence_index: usize) -> Self {
        SimConfig {
            rows,
            divergence_index,
            steady_value: 215,
            band_delta: 50,
            band_heartbeat_s: 60,
            cert_band_delta: 50,
            cert_band_heartbeat_s: 60,
            cert_channel: 1,
            cert_path: CertPath::OfferTelemetry,
            cert_value: CertValueMode::VerdictCode,
            layout: Layout::MetaPlusDigest16,
            verdict: honest_core::Verdict::refuse(honest_core::Refusal::Inconsistent),
            payload_policy: PayloadPolicy::RowBytes,
            seed_cert_channel: true,
            ship_divergent_row: true,
            burst: None,
            window_seconds: 60,
            window_packets: 20,
            window_bytes: 20 * MTU as u32,
            windows: 2,
        }
    }
}

/// One record offered to the link.
#[derive(Clone, Debug)]
struct Emission {
    t: u32,
    channel: usize,
    value: i32,
    payload: Vec<u8>,
    path: CertPath,
    is_cert: bool,
}

/// What the simulation measured.
#[derive(Clone, Debug)]
pub struct SimResult {
    /// How the certificate arrived.
    pub cert_state: CertState,
    /// The certificate bytes the producer offered.
    pub cert_bytes: Vec<u8>,
    /// Rows the receiver got back on the telemetry channel.
    pub rows_received: usize,
    /// Records the receiver got back on the certificate channel.
    pub cert_records_received: usize,
    /// Bytes on the wire.
    pub bytes_on_wire: usize,
    /// Frames packed (packets spent).
    pub frames: usize,
    /// Link windows used.
    pub windows_used: u32,
    /// Samples the deadband suppressed.
    pub suppressed: u64,
    /// Samples the deadband let through.
    pub passed: u64,
    /// Records committed to transmission.
    pub sent: u64,
    /// Records the queue dropped.
    pub queue_dropped: u64,
    /// Queue drops per priority class.
    pub dropped_by_priority: [u64; 3],
    /// Frame refusals by the byte budget.
    pub byte_refusals: u64,
    /// Frame refusals by the packet budget.
    pub packet_refusals: u64,
    /// The certificate was refused by the link outright (payload over the
    /// record cap on the alarm path).
    pub cert_refused_oversize: bool,
    /// The certificate was offered through the gate but the record was
    /// silently truncated to the record cap.
    pub cert_silently_truncated: bool,
    /// The certificate was queued but never reached the wire.
    pub cert_queued_unsent: bool,
    /// Whether the received rows replay against the producer's anchor.
    pub replay: Option<Result<honest_core::Outcome, honest_core::Fault>>,
    /// The first missing sample index, if the rows carry their index.
    pub first_gap: Option<u32>,
}

/// Timestamp of sample `i`, honouring a burst.
fn sample_time(i: usize, burst: Option<(usize, usize)>) -> u32 {
    match burst {
        Some((start, count)) if i >= start && i < start + count => start as u32,
        _ => i as u32,
    }
}

/// Build the list of records the producer offers to the link.
///
/// The certificate is *always* offered, at the moment the divergence is
/// detected. `ship_divergent_row` additionally ships the divergent
/// sample's own telemetry row.
fn build_plan(cfg: &SimConfig, stream: &Stream) -> (Vec<Emission>, Vec<Vec<u8>>) {
    let meta = cert::meta_bytes(&cfg.verdict, cfg.divergence_index as u32);
    let cert_payloads = cfg.layout.payloads(&meta, &stream.head_at_divergence);
    let verdict_code = cert::verdict_byte(&cfg.verdict) as i32;

    let mut plan = Vec::new();

    if cfg.seed_cert_channel {
        // The standing "no divergence yet" verdict on the certificate
        // channel: it gives that channel a last-sent reference to gate
        // against, and its scalar value is the ACCEPT code (0).
        let steady_meta = cert::meta_bytes(&honest_core::Verdict::Accept, 0);
        plan.push(Emission {
            t: 0,
            channel: 1,
            value: cert::verdict_byte(&honest_core::Verdict::Accept) as i32,
            payload: steady_meta.to_vec(),
            path: CertPath::OfferTelemetry,
            is_cert: false,
        });
    }

    for i in 0..cfg.rows {
        let t = sample_time(i, cfg.burst);

        if i == cfg.divergence_index {
            // The certificate: the rare event under test.
            let value = match cfg.cert_value {
                CertValueMode::CertifiedValue => stream.values[i],
                CertValueMode::VerdictCode => verdict_code,
            };
            for p in &cert_payloads {
                plan.push(Emission {
                    t,
                    channel: cfg.cert_channel,
                    value,
                    payload: p.clone(),
                    path: cfg.cert_path,
                    is_cert: true,
                });
            }
            if !cfg.ship_divergent_row {
                continue;
            }
        }

        let payload = match cfg.payload_policy {
            PayloadPolicy::RowBytes => stream.rows[i].to_vec(),
            PayloadPolicy::Digest32 => stream.heads[i].to_vec(),
        };
        plan.push(Emission {
            t,
            channel: 0,
            value: stream.values[i],
            payload,
            path: CertPath::OfferTelemetry,
            is_cert: false,
        });
    }

    (plan, cert_payloads)
}

/// Run the simulation.
pub fn run(cfg: &SimConfig) -> SimResult {
    let stream = synth::synthesize(cfg.rows, cfg.divergence_index, cfg.steady_value);
    let (plan, cert_payloads) = build_plan(cfg, &stream);

    let mut link = DeadbandLink::<CH, N, MTU>::new(cfg.window_bytes, cfg.window_packets);
    link.set_channel(0, cfg.band_delta, cfg.band_heartbeat_s);
    link.set_channel(1, cfg.cert_band_delta, cfg.cert_band_heartbeat_s);

    let mut frames = 0usize;
    let mut bytes_on_wire = 0usize;
    let mut pending_bytes = 0usize;
    let mut received: Vec<(u8, Priority, Vec<u8>)> = Vec::new();
    let mut cert_queued = false;
    let mut cert_refused_oversize = false;
    let mut cert_silently_truncated = false;

    // Pack one frame, if the ledger allows one.
    macro_rules! pack_one {
        () => {{
            let mut buf = [0u8; MTU];
            match link.pack_next(&mut buf) {
                Ok(0) => false,
                Ok(n) => {
                    frames += 1;
                    bytes_on_wire += n;
                    pending_bytes = pending_bytes.saturating_sub(n - FRAME_OVERHEAD);
                    let mut out = [Record::new(0, Priority::Telemetry, 0, 0, &[]); 16];
                    match decode_frame(&buf[..n], &mut out) {
                        Ok(count) => {
                            for r in &out[..count] {
                                received.push((r.channel, r.priority, r.payload().to_vec()));
                            }
                        }
                        Err(_) => {
                            // A frame that does not decode is rejected as a
                            // whole; its records never reach the receiver.
                        }
                    }
                    true
                }
                Err(_) => {
                    // Ledger refusal: the queue is left exactly as it was,
                    // so the records wait for the next window.
                    false
                }
            }
        }};
    }

    let mut windows_used = 0u32;
    for w in 0..cfg.windows {
        windows_used += 1;
        let window_start = w * cfg.window_seconds;
        let window_end = window_start + cfg.window_seconds;

        for em in plan
            .iter()
            .filter(|e| e.t >= window_start && e.t < window_end)
        {
            let rec_len = 9 + em.payload.len().min(deadband_link::MAX_PAYLOAD);
            match em.path {
                CertPath::Alarm => {
                    let outcome = link.alarm(em.channel, &em.payload, em.t);
                    match outcome {
                        Some(push) => {
                            if push.is_stored() {
                                pending_bytes += rec_len;
                                if em.is_cert {
                                    cert_queued = true;
                                }
                            }
                        }
                        None => {
                            // Payload longer than the record cap: the link
                            // refuses to build a record at all.
                            if em.is_cert {
                                cert_refused_oversize = true;
                            }
                        }
                    }
                    if em.is_cert {
                        // README batching rule: transmit when an alarm is queued.
                        while pack_one!() {}
                    }
                }
                _ => {
                    let priority = if em.path == CertPath::OfferAlarmPriority {
                        Priority::Alarm
                    } else {
                        Priority::Telemetry
                    };
                    let outcome =
                        link.offer_record(em.channel, em.value, priority, &em.payload, em.t);
                    if em.is_cert {
                        match outcome {
                            OfferOutcome::Suppressed => {}
                            OfferOutcome::Queued(push) => {
                                if push.is_stored() {
                                    cert_queued = true;
                                    pending_bytes += rec_len;
                                    // `offer_record` builds the record with
                                    // `Record::new`, which truncates a
                                    // payload past the cap in silence.
                                    if em.payload.len() > deadband_link::MAX_PAYLOAD {
                                        cert_silently_truncated = true;
                                    }
                                }
                            }
                        }
                    } else if outcome.is_send() {
                        pending_bytes += rec_len;
                    }
                }
            }

            // README batching rule: transmit when a full frame is available.
            while pending_bytes + FRAME_OVERHEAD >= MTU {
                if !pack_one!() {
                    break;
                }
            }
        }

        // Last seconds of the window: flush what is left.
        while pack_one!() {}

        // The link drops: the budget resets, the queue survives.
        link.reconnect();
    }

    // What the receiver has.
    let cert_bytes = cert_payloads.concat();
    let mut cert_state = CertState::Exact;
    for p in &cert_payloads {
        let exact = received.iter().any(|(_, _, pay)| pay == p);
        let truncated = received
            .iter()
            .any(|(_, _, pay)| !pay.is_empty() && pay.len() < p.len() && p.starts_with(pay));
        if exact {
            continue;
        }
        if truncated {
            if cert_state == CertState::Exact {
                cert_state = CertState::Truncated;
            }
        } else {
            cert_state = CertState::Absent;
        }
    }

    let rows_received: Vec<Vec<u8>> = received
        .iter()
        .filter(|(ch, _, _)| *ch == 0)
        .map(|(_, _, p)| p.clone())
        .collect();
    let cert_records_received = received.iter().filter(|(ch, _, _)| *ch == 1).count();

    let replay = match cfg.payload_policy {
        PayloadPolicy::RowBytes => Some(verify::replay_rows(&rows_received, &stream.anchor)),
        PayloadPolicy::Digest32 => None,
    };
    let first_gap = match cfg.payload_policy {
        PayloadPolicy::RowBytes => verify::first_gap(&rows_received, cfg.rows),
        PayloadPolicy::Digest32 => None,
    };

    SimResult {
        cert_state,
        cert_bytes,
        rows_received: rows_received.len(),
        cert_records_received,
        bytes_on_wire,
        frames,
        windows_used,
        suppressed: link.channel(0).suppressed + link.channel(1).suppressed,
        passed: link.channel(0).passed + link.channel(1).passed,
        sent: link.channel(0).sent + link.channel(1).sent,
        queue_dropped: link.queue.dropped,
        dropped_by_priority: link.queue.dropped_by_priority,
        byte_refusals: link.ledger.byte_refusals,
        packet_refusals: link.ledger.packet_refusals,
        cert_refused_oversize,
        cert_silently_truncated,
        cert_queued_unsent: cert_queued && cert_state != CertState::Exact,
        replay,
        first_gap,
    }
}
