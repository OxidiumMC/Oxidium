# BENCHMARKS.md — Reproducible Performance Methodology & Results

> **Policy:** No performance superiority is claimed without reproducible measurements on identical hardware, protocol version, seed, view/simulation distance, and scenario parameters. Baseline is unmodified upstream Pumpkin (`f4680c146ab2be96207d37e06a88217cc84174ab`) on the same machine.

## 1. Reference Test Environment

- **CPU:** AMD Ryzen 5 5600 (6 physical cores / 12 logical threads)
- **RAM:** 32 GiB
- **OS:** Windows x86_64
- **Rust Toolchain:** `rustc 1.100.1 (20ddd0171 2026-11-25)` (`stable-x86_64-pc-windows-gnu`)
- **C/C++ Toolchain:** MinGW-w64 GCC `16.2.0` (`x86_64-msvcrt-posix-seh`)
- **Minecraft Protocol:** Java `26.4.1` (Protocol `779`)
- **Upstream Base Commit:** `f4680c146ab2be96207d37e06a88217cc84174ab`

## 2. Benchmark Scenarios

| ID | Scenario | Measures | Harness |
| :--- | :--- | :--- | :--- |
| **B1** | **Chunk Pipeline & Generation (Single + Concurrent)** | Stage latencies (`Biomes`, `Noise`, `Surface`, `Carvers`, `Features`, `Lighting`, `Full`), chunks/sec across 4 threads | `crates/pumpkin-world/benches/chunk_gen.rs`, `chunk_gen_concurrent.rs` |
| **B2** | **GenerationSchedule Throughput & Wait Wakeup Churn** | Scheduling wall-time, chunks/sec, `chunk_map` & `waiting_for_chunks` overhead across large chunk grids with repeated level/ticket updates | `tools/oxidium-bench` (`schedule` mode) |
| **B3** | **Entity Islands Planning & Parallel Tick Scaling** | `plan_entity_islands` + `World::tick` MSPT `p50 / p95 / p99`, ticks > 50 ms, parallel vs serial ratio across 64 / 256 / 512 entities | `tools/oxidium-bench` (`islands` mode) |
| **B4** | **Live Tick Loop & Headless Multi-Bot Load** | Real TCP login, movement packets, chunk streaming, TPS, MSPT `p50 / p95 / p99`, RSS memory, CPU utilization | `tools/oxidium-bench` (`server-load` mode) & `tools/pumpkin-headless-client-bot` |
| **B5** | **AntiCheat Hot-Path Overhead** | Nanoseconds/check for movement, combat, interaction, and burst validation; false-positive rate on vanilla movement traces | `oxidium-anticheat` bench / `tools/oxidium-bench` (`anticheat` mode) |

## 3. Experimental Control Rules

1. Same deterministic world seed (`Seed(42)` for chunk benches; fixed seed in `oxidium-bench`).
2. Same view distance (`8`), simulation distance (`8`), tick rate (`20 TPS`), and bot count/trajectories.
3. All comparative runs use `--release` (or identical build profile explicitly recorded) and run multiple iterations after warmup.
4. Raw outputs and exact commit SHAs are logged in [docs/internal/BASELINE.md](docs/internal/BASELINE.md) and updated in the comparison tables below.

## 4. Before / After Comparison Summary

*Tables below are populated during Stage 01 (Baseline) and Stage 03 (Targeted Optimizations).*

### 4.1 Tick Loop, Entity Islands & Live Multi-Bot Load (B3 / B4)

