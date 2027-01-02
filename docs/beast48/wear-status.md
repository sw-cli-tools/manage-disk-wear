# beast48 -- drive wear status

Host: beast48, Arch Linux server (dual Xeon E5-2680 v3, 24
cores/48 threads, 256 GB RAM). Drive table filled in from lsblk
and smartmontools 7.5 on 2026-12-20. Four backplane drives are
SAS (two NETAPP SSDs, two SEAGATE HDDs) and speak SCSI, not
ATA; smartctl exits 4 on them (a non-nominal SMART bit) while
health is passed and the telemetry is complete. The USB
mass-storage devices (File-Stor Gadget 21.2G, USB 3.2.1 FD
57.8G) and the DVD writer expose no SMART and are not tracked.

| Device       | Model            | Serial         | Size   | Transport |
| ------------ | ---------------- | -------------- | ------ | --------- |
| /dev/nvme0n1 | CT2000P3SSD8     | 2410E89D3C14   | 1.8T   | nvme      |
| /dev/sda     | CT1000BX500SSD1  | 2432E8BE0D9B   | 931.5G | sata      |
| /dev/sdb     | X438_S1635400ATD | S2GUNAAH503749 | 372.6G | sas       |
| /dev/sdc     | ST4000NM0063     | Z1Z7W154       | 3.6T   | sas       |
| /dev/sdd     | ST4000NM0063     | Z1Z50H0F       | 3.6T   | sas       |
| /dev/sde     | X438_S1635400ATD | S2GUNAAH503722 | 372.6G | sas       |

Entries (newest first):

## 2026-12-27T11:11:57-08:00

- /dev/nvme0n1 (CT2000P3SSD8, SN 2410E89D3C14): wear 0%, spare 100%, 1.05 TB written, media errors 0, 38 C
- /dev/sda (CT1000BX500SSD1, SN 2432E8BE0D9B): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 29 C
- /dev/sdb (X438_S1635400ATD, SN S2GUNAAH503749): health passed, endurance used 0%, defects 0, uncorrected r/w/v 0/0/0, 47 C
- /dev/sdc (ST4000NM0063, SN Z1Z7W154): health passed, endurance used unknown, defects 0, uncorrected r/w/v 0/0/0, 47 C
- /dev/sdd (ST4000NM0063, SN Z1Z50H0F): health passed, endurance used unknown, defects 0, uncorrected r/w/v 0/0/0, 53 C
- /dev/sde (X438_S1635400ATD, SN S2GUNAAH503722): health passed, endurance used 0%, defects 0, uncorrected r/w/v 0/0/0, 45 C

Step beast48-wear-baseline notes (smartctl -x -j, run with sudo;
the SAS drives exit 4, ISSUE-2). NVMe raw data_units_written
2,043,139 (x 512,000 B = 1.046 TB), power_on_hours 2,066, spare
threshold 5%. Since the 2026-12-20 16:46 capture it wrote 111,471
units = 57.1 GB in 162 power-on hours, about 8.5 GB/day; lifetime
average 0.51 GB per power-on hour. Power-on hours: sda 3,383, sdb
58,094, sdc 59,130, sdd 58,991, sde 58,094. The root drive sda
reports attribute 202 (Percent_Lifetime_Remain) normalized 99,
raw 1, average block erase count 10, and 5,609,730,761 LBAs
written (2.87 TB if an LBA is 512 bytes). Lifetime writes from the
SAS error counter logs: sdb 9.9 TB, sdc 200.3 TB, sdd 314.3 TB,
sde 4.7 TB. First wearctl snapshot collection at
11:18:38 stored the NVMe and sda under snapshots/ (uncommitted),
so fleetctl system now shows them; the SAS drives have no kind
yet (ISSUE-3).

## 2026-12-20T16:46:00-08:00

- /dev/nvme0n1 (CT2000P3SSD8, SN 2410E89D3C14): wear 0%, spare 100%, 0.99 TB written, media errors 0, 40 C
- /dev/sda (CT1000BX500SSD1, SN 2432E8BE0D9B): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 29 C
- /dev/sdb (X438_S1635400ATD, SN S2GUNAAH503749): health passed, endurance used 0%, defects 0, uncorrected r/w/v 0/0/0, 45 C
- /dev/sdc (ST4000NM0063, SN Z1Z7W154): health passed, endurance used unknown, defects 0, uncorrected r/w/v 0/0/0, 55 C
- /dev/sdd (ST4000NM0063, SN Z1Z50H0F): health passed, endurance used unknown, defects 0, uncorrected r/w/v 0/0/0, 60 C
- /dev/sde (X438_S1635400ATD, SN S2GUNAAH503722): health passed, endurance used 0%, defects 0, uncorrected r/w/v 0/0/0, 43 C

ISSUE-1: the 16:15 entry below overstated TB written 500x (units
x 0.000256 instead of units x 512,000 / 10^12); it stays for
history. Raw data units written this capture: 1,931,668
(= 0.99 TB), power-on 1,904 h, lifetime average 0.52 GB per
power-on hour. Power-on hours this capture: sda 3,221, sdb
57,932, sdc 58,968, sdd 58,829, sde 57,931. The NVMe absorbed
952 units (487 MB) between the 16:15 and 16:46 captures.

## 2026-12-20T16:15:00-08:00

- /dev/nvme0n1 (CT2000P3SSD8, SN 2410E89D3C14): wear 0%, spare 100%, 494.3 TB written, media errors 0, 39 C
- /dev/sda (CT1000BX500SSD1, SN 2432E8BE0D9B): health passed, reallocated 0, pending 0, uncorrectable 0, log errors unknown, 29 C
- /dev/sdb (X438_S1635400ATD, SN S2GUNAAH503749): health passed, endurance used 0%, defects 0, uncorrected r/w/v 0/0/0, 47 C
- /dev/sdc (ST4000NM0063, SN Z1Z7W154): health passed, endurance used unknown, defects 0, uncorrected r/w/v 0/0/0, 48 C
- /dev/sdd (ST4000NM0063, SN Z1Z50H0F): health passed, endurance used unknown, defects 0, uncorrected r/w/v 0/0/0, 53 C
- /dev/sde (X438_S1635400ATD, SN S2GUNAAH503722): health passed, endurance used 0%, defects 0, uncorrected r/w/v 0/0/0, 45 C

First capture (smartctl -x -j 7.5, run with sudo). The SATA SSD
is the direct-ATA drive this repo's fixtures wanted: its capture
replaced the synthetic sata-ssd.json sample. All six SMART
drives report clean health. The SAS drives are high-mileage
pulls: 57,931-58,967 power-on hours (6.6-6.7 years), 0 grown
defects, 0 uncorrected errors; sdb's lifetime counters show
803.4 TB read and 9.9 TB written. The Crucial SATA SSD exposes
no ATA error log (log errors unknown, like large12's bridge
drives).
