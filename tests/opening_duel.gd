extends SceneTree
# New production battle flow. Generated inputs are not physical-input acceptance.
var main: Node
var room: Control
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    room=main.get_node("StageLayer/CombatRoom")
    call_deferred("verify")
func step(seconds: float):
    var left=seconds
    while left>0.0001:
        var dt=minf(left,0.05)
        main.test_advance(dt)
        # The model is advanced explicitly; advance presentation clips as well.
        for actor_name in ["zheng","jinwu"]:
            var animator=room.get_node("CombatSceneContainer/"+actor_name+"/Animator")
            animator.advance(dt)
        left-=dt
    await process_frame
func state():
    return JSON.parse_string(main.test_duel_state())
func shot(label: String):
    if OS.get_environment("SHANHAI_DUEL_CAPTURE")!="1": return
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/duel")
    root.get_texture().get_image().save_png("res://output/duel/"+label+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")
func verify_music_exit(music: AudioStreamPlayer):
    for _tick in range(20):
        if state().closing!=null: break
        await step(0.05)
    assert(state().closing!=null and music.playing)
    var bus=AudioServer.get_bus_index("Music")
    var gain=AudioServer.get_bus_volume_db(bus)
    var muted=AudioServer.is_bus_mute(bus)
    var track=weakref(music.stream)
    var initial=music.volume_linear
    await step(0.15)
    assert(music.playing and music.volume_linear>0.0 and music.volume_linear<initial*0.75,
        "BGM must fade during the first closing animation")
    await step(0.25)
    assert(not music.playing and music.volume_linear==0.0 and music.stream==null,
        "BGM must reach zero and release its stream within 400 ms")
    # Let the audio thread finish its current mix before checking ownership.
    for _tick in range(50):
        if track.get_ref()==null: break
        await create_timer(0.02).timeout
    assert(track.get_ref()==null,"The finished battle must not retain the Ogg resource")
    assert(AudioServer.get_bus_volume_db(bus)==gain and AudioServer.is_bus_mute(bus)==muted)
    print("MUSIC_RELEASE_PASS ",state().closing.phase," muted=",muted)
func verify():
    var music=room.get_node("CombatSceneContainer/BattleMusic")
    assert(music.playing and music.stream.loop)
    var stream=weakref(music.stream)
    var enemy=room.get_node("CombatSceneContainer/jinwu")
    assert(enemy.scene_file_path=="res://scenes/creatures/jinwu_final.tscn")
    await step(1.)
    await shot("tutorial-step0")
    # Exercise the production tutorial transition before using scenario fixtures.
    for _lesson in range(12):
        await step(0.1)
        await shot("tutorial-step"+str(_lesson))
        var lesson=main.test_snapshot()
        assert(lesson.tutorial>=0)
        if lesson.tutorial_expected>=0:
            for card in lesson.hand:
                if card.kind==lesson.tutorial_expected:
                    assert(main.test_play(card.id,card.target))
                    break
        else:
            main.on_end_turn()
        for _tick in range(150):
            main.test_advance(0.05)
            if not main.test_snapshot().tutorial_playing: break
        assert(room.get_node("CombatSceneContainer/jinwu")==enemy,
            "Tutorial HP phases must keep the same terminal growth-form actor")
    await step(3.)
    assert(music.playing and music.stream==stream.get_ref(),"Production tutorial must preserve the shared music")
    assert(state().stage=="zheng.one")
    assert(state().enemy_stage=="jinwu.final")
    assert(state().ally.health==60 and state().enemy.health==320)
    assert(room.get_node("CombatSceneContainer/jinwu")==enemy,
        "Entering formal combat must not swap an old tutorial actor for the final form")
    main.test_duel_start(0)
    main.test_set_pointer(Vector2(-5000,-5000))
    await step(1.)
    assert(state().stage=="zheng.one")
    assert(main.test_snapshot().hand.size()==5)
    assert(room.get_node("CombatSceneContainer/jinwu/Animator").has_animation("sunfire"))
    main.on_move_list()
    var panel=room.get_node("MoveListOverlay/Panel")
    for i in range(6): assert(panel.has_node("ContentRow"+str(i)))
    await shot("stage-one-recipes")
    main.on_move_list()
    await shot("stage-one")
    # Real paid scry in the content runtime must show the same painted faces.
    for card in main.test_snapshot().hand:
        if card.kind==1009:
            assert(main.test_play(card.id,card.target))
            await step(0.45)
            assert(room.get_node("CombatSceneContainer/CardChoice").visible)
            assert(room.get_node("CombatSceneContainer/CardChoice/Panel/Title").text.begins_with("窥探 ·"))
            for portrait in room.get_node("CombatSceneContainer/CardChoice").find_children("Portrait","TextureRect",true,false):
                assert(portrait.texture.resource_path.begins_with("res://images/cards/duel/stage1/"))
            await shot("stage-one-choice")
            main.on_choice_pick(0)
            main.on_choice_confirm()
            await step(0.7)
            break
    main.test_duel_start(1)
    await step(1.)
    assert(state().stage=="zheng.two")
    assert(main.test_snapshot().draw_pile.size()==15)
    main.on_move_list()
    assert(panel.get_node("ContentRow0/Name").text=="衔锋裂骨")
    await shot("stage-two-recipes")
    main.on_move_list()
    await shot("stage-two")
    var selected=main.test_snapshot().hand[2].id
    main.test_hover_card(selected,0.5)
    await shot("stage-two-enlarged")
    main.test_set_pointer(Vector2(-5000,-5000))
    await step(0.4)
    main.on_draw_pile()
    await step(0.1)
    await shot("stage-two-pile")
    main.on_pile_close()
    main.test_duel_start(2)
    await step(1.)
    var volume=room.get_node("SettingsOverlay").find_child("MusicVolume",true,false)
    assert(volume is HSlider)
    main.on_settings()
    volume.value=37
    main.on_settings()
    var music_bus=AudioServer.get_bus_index("Music")
    var selected_db=AudioServer.get_bus_volume_db(music_bus)
    assert(not AudioServer.is_bus_mute(music_bus) and selected_db < -8.0)
    var hand=main.test_snapshot().hand
    var found=false
    for card in hand:
        if card.kind==1000:
            assert(main.test_play(card.id,card.target))
            found=true
            break
    assert(found)
    await verify_music_exit(music)
    assert(state().closing.phase=="EnemyUltimate")
    main.on_end_turn()
    main.on_draw_pile()
    main.on_move_list()
    main.on_settings()
    assert(not room.get_node("MoveListOverlay").visible)
    assert(not room.get_node("SettingsOverlay").visible)
    await shot("enemy-final-ultimate")
    await step(2.2)
    assert(not music.playing and music.stream==null)
    var clash_voices=room.get_node("CombatSceneContainer").find_children("FeedbackVoice*","AudioStreamPlayer",false,false)
    assert(clash_voices.any(func(voice):return voice.stream!=null and voice.stream.resource_path.ends_with("/ultimate.wav")),
        "Clash sound must still be available after the music stops")
    await shot("ultimate-clash")
    await step(4.2)
    assert(state().closing.phase=="Regression")
    var cub_animator=room.get_node("CombatSceneContainer/zheng/Animator")
    assert(cub_animator.current_animation=="defeat",
        "Regression must keep the cub collapsed instead of recovering from a hit")
    await shot("regression-cub")
    await step(5.)
    assert(state().closing.phase=="Black")
    assert(state().result=="Victory")
    assert(not music.playing and music.stream==null and music.volume_linear==0.0)
    for i in range(12):
        assert(room.get_node("CombatSceneContainer/FeedbackVoice"+str(i)).stream==null)
    for label in main.find_children("EndText","Label",true,false):
        assert(not label.visible)
    await shot("victory-black")
    var frozen=main.test_duel_state()
    await step(5.)
    assert(main.test_duel_state()==frozen)
    main.test_duel_start(3)
    await step(1.)
    assert(music.playing and music.stream.loop and music.volume_linear>0.0)
    assert(volume.value==37 and AudioServer.get_bus_volume_db(music_bus)==selected_db)
    main.on_settings()
    volume.value=0
    main.on_settings()
    assert(AudioServer.is_bus_mute(music_bus))
    main.on_end_turn()
    await verify_music_exit(music)
    assert(state().closing.phase=="Fallen")
    await shot("fallen")
    await step(4.)
    assert(state().closing.phase=="Black")
    assert(state().result=="Defeat")
    assert(not music.playing and music.stream==null and music.volume_linear==0.0)
    assert(volume.value==0 and AudioServer.is_bus_mute(music_bus))
    await shot("defeat-black")
    print("OPENING_DUEL_PASS stage1 stage2 recipes finale regression nightmare blackout")
    quit()
