extends SceneTree
# Actual model transitions and rendering; synthetic API actions are not OS mouse acceptance.
var main: Node
var capture := false
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    capture=OS.get_environment("SHANHAI_EVOLUTION_CAPTURE")=="1"
    call_deferred("verify")
func settle(seconds: float):
    for _i in range(ceili(seconds/0.05)):
        main.test_advance(0.05)
        if capture: await process_frame
func screenshot(name: String):
    if not capture:return
    await process_frame
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/evolution")
    root.get_texture().get_image().save_png("res://output/evolution/"+name+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")
func play(kind: int):
    for card in main.test_snapshot().hand:
        if card.kind==kind:
            assert(main.test_play(card.id,card.target))
            await settle(0.85)
            return
    assert(false,"Required test card missing")
func verify():
    main.test_skip_tutorial()
    main.test_advance(0.05)
    var stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    var first_texture=stage.get_node("zheng/Sprite").texture.resource_path
    for _i in range(6):
        main.on_end_turn()
        await settle(1.6)
    var old_id=main.test_snapshot().hand[0].id
    assert(main.test_snapshot().hp==9)
    main.on_end_turn()
    await settle(0.6)
    assert(main.test_snapshot().evolving)
    assert(main.test_snapshot().hp==39)
    assert(not main.test_begin_card_drag(old_id))
    main.on_end_turn()
    await settle(1.0)
    await screenshot("transform")
    await settle(2.0)
    var s=main.test_snapshot()
    assert(s.stage==2 and s.turn==8 and s.invulnerable and not s.evolving)
    assert(s.hand.size()==5 and s.spirit==3 and s.exhausted==0)
    assert(not main.test_play(old_id,1))
    assert(stage.get_node("zheng/Sprite").texture.resource_path!=first_texture)
    assert(stage.get_node("AllyStatusUI/Status_invulnerable").visible)
    await screenshot("evolved")
    main.on_end_turn()
    await settle(1.6)
    assert(main.test_snapshot().hp==39)
    assert(not main.test_snapshot().invulnerable)
    main.test_evolved_opening_for(1)
    await settle(0.05)
    for k in [15,4,7]:await play(k)
    await screenshot("fortify")
    await settle(1.3)
    assert(main.test_snapshot().guard==36 and main.test_snapshot().hunt==2)
    main.test_evolved_opening_for(2)
    await settle(0.05)
    for k in [2,8]:await play(k)
    await settle(1.3)
    assert(main.test_snapshot().stun==5 and main.test_snapshot().exposed==4)
    await screenshot("fracture")
    main.test_evolved_opening_for(0)
    await settle(0.05)
    await screenshot("cards")
    for k in [12,7,0,3,1]:await play(k)
    assert(main.test_snapshot().ultimate)
    await settle(0.9)
    await screenshot("ultimate")
    await settle(2.0)
    assert(main.test_snapshot().boss_hp==363)
    assert(main.test_snapshot().stun==3)
    print("EVOLUTION_SMOKE_PASS fresh_turn=true stale_card_rejected=true invulnerable=true combos=4 evolved_assets=true")
    main.queue_free()
    await process_frame
    await create_timer(0.5).timeout
    quit()
