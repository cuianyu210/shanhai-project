extends SceneTree
# Validation helper only. Gameplay remains entirely in the project-owned Rust.
var main: Node
var frames := 0
func _initialize():
    main = load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene = main
    call_deferred("verify")
func verify():
    assert(main.has_method("test_snapshot"), "Build Rust with --features test-harness")
    assert(main.get_node("StageLayer/CombatRoom/CombatSceneContainer/zheng/Sprite").texture != null)
    assert(main.get_node("StageLayer/CombatRoom/CombatSceneContainer/jinwu/Sprite").texture != null)
    main.set_process(false)
    main.test_skip_tutorial()
    var start = main.test_snapshot()
    assert(start.hp == 60 and start.boss_hp == 320 and start.hand.size() == 5)
    var mode = OS.get_environment("SHANHAI_SMOKE")
    if mode == "win":
        main.test_render_scenario(180) # Ending regression; formal difficulty has its own probe.
        for step in range(16000):
            main.test_advance(0.05)
            var s=main.test_snapshot()
            if s.result!=0: break
            if s.choice_id>=0:
                var picked=s.choices[0]
                for c in s.choices:
                    if c.kind in [7,0,1] and not s.hand.any(func(h):return h.kind==c.kind): picked=c
                assert(main.test_choose(s.choice_id,picked.id))
                continue
            if s.combat_phase!=0 or s.pending>0: continue
            var recipe=[7,0,1]
            var remaining=recipe.slice(min(s.combo_count,3))
            var need=0
            for kind in remaining: need+=[1,2,1,2,1,2,1,0,1,1,1,0,0,1][kind]
            var attempt=not s.combo_used and s.combo_prefix and not remaining.is_empty() and s.available>=need
            for kind in remaining:
                if not s.hand.any(func(c): return c.kind==kind): attempt=false
            var chosen={}
            var score=-100
            var attack=not s.move in [2,5]
            for card in s.hand:
                if card.cost>s.available: continue
                var scores=[6,14,4,10,16 if attack and s.guard<5 and (s.spirit<=1 or s.counter<=1) else -3,18 if attack and s.guard<5 and (s.spirit<=2 or s.counter<=1) else -3,10 if s.hp<=50 else -3,8 if s.hunt==0 else -3,13 if s.stun==0 else -3,10 if not s.no_draw and s.spirit>=2 else -3,5,9 if not s.no_draw and s.hand.size()<6 else -4,20 if s.spirit<3 else -4,9 if not s.no_draw and s.spirit>=2 and s.hand.size()>1 else -4,6,10 if attack else 0]
                var candidate=100 if attempt and card.kind==remaining[0] else scores[card.kind]
                if candidate>score:
                    chosen=card; score=candidate
            if score<0 or chosen.is_empty(): main.on_end_turn()
            else: assert(main.test_play(chosen.id,chosen.target))
        assert(main.test_snapshot().result==1,"Public policy must reach victory")
    elif mode == "lose":
        for _i in range(40):
            if main.test_snapshot().result!=0: break
            main.on_end_turn();main.test_advance(2.0)
        assert(main.test_snapshot().result==2)
    if mode in ["win","lose"]:
        main.test_advance(3.1)
        assert(main.get_node("StageLayer/CombatRoom/DemoEnding/EndText").modulate.a == 1.0)
        assert(main.get_node("StageLayer/CombatRoom/DemoEnding/EndText").text == "游戏 Demo 结束\n\n后续开发中")
        var finish=main.test_snapshot()
        main.test_advance(30.0)
        assert(main.test_snapshot().hp == finish.hp and main.test_snapshot().boss_hp == finish.boss_hp)
    print("DEMO_SMOKE_PASS mode=",mode," state=",main.test_snapshot())
    await process_frame
    main.queue_free()
    await process_frame
    # Let the audio mixer release stopped streams before tearing down the engine.
    await create_timer(0.5).timeout
    quit()
