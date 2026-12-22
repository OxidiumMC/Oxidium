<!-- Follow Conventional Commits: https://www.conventionalcommits.org/en/v1.0.0/ -->

## Description

<!-- Summarize what changed, why, and which four-color layer (Blue / Orange / Green) it affects. -->

## Verification

- [ ] `cargo check -p pumpkin`
- [ ] `cargo clippy --no-deps -p <touched-crates> --all-targets`
- [ ] `cargo test` on affected crates
- [ ] Headless bot suite / live Java client test (when runtime behavior changed)
- [ ] Before/after `oxidium-bench` comparison (required for Orange-layer optimizations)

<!-- Note any unverified edge cases honestly below. -->

---
Please follow [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md), and the dual-license boundaries in [NOTICE.md](NOTICE.md).
