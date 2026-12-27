# TLS file distribution runbook (owner-run)

The CA and the four certificates were issued on large12
(step 064-large12-tls-ca; details in docs/large12/tls.md). The
private keys move only by your hand, so this runbook is yours:
what to run, on which machine, in what order. Ports checked today
(large12): beast48:22 open, super:22 open, max:22 closed
(Remote Login off -- step 3 has a way around that).

## Where everything is

Home directories differ: large12 and beast48 are Arch
(`/home/mike`), max and super are macOS (`/Users/mike`). Every
command below uses `~`, which is right on each machine.

On large12 (do not copy large12's own pair anywhere; it is already
in place at `~/.config/fleetctl/large12.crt` and `.key`):

    ~/.config/fleetctl/issued/<host>.crt   one per machine
    ~/.config/fleetctl/issued/<host>.key   one per machine
    ~/.config/fleetctl/ca/                 the CA and its key

## 1. beast48 -- run on large12

Password prompts are fine.

    ssh beast48 'mkdir -p ~/.config/fleetctl'
    scp ~/.config/fleetctl/issued/beast48.crt \
        ~/.config/fleetctl/issued/beast48.key beast48:.config/fleetctl/
    ssh beast48 'chmod 600 ~/.config/fleetctl/beast48.key'

## 2. super -- run on large12

    ssh super 'mkdir -p ~/.config/fleetctl'
    scp ~/.config/fleetctl/issued/super.crt \
        ~/.config/fleetctl/issued/super.key super:.config/fleetctl/
    ssh super 'chmod 600 ~/.config/fleetctl/super.key'

    # spare CA for recovery (step 074-super-tls-ca-spare)
    scp -rp ~/.config/fleetctl/ca super:~/.config/fleetctl/ca-spare/

## 3. max -- port 22 is closed there; pick one of these

Option A (change one setting): on max, open System Settings,
General, Sharing, and turn Remote Login on. Then run on large12:

    ssh max 'mkdir -p ~/.config/fleetctl'
    scp ~/.config/fleetctl/issued/max.crt \
        ~/.config/fleetctl/issued/max.key max:.config/fleetctl/
    ssh max 'chmod 600 ~/.config/fleetctl/max.key'

Option B (no settings change): max's ssh client works even with
Remote Login off, and large12's sshd is on. On max, in Terminal
(or ask the max agent to run exactly these):

    scp mike@192.168.1.177:.config/fleetctl/issued/max.crt \
        ~/.config/fleetctl/max.crt
    scp mike@192.168.1.177:.config/fleetctl/issued/max.key \
        ~/.config/fleetctl/max.key
    chmod 600 ~/.config/fleetctl/max.key

## 4. Verify everywhere

From large12, for beast48 and super:

    ssh <host> 'ls -la ~/.config/fleetctl/'

On max, in Terminal:

    ls -la ~/.config/fleetctl/

Expected on each machine: `<host>.crt`, `<host>.key` with mode
600, and the machine's existing `token` file. super additionally
shows `ca-spare/`.

## 5. Then it goes back to the agents

Tell each machine's agent its usual line ("pull the branch, read
Per-node work in CLAUDE.md, and do your reserved steps"): the
`<host>-tls-files` steps (065, 066, 067, 068) confirm the files
and change nothing. Once all four confirm, the coordinating
session does `fleet-tls-cutover` -- one commit turning TLS on in
every `config/nodes/*.toml`. After each machine pulls and
restarts, its `<host>-tls-check` step (070 and friends) verifies
the node answers on https and refuses plain http. Last step is
yours again: import `config/fleet-ca.crt` into each browser that
opens the console (macOS Keychain "Always Trust"; Firefox and
Chrome: Settings, Certificates, Authorities).

## Caveats

- Never commit a certificate key, a token, or collected
  snapshots; `config/fleet-ca.crt` is the only TLS file that
  belongs in git.
- The addresses in the certificates are DHCP leases (details in
  docs/large12/tls.md). If a host's address changes, reissue its
  certificate with `fleetctl tls cert` and copy it again; names
  (`large12`, `max.local`, ...) stay valid.
- Until the cutover lands, node managers keep speaking plain HTTP
  with token auth on the private LAN (documented trade-off,
  docs/features.md Security row).
