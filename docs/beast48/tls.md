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

## Serving https (step beast48-tls-check, 2026-12-28, not finished)

- `fleetctl serve` (9ce7558) starts with "serving https://".
- With `--cacert config/fleet-ca.crt` and the token: 200 on
  127.0.0.1, both LAN addresses and the name beast48, and from
  large12. Without a token: 401. Without the CA: curl error 60.
  Plain http: no answer.
- `fleetctl status`: TLS certificate, expires in 819 days.
- Hub: beast48 online. max answers over TLS (first scan still
  running). large12 and super still served plain http.
- Open: the CA is not imported in this machine's Chrome (deferred
  by the owner), so UC-02 has not run.
