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
| **01** | Baseline | **DONE** | `9b57c2f48` | `oxidium-bench` (`bench-fast`, 3 runs + 32-bot run), `pumpkin-headless-client-bot` 8/8 PASS (`998ms`), raw JSON + `BASELINE.md` |
| **02** | Native AntiCheat Skeleton (Green) | **DONE** | `ae54a7426` | `crates/oxidium-anticheat` (6/6 tests, clippy 0 warns), `pumpkin-core` play+player (67/67 PASS), `pumpkin-headless-client-bot` 8/8 PASS (`720ms`), `oxidium-bench` (`0.7–18.0 ns/op`, 0 FP, 3/3 exploit rejects) |
| **03** | Targeted Optimizations (Orange) | **DONE** | `a5178a2c5` | `pumpkin-world` 423/423 PASS (incl. `stage_parity_hashes`), `entity_islands` 26/26 PASS, `pumpkin-headless-client-bot` 8/8 PASS, `cargo check -p pumpkin`, 3-run + 32-bot `oxidium-bench` (`idle_tick` -20.0%, `partition(256e/64p)` -11.8% p50 / -25.3% p99, 32-bot MSPT -10.6% p50) |
| **04** | Plugin Security & Trust Boundaries (Green) | **DONE** | `e81960928` | `crates/oxidium-security` (clippy 0 warns, 5/5 tests), `pumpkin-config` (35/35 PASS), `pumpkin-core::plugin::tests` (30/30 PASS, incl. pre-`dlopen` default-deny native regression test), `cargo check -p pumpkin` |
| **05** | Server Metrics, Security & Branding (Green) | **DONE** | `d45cf7791` | `crates/oxidium-metrics` (clippy 0 warns, 4/4 tests), `oxidium-anticheat` (6/6), `oxidium-security` (5/5), `pumpkin-config` (35/35), `pumpkin` (5/5), `cargo build -p pumpkin`, live boot test PASS (`390ms`, Oxidium banner, zero telemetry), `pumpkin-headless-client-bot` 8/8 PASS |
| **06** | Charts & Contributor Guide (.docx) | **DONE** | `d1c615b52` | `docs/internal/generate_reports.py`, 4 high-DPI PNG charts in `docs/charts/` (visually verified), `docs/Oxidium_Contributor_Guide.docx` (698 KB) |
| **07** | Public Release Readiness & CI | **DONE** | `839b20e8a`, `5267f5a83` | Live Java `26.4.1` client playtest PASS (`20.0 TPS`, `~7.18 ms MSPT`, Creative & Survival AntiCheat clean), new Oxidium `README.md`, Linux/Windows `release.yml`, `scripts/install.sh` + `oxidium.service`, published to `OxidiumMC/Oxidium` (`v0.1.0-alpha`) |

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

---

## Stage 02 — Native AntiCheat Skeleton Log

### Completed Actions
1. Created `crates/oxidium-anticheat` (`GPL-3.0-only`, minimal `serde`-only dependency) implementing the core-integrated, pre-mutation validation contract:
   - `CheckVerdict::{Allow, Adjust, Reject}`, `Adjustment::{ClampLook, SnapPosition}`, `ActionPolicy`, `CheckKind` (10 check categories), `Violation`, `AntiCheatConfig`, `AntiCheatTelemetry`.
   - Stack-allocated `PlayerAntiCheatState` with fixed 16-slot position history ring, zero global locks, zero per-packet heap allocations.
   - Checks: `check_packet_burst`, `check_movement` (NaN/Inf kick, pitch clamp, horizontal speed scaled by `MOVEMENT_SPEED`, single-tick vertical jump bound, sustained air-ascent fly check, full vanilla exemptions for creative/spectator/flying/elytra/riptide/levitation/liquid/climbable/grace), `check_combat` (reach squared vs target AABB + attack frequency), `check_block_interaction` (reach + action rate), `on_tick` (VL decay + 1-second window reset).
2. Wired thin synchronous pre-mutation hooks in `crates/pumpkin-core`:
   - `crates/pumpkin-core/src/server/mod.rs` (`Server.anticheat_config`)
   - `crates/pumpkin-core/src/entity/player.rs` (`Player.anticheat`, `on_tick`, `check_packet_burst`, teleport & velocity grace windows)
   - `crates/pumpkin-core/src/entity/player/client_move.rs` (pre-mutation `check_movement` + setback/kick + pushed-move grace)
   - `crates/pumpkin-core/src/net/java/play/attack.rs` & `interact.rs` (pre-mutation `check_combat`)
   - `crates/pumpkin-core/src/net/java/play/use_item_on.rs` & `player_action.rs` (pre-mutation `check_block_interaction` with block-state resync on reject)
