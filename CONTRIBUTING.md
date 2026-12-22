# Contributing to Oxidium

Thank you for your interest in contributing to **Oxidium**! This document outlines the engineering rules, four-color subsystem policy, licensing boundaries, and verification checklist for all contributions.

> [!NOTE]
> Read [AGENTS.md](AGENTS.md), [ARCHITECTURE.md](ARCHITECTURE.md), and [docs/Oxidium_Contributor_Guide.docx](docs/Oxidium_Contributor_Guide.docx) before making structural changes. Upstream Pumpkin vanilla-parity rules are preserved in [docs/upstream/PUMPKIN_AGENTS.md](docs/upstream/PUMPKIN_AGENTS.md).

---

## Four-Color Change Policy

Every subsystem in Oxidium belongs to one of four explicit layers (see [ARCHITECTURE.md](ARCHITECTURE.md)):

1. **Blue (Preserve):** Vanilla clients, Java/Bedrock protocol codecs, auth, encryption, NBT, generated game data, and core vanilla gameplay logic. Never break vanilla Java `26.4.1` client compatibility.
2. **Orange (Measure-Then-Optimize):** `Chunk pipeline` (`GenerationSchedule`), `Entity Islands` (`entity_islands.rs`), and the tick loop (`world/mod.rs`, `server/mod.rs`). Never optimize without baseline numbers (`docs/internal/BASELINE.md`) and before/after benchmarks (`tools/oxidium-bench`) proving measurable improvement with preserved vanilla parity.
3. **Green (Build / Extend):** `crates/oxidium-anticheat`, `crates/oxidium-security`, `crates/oxidium-metrics`, `tools/oxidium-bench`. Isolate new Oxidium features in `crates/oxidium-*` with thin adapters in `pumpkin-*`.
4. **Purple (R&D — Deferred):** Regional multi-threaded tick scheduler, physics substeps, and `Oxidium Verified` attestation. Do not implement prematurely.

---

## Dual-License Boundaries (Non-Negotiable)

Oxidium is derived from [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) and preserves full upstream Git history, `LICENSE`, and [NOTICE.md](NOTICE.md).

- **Server Core, World, Networking, AntiCheat, Security, Metrics & Benchmarks (`GPL-3.0-only`):** `pumpkin`, `pumpkin-core`, `pumpkin-world`, `pumpkin-protocol`, `pumpkin-config`, `pumpkin-wasm-host`, `oxidium-anticheat`, `oxidium-security`, `oxidium-metrics`, `tools/oxidium-bench`, etc.
- **Public SDK, WIT & Worldgen APIs (`MIT OR Apache-2.0`):** `pumpkin-plugin-api`, `pumpkin-plugin-utils`, `pumpkin-plugin-wit`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`.
- **Never** copy or import `GPL-3.0-only` server code into any `MIT OR Apache-2.0` crate. Never adopt AGPL.
- **No mass `Pumpkin -> Oxidium` identifier renaming** — inherited internal crates keep `pumpkin-*` names for clean upstream merges (see [UPSTREAM.md](UPSTREAM.md)).

---

## Coding & Hot-Path Standards

- **Strict Lints:** Workspace lints deny `unwrap`, `expect`, `panic`, `todo!`, `unimplemented!`, `print_stdout`, `print_stderr`, `undocumented_unsafe_blocks`, and `unused_dependencies`. Handle errors cleanly and log via `tracing`.
- **Hot-Path Discipline:** Zero global locks on packet ingestion, AntiCheat validation, or entity tick hot paths. Never hold synchronous locks or `DashMap` guards across `.await`. Never block Tokio worker threads with CPU-heavy work (use Rayon pools).
- **AntiCheat (`crates/oxidium-anticheat`):** Validate synchronously *before* mutating authoritative state (`CheckVerdict::{Allow, Adjust, Reject}`), with zero per-packet heap allocations and regression tests proving zero false positives on vanilla traces.
- **Plugin Security (`crates/oxidium-security`):** Keep WASM as the default sandboxed tier and `NativeTrusted` (`.dll`/`.so`/`.dylib`) denied by default with pre-`dlopen` SHA-256 pinning.
- **No Hardcoded Vanilla Values:** Block, item, entity, recipe, and tag data come from `pumpkin-data` (generated from `assets/`).
- **Mob AI & Entity Islands:** Preserve vanilla ordering and `TickReach` / `AuditedReach` invariants documented in [docs/upstream/PUMPKIN_AGENTS.md](docs/upstream/PUMPKIN_AGENTS.md).

---

## Verification Checklist Before Opening a PR

Run the relevant checks locally and report **only** what actually executed (plus anything left unverified):

```bash
# Type check the server binary
cargo check -p pumpkin

# Lint Oxidium crates and modified packages
cargo clippy --no-deps -p oxidium-anticheat -p oxidium-security -p oxidium-metrics -p oxidium-bench -p pumpkin-config --all-targets

# Unit tests
cargo test -p oxidium-anticheat -p oxidium-security -p oxidium-metrics -p pumpkin-config -p pumpkin
cargo test -p pumpkin-world -- --test-threads=4

# Headless Java 26.4.1 TCP bot integration suite (8/8 PASS)
cargo build --profile bench-fast -p pumpkin-headless-client-bot
./target/bench-fast/pumpkin-headless-client-bot

# Reproducible benchmarks (for any Orange-layer performance change)
cargo build --profile bench-fast -p oxidium-bench
./target/bench-fast/oxidium-bench --label pr-check --output bench.json
```

---

## Commits & Pull Requests

- Use **Conventional Commits** with a clear scope (e.g., `feat(anticheat): ...`, `perf(world): ...`, `fix(security): ...`, `docs(bench): ...`).
- Keep PRs focused on a single logical goal.
- Describe **what** changed, **why**, **how it was verified** (exact commands / benchmarks / live client playtest), and any remaining limitations.
- If AI tools assisted significantly with your contribution, review and test every line yourself and disclose AI assistance in the PR description.
- For security vulnerabilities, **do not** open a public issue — follow [SECURITY.md](SECURITY.md).
