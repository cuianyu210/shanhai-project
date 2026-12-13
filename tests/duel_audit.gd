extends SceneTree
# Exercise the actual production deck and HUD without touching the OS cursor.
var main: Node
var stage: Node
var end_button: Button
var inspector: Control
var failed := false

func _initialize():
    call_deferred("verify")

func check(ok: bool, message: String):
    if not ok:
        failed = true
        push_error(message)

func tick(count: int):
    for i in count:
        main.test_advance(0.05)

func play(kind: int):
    for card in main.test_snapshot().hand:
        if card.kind == kind:
            main.test_ui_submit(card.id,card.target)
            return
    check(false,"Missing seeded card %s" % kind)

func click_status(path: String):
    var slot = stage.get_node(path)
    var point = slot.get_global_transform_with_canvas() * (slot.size / 2.)
    for down in [true,false]:
        var event = InputEventMouseButton.new()
        event.button_index = MOUSE_BUTTON_LEFT
        event.position = point
        event.pressed = down
        root.push_input(event,true)
    tick(1)

func verify():
    main = load("res://Main.tscn").instantiate()
    root.add_child(main)
    main.set_process(false)
    stage = main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    end_button = main.get_node("StageLayer/CombatRoom/CombatUi/EndTurnButton")
    inspector = stage.get_node("StatusInspector")
    main.test_duel_start(0)
    tick(22)
    await process_frame
    play(1009)
    check(end_button.disabled,"Scry must lock end turn on submission")
    tick(1)
    check(end_button.disabled,"Scry must lock end turn before the choice opens")
    tick(5)
    var request = main.test_snapshot()
    check(request.choice_id>=0 and end_button.disabled,"Expected a paid scry choice")
    click_status("EnemyStatusUI/Status_exposed")
    main.test_choose(request.choice_id,request.choices[0].id)
    tick(16)
    check(not inspector.visible,"Choice must block clicks on underlying status icons")
    click_status("EnemyStatusUI/Status_exposed")
    check(inspector.visible,"Expected exposed detail before attack")
    play(1000)
    tick(6)
    check(main.test_snapshot().exposed==0 and not inspector.visible,"Expired status detail remained visible")
    check(not end_button.disabled,"Ordinary card must allow queuing end turn")
    main.on_end_turn()
    check(end_button.disabled,"Queued end turn must disable button immediately")
    tick(1)
    check(end_button.disabled,"Queued end turn must stay disabled")
    main.on_end_turn()
    tick(75)
    check(main.test_snapshot().turn==2 and not end_button.disabled,"Double click advanced more than one turn")
    play(1007)
    tick(14)
    click_status("AllyStatusUI/Status_hunt")
    var detail = inspector.get_node("Detail")
    check(inspector.visible and "2" in detail.text,"Two charges should be visible")
    play(1000)
    tick(14)
    check(inspector.visible and "1" in detail.text,"Detail must track remaining charges")
    main.on_end_turn()
    tick(75)
    play(1013)
    check(end_button.disabled,"Exhaust must lock end turn on submission")
    tick(6)
    check(main.test_snapshot().choice_id>=0 and not inspector.visible,"Exhaust choice must clear the pin")
    main.test_duel_start(2)
    tick(22)
    play(1011)
    tick(14)
    click_status("AllyStatusUI/Status_no_draw")
    check(inspector.visible,"Missing no-draw detail")
    play(1000)
    tick(6)
    check(not inspector.visible,"Finale must clear pinned details")
    click_status("AllyStatusUI/Status_no_draw")
    check(not inspector.visible,"Finale cannot reopen status details")
    tick(225)
    check(not inspector.visible and end_button.disabled,"Blackout must remain closed")
    main.queue_free()
    await process_frame
    if not failed: print("DUEL_AUDIT_PASS")
    quit(1 if failed else 0)
