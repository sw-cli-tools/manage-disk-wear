# super -- drive wear status

Host: super, Mac Studio (Mac13,2, Apple M1 Ultra, 20 cores, 64 GB
RAM), macOS 27.2.1. Drive table filled in from `diskutil list
physical` and smartmontools 7.5 (Homebrew) on 2026-12-20. The
internal Apple NVMe SSD is the only tracked drive; it cannot be
replaced, so its wear is the one that ends the machine's life.
smartctl reaches it as `disk0` with device type "nvme" and needs
no sudo. The external SANDISK SSD (`disk4`, 500.1 GB, USB 10 Gb/s,
SN 2643C6D01748) exposes no SMART on macOS: smartctl fails to
open it ("Operation not supported by device") and every bridge
hint (`sat`, `sntasmedia`, `sntjmicron`, `sntrealtek`, `scsi`) is
refused, so it is not tracked from this host.

| Device     | Model             | Serial           | Size | Transport                  |
| ---------- | ----------------- | ---------------- | ---- | -------------------------- |
| /dev/disk0 | APPLE SSD AP1024R | 0ba01e4403c51a13 | 1.0T | nvme (internal, Apple ANS) |

Entries (newest first):

## 2026-12-20T16:42:23-08:00

- /dev/disk0 (APPLE SSD AP1024R, SN 0ba01e4403c51a13): wear 2%, spare 100%, 36.9 TB written, media errors 0, 22 C

First capture (`wearctl capture`, smartctl 7.5). Raw
`data_units_written` 72133091 and `power_on_hours` 1591; TB uses
the NVMe data unit of 1000 x 512 bytes (512,000 bytes), which
matches smartctl's own "[36.9 TB]". Other counters: 278 TB read
(`data_units_read` 543871574), 464 power cycles, 37 unsafe
shutdowns, critical warning 0, spare threshold 99%, firmware
591.40.3. SMART health passed. smartctl exits with status 4
because macOS refuses the Error Information Log page; the health
log itself reports 0 error log entries.

The write rate, about 23 GB per power-on hour, is the same as
max's, but with only 1591 power-on hours the drive is at 2% wear.
Reads outweigh writes 7.5 to 1. Pinning the rated endurance down
needs more history: a 1-point wear step this early says little.
