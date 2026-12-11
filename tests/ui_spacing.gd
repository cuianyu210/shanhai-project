extends SceneTree
# Layout geometry and rendered evidence, not physical mouse acceptance.
var main:Node
var hud:Control
var stage:Control
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main);current_scene=main
    main.set_process(false)
    main.set_process_input(false)
    main.set_process_unhandled_input(false)
    hud=main.get_node("StageLayer/CombatRoom/CombatUi")
    stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    call_deferred("verify")
func settle():
    for _i in range(20):
        main.test_advance(0.05)
        await process_frame
func bounds(card:Control)->Rect2:
    return card.get_global_transform()*Rect2(-150,-211,300,422)
func shot(name:String):
    if OS.get_environment("SHANHAI_SPACING_CAPTURE")!="1":return
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/ui_spacing")
    root.get_texture().get_image().save_png("res://output/ui_spacing/"+name+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")
func hand_cards():
    return hud.get_node("HandAnchor").get_children().filter(func(c):return String(c.name).begins_with("HandCard"))
func play(kind:int):
    for c in main.test_snapshot().hand:
        if c.kind==kind:
            assert(main.test_play(c.id,c.target))
            main.test_advance(0.85)
            return
    assert(false)
func verify():
    main.set_process(false)
    main.set_process_input(false)
    main.set_process_unhandled_input(false)
    main.test_set_pointer(Vector2(-10000,-10000))
    main.test_skip_tutorial();await settle()
    var cards=hand_cards()
    cards.sort_custom(func(a,b):return a.position.x<b.position.x)
    if cards[0].rotation>-0.09 or cards[-1].rotation<0.09 or cards[0].position.y-cards[2].position.y<10.0:
        push_error("Hand must retain its original curved fan and outward card angles")
        quit(1)
        return
    for card in cards:
        var body=card.get_node("CardContainer/DescriptionLabel")
        assert(not body.text.is_empty())
        assert(not card.get_node("CardContainer/TypePlaque/TypeLabel").text.is_empty())
        assert(not card.get_node("CardContainer/PortraitBorder").visible)
        assert(card.has_node("CardContainer/PlayableGlow"))
    var initial=main.test_snapshot()
    var playable_count=0
    for data in initial.hand:
        var glow=hud.get_node("HandAnchor/HandCard"+str(data.id)+"/CardContainer/PlayableGlow")
        assert(glow.visible==(data.cost<=initial.available),"Only currently affordable cards glow")
        if glow.visible:playable_count+=1
    assert(playable_count>0,"At least one playable card should show its jade aura")
    var energy=hud.get_node("EnergyDisplay")
    var draw=hud.get_node("DrawPileButton")
    var discard=hud.get_node("DiscardPileButton")
    var end=hud.get_node("EndTurnButton")
    assert(energy.size.x<=112)
    for control in [energy,draw,discard,end]:
        assert(root.get_visible_rect().encloses(control.get_global_rect()))
    assert(not draw.get_global_rect().intersects(energy.get_global_rect()))
    assert(not discard.get_global_rect().intersects(end.get_global_rect()))
    await shot("five")
    main.test_opening_for(6);await settle();play(14)
    main.on_end_turn();main.test_advance(2.0);play(11);await settle()
    assert(main.test_snapshot().hand.size()==10)
    for card in hand_cards():
        var box=bounds(card)
        assert(root.get_visible_rect().encloses(box),"Full hand must stay inside viewport")
        for control in [energy,draw,discard,end]:
            assert(not box.intersects(control.get_global_rect()),"Hand must not cover stable controls")
    await shot("ten")
    var state_before=main.test_snapshot()
    var target=state_before.hand.filter(func(c):return c.kind==12)[0]
    var card=hud.get_node("HandAnchor/HandCard"+str(target.id))
    var wording=card.get_node("CardContainer/DescriptionLabel").text
    for _i in range(20):main.test_hover_card(target.id,0.05)
    assert(main.test_snapshot()==state_before)
    assert(card.scale.x>0.77)
    assert(card.get_node("CardContainer/DescriptionLabel").text==wording)
    var inspector=stage.get_node("StatusInspector")
    assert(not inspector.visible,"Card hover must not open a keyword panel")
    if OS.get_environment("SHANHAI_SPACING_CAPTURE")=="1":
        for _i in range(20):
            await RenderingServer.frame_pre_draw
            main.test_hover_card(target.id,0.05)
        assert(not inspector.is_visible_in_tree())
        await shot("hover")
    for data in state_before.hand:
        main.test_hover_card(data.id,0.05)
        assert(not inspector.visible,"No card may open a hover text panel")
    for c in main.test_snapshot().hand:
        assert(main.test_begin_card_drag(c.id))
        main.test_cancel_card_drag()
    main.test_opening_for(3);await settle()
    var wind=main.test_snapshot().hand.filter(func(c):return c.kind==11)[0]
    for _i in range(20):main.test_hover_card(wind.id,0.05)
    assert(not inspector.visible,"Keyword text appears only after deliberate status click")
    main.test_opening_for(0);await settle()
    var red_card=main.test_snapshot().hand.filter(func(c):return c.kind==0)[0]
    var red_view=hud.get_node("HandAnchor/HandCard"+str(red_card.id))
    assert(not red_view.get_node("CardContainer/DescriptionLabel").text.contains("[color=#"))
    play(7);await settle()
    red_card=main.test_snapshot().hand.filter(func(c):return c.kind==0)[0]
    red_view=hud.get_node("HandAnchor/HandCard"+str(red_card.id))
    assert(red_view.get_node("CardContainer/DescriptionLabel").text.contains("[color=#287B61]9[/color] 点伤害"))
    await shot("damage_increased")
    play(1);play(0);main.test_advance(2.0);await settle()
    assert(main.test_snapshot().available==0)
    for data in main.test_snapshot().hand:
        var glow=hud.get_node("HandAnchor/HandCard"+str(data.id)+"/CardContainer/PlayableGlow")
        assert(glow.visible==(data.cost==0),"Zero-cost cards stay playable at zero energy")
    await shot("zero_energy")
    main.on_settings();await settle()
    for glow in hud.get_node("HandAnchor").find_children("PlayableGlow","TextureRect",true,false):
        assert(not glow.visible)
    main.on_settings()
    main.test_render_scenario(600);await settle()
    for _i in range(2):
        main.on_end_turn();main.test_advance(2.0);await settle()
    var attack_bases={0:6,1:14,2:4,3:10,10:3,14:4}
    var weakened_id=-1
    for data in main.test_snapshot().hand:
        if not attack_bases.has(data.kind):continue
        var view=hud.get_node("HandAnchor/HandCard"+str(data.id))
        assert(view.get_node("CardContainer/DescriptionLabel").text.contains("[color=#A9474C]"+str(attack_bases[data.kind]-3)+"[/color] 点伤害"))
        weakened_id=data.id
    assert(weakened_id>=0)
    for _i in range(20):main.test_hover_card(weakened_id,0.05)
    assert(not inspector.visible)
    await shot("damage_decreased")
    main.on_draw_pile();await settle()
    for data in main.test_snapshot().draw_pile:
        if not attack_bases.has(data.kind):continue
        var body=stage.get_node("PileInspector/Panel/Scroll/Grid/Slot"+str(data.id)+"/Card/CardContainer/DescriptionLabel")
        assert(body.text.contains("[color=#A9474C]"+str(attack_bases[data.kind]-3)+"[/color] 点伤害"))
    await shot("pile_decreased")
    main.on_pile_close()
    print("UI_SPACING_PASS ten_in_bounds=true controls_clear=true hover_popup=false playable_glow=true damage_change_color=true")
    main.queue_free()
    await process_frame
    await create_timer(0.5).timeout
    quit()
