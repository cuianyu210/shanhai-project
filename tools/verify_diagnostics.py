"""Verify actual diagnostic session contents after the engine probe."""
import argparse
from pathlib import Path
from inspect_demo_logs import read_session

p=argparse.ArgumentParser()
p.add_argument("--root",type=Path,default=Path(__file__).resolve().parents[1]/"output/logs")
p.add_argument("--session",type=Path)
p.add_argument("--expect-error",action="store_true")
args=p.parse_args()
if args.session:
    directory=args.session
else:
    candidates=[d for d in args.root.glob("run-*") if (d/"session.json").is_file()]
    assert candidates,"No diagnostic run found"
    directory=max(candidates,key=lambda d:d.stat().st_mtime_ns)
manifest,rows,partial=read_session(directory)
assert not partial,partial
assert manifest["status"]=="closed",manifest
assert manifest["metadata"]["build_id"]
assert rows[0]["seq"]==1
assert all(b["seq"]==a["seq"]+1 for a,b in zip(rows,rows[1:]))
assert rows[-1]["event"]=="session.finished"
warning=next(r for r in rows if r["event"]=="engine.error" and "SHANHAI_DIAGNOSTIC_WARNING_PROBE" in str(r["data"]))
assert warning["level"]=="WARN"
assert any("diagnostic_smoke.gd" in s for s in warning["data"]["script_backtraces"])
reject=next(r for r in rows if r["event"]=="combat.submit.rejected")
assert reject["data"]["reason"]=="InvalidTarget"
assert reject["data"]["before"]==reject["data"]["after"]
assert any(r["event"]=="combat.queue.resolved" and r["data"]["after"]["boss"]["health"]==314 for r in rows)
errors=[r for r in rows if r["level"]=="ERROR"]
if args.expect_error:
    assert len(errors)==1,errors
    assert "SHANHAI_DIAGNOSTIC_ERROR_PROBE" in str(errors[0]["data"])
else:
    assert not errors,errors
print(f"DIAGNOSTIC_LOG_CHECK_PASS records={len(rows)} warning_backtrace=captured expected_errors={len(errors)} path={directory}")
