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
    // Real capture from max (macOS 26.5), plus one hand-added
    // external volume whose mount point holds a space.
    let types = parse_mount_types(&fixture("macos-mount.txt"));
    let found = parse_df(&fixture("macos-df.txt"), &types);
    let mounts: Vec<_> = found.iter().map(|f| f.mount_point.as_str()).collect();
    assert_eq!(
        mounts,
        [
            "/",
            "/System/Volumes/VM",
            "/System/Volumes/Preboot",
            "/System/Volumes/Update",
            "/System/Volumes/xarts",
            "/System/Volumes/iSCPreboot",
            "/System/Volumes/Hardware",
            "/System/Volumes/Data",
            "/private/var/run/com.apple.security.cryptexd/mnt/\
             com.apple.MobileAsset.MetalToolchain-v17.6.109.0.Whb64j",
            "/Volumes/Build Scratch",
        ],
        "devfs and the autofs map are left out"
    );
    assert!(found.iter().all(|f| f.fs_type.as_deref() == Some("apfs")));
    let data = &found[7];
    assert_eq!(data.device, "/dev/disk3s5");
    assert_eq!(data.free_bytes, 50_528_988 * 1024);
    assert_eq!(found[9].device, "/dev/disk6s1");
    assert_eq!(found[9].free_bytes, 1_140_964_018 * 1024);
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
    assert_eq!(parse_meminfo(text, "MemTotal"), Some(16_473_148 * 1024));
    assert_eq!(parse_meminfo("MemFree: 1 kB\n", "MemTotal"), None);
    assert_eq!(parse_meminfo("MemTotal: lots kB\n", "MemTotal"), None);
}

#[test]
fn macos_boot_time() {
    let text = fixture("macos-boottime.txt");
    assert_eq!(parse_boottime(&text, 1_798_077_353), Some(3600));
    assert_eq!(parse_boottime(&text, 5), None, "clock before boot");
    assert_eq!(parse_boottime("nonsense", 5), None);
}

#[test]
fn memory_swap_and_load_are_read_from_each_system_s_own_text() {
    use node_facts::facts::{parse_load, parse_swapusage};
    let meminfo = "MemTotal:       16473148 kB\nMemFree:          200 kB\nMemAvailable:    8000000 kB\nSwapCached:  5 kB\nSwapTotal:       4194300 kB\nSwapFree:        1048575 kB\n";
    assert_eq!(
        parse_meminfo(meminfo, "MemAvailable"),
        Some(8_000_000 * 1024)
    );
    assert_eq!(parse_meminfo(meminfo, "SwapTotal"), Some(4_194_300 * 1024));
    assert_eq!(parse_meminfo(meminfo, "SwapFree"), Some(1_048_575 * 1024));
    assert_eq!(parse_meminfo(meminfo, "Swap"), None, "a key, not a prefix");
    assert_eq!(
        parse_load("0.52 0.41 0.30 1/823 4242\n"),
        Some([0.52, 0.41, 0.30])
    );
    assert_eq!(parse_load("{ 1.82 1.71 1.65 }\n"), Some([1.82, 1.71, 1.65]));
    assert_eq!(parse_load("0.5 high 0.3"), None);
    assert_eq!(parse_load(""), None);
    let swap = "total = 2048.00M  used = 1024.50M  free = 1023.50M  (encrypted)";
    assert_eq!(
        parse_swapusage(swap),
        Some((2048 * 1024 * 1024, 1_074_266_112))
    );
    assert_eq!(
        parse_swapusage("total = 0.00M  used = 0.00M  free = 0.00M"),
        Some((0, 0))
    );
    assert_eq!(parse_swapusage("total = lots"), None);
}
