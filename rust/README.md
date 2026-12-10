# Rust extension

Gameplay and native Godot classes live in this crate. The project has one GDExtension entry, ShanhaiProject, loaded by Main.tscn.

From the repository root:


default build: cargo build --offline --locked --manifest-path rust/Cargo.toml

tests: cargo test --offline --locked --manifest-path rust/Cargo.toml

The minimum Rust version is 1.94. Godot runs from the user-selected Godot4.7.2 Mono directory. The api-4-5 feature is the extension API baseline, not the engine version.

- cards.rs: card families, stage definitions, instances and seeded shuffle.
- combat.rs: pure combat API, ordered actions, turn/status lifetime, temporary evolution and outcomes.
- combos.rs: four inherited recipes and stage-specific effects.
- presentation.rs and *_ui.rs: visual/audio/input bindings; no gameplay decisions in animation callbacks.
- diagnostics.rs / engine_logger.rs: local diagnostics, without changing RNG or combat.

Tests belong to rust/tests. Godot scene checks use the test-harness feature; delivery builds must omit it. The current fixed-seed balance comparison is examples/evolution_balance.rs. The older balance_probe example was retired during cleanup.

Run ../tools/verify_demo.ps1 from PowerShell for the full checks; -Render adds screenshots. The script restores the normal DLL on successful completion. No reference package or asset generator is required to build or run this project. See the root README and docs/项目维护.md for the directory and backup policy.
