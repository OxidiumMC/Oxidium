# PROGRESS.md — Oxidium Engineering Handover & Stage Log

- **Active Branch:** `oxidium`
- **Upstream Base Commit:** `f4680c146ab2be96207d37e06a88217cc84174ab` (tag: `upstream-base`, branch: `master`, remote: `upstream`)
- **Toolchain:** `rustc 1.100.1 (20ddd0171 2026-11-25)` (`stable-x86_64-pc-windows-gnu`), MinGW-w64 GCC `16.2.0`
- **Machine:** Windows x86_64, AMD Ryzen 5 5600 (6C/12T), 32 GiB RAM

---

## Stage Summary

| Stage | Title | Status | Commit SHA | Verification |
| :--- | :--- | :--- | :--- | :--- |
| **00** | Foundation & Audit | **DONE** | `38a0d9ac3` | `cargo check`, `cargo build -p pumpkin`, 2,361 upstream tests PASS, live boot test PASS (`1206ms`) |
| **01** | Baseline | **DONE** | *(pending commit)* | `oxidium-bench` (`bench-fast`, 3 runs + 32-bot run), `pumpkin-headless-client-bot` 8/8 PASS (`998ms`), raw JSON + `BASELINE.md` |
| **02** | Native AntiCheat Skeleton (Green) | **IN PROGRESS** | — | `crates/oxidium-anticheat` + pre-mutation hooks in `pumpkin-core` |
| **03** | Targeted Optimizations (Orange) | Pending | — | Measured hot-path fixes in `GenerationSchedule` & `EntityIslands` / tick loop + before/after benches |
| **04** | Plugin Security & Trust Boundaries (Green) | Pending | — | `crates/oxidium-security`, default-deny `NativeTrusted`, SHA-256 allowlist |
| **05** | Server Metrics, Security & Branding (Green) | Pending | — | `crates/oxidium-metrics`, safe public branding, telemetry/security defaults |

---

## Stage 00 — Foundation & Audit Log

### Completed Actions
1. Cloned `https://github.com/Pumpkin-MC/Pumpkin` with full Git history into `C:\Oxidium`; renamed remote `origin -> upstream`, tagged `upstream-base` at `f4680c146ab2be96207d37e06a88217cc84174ab`, created development branch `oxidium`.
2. Audited all **28** Cargo workspace members + `crates/pumpkin-plugin-wit` (identifying 3 new crates added since blueprint v0.1: `pumpkin-datafix`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`).
3. Audited licenses across every crate: 24 `GPL-3.0-only` crates and 5 permissive `MIT OR Apache-2.0` crates/directories (`pumpkin-plugin-api`, `pumpkin-plugin-utils`, `pumpkin-plugin-wit`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`).
4. Audited core subsystems against exact source files:
   - Runtime/Ticker: `crates/pumpkin/src/main.rs`, `dedicated_server.rs`, `crates/pumpkin-core/src/server/ticker.rs`, `crates/pumpkin-core/src/server/mod.rs`
   - Chunk Pipeline: `crates/pumpkin-world/src/chunk_system/schedule.rs`, `dag.rs`, `chunk_holder.rs`, `worker_logic.rs`
   - Entity Islands: `crates/pumpkin-core/src/world/entity_islands.rs`, `crates/pumpkin-core/src/world/mod.rs`
   - Networking & Player Actions: `crates/pumpkin-core/src/net/mod.rs`, `net/java/mod.rs`, `net/java/outgoing.rs`, `net/packet_limiter.rs`, `entity/player/client_move.rs`, `net/java/play/{player_position,attack,interact,use_item_on,player_action}.rs`
   - Plugins & Security: `crates/pumpkin-core/src/plugin/{mod,reloading,permissions,cache}.rs`, `plugin/loader/{mod,native}.rs`, `crates/pumpkin-wasm-host/src/{lib,runtime,signature}.rs`, `crates/pumpkin-config/src/plugins.rs`
