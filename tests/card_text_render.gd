extends SceneTree
# Render evidence for hand/enlarged, pile and choice card typography; not OS mouse input.
var main: Node
var hand: Control
var stage: Control
var prefix: String
var out := "res://output/card_text"

func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    main.set_process_input(false)
    main.set_process_unhandled_input(false)
    hand=main.get_node("StageLayer/CombatRoom/CombatUi/HandAnchor")
    stage=main.get_node("StageLayer/CombatRoom/CombatSceneContainer")
    prefix=OS.get_environment("SHANHAI_CARD_CAPTURE")
    DirAccess.make_dir_recursive_absolute(out)
    call_deferred("capture_cards")

func settle():
    for _i in range(12):
        main.test_advance(0.05)
        await process_frame

func shot(name: String, enlarged: Control=null):
    await process_frame
    if enlarged!=null:
        var id=int(String(enlarged.name).trim_prefix("HandCard"))
        for _i in range(20):
            await RenderingServer.frame_pre_draw
            main.test_hover_card(id,0.05)
    await RenderingServer.frame_post_draw
    root.get_texture().get_image().save_png(out+"/"+prefix+"_"+name+"_"+str(root.size.x)+"x"+str(root.size.y)+".png")
    var areas=[]
    for label in main.find_children("TypeLabel","Label",true,false):
        if label.is_visible_in_tree():
            var rect:Rect2=label.get_global_transform_with_canvas()*Rect2(Vector2.ZERO,label.size)
            rect=root.get_stretch_transform()*rect
            areas.append({"text":label.text,"path":str(label.get_path()),"x":rect.position.x,"y":rect.position.y,"w":rect.size.x,"h":rect.size.y})
    var meta=FileAccess.open(out+"/"+prefix+"_"+name+"_"+str(root.size.x)+"x"+str(root.size.y)+".json",FileAccess.WRITE)
    meta.store_string(JSON.stringify(areas))

func check_type_text() -> bool:
    for label in main.find_children("TypeLabel","Label",true,false):
        if not label.is_visible_in_tree():continue
        var offset=Vector2(label.get_theme_constant("shadow_offset_x"),label.get_theme_constant("shadow_offset_y"))
        if label.get_theme_color("font_shadow_color").a>0.0 and offset!=Vector2.ZERO:
            push_error("Type text acquired a displaced shadow from the battlefield theme")
            quit(1)
            return false
        if label.get_line_count()!=1 or label.get_parent().get_rect().size.x<label.get_minimum_size().x:
            push_error("Card type does not fit its plaque")
            quit(1)
            return false
    return true

func capture_cards():
    main.set_process(false)
    main.set_process_input(false)
    main.set_process_unhandled_input(false)
    main.test_opening_for(3)
    await settle()
    await shot("hand")
    var chosen: Control
    for data in main.test_snapshot().hand:
        if data.kind==11:
            chosen=hand.get_node("HandCard"+str(data.id))
    assert(chosen!=null)
    var type_label=chosen.get_node("CardContainer/TypePlaque/TypeLabel")
    print("CARD_TYPE_STYLE shadow=",type_label.get_theme_color("font_shadow_color")," offset=",Vector2(type_label.get_theme_constant("shadow_offset_x"),type_label.get_theme_constant("shadow_offset_y")))
    var prior=type_label.text
    # Exercise the production hover layout with a test pointer; no OS mouse claim.
    assert(type_label.text==prior)
    await shot("enlarged",chosen)
    if not check_type_text():return
    main.on_draw_pile()
    await settle()
    await shot("pile")
    if not check_type_text():return
    var scroll=stage.get_node("PileInspector/Panel/Scroll")
    scroll.scroll_vertical=int(scroll.get_v_scroll_bar().max_value)
    await settle()
    await shot("pile_scrolled")
    main.on_pile_close()
    main.test_opening_for(1)
    await settle()
    for data in main.test_snapshot().hand:
        if data.kind==9:
            assert(main.test_play(data.id,data.target))
            break
    await settle()
    await shot("choice")
    main.on_choice_pick(0)
    await settle()
    await shot("choice_selected")
    if not check_type_text():return
    print("CARD_TEXT_RENDER_PASS ",root.size," capture=",prefix)
    main.queue_free()
    await process_frame
    await create_timer(0.5).timeout
    quit()
