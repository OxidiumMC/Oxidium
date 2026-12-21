# UPSTREAM.md — Pumpkin Upstream Sync Policy

## 1. Baseline Provenance

- **Upstream Repository:** `https://github.com/Pumpkin-MC/Pumpkin`
- **Git Remote Name:** `upstream` (local `origin` is reserved for Oxidium's own remote; never push Oxidium commits to Pumpkin-MC).
- **Base Branch:** `master` (tracks unmodified upstream `f4680c146ab2be96207d37e06a88217cc84174ab`, tagged `upstream-base`).
- **Active Development Branch:** `oxidium`

## 2. Sync Workflow

```
Pumpkin upstream (git fetch upstream)
        │
        ▼
Sync branch (git checkout -b sync/YYYY-MM-DD oxidium)
        │
        ▼
Review diff, licenses, & conflicts (merge or selective cherry-pick)
        │
        ▼
Verify (cargo fmt --check, cargo clippy, cargo test, benches, vanilla parity)
        │
        ▼
Manual acceptance into oxidium branch + update PROGRESS.md & DECISIONS.md
```

## 3. Rules to Keep Sync Painless

1. **No mass renames:** Inherited crates keep their `pumpkin-*` names and Rust module paths.
2. **Isolate Oxidium features:** Put new subsystems in `crates/oxidium-*` and wire them into `pumpkin-core` / `pumpkin-world` via minimal, well-marked adapter hooks.
3. **Preserve history & attribution:** Never squash upstream Git history or delete `LICENSE`, copyright headers, or `NOTICE.md`.
4. **License audit on every sync:** Verify every new or modified upstream crate's `Cargo.toml` license field and confirm no `GPL-3.0-only` code enters `MIT OR Apache-2.0` crates (`pumpkin-plugin-api`, `pumpkin-plugin-utils`, `pumpkin-plugin-wit`, `pumpkin-worldgen-api`, `pumpkin-worldgen-math`).
5. **Re-baseline if upstream shifts hot paths:** If an upstream merge changes `schedule.rs`, `entity_islands.rs`, or `ticker.rs`, re-run `tools/oxidium-bench` and Criterion benchmarks to verify no regression.
