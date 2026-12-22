# ROADMAP.md — Oxidium

Each stage has a single logical goal, separate small commits, automated verification (`cargo check`, `cargo build`, `cargo test`), and documented results in `PROGRESS.md`.

## Stage 00 — Foundation & Audit
- [x] Clone `https://github.com/Pumpkin-MC/Pumpkin` preserving full Git history; pin `upstream-base` (`f4680c146ab2be96207d37e06a88217cc84174ab`).
- [x] Audit all 28 Cargo workspace members (+ `crates/pumpkin-plugin-wit`), `AGENTS.md`, networking, chunk pipeline (`GenerationSchedule`), tick loop, `Entity Islands`, plugin system, and licenses.
- [x] Build unmodified upstream (`cargo build -p pumpkin`), run unit tests, and execute live boot test.
- [x] Write technical audit report (`docs/internal/AUDIT.md`), `NOTICE.md`, and core repository context docs.
- [x] Apply safe, minimal public branding plan (kept strictly separate from inherited internal identifiers).

## Stage 01 — Baseline
- [x] Create reproducible benchmark suite (`tools/oxidium-bench` + existing Criterion benches in `crates/pumpkin-world/benches/`).
- [x] Run unmodified upstream benchmarks: TPS, MSPT `p50/p95/p99`, ticks > 50 ms, RAM, CPU, chunk generation/pipeline throughput & latency, Entity Islands planning overhead, headless multi-bot scenarios.
- [x] Record raw reproducible numbers and machine/commit metadata in `docs/internal/BASELINE.md` and `BENCHMARKS.md`.

## Stage 02 — Native AntiCheat Skeleton (Green Layer)
- [x] Design and create `crates/oxidium-anticheat` (`GPL-3.0-only`) with clean pre-mutation contract: `CheckVerdict::{Allow, Reject, Adjust}`.
- [x] Implement per-player lock-free/minimal-contention validation state (movement sanity, speed/vertical/teleport bounds, combat reach & frequency, block interaction reach & rate, packet burst guard, violation decay & telemetry).
- [x] Wire non-intrusive hot-path interception points in `pumpkin-core` (`apply_client_move`, `handle_attack`, `handle_interact`, `handle_use_item_on`, `handle_player_action`, `process_inbound_packets`) with zero global locks and zero per-packet heap allocations.
- [x] Verify full compatibility with vanilla Java clients (including headless bot tests 8/8 PASS & movement/combat regression tests) and measure AntiCheat hot-path overhead (`0.7–18.0 ns/op`, 0% false positives).

## Stage 03 — Targeted Optimizations (Orange Layer)
- [x] Select 1–2 concrete measured bottlenecks from `docs/internal/BASELINE.md` (`EntityIslands` O(N*P) player loop & hash-map root lookup + `World::tick` small-N Rayon dispatch; `GenerationSchedule` SipHash `chunk_map`, heap reallocations in `sort_queue`/`purge_dropped_queue_entries`, and `check_waiting_tasks` churn; `Server::update_tick_times` debug subscriber fast-path).
- [x] Implement minimal, measurable optimizations preserving full vanilla parity (`pumpkin-world` 423/423 PASS incl. `stage_parity_hashes`, `entity_islands` 26/26 PASS, `pumpkin-headless-client-bot` 8/8 PASS).
- [x] Re-run identical benchmarks and record before/after deltas in `PROGRESS.md` and `BENCHMARKS.md`.

## Stage 04 — Plugin Security & Trust Boundaries (Green Layer)
- [x] Create `crates/oxidium-security` (`GPL-3.0-only`) defining plugin trust tiers (`Wasm`, `NativeIsolated`, `NativeTrusted`), SHA-256 hash allowlist verification (`subtle` constant-time compare), capability policy, and resource limit defaults (`256 MB` WASM ceiling).
- [x] Fix upstream security gap where legacy `NativePluginLoader` is active by default and inherits `is_signed() -> true`. Disable in-process `NativeTrusted` by default (`native_trusted_enabled = false`); require explicit per-plugin SHA-256 approval *before* `dlopen` / `LoadLibrary`.
- [x] Add secure defaults & validation tests (`oxidium-security` 5/5, `pumpkin-config` 35/35, `pumpkin-core::plugin::tests` 30/30 PASS); lay bounded IPC protocol framing (`isolated_ipc`) for out-of-process `NativeIsolated` workers.

## Stage 05 — Server Security & Observability (Green Layer)
- [x] Create `crates/oxidium-metrics` (`GPL-3.0-only`) for lock-free rolling MSPT histograms (`p50/p95/p99`, 200-tick window), TPS, slow-tick >50 ms counters, AntiCheat and blocked-native-plugin counters, and Prometheus 0.0.4 exposition rendering.
- [x] Harden server defaults & public branding: disable upstream Pumpkin telemetry and update-checker by default, set client brand `"Oxidium"` & Oxidium startup notice crediting upstream Pumpkin, and add root [SECURITY.md](SECURITY.md).

## Stage 06 — Release & Ecosystem
- [x] Reproducible report & chart generation (`docs/internal/generate_reports.py`, `docs/charts/`), comparative benchmarks (`BENCHMARKS.md`), and Contributor Guide Word document (`docs/Oxidium_Contributor_Guide.docx`).
- [ ] Upstream sync CI automation & public SDK plugin examples.

## Stage 07 — Advanced Research (Purple Layer — Deferred)
- [ ] Regional tick execution R&D (only after Entity Islands scaling ceiling is measured).
- [ ] Physics substeps R&D.
- [ ] `Oxidium Verified` (TPM/TEE attestation + optional client mod) R&D.
