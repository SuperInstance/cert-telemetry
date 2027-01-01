//! Integration gate for the spike: the pre-registered outcomes that must
//! hold, checked against the published `deadband-link` / `honest-core`.
//!
//! The simulation is deterministic (no RNG), so these assertions are
//! reproducible from the scenario definitions alone.

use cert_telemetry::cert::{refusal_byte, verdict_byte, META_LEN};
use cert_telemetry::scenarios::all_scenarios;
use cert_telemetry::sim::{run, CertState};
use honest_core::{Outcome, Refusal, Verdict};

fn scenario(name: &str) -> cert_telemetry::Scenario {
    all_scenarios()
        .into_iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("scenario {} is pre-registered", name))
}

#[test]
fn control_preserves_and_replays() {
    let r = run(&scenario("control-deadband-off").cfg);
    assert_eq!(r.cert_state, CertState::Exact);
    assert_eq!(r.replay, Some(Ok(Outcome::Anchored { records: 30 })));
}

#[test]
fn coalescing_kills_drop_the_rare_row() {
    // THE KILL: cert on the telemetry channel with the certified value.
    let kill = run(&scenario("kill-cert-on-telemetry-channel").cfg);
    assert_eq!(kill.cert_state, CertState::Absent);
    assert!(kill.suppressed >= 30);

    // A telemetry-scale delta on the verdict-code value space also kills.
    let wrong_delta = run(&scenario("kill-cert-channel-delta-50").cfg);
    assert_eq!(wrong_delta.cert_state, CertState::Absent);

    // A burst shares the neighbours' fate.
    let burst = run(&scenario("probe-cert-inside-burst").cfg);
    assert_eq!(burst.cert_state, CertState::Absent);
}

#[test]
fn priority_class_alone_does_not_bypass_the_gate() {
    // Priority is an ordering/eviction class, not a coalescing class:
    // Priority::Alarm through offer_record is still gated.
    let r = run(&scenario("probe-alarm-priority-through-gate").cfg);
    assert_eq!(r.cert_state, CertState::Absent);
}

#[test]
fn alarm_path_preserves_byte_identically() {
    let r = run(&scenario("fix-alarm-path").cfg);
    assert_eq!(r.cert_state, CertState::Exact);
    assert!(!r.cert_refused_oversize);
    assert!(!r.cert_silently_truncated);
}

#[test]
fn oversize_cert_is_refused_or_truncated_never_silent() {
    // Alarm path: the link builds no record at all.
    let refused = run(&scenario("probe-alarm-oversize-37-bytes").cfg);
    assert!(refused.cert_refused_oversize);
    assert_eq!(refused.cert_state, CertState::Absent);

    // Offer path: the record is truncated to the cap, and the sim says so.
    let trunc = run(&scenario("probe-oversize-silent-truncation").cfg);
    assert!(trunc.cert_silently_truncated);
    assert_eq!(trunc.cert_state, CertState::Truncated);
}

#[test]
fn queue_pressure_evicts_telemetry_cert_not_alarm_cert() {
    let tel = run(&scenario("probe-queue-pressure-telemetry-cert").cfg);
    assert_eq!(tel.cert_state, CertState::Absent);
    assert!(tel.cert_queued_unsent);
    // The victims are Telemetry records; the certificate was one of them.
    assert!(tel.dropped_by_priority[0] > 0);

    let alarm = run(&scenario("probe-queue-pressure-alarm-cert").cfg);
    assert_eq!(alarm.cert_state, CertState::Exact);
    // No Alarm-class record was ever the eviction victim.
    assert_eq!(alarm.dropped_by_priority[2], 0);
}

#[test]
fn refusal_wire_codes_follow_refusal_all() {
    assert_eq!(META_LEN, 5);
    for (i, r) in Refusal::ALL.iter().enumerate() {
        assert_eq!(refusal_byte(*r), 3 + i as u8);
    }
    assert_eq!(verdict_byte(&Verdict::Accept), 0);
    assert_eq!(verdict_byte(&Verdict::refuse(Refusal::Inconsistent)), 8);
}
