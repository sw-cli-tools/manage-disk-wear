//! The name an owner gave a drive or a file system, where the
//! system records one. Read-only, and never invented: a drive
//! without a name has none, and the caller says so.
//!
//! On Linux a name is a file system label (`e2label`, `mkfs -L`,
//! `btrfs filesystem label`), which udev lists in
//! `/dev/disk/by-label`; a drive carries the labels of the file
//! systems on it, found through its partitions and what is
//! stacked on them (LUKS, LVM) in `/sys/class/block`. On macOS
//! it is the volume name that `diskutil info` prints; the same
//! text names the physical store of an APFS volume, which is
//! how the internal drive gets the names of its volumes.
//!
//! Modules: `linux` (the label directory and the block device
//! tree), `macos` (`diskutil info` text), `lookup` (the labels
//! of one machine, asked by file system or by drive).

pub mod linux;
pub mod lookup;
pub mod macos;

pub use lookup::{Labels, Source, Volume, read};
