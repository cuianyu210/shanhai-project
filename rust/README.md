# Rust extension

Gameplay and native Godot classes live in this crate. The project has one GDExtension entry, ShanhaiProject, loaded by Main.tscn.

From the repository root:


default build: cargo build --offline --locked --manifest-path rust/Cargo.toml

tests: cargo test --offline --locked --manifest-path rust/Cargo.toml

The minimum Rust version is 1.94. Godot runs from the user-selected Godot4.7.2 Mono directory. The api-4-5 feature is the extension API baseline, not the engine version.

- cards.rs: stable card IDs, shared stage effect values, definitions, instances and seeded shuffle.
- combat.rs: pure combat API, ordered actions, turn/status lifetime, temporary evolution and outcomes.
- combos.rs / evolution_state.rs: recipe tracking and explicit evolution progress; combat.rs retains ordered resolution.
- card_text.rs / card_view.rs: typed damage wording and cached card bindings shared by hand, choices and piles.
- presentation.rs: scene/input/event coordination; hand_ui.rs, actor_view.rs, battle_effects.rs and energy_ui.rs own their presentation state.
- card_grid.rs / ui_common.rs: shared grid geometry and control construction; no dependency on the presentation coordinator.
- diagnostics.rs / engine_logger.rs: local diagnostics, without changing RNG or combat.

Tests belong to rust/tests. Godot scene checks use the test-harness feature; delivery builds must omit it. The current fixed-seed balance comparison is examples/evolution_balance.rs. The older balance_probe example was retired during cleanup.

See [代码架构](../docs/代码架构.md) for current ownership boundaries and compatibility notes. The refactor_contract integration test preserves recorded public state, card wording and event order from the pre-refactor implementation; do not regenerate its expected values to make a structural refactor pass.

Run ../tools/verify_demo.ps1 from PowerShell for the full checks; -Render adds screenshots. The script restores the normal DLL on successful completion. No reference package or asset generator is required to build or run this project. See the root README and docs/项目维护.md for the directory and backup policy.
