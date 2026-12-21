# THREAT_MODEL.md — Oxidium Security & Trust Boundaries

## 1. Assets to Protect

1. **Server availability & tick stability** (20 TPS / bounded memory & CPU under hostile clients).
2. **Authoritative world & player state integrity** (position, inventory, blocks, combat outcomes).
3. **Host OS & server operator environment** (filesystem, credentials, network interfaces, server binary).
4. **Operator privacy & reproducibility** (controlled outbound telemetry, verified release artifacts).

## 2. Trust Boundaries

| Boundary | Untrusted Side | Trusted Side | Enforcement Layer |
| :--- | :--- | :--- | :--- |
| **TB-1: Network Ingress** | Remote TCP/UDP clients | `pumpkin-protocol` decoder, `PendingConnection`, `JavaClient` | Packet size caps, `PacketRateLimiter`, `MAX_PACKETS_PER_TICK`, decode bounds, auth/encryption |
| **TB-2: Gameplay Action Ingress** | Authenticated client packets (`Play` state) | `World` / `Player` / `Entity` state | `oxidium-anticheat` pre-mutation validation (`Allow / Reject / Adjust`) |
| **TB-3: Plugin Runtime** | Third-party `.wasm` and `.dll/.so/.dylib` artifacts | `Server`, host OS, filesystem, network | `oxidium-security` Plugin Security Gateway (WASM default, capability grants, hash-pinned `NativeTrusted`) |
| **TB-4: Supply Chain & Host** | Crates.io dependencies, update endpoints, world saves | Running Oxidium binary | `Cargo.lock` pinning, dependency auditing, read-only binary deployment, signed releases (Stage 05) |

## 3. Concrete Risks Identified in Stage 00 Audit

1. **Client-authoritative movement (`crates/pumpkin-core/src/entity/player/client_move.rs:185-363`):**
   - *Risk:* Arbitrary client teleportation, fly/speed/phase hacks, extreme chunk-loading DoS via rapid movement across chunk boundaries (`chunker::update_position`).
   - *Mitigation:* Stage 02 `oxidium-anticheat` pre-mutation kinematic bounds + Stage 03+ collision prediction & chunk ticket rate controls.
2. **Legacy `NativePluginLoader` unsigned bypass (`crates/pumpkin-core/src/plugin/mod.rs:643`, `loader/mod.rs:56`, `loader/native.rs`):**
   - *Risk:* Legacy native `.dll/.so/.dylib` plugins execute arbitrary unsandboxed native code in-process on `Library::new` and inherit `is_signed() -> true`, bypassing `allow_unsigned = false`.
   - *Mitigation:* Stage 04 `oxidium-security` default-deny for in-process native libraries with mandatory SHA-256 hash allowlist.
3. **Unbounded default WASM memory & permissive unsigned default (`crates/pumpkin-config/src/plugins.rs:65-79`):**
   - *Risk:* Malicious or buggy WASM plugin can exhaust host RAM (`max_memory_mb: None`).
   - *Mitigation:* Enforce sane default resource caps in `oxidium-security` policy while allowing explicit operator overrides.
4. **Outbound telemetry & update-checker endpoints (`crates/pumpkin-core/src/telemetry.rs`, `update_checker.rs`):**
   - *Risk:* Unmodified upstream sends periodic heartbeats to `https://telemetry.pumpkinmc.org/v1/heartbeat` and queries upstream GitHub releases on startup.
   - *Mitigation:* Document clearly; disable upstream Pumpkin telemetry heartbeats in Oxidium branding/security pass so Oxidium servers never pollute Pumpkin's telemetry or leak operator presence unexpectedly.
5. **WASM marketplace public key fetch via blocking HTTP (`crates/pumpkin-wasm-host/src/signature.rs:210-264`):**
   - *Risk:* Hardcoded dependency on `market.pumpkinmc.org` via `block_in_place` during plugin verification.
   - *Mitigation:* Support local pinned public keys and explicit trust roots in `oxidium-security`.
6. **Off-tick command execution race (`crates/pumpkin-core/src/net/java/mod.rs:1235-1266`):**
   - *Risk:* `SChatCommand` spawns async tasks that can read/write world state concurrently with the synchronous tick (already noted by upstream `TODO`).
   - *Mitigation:* Track as an inherited concurrency hazard; avoid widening it and audit before changing command dispatch.
7. **Outbound buffer per connection (`MAX_PENDING_BYTES = 64 MiB` in `crates/pumpkin-core/src/net/mod.rs:129`):**
   - *Risk:* With many slow/malicious clients, `64 MiB * N` could consume significant RAM.
   - *Mitigation:* Measure memory per client in Stage 01 baseline and consider configurable cap in Stage 05.

## 4. Non-Guarantees

- `NativeTrusted` plugins have **zero** sandbox protection; once approved by hash, they share the full process privileges of the server.
- `Oxidium Verified` (remote attestation) is experimental R&D (Purple layer) and is not a release security guarantee.
