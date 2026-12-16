extends SceneTree
func _initialize():
    call_deferred("verify")
func verify():
    var main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    assert(not main.has_method("test_enter_village"))
    assert(not main.has_method("test_world_state"))
    assert(not main.has_method("test_duel_start"))
    assert(not main.has_method("test_duel_state"))
    assert(not main.has_method("test_play"), "Production DLL must not expose test controls")
    assert(not main.has_method("test_advance"))
    assert(not main.has_method("test_begin_card_drag"))
    assert(not main.has_method("test_cancel_card_drag"))
    assert(not main.has_method("test_hover_card"))
    assert(not main.has_method("test_set_pointer"))
    assert(not main.has_method("test_evolved_opening_for"))
    assert(not main.has_method("on_exhaust_pile"))
    assert(not main.has_method("on_pile_previous"))
    assert(not main.has_method("on_pile_next"))
    assert(not main.has_method("on_choice_previous"))
    assert(not main.has_method("on_choice_next"))
    assert(not main.get_node("StageLayer/CombatRoom/CombatSceneContainer").has_node("ExhaustPileButton"))
    for _i in range(3): await process_frame
    var stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    var music=stage.get_node("BattleMusic")
    var ak=Engine.get_singleton("Wwise")
    assert(ak.is_initialized() and music.get_meta("event")=="Play_Tanggu")
    var track=music.get_meta("playing_id")
    assert(track>0 and ak.get_source_play_position(track,false)<11520, "Startup must play the intro")
    var catalog=JSON.parse_string(FileAccess.get_file_as_string("res://content/opening.json"))
    var encounter=catalog.encounters.filter(func(e):return e.id=="opening.duel")[0]
    var enemy_stage=catalog.stages.filter(func(s):return s.id==encounter.enemy_stage)[0]
    var ally_stage=catalog.stages.filter(func(s):return s.id==encounter.ally_stage)[0]
    assert(stage.get_node("zheng").scene_file_path==ally_stage.presentation.scene)
    assert(stage.get_node("zheng").scene_file_path=="res://scenes/creatures/zheng_young.tscn")
    assert(stage.get_node("BgContainer/Background").scene_file_path=="res://scenes/backgrounds/tanggu_painted.tscn")
    assert(stage.get_node("BgContainer/Background/AmbientAnimation").is_playing())
    for portrait in main.find_children("Portrait","TextureRect",true,false):
        if "HandCard" in str(portrait.get_path()):
            assert(portrait.texture.resource_path.begins_with("res://images/cards/duel/stage1/"),
                "Production tutorial must use the same authored portraits as formal stage one")
    if OS.get_environment("SHANHAI_STARTUP_CAPTURE")=="1":
        await create_timer(1.0).timeout
        await RenderingServer.frame_post_draw
        DirAccess.make_dir_recursive_absolute("res://output/art-review")
        var label=OS.get_environment("SHANHAI_STARTUP_LABEL")
        root.get_texture().get_image().save_png("res://output/art-review/"+label+".png")
    assert(stage.get_node("jinwu").scene_file_path==enemy_stage.presentation.scene,
        "Normal startup must show the configured terminal Jinwu throughout the tutorial")
    var ui=main.get_node("StageLayer/CombatRoom/CombatUi")
    assert(not ui.get_node("EnergyDisplay").has_node("Caption"))
    assert(ui.get_node("EnergyDisplay/EnergyCounter").text=="3")
    assert(ui.get_node("HandAnchor").get_child_count()>=6)
    assert(ui.get_node("EndTurnButton").text=="结束回合")
    assert(ui.get_node("EndTurnButton").disabled)
    assert(not ui.get_node("PhasePanel").visible)
    assert(not ui.get_node("HandCaption").visible)
    assert(not main.has_method("test_ui_submit"))
    assert(not main.has_method("test_ui_state"))
    assert(not main.get_node("StageLayer/CombatRoom/CombatSceneContainer").has_node("TutorialActions"))
    for method in ["on_practice_combo","on_practice_ultimate","on_tutorial_skip","on_motion_toggle"]:
        assert(not main.has_method(method))
    assert(not main.get_node("StageLayer/CombatRoom/CombatSceneContainer/DebugPlayArea").visible)
    assert(main.get_node("StageLayer/CombatRoom/CombatSceneContainer/zheng/Animator").is_playing())
    assert(main.get_node("StageLayer/CombatRoom/CombatSceneContainer/jinwu/Animator").is_playing())
    if DisplayServer.get_name()=="headless":
        var emitter=stage.get_node("FeedbackVoice3")
        var events=JSON.parse_string(FileAccess.get_file_as_string(
            "res://Wwise/GeneratedSoundBanks/Windows/BattleEffects.json")).SoundBanksInfo.SoundBanks[0].Events
        assert(events.size()>=21)
        for event in events:
            var voice=ak.post_event(event.Name,emitter)
            assert(voice>0,event.Name)
            for tick in 4: ak.render_audio()
            assert(ak.get_source_play_position(voice,false)>0,event.Name)
            ak.stop_all(emitter)
        var last=ak.get_source_play_position(track,false)
        var loops=0
        for tick in 22000:
            ak.render_audio()
            var cursor=ak.get_source_play_position(track,false)
            if cursor<last:
                assert(last>=119020 and last<119040 and cursor==11520, "Wrong loop boundary")
                loops+=1
                if loops==2: break
            last=cursor
        assert(loops==2,"Wwise must skip the intro on each loop")
        print("WWISE_PLAYBACK_PASS effects=",events.size()," loops=",loops)
    main.queue_free()
    await process_frame
    for bank in ["BattleMusic.bnk","BattleEffects.bnk"]:
        assert(ak.load_bank(bank) and ak.unload_bank(bank),"Scene retained "+bank)
    print("PRODUCTION_SMOKE_PASS no_test_controls=true")
    quit()
