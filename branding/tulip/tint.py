"""Colours the painted tulip. `render(palette, k)` returns a 1024*k RGBA image; `flower=True` leaves the tile out."""
import numpy as np, struct
from PIL import Image
lin = lambda c: np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
srgb = lambda c: np.where(c <= .0031308, c * 12.92, 1.055 * np.clip(c, 0, None) ** (1 / 2.4) - .055)
M1 = np.array([[.4122214708, .5363325363, .0514459929], [.2119034982, .6806995451, .1073969566], [.0883024619, .2817188376, .6299787005]])
M2 = np.array([[.2104542553, .7936177850, -.0040720468], [1.9779984951, -2.4285922050, .4505937099], [.0259040371, .7827717662, -.8086757660]])
I1, I2 = np.linalg.inv(M1), np.linalg.inv(M2)
def hexlin(h): return lin(np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]))
def lab(h): return M2 @ np.cbrt(M1 @ hexlin(h))


PARTS = ('stem', 'centre', 'left', 'right')


class Paint:
    """The painted, lit, colourless tulip. Side 0 of every pixel is the top surface, side 1 what it overlaps."""
    def __init__(self, path):
        with open(path, 'rb') as f:
            K = struct.unpack('i', f.read(4))[0]; W = 1024 * K; n = W * W
            rd = lambda t=np.float32: np.fromfile(f, t, n).reshape(W, W)
            self.K, self.W = K, W
            self.sides = [[rd() for _ in range(4)], [rd() for _ in range(4)]]
            self.cov = rd(); self.ids = [rd(np.uint8), rd(np.uint8)]
        u = np.abs((np.arange(W) + .5) / K - 512) / 472; q = u ** 5
        self.tile = np.clip((1 - (q[None] + q[:, None]) ** .2) * 472 * K + .5, 0, 1).astype(np.float32)

    def mix(self, p, t, a):
        """p: one part's paint as hex (dark, base, light, cool, warm). Mixed in OKLab so the blends stay clean."""
        d, b, l, c, w = [lab(h).astype(np.float32) for h in p]
        t, a = np.clip(t, -1.15, 1.15)[:, None], np.clip(a, -1.3, 1.3)[:, None]
        o = b + np.where(t > 0, (l - b) * t, (b - d) * t)
        o = o + np.where(a > 0, (w - b) * a, (c - b) * -a) * .5
        return np.clip(((o @ I2.T.astype(np.float32)) ** 3) @ I1.T.astype(np.float32), 0, 1)

    def surface(self, side, pal, gloss):
        E, S, T, A = self.sides[side]; ids = self.ids[side]; out = np.zeros((self.W, self.W, 3), np.float32)
        used = self.cov <= .996 if side else np.ones_like(self.cov, bool)
        bg = hexlin(pal['tile']).astype(np.float32)
        for i in range(5):
            m = used & (ids == i)
            if not m.any(): continue
            e, sp = E[m][:, None], S[m][:, None]
            c = np.broadcast_to(bg, (len(e), 3)) if i == 0 else self.mix(pal[PARTS[i - 1]], T[m], A[m])
            pale = np.clip((c.mean(1, keepdims=True) - .42) / .40, 0, 1) if i else 0      # pale paint sits a shade deeper, so its glints still show, and its shadows are softer
            e = np.where(e < 1, 1 - (1 - e) * (.95 - .33 * pale), e) * (1 - .10 * pale) if i else e; v = c * e * np.clip(c, .02, 1) ** (.32 * np.clip(1 - e, 0, 1))      # shadows get richer, not greyer
            if i:
                white = .06 + .36 * np.clip((sp - .35) / .9, 0, 1)      # a soft sheen keeps the paint's colour, only the glints turn white
                v = v * (.955 - .045 * (1 - pale)) + sp * gloss * (white + (1 - white) * c) * (1 + .5 * pale)
                v = np.where(v > .86, .86 + .14 * np.tanh((v - .86) / .14), v)
            out[m] = v
        return out

    def both(self, pal, gloss):     # kept for the last palette: the tile and the bare flower share it
        key = (pal['id'], gloss)
        if getattr(self, 'key', None) != key: self.key, self.kept = key, (self.surface(0, pal, gloss), self.surface(1, pal, gloss))
        return self.kept

    def render(self, pal, flower=False, gloss=.34, square=False):
        a = self.cov[..., None]
        if not flower:
            top, low = self.both(pal, gloss); rgb = top * a + low * (1 - a); alpha = np.ones((self.W, self.W), np.float32)
        else:   # the flower with its shadow as transparency, for icon tools that draw the tile themselves
            top, low = self.both(pal, gloss)
            isbg = (self.ids[1] == 0) | (self.cov <= 0)
            sh = np.clip(1 - np.where(self.cov > 0, self.sides[1][0], self.sides[0][0]), 0, 1) * isbg * (self.cov <= .996)
            k = 1.0; ink = np.zeros(3, np.float32)     # neutral, so dark and tinted icon styles keep it a shadow
            under_a = np.where(isbg, sh * k, 1)[..., None]; under = np.where(isbg[..., None], ink, low)
            a = np.where(self.cov[..., None] > 0, a, 0)
            alpha = a + under_a * (1 - a); rgb = np.divide(top * a + under * under_a * (1 - a), alpha, out=np.zeros_like(top), where=alpha > 1e-4); alpha = alpha[..., 0]
        if not square: alpha = alpha * self.tile
        return rgb, alpha

    def image(self, pal, size=1024, **kw):
        rgb, a = self.render(pal, **kw); s = self.W // size
        pm = rgb * a[..., None]
        box = lambda x: x.reshape(size, s, size, s, -1).mean((1, 3))
        pm, a = box(pm), box(a[..., None]); rgb = np.divide(pm, a, out=np.zeros_like(pm), where=a > 1e-4)
        o = np.concatenate([srgb(np.clip(rgb, 0, 1)), a], -1)
        return Image.fromarray((np.clip(o, 0, 1) * 255 + .5).astype(np.uint8))
