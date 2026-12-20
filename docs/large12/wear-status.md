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
