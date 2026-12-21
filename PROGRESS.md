# PROGRESS.md — Oxidium Engineering Handover & Stage Log

- **Active Branch:** `oxidium`
- **Upstream Base Commit:** `f4680c146ab2be96207d37e06a88217cc84174ab` (tag: `upstream-base`, branch: `master`, remote: `upstream`)
- **Toolchain:** `rustc 1.100.1 (20ddd0171 2026-11-25)` (`stable-x86_64-pc-windows-gnu`), MinGW-w64 GCC `16.2.0`
- **Machine:** Windows x86_64, AMD Ryzen 5 5600 (6C/12T), 32 GiB RAM

---

## Stage Summary

| Stage | Title | Status | Commit SHA | Verification |
| :--- | :--- | :--- | :--- | :--- |
| **00** | Foundation & Audit | **DONE** | *(pending commit)* | `cargo check`, `cargo build -p pumpkin`, 2,361 upstream tests PASS, live boot test PASS (`1206ms`) |
| **01** | Baseline | **NEXT** | — | Reproducible benchmarks on unmodified upstream (`docs/internal/BASELINE.md`) |
| **02** | Native AntiCheat Skeleton (Green) | Pending | — | `crates/oxidium-anticheat` + pre-mutation hooks in `pumpkin-core` |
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
Proceed immediately to **Stage 01 — Baseline**: build reproducible benchmark runner (`tools/oxidium-bench`) + run existing `pumpkin-world` Criterion benches and headless multi-bot load tests on unmodified upstream code, capturing raw metrics in `docs/internal/BASELINE.md`.
