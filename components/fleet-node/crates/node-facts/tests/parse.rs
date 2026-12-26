//! Parser tests over the committed sample outputs in `fixtures/`
//! (see its README for which are captures). No hardware.

use std::path::PathBuf;

use node_facts::filesystems::{parse_df, parse_mount_types};
use node_facts::host::{parse_boottime, parse_meminfo};

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn linux_file_systems() {
    let types = parse_mount_types(&fixture("linux-mounts.txt"));
    let found = parse_df(&fixture("linux-df.txt"), &types);
    let mounts: Vec<_> = found.iter().map(|f| f.mount_point.as_str()).collect();
    assert_eq!(mounts, ["/dev/shm", "/", "/home", "/mnt/archive disk"]);
    let home = &found[2];
    assert_eq!(home.device, "/dev/nvme0n1p2");
    assert_eq!(home.fs_type.as_deref(), Some("btrfs"));
    assert_eq!(home.size_bytes, 1_921_724_608 * 1024);
    assert_eq!(home.used_bytes, 412_345_678 * 1024);
    assert_eq!(home.free_bytes, 1_411_234_567 * 1024);
    assert_eq!(
        found[3].fs_type.as_deref(),
        Some("xfs"),
        "escaped space in mounts"
    );
    assert_eq!(
        found[0].fs_type.as_deref(),
        Some("tmpfs"),
        "RAM disks are kept"
    );
}

#[test]
fn macos_file_systems() {
    let types = parse_mount_types(&fixture("macos-mount.txt"));
    let found = parse_df(&fixture("macos-df.txt"), &types);
    let mounts: Vec<_> = found.iter().map(|f| f.mount_point.as_str()).collect();
    assert_eq!(
        mounts,
        [
            "/",
            "/System/Volumes/VM",
            "/System/Volumes/Data",
            "/Volumes/Build Scratch"
        ]
    );
    assert!(found.iter().all(|f| f.fs_type.as_deref() == Some("apfs")));
    assert_eq!(found[3].device, "/dev/disk5s1");
    assert_eq!(found[3].free_bytes, 1_140_964_018 * 1024);
}

#[test]
fn unknown_type_is_none_not_a_guess() {
    let found = parse_df(&fixture("linux-df.txt"), &Default::default());
    assert!(found.iter().all(|f| f.fs_type.is_none()));
    assert_eq!(
        found.len(),
        5,
        "without types, devtmpfs cannot be told apart"
    );
}

#[test]
fn junk_df_output_is_empty_not_a_panic() {
    for text in [
        "",
        "Filesystem\n",
        "header\nonly three fields\n",
        "h\n% % % %\n",
        "h\na b c d 5% \n",
    ] {
        assert!(parse_df(text, &Default::default()).is_empty(), "{text:?}");
    }
    assert!(parse_mount_types("x\n on \n ( \n").len() <= 3);
}

#[test]
fn meminfo_total() {
    let text = "MemTotal:       16473148 kB\nMemFree:        15107412 kB\n";
    assert_eq!(parse_meminfo(text), Some(16_473_148 * 1024));
    assert_eq!(parse_meminfo("MemFree: 1 kB\n"), None);
    assert_eq!(parse_meminfo("MemTotal: lots kB\n"), None);
}

#[test]
fn macos_boot_time() {
    let text = fixture("macos-boottime.txt");
    assert_eq!(parse_boottime(&text, 1_766_703_600), Some(3600));
    assert_eq!(parse_boottime(&text, 5), None, "clock before boot");
    assert_eq!(parse_boottime("nonsense", 5), None);
}
