Fixtures: sample `smartctl -x -j` documents pinning the four drive
shapes the parser must handle -- an NVMe drive, a SATA SSD, a
spinning HD, and a drive behind a USB SAT bridge (device type
"sat").

These are schema-faithful samples matching the smartmontools 7.4
JSON shape (device{}, model_name, serial_number, temperature{},
smart_status.passed, nvme_smart_health_information_log{},
ata_smart_attributes.table[], ata_smart_error_log.count). The
drive identities match the hardware on `large12`; the health
values are representative until replaced with live captures.

Refresh with real captures (needs sudo; keep only stdout):

    sudo pacman -S --needed smartmontools
    sudo smartctl -x -j /dev/nvme0n1 > nvme.json
    sudo smartctl -x -j /dev/sda > sata-ssd.json
    sudo smartctl -x -j /dev/sdb > spinning-hd.json

For the USB bridge, use the device path lsblk shows for the
enclosure and add its configured extra_args (for example
`-d sat`):
    sudo smartctl -x -j /dev/sdc -d sat > usb-bridge.json
