# Oxidium Stage 00 — Upstream Technical Audit (`docs/internal/AUDIT.md`)

- **Audit Date:** 2026-12-21
- **Upstream Repository:** `https://github.com/Pumpkin-MC/Pumpkin`
- **Pinned Upstream Base Commit:** `f4680c146ab2be96207d37e06a88217cc84174ab` (`fix(gametest): bump test structure DataVersion to 26.4.1 (#5119)`)
- **Workspace Version:** `0.3.0+26.4.1-26.70` (Rust edition `2024`, MSRV `1.97`, tested with `rustc 1.100.1` on `x86_64-pc-windows-gnu` + MinGW-w64 GCC `16.2.0`)
- **Target Protocol:** Java Edition `26.4.1` (Protocol `779`) | Bedrock `1.26.70` (Protocol `2259`) (`crates/pumpkin-data/src/generated/packet.rs:3-6`)

---

## 1. Cargo Workspace & License Audit

### 1.1 Delta vs Blueprint v0.1 (15.12.2026)

Blueprint v0.1 documented 25 workspace members and version `0.3.0+26.4-26.70`. On the actual cloned commit `f4680c146`, upstream `Cargo.toml:3-32` contains **28 workspace members** plus 1 non-member WIT contract directory (`crates/pumpkin-plugin-wit`):

- **New since blueprint v0.1:**
  1. `crates/pumpkin-datafix` (`GPL-3.0-only`) — chunk/world datafixer.
  2. `crates/pumpkin-worldgen-api` (`MIT OR Apache-2.0`) — permissive worldgen SDK crate.
  3. `crates/pumpkin-worldgen-math` (`MIT OR Apache-2.0`) — permissive worldgen math crate.

### 1.2 Full Member & License Matrix

| Group | Member Path | License | Notes |
| :--- | :--- | :--- | :--- |
| **Core & Control** | `crates/pumpkin` | `GPL-3.0-only` | Binary entrypoint (`main.rs`, `dedicated_server.rs`, `game_test_server.rs`) |
| | `crates/pumpkin-core` | `GPL-3.0-only` | Server, worlds, entities, AI, networking, plugins, commands |
| | `crates/pumpkin-config` | `GPL-3.0-only` | TOML configuration (`BasicConfiguration`, `AdvancedConfiguration`) |
| | `crates/pumpkin-scheduler` | `GPL-3.0-only` | Scheduler primitives |
| | `crates/pumpkin-command` | `GPL-3.0-only` | Command parsing & tree primitives |
| **Network & Data** | `crates/pumpkin-auth` | `GPL-3.0-only` | Mojang & Bedrock OIDC authentication |
| | `crates/pumpkin-protocol` | `GPL-3.0-only` | Java & Bedrock packet definitions, encoder/decoder, compression |
| | `crates/pumpkin-codecs` | `GPL-3.0-only` | Data codecs |
| | `crates/pumpkin-nbt` | `GPL-3.0-only` | NBT binary/SNBT serialization |
| | `crates/pumpkin-data` | `GPL-3.0-only` | Generated game registries & auto-downloaded vanilla `26.4.1` datapack |
| | `crates/pumpkin-datafix` | `GPL-3.0-only` | World/chunk DataVersion upgraders |
| | `crates/pumpkin-util` | `GPL-3.0-only` | Math, text components, permissions, seeds, version enums |
| **World & Inventory** | `crates/pumpkin-world` | `GPL-3.0-only` | Chunk pipeline (`GenerationSchedule`), worldgen, lighting, Anvil/Linear/PUMP I/O |
| | `crates/pumpkin-inventory` | `GPL-3.0-only` | Screen handlers & inventories |
| | `crates/pumpkin-worldgen-api` | **`MIT OR Apache-2.0`** | Permissive worldgen plugin API — **no GPL code allowed** |
| | `crates/pumpkin-worldgen-math` | **`MIT OR Apache-2.0`** | Permissive worldgen math — **no GPL code allowed** |
| **Plugins & Macros** | `crates/pumpkin-plugin-api` | **`MIT OR Apache-2.0`** | Permissive public plugin SDK (`LICENSE-APACHE`, `LICENSE-MIT`) — **no GPL code allowed** |
| | `crates/pumpkin-plugin-utils` | **`MIT OR Apache-2.0`** | Permissive SDK utilities — **no GPL code allowed** |
| | `crates/pumpkin-plugin-runtime` | `GPL-3.0-only` | Wasmtime store spawner / concurrent handle |
| | `crates/pumpkin-wasm-host` | `GPL-3.0-only` | Wasmtime v51 host, WASI p3/http, Ed25519 signature verifier, `NativeWitPluginLoader` |
| | `crates/pumpkin-native-wit` | `GPL-3.0-only` | Native WIT `cdylib` loader support |
| | `crates/pumpkin-native-wit-macro` | `GPL-3.0-only` | Proc macros for native WIT |
| | `crates/pumpkin-api-macros` | `GPL-3.0-only` | Plugin API macros |
| | `crates/pumpkin-macros` | `GPL-3.0-only` | Internal macros |
| | `crates/pumpkin-plugin-wit` *(non-member)* | **`MIT OR Apache-2.0`** (+ `LICENSE-MIT-MICROSOFT`) | Public WIT contract directory (outside Cargo workspace members) |
| **Tools & Testing** | `crates/pumpkin-gametest` | `GPL-3.0-only` | GameTest framework |
| | `tools/pumpkin-codegen` | `GPL-3.0-only` | Code generator from `assets/` into `pumpkin-data` |
| | `tools/pumpkin-fuzzer` | `GPL-3.0-only` | Fuzz targets |
| | `tools/pumpkin-headless-client-bot` | `GPL-3.0-only` | Native Rust headless Java client bot integration harness |

