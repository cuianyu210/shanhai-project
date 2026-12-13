@tool
extends EditorPlugin

var exporter := RustExport.new()

func _enter_tree() -> void:
    add_export_plugin(exporter)

func _exit_tree() -> void:
    remove_export_plugin(exporter)

class RustExport extends EditorExportPlugin:
    func _get_name() -> String:
        return "ShanhaiRust"

    func _export_begin(features: PackedStringArray, debug: bool, _path: String, _flags: int) -> void:
        if not features.has("windows"):
            return
        var profile := "debug" if debug else "release"
        var target := ProjectSettings.globalize_path("res://rust/target")
        var args := PackedStringArray(["build", "--offline", "--locked", "--manifest-path",
            ProjectSettings.globalize_path("res://rust/Cargo.toml"), "--target-dir", target])
        if not debug:
            args.append("--release")
        var output := []
        var result := OS.execute("cargo.exe", args, output, true, false)
        var dll := target.path_join(profile).path_join("shanhai_project.dll")
        if result != 0 or not FileAccess.file_exists(dll):
            var message := "Cargo %s failed (%d). Do not use this package.\n%s" % [profile, result, "\n".join(output)]
            get_export_platform().add_message(EditorExportPlatform.EXPORT_MESSAGE_ERROR, "Rust", message)
            push_error(message)
            return
        print("SHANHAI_EXPORT_RUST ", profile, " sha256=", FileAccess.get_sha256(dll))
