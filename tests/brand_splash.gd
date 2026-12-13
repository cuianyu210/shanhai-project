extends SceneTree

func _initialize() -> void:
	call_deferred("verify")

func verify() -> void:
	var scene := ProjectSettings.get_setting("application/run/main_scene") as String
	var splash := (load(scene) as PackedScene).instantiate()
	root.add_child(splash)
	current_scene = splash
	var logo := splash.get_node("Logo") as TextureRect
	assert(splash.color == Color.BLACK)
	assert(logo.texture.resource_path == ProjectSettings.get_setting("application/boot_splash/image"))
	assert(logo.texture.get_size() == Vector2(1600, 900))
	var previous := 1.0
	var saw_fade := false
	var started := Time.get_ticks_msec()
	var black_at := 0
	var gap := false
	var held := 0.0
	var canvas_at_black := 0
	var draw_at_black := 0
	while Time.get_ticks_msec() - started < 20000:
		await process_frame
		if current_scene == null:
			gap = true
			continue
		if current_scene != splash: break
		var alpha := logo.modulate.a
		assert(alpha <= previous)
		if alpha == 1.0: held += root.get_process_delta_time()
		if alpha == 0.0 and black_at == 0:
			black_at = Time.get_ticks_msec()
			canvas_at_black = Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_CANVAS)
			draw_at_black = Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_DRAW)
		if alpha > 0.25 and alpha < 0.75: saw_fade = true
		previous = alpha
	assert(held >= 1.0 and saw_fade and previous == 0.0)
	await process_frame
	print("BRAND_TIMING total_ms=",Time.get_ticks_msec()-started," black_ms=",Time.get_ticks_msec()-black_at," empty_scene=",gap)
	assert(not gap, "Splash detached before the battle was ready")
	assert(Time.get_ticks_msec()-black_at < 1000, "Long synchronous load after the logo faded")
	assert(current_scene.scene_file_path == "res://Main.tscn")
	assert(current_scene.has_node("StageLayer/CombatRoom/CombatSceneContainer/BattleMusic"))
	if DisplayServer.get_name() != "headless":
		await RenderingServer.frame_post_draw
		var pixels := root.get_texture().get_image()
		pixels.resize(160, 90)
		var colored := 0
		for x in 160:
			for y in 90:
				if pixels.get_pixel(x, y).s > 0.07: colored += 1
		assert(colored > 500, "Battle first frame was blank")
		print("BRAND_GPU canvas_delta=", Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_CANVAS)-canvas_at_black,
			" draw_delta=", Performance.get_monitor(Performance.PIPELINE_COMPILATIONS_DRAW)-draw_at_black,
			" colored_pixels=", colored)
	print("BRAND_SPLASH_PASS hold=true fade=true battle=true")
	quit()
