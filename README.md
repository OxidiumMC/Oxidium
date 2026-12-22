<div align="center">

# Oxidium

**Forged in Rust. Engineered for performance.**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition%20%281.97%2B%29-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Minecraft Java](https://img.shields.io/badge/Minecraft%20Java-26.4.1%20%28Protocol%20779%29-22c55e)](https://minecraft.wiki/w/Protocol_version)
[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-blue.svg)](LICENSE)
[![SDK License: MIT OR Apache-2.0](https://img.shields.io/badge/SDK-MIT%20OR%20Apache--2.0-teal.svg)](NOTICE.md)
[![Based on Pumpkin](https://img.shields.io/badge/Based%20on-Pumpkin%20f4680c146-f59e0b)](https://github.com/Pumpkin-MC/Pumpkin)
[![Release](https://github.com/OxidiumMC/Oxidium/actions/workflows/release.yml/badge.svg)](https://github.com/OxidiumMC/Oxidium/actions/workflows/release.yml)

*An independent, security-hardened, high-performance Minecraft server written in Rust, derived from [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) with preserved Git history and clean upstream synchronization.*

[Quick Start](#quick-start) • [Architecture](#four-color-architecture) • [Benchmarks](#verified-benchmarks) • [Documentation](#documentation-map) • [Licensing](#attribution--licensing)

</div>

---

## Engineering Pillars

1. **Vanilla Java `26.4.1` Compatibility First:**
   Preserves vanilla Java Edition (`Protocol 779`) networking, codecs, authentication, encryption, NBT, generated game data, and vanilla gameplay mechanics. Validated against upstream unit tests, `8/8` automated TCP bot integration tests, and live Java `26.4.1` client gameplay.
2. **Evidence-Driven Performance:**
   Built on asynchronous `Tokio` networking, a dedicated `Server-Ticker` loop, Rayon simulation & compute pools, and `Entity Islands` parallel entity ticking. Every hot-path optimization is gated by reproducible before/after benchmarks (`tools/oxidium-bench`) against unmodified upstream Pumpkin.
3. **Core-Integrated Native AntiCheat (`crates/oxidium-anticheat`):**
   Validates player actions synchronously *before* mutating authoritative server state via `CheckVerdict::{Allow, Adjust, Reject}` across packet burst, movement kinematics, combat reach/rate, and block interaction reach/rate — running in **`0.7–18.0 ns/op`** with **zero global locks**, **zero per-packet heap allocations**, and **0 false positives** across 200,000 vanilla sprint-jump trace iterations.
4. **Security & Observability by Default (`crates/oxidium-security` & `crates/oxidium-metrics`):**
   Sandboxed WebAssembly (WASM/WASI) is the default plugin runtime with a `256 MiB` default per-plugin memory cap. In-process native shared libraries (`.dll` / `.so` / `.dylib`) are **denied by default** (`native_trusted_enabled = false`) and require explicit opt-in plus constant-time SHA-256 allowlist verification *before* `dlopen`/`LoadLibrary`. Upstream telemetry and update-checker requests are disabled by default. Lock-free `oxidium-metrics` tracks rolling 200-tick MSPT percentiles (`p50/p95/p99`), TPS, slow ticks, and security counters with Prometheus 0.0.4 export.

---

## Four-Color Architecture

Oxidium governs all changes through an explicit four-color subsystem policy (see [ARCHITECTURE.md](ARCHITECTURE.md)) to keep vanilla compatibility intact and upstream merges low-conflict:

| Layer | Subsystems | Policy |
| :--- | :--- | :--- |
| **Blue (Preserve)** | Vanilla clients, Java/Bedrock protocol codecs, auth, encryption, NBT, generated game data, core gameplay logic | Never break vanilla Java client compatibility; no mass `Pumpkin -> Oxidium` identifier renaming. |
| **Orange (Targeted Optimization)** | `Chunk pipeline` (`GenerationSchedule`), `Entity Islands` (`entity_islands.rs`), tick loop (`world/mod.rs`, `server/mod.rs`) | Optimize **only** after baseline measurements; preserve vanilla parity and prove measurable before/after deltas. |
| **Green (Build / Extend)** | `crates/oxidium-anticheat`, `crates/oxidium-security`, `crates/oxidium-metrics`, `tools/oxidium-bench` | Isolate Oxidium subsystems in dedicated `crates/oxidium-*` crates with thin adapters in `pumpkin-*`. |
| **Purple (R&D — Deferred)** | Regional multi-threaded tick scheduler, physics substeps, `Oxidium Verified` attestation | Explicitly deferred until `Entity Islands` scaling ceilings are reached. |

---

## Verified Benchmarks

All numbers below are reproducible from raw JSON outputs in [docs/internal/bench_data/](docs/internal/bench_data/) (see full methodology in [BENCHMARKS.md](BENCHMARKS.md) and [docs/internal/BASELINE.md](docs/internal/BASELINE.md)).

- **Test Bench:** AMD Ryzen 5 5600 (6C/12T), 32 GiB RAM, Windows x86_64, `rustc 1.100.1` (`stable-x86_64-pc-windows-gnu`), profile `bench-fast` (`opt-level = 3`, `lto = "thin"`), Minecraft Java `26.4.1` (`Protocol 779`), deterministic `Seed(42)`.
- **Baseline:** Unmodified upstream Pumpkin (`f4680c146`) on the exact same machine and build profile.

| Metric | Upstream Pumpkin Baseline (`f4680c146`) | Oxidium (Stage 03 + AntiCheat ON) | Delta vs Baseline |
| :--- | :---: | :---: | :---: |
| `idle_tick` p50 (µs) | `43.4` | **`34.7`** | **-20.0%** |
| `EntityIslands partition(256e/64p)` p50 / p95 / p99 (µs) | `67.7 / 85.4 / 131.1` | **`59.7 / 73.2 / 97.9`** | **-11.8% / -14.3% / -25.3%** |
| `bot-load (12 bots)` MSPT p50 / p95 (ms) | `1.107 / 1.867` | **`1.160 / 2.139`** | **-10.4% p50** vs Stage 02 |
| `bot-load (32 bots)` MSPT mean / p50 (ms) | `3.855 / 3.774` | **`3.567 / 3.375`** | **-7.5% mean / -10.6% p50** (with AntiCheat ON) |
| `bot-load (32 bots)` RSS / RAM per bot | `199.0 MB / 4.03 MB` | **`194.2 MB / 3.86 MB`** | **-2.4% RSS / -4.2% RAM/bot** |
| `bot-load (12 & 32 bots)` TPS / ticks `>50 ms` | `20.00 / 0.0%` | **`20.00 / 0.0%`** | **20.00 TPS sustained** |
| `chunk-pipeline` (77 chunks) Shift throughput | `113.03 chunks/s` | **`113.86` (peak `127.67`) chunks/s** | **+0.7% to +12.9%** (total time >95% terrain-worker bound) |
| `oxidium-anticheat` hot-path (`200k` iters) | — | **`18.0 / 8.5 / 7.6 / 0.7 ns/op`** | **0 allocs, 0/200k FP, 3/3 exploits blocked** |

> **Live Client Playtest (`Minecraft Java 26.4.1`, `bench-fast`):** Verified with a live Minecraft Java `26.4.1` client — sustained **`20.0 TPS`** and **`~7.18 ms MSPT`** during rapid chunk loading, with clean, false-positive-free AntiCheat operation in both Creative and Survival modes.

### Visual Benchmark Results

![Live Multi-Bot MSPT Comparison](docs/charts/01_mspt_bots_comparison.png)

![EntityIslands & Tick Floor Optimizations](docs/charts/02_entity_islands_and_tick_floor.png)

![Chunk Pipeline Throughput & Latency](docs/charts/03_chunk_pipeline.png)

![Native AntiCheat Hot-Path Overhead](docs/charts/04_anticheat_hotpath.png)

---

## Quick Start

### Linux VPS (One-Command Prebuilt Installer)

Downloads the latest Linux x86_64 release binary from [GitHub Releases](https://github.com/OxidiumMC/Oxidium/releases), verifies `SHA256SUMS.txt`, and installs into `~/oxidium-server` (override with `OXIDIUM_DIR`):

```bash
curl -fsSL https://raw.githubusercontent.com/OxidiumMC/Oxidium/oxidium/scripts/install.sh | bash
```

Then start the server (Java port `25565/tcp`):

```bash
cd ~/oxidium-server && ./oxidium
```

For persistent VPS deployments with automatic restart, see the sample `systemd` unit in [scripts/oxidium.service](scripts/oxidium.service).

### Windows (Prebuilt Binary)

1. Download `oxidium-windows-x86_64.exe` and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/OxidiumMC/Oxidium/releases).
2. Verify the hash in PowerShell (`Get-FileHash oxidium-windows-x86_64.exe -Algorithm SHA256`).
3. Run `.\oxidium-windows-x86_64.exe` in a dedicated server directory.

### Build from Source (Linux & Windows)

Requires Rust `1.97+` (2024 edition). On Linux, ensure `build-essential`, `cmake`, and `pkg-config` are installed; on Windows, use either MSVC Build Tools or the `x86_64-pc-windows-gnu` toolchain with MinGW-w64 GCC.

```bash
git clone -b oxidium https://github.com/OxidiumMC/Oxidium.git
cd Oxidium

# Fast optimized build (used for benchmarks & dev releases: -O3 + thin LTO)
cargo build --profile bench-fast -p pumpkin

# Full production release build (fat LTO, single codegen unit)
cargo build --release -p pumpkin
```

The resulting binary is located at `target/bench-fast/pumpkin` (or `target/release/pumpkin`, with `.exe` on Windows).

---

## Documentation Map

- **Core Specs & Architecture:** [VISION.md](VISION.md) • [ARCHITECTURE.md](ARCHITECTURE.md) • [ANTICHEAT.md](ANTICHEAT.md) • [PLUGIN_SYSTEM.md](PLUGIN_SYSTEM.md) • [THREAT_MODEL.md](THREAT_MODEL.md)
- **Engineering Logs & Governance:** [ROADMAP.md](ROADMAP.md) • [PROGRESS.md](PROGRESS.md) • [BENCHMARKS.md](BENCHMARKS.md) • [DECISIONS.md](DECISIONS.md) • [UPSTREAM.md](UPSTREAM.md) • [AGENTS.md](AGENTS.md)
- **Security & Legal:** [SECURITY.md](SECURITY.md) • [NOTICE.md](NOTICE.md) • [LICENSE](LICENSE)
- **Contributor Handbook (Word `.docx` with embedded charts):** [docs/Oxidium_Contributor_Guide.docx](docs/Oxidium_Contributor_Guide.docx)

---

## Attribution & Licensing

Oxidium is an independent derivative of **[Pumpkin](https://github.com/Pumpkin-MC/Pumpkin)** (pinned upstream base: `f4680c146ab2be96207d37e06a88217cc84174ab`, branch `master` / tag `upstream-base`). Full upstream Git history, copyright headers, and contributor attribution are preserved (see [NOTICE.md](NOTICE.md)).

Oxidium enforces a strict dual-license boundary:
- **Server Core, World, Networking, AntiCheat, Security, Metrics & Benchmarks (`GPL-3.0-only`):** `crates/pumpkin`, `crates/pumpkin-core`, `crates/pumpkin-world`, `crates/pumpkin-protocol`, `crates/pumpkin-config`, `crates/pumpkin-wasm-host`, `crates/oxidium-anticheat`, `crates/oxidium-security`, `crates/oxidium-metrics`, `tools/oxidium-bench`, and sibling server crates.
- **Public Plugin SDK, WIT & Worldgen APIs (`MIT OR Apache-2.0`):** `crates/pumpkin-plugin-api`, `crates/pumpkin-plugin-utils`, `crates/pumpkin-plugin-wit`, `crates/pumpkin-worldgen-api`, `crates/pumpkin-worldgen-math`. GPL server code is never copied or imported into permissive SDK crates.
