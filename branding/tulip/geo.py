"""The tulip's outlines, traced from the approved design (within about 1px). Units: 1024 canvas.
Run it to write outline.txt, which paint.c reads, and to import `paths()` for the vector version."""
import math

CX = 512.0
R_TIP, R_BASE = 13.0, 12.0
# Right petal, clockwise from its tip: outer edge down to the base, then the inner edge back up.
TIP, BASE = (777, 283), (453, 757)
OUTER = [((783.2, 331.0), (793.5, 404.7), (793.5, 465)),
         ((793.5, 635), (684, 761), (512, 761)),
         ((491, 761), (469, 759.6), BASE)]
INNER = [((437, 575), (527, 338), TIP)]
# Centre petal, right-hand side only; the left is its mirror. The foot is hidden by the front petals.
CTIP, CFOOT = (512, 190), (600, 540)
CSIDE = [((569, 254), (672, 410), CFOOT)]
STEM = (490, 740, 534, 1024)
TILE = (40, 984, 5.0)   # superellipse: from, to, exponent


def cub(p0, p1, p2, p3, n=160):
    o = []
    for i in range(1, n + 1):
        t = i / n; u = 1 - t
        o.append(tuple(u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d for a, b, c, d in zip(p0, p1, p2, p3)))
    return o


def chain(start, segs, n=160):
    o = [start]
    for a, b, c in segs:
        o += cub(o[-1], a, b, c, n)
    return o


def rounded(a, b, r):
    """Join curve a's end to curve b's start (they meet at a corner) with an arc of radius r."""
    def off(c, s):
        o = []
        for i in range(len(c) - 1):
            (x0, y0), (x1, y1) = c[i], c[i + 1]; l = math.hypot(x1 - x0, y1 - y0) or 1
            o.append((x0 - (y1 - y0) / l * r * s, y0 + (x1 - x0) / l * r * s))
        return o
    best = None
    for s in (1, -1):
        A, B = off(a, s), off(b, s)
        for i in range(len(A) - 1, max(-1, len(A) - 90), -1):
            for j in range(0, min(90, len(B))):
                d = math.dist(A[i], B[j]) 
                k = d + (0 if True else 0)
                if best is None or k < best[0]: best = (k, i, j, A[i])
    _, i, j, c = best
    p, q = a[i], b[j]
    a0, a1 = math.atan2(p[1] - c[1], p[0] - c[0]), math.atan2(q[1] - c[1], q[0] - c[0])
    d = (a1 - a0 + math.pi) % (2 * math.pi) - math.pi
    arc = [(c[0] + r * math.cos(a0 + d * k / 24), c[1] + r * math.sin(a0 + d * k / 24)) for k in range(1, 24)]
    return i, j, arc


def petal(start, sideA, base, sideB, ra, rb):
    A, B = chain(start, sideA), chain(base, sideB)
    i, j, arc1 = rounded(A, B, rb)
    k, l, arc0 = rounded(B, A, ra)
    return A[l:i + 1] + arc1 + B[j:k + 1] + arc0, A, B


def shapes():
    right, ro, ri = petal(TIP, OUTER, BASE, INNER, R_TIP, R_BASE)
    m = lambda c: [(2 * CX - x, y) for x, y in c]
    side = chain(CTIP, CSIDE)
    back = m(side)
    i, j, arc = rounded(back[::-1], side, 14.0)
    centre = side[j:] + back[::-1][:i + 1] + arc
    x0, y0, x1, y1 = STEM
    lift = lambda c: [(x, y - 9 * max(0, min(1, (x - 505) / 40)) if y > 690 else y) for x, y in c]   # tuck the hidden corner in
    return {
        'stem': ([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], [(x0, y0), (x0, y1)], [(x1, y0), (x1, y1)]),
        'centre': (centre, back, side),
        'left': (lift(m(right)), m(ro), m(ri[::-1])),
        'right': (right, ro, ri[::-1]),
    }


def small(s, k=1.27, stem=29.5):
    """16 and 32px drawing: the same flower, larger, on a stem that is exactly 2px wide (stem=59 for 16px)."""
    f = lambda c: [(CX + (x - CX) * k, 476 + (y - 476) * k + 22) for x, y in c]
    o = {n: tuple(f(c) for c in v) for n, v in s.items() if n != 'stem'}
    x0, x1, y0 = CX - stem, CX + stem, 800
    return {'stem': ([(x0, y0), (x1, y0), (x1, 1024), (x0, 1024)], [(x0, y0), (x0, 1024)], [(x1, y0), (x1, 1024)]), **o}
