extends SceneTree
var main:Node
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main);current_scene=main
    main.set_process(false);call_deferred("capture")
func shot(name:String):
    await process_frame
    await RenderingServer.frame_post_draw
    root.get_texture().get_image().save_png("res://output/demo/"+name+".png")
func play_kind(kind:int):
    for card in main.test_snapshot().hand:
        if card.kind==kind:
            assert(main.test_play(card.id,card.target));return
    assert(false,"Expected scenario card")
func advance(seconds:float):
    var remaining=seconds
    while remaining>0.000001:
        var dt=min(remaining,0.05)
        main.test_advance(dt);remaining-=dt
func capture():
    DirAccess.make_dir_recursive_absolute("res://output/demo")
    advance(0.5)
    await shot("revision_opening_"+str(root.size.x)+"x"+str(root.size.y))
    for _step in range(12):
        var s=main.test_snapshot()
        if s.tutorial_expected>=0:play_kind(s.tutorial_expected)
        elif s.tutorial_end:main.on_end_turn()
        else:assert(false,"Unexpected tutorial step")
        for _tick in range(120):
            main.test_advance(0.05)
            if not main.test_snapshot().tutorial_playing:break
    assert(main.test_snapshot().tutorial==12)
    if OS.get_environment("SHANHAI_CAPTURE")=="full":await shot("revision_tutorial_final")
    advance(2.2)
    assert(main.test_snapshot().tutorial==-1)
    await shot("revision_formal_"+str(root.size.x)+"x"+str(root.size.y))
    if OS.get_environment("SHANHAI_CAPTURE")=="full":
        main.on_draw_pile();advance(0.1);await shot("revision_draw_pile")
        main.on_pile_close();main.test_opening_for(1);advance(0.5)
        play_kind(9);advance(1.0);await shot("revision_scry")
        main.on_choice_pick(0);advance(0.1);await shot("revision_scry_selected")
        main.on_choice_confirm();advance(1.0)
        play_kind(15);advance(1.0);main.on_end_turn();advance(2.5)
        await shot("revision_retained_hand")
        main.test_opening_for(2);advance(0.5);play_kind(13);advance(1.0)
        main.on_choice_pick(0);advance(0.1);await shot("revision_exhaust")
        main.on_choice_confirm();advance(1.0)
        main.test_opening_for(0);advance(0.5)
        for kind in [7,0,1]:play_kind(kind);advance(0.85)
        advance(0.65);await shot("revision_normal_combo")
        main.test_opening_for(0);advance(0.5)
        for kind in [12,7,0,3,1]:play_kind(kind);advance(0.85)
        advance(0.65);await shot("revision_ultimate_first")
        advance(1.2);await shot("revision_ultimate_final")
        advance(1.0)
        main.test_render_scenario(61);advance(0.5)
        play_kind(0);advance(1.0);main.on_end_turn();advance(2.0)
        main.on_end_turn();advance(0.5);await shot("revision_boss_sunfire")
    print("OPENING_RENDER_PASS ",root.size)
    main.queue_free();await process_frame;await process_frame;quit()
