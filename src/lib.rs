//! # cert-telemetry — spike
//!
//! One question: **does deadband-link's deadband coalescing drop the rare
//! first-divergence certificate row that honest-core produces?**
//!
//! The spike is a measurement, not a library. It synthesises a telemetry
//! stream in which all but one row is a steady-state repeat and exactly one
//! row is a first-divergence certificate, ships that stream through
//! `deadband-link 0.1.3` (the published crate, as a dependency), and checks
//! at the receiver whether the certificate arrived byte-identically.
//!
//! `deadband-link` is used as published. Nothing in this crate reimplements
//! its coalescing, its queue or its packer — see `src/sim.rs`.
//!
//! Evidence labels used in [SPIKE-RESULTS.md]: `[proved]` (read in a
//! cited file), `[measured]` (observed by a command this session),
//! `[design]` (our choice), `[inferred]` (reasoned, not executed).

#![doc = include_str!("../README.md")]

pub mod cert;
pub mod scenarios;
pub mod sim;
pub mod synth;
pub mod verify;

pub use cert::Layout;
pub use scenarios::{all_scenarios, Scenario};
pub use sim::{CertPath, CertState, PayloadPolicy, SimConfig, SimResult, CH, MTU, N};