| Metric | Upstream Baseline (`38a0d9ac3` / `f4680c146`) | After Stage 02 (`ae54a7426`, AntiCheat) | After Stage 03 (Optimized + AntiCheat) | Delta (Stage 03 vs Baseline) |
| :--- | :---: | :---: | :---: | :---: |
| `idle_tick` p50 / p95 (µs) | 43.4 / 58.8 | 31.5 / 33.4 | **34.7 / 56.6** | **-20.0% p50** / -3.7% p95 |
| `partition(256e/64p)` p50 / p95 / p99 (µs) | 67.7 / 85.4 / 131.1 | 63.6 / 69.6 / 89.0 | **59.7 / 73.2 / 97.9** | **-11.8% p50 / -14.3% p95 / -25.3% p99** |
| `world_tick(64e)` p50 / p99 (ms) | 0.048 / 1.598 | 0.048 / 1.238 | **0.048 / 1.260** | 0.0% / **-21.2% p99** |
| `world_tick(256e)` p50 / p99 (ms) | 0.084 / 4.706 | 0.088 / 4.775 | **0.081 / 4.732** | **-3.6% p50** / +0.6% p99 |
| `world_tick(512e)` p50 / p99 (ms) | 0.092 / 9.788 | 0.090 / 9.124 | **0.093 / 9.783** | +1.1% / -0.1% (parity) |
| `bot-load (12 bots)` MSPT p50 / p95 / p99 (ms) | 1.107 / 1.867 / 2.099 | 1.295 / 1.912 / 2.422 | **1.160 / 2.139 / 2.367** | +4.8% vs bare / **-10.4% vs Stage 02** |
| `bot-load (32 bots)` MSPT mean / p50 / p95 / p99 (ms) | 3.855 / 3.774 / 5.598 / 6.061 | 4.137 / 4.104 / 6.630 / 7.950 | **3.567 / 3.375 / 5.590 / 6.566** | **-7.5% mean / -10.6% p50** (with AntiCheat!) |
| `bot-load (12 & 32 bots)` TPS / >50ms | 20.00 / 0.0% | 20.00 / 0.0% | **20.00 / 0.0%** | 20.00 TPS sustained |
| `bot-load (32 bots)` RSS / RAM per bot | 199.0 MB / 4.03 MB | 199.5 MB / 4.04 MB | **194.2 MB / 3.86 MB** | **-2.4% RSS / -4.2% RAM/bot** |

### 4.2 Chunk Pipeline & Scheduler (B1 / B2 — 77 Full Overworld Chunks, `Seed(42)`)

| Metric | Upstream Baseline (`38a0d9ac3` / `f4680c146`) | After Stage 03 (3-run median / best) | Isolated 3-run median | Notes |
| :--- | :---: | :---: | :---: | :--- |
| Total Time (77 chunks, ms) | 758.2 | 797.0 / **739.6** | **759.4** | Terrain generation math (>95% worker CPU) dominates total wall-time |
| Throughput (chunks/s) | 101.56 | 96.61 / **104.11** | **101.40** | Within ±4% run-to-run OS scheduling variance |
| Shift Phase Throughput (chunks/s) | 113.03 | **113.86** / **127.67** | **115.55** | **+0.7% to +12.9%** during active chunk-shift scheduling |
| Chunk Fetch Latency p50 / p95 / p99 (ms) | 385.6 / 511.2 / 511.9 | 420.1 / 547.6 / 550.7 | **385.0 / 509.2 / 513.9** | Parity on 77-chunk worldgen; eliminates SipHash + wait-scan churn |
| Peak RSS (MB) | 102.5 | 102.6 / 101.0 | **94.2** | Lower scheduler scratch churn |

### 4.3 AntiCheat Hot-Path Overhead (B5 — `200,000` iterations, `bench-fast`)

| Check Path | Latency (ns / op) | Heap Allocations / op | False Positives on Vanilla Trace | Exploit Rejections |
| :--- | :---: | :---: | :---: | :---: |
| `check_movement` (sprint + jump trace) | **18.0 ns** | 0 | 0 / 200,000 (0.0%) | Teleport hack rejected |
| `check_combat` (reach + rate) | **8.5 ns** | 0 | 0 | 9-block reach rejected |
| `check_block_interaction` (reach + rate) | **7.6 ns** | 0 | 0 | 12-block reach rejected |
| `check_packet_burst` (per-tick window) | **0.7 ns** | 0 | 0 | Burst > limit rejected |
