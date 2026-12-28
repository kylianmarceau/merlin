"""Writes every file for the colourways named on the command line. python export.py OUT PAINT SMALL TINY id..."""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from tint import *; from colours import WAYS, DARK
from PIL import ImageFilter
out, big, small, tiny, *ids = sys.argv[1:]
P, Q, Q16 = Paint(big), Paint(small), Paint(tiny)
def area(im, size):
    """Shrink in linear light, premultiplied, so edges stay clean."""
    a = np.asarray(im).astype(np.float32) / 255; al = a[..., 3:]; c = lin(a[..., :3]) * al; x = np.concatenate([c, al], -1)
    ch = [np.asarray(Image.fromarray(x[..., i]).resize((size, size), Image.BOX if im.width % size == 0 else Image.HAMMING)) for i in range(4)]
    a = np.clip(ch[3], 0, 1); rgb = np.stack([np.divide(ch[i], a, out=np.zeros_like(a), where=a > 1e-3) for i in range(3)], -1)
    return Image.fromarray((np.concatenate([np.clip(srgb(np.clip(rgb, 0, 1)), 0, 1), a[..., None]], -1) * 255 + .5).astype(np.uint8))
def footprint(full):
    """Apple's footprint: an 824px tile on a 1024px canvas, with the usual soft shadow."""
    t = area(full, round(1024 * 824 / 944)); o = (1024 - t.width) // 2; base = Image.new('RGBA', (1024, 1024)); a = Image.new('L', (1024, 1024)); a.paste(t.getchannel('A'), (o, o + 10))
    sh = Image.new('RGBA', (1024, 1024), (0, 0, 0, 255)); sh.putalpha(a.filter(ImageFilter.GaussianBlur(11)).point(lambda v: int(v * .28))); base.alpha_composite(sh); base.alpha_composite(t, (o, o)); return base
edge = lambda im, n: area(im.crop([v * im.width // 1024 for v in (40, 40, 984, 984)]), n)       # the tile alone, edge to edge
save = lambda im, name: (os.makedirs(os.path.dirname(f'{out}/{name}'), exist_ok=True), im.save(f'{out}/{name}', optimize=True))
flower = lambda w: area(P.image(w, 2048, flower=True, square=True).crop((80, 80, 1968, 1968)), 1024)
fill = lambda w: {'solid': 'srgb:%.5f,%.5f,%.5f,1.00000' % tuple(int(w['tile'][k:k + 2], 16) / 255 for k in (1, 3, 5))}
for w in WAYS:
    i = w['id']
    if i not in ids: continue
    full = P.image(w, 2048); base = footprint(full); save(area(base, 512), f'icons/MerlinAppIcon-{"default" if w is WAYS[0] else i}.png'); print(i, flush=True)
    if w is not WAYS[0]: continue
    # The default's other pictures. Below 128px it is drawn again: a larger flower and calmer paint.
    save(area(full, 1024), 'tile-1024.png'); save(base, 'icon-1024.png')
    for n in (16, 32, 64, 128, 256): save(edge((Q16 if n < 32 else Q if n < 128 else P).image(w, 1024 if n < 128 else 2048), n), f'tile-{n}.png')
    for n in (16, 32, 64, 128, 256, 512):
        q = Q16 if n < 32 else Q if n < 128 else None; save(area(footprint(q.image(w, 2048)) if q else base, n), f'icon-{n}.png')
    # Icon Composer's file for macOS 26 and later: macOS draws the tile, so the layer is the flower and its shadow, edge to edge.
    # In dark mode and in the tinted and clear styles it is the other colourway.
    n = next(x for x in WAYS if x['id'] == DARK); save(flower(w), 'AppIcon.icon/Assets/tulip.png'); save(flower(n), 'AppIcon.icon/Assets/tulip-dark.png')
    look = {'fill-specializations': [{'value': fill(w)}, {'appearance': 'dark', 'value': fill(n)}]}
    art = {'image-name-specializations': [{'value': 'tulip.png'}] + [{'appearance': a, 'value': 'tulip-dark.png'} for a in ('dark', 'tinted')]}
    json.dump({**look, 'groups': [{'layers': [{'glass': False, **art, 'name': 'Tulip'}], 'shadow': {'kind': 'neutral', 'opacity': 0}, 'translucency': {'enabled': False, 'value': .1}}], 'supported-platforms': {'squares': 'shared'}}, open(f'{out}/AppIcon.icon/icon.json', 'w'), indent=2)
