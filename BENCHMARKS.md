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

| Metric | Upstream Baseline (`38a0d9ac3` / `f4680c146`) | After Stage 02 (AntiCheat) | After Stage 03 (Optimized) | Delta (Stage 03 vs Baseline) |
| :--- | :---: | :---: | :---: | :---: |
| `partition(256e/64p)` p50 / p99 (µs) | 67.7 / 131.1 | 63.6 / 89.0 | *pending* | — |
| `world_tick(256e)` p50 / p99 (ms) | 0.084 / 4.706 | 0.088 / 4.775 | *pending* | — |
| `world_tick(512e)` p50 / p99 (ms) | 0.092 / 9.788 | 0.090 / 9.124 | *pending* | — |
| `bot-load (12 bots)` MSPT p50 / p95 / p99 (ms) | 1.107 / 1.867 / 2.099 | 1.295 / 1.912 / 2.422 | *pending* | — |
| `bot-load (32 bots)` MSPT p50 / p95 / p99 (ms) | 3.774 / 5.598 / 6.061 | 4.104 / 6.630 / 7.950 | *pending* | — |
| `bot-load (12 bots)` TPS / >50ms | 20.00 / 0.0% | 20.00 / 0.0% | *pending* | — |
| `bot-load (32 bots)` RSS / RAM per bot | 199.0 MB / 4.03 MB | 199.5 MB / 4.04 MB | *pending* | — |

### 4.2 Chunk Pipeline & Scheduler (B1 / B2 — 77 Full Overworld Chunks, `Seed(42)`)

| Metric | Upstream Baseline (`38a0d9ac3` / `f4680c146`) | After Stage 03 (Optimized) | Delta |
| :--- | :---: | :---: | :---: |
| Total Time (77 chunks, ms) | 758.2 | *pending* | — |
| Throughput (chunks/s) | 101.56 | *pending* | — |
| Chunk Fetch Latency p50 / p95 / p99 (ms) | 385.6 / 511.2 / 511.9 | *pending* | — |
| Peak RSS (MB) | 102.5 | *pending* | — |

### 4.3 AntiCheat Hot-Path Overhead (B5 — `200,000` iterations, `bench-fast`)

| Check Path | Latency (ns / op) | Heap Allocations / op | False Positives on Vanilla Trace | Exploit Rejections |
| :--- | :---: | :---: | :---: | :---: |
| `check_movement` (sprint + jump trace) | **18.0 ns** | 0 | 0 / 200,000 (0.0%) | Teleport hack rejected |
| `check_combat` (reach + rate) | **8.5 ns** | 0 | 0 | 9-block reach rejected |
| `check_block_interaction` (reach + rate) | **7.6 ns** | 0 | 0 | 12-block reach rejected |
| `check_packet_burst` (per-tick window) | **0.7 ns** | 0 | 0 | Burst > limit rejected |
