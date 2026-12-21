# Fleet wear summary

Snapshot of every host that has reported so far, as of
2026-12-20 (repository commit adac70f). Source of record: each
host's `docs/<host>/wear-status.md`. All NVMe TB values use the
corrected data unit (512,000 bytes; docs/issues.md ISSUE-1).

Hosts reported: large12, beast48, max, super.

## Drives

| Host    | Drive                            | Replaceable          | Wear      | TB written | Power-on h | GB per power-on h | Health                    |
| ------- | -------------------------------- | -------------------- | --------- | ---------- | ---------- | ----------------- | ------------------------- |
| max     | APPLE SSD AP1024R 1 TB internal  | no (soldered)        | 12%       | 142.5      | 6,118      | 23.3              | passed, 0 media errors    |
| super   | APPLE SSD AP1024R 1 TB internal  | no (proprietary)     | 2%        | 36.9       | 1,591      | 23.2              | passed, 0 media errors    |
| beast48 | CT2000P3SSD8 2 TB NVMe           | yes                  | 0%        | 0.99       | 1,904      | 0.52              | passed                    |
| large12 | NX-2TB 2280 NVMe                 | yes                  | 0%        | 0.42       | unknown    | unknown           | passed                    |
| beast48 | 2x NETAPP X438 400 GB SAS SSD    | yes                  | 0% (end.) | 9.9 (sdb)  | ~57,900    | ~0.17             | passed, 0 defects         |
| beast48 | 2x ST4000NM0063 4 TB SAS HDD     | yes                  | n/a       | n/a        | ~58,900    | n/a               | passed, 0 defects         |
| beast48 | CT1000BX500SSD1 1 TB SATA SSD    | yes                  | n/a       | n/a        | 3,221      | n/a               | passed, 0 bad sectors     |
| large12 | ORICO 120 GB SSD, HGST 10 TB HDD | yes (USB bridge)     | n/a       | n/a        | unknown    | n/a               | passed, 0 bad sectors     |

## Findings

1. Writes land almost entirely on the two irreplaceable drives.
   Both Macs write about 23 GB per power-on hour, roughly 45
   times the busiest Arch NVMe (0.52 GB/h). The two replaceable
   Arch NVMe drives have taken under 1.5 TB combined, against
   179 TB on the Mac SSDs.
2. max is the most worn drive in the fleet: 12% after 142.5 TB,
   which implies a rated endurance near 1.2 PB. Not urgent, but
   it is the drive this project exists to protect.
3. super's power-on hours look low for a 24x7 machine: 1,591 h
   is about 66 days. Either the drive is fairly new or macOS
   undercounts power-on time. Its 2% wear is too coarse to
   estimate endurance from yet.
4. beast48's SAS HDDs run hot: sdd 60 C and sdc 55 C in the
   16:46 capture (up from 53 C and 48 C at 16:15). 60 C is high
   for a hard drive. They are also about 6.7 years powered on
   (0 defects so far). Check airflow; first retirement candidates.
5. The ISSUE-1 correction reversed the earlier picture. The Arch
   NVMe drives looked heavily written (211 TB, 494 TB); corrected
   they are nearly new, with plenty of endurance to absorb Mac
   build and cache churn.

## Gaps

- Not yet reported: the third Mac and the remaining Arch
  servers.
- super's external SANDISK USB SSD (disk4) refuses every bridge
  hint on macOS, so it has no SMART data from that host.
- large12's NVMe entry lacks power-on hours; several SATA drives
  expose no ATA error log (ISSUE-5).
- Write rates are lifetime averages from single captures; a few
  days of repeated captures per host are needed for current
  velocity.

## Next

Saga step 009-fleet-wear-baseline turns the full set of hosts
into `docs/fleet-wear.md`, the ranked table for placement
decisions. On current data the first move is Rust `target/`
trees and caches off max's and super's internal SSDs, onto the
Arch NVMe drives (beast48 CT2000P3, large12 NX-2TB).
