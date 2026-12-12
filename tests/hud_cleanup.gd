extends SceneTree
# Visible scene contract; does not stand in for real mouse acceptance.
var main:Node
var stage:Control

func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    call_deferred("verify")

func shot(label:String):
    if OS.get_environment("SHANHAI_HUD_CAPTURE")!="1":return
    await process_frame
    await RenderingServer.frame_post_draw
    root.get_texture().get_image().save_png("res://output/demo/hud_"+label+"_"+str(root.size.x)+"x"+str(root.size.y)+".png")

func check_bubbles(node:Node):
    if node is Control and node.is_visible_in_tree():
        assert(node.tooltip_text.is_empty(),"Unrequested hover bubble on "+str(node.get_path()))
    for child in node.get_children(): check_bubbles(child)

func verify():
    main.test_advance(0.5)
    await process_frame
    check_bubbles(main)
    var ally=stage.get_node("AllyStatusUI/Caption")
    var enemy=stage.get_node("EnemyStatusUI/Caption")
    assert(ally.text.replace(" ","")=="60/60","Ally HUD should contain health, no creature name")
    assert(enemy.text.replace(" ","")=="180/180","Enemy HUD should contain health, no creature name")
    var before=main.test_snapshot()
    var cursor=stage.get_node("TutorialGesture")
    var position_before=cursor.position
    main.test_advance(1.0)
    assert(main.test_snapshot()==before,"Tutorial animation changes combat")
    assert(cursor.position.distance_to(position_before)>20,"Drag demonstration does not move")
    await shot("attack_gesture")
    for c in main.test_snapshot().hand:
        if c.kind==14:assert(main.test_play(c.id,c.target));break
    main.test_advance(1.0)
    assert(enemy.text.replace(" ","")=="176/180","Health must update from actual damage")
    await shot("guard_lesson")
    main.test_skip_tutorial();main.test_advance(0.5)
    check_bubbles(main)
    assert(not cursor.visible and not stage.get_node("TutorialDragPath").visible)
    for card in main.get_node("StageLayer/CombatRoom/CombatUi/HandAnchor").get_children():
        if card.name.begins_with("HandCard"):
            assert(not card.get_node("CardContainer/TitleLabel").text.is_empty())
            assert(not card.get_node("CardContainer/TypePlaque/TypeLabel").text.is_empty())
            assert(not card.get_node("CardContainer/DescriptionLabel").text.is_empty(),"Card effects must stay on the card")
    await shot("formal")
    main.on_settings();main.test_advance(0.05)
    await process_frame
    await shot("settings")
    main.on_settings()
    main.test_opening_for(1);main.test_advance(0.5)
    for c in main.test_snapshot().hand:
        if c.kind==9:assert(main.test_play(c.id,c.target));break
    main.test_advance(1.0)
    check_bubbles(main)
    assert(not stage.get_node("CardChoice/Panel/Scroll/Grid/Option0/Preview/CardContainer/DescriptionLabel").text.is_empty())
    print("HUD_CLEANUP_PASS ",root.size)
    main.queue_free()
    await process_frame
    # Let the audio mixer release stopped streams before tearing down the engine.
    await create_timer(0.5).timeout
    quit()
