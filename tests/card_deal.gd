extends SceneTree
# Checks the visible hand-deal sequence through the test harness.
var main: Node
var hand: Control

func _initialize():
	main=load("res://Main.tscn").instantiate()
	root.add_child(main)
	current_scene=main
	main.set_process(false)
	hand=main.get_node("StageLayer/CombatRoom/CombatUi/HandAnchor")
	call_deferred("verify")

func advance(seconds:float):
	var remaining=seconds
	while remaining>0.000001:
		var dt=min(remaining,0.05)
		main.test_advance(dt)
		remaining-=dt

func card_for(data:Dictionary)->Control:
	return hand.get_node("HandCard"+str(data.id))

func shot(name:String):
	if OS.get_environment("SHANHAI_DEAL_CAPTURE")!="1":return
	await RenderingServer.frame_post_draw
	DirAccess.make_dir_recursive_absolute("res://output/card_deal")
	root.get_texture().get_image().save_png("res://output/card_deal/"+name+"-"+str(root.size.x)+"x"+str(root.size.y)+".png")

func check_new_deal():
	var data=main.test_snapshot().hand
	assert(data.size()==5)
	advance(0.05)
	assert(card_for(data[0]).visible,"The leftmost card starts the deal")
	assert(not card_for(data[1]).visible,"The second card waits for its stagger")
	assert(not card_for(data[4]).visible,"The last card must not appear with the first")
	var first_x=card_for(data[0]).position.x
	advance(0.10)
	assert(card_for(data[1]).visible,"The second card starts after the first")
	assert(card_for(data[2]).visible==false,"Cards launch in left-to-right order")
	assert(card_for(data[0]).position.x>first_x,"The first card flies away from the draw pile")
	advance(0.75)
	for card in data:
		assert(card_for(card).visible,"Every dealt card reaches the hand")
	for i in range(data.size()-1):
		assert(card_for(data[i]).position.x<card_for(data[i+1]).position.x,"Cards land from left to right")

func capture_sequence():
	main.test_skip_tutorial()
	await process_frame
	advance(0.05)
	await shot("first")
	advance(0.10)
	await shot("second")
	advance(0.75)
	await shot("complete")

func verify():
	check_new_deal()
	main.test_skip_tutorial()
	await process_frame
	check_new_deal()
	main.on_end_turn()
	for _i in range(100):
		advance(0.05)
		if main.test_snapshot().turn==2:
			break
	assert(main.test_snapshot().turn==2,"Ending the turn draws the next hand")
	check_new_deal()
	if OS.get_environment("SHANHAI_DEAL_CAPTURE")=="1":
		await capture_sequence()
	print("CARD_DEAL_PASS tutorial=true formal=true ordered=true next_turn=true")
	main.queue_free()
	await process_frame
	await create_timer(0.2).timeout
	quit()
