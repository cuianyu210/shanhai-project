extends "res://tests/tanggu_world.gd"
# Each phase is a fresh engine process. Never operate on a player or preview slot.
func verify():
    var id=OS.get_environment("SHANHAI_SAVE_TEST_ID")
    assert(id.is_valid_identifier() and id.begins_with("case"))
    var folder="user://save-tests/"+id
    var phase=OS.get_environment("SHANHAI_SAVE_PHASE")
    if phase=="recover":
        var damaged=FileAccess.open(folder+"/tanggu-1.sav",FileAccess.WRITE)
        assert(damaged!=null)
        damaged.store_string("invalid checksum even though the file is long enough")
        damaged.close()
    await start()
    if phase=="first":
        assert(stage.has_node("CombatRoom"))
        assert(not stage.find_child("SaveExit",true,false).visible)
        main.test_duel_start(3)
        main.test_advance(1.)
        main.on_end_turn()
        for i in 300:
            var ending=JSON.parse_string(main.test_duel_state()).closing
            if ending!=null and ending.phase=="Black":break
            main.test_advance(0.05)
        await frames(55)
        assert(status().branch=="Nightmare")
        await travel(KEY_S,"village")
        await approach(1,493)
        await approach(0,383)
        await tap(KEY_Q)
        for i in 3:await tap(KEY_E)
    else:
        assert(not stage.has_node("CombatRoom"))
        var expected="Fruit" if phase=="recover" else phase
        assert(status().arrival==expected,str(status()))
        var map=stage.get_node("Tanggu/"+status().map)
        var actor=map.get_node("Tackle" if phase=="Fishing" else "Arrival")
        assert(actor.is_visible_in_tree())
        if phase=="Fishing":
            var disk=FileAccess.open(folder+"/tanggu-0.sav",FileAccess.READ)
            disk.seek(32)
            var residents=JSON.parse_string(disk.get_buffer(disk.get_length()-32).get_string_from_utf8()).residents
            assert(residents.zhu.work_left>0 and status().jobs.has("zhu"))
            assert(map.get_node("Rod_zhu").visible)
            assert(abs(residents.zhu.work_left-(1.0-status().jobs.zhu[1])*5.2)<0.12)
            print("RESIDENT_RESUME_PASS")
        if phase=="recover":assert(status().life.notice.contains("恢复"))
        await frames(66)
        if phase!="Fishing":assert(actor.frame>10)
        await shot("resume-"+phase)
        if phase=="Tea":
            await frames(160)
            assert(not map.has_node("Arrival"))
        else:
            await tap(KEY_S)
        assert(status().arrival==null and map.get_node("hero").visible)
    var state=status()
    assert(state.branch=="Nightmare" and state.life.day==1)
    assert(state.life.water==2 and state.life.seeds==[4.0,1.0])
    assert(state.life.plots[0].wet and state.life.plots[0].crop==1)
    assert(state.life.bag==[0.0,0.0,0.0,0.0] and state.life.panel=="None")
    assert(not auto_accept_quit)
    await tap(KEY_ESCAPE)
    var menu=stage.get_node("WorldHUD/SettingsOverlay/SettingsPanel")
    var volume=menu.find_child("MusicVolume",true,false)
    if phase=="first":volume.value=37
    assert(volume.value==37)
    var save=menu.find_child("SaveExit",true,false)
    assert(save.is_visible_in_tree() and menu.get_global_rect().encloses(save.get_global_rect()))
    if phase=="first":await shot("save-menu")
    if phase=="Tea":
        # Simulate an unwritable staging path. Do not quit or replace the last good slot.
        var block=folder+"/tanggu-0.sav."+str(OS.get_process_id())+".tmp"
        var prior=FileAccess.get_sha256(folder+"/tanggu-1.sav")
        assert(DirAccess.make_dir_absolute(block)==OK)
        save.pressed.emit()
        await frames(5)
        assert(menu.find_child("SaveError",true,false).is_visible_in_tree())
        assert(FileAccess.get_sha256(folder+"/tanggu-1.sav")==prior)
        assert(DirAccess.remove_absolute(block)==OK)
        print("SAVE_RETRY_PASS")
    print("TANGGU_RESUME_PASS ",phase)
    if phase=="Fishing":
        await tap(KEY_ESCAPE)
        await tap(KEY_E)
        assert(status().life.panel=="Fishing")
        root.propagate_notification(Node.NOTIFICATION_WM_CLOSE_REQUEST)
    else:
        save.pressed.emit()
    await frames(5)
    assert(false,"Saved game did not quit")
    quit(1)
