//! The labels of one machine, asked by file system or by drive.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::linux::device_name;

/// Where the labels are read from.
#[derive(Debug, Clone)]
pub struct Source {
    /// udev's label directory (`/dev/disk/by-label`).
    pub by_label: PathBuf,
    /// The block device tree (`/sys/class/block`).
    pub class_block: PathBuf,
    /// The `diskutil` program; `None` where there is none to ask
    /// (every system but macOS).
    pub diskutil: Option<PathBuf>,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            by_label: "/dev/disk/by-label".into(),
            class_block: "/sys/class/block".into(),
            diskutil: cfg!(target_os = "macos").then(|| "/usr/sbin/diskutil".into()),
        }
    }
}

/// The labels read from a source.
#[derive(Debug, Clone)]
pub struct Labels {
    source: Source,
    names: BTreeMap<String, String>,
}

/// One mounted file system: its label and what holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    /// The label, when it has one.
    pub label: Option<String>,
    /// Device paths of what holds it.
    pub on: Vec<String>,
}

/// Read the labels of this machine.
pub fn read(source: Source) -> Labels {
    Labels {
        names: crate::linux::by_label(&source.by_label),
        source,
    }
}

impl Labels {
    /// The label of the file system on `device`, mounted at
    /// `mount`; `None` when it has none. Sources that are not
    /// devices (`tmpfs`, a network share) have none.
    pub fn filesystem(&self, device: &str, mount: &str) -> Option<String> {
        self.volume(device, mount).label
    }

    /// The label of the file system on `device`, mounted at
    /// `mount`, and the devices that hold it: the device itself,
    /// or for a macOS APFS volume its physical stores.
    pub fn volume(&self, device: &str, mount: &str) -> Volume {
        let mut volume = Volume {
            label: None,
            on: vec![device.to_string()],
        };
        if !device.starts_with('/') {
            return volume;
        }
        volume.label = device_name(device).and_then(|name| self.names.get(&name).cloned());
        let diskutil = self.source.diskutil.as_deref();
        if let Some(text) = diskutil.and_then(|d| crate::macos::info(d, mount)) {
            volume.label = volume
                .label
                .or_else(|| crate::macos::parse_volume_name(&text));
            let stores = crate::macos::parse_physical_stores(&text);
            if !stores.is_empty() {
                volume.on = stores;
            }
        }
        volume
    }

    /// The labels of the file systems on the drive `device`, in
    /// the order found, each once; empty when none is known.
    /// `mounted` is the machine's file systems as (a device
    /// that holds it, label), from `volume`: where the block device tree does not say what is
    /// on a drive (macOS), a file system counts as on it when
    /// its device is the drive's or a slice of it (`disk4s1` of
    /// `disk4`, `sdb1` of `sdb`, `nvme0n1p2` of `nvme0n1`).
    pub fn drive(&self, device: &str, mounted: &[(String, String)]) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let mut add = |label: &String| {
            if !found.contains(label) {
                found.push(label.clone());
            }
        };
        let Some(name) = device_name(device) else {
            return found;
        };
        let members = crate::linux::members(&self.source.class_block, &name);
        members
            .iter()
            .filter_map(|m| self.names.get(m))
            .for_each(&mut add);
        let slice_of = |other: &str| {
            let Some(rest) =
                device_name(other).and_then(|o| o.strip_prefix(&name).map(String::from))
            else {
                return false;
            };
            // After a name that ends in a digit comes `p` or `s`
            // before the slice number: `disk1` is not a part of
            // `disk10s1`.
            let digits = match name.ends_with(|c: char| c.is_ascii_digit()) {
                true => rest.strip_prefix(['p', 's']).filter(|d| !d.is_empty()),
                false => Some(rest.as_str()),
            };
            digits.is_some_and(|d| d.chars().all(|c| c.is_ascii_digit()))
        };
        mounted
            .iter()
            .filter(|(other, _)| slice_of(other))
            .for_each(|(_, label)| add(label));
        found
    }
}
