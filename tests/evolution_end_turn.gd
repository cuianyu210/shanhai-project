extends SceneTree
# Use the checked runtime model, not the unguarded test_duel_start scenario.
# Drive the end-turn button twice on each available turn at the real 60 Hz cadence.
func _initialize():
    call_deferred("verify")

func verify():
    var main = load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene = main
    main.test_skip_tutorial()
    var button = main.get_node("StageLayer/CombatRoom/CombatUi/EndTurnButton")
    var previous_turn := 0
    var observed_second_stage := false
    var saw_transform := false
    for frame in 4800:
        await process_frame
        if not is_instance_valid(button):
            break
        var state = JSON.parse_string(main.test_duel_state())
        assert(state != null)
        if state.evolution_remaining > 0:
            saw_transform = true
        if state.stage == "zheng.two":
            assert(not state.evolving and state.evolution_remaining == 0)
            if not observed_second_stage:
                assert(state.turn == 9 and state.zones.hand.size() == 5)
                assert(state.ally.spirit == 3 and state.ally.status.invulnerable)
                observed_second_stage = true
        if button.disabled or state.closing != null:
            continue
        assert(state.turn == previous_turn + 1)
        previous_turn = state.turn
        button.pressed.emit()
        assert(button.disabled)
        button.pressed.emit()
    assert(saw_transform and observed_second_stage and previous_turn >= 10)
    assert(main.test_world_state() != "")
    var world = JSON.parse_string(main.test_world_state())
    assert(world.branch == "Nightmare" and world.map == "inn")
    assert(main.has_node("StageLayer/Tanggu/inn/hero"))
    print("EVOLUTION_END_TURN_PASS seed=", OS.get_environment("SHANHAI_SEED"), " turns=", previous_turn)
    main.queue_free()
    await process_frame
    quit()
