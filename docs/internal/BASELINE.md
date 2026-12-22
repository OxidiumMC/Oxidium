# Oxidium Stage 01 — Unmodified Upstream Baseline (`docs/internal/BASELINE.md`)

- **Date:** 2026-12-22
- **Upstream Base Commit:** `f4680c146ab2be96207d37e06a88217cc84174ab` (Stage 00 docs commit `38a0d9ac3`, zero runtime Rust code altered)
- **Hardware:** AMD Ryzen 5 5600 (6C / 12T), 31.93 GiB RAM, Windows x86_64
- **Toolchain:** `rustc 1.100.1` (`stable-x86_64-pc-windows-gnu`), MinGW-w64 GCC `16.2.0`
- **Build Profile:** `bench-fast` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 16`)
- **Harness:** `tools/oxidium-bench` (`Seed(42)`, Java `26.4.1` Protocol `779`)
- **Raw JSON Artifacts:**
  - `docs/internal/bench_data/baseline_upstream_run1.json`
  - `docs/internal/bench_data/baseline_upstream_run2.json`
  - `docs/internal/bench_data/baseline_upstream_run3.json`
  - `docs/internal/bench_data/baseline_upstream_32bots.json`

---

## 1. Tick Loop Floor (`tick-floor`, 1,000 idle ticks + 2,000 `update_tick_times`)

| Run | Idle Tick p50 (µs) | Idle Tick p95 (µs) | Idle Tick p99 (µs) | Idle Tick Mean (µs) | `update_tick_times` p50 (µs) | `update_tick_times` p95 (µs) | RSS (MB) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Run 1 | 43.40 | 58.80 | 176.20 | 96.20 | 0.10 | 0.80 | 46.2 |
| Run 2 | 49.40 | 59.00 | 113.10 | 107.72 | 0.10 | 0.70 | 30.8 |
| Run 3 | 31.20 | 33.70 | 120.10 | — | 0.10 | 0.20 | 30.8 |
| **Median** | **43.40** | **58.80** | **120.10** | — | **0.10** | **0.70** | **30.8** |

---

## 2. Entity Islands Planning & World Tick Scaling (`entity-islands`, 200 measured ticks)

### 2.1 Pure Spatial Partitioning Microbenchmark (`partition(256 entities, 64 idle, 64 players)`, 500 iters)

| Run | Mean (µs) | p50 (µs) | p95 (µs) | p99 (µs) | Max (µs) |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Run 1 | 74.50 | 67.7 | 111.6 | 131.1 | 210.5 |
| Run 2 | 71.94 | 68.1 | 85.4 | 143.4 | 450.7 |
| Run 3 | — | 62.7 | 68.6 | 87.3 | — |
| **Median** | **73.22** | **67.7** | **85.4** | **131.1** | — |

### 2.2 Live World Tick Scaling (64 / 256 / 512 Entities in Separated Forced Chunks)

| Entities | Run | Mean (ms) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | >50 ms (%) | TPS |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **64** | Run 1 | 0.385 | 0.048 | 0.607 | 1.425 | 32.414 | 0.0% | 20.00 |
| **64** | Run 2 | 0.226 | 0.048 | 0.470 | 1.598 | 3.712 | 0.0% | 20.00 |
| **64** | Run 3 | — | 0.083 | — | 2.550 | — | 0.0% | 20.00 |
| **256** | Run 1 | 0.614 | 0.084 | 1.383 | 4.597 | 6.120 | 0.0% | 20.00 |
| **256** | Run 2 | 0.685 | 0.086 | 1.623 | 6.185 | 8.234 | 0.0% | 20.00 |
| **256** | Run 3 | — | 0.076 | — | 4.706 | — | 0.0% | 20.00 |
| **512** | Run 1 | 1.137 | 0.092 | 2.458 | 9.788 | 20.609 | 0.0% | 20.00 |
| **512** | Run 2 | 1.142 | 0.091 | 2.550 | 10.167 | 20.745 | 0.0% | 20.00 |
| **512** | Run 3 | — | 0.100 | — | 9.518 | — | 0.0% | 20.00 |

**Key Diagnostic Finding:** On 512 entities, median MSPT is `0.092 ms`, whereas `p95` jumps to `2.46–2.55 ms` and `p99` spikes to **`9.52–10.17 ms` (~105x p50!)** with `max ~20.7 ms`. That massive tail spike aligns with per-tick allocation churn (`active_chunks.clone()`, `plan_entity_islands` allocations, `O(N*P)` player loop, and `prune_block_writes` section lookups) + periodic housekeeping ticks.

---

## 3. End-to-End Chunk Pipeline (`chunk-pipeline`, 77 Full Overworld Chunks, `Seed(42)`)

Phase 1: 7×7 initial square (`49` chunks concurrently) + Phase 2: sliding +4 X shift (`28` newly generated chunks).

| Run | Total Time (ms) | Total Throughput (chunks/s) | Initial (chunks/s) | Shift (chunks/s) | Latency p50 (ms) | Latency p95 (ms) | Latency p99 (ms) | RSS (MB) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Run 1 | 751.9 | 102.40 | 95.50 | 117.22 | 380.6 | 511.2 | 511.9 | 117.1 |
| Run 2 | 813.5 | 94.65 | 92.39 | 98.88 | 393.9 | 527.6 | 529.1 | 102.3 |
| Run 3 | 758.2 | 101.56 | 96.00 | 113.03 | 385.6 | 506.6 | 507.6 | 102.5 |
| **Median** | **758.2** | **101.56** | **95.50** | **113.03** | **385.6** | **511.2** | **511.9** | **102.5** |

---

## 4. Live Multi-Bot TCP Load (`bot-load`, Java `26.4.1`, 200 Measured Ticks)

| Bots | Run | Login (ms) | Packets Sent | MSPT Mean (ms) | MSPT p50 (ms) | MSPT p95 (ms) | MSPT p99 (ms) | MSPT Max (ms) | >50 ms (%) | TPS | RSS Before → After (MB) | Delta / Bot (MB) |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **12** | Run 1 | 85.2 | 2,400 | 1.056 | 1.107 | 1.867 | 2.071 | 2.684 | 0.0% | 20.00 | 104.7 → 163.1 | 4.86 |
| **12** | Run 2 | 81.1 | 2,400 | 1.238 | 1.256 | 1.953 | 2.564 | 3.091 | 0.0% | 20.00 | 88.1 → 151.6 | 5.29 |
| **12** | Run 3 | 69.8 | 2,400 | 1.016 | 0.990 | 1.732 | 2.099 | 2.424 | 0.0% | 20.00 | 90.7 → 150.8 | 5.01 |
| **12 (Median)** | — | **81.1** | **2,400** | **1.056** | **1.107** | **1.867** | **2.099** | **2.684** | **0.0%** | **20.00** | **90.7 → 151.6** | **5.01** |
| **32** | Run 1 | 169.2 | 6,400 | 3.855 | 3.774 | 5.598 | 6.061 | 6.801 | 0.0% | 20.00 | 69.9 → 199.0 | 4.03 |

---

## 5. Bottleneck Selection for Stage 03 (Data-Driven)

Based on the measured Stage 01 numbers above (and NOT guesswork):
1. **Primary Target #1 — `EntityIslands` spatial partitioning & tick-path overhead (`crates/pumpkin-core/src/world/entity_islands.rs` & `world/mod.rs`):**
   - `partition(256e/64p)` takes **67.7 µs** median / **131.1 µs** p99 per call because:
     - `for (slot, (_, reach)) in nodes.iter().enumerate()` performs an `O(N * P)` linear scan over every player for every entity (`entity_islands.rs:795-800`) instead of querying a spatial player grid!
     - `slots`, `island_of_root`, and `islands` hashmaps/vecs allocate without `with_capacity`, and `World::tick` clones the entire `active_chunks` `HashSet` every single tick (`world/mod.rs:2652-2656`).
     - In `World::plan_entity_islands`, building `ticking: FxHashSet<i32>` and scanning all `entities_to_tick` even when `entities_to_tick.len() == tickable.len()` (common case!) wastes an entire hash-set allocation + N insertions + N lookups every tick!
2. **Primary Target #2 — `GenerationSchedule` hot-path overhead (`crates/pumpkin-world/src/chunk_system/schedule.rs`):**
   - `chunk_map` uses `std::collections::HashMap` (SipHash) instead of `HashMapType` (`FxHashMap`), even though every other map in `schedule.rs` uses `FxHashMap`.
   - `check_waiting_tasks` runs after *every single* `receive_chunk`, allocating `waiting_keys: Vec<NodeKey>` + `now_ready` + `stale` and scanning every waiting task with `(2r+1)^2` `chunk_map` lookups! Keeping a compact reverse index (`waiters_by_chunk: HashMapType<ChunkPos, Vec<NodeKey>>`) or targeted wakeup only re-checks tasks actually waiting on the arrived chunk (zero scan & zero allocation when unrelated chunks arrive!).
   - `sort_queue` / `purge_dropped_queue_entries` rebuilds the heap into a fresh `Vec` instead of reusing a persistent scratch `Vec` / `into_vec` in-place!
3. **Secondary Target #3 — `Server::update_tick_times` (`crates/pumpkin-core/src/server/mod.rs:2042-2081`):**
   - Skip allocating/scanning worlds and players for `CDebugSample` when zero players have subscribed (`AtomicUsize` subscriber count fast-path — eliminates O(worlds × players) scan on every tick under 32+ player load!).
