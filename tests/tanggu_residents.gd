extends "res://tests/tanggu_world.gd"

func verify():
    await start()
    main.test_enter_village()
    await frames(4)
    await travel(KEY_S,"village")
    var village=stage.get_node("Tanggu/village")
    var expected={"lan":"read","tao":"water","su":"sort","zhu":"fish","he":"count","yuan":"mend"}
    var first={}
    var seen={}
    var off={}
    var initial=status().life
    for i in 1800:
        var jobs=status().jobs
        for id in expected:
            var work=village.get_node("Work_"+id)
            var actor=village.get_node(id)
            assert(actor.visible!=work.visible)
            assert(work.visible==jobs.has(id))
            assert(work.position==actor.position or not work.visible)
            if id=="zhu": assert(work.visible==village.get_node("Rod_zhu").visible)
            if not work.visible:
                if seen.has(id):off[id]=true
                continue
            assert(jobs[id][0]==expected[id])
            assert(work.texture.resource_path.ends_with("actor_"+expected[id]+".png"))
            if not first.has(id): first[id]=work.frame
            elif first[id]!=work.frame:seen[id]=true
        if i==119:
            assert(jobs.has("lan"))
            await shot("street-work")
            await tap(KEY_E)
            var phase=status().jobs.lan[1]
            assert(status().talk.name=="阿岚")
            await frames(15)
            assert(status().jobs.lan[1]==phase)
            await tap(KEY_ESCAPE)
        if off.size()==6:break
        await process_frame
    assert(seen.size()==6 and off.size()==6,str([seen,off]))
    assert(initial==status().life)
    print("TANGGU_RESIDENTS_PASS ",seen.keys())
    main.queue_free()
    await frames(3)
    quit()
