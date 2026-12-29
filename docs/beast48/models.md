# Models and GPU on beast48

Step beast48-models-config, 2026-12-29. Configuration:
`config/models/beast48.toml`, named from
`config/nodes/beast48.toml`.

## Model directories

| Root | What is there |
| --- | --- |
| `/data2/llm/models` | GGUF files for llama.cpp, one directory per model |
| `/data2/llm/hf-cache` | hub cache of the llama.cpp work: Qwen3.8-27B, Qwen4-35B-A3B |
| `~/.cache/huggingface/hub` | default hub cache; mostly an unfinished DeepSeek-R1-GGUF download |
| `/data/dory2-data/cache/huggingface/hub` | hub cache of the dory2 vLLM server, shared-blob layout |
| `/data/Downloads/huggingface` | DeepSeek-R1-0528, 163 safetensors files |
| `/data/deepseek` | DeepSeek-R1-UD-IQ1_M, 4 GGUF files |
| `/data2/Downloads2` | the same 4 files again (files directly in it only) |
| `/data/tulu` | Llama-3.1-Tulu-3-405B, 1 of 191 files |
| `/usr/share/ollama/.ollama/models` | Ollama store in use, 117 GB, 16 models |
| `/var/lib/ollama/.ollama/models` | older Ollama store, 73 GB, not used by the running service |

Found by searching `/data2`, `/data`, `/home`, `/usr`, `/var`,
`/opt`, `/srv`, `/work` and `/root` for weight files over 20 MB
and for hub cache entries. Directories the user `mike` cannot
read were not searched.

Kinds are declared only where the model's name makes them certain.
Qwen3.6, Qwen3.8, Qwen4, Ornith and Dory are left unknown.

## fleetctl models

35 rows, 1.1 TiB, about 10 ms. Every GGUF and safetensors model
found by the search is listed. Wrong or misleading:

- **Shared-blob hub cache** (as on super, `docs/super/models.md`):
  the Dory model shows 477 KiB; it is 3.3 GB on disk.
- **`.locks/` listed as models** (as on max and super): six 0 B
  rows.
- **Split models are one row per file**: DeepSeek-R1-UD-IQ1_M is
  8 rows (4 files, 2 copies), not 2.
- **Unfinished downloads look like models**: unsloth/DeepSeek-R1-GGUF
  shows 25.1 GiB with format unknown, but its weights are all
  `*.incomplete` files. Three more hub entries hold no weights.
- **Ollama** is not read (known), so 190 GB in two stores is
  missing from the total.

## fleetctl gpu

```text
GPU 0 NVIDIA GeForce RTX 3060: 0% busy, memory 10.4 GiB of 12.0 GiB, 31 C, 12 W
  pid 3197637    10.3 GiB  VLLM::EngineCore -- nvidia/NVIDIA-Nemotron-Labs-Dory2.0-4B-NVFP4
```

Correct: one GPU, and the model named is the one the parent
`vllm serve` process was started with. The desktop's WebKit
process (117 MiB) is a graphics process; the compute query leaves
it out.

The real `nvidia-smi` output is saved as `gpus-beast48.csv` and
`apps-beast48.csv` in the gpu-facts test fixtures, with a test.
The parser read every line. This driver (620.85.02) reports the
temperature with decimals (31.56); the parser drops them.

`parse` also looks up the model name in `/proc` of the machine it
runs on, so the tests do not assert that field.
