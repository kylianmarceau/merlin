"""Makes the new tab pages' tulips from the logo's own outlines and paint. build.sh runs it: new_tab.py PAINT_DIR ART_DIR OUT.
ART_DIR is shell/crates/merlin-shell/src/start_page/art, whose bare keys it reads."""
import math, os, sys
import numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from tint import Paint
from geo import shapes
paint, art, out = sys.argv[1:4]; SH = shapes(); FOOT = (512, 752)
def save(im, name, **k): os.makedirs(os.path.dirname(f'{out}/{name}'), exist_ok=True); im.save(f'{out}/{name}', optimize=True, **k)

# 1. Echo: each petal alone and in no colour, in six pictures one under another: light, shine, tone, warmth, cover, and cover
# blurred for the shadow it casts. merlin-ui's painted_tulip.rs colours and turns them; PETALS there is what this prints.
SCALE = .4       # pixels to a unit of the logo: the largest it is drawn, on a 2x screen
def blurred(a, r):
    """A Gaussian blur, by the product of its spectrum: nothing comes back in over the far edge."""
    m = int(4 * r) + 1; a = np.pad(np.asarray(a, np.float64), m); f = [np.exp(-2 * (np.pi * np.fft.fftfreq(n) * r) ** 2) for n in a.shape]
    return np.fft.irfft2(np.fft.rfft2(a) * f[0][:, None] * f[1][:a.shape[1] // 2 + 1], a.shape)[m:-m, m:-m]
def spread(channels, on):
    """Each channel carried out past the petal's edge, so that no edge pixel mixes with nothing."""
    done, out = on > .5, [np.where(on > .5, x, 0) for x in channels]
    for r in (2, 6, 18, 60):
        w = blurred(on, r); new = (w > .02) & ~done; done |= new
        out = [np.where(new, blurred(x * on, r) / np.maximum(w, 1e-4), o) for x, o in zip(channels, out)]
    return out
tiles, at = [], 0
for i, n in ((1, 'centre'), (2, 'left'), (3, 'right')):
    P = Paint(f'{paint}/p{i}.bin'); s = round(P.K); box = lambda x: x.reshape(P.W // s, s, P.W // s, s).mean((1, 3))
    c = P.cov * (P.ids[0] == i + 1); C = box(c); ch = [box(P.sides[0][k] * c) / np.maximum(C, 1e-4) for k in range(4)]
    ch = spread(ch, (C > .5).astype(float)); blur = blurred(C, 13); ys, xs = np.nonzero(C > .01)
    x0, y0 = (int(v - 34) // 5 * 5 for v in (xs.min(), ys.min())); w, h = (math.ceil((v + 34 - o) / 5) * 5 for v, o in ((xs.max(), x0), (ys.max(), y0)))
    size = (round(w * SCALE), round(h * SCALE)); cut = lambda x: np.asarray(Image.fromarray(x[y0:y0 + h, x0:x0 + w].astype(np.float32)).resize(size, Image.BOX if (1 / SCALE) % 1 == 0 else Image.HAMMING))
    tiles.append([np.clip(v, 0, 1) for v in (cut(ch[0]) / 1.5, cut(ch[1]) / 2.5, (cut(ch[2]) + 1.5) / 3, (cut(ch[3]) + 1.5) / 3, cut(C), cut(blur))])
    print(f'Petal {{ x: {x0}., y: {y0}., width: {size[0]}, height: {size[1]}, at: {at} }}, // {n}'); at += size[0]
H = max(t[0].shape[0] for t in tiles); A = np.zeros((H * 6, at), np.uint8); x = 0
for t in tiles:
    for k, v in enumerate(t): A[k * H:k * H + v.shape[0], x:x + v.shape[1]] = (v * 255 + .5).astype(np.uint8)
    x += t[0].shape[1]
save(Image.fromarray(A), 'tulip-petals.png'); print('petals', A.shape[::-1], 'rows of', H)

# How far open: 1 is the logo and 0 a bud. The same turns as merlin-ui's tulip.rs.
SHUT, DROP, GATHER = 20, 40, {'left': (-42, -1), 'right': (22, -9)}
def posed(o, stem=(490, 534, 984)):
    k = max(0, 1 - o)
    def turn(n, d):
        a = math.radians(d * (1 - o)); c, s = math.cos(a), math.sin(a); g = GATHER[n]
        return [(FOOT[0] + c * (x - FOOT[0]) - s * (y - FOOT[1]) + g[0] * k, FOOT[1] + s * (x - FOOT[0]) + c * (y - FOOT[1]) + g[1] * k) for x, y in SH[n][0]]
    return [('stem', [(stem[0], 690), (stem[1], 690), (stem[1], stem[2]), (stem[0], stem[2])]), ('centre', [(x, y + DROP * (1 - o)) for x, y in SH['centre'][0]]), ('left', turn('left', SHUT)), ('right', turn('right', -SHUT))]

# 2. Keycap: the key's bare face, from the one with the arrow, and the tulip moulded into it, from a bud to a little past open.
arrow = np.asarray(Image.open(f'{art}/keycap/go-return.png').convert('RGBA')).astype(float); face = arrow.copy(); yy, xx = np.indices(arrow.shape[:2])
hole = (yy > 24) & (yy < 122) & (xx > 32) & (xx < 144); ring = (yy > 13) & (yy < 134) & (xx > 20) & (xx < 156) & ~hole
basis = lambda y, x: np.stack([(y / 84 - 1) ** i * (x / 88 - 1) ** j for i in range(4) for j in range(4 - i)], -1); soft = np.clip(blurred(hole.astype(float), 3) * 2, 0, 1)
for c in range(3):       # its own shading, carried under where the arrow was
    fit = np.linalg.lstsq(basis(yy[ring], xx[ring]), arrow[..., c][ring], rcond=None)[0]; face[..., c] = face[..., c] * (1 - soft) + np.clip(basis(yy, xx) @ fit, 0, 255) * soft
save(Image.fromarray(face.astype(np.uint8)), 'keycap/go-blank.png')
STEPS, STEP, SIDE, UP = 17, .08, 104, 8; K = .063 * 2 * UP       # each picture is 52 points square, its foot 38 points down
strip = Image.new('RGBA', (SIDE * STEPS, SIDE))
for f in range(STEPS):
    m = Image.new('L', (SIDE * UP, SIDE * UP)); d = ImageDraw.Draw(m); parts = posed(f * STEP, (484, 540, 922)); at2 = lambda p: [((x - 512) * K + SIDE * UP / 2, (y - 752) * K + 76 * UP) for x, y in p]
    for n, p in parts[1:] + parts[:1]:
        q = at2(p)
        if n == 'stem': q = [(x, max(y, 76 * UP - 6 * K)) for x, y in q]
        else: d.line(q + q[:2], fill=0, width=round(30 * K), joint='curve'); [d.ellipse((x - 15 * K, y - 15 * K, x + 15 * K, y + 15 * K), fill=0) for x, y in q[::9]]
        d.polygon(q, fill=255)
    a = np.asarray(m.resize((SIDE, SIDE), Image.BOX)).astype(float) / 255; y = np.clip((np.arange(SIDE) / SIDE)[:, None, None], 0, 1); white = np.array([255, 255, 255]) * (1 - y) + np.array([233, 237, 255]) * y
    sh = np.roll(blurred(a, 2), 3, 0) * .4; al = a + sh * (1 - a); rgb = np.where(al[..., None] > 0, (white * a[..., None] + np.array([0, 5, 42]) * (sh * (1 - a))[..., None]) / np.maximum(al, 1e-4)[..., None], 0)
    strip.paste(Image.fromarray(np.dstack([rgb, al * 255]).round().astype(np.uint8)), (f * SIDE, 0))
save(strip, 'keycap/tulip.png')

# 3. Merlin 98: sixteen colours, a black edge, light from the upper left, dithered.
INK = {1: ['#7dff8a', '#00b428', '#007018', '#003c08'], 2: ['#ff5a7a', '#d8003c', '#9c0030', '#5a0024'], 3: ['#ffb4cc', '#ff4a78', '#e01450', '#a00038'], 4: ['#fff0b8', '#ffb060', '#ff7a4a', '#d84428']}
RGB = lambda h: tuple(int(h[k:k + 2], 16) for k in (1, 3, 5)); B4 = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16
def bud(o):      # drawn a little wider when shut than the painted one, to stay a tulip at this size
    a = math.radians(17) * (1 - o); turn = lambda n, d: [(FOOT[0] + math.cos(d) * (x - FOOT[0]) - math.sin(d) * (y - FOOT[1]), FOOT[1] + math.sin(d) * (x - FOOT[0]) + math.cos(d) * (y - FOOT[1])) for x, y in SH[n][0]]
    return [('stem', None), ('centre', [(x, y + 34 * (1 - o)) for x, y in SH['centre'][0]]), ('left', turn('left', a)), ('right', turn('right', -a))]
def pixels(o, w, h, x0, y0, s, stem, up=12):
    m = Image.new('L', (w * up, h * up)); d = ImageDraw.Draw(m)
    for k, (n, p) in enumerate(bud(o)): d.polygon([((x - x0) / s * up, (y - y0) / s * up) for x, y in p or [(512 - stem, 690), (512 + stem, 690), (512 + stem, 984), (512 - stem, 984)]], fill=k + 1)
    a = np.asarray(m).reshape(h, up, w, up); v = np.stack([(a == k).mean((1, 3)) for k in range(5)]); g = np.where(v[1:].sum(0) > .5, v[1:].argmax(0) + 1, 0); im = np.zeros((h, w, 4), np.uint8)
    near = lambda m, y, x: min([math.hypot(j - y, i - x) for j in range(max(-1, y - 3), min(h + 1, y + 4)) for i in range(max(-1, x - 3), min(w + 1, x + 4)) if not (0 <= j < h and 0 <= i < w and m[j, i])] or [9])
    for k in (1, 2, 3, 4):
        part = g == k
        if not part.any(): continue
        ys, xs = np.nonzero(part)
        for y, x in zip(ys, xs):
            row = np.nonzero(part[y])[0]; u = (x - row.min() + .5) / len(row); t = (y - ys.min()) / max(1, ys.max() - ys.min())
            lit = (.10 + .62 * u + .55 * t) if k != 1 else (.3 + .7 * u); im[y, x] = (*RGB(INK[k][int(np.clip(lit * 2.6 + (B4[y % 4, x % 4] - .5) * .9, 0, 3))]), 255)
            if k > 2 and 1.3 < near(part, y, x) < 2.6 and u < .42 and .12 < t < .5: im[y, x] = (255, 255, 255, 255)
    inner = np.zeros_like(g, bool)       # where one petal lies over another, its edge is drawn on the one below
    for by in ((0, 1), (0, -1), (1, 0), (-1, 0)): q = np.roll(g, by, (0, 1)); inner |= (g > 0) & (q > g)
    im[inner] = (*RGB('#3c0018'), 255); on = g > 0; ring = np.zeros_like(on); ring[1:] |= on[:-1]; ring[:-1] |= on[1:]; ring[:, 1:] |= on[:, :-1]; ring[:, :-1] |= on[:, 1:]; im[ring & ~on] = (0, 0, 0, 255)
    return Image.fromarray(im)
save(pixels(1, 18, 16, 512 - 9 * 47, 158, 47, 24).resize((72, 64), 0), 'merlin98/tulip.png')
N = 9; strip = Image.new('RGBA', (34 * N, 32))
for k in range(N): strip.alpha_composite(pixels(k / (N - 1), 28, 32, 512 - 14 * 26.5, 158, 26.5, 26), (34 * k, 0))
save(strip.resize((68 * N, 64), 0), 'merlin98/bloom.png')
