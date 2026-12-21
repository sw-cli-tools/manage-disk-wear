# Drive wear status convention

Every host keeps a markdown log at `docs/<hostname>/wear-status.md`
(plain ASCII, American spellings). Until a host runs the wearctl
collector (Saga 1 step 6), numbers are collected with `smartctl`
by hand and appended; once the collector runs it owns the entries.

## File layout

    # <hostname> -- drive wear status

    Host facts paragraph (role, OS, notes).

    | Device | Model | Serial | Size | Transport |
    (one row per drive, filled in once per host)

    ## <ISO-8601 timestamp with UTC offset>
    (one bullet per drive)

## Rules

- Newest entry first. One `## <timestamp>` heading per collection.
- Never edit or delete old entries: the history is the point. A
  misread value is corrected by the next entry, not rewritten.
- One bullet per drive, same field order every time so diffs stay
  readable. NVMe:
  `- /dev/nvme0n1 (MODEL, SN SERIAL): wear N%, spare N%, N.N TB written, media errors N, N C`
  ATA (SATA SSD, spinning HD, USB bridge):
  `- /dev/sda (MODEL, SN SERIAL): health passed|failed, reallocated N, pending N, uncorrectable N, log errors N, N C`
  SCSI/SAS (SAS SSD, SAS HDD):
  `- /dev/sdb (MODEL, SN SERIAL): health passed|failed, endurance used N%, defects N, uncorrected r/w/v N/N/N, N C`
- A field the drive does not report is written `unknown` -- never
  guessed, never zero.
- Timestamps carry the machine's UTC offset.

## Collecting on any Arch host (until the collector exists)

    sudo pacman -S --needed smartmontools
    sudo smartctl -x -j /dev/nvme0n1 > /tmp/nvme.json
    sudo smartctl -x -j /dev/sda > /tmp/sda.json

The JSON fields behind each number: NVMe, from
`nvme_smart_health_information_log`: `percentage_used` (wear %),
`available_spare` (spare %), `data_units_written` (raw units of
1000 x 512 bytes: TB = units x 512,000 / 10^12, the same value
smartctl prints in brackets; an earlier constant of
0.000256 overstated it 500x, see docs/issues.md ISSUE-1),
`media_errors`. ATA: attribute ids 5
(reallocated), 197 (pending), 198 (offline uncorrectable) from
`ata_smart_attributes.table` raw values, `ata_smart_error_log.count`,
`smart_status.passed` (health), `temperature.current`. SCSI/SAS:
`smart_status.passed` (health), `endurance_used.current_percent`
(endurance %; SAS HDDs report none, so it is `unknown`),
`scsi_grown_defect_list` (defects), `scsi_error_counter_log`
read/write/verify `total_uncorrected_errors` (r/w/v),
`temperature.current`.

Hosts with the full pipeline instead run `wearctl snapshot` and
`wearctl forecast`; the TOML snapshots it writes are the source of
record and the markdown log stays the human-readable summary.
