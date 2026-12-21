Fixtures: `smartctl -x -j` documents pinning the four drive shapes
the parser must handle -- an NVMe drive, a SATA SSD, a spinning
HD, and a drive behind a USB SAT bridge (device type "sat").

Live captures with smartmontools 7.5, taken 2026-12-20:

- nvme.json        /dev/nvme0n1 NX-2TB 2280 NVMe from `large12`
- usb-bridge.json  /dev/sda     ORICO behind a USB SAT bridge from
                                 `large12`
- spinning-hd.json /dev/sdb     HGST HUH721010ALE604 behind a USB
                                 SAT bridge from `large12`
- sata-ssd.json    /dev/sda     CT1000BX500SSD1 SATA SSD from
                                 `beast48` (motherboard SATA port;
                                 smartctl type "sat" via libata,
                                 no bridge hint). Reports no
                                 ata_smart_error_log, so parser
                                 tests pin error_log_count = None.
- apple-nvme.json  disk0        APPLE SSD AP1024R internal SSD
                                 from `max` (macOS 26.5, Homebrew
                                 smartctl, no sudo). smartctl
                                 exits 4 (macOS refuses the Error
                                 Information Log); JSON complete.

To refresh after recapturing:

    sudo smartctl -x -j /dev/nvme0n1 > nvme.json
    sudo smartctl -x -j /dev/sdc -d sat > usb-bridge.json
    sudo smartctl -x -j /dev/sda > sata-ssd.json
    smartctl -x -j disk0 > apple-nvme.json   # macOS
