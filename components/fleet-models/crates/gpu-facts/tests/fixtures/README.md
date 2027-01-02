# Fixtures

`gpus.csv` and `apps.csv` are hand-written in the shape `nvidia-smi` documents for
`--format=csv,noheader,nounits` with the fields of
`src/nvidia.rs`. The `-beast48` files are real output.

- `gpus.csv`: two GPUs; the second reports no power draw.
- `apps.csv`: three processes; one name has a comma, one has no
  memory figure, and the last line names an unknown GPU.
- `gpus-beast48.csv`, `apps-beast48.csv`: captured on beast48,
  2026-12-29: one RTX 3060, driver 620.85.02, one vLLM process.
  Unlike the hand-written file, the temperature has decimals.

Taken on max (MacBook Pro M1 Max, macOS 26.5), for Apple silicon
(`src/apple.rs`):

- `macmon-pipe.json`: one line of `macmon pipe -s 1` (macmon
  0.7.2), as in `docs/max/macmon-pipe.json`.
- `ioreg-a.txt`, `ioreg-b.txt`: the GPU (AGXAcceleratorG13X, with
  its PerformanceStatistics) and its first three clients from
  `ioreg -l -r -c IOAccelerator -d 2`, taken about a second apart
  while a 35B model was loaded. GPU memory in use: 23,584,768,000
  then 23,368,941,568 bytes; allocated ("Alloc system memory"):
  27,690,008,576 then 27,689,009,152 bytes. WindowServer's GPU time grew by
  9,165,458 ns; runningboardd has none.
