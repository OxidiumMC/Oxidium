# ARCHITECTURE.md — Oxidium AS-IS / TO-BE

## 1. Change-Layer Policy (Blueprint 05 / TO-BE)

Every subsystem in Oxidium is assigned to one of four explicit engineering layers:

| Layer | Color | Scope | Rule |
| :--- | :--- | :--- | :--- |
| **Preserve** | Blue | Vanilla Java/Bedrock clients, protocol codecs, auth, encryption, NBT, generated game data, core vanilla game logic (`blocks`, `items`, `AI`, `redstone`, `inventory`), upstream sync | Do not break or rewrite without upstream parity reason. |
| **Targeted Optimization** | Orange | `Chunk pipeline` (`GenerationSchedule`, DAG, lighting, I/O), `Tick / CPU scheduler`, `Entity Islands`, physics/collision validation | Change **only after baseline profiling**, with minimal measurable diffs and vanilla parity preserved. |
| **Build / Extend** | Green | `oxidium-anticheat` (Native AntiCheat), `oxidium-security` (Security Gateway & Plugin Policy), `oxidium-metrics` (runtime telemetry/histograms), `tools/oxidium-bench` (reproducible load harnesses) | Cleanly isolated crates integrated through narrow hooks; zero global locks on hot paths. |
| **R&D (Deferred)** | Purple | Regional multi-threaded world tick scheduler, physics substeps, `Oxidium Verified` (TPM/TEE remote attestation + optional client mod) | Out of scope until Entity Islands and core AntiCheat are proven and benchmarked. |

---

## 2. AS-IS Architecture (Upstream Pumpkin `f4680c146`)

### Runtime & Threading Topology

Verified directly against upstream source:

1. **Entry point (`crates/pumpkin/src/main.rs`, `dedicated_server.rs`)**
   - `#[tokio::main]` async runtime for networking (Java TCP, Bedrock NetherNet/WebRTC, Query, LAN broadcast, Management WS), disk I/O, and async plugin lifecycle/events.
   - Global Rayon pool (`Rayon-Worker-N`) initialized at startup.
2. **Server Thread Pools (`crates/pumpkin-core/src/server/mod.rs:364-379`)**
   - `Server-Ticker` dedicated OS thread (`crates/pumpkin-core/src/server/ticker.rs`): runs `Server::tick()` at 20 TPS (50 ms/tick) using monotonic nanosecond deadlines and vanilla-parity overload skipping.
   - `simulation_pool`: dedicated Rayon pool sized to `cpus` (`Simulation-N`) — `Server::tick()` enters via `simulation_pool.install(...)`.
   - `compute_pool`: dedicated Rayon pool sized to `(cpus / 2).clamp(2, 8)` (`Compute-N`) — used for RSA keygen, chunk packet serialization (`JavaClient::send_chunks`), compression/crypto offload.
3. **Chunk Pipeline (`crates/pumpkin-world/src/chunk_system/schedule.rs`)**
   - Dedicated `Schedule` thread per `Level`, maintaining a `BinaryHeap<TaskHeapNode>`, a `SlotMap`-backed `DAG`, `chunk_map`, `waiting_for_chunks`, and `public_chunk_map` (`DashMap<ChunkPos, SyncChunk, FxBuildHasher>`).
   - Dedicated per-level Rayon pool `ChunkGen-N` sized to `gen_threads = (cpus / 2).clamp(2, 16)` with `max_in_flight = gen_threads * 2`.
   - Async Tokio I/O read/write workers (`worker_logic.rs`) with `IOLock` coordination and batched disk writes.
4. **Entity Islands (`crates/pumpkin-core/src/world/entity_islands.rs`, `world/mod.rs:2650-2972`)**
   - Computes `EntityReach` (`Audited` vs `Conservative`) per tickable entity, resolves push/knockback growth, prunes contact block writes, and partitions entities into disjoint islands via spatial `Grid` + `DisjointSets`.
   - Thresholds: `MIN_PARALLEL_ENTITIES = 16`, `SERIAL_PROBE_INTERVAL = 20`, `PARALLEL_SHARE_DIVISOR = 4`, `MAX_PLANNING_WORK = 262_144`.
   - Automatic serial fallback when plugin listeners observe entity ticks (`plugins_observe_entity_ticks`), minecarts/peaceful despawns/vehicles require strict list order, a global-reach entity is present, or one dominant island covers >= 75% of entities.
