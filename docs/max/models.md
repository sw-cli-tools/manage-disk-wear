# Models and GPU on max

Step max-models-config, 2026-12-27. max is a MacBook Pro M1 Max
(MacBookPro18,2, 64 GB, 32 GPU cores), macOS 26.5. Configuration:
`config/models/max.toml`, named from `config/nodes/max.toml`.

## Model directories

| Root | On disk (du) | What is there |
| --- | --- | --- |
| `~/.cache/huggingface/hub` | 133 GB | hub cache: GGUF repos, two MLX repos, safetensors |
| `~/tmp-hf` | not measured | four loose `.gguf` files and a Python venv (`mlxenv`) |
| `~/.ollama/models` | 12 GB | Ollama store (see below) |

No LM Studio directory (`~/.lmstudio`, `~/.cache/lm-studio`) and
no `lms` command. `llama-server` (Homebrew) and `ollama` are
installed. Three small `.gguf` files sit inside a checkout under
`~/github` (a project's own test models); that is not a models
root, so they are left out on purpose.

No kinds are declared: no model's kind is certain from its name.

## fleetctl models

`target/release/fleetctl models --config config/nodes/max.toml`:
21 rows, 203.9 GiB, 0.2 s. The node manager's `/v1/models` gives
the same list (total 218,897,232,801 bytes).

Right:

- All ten GGUF models over 10 GiB: six hub repos (Laguna-S-2.1,
  two Nemotron-3.5-Lightning-30B-A3B builds, Qwen3.5/3.6/3.8-27B)
  and the four loose files in `~/tmp-hf`. The hub repos sum to
  the 133 GB `du` shows for the cache.
- The MiniCPM5 GGUF and FP16 safetensors repos, and `gpt2`.
- `datasets--*` entries in the hub cache are not listed.

Wrong or misleading:

- **`.locks/` listed as models.** The hub cache keeps
  `.locks/models--<org>--<name>/` beside each repo. Three show as
  0 B "models" with the repo's name (MiniCPM5 FP16, gpt2,
  nvidia NVFP4), so those names appear twice. `.locks` should be
  skipped.
- **A venv file listed as PyTorch.** `~/tmp-hf/mlxenv/lib/
  python3.12/site-packages/_virtualenv.pth` (18 B) shows as format
  `pytorch`: `.pth` is both a PyTorch weights extension and a
  Python path file. A size floor or skipping `site-packages`
  would fix it.
- **Hub repos with no weights.** `mlx-community/Ornith-1.0-35B-6bit`
  and `Ornith-1.0-9B-8bit` (40 B each), `hazyresearch/
  ncm-checkpoints` (40 B) and `nvidia/...-NVFP4` (1.3 MiB) show as
  models of format `unknown`. Their cache entries hold refs or
  config only (weights removed or never fetched). Listing them is
  arguably right, but they could be marked "no weights".
- **MLX models** are not a format of their own: an MLX repo with
  weights would show as `safetensors`. None on max has weights
  now, so this was not seen.

Missed:

- **Ollama, 12 GB, as expected.** `~/.ollama/models` holds
  `blobs/` (21 files named `sha256-<64 hex>`, no extension),
  `manifests/registry.ollama.ai/...` and `metadata/`. A model
  is named only by its manifest path
  (`manifests/<registry>/<namespace>/<model>/<tag>`), a JSON file
  listing layers by digest; the weights layer is the blob whose
  media type is `application/vnd.ollama.image.model` (a GGUF file
  without the extension). So recognizing Ollama means reading the
  manifests, then sizing the blobs they name. On max the
  manifests' contents were not read (auto mode refused listing
  inside that directory); the layout beyond `blobs/`,
  `manifests/registry.ollama.ai` and `metadata/` is from Ollama's
  documented format, not checked here.

## fleetctl gpu

```
no GPU telemetry on this node: Apple silicon GPU telemetry is not built yet (docs/features.md GPU-2)
```

Exit status 1. `/v1/gpu` answers 200 with
`{"unavailable":"...","gpus":[]}`.

## macmon for open decision D-4

`macmon` 0.7.2 (Homebrew) is installed; `mactop` is not. Nothing
was installed. One sample of `macmon pipe -s 1 --soc-info`, run as
the user without sudo, is in `docs/max/macmon-pipe.json`. One
JSON object per line; fields:

| Field | Meaning |
| --- | --- |
| `gpu_usage` | `[MHz, fraction busy]`, e.g. `[449, 0.09]` |
| `ecpu_usage`, `pcpu_usage` | same for the E and P clusters |
| `cpu_usage_pct` | whole CPU, fraction |
| `gpu_power`, `cpu_power`, `ane_power`, `ram_power`, `gpu_ram_power` | watts |
| `all_power`, `sys_power` | watts: SoC total, whole machine |
| `temp.cpu_temp_avg`, `temp.gpu_temp_avg` | degrees C |
| `memory.ram_total`, `ram_usage`, `swap_total`, `swap_usage` | bytes |
| `timestamp` | UTC, RFC 3339 |
| `soc` (with `--soc-info`) | chip name, Mac model, core counts, frequency tables, memory GB |

So without sudo macmon gives GPU busy and clock, power, and
temperature. It gives no per-process GPU use and no GPU memory
figure: on Apple silicon the GPU shares RAM, so `ram_usage` is
the whole machine. One sample took about one second (its
interval).