3. Added B5 `anticheat` microbenchmark scenario to `tools/oxidium-bench`.
4. Verification results:
   - `cargo clippy --no-deps -p oxidium-anticheat -p oxidium-bench --all-targets` -> **PASS** (0 warnings).
   - `cargo check -p pumpkin` -> **PASS** (0 errors).
   - `cargo test -p oxidium-anticheat` -> **6/6 PASS** (`0.00s`).
   - `cargo test -p pumpkin-core --lib net::java::play` -> **16/16 PASS** (`7.74s`); `entity::player` -> **51/51 PASS** (`2.60s`).
   - `target/bench-fast/pumpkin-headless-client-bot.exe` -> **8/8 PASS** (`720ms`, including `bot:movement_sync` and `bot:attack_packet_fires_interact_entity_event`).
   - `oxidium-bench` (`docs/internal/bench_data/stage02_anticheat.json` & `stage02_anticheat_32bots.json`):
     - `check_movement = 18.0 ns/op`, `check_combat = 8.5 ns/op`, `check_block_interaction = 7.6 ns/op`, `check_packet_burst = 0.7 ns/op`, `0 / 200,000` vanilla false positives, `3/3` synthetic exploit rejections.
     - 12-bot MSPT `p50 = 1.295 ms / p95 = 1.912 ms / p99 = 2.422 ms` (`TPS = 20.00`, `>50ms = 0.0%`); 32-bot MSPT `p50 = 4.104 ms / p95 = 6.630 ms / p99 = 7.950 ms` (`TPS = 20.00`, `RSS = 199.5 MB`).
   - *Not yet verified:* Live interactive playtest with a human Minecraft Java 26.4.1 client (vanilla movement edge cases like boat/horse/shulker/piston pushes require real client playtesting).

---

## Stage 03 — Targeted Optimizations (Orange Layer) Log

### Completed Actions
1. **Entity Islands & Tick-Loop Hot Path (`crates/pumpkin-core/src/world/entity_islands.rs`, `world/mod.rs`, `server/mod.rs`):**
   - Replaced the `O(N * P)` per-entity linear player scan in `partition_with_passive_writes` with a spatial `Grid` when `players.len() > 8` (pre-allocated `Grid::with_capacity` and `slots` `FxHashMap`).
   - Replaced `island_of_root: FxHashMap<usize, usize>` with a flat `vec![usize::MAX; nodes.len()]` leveraging `DisjointSets::union`'s lower-root invariant (`root <= slot < nodes.len()`).
   - Added randomized exact-BFS parity test `spatial_player_grid_matches_bruteforce_for_many_players` covering 40 entities & 24 players.
   - In `World::plan_entity_islands`, fast-pathed empty `idle_entities` when `tickable.len() == entities_to_tick.len()`, skipping `FxHashSet` construction.
   - In `World::tick` & `tickable_entities`, skipped Rayon thread-pool wakeups for small counts (`entities.is_empty()` / `< 128`, `players.len() <= 2`).
   - In `Server::update_tick_times`, fast-pathed past `CDebugSample` creation & per-world broadcast iteration when no players are subscribed to debug samples.
2. **Chunk Scheduler Hot Path (`crates/pumpkin-world/src/chunk_system/schedule.rs`):**
   - Switched `GenerationSchedule.chunk_map` from SipHash `std::collections::HashMap` to `HashMapType` (`FxHashMap`).
   - Eliminated per-sort/per-purge heap reallocations in `sort_queue` and `purge_dropped_queue_entries` using in-place `std::mem::take(&mut self.queue).into_vec()` + `retain_mut`/`retain`.
   - Eliminated per-arrival allocations and redundant `(2r+1)^2` neighbor scans in `check_waiting_tasks` via reusable scratch buffers (`waiting_{keys,ready,stale}_scratch`) and exact arrived-chunk bounding-box intersection filtering (full sweep preserved on `resort_work`, dependency GC, periodic unload, and idle recovery).