5. **Networking & Player Input (`crates/pumpkin-core/src/net/java/mod.rs`, `entity/player.rs`, `client_move.rs`)**
   - Per-connection Tokio read loop enforces `PacketRateLimiter` (token bucket, default 500 pkt/s, burst 500) and pushes `RawPacket` into lock-free `player.inbound_packets: SegQueue<RawPacket>`.
   - During `World::tick`, players drain up to `MAX_PACKETS_PER_TICK = 64` in parallel (`players.par_iter()`).
   - Outbound packets use a per-client FIFO writer task (`net/java/outgoing.rs`) with `MAX_PENDING_BYTES = 64 MiB`, `suspendFlushing`/`resumeFlushing` per tick, and compression offloading.
   - **Critical architectural note:** Player movement (`apply_client_move`) is currently **client-authoritative** (validates finite floats, clamp bounds, movement lock, sleeping, and basic vanilla floating flag, but performs no speed/reach/physics validation before `entity.set_pos(pos)`).
6. **Plugin System (`crates/pumpkin-core/src/plugin/mod.rs`, `crates/pumpkin-wasm-host/src/lib.rs`)**
   - Three loaders: `WasmPluginLoader` (Wasmtime Component Model + WASI + Ed25519 signature checks + per-permission cache), `NativeWitPluginLoader` (in-process `cdylib` against WIT v0.2, `is_signed() -> false`), and legacy `NativePluginLoader` (in-process `libloading` Rust ABI, `PLUGIN_API_VERSION = 14`).

---

## 3. TO-BE Architecture (Oxidium)

```
Vanilla Java/Bedrock Clients [Blue]
        │
        ▼
Inherited Network (TCP/NetherNet, Auth, Codecs, Encryption) [Blue]
        │
        ▼
Security Gateway (oxidium-security: packet/session policy, rate & size bounds) [Green]
        │
        ▼
Native AntiCheat (oxidium-anticheat: pre-mutation Allow / Reject / Adjust) [Green]
        │
        ▼
OXIDIUM CORE (pumpkin-core: State Ownership, Tick Order, Lifecycle) [Orange/Blue]
   ├── Tick / CPU Scheduler & Entity Islands (measured optimizations) [Orange]
   ├── Chunk Pipeline (GenerationSchedule, FxHashMap, indexed wait wakeups) [Orange]
   ├── Vanilla Game Logic (Blocks, Items, AI, Redstone, Inventory, NBT) [Blue]
   └── Metrics & Benchmarks (oxidium-metrics, tools/oxidium-bench) [Green]
        │
        ▼
Plugin Security Gateway (oxidium-security + PluginManager) [Green]
   ├── WASM (Wasmtime, default isolated, capability-gated) [Blue/Green]
   ├── Native Isolated (separate process / OS sandbox + IPC) [Green, Stage 04]
   └── Native Trusted (in-process, DISABLED by default, SHA-256 hash allowlist) [Green]
```

## 4. Workspace & Crate Boundaries

- Inherited crates keep their `pumpkin-*` directory and package names (`28` upstream workspace members + `crates/pumpkin-plugin-wit`).
- New Oxidium crates live alongside them in `crates/` and `tools/`:
  - `crates/oxidium-anticheat` (`GPL-3.0-only`) — player action/movement/combat validation engine & violation tracker.
  - `crates/oxidium-metrics` (`GPL-3.0-only`) — lock-free / low-overhead MSPT percentiles (`p50/p95/p99`), TPS, chunk latency, and AntiCheat telemetry.
  - `crates/oxidium-security` (`GPL-3.0-only`) — plugin trust policy (WASM default, SHA-256 hash-pinned Native Trusted opt-in, permission guardrails) and security gateway primitives.
  - `tools/oxidium-bench` (`GPL-3.0-only`) — reproducible benchmark runner (headless bot load, entity islands stress, chunk pipeline stress, JSON/CSV raw output).
