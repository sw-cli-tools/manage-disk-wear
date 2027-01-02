# TLS on super

Checked on super, 2026-12-30. No key material here.

## Files (step super-tls-files)

The files were already in place, and super has served https since
the cutover on 2026-12-28; this step only records the checks.

| Check | Result |
| --- | --- |
| `~/.config/fleetctl/super.crt` | present, 623 bytes, mode 644 |
| `~/.config/fleetctl/super.key` | present, mode 600, owner mike (the user that runs `fleetctl serve`) |
| `openssl verify -CAfile config/fleet-ca.crt` | `super.crt: OK` |
| Subject | `CN=super` |
| subjectAltName | IP 127.0.0.1, 192.168.1.21, ::1; DNS localhost, super, super.local |
| Not after | Mar 26 19:16:28 2029 GMT |
| Key matches certificate | yes (public keys compared) |

192.168.1.21 is the address the hubs use for super
(`config/nodes/*.toml`). If it changes, the certificate must be
reissued; `super` and `super.local` stay valid.

## Serving https (step super-tls-check)

At d31ebe9 (build 0.1.0-a0f501b), restarted under `fleet-launch`.
Start line:

```
fleetctl: node super serving https://0.0.0.0:7600/v1/
```

| Check | Result |
| --- | --- |
| `curl --cacert config/fleet-ca.crt` health, 127.0.0.1 / 192.168.1.21 / super.local | 401 without token, 200 with it |
| Same without `--cacert` | refused: "SSL certificate problem: unable to get local issuer certificate" (curl exit 60) |
| Plain `http://127.0.0.1:7600/v1/health` | refused: "Received HTTP/0.9 when not allowed" |
| `fleetctl status` | `ok  TLS certificate  node manager  expires in 817 days` |
| Hub | super is not a hub yet (step super-fleet-hub), so there are no other nodes to check from here |

Browser trust: the fleet CA is not in super's keychain
(`security find-certificate -c "fleetctl fleet CA"` finds
nothing). Importing it changes what the browser trusts, so that is
the owner's to do (`docs/fleet-setup.md`, Stage 5). UC-02 of
`docs/browser-tests.md` is blocked: CA not imported. It belongs to
step super-browser-tests, which also needs super to serve the
console as a hub.

## CA spare (step super-tls-ca-spare)

| Check | Result |
| --- | --- |
| `~/.config/fleetctl/ca-spare/` | mode 700, owner mike |
| Layout | the files are one level down, in `ca-spare/ca/` (mode 755, inside the 700 directory), not directly in `ca-spare/` |
| `ca-spare/ca/fleet-ca.crt` | present, mode 644 |
| `ca-spare/ca/fleet-ca.key` | present, mode 600, owner mike |
| `cmp` with `config/fleet-ca.crt` | byte-identical |
| Key belongs to certificate | yes (public keys compared; neither printed) |
| CA subject / not after | `CN=fleetctl fleet CA`, Dec 24 19:16:28 2036 GMT |

This is the same CA as large12's, kept for recovery only: no
certificate is issued from it while large12's CA exists, nothing
from that directory is committed, and it is not copied anywhere.
Nothing in the repository tracks a file from it (`git ls-files`).
