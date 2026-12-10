extends SceneTree

func _initialize():
	assert(ProjectSettings.get_setting("application/config/icon")=="res://images/branding/shanhai.png")
	assert(ProjectSettings.get_setting("application/config/windows_native_icon")=="res://images/branding/shanhai.ico")
	var preset=ConfigFile.new()
	assert(preset.load("res://export_presets.cfg")==OK)
	assert(preset.get_value("preset.0.options","application/icon")=="res://images/branding/shanhai.ico")
	assert(preset.get_value("preset.0.options","application/console_wrapper_icon")=="res://images/branding/shanhai.ico")
	var artwork=load("res://images/branding/shanhai.png") as Texture2D
	assert(artwork!=null and artwork.get_width()==1024 and artwork.get_height()==1024)
	assert(FileAccess.file_exists("res://images/branding/shanhai.ico"))
	print("ICON_CONFIG_PASS artwork=true native_windows_icon=true export_icon=true")
	quit()
