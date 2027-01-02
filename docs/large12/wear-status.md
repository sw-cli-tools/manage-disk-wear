# large12 -- drive wear status

Host: large12, Arch Linux workstation (primary controller, 256 GB
RAM, RTX 5060 Ti). Drive table filled in from lsblk and
smartmontools 7.5 on 2026-12-20. Both spinning/SATA drives answer
through SAT bridges (smartctl device type "sat").

| Device       | Model                | Serial               | Size  | Transport |
| ------------ | -------------------- | -------------------- | ----- | --------- |
| /dev/nvme0n1 | NX-2TB 2280          | 0025553000012        | 1.9T  | nvme      |
| /dev/sda     | ORICO                | YS2024079572911337HP | 119.2G | sat bridge |
| /dev/sdb     | HGST HUH721010ALE604 | 2YG7XAWD             | 9.1T  | sat bridge |

Entries (newest first):

## 2026-12-27T10:32:32-08:00

- /dev/nvme0n1 (NX-2TB 2280, SN 0025553000012): wear 0%, spare 100%, 0.44 TB written, media errors 0, 31 C
- /dev/sda (ORICO, SN YS2024079572911337HP): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 34 C
- /dev/sdb (HGST HUH721010ALE604, SN 2YG7XAWD): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 32 C

Step 031 baseline notes: raw data_units_written 867261 (x 512,000 B
= 0.444 TB), power_on_hours 5561. Since the 2026-12-20 capture the
drive added 41,022 units = about 21 GB, roughly 3 GB/day -- modest
against a 2 TB drive at 0% wear. /dev/sda power_on_hours 4030;
/dev/sdb power_on_hours 60406 (about 6.9 years of spin time).
First wearctl snapshot collection: TOML series stored under
snapshots/ (uncommitted), so fleetctl system now renders the
Drive Wear section for this node.

## 2026-12-20T16:50:29-08:00

- /dev/nvme0n1 (NX-2TB 2280, SN 0025553000012): wear 0%, spare 100%, 0.42 TB written, media errors 0, 31 C
- /dev/sda (ORICO, SN YS2024079572911337HP): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 33 C
- /dev/sdb (HGST HUH721010ALE604, SN 2YG7XAWD): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 32 C

ISSUE-1: the 14:55 entry below overstated NVMe TB written 500x
(one data unit is 512,000 bytes, not 256 MB). Raw units recorded
here: 826239 = 0.423 TB. The NVMe is nowhere near a write-rate
concern at 0.42 TB against 0% wear.

## 2026-12-20T14:55:00-08:00

- /dev/nvme0n1 (NX-2TB 2280, SN 0025553000012): wear 0%, spare 100%, 211.5 TB written, media errors 0, 32 C
- /dev/sda (ORICO, SN YS2024079572911337HP): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 33 C
- /dev/sdb (HGST HUH721010ALE604, SN 2YG7XAWD): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 32 C

First capture (smartctl -x -j 7.5, full JSONs kept as parser
fixtures). Note the NVMe's 211.5 TB written against 0% wear --
the endurance estimate has barely moved, but the write rate makes
weekly tracking worthwhile. The SATA drives expose no ATA error
log over their bridges; "unknown" until a capture path provides
one.

Superseded by the 16:50 entry above: the TB figure here was
computed with the wrong data-unit size (ISSUE-1). The SATA values
and temperatures remain accurate; the NVMe's real total is 0.42
TB, and the write-rate concern was unfounded.
