//! Labels from made-up directories and `diskutil` text; nothing
//! here reads the machine's own drives.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use drive_labels::{Source, linux, macos, read};

fn root(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("drive-labels-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A made-up machine: `sda` with `sda1` (label "backup 2019")
/// and `sda2`, which holds an opened LUKS volume `dm-0` labeled
/// "vault"; `nvme0n1` with an unlabeled `nvme0n1p1`; `sdb`
/// labeled as a whole drive.
fn machine(dir: &Path) -> Source {
    let (dev, labels, sys) = (dir.join("dev"), dir.join("by-label"), dir.join("block"));
    for d in [&dev, &labels] {
        fs::create_dir_all(d).unwrap();
    }
    for name in ["sda", "sda1", "sda2", "dm-0", "nvme0n1", "nvme0n1p1", "sdb"] {
        fs::write(dev.join(name), "").unwrap();
        fs::create_dir_all(sys.join(name).join("holders")).unwrap();
    }
    for part in ["sda/sda1", "sda/sda2", "sda/queue", "nvme0n1/nvme0n1p1"] {
        fs::create_dir_all(sys.join(part)).unwrap();
    }
    fs::create_dir_all(sys.join("sda2/holders/dm-0")).unwrap();
    symlink(dev.join("sda1"), labels.join("backup\\x202019")).unwrap();
    symlink(dev.join("dm-0"), labels.join("vault")).unwrap();
    symlink(dev.join("sdb"), labels.join("scratch")).unwrap();
    Source {
        by_label: labels,
        class_block: sys,
        diskutil: None,
    }
}

#[test]
fn a_label_is_read_as_its_owner_wrote_it() {
    assert_eq!(linux::unescape("backup\\x202019"), "backup 2019");
    assert_eq!(linux::unescape("plain"), "plain");
    assert_eq!(linux::unescape("odd\\x"), "odd\\x");
    assert_eq!(linux::unescape("a\\xzzb"), "a\\xzzb");
}

#[test]
fn a_file_system_has_the_label_of_its_device() {
    let dir = root("fs");
    let labels = read(machine(&dir));
    let dev = |name: &str| dir.join("dev").join(name).display().to_string();
    assert_eq!(
        labels.filesystem(&dev("sda1"), "/backup").as_deref(),
        Some("backup 2019")
    );
    assert_eq!(labels.filesystem(&dev("nvme0n1p1"), "/"), None);
    assert_eq!(labels.filesystem("tmpfs", "/tmp"), None);
}

#[test]
fn a_drive_has_the_labels_of_what_is_on_it() {
    let dir = root("drive");
    let labels = read(machine(&dir));
    let dev = |name: &str| dir.join("dev").join(name).display().to_string();
    // Its partition, and the volume opened on its other partition.
    assert_eq!(labels.drive(&dev("sda"), &[]), ["backup 2019", "vault"]);
    // A drive labeled as a whole.
    assert_eq!(labels.drive(&dev("sdb"), &[]), ["scratch"]);
    assert!(labels.drive(&dev("nvme0n1"), &[]).is_empty());
}

#[test]
fn a_missing_label_directory_means_no_labels() {
    let dir = root("none");
    let source = Source {
        by_label: dir.join("absent"),
        class_block: dir.join("absent"),
        diskutil: None,
    };
    let labels = read(source);
    assert_eq!(labels.filesystem("/dev/sda1", "/"), None);
    assert!(labels.drive("/dev/sda", &[]).is_empty());
}

#[test]
fn mounted_slices_name_a_drive_where_the_device_tree_cannot() {
    let dir = root("slices");
    let source = Source {
        by_label: dir.join("absent"),
        class_block: dir.join("absent"),
        diskutil: None,
    };
    let labels = read(source);
    let mounted = [
        ("/dev/disk4s1".to_string(), "Photos".to_string()),
        ("/dev/disk4s2".to_string(), "Photos".to_string()),
        ("/dev/disk10s1".to_string(), "Other".to_string()),
        ("/dev/disk1s1".to_string(), "Data".to_string()),
    ];
    assert_eq!(labels.drive("/dev/disk4", &mounted), ["Photos"]);
    // disk1 is not a part of disk10s1.
    assert_eq!(labels.drive("/dev/disk1", &mounted), ["Data"]);
    assert!(labels.drive("/dev/disk0", &mounted).is_empty());
}

#[test]
fn the_volume_name_is_read_from_diskutil_text() {
    let named = "   Device Identifier:         disk4s1\n   Volume Name:               My Passport\n   Mounted:                   Yes\n";
    assert_eq!(
        macos::parse_volume_name(named).as_deref(),
        Some("My Passport")
    );
    let none = "   Volume Name:               Not applicable (no file system)\n";
    assert_eq!(macos::parse_volume_name(none), None);
    assert_eq!(macos::parse_volume_name("   Volume Name:\n"), None);
    assert_eq!(
        macos::parse_volume_name("Could not find disk: /nowhere\n"),
        None
    );
}
