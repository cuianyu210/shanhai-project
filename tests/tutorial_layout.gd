extends SceneTree
# Scene/API checks and rendered screenshots; not OS mouse acceptance.
var main: Node
var stage: Control
var hud: Control

func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    hud=main.get_node("StageLayer/CombatRoom/CombatUi")
    call_deferred("verify")

func settle():
    for _i in range(5): await process_frame

func ui_state(): return JSON.parse_string(main.test_ui_state())

func check_layout():
    assert(not main.has_method("on_motion_toggle"),"Effect-mode control must be removed")
    assert(not stage.get_parent().find_child("MotionToggle",true,false),"Effect-mode button must be removed")
    assert(not hud.get_node("PhasePanel").visible)
    assert(not hud.get_node("HandCaption").visible)
    assert(not stage.has_node("Settings"))
    assert(not stage.has_node("TutorialPanel"))
    assert(not stage.has_node("TutorialActions"))
    for method in ["on_practice_combo","on_practice_ultimate","on_tutorial_skip"]:
        assert(not main.has_method(method),"Old branch/skip entry still exported")
    var overlay=stage.get_parent().get_node("SettingsOverlay")
    if overlay.visible:
        var panel=overlay.get_node("SettingsPanel")
        assert(root.get_visible_rect().encloses(panel.get_global_rect()))
        var previous: Rect2
        for name in ["Title","MusicRow","EffectsRow","Resume"]:
            var bounds=panel.find_child(name,true,false).get_global_rect()
            assert(panel.get_global_rect().encloses(bounds),"Setting outside panel")
            assert(not previous.intersects(bounds),"Settings controls overlap")
            previous=bounds

func check_drag_permission(s):
    var before=main.test_snapshot()
    for c in s.hand:
        var allowed=(s.tutorial<0 or c.kind==s.tutorial_expected) and not s.tutorial_playing
        assert(main.test_begin_card_drag(c.id)==allowed,"Wrong card can be picked up")
        main.test_cancel_card_drag()
    assert(main.test_snapshot()==before,"Drag permission changes combat")

func capture(label:String):
    if OS.get_environment("SHANHAI_TUTORIAL_CAPTURE")!="1":return
    DirAccess.make_dir_recursive_absolute("res://output/demo")
    await RenderingServer.frame_post_draw
    root.get_texture().get_image().save_png("res://output/demo/tutorial_"+label+"_"+str(root.size.x)+"x"+str(root.size.y)+".png")

func escape(pressed:bool=true,echo:bool=false):
    var key=InputEventKey.new()
    key.keycode=KEY_ESCAPE
    key.pressed=pressed
    key.echo=echo
    Input.parse_input_event(key)
    await settle()
    main.test_advance(0.01)
    await settle()

func play_expected():
    var s=main.test_snapshot()
    for c in s.hand:
        if c.kind==s.tutorial_expected:
            assert(main.test_play(c.id,c.target))
            check_drag_permission(main.test_snapshot())
            finish_action()
            return
    assert(false,"Missing tutorial card")

func finish_action():
    for _i in range(120):
        main.test_advance(0.05)
        if not main.test_snapshot().tutorial_playing:return
    assert(false,"Tutorial action did not settle")

