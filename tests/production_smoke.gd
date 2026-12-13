extends SceneTree
func _initialize():
    call_deferred("verify")
func verify():
    var main=load("res://Main.tscn").instantiate()
    root.add_child(main)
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
    assert(music.playing and music.stream.loop)
    assert(music.stream.resource_path=="res://audio/music/tanggu_wind.ogg", "Expected the selected dizi score")
    print("MUSIC_ARRANGEMENT ",music.stream.resource_path)
    assert(is_equal_approx(music.stream.loop_offset, 11.52))
    assert(music.get_playback_position()<music.stream.loop_offset, "Startup must play the intro")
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
    var loop_start=music.stream.loop_offset
    music.seek(music.stream.get_length()-0.12)
    var wrapped=false
    for _frame in range(60):
        await create_timer(0.01).timeout
        var cursor=music.get_playback_position()
        if cursor>=loop_start-0.05 and cursor<loop_start+0.75:
            wrapped=true
            break
    assert(music.playing and wrapped, "EOF must return to the theme and skip the one-time intro")
    print("PRODUCTION_SMOKE_PASS no_test_controls=true music_intro_once=true")
    main.queue_free()
    await process_frame
    # Let the audio mixer release stopped streams before tearing down the engine.
    await create_timer(0.5).timeout
    quit()
