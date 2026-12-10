extends SceneTree
# Public model/UI checks, not injected mouse acceptance.
var main: Node
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    call_deferred("verify")
func finish_action():
    for _i in range(120):
        main.test_advance(0.05)
        if not main.test_snapshot().tutorial_playing:return
    assert(false,"Tutorial action did not settle")
func verify():
    var stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    for _step in range(12):
        var s=main.test_snapshot()
        main.test_advance(120.0)
        assert(main.test_snapshot()==s)
        if s.tutorial_expected>=0:
            for c in s.hand:
                if c.kind==s.tutorial_expected:
                    assert(main.test_play(c.id,c.target));break
            finish_action()
        elif s.tutorial_end:
            main.on_end_turn();finish_action()
        else:assert(false,"Unexpected tutorial step")
    assert(main.test_snapshot().tutorial==12)
    main.test_advance(3.0)
    assert(main.test_snapshot().tutorial==-1)
    assert(main.test_snapshot().hp==60 and main.test_snapshot().boss_hp==320)
    assert(not stage.has_node("ComboProgress"))
    assert(not stage.get_node("DebugPlayArea").visible)
    main.on_draw_pile();main.test_advance(0.05)
    assert(stage.get_node("PileInspector").visible)
    var count=main.test_snapshot().hand.size()
    stage.get_node("PileInspector/Panel/Scroll").scroll_vertical=400
    main.test_advance(0.05)
    main.on_pile_close();main.test_advance(0.05)
    assert(not stage.get_node("PileInspector").visible)
    assert(main.test_snapshot().hand.size()==count)
    main.test_opening_for(0)
    for kind in [12,7,0,3,1]:
        for c in main.test_snapshot().hand:
            if c.kind==kind:assert(main.test_play(c.id,c.target));break
        main.test_advance(0.85)
    assert(main.test_snapshot().ultimate)
    main.on_end_turn()
    main.test_advance(3.0)
    assert(main.test_snapshot().turn==1)
    assert(main.test_snapshot().boss_hp==24)
    assert(not stage.has_node("ComboProgress"))
    main.test_opening_for(1)
    for c in main.test_snapshot().hand:
        if c.kind==9:assert(main.test_play(c.id,c.target));break
    main.test_advance(1.0)
    assert(stage.get_node("CardChoice").visible)
    main.on_choice_pick(0);main.test_advance(0.05)
    assert(stage.get_node("CardChoice/Panel/Scroll/Grid/Option0/Preview/CardContainer/Highlight").visible)
    assert(stage.get_node("CardChoice/Panel/Scroll/Grid/Option0").modulate==Color.WHITE)
    main.on_choice_confirm();main.test_advance(1.0)
    assert(not stage.get_node("CardChoice").visible)
    print("OPENING_SMOKE_PASS tutorial=continuous combos=2 hidden_combo_ui=true piles=true choices=true")
    main.queue_free()
    await process_frame
    # Scene/API checks can submit all lessons far faster than real input. Allow
    # the native mixing thread to drain stopped voices before engine shutdown,
    # including on a freshly built, busy validation host.
    await create_timer(0.5).timeout
    quit()
