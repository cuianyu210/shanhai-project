extends SceneTree
# Real rendering measurements through ordinary public test API; no mouse injection.
var main:Node
func _initialize():
    main=load("res://Main.tscn").instantiate()
    root.add_child(main)
    current_scene=main
    main.set_process(false)
    main.test_skip_tutorial()
    call_deferred("measure")
func measure():
    var times:Array[float]=[]
    var draws:Array[float]=[]
    var simulation=0.0
    var next_input=2.5
    for i in range(9000):
        var s=main.test_snapshot()
        if s.result!=0: break
        if s.choice_id>=0: main.test_choose(s.choice_id,s.choices[0].id)
        if simulation>=next_input and s.combat_phase==0 and s.pending==0:
            next_input+=2.5
            var chosen={}
            var score=-100
            var imminent=s.counter<=4 and not s.move in [2,5]
            for card in s.hand:
                if card.cost>s.available: continue
                var scores=[6,14,7,10,12 if imminent else -4,12 if imminent else -4,10 if s.hp<=35 else -3,8,9,8,5,-2,12,-2,6,10]
                if scores[card.kind]>score:
                    score=scores[card.kind]
                    chosen=card
            if score<0: main.on_end_turn()
            elif not chosen.is_empty(): main.test_play(chosen.id,chosen.target)
        main.test_advance(1.0/60.0)
        simulation+=1.0/60.0
        var start=Time.get_ticks_usec()
        await process_frame
        await RenderingServer.frame_post_draw
        if i>60:
            times.append((Time.get_ticks_usec()-start)/1000.0)
            draws.append(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
    times.sort()
    var sum=0.0
    for value in times: sum+=value
    print("DEMO_PERF result=",main.test_snapshot().result," simulated_seconds=",simulation," samples=",times.size()," mean_frame_wait_ms=",sum/max(1,times.size())," p95_frame_wait_ms=",times[int(times.size()*0.95)]," peak_draw_calls=",draws.max())
    main.test_advance(3.1)
    await process_frame
    print("DEMO_PERF_PASS")
    quit()
