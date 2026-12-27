//! S.M.A.R.T. probing: run `smartctl -x -j` per configured device
//! and normalize NVMe and ATA wear fields into one drive report.
//!
//! Layout: `runner` spawns smartctl with explicit arguments and
//! reports typed failures that keep the raw output; `report` holds
//! the normalized `DriveReport` and the `normalize` entry point;
//! `nvme` and `ata` fill in the protocol-specific halves.

pub mod ata;
pub mod nvme;
pub mod report;
pub mod runner;

pub use report::{AtaWear, DriveKind, DriveReport, Media, NvmeWear, normalize};
pub use runner::{ProbeError, run, usable_output};
