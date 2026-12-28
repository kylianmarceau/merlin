"""The brushwork: where every stroke goes. python strokes.py out.txt [stem half width]
Strokes are given in petal coordinates: u runs from the foot (0) to the tip (1) and v from the outer edge (0) to the
inner edge (1), so they bend with the petal. Each is (u0, v0, u1, v1, bow, half width, lip, tone); later ones lie on top.
A stem half width gives the drawing for small sizes: 29.5 for 32 and 64px, 59 for 16px."""
import math, random, sys
from geo import shapes, small

def fan(rnd, n, u0, u1, v0, v1, w, bow, lip=1, tone=0, ju=.07, turn=.10):
    """n overlapping strokes laid side by side, each covering about half of the one before."""
    o = []
    for i in range(n):
        v = v0 + (v1 - v0) * (i / (n - 1) if n > 1 else .5) + rnd.uniform(-.03, .03); t = rnd.uniform(-turn, turn)
        o.append((u0 + rnd.uniform(-ju, ju), v - t * .5, u1 + rnd.uniform(-ju, ju), v + t * .5, bow * rnd.uniform(.4, 1.5), w * rnd.uniform(.78, 1.2), lip * rnd.uniform(.75, 1.2), tone + rnd.uniform(-.1, .1)))
    return o


def coat(w, vs, tone=0): return [(-.02, v, 1.0, v, 0, w, .35, tone) for v in vs]


def right(r):
    return (coat(27, (.04, .2, .37, .54, .7, .86, .97)) + fan(r, 6, .02, .46, .94, .14, 25, .06, 1, -.05) + fan(r, 5, .97, .56, .16, .84, 25, -.05, 1, .1)
            + fan(r, 2, .20, .74, .05, .10, 20, .02, .9) + fan(r, 5, .78, .36, .88, .22, 25, .07, 1.1, .03) + fan(r, 3, .10, .40, .30, .66, 23, .08, 1.1, -.05) + fan(r, 2, .52, .88, .93, .97, 18, 0, 1, .15) + fan(r, 2, .58, .86, .42, .62, 20, -.06, 1.1, .1))


def left(r):
    return (coat(27, (.03, .16, .32, .48, .64, .8, .95)) + fan(r, 6, .98, .54, .90, .12, 24, .09, 1.2, .08, turn=.2) + fan(r, 6, .02, .46, .90, .10, 24, -.09, 1.2, -.05, turn=.2)
            + fan(r, 2, .30, .80, .04, .08, 20, .02, .9) + fan(r, 5, .30, .70, .84, .20, 24, -.10, 1.3, .03, turn=.22) + fan(r, 4, .90, .60, .70, .22, 21, .08, 1.3, .1, turn=.2) + fan(r, 3, .46, .14, .26, .66, 22, .10, 1.3, -.03, turn=.2))


def centre(r):
    return (coat(23, (.05, .25, .45, .65, .85, .96)) + fan(r, 5, .99, .52, .12, .90, 20, .05, 1, .05) + fan(r, 5, .14, .62, .86, .16, 21, -.06, 1, -.05) + fan(r, 3, .86, .46, .34, .72, 18, .06, 1.1, .05))


STEM = [
    (.00, .30, .55, .28, 0, 15, .6, 0), (.45, .30, 1.1, .32, 0, 15, .6, 0), (.10, .78, .75, .74, 0, 14, .7, 0), (.60, .72, 1.1, .74, 0, 14, .7, 0),
    (.16, .42, .52, .36, .03, 11, .9, .1), (.92, .60, .56, .66, .03, 11, .9, 0), (.42, .74, .68, .66, 0, 9, .9, .05), (.98, .24, .74, .30, 0, 9, .8, -.05),
]


def even(c, n=400):
    """Resample a curve by length."""
    d = [0]
    for a, b in zip(c, c[1:]): d.append(d[-1] + math.dist(a, b))
    o, j = [], 0
    for k in range(n + 1):
        s = d[-1] * k / n
        while j < len(d) - 2 and d[j + 1] < s: j += 1
        t = (s - d[j]) / ((d[j + 1] - d[j]) or 1); o.append(tuple(p + (q - p) * t for p, q in zip(c[j], c[j + 1])))
    return o


# The chosen painting: where the strokes fall on each part, and how each one breaks up.
PLACED = dict(centre=6, left=22, right=32)
BROKEN = dict(stem=55, centre=19, left=12, right=17)


def write(path, scale=None, PLACED=PLACED, BROKEN=BROKEN):
    S = shapes() if scale is None else small(shapes(), stem=scale); k = 1 if scale is None else 1.27; laid = 0
    with open(path, 'w') as f:
        for name, strokes in (('stem', STEM), ('centre', centre(random.Random(PLACED['centre']))), ('left', left(random.Random(PLACED['left']))), ('right', right(random.Random(PLACED['right'])))):
            poly, a, b = S[name]; rnd = random.Random(BROKEN[name] * 13 + 5); [rnd.random() for _ in range(laid)]; laid += len(strokes)
            f.write(f'{len(poly)}\n' + '\n'.join(f'{x:.3f} {y:.3f}' for x, y in poly) + '\n')
            if name != 'stem': a, b = a[::-1], b[::-1]      # foot to tip
            A, B = even(a), even(b); at = lambda c, u: c[max(0, min(400, round(u * 400)))]
            f.write(f'{len(strokes)}\n')
            for u0, v0, u1, v1, bow, w, lip, tone in strokes:
                n = 40; pts = []
                for i in range(n + 1):
                    t = i / n; u = u0 + (u1 - u0) * t; v = v0 + (v1 - v0) * t + bow * math.sin(math.pi * t); p, q = at(A, u), at(B, u)
                    pts.append((p[0] + (q[0] - p[0]) * v, p[1] + (q[1] - p[1]) * v))
                for _ in range(6): pts = [pts[0]] + [tuple((a + 2 * b + c) / 4 for a, b, c in zip(*z)) for z in zip(pts, pts[1:], pts[2:])] + [pts[-1]]
                pts = even(pts, 80)
                f.write(f'{w * k * (1 if name != "stem" else (S["stem"][2][0][0] - S["stem"][1][0][0]) / 44 / k):.2f} {lip} {tone} {rnd.random() * 4000:.2f}\n' + ' '.join(f'{x:.2f} {y:.2f}' for x, y in pts) + '\n')


if __name__ == '__main__': write(sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else None)