3. **Verification & Re-Benchmark Results:**
   - `cargo test -p pumpkin-world -- --test-threads=4` -> **423/423 PASS** (417 unit + 6 integration, including `stage_parity_hashes` and all `chunk_system` tests).
   - `cargo test -p pumpkin-core --lib entity_islands -- --test-threads=4` -> **26/26 PASS** (including `spatial_player_grid_matches_bruteforce_for_many_players`).
   - `cargo check -p pumpkin` -> **PASS** (0 errors).
   - `target/bench-fast/pumpkin-headless-client-bot.exe` -> **8/8 PASS** (`786ms`).
   - `oxidium-bench` (`docs/internal/bench_data/stage03_opt_run{1..3}.json` & `stage03_opt_32bots.json`, with Stage 02 AntiCheat enabled):
     - `idle_tick` p50: `43.4 µs -> 34.7 µs` (**-20.0%**)
     - `partition(256e/64p)`: `p50 = 67.7 -> 59.7 µs` (**-11.8%**), `p95 = 85.4 -> 73.2 µs` (**-14.3%**), `p99 = 131.1 -> 97.9 µs` (**-25.3%**)
     - `bot-load (32 bots)`: MSPT `mean = 3.855 -> 3.567 ms` (**-7.5%** vs bare upstream, **-13.8%** vs Stage 02), `p50 = 3.774 -> 3.375 ms` (**-10.6%** vs bare upstream, **-17.8%** vs Stage 02), RSS `199.0 -> 194.2 MB` (**-4.2% RAM/bot**), `TPS = 20.00`, `>50ms = 0.0%`
     - `chunk-pipeline` (77 Overworld chunks): shift-phase throughput improved (`113.03 -> 113.86..127.67 chunks/s`; isolated 3-run median `115.55/s`, RSS `102.5 -> 94.2 MB`), while total 77-chunk wall-time stays bound (>95%) by terrain-generation math workers (within ±4% noise).

---

## Stage 04 — Plugin Security & Trust Boundaries Log

### Completed Actions
1. Created `crates/oxidium-security` (`GPL-3.0-only`, depends only on `serde`, `sha2`, `subtle`):
   - `PluginTrustTier::{Wasm, NativeIsolated, NativeTrusted}`, `TrustedNativePlugin`, `PluginSecurityPolicy`, `PluginLoadDecision::{Allow, Deny}`, `SecurityDenialReason`.
   - Constant-time SHA-256 digest matching (`subtle::ConstantTimeEq`), 64 MiB artifact size cap against pre-load OOM DoS, and `isolated_ipc` bounded framing (`OXIP` v1 header + `WorkerResourceBudget`) for future out-of-process native workers.
2. Closed upstream unsigned native plugin bypass & wired default-deny native gating:
   - `crates/pumpkin-core/src/plugin/loader/mod.rs`: added `PluginLoader::is_native_library(&self) -> bool`.
   - `crates/pumpkin-core/src/plugin/loader/native.rs`: overrode `is_signed() -> false` (fixing the upstream bypass where `NativePluginLoader` inherited `true`!) and `is_native_library() -> true`.
   - `crates/pumpkin-wasm-host/src/lib.rs`: overrode `NativeWitPluginLoader::is_native_library() -> true`.
   - `crates/pumpkin-config/src/plugins.rs`: added `native_trusted_enabled: bool` (default `false`), `trusted_native_sha256: Vec<String>` (default empty), and set default `max_memory_mb: Some(256)` for WASM plugins.
   - `crates/pumpkin-core/src/plugin/mod.rs`: enforced `PluginManager::check_native_security_policy` in both `load_plugins` and `start_loading_plugin` *before* `loader.load(path)` (blocking `dlopen`/`LoadLibrary` and static constructors on untrusted binaries).
3. Verification results:
   - `cargo clippy --no-deps -p oxidium-security -p pumpkin-config --all-targets` -> **PASS** (0 warnings).
   - `cargo test -p oxidium-security -p pumpkin-config` -> **40/40 PASS** (`oxidium-security` 5/5 + `pumpkin-config` 35/35).
   - `cargo check -p pumpkin` -> **PASS** (0 errors).
   - `cargo test -p pumpkin-core --lib plugin::tests -- --test-threads=4` -> **30/30 PASS** (including `native_plugin_loader_reports_unsigned_and_native_tier` and `native_plugin_is_blocked_before_dlopen_by_default_policy`).
   - *Not yet implemented/verified:* OS-level worker process spawning (Linux namespaces/seccomp/Landlock, Windows Job Objects) for `NativeIsolated` — bounded IPC framing & resource budget contract are ready for a dedicated future stage.

---

## Stage 05 — Server Metrics, Safe Public Branding & Security Defaults Log

### Completed Actions
1. Created `crates/oxidium-metrics` (`GPL-3.0-only`, `serde`-only dependency):
   - Lock-free `ServerMetrics` with 200-tick `AtomicU64` rolling ring buffer (`TICK_WINDOW_LEN = 200`, zero locks / zero heap allocations on hot path).
   - Tracks `total_ticks`, `slow_ticks_over_50ms`, `anticheat_violations`, `anticheat_rejections`, `anticheat_kicks`, `native_plugins_blocked`.
   - Off-hot-path `MetricsSnapshot` (`mspt_mean/p50/p95/p99/max`, `effective_tps`) and Prometheus 0.0.4 text exporter (`render_prometheus`).
2. Wired `oxidium-metrics` into `crates/pumpkin-core`:
   - `Server.metrics` recorded on every `Server::update_tick_times`, AntiCheat movement/combat/block hooks (`client_move.rs`, `attack.rs`, `interact.rs`, `use_item_on.rs`), and native plugin security blocks (`plugin/mod.rs`).
