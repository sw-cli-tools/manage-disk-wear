# Drive wear status convention

Every host keeps a markdown log at `docs/<hostname>/wear-status.md`
(plain ASCII, American spellings). Until a host runs the scheduled
collector, entries come from `wearctl capture` (prints a
ready-to-paste entry) or from `smartctl` by hand; once the
collector runs it owns the entries.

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

## Collecting on a Mac (wearctl capture)

Works on any Apple silicon Mac; no sudo needed. From a clone of
this repository:

    brew install smartmontools rustup   # once; then: rustup default stable
    git pull
    (cd components/wear-telemetry && cargo build --release)
    diskutil list physical              # note any external drives
    ./target/release/wearctl capture --config config/fleet-mac.toml

`config/fleet-mac.toml` lists the internal SSD (`/dev/disk0`) and
is usable as is. If `diskutil` shows external physical drives you
want tracked, copy the file outside the repository, add one
`[[devices]]` entry per drive (with `extra_args = ["-d", "sat"]`
or another bridge hint when smartctl needs one), and pass that
copy to `--config`.

The command prints one `## <timestamp>` entry. For a new host,
create `docs/<hostname>/wear-status.md` with the layout above
(host facts from `system_profiler SPHardwareDataType` and
`sw_vers`, the drive table from `diskutil list physical`) and
paste the entry under "Entries (newest first):". Add a short
notes paragraph under the entry with the raw
`data_units_written` and `power_on_hours` (`smartctl -x -j
/dev/disk0`), which the fleet baseline uses for write rates.

Expected on Apple SSDs: smartctl itself exits 4 (macOS refuses
the Error Information Log page); wearctl treats that as a
complete capture. The spare threshold is 99%, so a 1-point drop
in spare trips the NVMe critical warning (docs/issues.md ISSUE-4).
wearctl exits 0 when every drive was captured, 1 when some were
skipped (reasons on stderr), 2 when the config did not load.

wearctl capture works the same on Arch hosts with
`--config config/fleet.toml` (run with sudo there).

## Collecting on any Arch host by hand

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