func verify():
    var music=stage.get_node("BattleMusic")
    assert(music.stream!=null and music.playing,"Battle music must start with the tutorial")
    var music_stream=music.stream
    assert(music_stream.loop and music_stream.get_length()>90.)
    for cue in ["hit","heavy","tail","horn"]:
        for suffix in ["","_2","_3"]:
            assert(load("res://audio/feedback/"+cue+suffix+".wav").get_length()>0.1)
    var last_hp=180
    for step in range(12):
        main.test_advance(0.1)
        await settle()
        var s=main.test_snapshot()
        assert(s.tutorial==step,"Tutorial requires a branch or extra confirmation")
        assert(s.boss_hp<=last_hp,"Health reset between lessons")
        last_hp=s.boss_hp
        check_layout()
        assert(stage.get_node("TutorialGesture").visible)
        await capture("continuous_step"+str(step))
        check_drag_permission(s)
        if s.tutorial_end:
            main.on_end_turn();finish_action()
        else: play_expected()
    var ending=main.test_snapshot()
    assert(ending.tutorial==12 and ending.boss_hp==0 and ending.tutorial_finish_ms>0)
    assert(ui_state().boss_animation=="defeat","Tutorial final hit must show defeat before the transition")
    check_drag_permission(ending)
    assert(not stage.get_node("TutorialGesture").visible)
    await capture("continuous_last_hit")
    main.test_advance(1.7)
    await settle()
    await capture("continuous_transition")
    var music_cursor=music.get_playback_position()
    main.test_advance(0.5)
    await settle()
    assert(music.get_playback_position()>=music_cursor,"Tutorial transition restarted music")
    assert(music.playing and music.stream==music_stream,"Tutorial transition must preserve music")
    var formal=main.test_snapshot()
    assert(formal.tutorial==-1 and formal.turn==1)
    assert(formal.hp==60 and formal.boss_hp==320 and formal.spirit==3)
    assert(formal.hand.size()==5 and formal.exhausted==0 and formal.retain==0)
    assert(formal.combo_count==0 and not formal.combo_used and not formal.ultimate)
    assert(not stage.get_node("TutorialGesture").visible)
    assert(not stage.get_node("TutorialDragPath").visible)
    assert(ui_state().ending==null)
    for i in range(12):
        assert(stage.get_node("FeedbackVoice"+str(i)).stream==null,"Tutorial audio must be released before formal combat")
    check_layout()
    await capture("continuous_formal")
    # Esc goes through the real Godot input dispatch. Release/repeat must not toggle.
    var s=main.test_snapshot()
    assert(main.test_begin_card_drag(s.hand[0].id))
    await escape()
    assert(ui_state().settings_open and ui_state().pressed_card==null)
    assert(not main.test_begin_card_drag(s.hand[0].id))
    var before=main.test_snapshot()
    main.on_end_turn();main.on_draw_pile()
    main.test_ui_submit(s.hand[0].id,s.hand[0].target)
    assert(main.test_snapshot()==before)
    assert(not stage.get_node("PileInspector").visible)
    await escape(true,true)
    await escape(false)
    assert(ui_state().settings_open)
    var panel=stage.get_parent().get_node("SettingsOverlay/SettingsPanel")
    var bgm=panel.find_child("MusicVolume",true,false)
    var effects=panel.find_child("EffectsVolume",true,false)
    assert(bgm is HSlider and effects is HSlider,"Separate volume sliders required")
    var mb=AudioServer.get_bus_index("Music")
    var sb=AudioServer.get_bus_index("SFX")
    var ui=AudioServer.get_bus_index("UI")
    assert(bgm.value==60 and effects.value==60)
    var music_db=AudioServer.get_bus_volume_db(mb)
    effects.value=23
    assert(AudioServer.get_bus_volume_db(sb)<music_db)
    assert(AudioServer.get_bus_volume_db(sb)==AudioServer.get_bus_volume_db(ui))
    assert(AudioServer.get_bus_volume_db(mb)==music_db)
    assert(panel.find_child("EffectsPercent",true,false).text=="23%")
    bgm.value=0
    assert(AudioServer.is_bus_mute(mb) and not AudioServer.is_bus_mute(sb))
    assert(music.playing,"Muted music must retain playback")
    var muted_cursor=music.get_playback_position()
    await create_timer(0.15).timeout
    assert(music.get_playback_position()>muted_cursor,"Mute must preserve advancing playback")
    bgm.value=87
    effects.value=0
    assert(AudioServer.is_bus_mute(sb) and AudioServer.is_bus_mute(ui))
    assert(not AudioServer.is_bus_mute(mb) and AudioServer.get_bus_volume_db(mb)>music_db)
    assert(panel.find_child("MusicPercent",true,false).text=="87%")
    effects.value=100
    assert(not AudioServer.is_bus_mute(sb) and not AudioServer.is_bus_mute(ui))
    assert(main.test_snapshot()==before,"Settings mutate combat")
    check_layout()
    await capture("settings")
    await escape()
    assert(not ui_state().settings_open)
    main.test_opening_for(0);main.test_advance(0.5)
    # Invalid target and insufficient energy: unchanged model, local card/energy feedback.
    var sweep
    var claw
    for c in main.test_snapshot().hand:
        if c.kind==3:sweep=c
        if c.kind==0:claw=c
    before=main.test_snapshot()
    main.test_ui_submit(claw.id,0)
    assert(main.test_snapshot()==before)
    assert(ui_state().rejected_card==claw.id)
    main.test_advance(0.05)
    await capture("invalid_target")
    for kind in [7,0,1]:
        for c in main.test_snapshot().hand:
            if c.kind==kind:assert(main.test_play(c.id,c.target));break
        main.test_advance(0.85)
    before=main.test_snapshot()
    main.test_ui_submit(sweep.id,sweep.target)
    assert(main.test_snapshot()==before)
    assert(ui_state().energy_feedback>0 and ui_state().rejected_card==sweep.id)
    main.test_advance(0.05)
    await capture("energy_feedback")
    main.test_opening_for(0);main.test_advance(0.5)
    for c in main.test_snapshot().hand:
        if c.kind==7:assert(main.test_play(c.id,c.target));break
    main.test_advance(0.85)
    assert(main.test_snapshot().combo_count==1)
    await escape()
    main.test_advance(5.0)
    assert(main.test_snapshot().combo_count==0,"Settings freeze formal combo clock")
    await escape()
    # A paid choice survives opening settings; controls underneath are inert.
    main.test_opening_for(1);main.test_advance(0.5)
    for c in main.test_snapshot().hand:
        if c.kind==9:assert(main.test_play(c.id,c.target));break
    main.test_advance(1.0)
    main.on_choice_pick(0)
    before=main.test_snapshot()
    await escape()
    main.on_choice_confirm();main.on_choice_pick(1)
    assert(main.test_snapshot()==before)
    main.on_settings();main.on_choice_confirm();main.test_advance(1.0)
    assert(main.test_snapshot().choice_id==-1)
    print("TUTORIAL_LAYOUT_PASS ",root.size," continuous_tutorial=true esc_input=true visual_feedback=true")
    main.queue_free()
    await process_frame
    # Let the audio mixer release stopped streams before tearing down the engine.
    await create_timer(0.5).timeout
    quit()
