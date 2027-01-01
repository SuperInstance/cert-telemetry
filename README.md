# cert-telemetry

A stranger can check two things in this directory, and they are not the
same check.

The cargo package at this path is the measurement spike. It asks whether
`deadband-link` coalescing drops the rare first-divergence certificate
row. Its integration battery is `tests/matrix.rs`.

The cert-row convention crate is `convention/`. That crate types the
rows, exports canonical JSON with sorted keys, seals the JSON with
SHA-256, and refuses a row whose seal does not re-derive. Tampered rows
and forged digests return `REFUSE-DIGEST`. Malformed rows return
`REFUSE-MALFORMED`. A clean row with the matching seal returns `PASS`.

`SPIKE-RESULTS.md` stays in this directory as the spike's source record.
The scenario table it cites is `results/matrix.md`.

## What the convention defines

Telemetry row, 12 bytes:

```text
[index u32 LE][value i32 LE][status u8][pad u8 x 3]
```

Fields: `index`, `value`, `status`, `pad`. `status == 1` marks the
first-divergence row.

Certificate metadata is 5 bytes: verdict byte, then row index as u32 LE.
Verdict bytes are `0` ACCEPT, `1` INCONCLUSIVE, `2` COULD-NOT-LOOK, and
`3..=12` for the ten refusal codes in declared order:
`REFUSE-STALE`, `REFUSE-BUDGET`, `REFUSE-INFEASIBLE`, `REFUSE-EVIDENCE`,
`REFUSE-MALFORMED`, `REFUSE-INCONSISTENT`, `REFUSE-ORIENTATION`,
`REFUSE-DELTA`, `REFUSE-UNCERTIFIED-CLAIM`, `REFUSE-RUNG`.

Layouts: `digest32`, `digest32+meta`, `meta+digest27`, `meta+digest16`,
`meta-only`, `split`. `meta+digest16` is 21 bytes and is the measured
transport shape. The record cap is 32 bytes.

The convention crate's canonical JSON uses those field names, keys
sorted, no extra whitespace. The seal is SHA-256 of that JSON. The
verifier re-derives the seal from the presented row.

## Composition

The spike package declares:

- `honest-core = "0.1.1"`
- `deadband-link = "0.1.3"`

Those are the only dependencies. The lockfile present for `--locked`
resolved `honest-core` 0.1.2 and `deadband-link` 0.1.4. `cargo tree`
shows no further crates. There is no third-party crate in that tree.

The convention crate in `convention/` has zero dependencies.

MSRV is 1.70. Edition is 2021.

## Check the wire convention

This doctest compiles against the spike package:

```rust
use cert_telemetry::cert::{meta_bytes, verdict_byte, Layout, META_LEN};
use cert_telemetry::synth::ROW_LEN;
use honest_core::{Refusal, Verdict};

assert_eq!(ROW_LEN, 12);
assert_eq!(META_LEN, 5);
assert_eq!(verdict_byte(&Verdict::Accept), 0);
assert_eq!(Layout::MetaPlusDigest16.statement_len(), 21);

let meta = meta_bytes(&Verdict::refuse(Refusal::Inconsistent), 15);
assert_eq!(meta[0], 8);
assert_eq!(&meta[1..5], &15u32.to_le_bytes());
```

Check the JSON seal and the refusal reasons in the convention crate:

```text
cd convention
cargo test
cargo +1.70.0 test
```

## Limits

- The spike measures transport. A preserved certificate is not, by
  itself, evidence that a consumer acted on the certificate.
- Consumer-vacuity of a decorative certificate was NOT measured in this
  extraction.
- The SHA-256 row seal is the convention crate's integrity check. It is
  not the honest-core chain head. The spike chain domain is
  `cert-telemetry/v1`.
- `digest32+meta` is 37 bytes and does not fit one 32-byte record.
  `split` is two records, so half-delivery is possible.
- This README does not claim the spike package implements canonical JSON
  or the SHA-256 verifier. Those live in `convention/`.
- Nothing in this docs pass publishes the crate. Root queues publish.
