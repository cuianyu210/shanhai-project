extends SceneTree
# Drive the actual process/input path; these synthetic inputs are not physical-key acceptance.
var main: Node
var stage: Node
var capture := OS.get_environment("SHANHAI_WORLD_CAPTURE")=="1"
func _initialize():
    call_deferred("verify")
func status():
    return JSON.parse_string(main.test_world_state())
func frames(n: int):
    for i in n:
        await process_frame
func key(code: Key, down: bool):
    var event=InputEventKey.new()
    event.keycode=code
    event.physical_keycode=code
    event.pressed=down
    Input.parse_input_event(event)
    await frames(2)
func tap(code: Key):
    await key(code,true)
    await key(code,false)
func shot(title: String):
    if not capture: return
    await RenderingServer.frame_post_draw
    DirAccess.make_dir_recursive_absolute("res://output/tanggu")
    var image=root.get_texture().get_image()
    assert(not image.is_invisible())
    assert(image.get_size()==root.size)
    # A screen-sized backdrop must not cover negative-Z terrain and shadows.
    var dark=Color.from_string("#142629",Color.BLACK)
    var blank=0
    for y in range(0,image.get_height(),16):
        for x in range(0,image.get_width(),16):
            var c=image.get_pixel(x,y)
            if abs(c.r-dark.r)+abs(c.g-dark.g)+abs(c.b-dark.b)<0.05: blank+=1
    assert(blank*256.0/(image.get_width()*image.get_height())<0.60,"Terrain obscured")
    if title.begins_with("walk-"):
        image.resize(768,432,Image.INTERPOLATE_LANCZOS)
    assert(image.save_png("res://output/tanggu/%s-%dx%d.png"%[title,image.get_width(),image.get_height()])==OK)
func start():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    stage=main.get_node("StageLayer")
    await frames(3)
func handoff(win:bool):
    await start()
    main.test_duel_start(2 if win else 3)
    main.test_advance(1.0)
    var volume=stage.get_node("CombatRoom/SettingsOverlay").find_child("MusicVolume",true,false)
    volume.value=37
    if win:
        var cards=main.test_snapshot().hand.filter(func(c):return c.kind==1000)
        assert(not cards.is_empty() and main.test_play(cards[0].id,cards[0].target))
    else:
        main.on_end_turn()
    for _i in 300:
        if JSON.parse_string(main.test_duel_state()).closing!=null and JSON.parse_string(main.test_duel_state()).closing.phase=="Black":break
        main.test_advance(0.05)
    assert(JSON.parse_string(main.test_duel_state()).closing.phase=="Black")
    var frozen=main.test_duel_state()
    await frames(53)
    assert(status().branch==("Rescue" if win else "Nightmare"))
    assert(status().regression==(0 if win else null))
    assert(not stage.has_node("CombatRoom"))
    assert(stage.has_node("Tanggu/inn/hero"))
    assert(volume.value==37)
    main.on_end_turn()
    await tap(KEY_F1)
    assert(main.test_duel_state()==frozen)
    assert(status().map=="inn")
    print("TANGGU_HANDOFF ",status().branch)
    main.queue_free()
    await frames(2)
func travel(code: Key, target: String):
    await key(code,true)
    for i in 152:
        if status().map==target:break
        await process_frame
    await key(code,false)
    await frames(22)
    assert(status().map==target,"Failed to reach "+target)
    assert(stage.get_node("Tanggu").get_child_count()==1)
func approach(axis: int, goal: float):
    var start=status().feet[axis]
    var dir=signf(goal-start)
    if abs(start-goal)<3: return
    var code=(KEY_D if dir>0 else KEY_A) if axis==0 else (KEY_S if dir>0 else KEY_W)
    await key(code,true)
    for i in 500:
        if (goal-status().feet[axis])*dir<=1: break
        await process_frame
    await key(code,false)
    assert(abs(status().feet[axis]-goal)<5, "Blocked approaching %s: %s"%[goal,status()])

