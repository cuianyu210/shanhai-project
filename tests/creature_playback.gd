extends SceneTree
# Let Godot's real animation clock play every clip; no seek and no combat logic.
func _initialize():
    call_deferred("verify")
func verify():
    var bg=ColorRect.new()
    bg.size=Vector2(1600,900)
    bg.color=Color("263333")
    root.add_child(bg)
    var manifest=JSON.parse_string(FileAccess.get_file_as_string("res://images/creatures/duel/manifest.json"))
    var actors=[]
    var names=[]
    var largest=0
    for creature in manifest.creatures:
        var actor=load("res://scenes/creatures/"+creature+".tscn").instantiate()
        root.add_child(actor)
        actor.position=Vector2(210+actors.size()*390,640)
        actor.scale=Vector2(0.8,0.8)
        actors.append(actor)
        names.append(creature)
        largest=maxi(largest,manifest.creatures[creature].size())
    var checked=0
    for index in range(largest):
        var running=[]
        var duration=0.0
        for a in range(actors.size()):
            var clips=manifest.creatures[names[a]]
            if index>=clips.size():continue
            var clip=clips.keys()[index]
            actors[a].get_node("Animator").play(clip)
            # Apply t=0 immediately; play() alone defers its first track update
            # and can leave the previous clip's final frame in the observation.
            actors[a].get_node("Animator").advance(0.0)
            running.append([actors[a],clip,clips[clip],{},0])
            duration=maxf(duration,clips[clip].duration)
        var elapsed=0.0
        while elapsed<duration:
            for item in running:
                var frame=int(item[0].get_node("Sprite").frame)
                item[3][frame]=true
                item[4]=frame
            await process_frame
            elapsed+=root.get_process_delta_time()
        for a in range(running.size()):
            var spec=running[a][2]
            assert(running[a][3].size()>=int(spec.frames)*0.9,
                "Real clock skipped too many animation frames: "+running[a][1])
            if not spec.loop:
                assert(running[a][4]==int(spec.frames)-1,"Nonloop must hold its final pose")
            checked+=1
        if OS.get_environment("SHANHAI_PLAYBACK_CAPTURE")=="1":
            await RenderingServer.frame_post_draw
            DirAccess.make_dir_recursive_absolute("res://output/art-review/playback")
            root.get_texture().get_image().save_png("res://output/art-review/playback/clip-"+str(index)+".png")
    for actor in actors:actor.queue_free()
    print("CREATURE_PLAYBACK_PASS clips=",checked," real_animation_clock=true")
    quit()
