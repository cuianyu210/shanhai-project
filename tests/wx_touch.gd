extends SceneTree
# Run only against the isolated test-harness build. All actions below go through
# the input queue. test_snapshot and test_advance observe/drive the real model.
var main: Node
var stage: Control
var hand: Control
var end_button: Button
var failed := 0
var checks := 0

func _initialize():
    call_deferred("run")

func check(label: String, ok: bool, detail = ""):
    checks += 1
    if not ok: failed += 1
    print("WX_CASE ", JSON.stringify({"case":label, "pass":ok, "detail":detail}))

func tick(n: int):
    for i in n: main.test_advance(0.05)

func client(control: Control, p: Vector2) -> Vector2:
    return root.get_final_transform() * control.get_global_transform_with_canvas() * p

func finger(p: Vector2, down: bool, index := 0, canceled := false):
    var e := InputEventScreenTouch.new()
    e.position = p
    e.pressed = down
    e.index = index
    e.canceled = canceled
    Input.parse_input_event(e)
    await process_frame

func slide(a: Vector2, b: Vector2):
    var drag := InputEventScreenDrag.new()
    drag.index = 0
    drag.position = b
    drag.relative = b-a
    Input.parse_input_event(drag)
    await process_frame

func tap(node: Control):
    var p := client(node, node.size / 2)
    await finger(p, true)
    await finger(p, false)
    await process_frame

func card_point(kind: int) -> Vector2:
    for c in main.test_snapshot().hand:
        if c.kind == kind:
            # The node may temporarily have a Godot-generated name during a reset.
            for view in JSON.parse_string(main.test_ui_state()).cards:
                if view.id == c.id:
                    return client(hand, Vector2(view.position[0],view.position[1]))
    push_error("Missing fixture card %d" % kind)
    return Vector2(-1,-1)

func play(kind: int, target: Vector2, mode := "normal"):
    var a := card_point(kind)
    var b := client(stage, target)
    await finger(a, true)
    await slide(a, a.lerp(b,0.5))
    if mode == "second":
        await finger(b,true,1)
        await finger(b,false,1)
    await slide(a.lerp(b,0.5), b)
    if mode != "normal" and mode != "direct":
        check("drag_"+mode, JSON.parse_string(main.test_ui_state()).dragging)
    if mode == "focus": main.notification(Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT)
    if mode == "pause":
        main.notification(Node.NOTIFICATION_APPLICATION_PAUSED)
        main.notification(Node.NOTIFICATION_APPLICATION_RESUMED)
    await finger(b,false,0,mode=="canceled")
    tick(24)
    await process_frame

func reset_duel():
    main.test_duel_start(0)
    tick(24)
    await process_frame