5. Built and verified unmodified upstream `f4680c146`:
   - `cargo check -p pumpkin` -> PASS (0 errors)
   - `cargo build -p pumpkin` -> PASS (`BUILD_EXIT=0`)
   - Live boot test (`target/debug/pumpkin.exe` in temp dir, clean `stop`) -> PASS (`BOOT_EXIT=0`, startup `1206ms`, 3 dimensions + 310 embedded GameTests loaded, zero errors/panics)
   - Upstream test suites -> **2,361 passed, 0 failed, 3 ignored** across `pumpkin` (5), `pumpkin-command` (95), `pumpkin-config` (35), `pumpkin-inventory` (47), `pumpkin-nbt` (11), `pumpkin-protocol` (221), `pumpkin-util` (126), `pumpkin-world` (423, incl. `stage_parity_hashes`), `pumpkin-core` (1398; 4 transient failures under 12-thread parallel run passed in `2.28s` under `--test-threads=1`).
6. Created Stage 00 documentation & context files:
   - [docs/internal/AUDIT.md](docs/internal/AUDIT.md)
   - [docs/upstream/PUMPKIN_AGENTS.md](docs/upstream/PUMPKIN_AGENTS.md)
   - [NOTICE.md](NOTICE.md), [AGENTS.md](AGENTS.md), [VISION.md](VISION.md), [ARCHITECTURE.md](ARCHITECTURE.md), [ROADMAP.md](ROADMAP.md), [ANTICHEAT.md](ANTICHEAT.md), [PLUGIN_SYSTEM.md](PLUGIN_SYSTEM.md), [THREAT_MODEL.md](THREAT_MODEL.md), [BENCHMARKS.md](BENCHMARKS.md), [UPSTREAM.md](UPSTREAM.md), [DECISIONS.md](DECISIONS.md), [PROGRESS.md](PROGRESS.md).

### Next Action
Stage 01 complete; see Stage 01 log below. Proceeding immediately to **Stage 02 — Native AntiCheat Skeleton**.

---

## Stage 01 — Baseline Log

### Completed Actions
1. Added `tools/oxidium-bench` (`GPL-3.0-only`) and `[profile.bench-fast]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 16`) to root `Cargo.toml`.
2. Verified `cargo clippy --no-deps -p oxidium-bench --all-targets` (`CLIPPY_EXIT=0`, zero warnings).
3. Ran 3 full baseline passes (`baseline_upstream_run1..3.json`) plus a 32-bot scaling pass (`baseline_upstream_32bots.json`) on unmodified upstream code (`38a0d9ac3` / `f4680c146`):
   - `tick-floor` median: `idle_tick p50 = 43.4 µs`, `p95 = 58.8 µs`, `p99 = 120.1 µs`; `update_tick_times p50 = 0.10 µs`.
   - `entity-islands` median: `partition(256e/64p) p50 = 67.7 µs`, `p99 = 131.1 µs`; `world_tick(512e) p50 = 0.092 ms`, `p95 = 2.458 ms`, `p99 = 9.788 ms` (105x tail spike!).
   - `chunk-pipeline` (77 full Overworld chunks, Seed 42) median: `758.2 ms` (`101.56 chunks/s`, latency `p50 = 385.6 ms`, `p99 = 511.9 ms`, RSS `102.5 MB`).
   - `bot-load (12 bots, 200 ticks, 2400 move packets)` median: login `81.1 ms`, MSPT `mean = 1.056 ms`, `p50 = 1.107 ms`, `p95 = 1.867 ms`, `p99 = 2.099 ms`, `TPS = 20.00`, `>50ms = 0.0%`, RSS `151.6 MB` (`5.01 MB/bot`).
   - `bot-load (32 bots, 200 ticks, 6400 move packets)`: login `169.2 ms`, MSPT `mean = 3.855 ms`, `p50 = 3.774 ms`, `p95 = 5.598 ms`, `p99 = 6.061 ms`, `TPS = 20.00`, RSS `199.0 MB` (`4.03 MB/bot`).
4. Ran official `tools/pumpkin-headless-client-bot` integration suite: **8/8 PASS in 998ms** (`BOT_SUITE_EXIT=0`).
5. Recorded full raw results and data-driven Stage 03 bottleneck targets in [docs/internal/BASELINE.md](docs/internal/BASELINE.md) and [BENCHMARKS.md](BENCHMARKS.md).

