# TLS on max

## Files (step max-tls-files), 2026-12-28

Copied by the owner from large12 (`docs/tls-runbook.md`, step 3,
option B). Checked on max; no key material here.

| Check | Result |
| --- | --- |
| `~/.config/fleetctl/max.crt` | present, 611 bytes, mode 644 |
| `~/.config/fleetctl/max.key` | present, mode 600, owner mike (the user that runs `fleetctl serve`) |
| `openssl verify -CAfile config/fleet-ca.crt` | `max.crt: OK` |
| Subject | `CN=max` |
| subjectAltName | IP 127.0.0.1, 192.168.1.96, ::1; DNS localhost, max, max.local |
| Not after | Mar 26 19:16:28 2029 GMT |
| Key matches certificate | yes (public keys compared) |

192.168.1.96 is the address the other hubs use for max
(`config/nodes/*.toml`), and it is a DHCP lease (ISSUE-9): if it
changes, the certificate must be reissued; `max` and `max.local`
stay valid.

## Serving https (step max-tls-check), 2026-12-28

At 9ce7558, rebuilt, restarted under `fleet-launch`. Start line:

```
fleetctl: node max serving https://0.0.0.0:7600/v1/ and the fleet console at https://0.0.0.0:7600/
```

| Check | Result |
| --- | --- |
| `curl --cacert config/fleet-ca.crt` health, 127.0.0.1 / 192.168.1.96 / max.local | 401 without token, 200 with it; console page 200 |
| Same without `--cacert` | refused: "SSL certificate problem: unable to get local issuer certificate" |
| Plain `http://127.0.0.1:7600/v1/health` | refused: "Received HTTP/0.9 when not allowed" (no plain HTTP answer) |
| `fleetctl status` | `ok  TLS certificate  node manager  expires in 819 days` |
| Hub, other nodes | large12, beast48 and super had not restarted yet: each fails with "tls connection init failed: received corrupt message of type InvalidContentType" (they still answer plain HTTP). Recheck once they restart. |

Not done yet: importing `config/fleet-ca.crt` into the browser on
max (the owner's step, `docs/fleet-setup.md` Stage 5) and case
UC-02 of `docs/browser-tests.md`; the hub showing the other three
online over https after they restart.
