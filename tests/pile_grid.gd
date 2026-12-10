extends SceneTree
# Visible pile behavior through scene controls; not a physical mouse acceptance.
var main:Node
var stage:Control
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    call_deferred("verify")
func settle():
    for _i in range(6):
        main.test_advance(0.05)
        await process_frame
func shot(label:String):
    if OS.get_environment("SHANHAI_PILE_CAPTURE")!="1":return
    await process_frame
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/pile_grid")
    root.get_texture().get_image().save_png("res://output/pile_grid/"+label+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")
func check_header(panel:Control):
    var scroll=panel.get_node("Scroll")
    var close=panel.get_node("Close")
    assert(scroll.position.y>=close.position.y+close.size.y+12.0)
    assert(not scroll.get_global_rect().intersects(close.get_global_rect()))
    assert(not scroll.get_v_scroll_bar().get_global_rect().intersects(close.get_global_rect()))
    assert(Rect2(Vector2.ZERO,panel.size).encloses(close.get_rect()))
func verify():
    main.test_skip_tutorial()
    await settle()
    main.on_draw_pile()
    await settle()
    var hand=main.get_node("StageLayer/CombatRoom/CombatUi/HandAnchor")
    var glows=hand.find_children("PlayableGlow","TextureRect",true,false)
    assert(glows.size()>=main.test_snapshot().hand.size())
    for glow in glows:
        assert(not glow.visible,"Cards covered by a modal pile view must not glow as playable")
    var pile=stage.get_node("PileInspector")
    if pile.has_node("Title") or pile.has_node("Previous") or pile.has_node("Next"):
        push_error("Pile browsing must use a text-free scrolling grid, not title/paging controls")
        quit(1)
        return
    assert(not stage.has_node("ExhaustPileButton") and not stage.has_node("ExhaustedCount"))
    assert(not main.has_method("on_exhaust_pile"))
    assert(not main.has_method("on_pile_previous") and not main.has_method("on_pile_next"))
    var scroll=pile.get_node("Panel/Scroll")
    var close=pile.get_node("Panel/Close")
    if scroll.position.y<close.position.y+close.size.y+12.0:
        push_error("Pile scroll area must start below the actual close-button bounds with a gap")
        quit(1)
        return
    var grid=scroll.get_node("Grid")
    var before=main.test_snapshot()
    check_header(pile.get_node("Panel"))
    assert(grid.get_child_count()==15,"Every draw-pile card must exist, not just one page")
    var sorted=before.draw_pile.duplicate(true)
    sorted.sort_custom(func(a,b):return a.kind<b.kind or (a.kind==b.kind and a.id<b.id))
    for i in range(sorted.size()):
        assert(String(grid.get_child(i).name)=="Slot"+str(sorted[i].id),"Draw browsing must hide the actual draw order")
    assert(grid.columns>=4)
    assert(grid.get_child(grid.columns).position.y>grid.get_child(0).position.y)
    assert(scroll.clip_contents)
    var bar=scroll.get_v_scroll_bar()
    var overflow=grid.size.y>scroll.size.y
    assert(bar.visible==overflow)
    if overflow:assert(bar.max_value>bar.page)
    assert(not scroll.get_h_scroll_bar().visible)
    for cell in grid.get_children():
        var card=cell.get_node("Card")
        assert(not card.get_node("CardContainer/TitleLabel").text.is_empty())
        assert(not card.get_node("CardContainer/TypePlaque/TypeLabel").text.is_empty())
        assert(not card.get_node("CardContainer/DescriptionLabel").text.is_empty())
    assert(not main.test_begin_card_drag(before.hand[0].id))
    main.test_ui_submit(before.hand[0].id,before.hand[0].target)
    main.on_end_turn()
    assert(main.test_snapshot()==before)
    await shot("draw_top")
    if overflow:
        var wheel=InputEventMouseButton.new()
        wheel.button_index=MOUSE_BUTTON_WHEEL_DOWN
        wheel.pressed=true
        wheel.position=scroll.get_global_transform_with_canvas()*Vector2(100,100)
        wheel.global_position=wheel.position
        root.push_input(wheel,true)
        await settle()
        assert(scroll.scroll_vertical>0,"Wheel input over a card must reach its ScrollContainer")
    scroll.scroll_vertical=int(bar.max_value)
    await settle()
    if overflow:assert(scroll.scroll_vertical>0)
    var last=grid.get_child(grid.get_child_count()-1)
    assert(scroll.get_global_rect().intersects(last.get_global_rect()),"The last row must be reachable")
    assert(main.test_snapshot()==before,"Scrolling must not alter combat or card order")
    await shot("draw_bottom")
    check_header(pile.get_node("Panel"))
    close.emit_signal("pressed")
    await settle()
    assert(not pile.visible,"Close signal must still dismiss the pile after scrolling")
    main.on_discard_pile()
    await settle()
    assert(grid.get_child_count()==0)
    assert(scroll.scroll_vertical==0)
    assert(pile.get_node("Panel/Count").text=="0")
    check_header(pile.get_node("Panel"))
    await shot("discard_empty")
    main.on_pile_close()
    main.test_opening_for(0)
    await settle()
    for kind in [12,7,0,3,1]:
        for c in main.test_snapshot().hand:
            if c.kind==kind:
                assert(main.test_play(c.id,c.target))
                break
        main.test_advance(0.85)
    main.test_advance(3.0)
    assert(main.test_snapshot().exhausted==1,"Removing exhaust UI must preserve the exhaust mechanic")
    main.on_discard_pile()
    await settle()
    assert(grid.get_child_count()==4,"Exhausted cards must not appear in the discard pile")
    assert(pile.get_node("Panel/Count").text=="4")
    check_header(pile.get_node("Panel"))
    await shot("discard")
    assert(not stage.has_node("ExhaustPileButton"))
    var key=InputEventKey.new()
    key.keycode=KEY_ESCAPE
    key.pressed=true
    Input.parse_input_event(key)
    await settle()
    assert(not pile.visible,"Esc closes the pile before opening settings")
    assert(not stage.get_parent().get_node("SettingsOverlay").visible)
    # Viewing/scrolling cannot pause the four-second formal combo clock.
    main.test_opening_for(0)
    for c in main.test_snapshot().hand:
        if c.kind==7:assert(main.test_play(c.id,c.target));break
    main.test_advance(0.85)
    assert(main.test_snapshot().combo_count==1)
    main.on_draw_pile()
    main.test_advance(5.0)
    assert(main.test_snapshot().combo_count==0)
    main.on_pile_close()
    # Stage-two browsing uses the same upgraded card text as the hand.
    main.test_evolved_opening_for(0)
    await settle()
    main.on_draw_pile()
    await settle()
    assert(grid.get_child_count()==15)
    for c in main.test_snapshot().draw_pile:
        if c.kind==0:
            assert(grid.get_node("Slot"+str(c.id)+"/Card/CardContainer/DescriptionLabel").text.contains("9 点伤害"))
    await shot("evolved_draw")
    main.on_pile_close()
    main.on_draw_pile()
    await settle()
    main.on_move_list()
    await settle()
    assert(not pile.visible)
    print("PILE_GRID_PASS grid=true scroll=true exhaust_hidden=true cards_preserved=true")
    main.queue_free()
    await process_frame
    await create_timer(0.5).timeout
    quit()
