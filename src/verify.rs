//! Receiver-side verification with honest-core.
//!
//! The receiver is given the rows it actually received and the producer's
//! anchor (read out of band, as honest-core's model requires) and asked to
//! replay the chain. Two questions:
//!
//! 1. Does the received stream still verify against the anchor?
//! 2. Can the receiver even notice a missing row?

use honest_core::{Anchor, Digest, Fault, Outcome, Verifier};

use crate::synth::{DOMAIN, GENESIS};

/// Replay the received rows against the producer's anchor.
///
/// `rows` are the canonical row bytes as received, in the order they
/// arrived. Rows the transport coalesced away are simply not here.
pub fn replay_rows(rows: &[Vec<u8>], anchor: &Anchor) -> Result<Outcome, Fault> {
    let mut v = Verifier::new(DOMAIN, GENESIS, Some(anchor))?;
    for row in rows {
        v.push(row.as_slice(), None, true)?;
    }
    v.finish()
}

/// The sample index carried inside a canonical row, if the row is one.
pub fn row_index(row: &[u8]) -> Option<u32> {
    if row.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([row[0], row[1], row[2], row[3]]))
}

/// The first sample index missing from the received rows.
///
/// The rows carry their own index, so a gap is visible to the receiver even
/// when the transport coalesced the row away silently.
pub fn first_gap(rows: &[Vec<u8>], expected_count: usize) -> Option<u32> {
    let mut seen: Vec<bool> = vec![false; expected_count];
    for row in rows {
        if let Some(i) = row_index(row) {
            if (i as usize) < expected_count {
                seen[i as usize] = true;
            }
        }
    }
    seen.iter().position(|s| !s).map(|i| i as u32)
}

/// Whether the head the receiver ended with is the producer's head.
pub fn head_matches(last: Option<&Digest>, anchor: &Anchor) -> bool {
    match last {
        Some(h) => *h == anchor.head,
        None => false,
    }
}