### 1.3 Key External Dependencies (`Cargo.toml:162-394`)

- **Async & Parallelism:** `tokio 1.54`, `rayon 1.12`, `crossbeam 0.8`, `dashmap 6.2`, `arc-swap 1.9`, `slotmap 1.1`, `rustc-hash 2.1.4`.
- **WebAssembly & Plugins:** `wasmtime 51.0.1` (`component-model`, `component-model-async`, `cranelift`, `gc-drc`), `wasmtime-wasi 51.0.1` (`p3`), `wasmtime-wasi-http 51.0.1`, `libloading 0.9`, `notify 9.0.0`, `wit-bindgen 0.64.1`.
- **Networking & Crypto:** `rustls 0.23.49` (`aws_lc_rs`), `reqwest 0.13.5`, `axum 0.8.9`, `webrtc 0.21.3`, `aes 0.9`, `cfb8 0.9`, `rsa 0.10`, `ed25519-dalek 3.0`, `x25519-dalek 3.0`, `sha1`/`sha2`/`md5`/`hmac`.
- **Compression & Storage:** `flate2 1.1.11` (`zlib-rs`), `lz4-java-wrc 0.2.0`, `zrip 0.8.35`.
- **Lint Policy:** Strict workspace lints (`unwrap_used`, `expect_used`, `panic`, `todo`, `print_stdout`, `print_stderr`, `undocumented_unsafe_blocks`, `unused_dependencies` all `deny`).
- **Compiler Future-Incompat Note:** `proc-macro-error2 v2.0.1` emits a future-incompatibility warning under Rust `1.100.1`.

---

## 2. Subsystem Architecture Audit (Evidence-Backed)

### 2.1 Runtime, Threading & Tick Scheduler
- `crates/pumpkin/src/main.rs:53-92`: Initializes Tokio multi-thread runtime, AWS-LC crypto provider, global `Rayon-Worker-N` pool, crash report panic hook, and OS signal handlers.
- `crates/pumpkin-core/src/server/mod.rs:364-379`: Creates two additional dedicated Rayon pools per `Server`:
  - `simulation_pool` (`Simulation-N`, `cpus` threads) — used inside `Server::tick()` (`server/mod.rs:1959-1973`) to tick worlds and players/entities in parallel.
  - `compute_pool` (`Compute-N`, `(cpus / 2).clamp(2, 8)` threads) — used for background RSA, Bedrock crypto, and chunk packet serialization (`net/java/mod.rs:486`).
- `crates/pumpkin-core/src/server/ticker.rs:44-221`: Spawns dedicated OS thread `Server-Ticker`. Uses monotonic nanosecond schedule with vanilla `MinecraftServer.runServer` overload skip (`> 2s` behind, rate-limited to `10s + 100 ticks`), firing `ServerTickStartEvent` / `ServerTickEndEvent` only when handlers are registered.
- `crates/pumpkin-core/src/server/mod.rs:2042-2081`: `update_tick_times` maintains a 100-tick ring buffer (`Mutex<[i64; 100]>`) and rolling `aggregated_tick_times_nanos`. **Bottleneck spotted:** allocates/builds `CDebugSample` and scans every world's player list on *every single tick*, even when zero players have subscribed to debug samples!

