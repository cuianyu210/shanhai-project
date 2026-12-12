extends SceneTree
# Observe real presentation after submitting an ordinary card through public
# test-harness actions. No animation callback is allowed to resolve combat.
func _initialize():
    call_deferred("verify")

func verify():
    var main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    main.set_process(false)
    main.test_duel_start(0)
    main.test_set_pointer(Vector2(-5000,-5000))
    for _i in range(24): main.test_advance(0.05)
    var actor=main.get_node("StageLayer/CombatRoom/CombatSceneContainer/zheng")
    var animator=actor.get_node("Animator")
    var played=false
    for card in main.test_snapshot().hand:
        if card.kind==1000:
            assert(main.test_play(card.id,card.target))
            main.test_advance(0.01)
            played=true
            break
    assert(played,"Seeded ordinary opening must supply a playable attack")
    assert(is_equal_approx(animator.speed_scale,1.0),
        "Baked 30fps actions must use authored timing, without legacy acceleration")
    for _i in range(20):
        animator.advance(0.05)
        main.test_advance(0.05)
    assert(animator.current_animation=="idle")
    assert(is_equal_approx(animator.speed_scale,1.0),"Idle must recover its authored speed")
    print("ACTOR_ANIMATION_PASS ordinary_card authored_speed idle_recovery")
    main.queue_free()
    await process_frame
    quit()
