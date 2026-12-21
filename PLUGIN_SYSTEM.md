# PLUGIN_SYSTEM.md — Trust Boundaries & Extension Runtime

## 1. Security Principle

**Safe by default; explicit opt-in trust only for verified native code.**

## 2. Three Execution Tiers

| Tier | Runtime | Isolation | Default Status | Use Case |
| :--- | :--- | :--- | :--- | :--- |
| **WASM** | Wasmtime Component Model (`pumpkin-wasm-host`) | Linear memory isolation, WASI capability gating, Ed25519 signature verification | **Enabled (Default)** | Standard third-party plugins |
| **Native Isolated** | Separate OS worker process + bounded IPC (`oxidium-native-runtime`, Stage 04+) | Process isolation + OS sandboxing (Linux namespaces/seccomp/Landlock/cgroups; Windows Job Objects / Restricted Tokens) | **Opt-in** | CPU-heavy native plugins requiring isolation |
| **Native Trusted** | In-process shared library (`cdylib`, `NativeWitPluginLoader` / `NativePluginLoader`) | **None** (full host address space access) | **Disabled by default** | Operator-vetted, SHA-256 hash-pinned core extensions |

## 3. Upstream Audit Findings Addressed by Oxidium

During the Stage 00 audit of Pumpkin `f4680c146`:
1. `PluginManager::new` (`crates/pumpkin-core/src/plugin/mod.rs:643`) unconditionally appends legacy `NativePluginLoader` (raw `libloading::Library::new`).
2. `PluginLoader::is_signed` (`crates/pumpkin-core/src/plugin/loader/mod.rs:56`) defaults to `true`, and `NativePluginLoader` does **not** override it — meaning unsigned native `.dll`/`.so`/`.dylib` binaries bypass `allow_unsigned = false`!
3. `PluginsConfig::default()` (`crates/pumpkin-config/src/plugins.rs:64`) defaults to `allow_unsigned = true`, `max_memory_mb = None`, `loopback_only = false`.
4. `NativeWitPluginLoader` overrides `is_signed() -> false`, which blocks it only when `allow_unsigned = false`, but still allows arbitrary unsigned native code under default settings.

## 4. Oxidium Plugin Security Gateway Policy

1. **Default-deny for in-process native plugins:** Loading `.dll`/`.so`/`.dylib` plugins in-process requires explicit operator configuration (`native_trusted_enabled = true`) AND an explicit per-plugin **SHA-256 artifact hash** allowlist entry. Any binary update changes the hash and forces explicit re-approval.
2. **WASM capability model:** Preserve Pumpkin's WIT v0.1/v0.2 compatibility (`crates/pumpkin-plugin-wit` stays `MIT OR Apache-2.0` and is never polluted with GPL server code). Enforce explicit permission grants, memory caps, and loopback/filesystem restrictions.
3. **Strict license boundary:** Public plugin SDK crates (`pumpkin-plugin-api`, `pumpkin-plugin-utils`, `pumpkin-plugin-wit`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`) remain `MIT OR Apache-2.0`. Server-side security enforcement (`oxidium-security`) remains `GPL-3.0-only`.
