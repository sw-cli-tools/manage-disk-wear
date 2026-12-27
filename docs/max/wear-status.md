# max -- drive wear status

Host: max, MacBook Pro (MacBookPro18,2, Apple M1 Max, 64 GB RAM),
macOS 26.5. Drive table filled in from `diskutil list physical` and
smartmontools 7.5 (Homebrew) on 2026-12-20. The only physical drive
is the soldered internal Apple NVMe SSD; it cannot be replaced, so
its wear is the one that ends the machine's life. smartctl reaches
it as `disk0` with device type "nvme" and needs no sudo.

| Device     | Model             | Serial           | Size | Transport                  |
| ---------- | ----------------- | ---------------- | ---- | -------------------------- |
| /dev/disk0 | APPLE SSD AP1024R | 0ba01883a1a88233 | 1.0T | nvme (internal, Apple ANS) |

Entries (newest first):

## 2026-12-26T16:24:26-08:00

- /dev/disk0 (APPLE SSD AP1024R, SN 0ba01883a1a88233): wear 12%, spare 100%, 143.2 TB written, media errors 0, 35 C

Baseline capture for step 009 (`wearctl capture --config
config/fleet-mac.toml`, smartctl 7.5, exit 0). Raw counters from
`smartctl -x -j /dev/disk0`: `data_units_written` 279701360,
`power_on_hours` 6148, `data_units_read` 287011031 (146 TB),
510 power cycles, 27 unsafe shutdowns, critical warning 0, error
log entries 0. smartctl's own text agrees ("[143 TB]").

First measured rate (two captures 6 days apart): since the
2026-12-20 entry, 1,398,614 units = 0.72 TB written in 144 hours
of wall time but only 30 power-on hours. That is 23.9 GB per
power-on hour (lifetime average 23.3) and about 119 GB per
calendar day, or about 43 TB a year. Power-on hours advance
about 5 per day although the machine has been up 2 days 23 hours
without a reboot, so Apple's counter appears to skip sleep;
calendar-day rates are the ones to forecast with. This window
includes this repository's own cargo builds and fleetctl scans.

`wearctl snapshot` does not exist yet (only `capture`; step
012-wearctl-cli), so no snapshot was stored and `fleetctl system`
still prints "no stored wear snapshots for this node".

## 2026-12-20T16:22:34-08:00

- /dev/disk0 (APPLE SSD AP1024R, SN 0ba01883a1a88233): wear 12%, spare 100%, 142.5 TB written, media errors 0, 32 C

First capture (`smartctl -x -j disk0`, smartctl 7.5). Raw
`data_units_written` 278302746; TB uses the NVMe data unit of
1000 x 512 bytes (512,000 bytes), which matches smartctl's own
"[142 TB]". Other counters: 146 TB read, 6118 power-on hours,
509 power cycles, 27 unsafe shutdowns, critical warning 0, spare
threshold 99%. SMART health passed. smartctl exits with status 4
because macOS refuses the Error Information Log page (GetLogPage
code 745); the health log itself reports 0 error log entries.

12% wear after 142.5 TB written puts rated endurance near
1.2 PB for this 1 TB drive. At roughly 23 GB written per
power-on hour this is the fleet's fastest-wearing irreplaceable
drive, and the main candidate for moving build/cache churn to
RAM disks or Arch workers (Sagas 4-5).
