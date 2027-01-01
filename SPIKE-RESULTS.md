# SPIKE-RESULTS — cert-telemetry

**Question (scout-a, seam-7, unsoftened):** *"Does deadband coalescing drop the RARE first-divergence certificate row?"*

**Pre-registered kill:** if ANY band/burst setting drops the first-divergence row, the naive answer is confirmed; then evaluate deadband-link's real priority store-and-forward capability as the fix and measure its preservation + byte cost.

**Verdict: BUILD-AS-CRATE** — the naive answer is confirmed (coalescing drops the rare row in every unprotected band/burst setting), but the published `deadband-link 0.1.3` already contains the fix: its `alarm()` path + priority store-and-forward preserves the certificate byte-identically at ≤ 32-byte payload layouts, for +0 to +9 bytes. The deliverable is therefore a thin cert-row *convention* crate on top of the two published crates — not a new transport, and not a new deadband-link feature (that would duplicate primitives the published crate already has, and would drag honest-core certificate semantics into a zero-dependency `no_std` transport).

Date: 2026-12-30. Reproduce: `cargo run --release --bin cert-telemetry` (regenerates `results/matrix.md`), `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.

## Method

- The spike **drives the published crates as dependencies**: `deadband-link 0.1.3` (coalescing, queue, ledger, packer, frame integrity — none reimplemented) and `honest-core 0.1.1` (real SHA-256 chain, anchor, verifier). [proved: dependency declarations in `Cargo.toml`; every field the sim reads was checked against the published sources in the cargo registry cache.]
- **Time-stepped window model**: samples arrive once per second (or share one timestamp in a burst); link windows of `window_seconds` with byte/packet budgets; frames packed under the crate README's batching rule (transmit on alarm queued, on a full frame, or flush at window end); `reconnect()` at window end resets budgets, queue survives.
- **Determinism**: there is no RNG anywhere in the path — the simulation is deterministic by construction, so the scenario order in `src/scenarios.rs` *is* the fixed seed; repeated runs are byte-identical. [measured: two consecutive runner invocations produced identical output.]
- Outcomes are kept **distinct**: `PRESERVED` (byte-identical at receiver) / `DROPPED` (suppressed at the gate, evicted from the queue, or silently truncated — the measured column says which) / `REFUSED-OVERSIZE` (the link built no record at all).
- Evidence labels: **[proved]** read in a cited file · **[measured]** observed by a command this session · **[design]** our choice · **[inferred]** reasoned, not executed.

## Asked vs measured

Full pre-registered text of every `asked` is in `results/matrix.md`; condensed here. 16 scenarios, all run 2026-12-30, release build.

| scenario | asked (condensed) | measured | certificate | verdict |
|---|---|---|---|---|
| `control-deadband-off` | deadband off → every sample offered, cert byte-identical, chain replays | 30/30 rows, replay `Anchored { records: 30 }` | exact | **PRESERVED** |
| `kill-cert-on-telemetry-channel` | cert on telemetry channel w/ certified value → gate closed → suppressed | 1/30 rows, 30 suppressed, replay FAIL Count | absent | **DROPPED** |
| `kill-cert-channel-delta-50` | telemetry-scale delta on verdict-code space → gate always closed | 1/30 rows, 30 suppressed | absent | **DROPPED** |
| `fix-cert-channel-delta-8` | delta sized to value space (0..=12) → gate opens | 1/30 rows, cert through | exact | **PRESERVED** |
| `probe-alarm-priority-through-gate` | `Priority::Alarm` via `offer_record` does NOT bypass the gate | 1/30 rows, 30 suppressed | absent | **DROPPED** |
| `fix-alarm-path` | `alarm()` bypasses deadband entirely | 1/30 rows, cert through | exact | **PRESERVED** |
| `probe-alarm-oversize-37-bytes` | 37-byte cert doesn't fit a record → link refuses | no record built | absent | **REFUSED-OVERSIZE** |
| `probe-oversize-silent-truncation` | 37-byte cert via gate → truncated to 32 B in silence | truncated flag set, queued-unsent | truncated | **DROPPED** |
| `probe-cert-inside-burst` | cert in a burst shares neighbours' fate | 30 suppressed | absent | **DROPPED** |
| `probe-cert-at-heartbeat-boundary` | heartbeat ≥ silence bounds → sent by heartbeat | heartbeat opened the gate | exact | **PRESERVED** |
| `probe-queue-pressure-telemetry-cert` | overflow evicts lowest-priority oldest → Telemetry cert is a victim | 91/120 rows, 30 queue drops (tel 30 / state 0 / alarm 0), 61 packet refusals, cert queued-unsent | absent | **DROPPED** |
| `probe-queue-pressure-alarm-cert` | same overflow → Alarm cert not the victim | 90/120 rows, 30 drops (all Telemetry), 0 Alarm victims | exact | **PRESERVED** |
| `cost-naive-ship` | no deadband, every sample on the wire | 91/120 rows — packet budget caps it; 30 drops, cert queued-unsent | absent | **DROPPED** |
| `cost-coalesced-unprotected` | deadband on, cert unprotected | 2/120 rows (steady value never moves); heartbeat saved the cert | exact | **PRESERVED** |
| `cost-coalesced-priority-preserved` | deadband on, cert on the never-coalesce path | 2/120 rows, alarm path | exact | **PRESERVED** |
| `cost-digest32-payload` | 32-byte head payload: one record per frame | 40/120 rows, 40 frames, 69 drops, 102 packet refusals, cert evicted | absent | **DROPPED** |

## The kill, per setting

**The naive answer is confirmed.** [measured] Every coalescing configuration that leaves the certificate unprotected drops it:

1. cert riding the telemetry channel with the certified (non-moving) value → suppressed at the gate (`kill-cert-on-telemetry-channel`);
2. cert on its own channel but with a telemetry-scale delta against the verdict-code value space (0..=12) → gate always closed (`kill-cert-channel-delta-50`);
3. cert arriving inside a burst → shares the suppressed neighbours' fate (`probe-cert-inside-burst`);
4. cert queued as Telemetry under queue overflow → evicted as lowest-priority-oldest (`probe-queue-pressure-telemetry-cert`).

The deadband-off control preserves and replays (`Anchored { records: 30 }`), so the drops are caused by the policy layers, not by the harness. [measured]

## The priority-class fix — what the published API actually has

Checked against the published `deadband-link 0.1.3` source (registry cache), not assumed: [proved]

- **`DeadbandLink::alarm(idx, payload, now_s) -> Option<PushOutcome>`** — "bypasses the deadband (alarms are not samples) and takes `Priority::Alarm`". Returns `None` when the payload exceeds `MAX_PAYLOAD = 32`: the link builds **no record** — a typed refusal, not a silent drop.
- **`offer_record(..., Priority::Alarm, ...)`** — goes through `DeadbandLink::enqueue`, which runs the channel gate **first**. Priority therefore does *not* bypass coalescing; it is purely an ordering class (Alarm > State > Telemetry) and an eviction-protection class. [measured: `probe-alarm-priority-through-gate` → absent.]
- **Overflow policy** (`queue.rs`): victim is lowest-priority, oldest; incoming stored only if its priority ≥ victim's; every drop counted in `Queue::dropped` and `dropped_by_priority`. [proved + measured: pressure scenarios show tel 30 / state 0 / alarm 0 victims in both variants, but only the Alarm-class cert survives.]
- **What it does NOT have**: no record fragmentation ("a record is never split", `packer.rs`), no persistence (queue is RAM), no ack/retransmit. A certificate whose statement exceeds 32 bytes cannot ride atomically; the `Split` layout exists in this spike only to expose the half-delivery risk.

**Measured preservation of the fixed variant** (`CertPath::Alarm`, layout `MetaPlusDigest16`): preserved in the control regime, under mis-sized band, under burst-adjacent timing (heartbeat), and under queue pressure — the only path preserved in *all four* regimes. [measured]

## Byte cost

Frame math vs the 80-byte MTU (`FRAME_HEADER = 2` + records `9 + payload_len` + `FRAME_TRAILER = 6`): [proved: `record.rs`, `packer.rs`]

- Record body budget per frame: `80 − 8 = 72` bytes.
- Cert `MetaPlusDigest16`: 21-byte payload → 30-byte encoded record. With two 12-byte telemetry rows (21 B each): `2 + 30 + 21 + 21 + 6 = 80` — **the certificate rides a full frame with zero waste**. Alone: `2 + 30 + 6 = 38` bytes.
- Full statement `meta+digest32` (37-byte payload) exceeds the 32-byte cap → refused (alarm) or truncated (offer); keeping it whole would need two records, which this link cannot deliver atomically.

Measured totals ([measured], `results/matrix.md`):

| comparison | bytes | certificate |
|---|---|---|
| coalesced, cert unprotected (heartbeat-lucky) | 102 B | preserved |
| coalesced, cert on alarm path | 102 B | preserved — **protection is byte-free here** |
| queue pressure, cert as Telemetry | 2173 B | dropped |
| queue pressure, cert as Alarm | 2182 B | preserved — **+9 B** for preservation |
| naive ship, no deadband | 2173 B | dropped anyway (packet budget) |
| digest32 carrier | 1974 B | dropped (41-byte records eat the budget) |
| control (deadband off) | 762 B | preserved, chain replays |

## Verdict rationale

- **Not dead**: preservation is measured, byte cost is +0…+9 B, and the receiver-side honest-core chain makes silent coalescing visible (every DROPPED scenario failed replay with `Count` and `first_gap` names the missing row).
- **Not fold-into-deadband-link**: the capability already exists published — `alarm()` is documented as "Rare, must-not-lose events. Bypass deadband, jump the queue." A cert feature inside deadband-link would duplicate it and push honest-core verdict/digest semantics into a zero-dependency `no_std` transport crate (wrong layering; [inferred] from the crate's declared boundaries).
- **Build-as-crate**: the missing piece is the *convention* — shape the certificate to ≤ 32-byte payload, send it via `alarm()`, and verify at the receiver. API sketch for the thin crate:

```rust
// cert-telemetry (thin convention crate; the spike's sim becomes its test suite)
pub fn certificate_record(verdict: &Verdict, row_index: u32, head: &Digest) -> Vec<u8> {
    // Layout::MetaPlusDigest16 — 21 bytes: verdict byte (from Refusal::ALL
    // order) + row index u32 LE + 16 bytes of chain head. Never > MAX_PAYLOAD.
}

