# Rust extension

Gameplay and native Godot classes live in this crate. The project has one GDExtension entry, ShanhaiProject, loaded by Main.tscn.

From the repository root:


default build: cargo build --offline --locked --manifest-path rust/Cargo.toml

tests: cargo test --offline --locked --manifest-path rust/Cargo.toml

The minimum Rust version is 1.94. Godot runs from the user-selected Godot4.7.2 Mono directory. The api-4-5 feature is the extension API baseline, not the engine version.

- duel.rs / content.rs: production duel, stage-local cards, recipes and enemy actions.
- combat.rs: public combat API, tutorial and compatibility fixtures.
- presentation.rs and the UI modules: scene, input and effects.

Tests belong to rust/tests. Godot scene checks use the test-harness feature; delivery builds must omit it. Use examples/duel_balance.rs for the opening duel; examples/evolution_balance.rs exercises the earlier rules.

See [代码架构](../docs/代码架构.md) for current ownership boundaries and compatibility notes. The refactor_contract integration test preserves recorded public state, card wording and event order from the pre-refactor implementation; do not regenerate its expected values to make a structural refactor pass.

Run ../tools/verify_demo.ps1 from PowerShell for the full checks; -Render adds screenshots. The script restores the normal DLL on successful completion. No reference package or asset generator is required to build or run this project. See the root README and docs/项目维护.md for the directory and backup policy.
