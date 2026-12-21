# DECISIONS.md — Architecture Decision Records (ADRs)

## ADR-001: Preserve Full Upstream Git History and `pumpkin-*` Crate Names
- **Date:** 2026-12-21
- **Status:** Accepted
- **Context:** Forking Pumpkin into Oxidium requires balancing independent identity with ongoing upstream security, protocol, and vanilla-parity fixes.
- **Decision:** Clone `https://github.com/Pumpkin-MC/Pumpkin` with full history, keep unmodified upstream at `master` / tag `upstream-base` (`f4680c146ab2be96207d37e06a88217cc84174ab`), develop on branch `oxidium`, and retain `pumpkin-*` internal crate names. New Oxidium subsystems live in `crates/oxidium-*` and `tools/oxidium-bench`.
- **Consequences:** Low-conflict upstream merges; public branding is isolated cleanly to startup banners, client brand string, and documentation.

## ADR-002: Strict Dual-License Boundary (`GPL-3.0-only` vs `MIT OR Apache-2.0`)
- **Date:** 2026-12-21
- **Status:** Accepted
- **Context:** Audit of upstream `f4680c146` confirmed 24 server/tool crates under `GPL-3.0-only` and 4 workspace crates + `crates/pumpkin-plugin-wit` under `MIT OR Apache-2.0` (`pumpkin-plugin-api`, `pumpkin-plugin-utils`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`, `pumpkin-plugin-wit`).
- **Decision:** All new Oxidium server/engine crates (`oxidium-anticheat`, `oxidium-security`, `oxidium-metrics`, `tools/oxidium-bench`) use `GPL-3.0-only`. Permissive SDK crates remain untouched under `MIT OR Apache-2.0` and must never import or copy GPL server code. AGPL is explicitly rejected.

## ADR-003: Native Windows GNU Toolchain (`stable-x86_64-pc-windows-gnu` + MinGW-w64 GCC)
- **Date:** 2026-12-21
- **Status:** Accepted
- **Context:** Local development workstation (Windows, AMD Ryzen 5 5600, 32 GB RAM) runs without admin privileges and without MSVC Visual Studio Build Tools.
- **Decision:** Use Rust `1.100.1` (`stable-x86_64-pc-windows-gnu`) paired with portable WinLibs MinGW-w64 MSVCRT GCC `16.2.0` for C/C++ build scripts (`zstd-sys`, `aws-lc-rs`, `ring`).
- **Consequences:** Full zero-admin native compilation, linking, testing, and benchmarking of the entire workspace (including `wasmtime` and `webrtc`).

## ADR-004: Four-Color Subsystem Change Policy (Blueprint 05 / TO-BE)
- **Date:** 2026-12-21
- **Status:** Accepted
- **Decision:**
  - **Blue (Preserve):** protocol, auth, codecs, encryption, vanilla gameplay logic.
  - **Orange (Measure-then-optimize):** `Chunk pipeline`, `Entity Islands`, tick scheduler.
  - **Green (Build/Extend):** `oxidium-anticheat`, `oxidium-security`, `oxidium-metrics`, `tools/oxidium-bench`.
  - **Purple (Deferred R&D):** regional world scheduler, physics substeps, `Oxidium Verified` attestation.

## ADR-005: Pre-Mutation Zero-Lock AntiCheat Contract
- **Date:** 2026-12-21
- **Status:** Accepted (Implemented in Stage 02)
- **Decision:** Player movement, combat, and interaction checks execute synchronously on the hot path *before* mutating authoritative player/world state, returning `Verdict::{Allow, Reject, Adjust}`. State is strictly per-player (no global mutex/DashMap on the packet path) and uses fixed-size stack types without per-packet heap allocations.

## ADR-006: Default-Deny In-Process Native Plugins with SHA-256 Pinning
- **Date:** 2026-12-21
- **Status:** Accepted (Implemented in Stage 04)
- **Context:** Stage 00 audit revealed that upstream `PluginManager::new` unconditionally registers legacy `NativePluginLoader`, which inherits `PluginLoader::is_signed() -> true` and loads arbitrary unsigned OS shared libraries in-process.
- **Decision:** In-process native plugins (`NativeTrusted`) are disabled by default and require explicit opt-in plus exact per-plugin SHA-256 hash allowlisting in configuration. WASM remains the default isolated plugin tier.