func run():
    var dims := OS.get_environment("WX_DIMS").split("x")
    root.size = Vector2i(int(dims[0]),int(dims[1]))
    await process_frame
    main = load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene = main
    main.set_process(false)
    var room = main.get_node("StageLayer/CombatRoom")
    stage = room.get_node("CombatSceneContainer")
    hand = room.get_node("CombatUi/HandAnchor")
    end_button = room.get_node("CombatUi/EndTurnButton")
    tick(24)
    await process_frame
    var enemy := Vector2(1120,490)
    var ally := Vector2(800,490)
    var before = main.test_snapshot()
    var text = hand.get_node("HandCard"+str(before.hand[0].id)+"/CardContainer/DescriptionLabel")
    print("WX_METRIC ", JSON.stringify({"viewport":str(root.size),"card_text_px":text.get_theme_font_size("font_size")*(root.get_final_transform()*text.get_global_transform_with_canvas()).get_scale().y,"end_px":str(client(end_button,end_button.size)-client(end_button,Vector2.ZERO))}))
    check("size", root.size == Vector2i(int(dims[0]),int(dims[1])))
    await play(14,ally)
    check("wrong_target", main.test_snapshot()==before)
    await play(4,ally)
    check("tutorial_lock", main.test_snapshot()==before)
    await play(14,enemy)
    var attack = main.test_snapshot()
    check("attack", attack.spirit==2 and attack.boss_hp==176 and attack.hand.size()==4 and attack.tutorial==1)
    await play(4,ally)
    var defend = main.test_snapshot()
    check("defend", defend.spirit==1 and defend.guard>0 and defend.tutorial_end)
    await tap(end_button)
    tick(45)
    check("turn",main.test_snapshot().turn==2 and main.test_snapshot().tutorial==3)
    for lesson in range(3,12):
        var state = main.test_snapshot()
        if state.tutorial != lesson: break
        if state.tutorial_end:
            await tap(end_button)
        else:
            var expected = state.tutorial_expected
            var cards = state.hand.filter(func(c): return c.kind==expected)
            if cards.is_empty(): break
            await play(expected,enemy if cards[0].target==1 else ally)
        tick(100)
        await process_frame
    tick(55)
    var formal = main.test_snapshot()
    check("full_tutorial",formal.tutorial<0 and formal.boss_hp==320 and formal.turn==1 and formal.spirit==3 and formal.hand.size()==5, str(formal.tutorial))
    await reset_duel()
    var pile = stage.get_node("PileInspector")
    var original = main.test_snapshot()
    await tap(room.get_node("CombatUi/DrawPileButton"))
    tick(2)
    check("pile_open",pile.is_visible_in_tree())
    if pile.is_visible_in_tree():
        await tap(end_button)
        tick(2)
        await tap(pile.get_node("Panel/Close"))
        tick(2)
        check("pile_readonly_close", not pile.is_visible_in_tree() and main.test_snapshot()==original)
    for mode in ["focus","pause","canceled","second","direct"]:
        await reset_duel()
        var initial = main.test_snapshot()
        Input.emulate_mouse_from_touch = mode != "direct"
        await play(1000,enemy,mode)
        Input.emulate_mouse_from_touch = true
        var after = main.test_snapshot()
        var paid_once = after.boss_hp==initial.boss_hp-6 and after.spirit==initial.spirit-1 and after.hand.size()==4 and after.counter==initial.counter-1
        var unchanged = after.boss_hp==initial.boss_hp and after.spirit==initial.spirit and after.hand==initial.hand and after.pending==0
        check(mode, paid_once if mode in ["second","direct"] else unchanged, [after.spirit,after.boss_hp,after.hand.size()])
    await reset_duel()
    var scry = main.test_snapshot().hand.filter(func(c):return c.kind==1009)[0]
    await play(1009,enemy if scry.target==1 else ally)
    var paid=main.test_snapshot()
    var panel=stage.get_node("CardChoice/Panel")
    check("choice_open",paid.choice_id>=0 and paid.choices.size()==3 and panel.is_visible_in_tree() and end_button.disabled)
    if paid.choice_id>=0 and paid.choices.size()==3:
        await tap(end_button)
        tick(2)
        check("choice_no_turn",main.test_snapshot().choice_id==paid.choice_id and main.test_snapshot().turn==paid.turn)
        await tap(panel.get_node("Scroll/Grid/Option1"))
        tick(2)
        main.notification(Node.NOTIFICATION_APPLICATION_PAUSED)
        main.notification(Node.NOTIFICATION_APPLICATION_RESUMED)
        tick(3)
        check("selection_survives", main.test_snapshot().choice_id==paid.choice_id and not panel.get_node("Confirm").disabled)
        await tap(panel.get_node("Confirm"))
        tick(24)
        var chosen=main.test_snapshot()
        check("choice_confirm",chosen.choice_id<0 and chosen.spirit==paid.spirit and chosen.hand.any(func(c):return c.id==paid.choices[1].id))
    print("WX_DONE checks=",checks," failed=",failed)
    quit(1 if failed else 0)