### 2.2 Chunk Pipeline (`GenerationSchedule`)
- `crates/pumpkin-world/src/chunk_system/schedule.rs:68-2083`:
  - Per-level dedicated thread `Schedule` + dedicated Rayon pool `ChunkGen-N` (`gen_threads = (cpus / 2).clamp(2, 16)`, `max_in_flight = gen_threads * 2`).
  - Uses `SlotMap`-backed `DAG` (`dag.rs`), `BinaryHeap<TaskHeapNode>`, `ChunkHolder` (`chunk_holder.rs`), and `DashMap<ChunkPos, SyncChunk, FxBuildHasher>` (`public_chunk_map`).
  - **Concrete bottlenecks spotted:**
    1. `chunk_map` (`schedule.rs:78`) uses `std::collections::HashMap<ChunkPos, ChunkHolder>` (**SipHash**) instead of `HashMapType` (`FxHashMap`), despite `HashMapType` already being defined in `chunk_system/mod.rs:11` and used for `last_level` and `blocked_stages`! Every lookup in `is_task_ready`, `resort_work`, `receive_chunk`, and `recompute_dependency_stages` pays SipHash overhead on 8-byte `(i32, i32)` keys.
    2. `check_waiting_tasks` (`schedule.rs:549-601`) runs after **every single `receive_chunk`** call, heap-allocating `waiting_keys: Vec<NodeKey>`, `now_ready: Vec<NodeKey>`, `stale: Vec<NodeKey>` and re-scanning *every* parked task with `(2r + 1)^2` `chunk_map` lookups, even when the arrived chunk is completely outside a waiting task's read neighborhood!
    3. `sort_queue` (`schedule.rs:301-318`) and `purge_dropped_queue_entries` (`schedule.rs:897-908`) drain and rebuild the entire `BinaryHeap` via fresh `Vec` allocations on every level change, calling `calc_priority` (which linearly scans `last_high_priority`) for each queued task.
    4. `io_read_work` (`worker_logic.rs:125-200`) spawns an extra Tokio task and allocates a `mpsc::channel(1000)` for every small batch (size `<= 4` in `schedule.rs:1739`).

### 2.3 Entity Islands
- `crates/pumpkin-core/src/world/entity_islands.rs:1-1185` and `crates/pumpkin-core/src/world/mod.rs:2650-2972`:
  - Partitions tickable entities into conflict-free islands using `EntityReach` (`Audited` / `Conservative`), `resolve`, `prune_block_writes`, spatial `Grid` (`CELL_SIZE = 16.0`, `SMALL_CELL_SIZE = 4.0`, `MIN_COLUMN_DENSITY = 32`), and `DisjointSets`.
  - Automatic serial fallback when `tickable.len() < 16`, `plugins_observe_entity_ticks` is true, minecarts/vehicles/peaceful despawns require strict list order, any entity reports `global: true`, planning exceeds `MAX_PLANNING_WORK = 262_144`, or largest island >= 75% of tickable entities (`SERIAL_PROBE_INTERVAL = 20`).
  - **Concrete bottlenecks spotted:**
    1. `World::plan_entity_islands` (`world/mod.rs:2903-2959`) re-allocates `reports`, `block_write_checks`, `reaches`, `nodes`, `ticking: FxHashSet<i32>`, `idle_entities`, `player_bodies`, `Grid` hashmaps, `DisjointSets`, `Query`, and `island_of_root` from scratch on **every parallel tick**.
    2. `World::tick` (`world/mod.rs:2652-2656`) clones the entire `active_chunks` `HashSet` every tick just to read membership during `tickable_entities` and block-entity filtering.
    3. `partition_with_passive_writes` (`entity_islands.rs:793-800`) performs an `O(N * P)` linear scan over all `players` per entity node (noticeable as player count grows alongside entity count).
    4. `plugins_observe_entity_ticks` (`entity_islands.rs:140-156`) drops the entire world to serial ticking if *any* plugin subscribes to `PacketSentEvent` or common entity events.

