//! wearctl: the drive wear command line. `cli` defines and
//! dispatches the interface, `capture` probes the configured
//! drives, `snapshot` appends their readings to the snapshot
//! store, and `format` renders wear-status entries.

pub mod capture;
pub mod cli;
pub mod format;
pub mod snapshot;
