# NOTICE

Oxidium is an independent Minecraft server implementation in Rust derived from
[Pumpkin](https://github.com/Pumpkin-MC/Pumpkin).

## Upstream Attribution

- **Upstream project:** Pumpkin (`https://github.com/Pumpkin-MC/Pumpkin`)
- **Upstream base commit:** `f4680c146ab2be96207d37e06a88217cc84174ab`
- **Upstream copyright:** Copyright (c) Pumpkin-MC contributors (including Aleksander Medvedev and contributors recorded in Git history).
- **Git history:** Preserved verbatim from upstream.

## Modification Notice (GPL-3.0 Section 5a)

This repository contains modified versions of Pumpkin created by the Oxidium
project starting December 2026. Major architectural additions include the
native core-integrated AntiCheat framework (`oxidium-anticheat`), security
gateway and plugin trust policy (`oxidium-security`), metrics and benchmark
tooling (`oxidium-metrics`, `tools/oxidium-bench`), and measured optimizations
to the chunk and entity scheduling subsystems.

## Licensing

- **Server core, world, networking, physics, AntiCheat, security, metrics:**
  Licensed under the GNU General Public License v3.0 only (`GPL-3.0-only`).
  See [LICENSE](LICENSE).
- **Public plugin SDK, WIT definitions, plugin utilities, and worldgen SDK crates:**
  - `crates/pumpkin-plugin-api` (`MIT OR Apache-2.0`)
  - `crates/pumpkin-plugin-utils` (`MIT OR Apache-2.0`)
  - `crates/pumpkin-plugin-wit` (`MIT OR Apache-2.0`, plus `LICENSE-MIT-MICROSOFT` where applicable)
  - `crates/pumpkin-worldgen-api` (`MIT OR Apache-2.0`)
  - `crates/pumpkin-worldgen-math` (`MIT OR Apache-2.0`)

GPL-licensed server code must never be copied or moved into any permissively
licensed (`MIT OR Apache-2.0`) crate.