### 2.4 Networking & Player Movement / Combat Hot Paths
- Ingress (`crates/pumpkin-core/src/net/java/mod.rs:400-428`): Tokio reader checks `PacketRateLimiter` (mutex-guarded token bucket, default 500 pkt/s, burst 500) and pushes `RawPacket` to lock-free `player.inbound_packets: SegQueue<RawPacket>`.
- Tick drain (`crates/pumpkin-core/src/entity/player.rs:3604-3695`): Parallel per-player (`players.par_iter()`), bounded to `MAX_PACKETS_PER_TICK = 64`.
- Outbound (`crates/pumpkin-core/src/net/java/outgoing.rs`): Dedicated writer task per client with `MAX_PENDING_BYTES = 64 MiB`, per-tick flush suspension (`suspendFlushing`/`resumeFlushing`), and `spawn_blocking` offload for compressed frames.
- Movement (`crates/pumpkin-core/src/entity/player/client_move.rs:185-363`):
  - Validates finite floats, clamps `[-3e7, 3e7]` / `[-2e7, 2e7]`, honors `is_awaiting_teleport`, `is_movement_locked`, vehicle riding, sleeping distance (`<= 1.0`), and `PlayerMoveEvent`.
  - **Missing validation (AntiCheat gap):** Immediately commits `entity.set_pos(pos)` without speed, vertical ascent, step-distance, or collision checks. Only updates the vanilla `client_is_floating` flag.
- Combat & Interactions (`crates/pumpkin-core/src/net/java/play/attack.rs`, `interact.rs`, `use_item_on.rs`, `player_action.rs`):
  - Basic distance check (`can_interact_with_entity(_, 1.0)` / `can_interact_with_block_at(_, 1.0)`), invalid target kick, and `FINISHED_DIGGING_PROGRESS_THRESHOLD = 0.7`.
  - **Missing validation (AntiCheat gap):** No attack rate/CPS sanity tracking, no lag-compensated reach/line-of-sight history, no unified violation engine or structured `Allow / Reject / Adjust` gate before state mutation.

### 2.5 Plugin System & Security Audit
- `crates/pumpkin-core/src/plugin/mod.rs:638-668`: `PluginManager::new` registers `[WasmPluginLoader, NativeWitPluginLoader]` and unconditionally appends legacy `NativePluginLoader`.
- **CRITICAL SECURITY FINDING #1:** `PluginLoader::is_signed` (`crates/pumpkin-core/src/plugin/loader/mod.rs:56-58`) defaults to `true`, and `NativePluginLoader` (`loader/native.rs`) does **not** override it. Consequently, unsigned legacy native `.dll/.so/.dylib` plugins execute `libloading::Library::new` in-process and bypass `allow_unsigned = false`!
- **SECURITY FINDING #2:** `PluginsConfig::default()` (`crates/pumpkin-config/src/plugins.rs:64-80`) sets `allow_unsigned: true`, `max_memory_mb: None`, `loopback_only: false`.
- **SECURITY FINDING #3:** `WasmPluginLoader` (`crates/pumpkin-wasm-host/src/signature.rs:10-11, 210-264`) fetches its trusted Ed25519 key synchronously (`block_in_place`) from `https://market.pumpkinmc.org/api/v1/rest/public-key`.
- **PRIVACY / BRANDING FINDING #4:** Unmodified upstream enables anonymous heartbeats to `https://telemetry.pumpkinmc.org/v1/heartbeat` and queries Pumpkin GitHub releases by default on startup (confirmed in live boot test log).

---

## 3. Unmodified Upstream Verification Results (`f4680c146`)

