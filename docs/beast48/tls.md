# beast48 TLS

## Files (step beast48-tls-files, 2026-12-28)

In `/home/mike/.config/fleetctl/`, copied by the owner:

- `beast48.crt` (mode 644) and `beast48.key` (mode 600), both
  owned by mike, the user that runs `fleetctl serve`.
- `openssl verify -CAfile config/fleet-ca.crt`: OK.
- The key matches the certificate (same public key).
- Names: DNS beast48, localhost; IP 127.0.0.1, ::1,
  192.168.1.179, 192.168.1.180 (both LAN addresses).
- Valid 2026-12-26 to 2029-03-26.

The cutover commit landed before this check was recorded.
