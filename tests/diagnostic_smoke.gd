extends SceneTree
# Diagnostic integration probe. Sends ordinary public commands; does not inject mouse input.
var main: Node
func _initialize():
    call_deferred("verify")
func verify():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    assert(main.has_method("test_play"))
    main.test_skip_tutorial()
    push_warning("SHANHAI_DIAGNOSTIC_WARNING_PROBE")
    if OS.get_environment("SHANHAI_DIAGNOSTIC_ERROR_PROBE") == "1":
        push_error("SHANHAI_DIAGNOSTIC_ERROR_PROBE")
    assert(not main.test_play(1,0)) # Enemy attack aimed at ally: intentional rejection.
    assert(main.test_play(1,1))
    main.test_advance(2.0)
    assert(main.test_snapshot().boss_hp==314)
    main.on_end_turn()
    main.test_advance(2.0)
    assert(main.test_snapshot().turn==2)
    for i in range(3): await process_frame
    print("DIAGNOSTIC_SCENE_PASS")
    main.queue_free()
    await process_frame
    # The native audio mixer releases stopped streams asynchronously.
    # Match the other fast scene probes before shutting the engine down.
    await create_timer(0.5).timeout
    quit()