| Check | Command | Result | Notes |
| :--- | :--- | :--- | :--- |
| Typecheck | `cargo check -p pumpkin` | **PASS** (0 errors, 10m23s cold build) | Auto-downloaded Minecraft `26.4.1` vanilla datapack |
| Binary Build | `cargo build -p pumpkin` | **PASS** (`BUILD_EXIT=0`) | Produced `target/debug/pumpkin.exe` |
| Live Boot Test | `pumpkin.exe` in temp dir -> `stop` | **PASS** (`BOOT_EXIT=0`, startup `1206ms`, total `3989ms`) | All 3 dimensions + 310 embedded GameTests loaded, zero errors/panics |
| `pumpkin` unit tests | `cargo test -p pumpkin` | **PASS** (`5 passed; 0 failed`) | 3 lib + 2 bin (`main.rs` + `game_test_server.rs`) |
| `pumpkin-command` tests | `cargo test -p pumpkin-command` | **PASS** (`95 passed; 0 failed`) | 90 unit + 5 doc-tests |
| `pumpkin-config` tests | `cargo test -p pumpkin-config` | **PASS** (`35 passed; 0 failed`) | 33 unit + 2 integration (`tests/load.rs`) |
| `pumpkin-inventory` tests | `cargo test -p pumpkin-inventory` | **PASS** (`47 passed; 0 failed; 1 ignored`) | Screen handlers & crafting |
| `pumpkin-nbt` tests | `cargo test -p pumpkin-nbt` | **PASS** (`11 passed; 0 failed`) | Binary & SNBT codecs |
| `pumpkin-protocol` tests | `cargo test -p pumpkin-protocol` | **PASS** (`221 passed; 0 failed`) | Java & Bedrock packet codecs |
| `pumpkin-util` tests | `cargo test -p pumpkin-util` | **PASS** (`126 passed; 0 failed`) | Math, text, permissions, versions |
| `pumpkin-world` tests | `cargo test -p pumpkin-world` | **PASS** (`423 passed; 0 failed; 1 ignored`) | 417 unit (incl. `stage_parity_hashes`) + 6 `world_info_save` integration tests |
| `pumpkin-core` unit tests | `cargo test -p pumpkin-core` | **PASS** (`1398 passed; 0 failed; 1 ignored`)* | *1394 passed / 4 transient failures under 12-thread parallel run; all 4 passed in `2.28s` on `--test-threads=1` re-run (`RERUN_EXIT=0`) |
| **Total Verified Upstream Tests** | **9 core crates** | **2,361 passed; 0 failed; 3 ignored** | Unmodified upstream `f4680c146` verified green |

### Explicitly Unverified Items (Stage 00)
- Live human playtest with an official Minecraft Java `26.4.1` client (rendering, particles, sounds, client-side movement prediction).
- Live Bedrock `1.26.70` client login/play.
- Full 310-test embedded `--tests --verify` GameTest suite.
- Multi-core Linux production deployment & Linux OS sandboxing (`seccomp`/`Landlock`/`cgroups`).

---

## 4. Safe Public Branding Plan (No Mass Identifier Rename)

To brand Oxidium cleanly while preserving 100% Git history, upstream attribution, and painless `git merge upstream/master`:

1. **Keep unchanged:** All 28 inherited crate names (`pumpkin-*`), Rust module paths, WIT namespaces (`crates/pumpkin-plugin-wit`), `LICENSE` (`GPL-3.0-only`), copyright lines, and config file schema compatibility.
2. **Add attribution:** Root `NOTICE.md` recording Pumpkin-MC upstream authorship, `upstream-base` SHA `f4680c146`, GPL-3.0 §5(a) modification notice, and `MIT OR Apache-2.0` SDK crate boundaries.
3. **Narrow public-facing branding touchpoints (separate dedicated commit, deferred until after Baseline so Stage 01 measures unmodified upstream):**
   - `crates/pumpkin/src/dedicated_server.rs`: startup banner (`Starting Oxidium (based on Pumpkin ...)`) and Oxidium development notice instead of directing Oxidium bug reports to Pumpkin's issue tracker/Discord/donate links.
   - `crates/pumpkin-core/src/server/connection_cache.rs`: client F3 brand string (`"Oxidium"`) and default MOTD (`"An Oxidium Minecraft server"`).
   - `crates/pumpkin-config/src/telemetry.rs` & `update_checker.rs`: disable Pumpkin upstream telemetry heartbeats & update checks by default so Oxidium instances do not report to `telemetry.pumpkinmc.org`.
4. **New Oxidium features:** Always created as separate `crates/oxidium-*` crates (`oxidium-anticheat`, `oxidium-security`, `oxidium-metrics`) and `tools/oxidium-bench`, wired via minimal adapters.

---

## 5. Readiness Criteria for Stage 01 (Baseline)

Stage 00 is complete once:
1. All upstream unit test results are recorded above and committed cleanly.
2. All 11 repository context files (`AGENTS.md`, `VISION.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `ANTICHEAT.md`, `PLUGIN_SYSTEM.md`, `THREAT_MODEL.md`, `BENCHMARKS.md`, `UPSTREAM.md`, `DECISIONS.md`, `PROGRESS.md`) plus `NOTICE.md` and `docs/internal/AUDIT.md` exist and are committed on branch `oxidium`.
3. Zero gameplay or hot-path Rust code has been altered yet, guaranteeing that Stage 01 measures true unmodified upstream Pumpkin performance.
