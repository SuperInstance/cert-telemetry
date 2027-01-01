//! The synthesised stream: steady-state repeats, one first divergence.
//!
//! The stream is a chain of `honest-core` rows. Every row is a canonical
//! 12-byte record: `[index u32 LE][value i32 LE][status u8][pad u8 x 3]`.
//! `status == 1` marks the row where the produced stream first diverges
//! from the declared expected stream. The chain over the produced rows is a
//! real `honest_core::Chain`, so the digest carried by a certificate is a
//! real chain head, computed by `honest-core` and not by this crate.

use honest_core::{Anchor, Chain, Digest};

/// Domain separation for this spike's chains.
pub const DOMAIN: &[u8] = b"cert-telemetry/v1";
/// Declared genesis bytes of the stream.
pub const GENESIS: &[u8] = b"declared telemetry constraints";
/// Canonical row length in bytes.
pub const ROW_LEN: usize = 12;

/// A synthesised stream and the honest-core chain over its rows.
#[derive(Clone, Debug)]
pub struct Stream {
    /// Produced rows, in order.
    pub rows: Vec<[u8; ROW_LEN]>,
    /// The declared expected rows (what the producer should have produced).
    pub expected_rows: Vec<[u8; ROW_LEN]>,
    /// The scalar value of each row, as fed to the link's deadband gate.
    pub values: Vec<i32>,
    /// Index of the first row where produced and expected disagree.
    pub divergence_index: usize,
    /// Chain head after each row.
    pub heads: Vec<Digest>,
    /// Chain head at the divergence.
    pub head_at_divergence: Digest,
    /// Anchor for the whole chain.
    pub anchor: Anchor,
}

impl Stream {
    /// The first index where the produced row differs from the expected row.
    ///
    /// Recomputed from the rows, not taken from the constructor, so it is a
    /// property of the data rather than of the caller.
    pub fn first_divergence_index(&self) -> Option<usize> {
        self.rows
            .iter()
            .zip(self.expected_rows.iter())
            .position(|(a, b)| a != b)
    }
}

/// Build a stream of `n` rows whose scalar value never moves.
///
/// The scalar value is constant on purpose: the spike must separate
/// *rarity* (the row happens once) from *movement* (the row's value moved),
/// because a deadband that gates on movement would otherwise make the
/// question trivial.
pub fn synthesize(n: usize, divergence_index: usize, steady_value: i32) -> Stream {
    assert!(n > 0, "a stream needs at least one row");
    assert!(
        divergence_index < n,
        "the divergence must be inside the stream"
    );

    let mut chain = Chain::new(DOMAIN, GENESIS);
    let mut rows = Vec::with_capacity(n);
    let mut expected_rows = Vec::with_capacity(n);
    let mut values = Vec::with_capacity(n);
    let mut heads = Vec::with_capacity(n);

    for i in 0..n {
        let mut row = [0u8; ROW_LEN];
        row[0..4].copy_from_slice(&(i as u32).to_le_bytes());
        row[4..8].copy_from_slice(&steady_value.to_le_bytes());
        let mut expected = row;
        if i == divergence_index {
            // The produced row carries the divergence; the expected row does not.
            row[8] = 1;
        } else {
            // Both agree on "no divergence here".
            expected[8] = 1;
        }
        chain.append(&row);
        heads.push(chain.head());
        rows.push(row);
        expected_rows.push(expected);
        values.push(steady_value);
    }

    let head_at_divergence = heads[divergence_index];
    let anchor = chain.anchor();

    Stream {
        rows,
        expected_rows,
        values,
        divergence_index,
        heads,
        head_at_divergence,
        anchor,
    }
}
