extends SceneTree
# Keyboard dispatch and modal/recipe checks; not physical keyboard acceptance.
var main:Node
var room:Control
var sheet:Control
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    room=main.get_node("StageLayer/CombatRoom")
    call_deferred("verify")
func key(code:int,pressed:bool=true,echo:bool=false):
    var event=InputEventKey.new()
    event.keycode=code
    event.pressed=pressed
    event.echo=echo
    Input.parse_input_event(event)
    await process_frame
    main.test_advance(0.01)
    await process_frame
func shot(label:String):
    if OS.get_environment("SHANHAI_MOVE_CAPTURE")!="1":return
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/move_list")
    root.get_texture().get_image().save_png("res://output/move_list/"+label+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")
func verify():
    main.test_advance(0.5)
    var before=main.test_snapshot()
    await key(KEY_F1)
    sheet=room.get_node_or_null("MoveListOverlay")
    if sheet==null or not sheet.visible:
        push_error("F1 must open the move list")
        quit(1)
        return
    assert(main.test_snapshot()==before,"Reading must not advance the waiting tutorial")
    assert(not main.test_begin_card_drag(before.hand[0].id))
    await key(KEY_F1,false)
    await key(KEY_F1,true,true)
    assert(sheet.visible,"Release and key repeat cannot toggle the sheet")
    await key(KEY_ESCAPE)
    assert(not sheet.visible and not room.get_node("SettingsOverlay").visible)
    main.test_skip_tutorial()
    main.test_opening_for(0)
    main.test_advance(0.5)
    var card=main.test_snapshot().hand[0]
    assert(main.test_begin_card_drag(card.id))
    await key(KEY_F1)
    assert(JSON.parse_string(main.test_ui_state()).pressed_card==null)
    before=main.test_snapshot()
    main.test_ui_submit(card.id,card.target)
    main.on_end_turn()
    main.on_draw_pile()
    main.test_advance(0.1)
    assert(main.test_snapshot()==before,"Move list blocks underlying card/end/pile commands")
    assert(not room.get_node("CombatSceneContainer/PileInspector").visible)
    var panel=sheet.get_node("Panel")
    var close=panel.get_node("Close")
    for path in ["Title","Stage","Rule","Row0","Row1","Row2","Row3"]:
        assert(not close.get_global_rect().intersects(panel.get_node(path).get_global_rect()))
    assert(panel.get_global_rect().size.x<=sheet.size.x)
    assert(panel.get_global_rect().size.y<=sheet.size.y)
    assert(panel.get_node("Row0/Name").text=="裂岳震魄")
    assert(panel.get_node("Row1/Name").text=="绝·五尾崩天")
    assert(panel.get_node("Row2/Name").text=="固元蓄势")
    assert(panel.get_node("Row3/Name").text=="裂隙震魂")
    assert(panel.get_node("Row1/Cost").text.contains("5"))
    assert(panel.get_node("Row0/Effect").text.contains("6 / 6 / 18"))
    await shot("stage1")
    await key(KEY_F1)
    main.test_evolved_opening_for(0)
    main.test_advance(0.5)
    await key(KEY_F1)
    assert(panel.get_node("Row0/Effect").text.contains("10 / 12 / 26"))
    assert(panel.get_node("Row1/Effect").text.contains("18 / 27 / 135"))
    assert(panel.get_node("Row2/Effect").text.contains("14"))
    await shot("stage2")
    await key(KEY_F1)
    main.on_settings()
    main.test_advance(0.05)
    await process_frame
    var settings=room.get_node("SettingsOverlay/SettingsPanel")
    var resume=settings.find_child("Resume",true,false)
    for name in ["MusicVolume","EffectsVolume"]:
        var slider=settings.find_child(name,true,false)
        assert(slider is HSlider and slider.size.x>=180)
        assert(not resume.get_global_rect().intersects(slider.get_global_rect()))
    assert(settings.get_global_rect().encloses(resume.get_global_rect()))
    await key(KEY_F1)
    assert(sheet.visible and not room.get_node("SettingsOverlay").visible)
    await key(KEY_ESCAPE)
    main.test_opening_for(1)
    for c in main.test_snapshot().hand:
        if c.kind==9:assert(main.test_play(c.id,c.target));break
    main.test_advance(1.0)
    main.on_choice_pick(0)
    var request=main.test_snapshot().choice_id
    await key(KEY_F1)
    main.on_choice_confirm()
    assert(main.test_snapshot().choice_id==request)
    await key(KEY_ESCAPE)
    main.on_choice_confirm()
    main.test_advance(1.0)
    assert(main.test_snapshot().choice_id==-1)
    main.test_opening_for(0)
    for c in main.test_snapshot().hand:
        if c.kind==7:assert(main.test_play(c.id,c.target));break
    main.test_advance(0.85)
    assert(main.test_snapshot().combo_count==1)
    await key(KEY_F1)
    main.test_advance(5.0)
    assert(main.test_snapshot().combo_count==0,"Reference sheet does not pause the formal combo clock")
    await key(KEY_F1)
    main.test_render_scenario(1)
    for c in main.test_snapshot().hand:
        if c.kind==0:assert(main.test_play(c.id,c.target));break
    await key(KEY_F1)
    main.test_advance(1.0)
    assert(main.test_snapshot().result==1 and not sheet.visible)
    await key(KEY_F1)
    assert(not sheet.visible,"The ending must not reopen battle reference")
    print("MOVE_LIST_PASS toggles=true blocks_input=true stage_effects=true committed_actions=true")
    main.queue_free()
    await process_frame
    await create_timer(0.5).timeout
    quit()
