# Security Policy — Oxidium

## 1. Security Architecture Summary

Oxidium enforces defense-in-depth across three explicit boundaries (see [THREAT_MODEL.md](THREAT_MODEL.md), [ANTICHEAT.md](ANTICHEAT.md), and [PLUGIN_SYSTEM.md](PLUGIN_SYSTEM.md)):

1. **Core-Integrated Pre-Mutation AntiCheat (`crates/oxidium-anticheat`):**
   - Validates player packet bursts, movement kinematics, combat reach/rate, and block interaction reach/rate synchronously *before* mutating authoritative server state (`Allow / Adjust / Reject`).
   - Uses stack-allocated per-player state with zero global locks and zero per-packet heap allocations (`0.7–18.0 ns/op`).
2. **Plugin Trust Tiers & Pre-`dlopen` SHA-256 Pinning (`crates/oxidium-security`):**
   - **WASM (`PluginTrustTier::Wasm`)** is the default sandboxed plugin runtime with a `256 MiB` default per-plugin memory limit (`plugins.max_memory_mb = 256`).
   - **In-Process Native (`PluginTrustTier::NativeTrusted`)** shared libraries (`.dll`, `.so`, `.dylib`) are **disabled by default** (`plugins.native_trusted_enabled = false`).
   - Both legacy `NativePluginLoader` and `NativeWitPluginLoader` report `is_signed() == false` and `is_native_library() == true`, and are checked against `plugins.trusted_native_sha256` using constant-time digest comparison (`subtle`) *before* `dlopen` / `LoadLibrary` can run static constructors (`#[ctor]` / `DllMain`).
   - **Out-of-Process Native (`PluginTrustTier::NativeIsolated`)** defines bounded IPC framing (`OXIP` v1) and resource budgets (`WorkerResourceBudget`) for future OS-level worker isolation.
3. **Privacy & Network Defaults (`crates/pumpkin-config`):**
   - External telemetry (`telemetry.enabled`) is **disabled by default** with an empty endpoint (Oxidium never phones home to upstream Pumpkin telemetry).
   - Startup GitHub release update checks (`update_checker.enabled`) are **disabled by default**.
   - Online mode (`networking.java.online_mode = true`) and protocol encryption (`networking.java.encryption = true`) remain enforced together.

## 2. Hardening Checklist for Operators

- Keep `networking.java.online_mode = true` and `networking.java.encryption = true` on public servers.
- Do **not** set `plugins.native_trusted_enabled = true` unless you compile and audit the native library yourself; always pin its exact SHA-256 digest in `plugins.trusted_native_sha256`.
- Keep `plugins.verify_signatures = true` and set `plugins.allow_unsigned = false` in untrusted multi-tenant environments.
- Set `plugins.loopback_only = true` if WASM plugins do not require outbound Internet access.
- Run release binaries (`cargo build --release -p pumpkin`) behind a firewall / DDoS-mitigated ingress with `packet_limiter` enabled.

## 3. Known Limitations & Unverified Items

- **Live Human Client Edge Cases:** AntiCheat movement checks have been validated with unit tests, 200,000-iteration synthetic sprint-jump traces (0 false positives), and automated headless bots (`8/8 PASS`), but have **not** yet been playtested by a live human Minecraft Java `26.4.1` client across all vehicle/piston/shulker/slime-block interactions.
- **Out-of-Process Native Worker Sandbox:** `oxidium-security::isolated_ipc` provides bounded framing and resource budgets, while OS-level process sandboxing (Linux namespaces/seccomp/Landlock, Windows Job Objects) is scheduled for a follow-up stage.
- **Dependency Audit:** Run `cargo audit` (from `rustsec`) in CI against `Cargo.lock` before any production release.

## 4. Reporting a Vulnerability

Please **do not** open public GitHub issues for exploitable vulnerabilities (protocol DoS, AntiCheat bypasses causing crashes, sandbox escapes, or authentication flaws). Instead, coordinate privately with the Oxidium maintainers and include:
- Exact commit SHA (`git rev-parse HEAD`) and build profile.
- Minimal reproduction steps or packet trace.
- Impact assessment (crash, memory exhaustion, privilege escalation, or gameplay exploit).
