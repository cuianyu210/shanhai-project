extends "res://addons/Wwise/runtime/wwise_runtime_manager.gd"

func _init() -> void:
    # Use the offline mixer for both headless and muted GPU checks.
    if DisplayServer.get_name() == "headless" or AudioServer.get_driver_name() == "Dummy":
        ProjectSettings.set_setting("wwise/audio_manager/enable_offline_rendering", true)
    super()
