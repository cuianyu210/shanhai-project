"""Sync the approved recordings to Wwise Originals and build the Windows banks."""
import argparse
import json
import shutil
import struct
import subprocess
from pathlib import Path

import soundfile as sf

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / 'art/audio/Shanhai/Shanhai.wproj'
BANKS = ROOT / 'Wwise/GeneratedSoundBanks'


def sync_originals():
    originals = PROJECT.parent / 'Originals/SFX'
    originals.mkdir(parents=True, exist_ok=True)
    cues = sorted((ROOT / 'audio/feedback').glob('*.wav'))
    for cue in cues:
        shutil.copyfile(cue, originals / cue.name)
    score = json.loads((ROOT / 'art/audio/provenance.json').read_text('utf-8'))['arrangement']
    audio, rate = sf.read(ROOT / 'art/audio/tanggu_wind.flac', dtype='float32')
    start, end = score['loop_start_sample'], score['loop_end_sample']
    if rate != score['sample_rate'] or audio.shape != (end, 2) or not 0 < start < end:
        raise ValueError('Tanggu master does not match provenance.json')
    wave = originals / 'Tanggu.wav'
    sf.write(wave, audio, rate, subtype='PCM_24')
    # Wwise 2026.1 converts the source endpoint to an inclusive index in the WEM.
    with wave.open('r+b') as f:
        f.seek(0, 2)
        f.write(struct.pack('<4s16I', b'smpl', 60, 0, 0, round(1e9/rate), 60, 0, 0, 0, 1, 0,
                            0, 0, start, end, 0, 0))
        size = f.tell()
        f.seek(4)
        f.write(struct.pack('<I', size-8))
    return start, end, {'Play_' + cue.stem for cue in cues}


def check_bank(name, expected):
    path = BANKS / 'Windows' / f'{name}.json'
    info = json.loads(path.read_text('utf-8-sig'))['SoundBanksInfo']
    bank = next(b for b in info['SoundBanks'] if b['ShortName'] == name)
    events = {event['Name'] for event in bank['Events']}
    if events != expected:
        raise ValueError(f'{name}: missing {expected-events}, unexpected {events-expected}')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--console', type=Path, default=Path('D:/Audiokinetic/Wwise2026.1.5.9357/Authoring/x64/Release/bin/WwiseConsole.exe'))
    args = cli.parse_args()
    start, end, effects = sync_originals()
    subprocess.run([args.console, 'generate-soundbank', PROJECT, '--platform', 'Windows',
                    '--abort-on-load-issues', '--root-output-path', BANKS,
                    '--soundbank-path', 'Windows', BANKS/'Windows'], check=True)
    check_bank('BattleMusic', {'Play_Tanggu'})
    check_bank('BattleEffects', effects)
    music = (BANKS/'Windows/BattleMusic.bnk').read_bytes()
    smpl = music.index(b'smpl')
    loop = struct.unpack_from('<II', music, smpl + 8 + 36 + 8)
    if loop != (start, end - 1):
        raise ValueError(f'Unexpected Wwise loop samples: {loop}')
    print(f'Checked {len(effects)} effects and Tanggu loop {loop}')
    for bank in ('Init','BattleMusic','BattleEffects'):
        path = BANKS/'Windows'/f'{bank}.bnk'
        print(bank, path.stat().st_size)


if __name__ == '__main__':
    main()
