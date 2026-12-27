# Fixtures

Hand-written in the shape `nvidia-smi` documents for
`--format=csv,noheader,nounits` with the fields of
`src/nvidia.rs`. No machine with an NVIDIA GPU has been compared
with them yet.

- `gpus.csv`: two GPUs; the second reports no power draw.
- `apps.csv`: three processes; one name has a comma, one has no
  memory figure, and the last line names an unknown GPU.
