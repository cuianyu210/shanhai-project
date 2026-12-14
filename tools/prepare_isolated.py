"""Copy production inputs, excluding reference folders and stale build/import caches.
This never deletes or mutates the source checkout. Destination must not exist.
"""
from pathlib import Path
import argparse
import shutil
parser=argparse.ArgumentParser()
parser.add_argument("destination")
args=parser.parse_args()
source=Path(__file__).resolve().parents[1]
destination=Path(args.destination).resolve()
if destination==source or source in destination.parents:
    raise SystemExit("Choose a fresh directory outside the source checkout.")
if destination.exists():
    raise SystemExit("Destination must not already exist.")
def ignore(directory,names):
    path = Path(directory).relative_to(source).as_posix()
    if path == 'tools/Shanhai.Advisor':
        return [name for name in names if name in ('bin', 'obj')]
    if path == 'art/audio/Shanhai':
        return [name for name in names if name in ('.cache', 'Originals') or name.endswith(('.wsettings','.validationcache'))]
    if path == 'addons/Wwise/native/lib':
        return [name for name in names if name != 'win64']
    if path.startswith('addons/Wwise/native/lib/win64/'):
        return [name for name in names if name.endswith(('.pdb','.lib','.exp'))]
    excluded={".git",".godot",".idea","target","output","Saved","node_modules","__pycache__","export",
              "AGENTS.md","BRAINSTORM_HANDOFF.md","app_icon_prompt.txt","Humanizer-zh-main.zip"}
    return [name for name in names if name in excluded or name.endswith("forai") or name=="card_game_core.zip"]
shutil.copytree(source,destination,ignore=ignore)
print(destination)
