# PRE-REGISTRATION — cert-telemetry 0.1.0 root-gate re-run

Frozen: 2026-12-31T23:36Z, before the fresh `cargo test` of this root-gate
re-run.

## Honest disclosure

The extraction tests were written before this file. The convention kill
battery in `convention/tests/kill.rs` was written on 2026-12-31 against
`convention/PRE-REGISTRATION.md`, which was frozen at
`03a52973b6f6e035aecf2f82fd0c84f9025871119419e439e65405c2da558e82`
before that crate's first test. The spike battery in `tests/matrix.rs`
predates the extraction.

This crate-root file formalizes those existing batteries after the tests
were written, and before this root-gate re-run. It does not invent new
kills and it does not change expected verdicts.

At freeze time, `git diff 92ded9c6 -- tests convention/tests src convention/src`
was empty. No test and no library source under those paths had changed
since commit `92ded9c6`. The only later commit on this branch is
`a052ac3e`, which changed `Cargo.toml` (`publish` and `repository`) and
did not touch tests.

The kill text below is not retuned after measuring.

Two-number law: every rate prints its denominator.

## What a stranger is checking

Two batteries already exist. They are kept separate.

1. Spike transport battery: `tests/matrix.rs`, 7 tests. This is the
   battery the root gate counted as 7/7. It checks whether the rare
   certificate row survives `deadband-link`, using `honest-core` replay.
2. Convention integrity battery: `convention/tests/kill.rs`. It checks
   typed rows, canonical JSON, the SHA-256 seal, and the verifier.

## Spike battery, frozen expected outcomes

| ID | Test | Expected |
|---|---|---|
| S1 | `control_preserves_and_replays` | certificate `Exact`; replay `Anchored { records: 30 }` |
| S2 | `coalescing_kills_drop_the_rare_row` | three scenarios leave the certificate `Absent` |
| S3 | `priority_class_alone_does_not_bypass_the_gate` | certificate `Absent` |
| S4 | `alarm_path_preserves_byte_identically` | certificate `Exact`; not refused oversize; not silently truncated |
| S5 | `oversize_cert_is_refused_or_truncated_never_silent` | alarm path refused and `Absent`; offer path truncated |
| S6 | `queue_pressure_evicts_telemetry_cert_not_alarm_cert` | telemetry cert `Absent`; alarm cert `Exact`; alarm eviction victims 0 |
| S7 | `refusal_wire_codes_follow_refusal_all` | `META_LEN == 5`; refusal byte `3+i`; ACCEPT byte 0; INCONSISTENT byte 8 |

Spike tests: 7. Report `spike_passed/spike_tests`.

Clean control in this battery: S1. Transport kills: S2 and S3.

This spike battery does not contain a tampered-row test, a malformed-row
test, or a forged-digest test. Those plants are in the convention battery.

## Convention integrity battery, frozen expected outcomes

Copied from the existing `convention/tests/kill.rs` assertions. Named
refusal reasons: `REFUSE-MALFORMED`, `REFUSE-DIGEST`. Clean pass: `PASS`.

| ID | Plant | Expected |
|---|---|---|
| K1 | Tampered telemetry row: T0 JSON with `status` changed from 0 to 1; presented digest remains the T0 seal | `REFUSE-DIGEST` |
| K2 | Malformed telemetry row: T0 wire truncated to 11 bytes; presented digest remains the T0 seal | `REFUSE-MALFORMED` |
| K3 | Forged digest: T0 JSON unchanged; presented digest is the T0 forged seal | `REFUSE-DIGEST` |
| K4 | Clean control: T0 JSON and the T0 seal | `PASS` |
| K5 | Tampered certificate row: C0 JSON with `row_index` changed from 15 to 16; presented digest remains the C0 seal | `REFUSE-DIGEST` |
| K6 | Malformed certificate row: C0 `meta+digest16` wire with verdict byte 13; presented digest remains the C0 seal | `REFUSE-MALFORMED` |
| K7 | Forged digest: C0 JSON unchanged; presented digest is the C0 forged seal | `REFUSE-DIGEST` |
| K8 | Clean control: C0 JSON and the C0 seal | `PASS` |
| M1 | T0 JSON with the `status` key removed | `REFUSE-MALFORMED` |
| M2 | T0 JSON with keys in reverse order and the T0 seal | `REFUSE-MALFORMED` |
| M3 | C0 JSON with `verdict` set to `REFUSE-UNKNOWN` | `REFUSE-MALFORMED` |
| C1 | T1 JSON and the T1 seal | `PASS` |
| C2 | T0 wire bytes and the T0 seal | `PASS` |

Fixture seals, already pinned by the convention pre-registration:

- T0 `c655bba6da5d85fb8df085c45123baeb268f272a7f4893ead8889f1b5dcf0f66`
- T1 `666699019dcd4b39f0b45944f88ffb0cbcaf55609ecfaca3959d7ee0f5749b76`
- C0 `826800d783cb34148ec02a20690d392a442cf1b138879c1b3caa150b80b46166`
- T0 forged `c655bba6da5d85fb8df085c45123baeb268f272a7f4893ead8889f1b5dcf0f60`
- C0 forged `826800d783cb34148ec02a20690d392a442cf1b138879c1b3caa150b80b46160`

Kill plants: 6 (K1, K2, K3, K5, K6, K7). Report `kills_refused/kills_planted`.
Clean controls: 4 (K4, K8, C1, C2). Report `controls_passed/controls`.
Malformed plants: 5 (K2, K6, M1, M2, M3). Report `malformed_refused/malformed_planted`.

## Convention fields

Telemetry: `index`, `value`, `status`, `pad`. Wire length 12.
Certificate: `layout`, and the fields that layout carries: `verdict`,
`row_index`, `head`.
Layouts: `digest32`, `digest32+meta`, `meta+digest27`, `meta+digest16`,
`meta-only`, `split`.

## Unmeasured

Consumer-vacuity of a decorative certificate was not measured in the
extraction and is not part of this re-run.

## Stop rule

If any frozen expected verdict disagrees with the measured verdict, the
disagreement stays in RESULTS.md. The expected verdict is not edited.
