extends SceneTree
# Scene/API and rendered layout checks, not physical mouse acceptance.
var main:Node
var hud:Control
var stage:Control
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    hud=main.get_node("StageLayer/CombatRoom/CombatUi")
    stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    call_deferred("verify")
func settle():
    for _i in range(8):
        main.test_advance(0.05)
        await process_frame
func shot(label:String):
    if OS.get_environment("SHANHAI_ENERGY_CHOICE_CAPTURE")!="1":return
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/energy_choice")
    root.get_texture().get_image().save_png("res://output/energy_choice/"+label+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")
func play(kind:int):
    for c in main.test_snapshot().hand:
        if c.kind==kind:
            assert(main.test_play(c.id,c.target))
            main.test_advance(0.85)
            return
    assert(false,"Missing card")
func check_choice_spacing(choice:Control):
    var panel=choice.get_node("Panel")
    var scroll=panel.get_node("Scroll")
    var title=panel.get_node("Title")
    var confirm=panel.get_node("Confirm")
    assert(scroll.position.y>=title.position.y+title.size.y+12.0)
    assert(confirm.position.y>=scroll.position.y+scroll.size.y+12.0)
    assert(not scroll.get_v_scroll_bar().get_global_rect().intersects(confirm.get_global_rect()))
    assert(Rect2(Vector2.ZERO,panel.size).encloses(confirm.get_rect()))
func verify():
    main.set_process(false)
    main.test_opening_for(0)
    await settle()
    var energy=hud.get_node_or_null("EnergyDisplay")
    if energy==null:
        push_error("Energy needs a recognizable graphic beside the hand")
        quit(1)
        return
    var number=energy.get_node("EnergyCounter")
    if energy.has_node("Caption"):
        push_error("Energy must communicate through its graphic, not a permanent text caption")
        quit(1)
        return
    var orb=energy.get_node("Icon")
    var cost=hud.get_node("HandAnchor").get_children().filter(func(c):return String(c.name).begins_with("HandCard"))[0].get_node("CardContainer/EnergyIcon")
    assert(orb.texture.resource_path==cost.texture.resource_path,"HUD energy and card costs must use the same graphic")
    assert(energy.tooltip_text.is_empty())
    assert(number.text=="3" and number.get_theme_font_size("font_size")>=40)
    assert(not energy.get_global_rect().intersects(hud.get_node("DrawPileButton").get_global_rect()))
    assert(energy.get_global_rect().end.x<hud.get_node("HandAnchor").global_position.x)
    await shot("energy_full")
    play(1); play(0)
    main.test_advance(0.05)
    assert(number.text=="0")
    assert(orb.modulate.r<0.6,"Empty energy is visibly dark")
    var sweep=main.test_snapshot().hand.filter(func(c):return c.kind==3)[0]
    main.test_ui_submit(sweep.id,sweep.target)
    main.test_advance(0.05)
    assert(JSON.parse_string(main.test_ui_state()).energy_feedback>0)
    await shot("energy_empty")
    play(12)
    main.test_advance(0.05)
    assert(number.text=="2")
    assert(orb.modulate.r>0.9,"Recovered energy lights up again")
    main.test_opening_for(0); await settle(); play(12); main.test_advance(0.05)
    assert(number.text=="5","Temporary energy is not capped to three in the HUD")
    await shot("energy_five")
    main.test_opening_for(1);await settle();play(9);await settle()
    var choice=stage.get_node("CardChoice")
    var glows=hud.get_node("HandAnchor").find_children("PlayableGlow","TextureRect",true,false)
    assert(glows.size()>=main.test_snapshot().hand.size())
    for glow in glows:
        assert(not glow.visible,"Cards covered by a modal choice must not glow as playable")
    var grid=choice.get_node_or_null("Panel/Scroll/Grid")
    if grid==null:
        push_error("Choice must show all candidates in a scrollable grid")
        quit(1)
        return
    assert(grid.get_child_count()==3)
    check_choice_spacing(choice)
    assert(not main.has_method("on_choice_next") and not main.has_method("on_choice_previous"))
    assert(choice.get_node("Panel/Confirm").disabled)
    var before=main.test_snapshot()
    grid.get_child(1).emit_signal("pressed")
    await settle()
    assert(main.test_snapshot()==before,"Selecting highlights a card without spending twice")
    assert(grid.get_child(1).get_node("Preview/CardContainer/Highlight").visible)
    assert(grid.get_child(1).modulate==Color.WHITE)
    await shot("scry")
    main.on_choice_confirm();main.test_advance(1.0)
    assert(not choice.visible)
    # Build ten real hand cards, then select among nine exhaust candidates.
    main.test_opening_for(6);await settle();play(14)
    main.on_end_turn();main.test_advance(2.0)
    play(11)
    assert(main.test_snapshot().hand.size()==10)
    await settle()
    await shot("energy_full_hand")
    for card in hud.get_node("HandAnchor").get_children():
        if String(card.name).begins_with("HandCard"):
            var icon=card.get_node("CardContainer/EnergyIcon")
            var icon_bounds=icon.get_global_transform()*Rect2(Vector2.ZERO,icon.size)
            assert(not icon_bounds.intersects(energy.get_global_rect()),"Full hand must not cover the energy display")
    play(13);await settle()
    assert(main.test_snapshot().choices.size()==9 and grid.get_child_count()==9)
    assert(grid.get_child(5).position.y>grid.get_child(0).position.y)
    var scroll=choice.get_node("Panel/Scroll")
    var bar=scroll.get_v_scroll_bar()
    check_choice_spacing(choice)
    assert(not scroll.get_h_scroll_bar().visible)
    var confirm_position=choice.get_node("Panel/Confirm").global_position
    before=main.test_snapshot()
    if bar.max_value>bar.page:
        var wheel=InputEventMouseButton.new()
        wheel.button_index=MOUSE_BUTTON_WHEEL_DOWN
        wheel.pressed=true
        wheel.position=scroll.get_global_transform_with_canvas()*Vector2(100,100)
        wheel.global_position=wheel.position
        root.push_input(wheel,true)
        await settle()
        assert(scroll.scroll_vertical>0,"Wheel events over option buttons must reach the scroll container")
    scroll.scroll_vertical=int(bar.max_value)
    await settle()
    var selected=before.choices[7].id
    grid.get_child(7).emit_signal("pressed")
    await settle()
    assert(main.test_snapshot()==before)
    assert(grid.get_child(7).get_node("Preview/CardContainer/Highlight").visible)
    assert(choice.get_node("Panel/Confirm").global_position==confirm_position)
    await shot("exhaust_grid")
    main.on_settings();await settle();main.on_choice_confirm()
    assert(main.test_snapshot()==before)
    main.on_settings();await settle()
    assert(grid.get_child(7).get_node("Preview/CardContainer/Highlight").visible)
    scroll.scroll_vertical=0;await settle()
    assert(grid.get_child(7).get_node("Preview/CardContainer/Highlight").visible)
    main.on_choice_confirm();main.test_advance(1.0)
    assert(not choice.visible and main.test_snapshot().choice_id==-1)
    assert(not main.test_snapshot().hand.any(func(c):return c.id==selected))
    assert(main.test_snapshot().exhausted==2 and main.test_snapshot().hand.size()==8)
    assert(main.test_snapshot().available==2,"Paid selection must not charge a second time")
    main.test_opening_for(1);await settle();play(9);await settle()
    assert(grid.get_child_count()==3 and scroll.scroll_vertical==0)
    assert(choice.get_node("Panel/Confirm").disabled,"Fresh request must not inherit a selection")
    print("ENERGY_CHOICE_PASS energy=true grid=true")
    main.queue_free()
    await process_frame
    await create_timer(0.5).timeout
    quit()