pub fn send_certificate(link: &mut DeadbandLink::<2, 32, 80>, ch: usize,
                        rec: &[u8], t: u32) -> Result<(), Oversize> {
    match link.alarm(ch, rec, t) {          // the published never-coalesce path
        Some(p) if p.is_stored() => Ok(()), // evictions visible via link.queue
        Some(_) => Err(Oversize::Dropped),  // queue rejected it (shouldn't: Alarm)
        None => Err(Oversize::TooLong),     // > 32 bytes: link built no record
    }
}

pub fn receiver_check(received: &[[u8]], offered: &[u8], anchor: &Anchor)
    -> Result<Outcome, Fault>; // byte-exact cert match + honest-core replay
```

Constraint the crate must carry: if the full statement (verdict + row index + full 32-byte head) must survive, it needs **two** records or an application-level split — deadband-link has no fragmentation primitive, so the crate either truncates evidence (16-byte head, as measured) or ships head-then-meta as two alarm records and accepts half-delivery risk ([design], stated plainly).

## Findings

1. **[measured] The kill is real**: every unprotected coalescing setting tested drops the rare first-divergence row — cert-on-telemetry-channel, telemetry-scale delta on the verdict-code space, and burst all suppress it at the gate; queue overflow evicts it when queued as Telemetry. The deadband-off control preserves and replays (`Anchored { records: 30 }`).
2. **[proved + measured] Priority class alone does not protect against coalescing**: `Priority::Alarm` through `offer_record` is still gated (`enqueue` runs the gate first); it is an ordering + eviction class only. The pre-registered probe behaved exactly as declared.
3. **[proved + measured] The published `alarm()` path is the only unconditional protection**: it bypasses the deadband, jumps the queue, and survived every regime tested including Telemetry-flood overflow (0 Alarm victims); the Telemetry cert in the same flood was queued-but-never-transmitted.
4. **[proved + measured] The 32-byte record cap is the binding constraint on certificate shape**: the 37-byte full statement is refused (alarm) or silently truncated (offer); `MetaPlusDigest16` (21 B payload → 30 B encoded) fits one full 80-byte frame alongside two row records with zero waste (`2+30+21+21+6 = 80`). Records are never split — full-statement atomicity is impossible on this link as published.
5. **[measured] The budget ledger is a second, independent dropper**: `cost-naive-ship` (no deadband at all) delivered only 91/120 rows and still lost the certificate to packet-budget eviction; the digest32 carrier was worse (40 frames, 69 drops). "Turn off the deadband" does not make the rare row safe.
6. **[measured] Heartbeat is a conditional safety net, and the chain makes loss visible**: a certificate-channel heartbeat ≤ the divergence time preserved the cert (73 B), but burst + delta-50 still dropped it; every DROPPED scenario failed honest-core replay (`Count`) with `first_gap` naming the missing row — a receiver holding the anchor can always detect silent coalescing.

## What was broken in the prior state (failure modes)

1. **Rename not propagated**: the cert-state field was renamed `cert_still_queued` → `cert_queued_unsent` in `sim.rs`, but the runner still referenced the old name → `E0609`, build dead exactly there; the session stream cut mid-fix. Lesson: grep every target after a rename, build immediately.
2. **Stale artifact from the discarded first model**: `results/matrix.md` on disk predated the rebuilt time-stepped model — its scenario names (`baseline-no-coalescing`, `cost-rowbytes-payload`, …) do not exist in the rebuilt `scenarios.rs`, and its control row claimed *DROPPED with 9 queue drops under deadband-off*, which is impossible under the published crate's semantics. A resumer who trusted it would have "confirmed" the kill from a broken model. Lesson: regenerate artifacts after a model rebuild, or label them stale.
3. **Pre-registration/implementation mismatch**: `probe-oversize-silent-truncation` was built on the gate-closed (delta-50) config, so its pre-registered truncation outcome was unreachable — the cert was suppressed before truncation could happen. Fixed to the delta-sized base so the asked outcome is actually exercised. Lesson: a scenario's config must be able to reach its asked outcome.
4. **Unreachable wildcard arm** in `verdict_byte` (`Verdict` is exhaustive, not `non_exhaustive`) — a warning that would fail `clippy -D warnings`. Removed.
5. **Runner ran the whole matrix twice** (once per table) and wrote `results/matrix.md` relative to CWD instead of the manifest dir. Now: one pass, results reused, output path anchored to `CARGO_MANIFEST_DIR`.
6. **No test gate**: `tests/` existed but was empty; `results/_probe.txt` was a stray write-probe. Tests added (7, green); the stray file left untouched as it is not spike output.

## Reproduce

```
cargo build --release
cargo run --release --bin cert-telemetry   # writes results/matrix.md
cargo test                                  # 7 integration assertions
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
