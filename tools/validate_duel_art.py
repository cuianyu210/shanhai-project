"""Validate the generated assets and runtime references, without an image API."""
from pathlib import Path
import hashlib
import json
from PIL import Image, ImageChops
root=Path(__file__).resolve().parents[1]
catalog=json.loads((root/'content/opening.json').read_text(encoding='utf-8'))
manifest=json.loads((root/'images/creatures/duel/manifest.json').read_text(encoding='utf-8'))
frames=0
for name,clips in manifest['creatures'].items():
    assert (root/'scenes/creatures'/f'{name}.tscn').exists()
    assert len({spec['source_scale'] for spec in clips.values()})==1,(name,'inconsistent cross-clip scale')
    if name == 'jinwu_final':
        neutral = Image.open(root/clips['idle']['path'].removeprefix('res://')).crop((0, 0, 512, 512))
    for clip,spec in clips.items():
        image=Image.open(root/spec['path'].removeprefix('res://')).convert('RGBA')
        size=spec['size'];columns=spec['columns'];count=spec['frames']
        assert count/spec['duration']>=29.99,(name,clip,'below 30fps')
        assert image.size==(columns*size,((count+columns-1)//columns)*size),(name,clip,image.size)
        if clip == 'idle':
            assert spec['loop'] and spec['duration'] >= 3, (name, 'idle cycle too fast')
            excursion = []
        hashes=set()
        for i in range(count):
            frame=image.crop(((i%columns)*size,(i//columns)*size,(i%columns+1)*size,(i//columns+1)*size))
            bounds=frame.getbbox()
            assert bounds and bounds[0]>0 and bounds[1]>0 and bounds[2]<size and bounds[3]<size,(name,clip,i,bounds)
            if clip == 'idle':
                # Ground contact must stay locked; include the last-to-first seam.
                feet = frame.crop((0, size - 48, size, size)).tobytes()
                if i == 0:
                    first_feet = feet
                    prev = image.crop((((count-1)%columns)*size, ((count-1)//columns)*size,
                                       ((count-1)%columns+1)*size, ((count-1)//columns+1)*size))
                assert feet == first_feet, (name, i, 'idle feet slide')
                alpha = frame.getchannel('A')
                diff = ImageChops.difference(alpha, prev.getchannel('A'))
                delta = sum(k*n for k,n in enumerate(diff.histogram())) / sum(k*n for k,n in enumerate(alpha.histogram()))
                assert delta < .012, (name, i, 'idle silhouette jumps', delta)
                silhouette = alpha.point(lambda a: 255 if a > 128 else 0)
                if name == 'jinwu_final':
                    # Tail tips extend below the supporting toes. Test the three
                    # feet separately on the actual ground row of every idle frame.
                    ground = spec['foot_anchor'][1]
                    for left, right in ((76, 141), (165, 224), (239, 295)):
                        contact = silhouette.crop((left, ground, right, ground+1)).histogram()[255]
                        assert contact >= 20, (name, i, 'floating foot', left, contact)
                    assert not silhouette.crop((320, 0, 512, 220)).getbbox(), 'Jinwu wings raised at rest'
                    excursion.append(silhouette.crop((0, 286, 160, 333)).getbbox()[0])
                else:
                    # Compare the shoulder contour, not tail-tip travel or painted noise.
                    excursion.append(silhouette.crop((340, 0, 352, 395)).getbbox()[1])
                prev = frame
            hashes.add(hashlib.sha256(frame.tobytes()).digest())
            frames+=1
        if clip == 'idle':
            movement = max(excursion) - min(excursion)
            print(name, 'breathing excursion (source px)', movement)
            assert 6 <= movement <= 16, (name, 'breath too faint or exaggerated', movement)
        if name == 'jinwu_final' and clip != 'idle':
            assert image.crop((0, 0, size, size)).tobytes() == neutral.tobytes(), (clip, 'start pose')
            if spec['return_to_idle']:
                assert frame.tobytes() == neutral.tobytes(), (clip, 'return pose')
        assert len(hashes)>=count*.8,(name,clip,'too many repeated frames',len(hashes),count)
for stage in catalog['stages']:
    assert (root/stage['presentation']['scene'].removeprefix('res://')).exists()
for card in catalog['cards']:
    assert (root/card['portrait'].removeprefix('res://')).exists(),card['id']
    assert card['portrait'].startswith('res://images/cards/duel/'),card['id']
assert catalog['stages'][0]['presentation']['scene']=='res://scenes/creatures/zheng_young.tscn'
print('DUEL_ART_PASS',len(manifest['creatures']),'creatures',frames,'frames',len(catalog['cards']),'card references')
