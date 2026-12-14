"""Isolated WeChat port probes. Run from the project with Python 3.10+."""

import argparse
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GODOT = "D:/UECodes/godot/Godot_v4.7.2-stable_mono_win64/Godot_v4.7.2-stable_mono_win64_console.exe"
CASES = {
    "size",
    "wrong_target",
    "tutorial_lock",
    "attack",
    "defend",
    "turn",
    "full_tutorial",
    "pile_open",
    "pile_readonly_close",
    "drag_focus",
    "focus",
    "drag_pause",
    "pause",
    "drag_canceled",
    "canceled",
    "drag_second",
    "second",
    "direct",
    "choice_open",
    "choice_no_turn",
    "selection_survives",
    "choice_confirm",
}
MIB = 1024**2


def export_errors(code, text):
    errors = re.findall(
        r"^(?:ERROR:|SCRIPT ERROR:|WARNING: GDExtension:).*", text, re.MULTILINE
    )
    return ([f"exit={code}"] if code else []) + errors


def check_touch(code, text, expected):
    rows = [
        json.loads(line) for line in re.findall(r"^WX_CASE (.*)", text, re.MULTILINE)
    ]
    end = re.findall(r"^WX_DONE checks=(\d+) failed=(\d+)$", text, re.MULTILINE)
    if any(type(r.get("pass")) is not bool for r in rows):
        raise ValueError("Invalid verdict")
    failures = sum(not r["pass"] for r in rows)
    if (
        len(rows) != len(expected)
        or {r["case"] for r in rows} != expected
        or end != [(str(len(rows)), str(failures))]
        or export_errors(0, text)
        or code != int(failures > 0)
    ):
        raise ValueError("Incomplete or inconsistent touch run, see log")
    return {r["case"]: r for r in rows}


def size_checks(main, total):
    # Use developer-tool measurements. A Web PCK does not determine upload size.
    if main is None and total is None:
        return None, None
    if main is None or total is None or not 0 < main <= total:
        raise ValueError("Supply both measured package sizes in bytes")
    return main <= 4 * MIB, total <= 30 * MIB


