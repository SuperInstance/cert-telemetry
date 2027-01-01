# RESULTS — cert-telemetry 0.1.0 root-gate re-run

Date: 2026-12-31. Worktree: `/home/proart/tmp/wt-grok6-telemetry`.
Branch: `grok/grok6-telemetry-20261231`. HEAD before this docs commit:
`a052ac3e035ca3ec59c5732d41fb647588fd8de3`.

Evidence labels: `[proved]` read in a cited file · `[measured]` observed
by a command this session · `[design]` docs choice · `[inferred]`
reasoned, not executed.

PRE-REGISTRATION.md sha256, frozen before this re-run:
`bbec65fc8a253acba5c9c0c7d9369a294e507b45b0e4a7907456fc58853c7a89`.
The hash was rechecked after the runs and was unchanged.

## Disclosure

The batteries already existed. This pre-registration formalized them
after those tests were written, and before this root-gate re-run.
`git diff 92ded9c6 -- tests convention/tests` was empty after the re-run.
No test was re-tuned since commit `92ded9c6`. The only source change in
this docs pass is `src/lib.rs` including `README.md` so the crate
doctest compiles. Kill text was not retuned.

## Fresh runs

Machine: WSL2. Stable `rustc 1.99.1`. MSRV `rustc 1.70.0`.
`CARGO_TARGET_DIR` was unset. Commands used `--locked`.

### Spike package at this directory

| suite | stable | 1.70.0 |
|---|---|---|
| lib unit tests | 0/0 | 0/0 |
| bin unit tests | 0/0 | 0/0 |
| `tests/matrix.rs` | 7/7 | 7/7 |
| doctests | 1/1 | 1/1 |
| total | 8/8 | 8/8 |

The root gate's earlier count was the 7/7 integration tests. This re-run
adds the README doctest, which compiled and passed on both toolchains.

Spike outcomes, 7/7 on each toolchain:

| ID | Measured |
|---|---|
| S1 `control_preserves_and_replays` | passed |
| S2 `coalescing_kills_drop_the_rare_row` | passed |
| S3 `priority_class_alone_does_not_bypass_the_gate` | passed |
| S4 `alarm_path_preserves_byte_identically` | passed |
| S5 `oversize_cert_is_refused_or_truncated_never_silent` | passed |
| S6 `queue_pressure_evicts_telemetry_cert_not_alarm_cert` | passed |
| S7 `refusal_wire_codes_follow_refusal_all` | passed |

`cargo clippy --all-targets -- -D warnings`: clean.
`cargo fmt --check`: clean.

Declared dependencies: `honest-core = "0.1.1"`, `deadband-link = "0.1.3"`.
Locked resolution: `honest-core` 0.1.2, `deadband-link` 0.1.4.
`cargo tree --locked`: 2/2 dependencies, 0 further crates.

### Convention crate in `convention/`

| suite | stable | 1.70.0 |
|---|---|---|
| unit tests | 8/8 | 8/8 |
| `tests/convention.rs` | 5/5 | 5/5 |
| `tests/kill.rs` | 13/13 | 13/13 |
| doctests | 2/2 | 2/2 |
| total | 28/28 | 28/28 |

Convention clippy and fmt: clean.

## Convention kill results

Fresh `convention/tests/kill.rs` run. Each row passed on stable and on
1.70.0, 13/13.

| ID | Expected | Measured |
|---|---|---|
| K1 tampered telemetry row | `REFUSE-DIGEST` | refused |
| K2 malformed telemetry row | `REFUSE-MALFORMED` | refused |
| K3 forged telemetry digest | `REFUSE-DIGEST` | refused |
| K4 clean telemetry control | `PASS` | passed |
| K5 tampered certificate row | `REFUSE-DIGEST` | refused |
| K6 malformed certificate row | `REFUSE-MALFORMED` | refused |
| K7 forged certificate digest | `REFUSE-DIGEST` | refused |
| K8 clean certificate control | `PASS` | passed |
| M1 missing `status` | `REFUSE-MALFORMED` | refused |
| M2 unsorted keys | `REFUSE-MALFORMED` | refused |
| M3 unknown verdict code | `REFUSE-MALFORMED` | refused |
| C1 divergence telemetry | `PASS` | passed |
| C2 clean telemetry wire | `PASS` | passed |

- kills refused / kills planted = 6/6
- controls passed / controls = 4/4
- malformed refused / malformed planted = 5/5

The spike battery has 0/7 tests that plant a tampered row, a malformed
row, or a forged digest. Those plants are 6/6 refused in the convention
battery, counting K1, K2, K3, K5, K6, and K7.

## Convention fields

- Telemetry: `index`, `value`, `status`, `pad`. Wire length 12/12 bytes.
- Certificate metadata: verdict byte + `row_index`, 5/5 bytes.
- Certificate JSON fields, when the layout carries them: `layout`,
  `verdict`, `row_index`, `head`.
- Layouts: `digest32`, `digest32+meta`, `meta+digest27`, `meta+digest16`,
  `meta-only`, `split`. 6/6 layouts.
- Verdict bytes: 0..=12, 13/13 defined codes. Other bytes are malformed.

## Unmeasured

Consumer-vacuity of a decorative certificate was NOT measured in this
extraction. This re-run did not add that measurement. 0/1 vacuity arms
were run.

## Limits

- `SPIKE-RESULTS.md` remains in this directory as source context.
- The crate root has no `LICENSE-MIT` or `LICENSE-APACHE`. Those files
  exist under `convention/`.
- `Cargo.lock` is present for `--locked` and is gitignored.
- Nothing was published by this docs pass.
