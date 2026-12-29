# Apple silicon GPU telemetry, checked on super

2026-12-29, at c4296b9, following "To check on super" in
docs/max/apple-gpu.md. super is a Mac Studio M1 Ultra (48-core
GPU, 64 GiB), macOS 27.2.1. macmon 0.13.0 from Homebrew,
installed for this check (`brew install macmon`); max has 0.7.2.
`iogpu.wired_limit_mb` is 0 (not changed).

The node manager runs under launchd through `fleet-launch`
(docs/super/local.fleetctl.plist), build staged in
`~/fleetctl/0.1.0-c4296b9`.

## Checks

| Case | Result |
| --- | --- |
| `fleetctl gpu` at rest | pass: "Apple M1 Ultra (48-core GPU): 13% busy, memory 2.0 GiB of 51.8 GiB, 24 C, 0 W"; ScreensharingAgent 9.2%, WindowServer 1.5%, iTerm2 0.8% |
| Memory limit | 51.8 GiB (55,662,788,608 bytes), the same Metal `recommendedMaxWorkingSetSize` as max: both have 64 GiB |
| While Ollama generates (`qwen2.5-coder:7b`, 868 words) | pass: GPU 100% busy, 58-59 W, 30-34 C, memory 9.0 GiB; `llama-server` 88.7-90.3% of the GPU; three samples in a row |
| Model loaded, generation finished | GPU back to 11-12% busy, 0 W, and `llama-server` no longer listed (no GPU time), while memory stays 9.0 GiB allocated until the model is unloaded; after `ollama stop` it is 2.0 GiB again |
| Model of the busy process | partial, as on max: Ollama's blob path (`/Users/mike/.ollama/models/blobs/sha256-60e05f21...`), not `qwen2.5-coder:7b` |
| `GET /v1/gpu` under launchd | pass: `source = "macmon"`, memory 2,138,095,616 of 55,662,788,608 bytes, 3 processes; macmon found at `/opt/homebrew/bin` without a Homebrew `PATH` |

Not checked: the console's Models view for super's card (needs
the hub on max and a browser), and per-process GPU memory (not
reported on Apple silicon).

The test model was unloaded afterward (`ollama stop`); Ollama's
own server keeps running as before.
