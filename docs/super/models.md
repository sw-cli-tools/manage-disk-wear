# Models and GPU on super

Step super-models-config, 2026-12-27. super is a Mac Studio M1
Ultra (Mac13,2, 64 GB), macOS 27.2.1. Configuration:
`config/models/super.toml`, named from `config/nodes/super.toml`.

## Model directories

| Root | On disk (du) | What is there |
| --- | --- | --- |
| `~/.cache/huggingface/hub` | 28 GB | hub cache, shared-blob layout: Qwen2.5-14B-Instruct (safetensors), pythia-160m, a refs-only Inkling-2-Mini-GGUF entry |
| `~/qwen4_data/cache/huggingface/hub` | 33 GB | a second hub cache (an `HF_HOME` for the Qwen4 MLX work): unsloth/Qwen4-35B-A3B-MLX-4bit |
| `~/models` | 46 GB | `Inkling-2-Mini-UD-Q4_K_M.gguf` (15.5 GiB) plus two more GGUF copies named `*.gguf_file` in `Mainline_Support/` and `Old_Support/` |
| `~/.ollama/models` | 4.4 GB | Ollama store: `qwen2.5-coder:7b` (`ollama list`: 4.7 GB) |

No LM Studio directory and no `lms`, `llama-server` or `mlx_lm`
on the PATH; `ollama` is installed (`/usr/local/bin/ollama`).

Kinds: only the Ollama model's is certain (qwen2.5-coder is a
coding LLM), and the inventory does not read Ollama, so no kind
is declared.

## fleetctl models

`target/release/fleetctl models --config config/nodes/super.toml`:
8 rows, 15.5 GiB, 0.02 s. The node manager's `/v1/models` gives the
same 8 rows (`total_bytes` 16624879730). About 111 GB of model
files sit under the four roots, so the inventory shows one
seventh of it.

Right:

- `~/models/Inkling-2-Mini-UD-Q4_K_M.gguf`, 15.5 GiB, gguf.
- The hub repos are found by name, with format safetensors where
  the snapshot holds safetensors.

Wrong or misleading:

- **Shared-blob hub caches are measured as nearly empty.** Both
  hub caches carry `blobs/.huggingface-shared-blobs`: the weights
  live once in `hub/blobs/<xx>/<sha256>` and each repo's own
  `blobs/` holds symlinks into it (for example
  `models--Qwen--Qwen2.5-14B-Instruct/blobs/b477be75...` ->
  `../../blobs/52/520b35e3...`). The inventory does not follow
  symlinks, so it counts the link sizes only:

  | Repo | fleetctl | Real (`du -shL snapshots`) |
  | --- | --- | --- |
  | Qwen/Qwen2.5-14B-Instruct | 11.0 MiB | 28 GB |
  | unsloth/Qwen4-35B-A3B-MLX-4bit | 664.7 KiB | 33 GB |
  | EleutherAI/pythia-160m | 2.0 MiB | 360 MB |

  max's hub cache does not use this layout (its repos summed to
  the cache's `du`), so this was not seen there. A fix that keeps
  the no-symlink rule: resolve a repo blob link only when it
  points into the same cache's `blobs/`, and size the target
  (counting each blob once).
- **`.locks/` listed as models**, as on max: three 0 B rows that
  repeat a repo's name.
- **A refs-only repo.** `unsloth/Inkling-2-Mini-GGUF` (40 B) holds
  only `refs/`: the GGUF was downloaded with `--local-dir` into
  `~/models` (its `.cache/huggingface/download/` metadata is
  there). So the model appears twice, once with its weights and
  once without.

Missed:

- **`*.gguf_file` copies**: `~/models/Mainline_Support/
  Inkling-2-Mini-UD-Q4_K_M.gguf_file` (16,610,544,608 B) and
  `~/models/Old_Support/...gguf_file` (16,610,543,328 B). Both
  start with the `GGUF` magic and are separate inodes, so 31 GiB
  of real GGUF weights go unlisted because the extension is not
  `.gguf`. Reading the 4-byte magic would catch them; whether
  renamed copies should count as models is a design choice.
- **Ollama**, as expected. Layout on super:
  `manifests/registry.ollama.ai/library/qwen2.5-coder/7b` is a
  Docker v2 manifest (JSON) whose `layers` name blobs by digest
  with a `mediaType`: `application/vnd.ollama.image.model`
  (4,683,074,048 B, the GGUF weights), `.template`, `.system`,
  `.license`. The blobs are `blobs/sha256-<hex>` files. This
  Ollama also writes `manifests-v2/ollama.com/...` and
  `metadata/sha256-<hex>.json` beside the classic layout, so a
  reader should accept either manifest tree. Name and tag come
  from the manifest path (`library/<name>/<tag>`).

## fleetctl gpu

`fleetctl gpu --config config/nodes/super.toml` exits 1 with "no
GPU telemetry on this node: Apple silicon GPU telemetry is not
built yet (docs/features.md GPU-2)", as expected; `/v1/gpu` says
the same in `unavailable` with an empty `gpus` list.

Decision D-4: neither `macmon` nor `mactop` is installed on super
(not on the PATH, not in `brew list`), so no sample was taken;
nothing was installed. max's sample (`docs/max/macmon-pipe.json`)
stands for both Macs until one is.
