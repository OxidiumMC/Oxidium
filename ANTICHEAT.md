# ANTICHEAT.md — Native Core-Integrated AntiCheat

## 1. Objective

Validate player actions **inside the server core before mutating authoritative world/player state**, rather than reacting asynchronously after illegal state has already been committed and broadcast to other players.

## 2. Pipeline Architecture

```
Input (RawPacket / Action)
  │
  ▼
Validate (protocol bounds, finite floats, state preconditions, rate limits) [Green]
  │
  ▼
Predict / Bound Check (movement envelope, reach, cooldowns, history) [Orange/Green]
  │
  ▼
Decide (Allow | Reject | Adjust) [Green]
  │
  ▼
Commit (mutate authoritative player/world state & broadcast) [Blue]
```

## 3. Core Decision Contract (`oxidium-anticheat`)

Every hot-path check returns a stack-allocated, zero-allocation verdict:

- `Verdict::Allow` — action is within valid bounds; proceed to normal vanilla commit.
- `Verdict::Adjust(Correction)` — action is slightly outside bounds or clamped (e.g., corrected target position or yaw/pitch); commit sanitized state or resync client.
- `Verdict::Reject(Violation)` — action violates server invariants; **do not mutate state**, increment per-player violation score, optionally issue authoritative setback (`reject_client_move`) or disconnect on severe/repeated protocol abuse.

## 4. Hot-Path Engineering Rules

1. **Zero global locks:** Each `Player` owns its own `PlayerAntiCheatState` (guarded only per-player or via atomics), so checking player A never contends with player B during parallel `players.par_iter()` packet processing.
2. **Zero per-packet heap allocations:** All movement, combat, interaction, and packet-burst checks operate on fixed-size stack structs and ring buffers.
3. **Synchronous before mutation:** Critical checks execute synchronously inside `apply_client_move`, `handle_attack`, `handle_interact`, `handle_use_item_on`, and `handle_player_action` *before* mutating coordinates, dealing damage, or placing/breaking blocks.
4. **Vanilla client compatibility:** Must account for:
   - Pending server teleports (`is_awaiting_teleport`) and grace windows immediately after teleport/respawn/dimension switch.
   - Server-applied knockback/velocity impulses and piston pushes.
   - Creative / Spectator flight, Elytra gliding, Riptide spin attacks, Levitation / Speed / Jump Boost / Slow Falling effects, vehicle riding.
   - Network latency jitter and burst packet arrival (`MAX_PACKETS_PER_TICK = 64`).
5. **No probabilistic claims as proof:** Heuristic/statistical signals may increase observation/logging, never claim 100% certainty of cheating.

## 5. Phased Implementation

- **Stage 02 (Current foundation):** `oxidium-anticheat` crate with clean pre-mutation verdict contract, per-player state & violation accumulator with time decay, kinematic movement bounds (NaN/Inf, absurd step distance, impossible vertical ascent without flight/velocity/jump, ground spoof sanity), combat reach & swing/attack rate bounds, block interaction reach & action bounds, packet-burst inspection, and unit + integration tests.
- **Stage 03+ (Iterative refinement):** Physics collision-aware prediction (`oxidium-physics`), ping/latency history ring buffer, lag-compensated entity hitbox history for combat validation, and false-positive replay suites.

## 6. Known Limitations (Vanilla Client)

- Standard Java clients do not transmit raw mouse/keyboard telemetry.
- Server-side checks cannot eliminate all client-side automation (macros, subtle aim-assist, client-side ESP/x-ray over already-sent chunk/entity data).
- 20 TPS tick cadence is preserved; sub-tick physics simulation remains deferred R&D (Purple layer).

## 7. License

`crates/oxidium-anticheat` is licensed under `GPL-3.0-only`, matching the server core.
