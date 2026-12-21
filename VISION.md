# VISION.md — Oxidium

> *Forged in Rust. Engineered for performance.*

## What Oxidium Is

Oxidium is an independent `GPL-3.0-only` Minecraft server engine in Rust built on top of [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) (`upstream-base` commit `f4680c146ab2be96207d37e06a88217cc84174ab`).

Oxidium focuses on four engineering pillars:

1. **Vanilla Java client compatibility first** — standard unmodified Minecraft Java Edition clients connect without requiring any client-side mod.
2. **Evidence-driven performance** — keep Pumpkin's multi-threaded architecture (`Tokio` + dedicated `Server-Ticker` + `Simulation`/`Compute`/`ChunkGen` Rayon pools + `Entity Islands`), measure real bottlenecks first, and optimize targeted hot paths with reproducible before/after benchmarks.
3. **Native core-integrated AntiCheat** — validate player actions synchronously on the hot path *before* mutating authoritative world/player state (`Allow / Reject / Adjust`), avoiding global locks and per-packet heap allocations.
4. **Security by default for extensions and operators** — WASM plugins as the default isolated runtime, explicit capability/permission enforcement, strict opt-in hash-pinned trust for in-process native plugins, and defensive network/session boundaries.

## Explicit Non-Goals (What We Do Not Promise)

- We do **not** claim to eliminate all cheats (vanilla clients do not supply arbitrary input telemetry; aim-assist, macros, and client-side visual exploits using server-sent data cannot be fully prevented server-side).
- We do **not** claim performance superiority over upstream Pumpkin, Paper, or Folia until reproducible benchmarks on identical hardware, seeds, protocol versions, and bot scenarios prove it.
- We do **not** rewrite stable inherited components (protocol codecs, encryption, authentication, NBT, core vanilla gameplay logic) without measured justification.
- We do **not** perform mass `Pumpkin -> Oxidium` identifier renames across inherited crates, because doing so destroys upstream mergeability and obscures attribution.
- We do **not** ship experimental R&D features (regional tick execution beyond Entity Islands, physics substeps, `Oxidium Verified` remote attestation) before their prerequisites are measured and verified.

## Engineering Tenets

- **Measure before changing:** Every optimization in the orange layer requires baseline numbers first and before/after regression checks.
- **Compilation is not proof:** `cargo check` / `cargo build` only proves type-checking; every stage requires unit tests, integration/bot verification, and measured metrics.
- **Preserve upstream maintainability:** Keep `pumpkin-*` crate names intact, isolate Oxidium subsystems into `oxidium-*` crates and narrow adapters, and preserve Git history and license boundaries.
