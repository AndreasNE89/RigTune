# Contributing to RigTune

Thank you for helping make Windows optimization transparent, accurate, and safe!

## Core Principles

1. **No snake oil:** Every optimization or hardware recommendation must be backed by verifiable Windows/hardware behavior (no placebo registry keys, no disabling Windows Defender or Windows Update security services).
2. **Reversible by default:** Any registry or power-plan mutation must capture prior state into a `BackupSnapshot` and support clean rollback and `dry_run` simulation.
3. **Pure analyzers + unit tests:** Keep parsing/scoring/decoding logic pure in Rust (`src-tauri/src/hardware/*.rs`) so every hardware edge case can be covered by deterministic `cargo test` cases.

## Pull Request Checklist

- `npm test` and `npm run build` pass with zero TypeScript errors.
- `cargo test` and `cargo clippy` pass with zero warnings.
- New RAM part-number decoders or driver parsers include unit tests with real-world strings.
- New debloat tweaks specify accurate `RiskLevel`, `requires_admin`, `revert_val`, and `technical_preview`.
