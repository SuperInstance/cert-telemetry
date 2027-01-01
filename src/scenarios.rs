//! The pre-registered scenario matrix.
//!
//! Every scenario states, in `asked`, what the spike expects to find
//! *before* it is run. The runner compares that against what it measures.
//!
//! The pre-registered kill (from scout-a, unsoftened):
//! **"does coalescing drop the RARE first-divergence row?"**
//! If any band or burst setting drops it, the lane dies and the exact
//! setting is the negative result.
//!
//! The band settings swept here are:
//! - telemetry channel: delta 50 on a constant value 215 (so a repeat is
//!   0 away from the last sent value);
//! - certificate channel: delta 50 against a verdict-code value space of
//!   0..=12, and delta 8 sized to it.

use crate::cert::Layout;
use crate::sim::{CertPath, CertValueMode, PayloadPolicy, SimConfig};

/// One row of the matrix.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Stable name.
    pub name: &'static str,
    /// What the spike expects to find, stated in advance.
    pub asked: &'static str,
    /// The configuration to run.
    pub cfg: SimConfig,
}

/// The scenarios, in the order they are reported.
pub fn all_scenarios() -> Vec<Scenario> {
    let mut out = Vec::new();

    // -- Control: deadband off, so nothing is coalesced away. -------------
    let mut base = SimConfig::new(30, 15);
    base.band_delta = 0;
    base.cert_band_delta = 0;
    base.layout = Layout::MetaPlusDigest16;
    base.payload_policy = PayloadPolicy::RowBytes;
    base.windows = 2;
    out.push(Scenario {
        name: "control-deadband-off",
        asked: "With the deadband off, every sample is offered and the certificate reaches the receiver byte-identically; the receiver can then replay the chain against the anchor.",
        cfg: base.clone(),
    });

    // -- THE KILL: the certificate rides the telemetry channel, whose value
    //    is the value being certified. It does not move, so the gate is
    //    closed and the certificate is suppressed. ----------------------
    let mut shared = SimConfig::new(30, 15);
    shared.band_delta = 50;
    shared.band_heartbeat_s = 60;
    shared.cert_channel = 0;
    shared.cert_value = CertValueMode::CertifiedValue;
    shared.cert_path = CertPath::OfferTelemetry;
    shared.layout = Layout::MetaPlusDigest16;
    shared.seed_cert_channel = false;
    shared.windows = 2;
    out.push(Scenario {
        name: "kill-cert-on-telemetry-channel",
        asked: "THE KILL: the certificate rides the telemetry channel and presents the certified value, which does not move. The deadband gate is closed, the certificate is suppressed, and it never reaches the receiver.",
        cfg: shared.clone(),
    });

    // -- The same certificate on its own channel, gated by the verdict
    //    code, against a telemetry-scale delta. ---------------------------
    let mut gated = SimConfig::new(30, 15);
    gated.band_delta = 50;
    gated.cert_band_delta = 50;
    gated.cert_channel = 1;
    gated.cert_value = CertValueMode::VerdictCode;
    gated.cert_path = CertPath::OfferTelemetry;
    gated.layout = Layout::MetaPlusDigest16;
    gated.seed_cert_channel = true;
    gated.windows = 2;
    out.push(Scenario {
        name: "kill-cert-channel-delta-50",
        asked: "On a dedicated certificate channel the value space is the verdict code (0..=12), but the channel was configured with a telemetry-scale delta of 50: the gate is always closed and the certificate is suppressed.",
        cfg: gated.clone(),
    });

    // -- The same, with the delta sized to the value space. --------------
    let mut sized = gated.clone();
    sized.cert_band_delta = 8;
    out.push(Scenario {
        name: "fix-cert-channel-delta-8",
        asked: "With the certificate channel's delta sized to its own value space, the gate opens and the certificate is delivered byte-identically.",
        cfg: sized.clone(),
    });

    // -- Priority raised, but still offered through the deadband gate. ---
    let mut prio = gated.clone();
    prio.cert_path = CertPath::OfferAlarmPriority;
    out.push(Scenario {
        name: "probe-alarm-priority-through-gate",
        asked: "Raising the record's priority class to Alarm does NOT bypass the deadband gate: the certificate is still suppressed. Priority is an ordering class, not a coalescing class.",
        cfg: prio,
    });

    // -- The alarm path: the deadband bypassed outright. ------------------
    let mut alarm = gated.clone();
    alarm.cert_path = CertPath::Alarm;
    out.push(Scenario {
        name: "fix-alarm-path",
        asked: "The alarm path bypasses the deadband entirely, so the certificate is delivered byte-identically whatever the band settings.",
        cfg: alarm.clone(),
    });

    // -- The alarm path with a payload past the 32-byte record cap. ------
    let mut oversize = alarm.clone();
    oversize.layout = Layout::Digest32PlusMeta;
    out.push(Scenario {
        name: "probe-alarm-oversize-37-bytes",
        asked: "The 37-byte certificate does not fit a record: the alarm path refuses to build a record at all and the certificate never reaches the receiver.",
        cfg: oversize,
    });

    // -- The same oversize certificate offered through the deadband gate:
    //    the record is silently truncated to 32 bytes. The gate must open
    //    first (delta sized to the verdict-code space), else the certificate
    //    is suppressed at the gate and truncation is never exercised. ------
    let mut trunc = sized.clone();
    trunc.layout = Layout::Digest32PlusMeta;
    out.push(Scenario {
        name: "probe-oversize-silent-truncation",
        asked: "The 37-byte certificate offered through the gate is truncated to the 32-byte record cap in silence: the receiver gets bytes that are not the certificate, and nothing says so.",
        cfg: trunc,
    });

    // -- The certificate arriving inside a coalescing burst. -------------
    let mut burst = gated.clone();
    burst.burst = Some((13, 6));
    out.push(Scenario {
        name: "probe-cert-inside-burst",
        asked: "A certificate arriving inside a burst window is treated like its neighbours and shares their fate.",
        cfg: burst,
    });

    // -- The certificate arriving exactly at the heartbeat boundary. -----
    let mut beat = gated.clone();
    beat.cert_band_heartbeat_s = 15;
    out.push(Scenario {
        name: "probe-cert-at-heartbeat-boundary",
        asked: "A certificate whose channel has gone silent for a full heartbeat is sent by the heartbeat, not by the delta.",
        cfg: beat,
    });

    // -- Queue pressure: more passing samples than the window's packet
    //    budget can carry, so the queue overflows. ------------------------
    let mut pressure = gated.clone();
    pressure.band_delta = 0;
    pressure.rows = 120;
    pressure.divergence_index = 60;
    pressure.window_seconds = 120;
    pressure.windows = 2;
    out.push(Scenario {
        name: "probe-queue-pressure-telemetry-cert",
        asked: "Under queue overflow a certificate queued as Telemetry is among the victims: the overflow policy drops the lowest-priority oldest record, so the rare certificate is evicted before the steady ones.",
        cfg: pressure.clone(),
    });

    let mut pressure_alarm = pressure.clone();
    pressure_alarm.cert_path = CertPath::Alarm;
    out.push(Scenario {
        name: "probe-queue-pressure-alarm-cert",
        asked: "Under the same queue overflow, a certificate queued as Alarm is not the victim: the overflow policy drops a lower-priority record instead.",
        cfg: pressure_alarm,
    });

    // -- Byte cost: naive ship vs coalesced ship vs priority-preserved. --
    let mut naive = SimConfig::new(120, 60);
    naive.band_delta = 0;
    naive.cert_band_delta = 0;
    naive.layout = Layout::MetaPlusDigest16;
    naive.payload_policy = PayloadPolicy::RowBytes;
    naive.window_seconds = 120;
    naive.windows = 2;
    out.push(Scenario {
        name: "cost-naive-ship",
        asked: "Naive ship: no deadband, every sample on the wire.",
        cfg: naive.clone(),
    });

    let mut coalesced = naive.clone();
    coalesced.band_delta = 50;
    coalesced.cert_band_delta = 50;
    out.push(Scenario {
        name: "cost-coalesced-unprotected",
        asked: "Coalesced ship: deadband on, certificate unprotected.",
        cfg: coalesced.clone(),
    });

    let mut protected = coalesced.clone();
    protected.cert_path = CertPath::Alarm;
    out.push(Scenario {
        name: "cost-coalesced-priority-preserved",
        asked:
            "Priority-preserved coalescing: deadband on, certificate on the never-coalesce path.",
        cfg: protected,
    });

    // -- Byte cost of the record shape itself. ---------------------------
    let mut digest = naive.clone();
    digest.payload_policy = PayloadPolicy::Digest32;
    out.push(Scenario {
        name: "cost-digest32-payload",
        asked: "Carrier cost with the 32-byte chain head as the telemetry payload: one record per frame instead of three.",
        cfg: digest,
    });

    out
}
