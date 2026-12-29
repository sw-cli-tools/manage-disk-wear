# Apple silicon GPU telemetry, checked on max

Step max-apple-gpu (GPU-2, decision D-4), 2026-12-29. max is a
MacBook Pro M1 Max (32-core GPU, 64 GiB), macOS 26.5, macmon
0.7.2 from Homebrew.

## Sources

- `macmon pipe -s 1 --soc-info`: one sample after one second.
  Gives GPU busy (`gpu_usage`), GPU power, GPU temperature and the
  chip name. No root.
- `ioreg -r -c AGXDeviceUserClient -d 1`: every Metal client of
  the GPU, with `IOUserClientCreator` ("pid N, name", the name cut
  at 16 characters) and `accumulatedGPUTime` in nanoseconds
  (checked: the counts fit uptime only as nanoseconds). Read just
  before and just after the macmon sample; the growth over the
  sample is each process's share. No root.
- `ps -o comm=` and `ps -o args=` for the whole program name and
  any `--model` argument.

Not reported, and flagged so: GPU memory (unified with system
memory), GPU uuid, per-process GPU memory.

## Checks

| Case | Result |
| --- | --- |
| `fleetctl gpu` at rest | pass: "Apple M1 Max (32-core GPU): 4% busy, 50 C, 0 W"; WindowServer 2.4%, iTerm2 1.4%, a Chrome helper 0.1% |
| While Ollama generates (`qwen2.5-coder:7b`) | pass: GPU 100% busy, 42 W, 89-94 C; `llama-server` 96-97% of the GPU; three samples in a row |
| Model of the busy process | partial: shows Ollama's blob path (`--model .../blobs/sha256-...`), not `qwen2.5-coder:7b`. Mapping blobs to Ollama names is not built |
| Ollama with the model loaded but idle | not listed: an idle model uses no GPU time. This source cannot see held memory |
| `GET /v1/gpu` under launchd | pass: `source = "macmon"`; macmon found at `/opt/homebrew/bin` with launchd's `PATH` |
| Console Models view | pass: max card shows "macmon", "Apple M1 Max (32-core GPU)", a Busy bar, memory n/a with the reason, and the busy processes with "% busy". The "% busy" figure wraps to two lines in the narrow column (cosmetic, not fixed) |

The test generation was stopped and the model unloaded
(`ollama stop`) afterward.

## To check on super

1. `brew install macmon` if `macmon --version` fails.
2. Pull, build fleet-node, restart (docs/fleet-setup.md,
   "Updating a machine").
3. `target/release/fleetctl gpu --config config/nodes/super.toml`
   at rest, then again while a model generates.
4. In the console's Models view, super's card shows the chip,
   "Busy", and the busy processes with "% busy".

## GPU memory (step max-apple-gpu-memory)

The registry has it after all: the accelerator entry
(`AGXAcceleratorG13X`) carries `PerformanceStatistics`, whose "In
use system memory" counts only what running GPU work touches (0.3
GB with the 35B model loaded but idle), while "Alloc system
memory" is what is allocated to the GPU (27.1 GB, the idle model
included). The console shows "Alloc system memory", which is what
`nvidia-smi` calls memory used. The read is
now `ioreg -l -r -c IOAccelerator -d 2`, which gives the
accelerator and its clients (with their GPU time) in one call.
The total is Metal's `recommendedMaxWorkingSetSize` for the
default device, read through `objc2-metal`: 55,662,788,608 bytes
(51.8 GiB, about 81% of the 64 GiB) on max. `iogpu.wired_limit_mb`
is 0 (not changed) on max.

| Case | Result |
| --- | --- |
| `fleetctl gpu`, Qwen3.6-35B-A3B Q4_K_M loaded in llama-server | pass: 21.3 GiB in use while generating; idle, "In use" fell to 0.3 GB while 27.1 GB stayed allocated, so the console now shows allocated memory |
| Console Models view, model loaded and idle | pass: max card shows "Memory 25.8 GiB of 51.8 GiB" in the memory bar; only uuid is listed as not reported |

Per-process GPU memory is still not reported: no source here
splits it by process.
