extends ColorRect

const BATTLE := "res://Main.tscn"

# Keep resources alive across Rust's validation and scene instantiation.
var loaded: Dictionary = {}

func _ready() -> void:
	var started := Time.get_ticks_msec()
	var hold := get_tree().create_timer(1.2)
	var gpu := RenderingServer.get_rendering_device() != null
	var paths: Array[String] = [BATTLE]
	var catalog = JSON.parse_string(FileAccess.get_file_as_string("res://content/opening.json"))
	for stage in catalog.stages:
		paths.append(stage.presentation.scene)
	for encounter in catalog.encounters:
		if encounter.get("regression_scene"): paths.append(encounter.regression_scene)
	for card in catalog.cards:
		paths.append(card.portrait)
	for path in paths:
		if loaded.has(path): continue
		# Fan out atlas decoding only with a real rendering device.
		var parallel := gpu and path.ends_with(".tscn")
		if ResourceLoader.load_threaded_request(path, "", parallel) != OK:
			push_error("Could not request startup resource: " + path)
			continue
		loaded[path] = null
	for path in loaded:
		while ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_IN_PROGRESS:
			await get_tree().process_frame
		loaded[path] = ResourceLoader.load_threaded_get(path)
	var battle := loaded.get(BATTLE) as PackedScene
	if not battle:
		battle = load(BATTLE) as PackedScene
		if not battle:
			push_error("Failed to load " + BATTLE)
			return
	if hold.time_left > 0: await hold.timeout
	var intro := create_tween()
	intro.tween_property($Logo, "modulate:a", 0.0, 0.8).set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_IN_OUT)
	await intro.finished
	var black_at := Time.get_ticks_msec()
	await get_tree().process_frame
	# Leave the black background in the tree until the battle has run _ready.
	var tree := get_tree()
	var main := battle.instantiate()
	tree.root.add_child(main)
	tree.current_scene = main
	var ready_at := Time.get_ticks_msec()
	print("SHANHAI_SPLASH total_ms=", ready_at-started, " handoff_ms=", ready_at-black_at)
	queue_free()
