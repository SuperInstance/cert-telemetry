//! The certificate row: what a first-divergence assertion looks like on the wire.
//!
//! The certificate asserts three things: the verdict (from honest-core's
//! closed refusal vocabulary), where the first divergence is, and the
//! evidence (the honest-core chain head at that row).
//!
//! `deadband-link` caps a record payload at `MAX_PAYLOAD = 32` bytes, so
//! the layouts below differ in how they fit inside that cap. The mapping
//! from `honest_core::Refusal` to a wire byte is derived mechanically from
//! `Refusal::ALL` (the crate's own declared order) — see [refusal_byte].

use honest_core::{Digest, Refusal, Verdict};

/// Bytes of the certificate metadata: verdict byte + row index u32 LE.
pub const META_LEN: usize = 5;

/// Wire byte for an `honest_core::Refusal`, derived from `Refusal::ALL`.
///
/// `0xFF` means "not one of the ten declared kinds", which cannot happen
/// for a `Refusal` value but is kept so a corrupt byte is visible.
pub fn refusal_byte(r: Refusal) -> u8 {
    match Refusal::ALL.iter().position(|x| *x == r) {
        Some(i) => 3 + i as u8,
        None => 0xFF,
    }
}

/// Wire byte for an `honest_core::Verdict`.
///
/// 0 = ACCEPT, 1 = INCONCLUSIVE, 2 = COULD-NOT-LOOK, 3 + i = the i-th entry
/// of `Refusal::ALL`. The string codes stay the ones honest-core publishes
/// (`"ACCEPT"`, `"REFUSE-STALE"`, ...); this is a compact carrier for them.
pub fn verdict_byte(v: &Verdict) -> u8 {
    match v {
        Verdict::Accept => 0,
        Verdict::Inconclusive => 1,
        Verdict::CouldNotLook => 2,
        Verdict::Refuse { why, .. } => refusal_byte(*why),
    }
}

/// The certificate metadata bytes.
pub fn meta_bytes(verdict: &Verdict, row_index: u32) -> [u8; META_LEN] {
    let mut out = [0u8; META_LEN];
    out[0] = verdict_byte(verdict);
    out[1..5].copy_from_slice(&row_index.to_le_bytes());
    out
}

/// The wire layouts for a certificate row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// `[head: 32]` — the full honest-core chain head, nothing else.
    Digest32,
    /// `[meta: 5][head: 32]` — 37 bytes, one byte past the record cap.
    Digest32PlusMeta,
    /// `[meta: 5][head: 27]` — 32 bytes, truncated digest.
    MetaPlusDigest27,
    /// `[meta: 5][head: 16]` — 21 bytes, truncated digest.
    MetaPlusDigest16,
    /// `[meta: 5]` — 5 bytes, no digest at all.
    MetaOnly,
    /// Two records: `[head: 32]` and `[meta: 5]`.
    Split,
}

impl Layout {
    /// The name used in the results table.
    pub fn name(self) -> &'static str {
        match self {
            Layout::Digest32 => "digest32",
            Layout::Digest32PlusMeta => "digest32+meta",
            Layout::MetaPlusDigest27 => "meta+digest27",
            Layout::MetaPlusDigest16 => "meta+digest16",
            Layout::MetaOnly => "meta-only",
            Layout::Split => "split",
        }
    }

    /// The payload(s) this layout puts on the wire.
    ///
    /// More than one payload means more than one record: a layout that does
    /// not fit one record has to be split, and a split certificate can be
    /// half-delivered.
    pub fn payloads(self, meta: &[u8], head: &Digest) -> Vec<Vec<u8>> {
        match self {
            Layout::Digest32 => vec![head[..].to_vec()],
            Layout::Digest32PlusMeta => {
                let mut p = meta.to_vec();
                p.extend_from_slice(head);
                vec![p]
            }
            Layout::MetaPlusDigest27 => {
                let mut p = meta.to_vec();
                p.extend_from_slice(&head[..27]);
                vec![p]
            }
            Layout::MetaPlusDigest16 => {
                let mut p = meta.to_vec();
                p.extend_from_slice(&head[..16]);
                vec![p]
            }
            Layout::MetaOnly => vec![meta.to_vec()],
            Layout::Split => vec![head[..].to_vec(), meta.to_vec()],
        }
    }

    /// Bytes the certificate statement occupies before any truncation.
    pub fn statement_len(self) -> usize {
        match self {
            Layout::Digest32 => 32,
            Layout::Digest32PlusMeta => 37,
            Layout::MetaPlusDigest27 => 32,
            Layout::MetaPlusDigest16 => 21,
            Layout::MetaOnly => 5,
            Layout::Split => 37,
        }
    }
}
