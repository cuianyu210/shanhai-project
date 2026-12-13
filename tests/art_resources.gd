extends SceneTree
# Engine resource/playback checks. Does not represent system mouse acceptance.
func _initialize():
    call_deferred("verify")
func verify():
    var manifest=JSON.parse_string(FileAccess.get_file_as_string("res://images/creatures/duel/manifest.json"))
    var frames=0
    for creature in manifest.creatures:
        var actor=load("res://scenes/creatures/"+creature+".tscn").instantiate()
        root.add_child(actor)
        var animator=actor.get_node("Animator")
        animator.set_process(false)
        var sprite=actor.get_node("Sprite")
        for clip in manifest.creatures[creature]:
            var spec=manifest.creatures[creature][clip]
            assert(float(spec.frames)/spec.duration>=29.99,
                "Authored animation is below 30fps: "+creature+"/"+clip)
            assert(animator.has_animation(clip))
            var animation=animator.get_animation(clip)
            assert(is_equal_approx(animation.length,float(spec.duration)))
            var frame_track=animation.find_track(NodePath("Sprite:frame"),Animation.TYPE_VALUE)
            assert(animation.track_get_key_count(frame_track)==int(spec.frames))
            for key in range(1,int(spec.frames)):
                var gap=animation.track_get_key_time(frame_track,key)-animation.track_get_key_time(frame_track,key-1)
                assert(gap<=1.0/30.0+0.00001,"Frame timing below 30fps: "+creature+"/"+clip)
            animator.play(clip)
            for index in range(spec.frames):
                animator.seek(float(index)*spec.duration/spec.frames+0.0001,true)
                assert(sprite.frame==index,"Frame track mismatch: "+creature+"/"+clip)
                assert(sprite.texture.resource_path==spec.path)
                assert(sprite.hframes==spec.columns)
                var foot=sprite.position+Vector2(0,(spec.foot_anchor[1]-spec.size/2.0)*sprite.scale.y)
                assert(absf(foot.y)<0.01,"Foot anchor moved in "+creature+"/"+clip)
                if creature=="jinwu_final" and clip=="idle" and index==0:
                    var bitmap=sprite.texture.get_image()
                    var row=roundi(spec.size/2.0-sprite.position.y/sprite.scale.y)
                    # Sample three separate load-bearing toe spans, excluding the tail.
                    for span in [Vector2i(76,141),Vector2i(165,224),Vector2i(239,295)]:
                        var contact=0
                        for x in range(span.x,span.y):
                            if bitmap.get_pixel(x,row).a>0.5:
                                contact+=1
                        assert(contact>=20,"Jinwu foot %s has only %d pixels at ground level" % [span,contact])
                frames+=1
        actor.free()
    var catalog=JSON.parse_string(FileAccess.get_file_as_string("res://content/opening.json"))
    for card in catalog.cards:
        assert(card.portrait.begins_with("res://images/cards/duel/"))
        var texture=load(card.portrait)
        assert(texture.get_width()>=400 and texture.get_height()>=400)
    var back=load("res://scenes/backgrounds/tanggu_painted.tscn").instantiate()
    root.add_child(back)
    back.get_node("AmbientAnimation").seek(6.0,true)
    assert(back.get_node("SeaMist").position.x>-400)
    back.free()
    if OS.get_environment("SHANHAI_ART_CAPTURE")=="1":
        var stage=Node2D.new()
        root.add_child(stage)
        var bg=ColorRect.new()
        bg.size=Vector2(1600,900)
        bg.color=Color("243335")
        stage.add_child(bg)
        var materials=[]
        for i in range(3):
            var card=load("res://scenes/cards/card.tscn").instantiate()
            stage.add_child(card)
            card.position=Vector2(330+i*470,460)
            card.get_node("CardContainer/TitleLabel").text=["原图","碎金反光","彩虹反光"][i]
            card.get_node("CardContainer/DescriptionLabel").text="文字区域不受反光影响。"
            var portrait=card.get_node("CardContainer/PortraitCanvasGroup/Portrait")
            portrait.texture=load("res://images/cards/duel/bite.png")
            portrait.texture_filter=CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
            if i>0:
                var material=ShaderMaterial.new()
                material.shader=load("res://shaders/card_foil.gdshader")
                material.set_shader_parameter("rainbow",i==2)
                portrait.material=material
                materials.append(material)
        await process_frame
        await RenderingServer.frame_post_draw
        DirAccess.make_dir_recursive_absolute("res://output/art-review")
        root.get_texture().get_image().save_png("res://output/art-review/foil-materials.png")
        await create_timer(2.0).timeout
        await RenderingServer.frame_post_draw
        root.get_texture().get_image().save_png("res://output/art-review/foil-materials-later.png")
        stage.free()
    print("ART_RESOURCES_PASS clips=45 frames=",frames," cards=",catalog.cards.size()," background=painted")
    quit()