def measure_atlases(root):
    catalog = json.loads((root / "content/opening.json").read_text(encoding="utf8"))
    scenes = {stage["presentation"]["scene"] for stage in catalog["stages"]}
    scenes.update(
        e["regression_scene"]
        for e in catalog["encounters"]
        if e.get("regression_scene")
    )
    textures = set()
    for scene in scenes:
        data = (root / scene.removeprefix("res://")).read_text(encoding="utf8")
        textures.update(
            re.findall(r'path="res://(images/creatures/duel/[^"\n]+\.png)"', data)
        )
    if not textures:
        raise ValueError("No referenced actor textures measured")
    sizes = {}
    for name in sorted(textures):
        with (root / name).open("rb") as image:
            header = image.read(24)
            if not header.startswith(b"\x89PNG\r\n\x1a\n"):
                raise ValueError(name)
            sizes[name] = struct.unpack(">II", header[16:])
    return {
        "count": len(sizes),
        "base_rgba_bytes": sum(w * h * 4 for w, h in sizes.values()),
        "over_4096": {p: wh for p, wh in sizes.items() if max(wh) > 4096},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--godot", default=GODOT)
    parser.add_argument(
        "--web-editor", type=Path, help="Standard Godot console executable"
    )
    parser.add_argument(
        "--web-template", type=Path, help="web_dlink_nothreads_release.zip"
    )
    parser.add_argument(
        "--sysroot",
        type=Path,
        help="Optional isolated Rust sysroot for wasm32-unknown-emscripten",
    )
    parser.add_argument("--main-bytes", type=int)
    parser.add_argument("--total-bytes", type=int)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if bool(args.web_editor) != bool(args.web_template):
        parser.error("Supply both --web-editor and --web-template")
    limits = size_checks(args.main_bytes, args.total_bytes)
    out = args.out.resolve() if args.out else ROOT / "output" / "wx-tests"
    out.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(dir=out, prefix="run-"))
    print("Report", out, flush=True)
    results = {}

    def record(name, passed, detail):
        status = "NOT_RUN" if passed is None else ("PASS" if passed else "FAIL")
        results[name] = {"status": status, "detail": detail}
        (out / "results.json").write_text(
            json.dumps(results, ensure_ascii=False, indent=2), encoding="utf8"
        )
        print(status, name, str(detail)[:190], flush=True)

    with tempfile.TemporaryDirectory(prefix="shanhai-wx-") as temp:
        project = Path(temp) / "project"
        subprocess.run(
            [sys.executable, ROOT / "tools/prepare_isolated.py", project], check=True
        )
        env = dict(
            os.environ,
            SHANHAI_SEED="42",
            SHANHAI_ADVISOR="0",
            SHANHAI_LOG_DIR=str(out / "sessions"),
            CARGO_TARGET_DIR=str(project / "rust/target"),
        )
        for key in (
            "SHANHAI_LEGACY_VALIDATION",
            "SHANHAI_PACKED_CATALOG_SHA256",
            "GODOT_SCRIPT_ENCRYPTION_KEY",
        ):
            env.pop(key, None)

        def run(name, command, **extra):
            with (out / (name + ".log")).open("wb") as log:
                try:
                    proc = subprocess.run(
                        command,
                        check=False,
                        cwd=project,
                        env=env | extra,
                        stdout=log,
                        stderr=subprocess.STDOUT,
                        timeout=600,
                    )
                    code = proc.returncode
                except (OSError, subprocess.TimeoutExpired) as exc:
                    log.write(str(exc).encode())
                    code = -1
            return code, (out / (name + ".log")).read_text(
                encoding="utf8", errors="replace"
            )

        a = measure_atlases(project)
        record("atlas_4096_profile", not a["over_4096"], a)
        record("main_package", limits[0], args.main_bytes)
        record("total_package", limits[1], args.total_bytes)
        flags = ["--locked", "--offline", "--manifest-path", "rust/Cargo.toml"]
        editor = [args.godot, "--headless", "--path", "."]
        code, text = run(
            "model", ["cargo", "test", *flags, "--test", "mobile_contract"]
        )
        record(
            "model",
            code == 0
            and bool(re.search(r"test result: ok\. [1-9]\d* passed; 0 failed", text)),
            text[-180:],
        )
        code, text = run(
            "harness", ["cargo", "build", *flags, "--features", "test-harness"]
        )
        record("harness", code == 0, code)
        if code == 0:
            code, text = run(
                "import", [*editor, "--editor", "--import", "--fixed-fps", "1000000"]
            )
            record("import", not export_errors(code, text), export_errors(code, text))
        if code == 0:
            for size in ["844x390", "800x360", "390x844", "1024x768"]:
                code, text = run(
                    size,
                    [
                        *editor,
                        "--script",
                        "res://tests/wx_touch.gd",
                        "--fixed-fps",
                        "60",
                        "--quit-after",
                        "600",
                    ],
                    WX_DIMS=size,
                )
                try:
                    rows = check_touch(code, text, CASES)
                    metric = json.loads(
                        re.findall(r"^WX_METRIC (.*)", text, re.MULTILINE)[0]
                    )
                except (IndexError, ValueError, KeyError) as e:
                    record(size, False, str(e))
                    continue
                record(
                    size,
                    all(r["pass"] for r in rows.values()),
                    {
                        "failed": [k for k, v in rows.items() if not v["pass"]],
                        "metrics": metric,
                        "cases": rows,
                    },
                )
        else:
            record("touch", None, "Desktop build/import failed")

        code, text = run("default_build", ["cargo", "build", *flags])
        record("default_build", code == 0, code)
        if code == 0:
            code, text = run(
                "production",
                [
                    *editor,
                    "--script",
                    "res://tests/production_smoke.gd",
                    "--quit-after",
                    "300",
                ],
            )
            record(
                "production",
                not export_errors(code, text) and "PRODUCTION_SMOKE_PASS" in text,
                export_errors(code, text),
            )

        # Windows staging intentionally ships win64 only. Measure that pipeline
        # first, then use the local plugin in a separate Web export if available.
        web_lib = Path("addons/Wwise/native/lib/web")
        sound_lib = "libwwise.web.template_release.release.nothreads.wasm"
        record(
            "staged_audio_module",
            any((project / web_lib).rglob(sound_lib)),
            str(web_lib),
        )
        record(
            "web_banks",
            any((project / "Wwise/GeneratedSoundBanks/Web").rglob("*.bnk")),
            "Wwise/GeneratedSoundBanks/Web",
        )
        if args.web_editor:
            # Keep temporary Cargo fingerprint JSONs out of the Web resource probe.
            (project / "rust/target/.gdignore").touch()
            preset = project / "export_presets.cfg"
            raw = preset.read_text(encoding="utf8")
            filters = "\n".join(
                line
                for line in raw.split("[preset.0.options]", 1)[0].splitlines()
                if line.startswith(("include_filter=", "exclude_filter="))
            )
            slot = (
                max(map(int, re.findall(r"^\[preset\.(\d+)\]$", raw, re.MULTILINE))) + 1
            )
            preset.write_text(
                raw
                + f'''
[preset.{slot}]
name="WebReview"
platform="Web"
runnable=false
export_filter="all_resources"
{filters}
export_path=""
[preset.{slot}.options]
variant/extensions_support=true
variant/thread_support=false
custom_template/release="{args.web_template.resolve().as_posix()}"
''',
                encoding="utf8",
            )

            def web(name):
                folder = Path(temp) / name
                folder.mkdir()
                code, text = run(
                    name,
                    [
                        args.web_editor.resolve(),
                        "--headless",
                        "--path",
                        ".",
                        "--fixed-fps",
                        "1000000",
                        "--export-release",
                        "WebReview",
                        folder / "index.html",
                    ],
                )
                files = {
                    p.name: p.stat().st_size for p in folder.iterdir() if p.is_file()
                }
                errors = export_errors(code, text)
                required = [
                    "index.html",
                    "index.pck",
                    "index.wasm",
                    "index.side.wasm",
                    "index.js",
                    sound_lib,
                ]
                missing = [f for f in required if not files.get(f)]
                if not any(
                    "shanhai" in f.lower() and f.endswith(".wasm") and n > 0
                    for f, n in files.items()
                ):
                    missing.append("shanhai_project Web extension")
                record(
                    name,
                    not errors and not missing,
                    {
                        "exit": code,
                        "missing": missing,
                        "errors": errors,
                        "files": files,
                    },
                )

            web("web_staged")
            if (ROOT / web_lib).exists() and not (project / web_lib).exists():
                shutil.copytree(ROOT / web_lib, project / web_lib)
                web("web_with_local_wwise")
        else:
            record("web_export", None, "Provide the standard editor and Web template")

        target = "wasm32-unknown-emscripten"
        if args.sysroot:
            env["CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS"] = (
                "--sysroot=" + str(args.sysroot.resolve())
            )
        code, installed = run("targets", ["rustup", "target", "list", "--installed"])
        if args.sysroot or target in installed.splitlines():
            cargo = ["cargo", "check", *flags, "--lib", "--target", target]
            for name, opts in [
                ("wasm_default", []),
                (
                    "wasm_optin",
                    [
                        "--features",
                        "godot/experimental-wasm,godot/experimental-wasm-nothreads",
                    ],
                ),
            ]:
                code, text = run(name, cargo + opts)
                record(
                    name,
                    code == 0,
                    {
                        "exit": code,
                        "error": re.findall(r"^error.*", text, re.MULTILINE)[:2],
                    },
                )
            manifest = project / "rust/Cargo.toml"
            original = manifest.read_text(encoding="utf8")
            if '"experimental-threads"' in original:
                manifest.write_text(
                    original.replace(
                        '"experimental-threads"',
                        '"experimental-wasm", "experimental-wasm-nothreads"',
                    ),
                    encoding="utf8",
                )
                code, text = run("wasm_single", cargo)
                record(
                    "wasm_single",
                    code == 0,
                    {
                        "exit": code,
                        "error": re.findall(r"^error.*", text, re.MULTILINE)[:2],
                    },
                )
        else:
            record("wasm", None, "No Rust standard library for " + target)
        record(
            "wechat_device",
            None,
            "WeChat developer tools, Android and iOS require separate runs",
        )
    return int(any(r["status"] == "FAIL" for r in results.values()))


if __name__ == "__main__":
    sys.exit(main())
