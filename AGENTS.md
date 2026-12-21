# AGENTS.md — Oxidium Engineering Rules

This document governs all human and AI agent contributions to **Oxidium**.
Upstream Pumpkin engineering and vanilla-parity rules remain in effect and are preserved verbatim in [docs/upstream/PUMPKIN_AGENTS.md](docs/upstream/PUMPKIN_AGENTS.md) and `.agents/skills/pumpkin-contributing/SKILL.md`.

## 1. Repository Context Files

Always consult and keep current:
- [VISION.md](VISION.md) — Goals, non-goals, and engineering tenets.
- [ARCHITECTURE.md](ARCHITECTURE.md) — AS-IS / TO-BE architecture and 4-color change policy.
- [ROADMAP.md](ROADMAP.md) — Staged delivery plan and exit criteria.
- [ANTICHEAT.md](ANTICHEAT.md) — Core-integrated AntiCheat design and hot-path constraints.
- [PLUGIN_SYSTEM.md](PLUGIN_SYSTEM.md) — WASM / Native Isolated / Native Trusted boundaries.
- [THREAT_MODEL.md](THREAT_MODEL.md) — Trust boundaries, attack surfaces, and mitigations.
- [BENCHMARKS.md](BENCHMARKS.md) — Reproducible benchmark methodology and before/after tables.
- [UPSTREAM.md](UPSTREAM.md) — Pumpkin upstream synchronization policy.
- [DECISIONS.md](DECISIONS.md) — Architecture Decision Records (ADRs).
- [PROGRESS.md](PROGRESS.md) — Stage status, exact commit SHAs, verification logs, and handover state.
- [NOTICE.md](NOTICE.md) — Attribution and license boundary notice.

## 2. Four-Color Change Policy (Blueprint 05 / TO-BE)

1. **Blue (Preserve):** Vanilla clients, protocol codecs, auth, encryption, NBT, generated game data, core vanilla gameplay logic. Never break vanilla Java client compatibility.
2. **Orange (Targeted Optimization):** `Chunk pipeline` (`GenerationSchedule`), tick scheduler, `Entity Islands`, physics validation. **Never optimize before baseline measurements exist** (`docs/internal/BASELINE.md`). Every change must show measurable improvement without losing vanilla parity.
3. **Green (Build / Extend):** `oxidium-anticheat`, `oxidium-security`, `oxidium-metrics`, `tools/oxidium-bench`, security/plugin gateway. Isolate into `crates/oxidium-*` crates with thin adapters in `pumpkin-*`.
4. **Purple (R&D — Deferred):** Regional multi-threaded tick scheduler, physics substeps, `Oxidium Verified` attestation. Do not implement prematurely.

## 3. Licensing & Attribution (Non-Negotiable)

- **Preserve Git history, `LICENSE`, `NOTICE.md`, and upstream copyright headers.**
- **No mass `Pumpkin -> Oxidium` find-and-replace.** Inherited crates keep `pumpkin-*` names for clean upstream merges.
- **Strict dual-license separation:**
  - Server core, world, networking, physics, AntiCheat, security, metrics, and benchmarks: `GPL-3.0-only`.
  - Public SDK, WIT, plugin utils, and worldgen SDK (`pumpkin-plugin-api`, `pumpkin-plugin-utils`, `pumpkin-plugin-wit`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`): `MIT OR Apache-2.0`.
  - **Never copy or move GPL server code into any `MIT OR Apache-2.0` crate.** Never adopt AGPL.

## 4. Hot-Path, Safety & Code Quality Rules

- Workspace lints deny `unwrap`, `expect`, `panic`, `todo!`, `unimplemented!`, `print_stdout`, `print_stderr`, `undocumented_unsafe_blocks`, and `unused_dependencies`. Handle `Result` / `Option` properly and log via `tracing`.
- **Zero global locks on hot paths** (packet ingestion, AntiCheat validation, entity tick). Never hold sync locks or `DashMap` guards across `.await`. Never block Tokio worker threads with CPU-heavy work.
- **AntiCheat hot path:** Validate synchronously *before* mutating authoritative state (`Allow / Reject / Adjust`), using stack-allocated per-player state without per-packet heap allocations.
- **Entity Islands & Mob AI:** Any change touching mob AI, goals, or reach must uphold `TickReach` / `AuditedReach` invariants documented in `docs/upstream/PUMPKIN_AGENTS.md`.
- **Plugin events:** Preserve existing plugin event firing points and cancellation semantics.

## 5. Verification & Commit Discipline

- One logical goal per stage/commit; conventional commits with scope, subject line only (`feat(anticheat): ...`, `perf(world): ...`, `docs(audit): ...`).
- After every stage, run and verify:
  - `cargo check`
  - `cargo build` (and `--release` for benchmark runs)
  - `cargo clippy -p <touched-crates> --all-targets`
  - `cargo test` on touched crates and dependents
  - Live boot / headless bot / benchmark verification when runtime behavior changes
- **Never treat compilation as proof of performance or security.** Report only checks that actually executed, and explicitly note what remains unverified (e.g., live human Java client playtest).
- **Agents never open GitHub pull requests** or post comments/reviews on GitHub.