func visit(id: String, label: String, x: int, y: int, sight_x: int):
    await approach(0,x)
    await travel(KEY_W,id)
    assert(stage.get_node("WorldHUD/Location/Area").text=="汤谷 · "+label)
    assert(stage.get_node("Tanggu/"+id+"/Ground").texture.get_size()==Vector2(2560,1440))
    await shot(id)
    await approach(0,sight_x)
    await tap(KEY_E)
    assert(status().talk!=null, "Missing local interaction at "+id)
    await tap(KEY_ESCAPE)
    await approach(0,320)
    await travel(KEY_S,"village")
    assert(status().feet==[float(x),float(y)])

func verify():
    await handoff(true)
    await handoff(false)
    await start()
    main.test_enter_village()
    await frames(4)
    assert(status().map=="inn")
    var room=stage.get_node("Tanggu/inn")
    assert(room.get_node("Ground").texture.get_width()==2560)
    assert(room.get_node("hero").texture_filter==CanvasItem.TEXTURE_FILTER_LINEAR)
    assert(room.get_node("hero").texture.get_height()==896)
    for a in ["walk_up","walk_down","walk_left","walk_right"]:
        assert(InputMap.action_get_events(a).size()==1)
    await tap(KEY_DOWN)
    assert(status().feet==[320.0,176.0])
    await shot("inn")
    await key(KEY_W,true)
    await frames(46)
    await key(KEY_W,false)
    await tap(KEY_E)
    assert(status().talk.name=="汤谷图")
    await tap(KEY_ESCAPE)
    await travel(KEY_S,"village")
    assert(status().actors.size()==7)
    assert(stage.get_node("Tanggu/village/Ground").texture.get_width()==3840)
    await shot("village")
    var camera=stage.get_node("Tanggu").position
    assert(stage.get_node("Tanggu/village").y_sort_enabled)
    var still=status().feet
    await tap(KEY_E)
    assert(status().talk!=null)
    await shot("talk")
    await tap(KEY_D)
    assert(status().feet==still)
    await tap(KEY_ESCAPE)
    assert(status().talk==null)
    await tap(KEY_ESCAPE)
    assert(stage.get_node("WorldHUD/SettingsOverlay").visible)
    await tap(KEY_S)
    assert(status().feet==still)
    await tap(KEY_ESCAPE)
    assert(not stage.get_node("WorldHUD/SettingsOverlay").visible)
    if capture and root.size==Vector2i(1280,720):
        # Capture the real walk animation and camera in motion; return to the same street.
        await key(KEY_D,true)
        for i in 24:
            await frames(5)
            await shot("walk-%02d"%i)
        await key(KEY_D,false)
        await key(KEY_A,true)
        for i in 225:
            if status().feet[0]<=354:break
            await process_frame
        await key(KEY_A,false)
    for trip in 2:
        await key(KEY_D,true)
        for i in 230:
            if status().feet[0]>=670:break
            await process_frame
        await key(KEY_D,false)
        assert(abs(status().feet[0]-672)<9)
        assert(camera.x!=stage.get_node("Tanggu").position.x)
        if trip==0: await shot("river")
        await travel(KEY_W,"home")
        if trip==0: await shot("home")
        await travel(KEY_S,"village")
        await key(KEY_A,true)
        for i in 230:
            if status().feet[0]<=354:break
            await process_frame
        await key(KEY_A,false)
        await travel(KEY_W,"inn")
        await travel(KEY_S,"village")
    await approach(0,171)
    await approach(1,281)
    await visit("herbs","药庐",171,281,220)
    await approach(1,324)
    await approach(0,594)
    await approach(1,755)
    await shot("south")
    await visit("weave","织坊",376,755,450)
    await visit("fisher","渔舍",705,755,480)
    await approach(0,594)
    await approach(1,324)
    await approach(0,352)
    await travel(KEY_W,"inn")
    print("TANGGU_ALL_DOORS_PASS inn home herbs weave fisher")
    await travel(KEY_S,"village")
    print("TANGGU_WORLD_PASS ",root.size," actors=",status().actors.size())
    main.queue_free()
    await frames(2)
    quit()
