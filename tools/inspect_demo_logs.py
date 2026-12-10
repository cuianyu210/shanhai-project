"""Read or package one local Shanhai diagnostic session. Never uploads data."""
from pathlib import Path
from collections import Counter
import argparse
import json
import re
import zipfile

ROOT = Path(__file__).resolve().parents[1]
def read_session(directory):
    manifest = json.loads((directory / "session.json").read_text(encoding="utf-8"))
    if manifest.get("producer") != "shanhai_demo":
        raise ValueError("Not a Shanhai diagnostic session")
    if not re.fullmatch(r"run-\d+-\d+-\d+", manifest.get("session", "")) or manifest["session"] != directory.name:
        raise ValueError("Invalid session directory identity")
    rows = []
    partial = []
    for file in sorted(directory.glob("events-*.jsonl")):
        if not file.is_file() or file.is_symlink():
            partial.append(f"{file.name}:not-a-regular-file")
            continue
        for line_no, line in enumerate(file.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
            try:
                row = json.loads(line)
                if row.get("session") != manifest["session"]:
                    raise ValueError("wrong session id")
                rows.append(row)
            except (ValueError, TypeError):
                partial.append(f"{file.name}:{line_no}")
    rows.sort(key=lambda row: row["seq"])
    return manifest, rows, partial

def summarize(directory, manifest, rows, partial):
    counts = Counter(row.get("event", "") for row in rows)
    errors = [r for r in rows if r.get("level") == "ERROR"]
    warnings = [r for r in rows if r.get("level") == "WARN"]
    rejected = [r for r in rows if r.get("event", "").endswith(".rejected")]
    heartbeats = [r["data"] for r in rows if r.get("event") == "runtime.heartbeat"]
    timeline = [r for r in rows if r.get("event", "").startswith(("input.", "combat.queue.", "combat.turn.", "engine.error", "ui.ending", "session.finished"))][-30:]
    lines = [
        "# Shanhai Demo diagnostic report",
        f"Session: {manifest['session']}",
        f"Directory: {directory}",
        f"Status: {manifest.get('status')} (open may mean still running or no normal shutdown; it does not prove a crash)",
        f"Build: {manifest.get('metadata', {}).get('build_id', 'unknown')}",
        f"Engine: {manifest.get('metadata', {}).get('engine', 'unknown')}",
        f"Test harness: {manifest.get('metadata', {}).get('test_harness', False)}",
        f"Retained records: {len(rows)}; errors: {len(errors)}; warnings: {len(warnings)}; rejected requests: {len(rejected)}",
        f"Whole-session level counts (written on normal exit): {manifest.get('level_counts', 'not finalized')}",
        f"Partial/invalid lines: {partial}",
        f"Retained sequence: {rows[0]['seq'] if rows else '-'} .. {rows[-1]['seq'] if rows else '-'}",
        "A retained sequence starting above 1 indicates rotated-out history.",
        "",
        "## Event counts",
        *[f"- {name}: {count}" for name, count in sorted(counts.items())],
        "",
        "## Errors and recent warnings",
        *[json.dumps(r, ensure_ascii=False) for r in (errors[-10:] + warnings[-10:])],
        "",
        "## Recent input / resolution timeline",
    ]
    for row in timeline:
        data = row.get("data", {})
        details = data.get("details", data)
        lines.append(f"{row['seq']} +{row['elapsed_ms']}ms {row['level']} {row['event']}: " + json.dumps(details, ensure_ascii=False)[:1800])
    if heartbeats:
        lines += ["", "## Frame observations", f"Max frame gap: {max(h.get('max_frame_ms',0) for h in heartbeats):.2f} ms",
                  f"Max Rust update: {max(h.get('max_update_ms',0) for h in heartbeats):.2f} ms"]
    for row in reversed(rows):
        data = row.get("data", {})
        state = data.get("after") or data.get("state")
        if state:
            lines += ["", "## Last recorded battle state", json.dumps(state, ensure_ascii=False, indent=2)]
            break
    return "\n".join(lines) + "\n"

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--session", type=Path, help="Exact run-* directory; otherwise use the most recent session")
    parser.add_argument("--root", type=Path, default=ROOT / "output" / "logs")
    parser.add_argument("--pack", action="store_true", help="Create a local ZIP under output/bug-reports; does not upload")
    args = parser.parse_args()
    if args.session:
        directory = args.session.resolve()
    else:
        candidates = [p for p in args.root.glob("run-*") if p.is_dir() and (p / "session.json").is_file()]
        if not candidates:
            parser.error("No sessions found. Run the game first, or provide --root / --session.")
        directory = max(candidates, key=lambda p: p.stat().st_mtime_ns).resolve()
    manifest, rows, partial = read_session(directory)
    report = summarize(directory, manifest, rows, partial)
    report_path = directory / "report.txt"
    report_path.write_text(report, encoding="utf-8")
    print(f"REPORT {report_path}")
    print(f"SESSION {manifest['session']} status={manifest.get('status')} records={len(rows)} errors={sum(r.get('level')=='ERROR' for r in rows)} partial_lines={len(partial)}")
    if args.pack:
        dest = ROOT / "output" / "bug-reports"
        dest.mkdir(parents=True, exist_ok=True)
        output = dest / f"{manifest['session']}.zip"
        with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            for file in [directory / "session.json", report_path, *sorted(directory.glob("events-*.jsonl"))]:
                if file.is_file() and not file.is_symlink():
                    archive.write(file, arcname=f"{manifest['session']}/{file.name}")
        print(f"LOCAL_ZIP {output}")

if __name__ == "__main__":
    main()
