# TLS rollout -- what large12 issued (step 064-large12-tls-ca)

The owner-facing copy commands are ordered step by step in
docs/tls-runbook.md; this file records what was issued and why.

Created 2026-12-27 on large12. CA lives in
`~/.config/fleetctl/ca/` (`fleet-ca.crt` + `fleet-ca.key`). The CA
key never leaves large12 and is never committed. The public CA
certificate is committed as `config/fleet-ca.crt`.

## Issued (all four expire 2029-03-26)

| Host    | Certificate             | Names in the certificate                                  |
| ------- | ----------------------- | --------------------------------------------------------- |
| large12 | `issued/large12.crt`    | large12, large12.local, 192.168.1.177 (+ loopback)        |
| beast48 | `issued/beast48.crt`    | beast48, 192.168.1.180, 192.168.1.179                     |
| super   | `issued/super.crt`      | super, super.local, 192.168.1.21                          |
| max     | `issued/max.crt`        | max, max.local, 192.168.1.96                              |

Notes: `large12.local` is the only `.local` name that resolved
from large12 (avahi is active here); the Mac names are included
because macOS advertises them natively; `beast48.local` is omitted
-- beast48's mDNS advertising is unverified. beast48 carries both
of its recorded addresses. Every address is a DHCP lease (super's
static status unconfirmed): if a host's address changes, reissue
its certificate with `fleetctl tls cert` using the new `--host`
and copy it again.

## Placement on large12 (already done)

- CA: `~/.config/fleetctl/ca/`
- large12's pair: `~/.config/fleetctl/large12.crt` and
  `large12.key` (key mode 600)
- The other machines' pairs wait in `~/.config/fleetctl/issued/`

## Copying to the other machines (the owner runs these)

Each target needs `~/.config/fleetctl/` to exist first. scp to max
needs Remote Login on max (System Settings, Sharing) until its
agent says otherwise. Passwords are fine; `ssh-copy-id` each host
later if you want the hub pulls passwordless too.

    ssh beast48 'mkdir -p ~/.config/fleetctl'
    scp ~/.config/fleetctl/issued/beast48.crt ~/.config/fleetctl/issued/beast48.key beast48:.config/fleetctl/

    ssh super 'mkdir -p ~/.config/fleetctl'
    scp ~/.config/fleetctl/issued/super.crt ~/.config/fleetctl/issued/super.key super:.config/fleetctl/

    ssh max 'mkdir -p ~/.config/fleetctl'
    scp ~/.config/fleetctl/issued/max.crt ~/.config/fleetctl/issued/max.key max:.config/fleetctl/

Then on each machine: `chmod 600 ~/.config/fleetctl/<host>.key`.
Large12's pair is already in place; nothing to copy for it.

## Spare CA on super (owner runs)

    scp -rp ~/.config/fleetctl/ca super:~/.config/fleetctl/ca-spare/

That is the same CA kept only for recovery
(step 074-super-tls-ca-spare confirms it); the CA key exists
nowhere else.

## After the copies

Each machine's agent runs its `<host>-tls-files` step to confirm
the files are in place; the coordinating session then does
`fleet-tls-cutover` (one commit turning TLS on in all four
`config/nodes/*.toml`, including large12's `tls_cert`/`tls_key`
pointing at the placed pair). Browsers import
`config/fleet-ca.crt` as a trusted authority (see
docs/fleet-setup.md, Stage 5).
