Fixtures: `smartctl -x -j` documents pinning the four drive shapes
the parser must handle -- an NVMe drive, a SATA SSD, a spinning
HD, and a drive behind a USB SAT bridge (device type "sat").

Live captures from `large12` on 2026-12-20 with smartmontools 7.5:

- nvme.json       /dev/nvme0n1  NX-2TB 2280 NVMe (real)
- usb-bridge.json /dev/sda      ORICO behind a SAT bridge (real)
- spinning-hd.json /dev/sdb     HGST HUH721010ALE604 behind a SAT
                                bridge (real)
- sata-ssd.json   synthetic schema-faithful sample (smartmontools
                  7.4 shape) until a direct-ATA drive capture is
                  contributed from another host.

To refresh after recapturing:

    sudo smartctl -x -j /dev/nvme0n1 > nvme.json
    sudo smartctl -x -j /dev/sdc -d sat > usb-bridge.json