3. Applied safe public branding & secure privacy defaults (preserving internal `pumpkin-*` crate names and upstream attribution):
   - `crates/pumpkin/src/dedicated_server.rs`: Oxidium startup banner (`derived from Pumpkin`), security defaults notice, removed upstream Pumpkin Discord/donate/issue redirects.
   - `crates/pumpkin-core/src/server/connection_cache.rs`: `CachedBranding::BRAND = "Oxidium"`, default MOTD `"An Oxidium Minecraft server (derived from Pumpkin)"`.
   - `crates/pumpkin-config/src/networking/java.rs`: default MOTD updated to match.
   - `crates/pumpkin-config/src/telemetry.rs` & `update_checker.rs`: disabled upstream Pumpkin telemetry (`enabled = false`, `endpoint = ""`) and upstream GitHub update checker (`enabled = false`) by default; updated unit and integration tests (`crates/pumpkin-config/tests/load.rs`).
   - Added [SECURITY.md](SECURITY.md) at repository root.
4. Verification results:
   - `cargo clippy --no-deps -p oxidium-metrics -p oxidium-security -p oxidium-anticheat -p pumpkin-config --all-targets` -> **PASS** (0 warnings).
   - `cargo test -p oxidium-metrics -p oxidium-security -p oxidium-anticheat -p pumpkin-config -p pumpkin` -> **55/55 PASS** (`oxidium-metrics` 4/4, `oxidium-security` 5/5, `oxidium-anticheat` 6/6, `pumpkin-config` 35/35, `pumpkin` 5/5).
   - `cargo build -p pumpkin` -> **PASS** (`BUILD_EXIT=0`).
   - Live boot & clean `stop` test (`target/debug/pumpkin.exe` in fresh temp dir) -> **PASS** (`BOOT_EXIT=0`, startup `390ms`, Oxidium banner & security notice logged, 3 dimensions + 310 GameTests loaded, zero errors/panics, zero external telemetry heartbeats).
   - Final `pumpkin-headless-client-bot` suite on Stage 05 server code -> **8/8 PASS** (`BOT_RUN_EXIT=0`, `4627ms` debug).

---

## Stage 06 — Graphical Reports & Contributor Guide (.docx) Log

### Completed Actions
1. Created reproducible Python report & chart generator [docs/internal/generate_reports.py](docs/internal/generate_reports.py) reading raw JSON benchmark files from `docs/internal/bench_data/`.
2. Generated and visually verified 4 high-DPI (200 DPI) comparison charts in `docs/charts/`:
   - `01_mspt_bots_comparison.png` (12-bot & 32-bot live TCP MSPT + RAM/bot)
   - `02_entity_islands_and_tick_floor.png` (`idle_tick` + `partition(256e/64p)` + live `World::tick` 64/256/512 scaling)
   - `03_chunk_pipeline.png` (77-chunk Overworld throughput, shift phase, fetch latency & RSS)
   - `04_anticheat_hotpath.png` (`oxidium-anticheat` 200k-iter `ns/op` + 0% FP + 3/3 exploit rejections)
3. Generated formatted Contributor Guide Word document [docs/Oxidium_Contributor_Guide.docx](docs/Oxidium_Contributor_Guide.docx) embedding all 4 charts, 4-color architecture rules, dual-license crate matrix, Stage 00–05 verification summary, subsystem guidelines, build/test/upstream-sync commands, and an explicit list of unverified items.

---

## Stage 07 — Live Java 26.4.1 Playtest & Public GitHub Release Prep Log

### Completed Actions
1. **Live Human Minecraft Java `26.4.1` Client Playtest (`bench-fast`):**
   - Verified with a live Minecraft Java `26.4.1` client connecting to Oxidium: sustained `20.0 TPS` and `~7.18 ms MSPT` during fast chunk loading.
   - Verified clean AntiCheat behavior in both Creative and Survival modes without false-positive setbacks.
2. **Public Repository & Release Infrastructure (`https://github.com/OxidiumMC/Oxidium`):**
   - Replaced upstream `README.md` with Oxidium's engineering overview, 4-color architecture table, verified benchmarks with embedded charts, live playtest note, VPS Quick Start, documentation map, and Pumpkin attribution / dual-license boundary.
   - Added cross-platform GitHub Actions release pipeline (`.github/workflows/release.yml`) for Linux `x86_64` and Windows `x86_64` (`bench-fast`), `SHA256SUMS.txt`, and `Oxidium_Contributor_Guide.docx` publication.
   - Added VPS tester installer (`scripts/install.sh`, supporting prereleases and verifying SHA-256) and `systemd` service template (`scripts/oxidium.service`).







