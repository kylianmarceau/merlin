// Paints the tulip once, in no particular colour, and lights it.
//   paint strokes.txt out.bin K [relief]
// Each stroke presses the paint nearly flat, leaves hair-fine bristle lines, and pushes the surplus into a thin
// broken lip along its sides and round its end. The petals are then stacked and lit together from the upper left,
// so every colourway shares the same brushwork and light. tint.py adds the colour.
#include <dispatch/dispatch.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { STEM, CENTRE, LEFT, RIGHT, LAYERS, NP = 81, G = 1024 };
typedef struct { double w, lip, tone, seed, x[NP], y[NP]; } Stroke;
typedef struct { int np, ns; double *x, *y; Stroke *s; float *mask, *H, *T, *A, *dist; } Layer;
static int W, K; static double RELIEF = 1;
#define N ((size_t)W * W)
#define PAR(n, i, ...) dispatch_apply(n, DISPATCH_APPLY_AUTO, ^(size_t i) __VA_ARGS__)

static double cl(double v, double a, double b) { return v < a ? a : v > b ? b : v; }
static double ss(double a, double b, double x) { double t = cl((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); }
static double mix(double a, double b, double t) { return a + (b - a) * t; }
static double sq(double x) { return x * x; }
static double hash2(int x, int y) { uint32_t h = (uint32_t)x * 374761393u + (uint32_t)y * 668265263u; h = (h ^ h >> 13) * 1274126177u; return (h ^ h >> 16) / 4294967296.0; }
static double noise(double x, double y) {
  int X = (int)floor(x), Y = (int)floor(y); double u = x - X, v = y - Y; u = u * u * u * (u * (u * 6 - 15) + 10); v = v * v * v * (v * (v * 6 - 15) + 10);
  double a = hash2(X, Y), b = hash2(X + 1, Y), c = hash2(X, Y + 1), d = hash2(X + 1, Y + 1); return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
static double rnd(double seed, int k) { return hash2((int)(seed * 97), k * 131 + 7); }
static int cmpd(const void *a, const void *b) { double d = *(double *)a - *(double *)b; return d < 0 ? -1 : d > 0; }

static void outline(Layer *L) {   // coverage and signed distance
  L->mask = calloc(N, 4); L->dist = malloc(G * G * 4);
  PAR(W, y, { double xs[64]; for (int s = 0; s < 4; s++) { double Y = (y + (s + .5) / 4) / K; int k = 0;
    for (int i = 0, j = L->np - 1; i < L->np; j = i++) if ((L->y[i] > Y) != (L->y[j] > Y) && k < 64) xs[k++] = ((L->x[j] - L->x[i]) * (Y - L->y[i]) / (L->y[j] - L->y[i]) + L->x[i]) * K;
    qsort(xs, k, 8, cmpd); for (int q = 0; q + 1 < k; q += 2) for (int x = (int)fmax(0, floor(xs[q])); x < fmin(W, ceil(xs[q + 1])); x++) L->mask[y * W + x] += .25f * (float)fmax(0, fmin(x + 1, xs[q + 1]) - fmax(x, xs[q])); } });
  PAR(G, j, { double c = 1024.0 / G; for (int i = 0; i < G; i++) { double X = (i + .5) * c, Y = (j + .5) * c, bd = 1e18; int in = 0;
    for (int a = 0, b = L->np - 1; a < L->np; b = a++) { double ax = L->x[a], ay = L->y[a], bx = L->x[b] - ax, by = L->y[b] - ay, t = cl(((X - ax) * bx + (Y - ay) * by) / (bx * bx + by * by + 1e-12), 0, 1); bd = fmin(bd, sq(ax + bx * t - X) + sq(ay + by * t - Y)); if ((ay > Y) != (L->y[b] > Y) && X < bx * (Y - ay) / by + ax) in = !in; }
    L->dist[j * G + i] = (float)(in ? sqrt(bd) : -sqrt(bd)); } });
}
static double dist(const Layer *L, double X, double Y) { double f = G / 1024.0, fx = cl(X * f - .5, 0, G - 1.01), fy = cl(Y * f - .5, 0, G - 1.01); int x = fx, y = fy; double u = fx - x, v = fy - y; const float *g = L->dist + y * G + x; return mix(mix(g[0], g[1], u), mix(g[G], g[G + 1], u), v); }

static void stroke(Layer *L, const Stroke *S) {
  double w = S->w, sd = S->seed, len = 0, x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9; static double at[NP]; at[0] = 0;
  for (int i = 0; i < NP; i++) { if (i) at[i] = len += hypot(S->x[i] - S->x[i - 1], S->y[i] - S->y[i - 1]); x0 = fmin(x0, S->x[i]); x1 = fmax(x1, S->x[i]); y0 = fmin(y0, S->y[i]); y1 = fmax(y1, S->y[i]); }
  double m = w * 1.4 + 14; int X0 = (int)fmax(0, (x0 - m) * K), X1 = (int)fmin(W - 1, (x1 + m) * K), Y0 = (int)fmax(0, (y0 - m) * K), Y1 = (int)fmin(W - 1, (y1 + m) * K); if (X1 <= X0 || Y1 <= Y0) return;
  // What lies underneath, smoothed: the brush rides over the old relief and leaves only a ghost of it.
  int cs = 7 * K, cw = (X1 - X0) / cs + 3, ch = (Y1 - Y0) / cs + 3; float *low = calloc(cw * ch, 4), *cnt = calloc(cw * ch, 4);
  for (int y = Y0; y <= Y1; y += 2) for (int x = X0; x <= X1; x += 2) { size_t I = (size_t)y * W + x; if (L->mask[I] <= 0) continue; int c = ((y - Y0) / cs + 1) * cw + (x - X0) / cs + 1; low[c] += L->H[I]; cnt[c]++; }
  for (int pass = 0; pass < 2; pass++) for (int c = 0; c < cw * ch; c++) if (cnt[c] == 0) { int cx = c % cw, cy = c / cw; float a = 0, n = 0; for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) { int p = cx + i, q = cy + j; if (p < 0 || q < 0 || p >= cw || q >= ch || cnt[q * cw + p] <= 0) continue; a += low[q * cw + p] / cnt[q * cw + p]; n++; } if (n > 0) { low[c] = a / n * 1e-3f; cnt[c] = 1e-3f; } }
  for (int c = 0; c < cw * ch; c++) { low[c] = cnt[c] > 0 ? low[c] / cnt[c] : 0; cnt[c] = cnt[c] > 0; }
  for (int pass = 0; pass < 3; pass++) { float *a = calloc(cw * ch, 4), *n = calloc(cw * ch, 4); for (int y = 0; y < ch; y++) for (int x = 0; x < cw; x++) { for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) { int p = x + i, q = y + j; if (p < 0 || q < 0 || p >= cw || q >= ch) continue; float k = (i ? 1 : 2) * (j ? 1 : 2) * cnt[q * cw + p]; a[y * cw + x] += low[q * cw + p] * k; n[y * cw + x] += k; } } for (int c = 0; c < cw * ch; c++) if (n[c] > 0) { low[c] = a[c] / n[c]; cnt[c] = 1; } free(a); free(n); }
  double side = rnd(sd, 1) < .5 ? -1 : 1, lipA = S->lip * (.75 + .5 * rnd(sd, 2)), lipB = S->lip * (.12 + .5 * rnd(sd, 3)), lipE = S->lip * (.7 + .6 * rnd(sd, 4)), tilt = side * (.20 + .5 * rnd(sd, 5)), skew = (rnd(sd, 6) - .5) * .9, body = .35 + .75 * rnd(sd, 7), fadeIn = len * (.10 + .20 * rnd(sd, 8)), hue = (rnd(sd, 9) - .5) * .5;
  int tracks = (int)(3.4 * rnd(sd, 10)); const double *arc = at; const double Len = len, capL = fmin(len * .62, w * (1.1 + 2.3 * rnd(sd, 12))), n2 = 1.12 + 1.05 * rnd(sd, 13), lean = (rnd(sd, 14) - .5) * 1.7, dryL = len * (.22 + .22 * rnd(sd, 16));
  const int lifts = rnd(sd, 15) < .22;     // the brush leaves the canvas still moving: the stroke runs dry instead of ending in a lip
  PAR(Y1 - Y0 + 1, jj, { int py = Y0 + (int)jj; for (int px = X0; px <= X1; px++) {
    size_t I = (size_t)py * W + px; if (L->mask[I] <= 0) continue; double X = (px + .5) / K, Y = (py + .5) / K, bd = 1e18; int b = 0;
    for (int i = 0; i < NP; i += 5) { double d = sq(S->x[i] - X) + sq(S->y[i] - Y); if (d < bd) bd = d, b = i; }
    if (bd > sq(w * 1.4 + 14)) continue;
    int lo = b > 5 ? b - 5 : 0, hi = b < NP - 6 ? b + 5 : NP - 1; for (int i = lo; i <= hi; i++) { double d = sq(S->x[i] - X) + sq(S->y[i] - Y); if (d < bd) bd = d, b = i; }
    int i0 = b > 0 ? b - 1 : 0, i1 = b < NP - 1 ? b + 1 : NP - 1; double tx = S->x[i1] - S->x[i0], ty = S->y[i1] - S->y[i0], tl = hypot(tx, ty) + 1e-9; tx /= tl; ty /= tl;
    double dx = X - S->x[b], dy = Y - S->y[b], s = arc[b] + dx * tx + dy * ty, q = -dx * ty + dy * tx, L0 = Len - capL;
    double sk = s + q * skew * ss(L0 - w, Len, s);   // the end is seldom square to the stroke
    double t1 = cl((sk - L0) / capL, 0, 1.6), wide = w * (.50 + .50 * ss(-w * .2, Len * .34, s)) * (1 - .16 * ss(Len * .5, Len, s)) * (1 + .22 * (noise(s / 60 + sd, q > 0 ? 1.5 : 2.5) - .5)), cap = ss(.05, .85, t1), qc = q - lean * w * t1 * t1 * .6;
    double e, ang = q > 0 ? M_PI / 2 : -M_PI / 2;
    if (t1 > 0) { double r = fabs(qc) / wide, g = r * r + pow(t1, n2) - 1; e = -g / (hypot(2 * r / wide, n2 * pow(t1, n2 - 1) / capL) + .25 / w); ang = atan2(qc / wide, t1); } else e = wide - fabs(q);
    double round = (capL + w) * .5, half = L0 + round * M_PI / 2, per = q > 0 ? (t1 > 0 ? L0 + (M_PI / 2 - ang) * round : s) : 2 * half - (t1 > 0 ? L0 + (M_PI / 2 + ang) * round : s);   // distance round the rim
    e += (noise(per / 60 + sd, 10.5) - .5) * 5.5 + (noise(per / 21 + sd, 11.5) - .5) * 2.0 + (noise(per / 6.5 + sd, 12.5) - .5) * 1.1 + (noise(per / 2.0 + sd, 13.5) - .5) * .8;
    if (e < -4) continue;
    // Bristles: hair lines a pixel or two wide, long and never quite parallel, and a few deeper tracks.
    double qq = q + (noise(s / 55 + sd, 5.5) - .5) * 2.6 + (noise(s / 17 + sd, q / 9) - .5) * .7;
    double h1 = noise(qq / .48 + sd, s / 30 + sd) - .5, h2 = noise(qq / .95 + sd * 2, s / 55) - .5, h3 = noise(qq / 3.6 + sd * 3, s / 120) - .5, h4 = noise(qq / 9 + sd, s / 70) - .5, patch = ss(.25, .75, noise(s / 40 + sd * 2, q / 14)), hair = (h1 * .20 + h2 * .22) * (.45 + .9 * patch) + h3 * .10 + h4 * .30, line = 0;
    for (int t = 0; t < tracks; t++) { double c = (rnd(sd, 20 + t) * 1.7 - .85) * w, from = rnd(sd, 30 + t) * .55 * Len, span = (.22 + .5 * rnd(sd, 40 + t)) * Len, d = q - c - (noise(s / 34 + sd, 50.5 + t) - .5) * 5, on = ss(from, from + 18, s) * (1 - ss(from + span - 26, from + span, s)); line += on * (.35 + .55 * rnd(sd, 60 + t)) * (.55 + .9 * noise(s / 3.2 + sd, 70.5 + t)) * (exp(-sq(d / .55)) - .25 * exp(-sq((d - side * 1.4) / 1.0))); }
    double gx = (double)(px - X0) / cs + .5, gy = (double)(py - Y0) / cs + .5, a0 = 0, an = 0; int cx = (int)floor(gx + .5), cy = (int)floor(gy + .5); double fu = gx - cx, fv = gy - cy, kx[3] = {.5 * sq(.5 - fu), .75 - fu * fu, .5 * sq(.5 + fu)}, ky[3] = {.5 * sq(.5 - fv), .75 - fv * fv, .5 * sq(.5 + fv)};
    for (int j = 0; j < 3; j++) for (int i = 0; i < 3; i++) { int p = cx + i - 1, q = cy + j - 1; if (p < 0 || q < 0 || p >= cw || q >= ch || cnt[q * cw + p] <= 0) continue; a0 += low[q * cw + p] * kx[i] * ky[j]; an += kx[i] * ky[j]; }
    double under = an > 1e-6 ? a0 / an : L->H[I];
    double start = ss(0, 1, (s + (h2 * .9 + h3 * 1.2 + h4) * fadeIn * 1.1) / fadeIn), out = lifts ? 1 - ss(0, 1, (s - (Len - dryL) + (h1 * .8 + h2 * 1.1 + h3 * 1.3 + h4) * dryL * 1.1) / dryL) : 1, in = ss(-.35, .55, e) * start * out;           // the loaded brush feathers in, then covers fully
    double level = under * .72 + body + tilt * q / w + (hair * .62 + line) * (1 - .5 * cap) + .22 * (noise(s / 30 + sd, 80.5) - .5) + .07 * (noise(s / 9 + sd, q / 1.2 + 60) - .5) + .26 * (noise(s / 24 + sd, q / 10 + 30) - .5);
    // The lip: thin, sharp, higher on one side, broken into beads, sometimes missing.
    double lip = mix(q * side > 0 ? lipA : lipB, lipE, cap) * (lifts ? 1 - ss(Len - dryL * 1.2, Len - dryL * .35, s) : 1), fat = .72 + .75 * noise(per / 31 + sd, 18.5), run = ss(.26, .60, noise(per / 44 + sd, 15.5)), bead = .42 + .50 * noise(per / 10 + sd, 16.5) + 1.05 * (noise(per / 2.1 + sd, 17.5) - .36);
    double c = e - .25, ridge = lip * mix(.05, 1, run) * fmax(.1, bead) * 2.45 * (c > 0 ? exp(-sq(c / (.95 * fat))) : exp(-sq(c / (.70 * fat)))) * start, dent = -.18 * lip * run * exp(-sq((c - 2.5) / 1.5)) * start;
    double spill = lip * run * .22 * exp(-sq((c + 1.8) / 1.5)) * start;                  // a little slumps outwards
    L->H[I] = (float)(mix(L->H[I], level, in) + ridge + dent * in + spill);
    double t = S->tone * .9 + (rnd(sd, 11) - .5) * .44 + hair * .34 + h1 * .10 + q / w * side * .05; L->T[I] = (float)(mix(L->T[I], t, in * .92) + ridge * .035); L->A[I] = (float)mix(L->A[I], hue + h4 * .3 + h3 * .2, in * .85);
  } });
  free(low); free(cnt);
}
static void settle(float *H, const float *m, double r) {   // wet paint rounds off slightly
  int n = (int)ceil(r * 2.5 * K); float *k = malloc(4 * (n + 1)), *B = malloc(N * 4); for (int i = 0; i <= n; i++) k[i] = (float)exp(-.5 * sq(i / (r * K)));
  for (int pass = 0; pass < 2; pass++) { float *src = pass ? B : H, *dst = pass ? H : B; long st = pass ? W : 1;
    PAR(W, y, { for (int x = 0; x < W; x++) { size_t I = y * W + x; if (m[I] <= 0) { dst[I] = 0; continue; } float a = 0, w = 0; for (int i = -n; i <= n; i++) { long p = pass ? (long)y + i : x + i; if (p < 0 || p >= W) continue; size_t J = I + i * st; if (m[J] <= 0) continue; float q = k[abs(i)]; a += src[J] * q; w += q; } dst[I] = a / w; } }); }
  free(k); free(B);
}
// Light at the tip and deeper at the foot.
static double fade(int id, double x, double y) { switch (id) { case STEM: return .30 - .75 * (y - 760) / 224; case CENTRE: return .50 - 1.45 * (y - 200) / 280; default: return .60 - 1.15 * (y - 290) / 470 + (id == LEFT ? -.0008 : .0003) * (x - 512); } }

int main(int c, char **v) {
  if (c < 4) return 1; K = atoi(v[3]); W = 1024 * K; if (c > 4) RELIEF = atof(v[4]);
  FILE *f = fopen(v[1], "r"); static Layer La[LAYERS]; Layer *L = La; int ok = 1;
  for (int i = 0; i < LAYERS; i++) { Layer *l = &L[i]; ok &= fscanf(f, "%d", &l->np) == 1; l->x = malloc(8 * l->np); l->y = malloc(8 * l->np); for (int k = 0; k < l->np; k++) ok &= fscanf(f, "%lf %lf", l->x + k, l->y + k) == 2;
    ok &= fscanf(f, "%d", &l->ns) == 1; l->s = malloc(sizeof(Stroke) * l->ns); for (int k = 0; k < l->ns; k++) { Stroke *s = &l->s[k]; ok &= fscanf(f, "%lf %lf %lf %lf", &s->w, &s->lip, &s->tone, &s->seed) == 4; for (int p = 0; p < NP; p++) ok &= fscanf(f, "%lf %lf", s->x + p, s->y + p) == 2; } }
  fclose(f); if (!ok) return 2;

  const double top[LAYERS] = {5, 6.5, 10, 14}, bev[LAYERS] = {2.5, 2.6, 3, 3};
  float *Z = calloc(N, 4), *T = calloc(N, 4), *A = calloc(N, 4), *E = malloc(N * 4), *S = malloc(N * 4), *Sh = calloc(N, 4), *Rim = calloc(N, 4); uint8_t *Id = calloc(N, 1);
  for (int i = 0; i < LAYERS; i++) {
    Layer *l = &L[i]; outline(l); l->H = calloc(N, 4); l->T = calloc(N, 4); l->A = calloc(N, 4);
    for (int k = 0; k < l->ns; k++) stroke(l, &l->s[k]);
    settle(l->H, l->mask, .20); double r = bev[i], z = top[i], sl = l->x[0], sr = l->x[1];
    PAR(W, y, { for (int x = 0; x < W; x++) { size_t I = y * W + x; if (l->mask[I] <= .5) continue; double X = (x + .5) / K, Y = (y + .5) / K, d = fmax(0, i == STEM ? fmin(X - sl, sr - X) : dist(l, X, Y));
      double b = d < r ? sqrt(fmax(0, r * r - sq(r - d))) : r; Id[I] = (uint8_t)(i + 1); double gx = dist(l, X + 2, Y) - dist(l, X - 2, Y), gy = dist(l, X, Y + 2) - dist(l, X, Y - 2), gl = hypot(gx, gy) + 1e-6, face = (gx * .62 + gy * .78) / gl;
      Rim[I] = (float)ss(2.6, 5.5, d); Sh[I] = i == STEM ? 0 : (float)(fmax(0, face) * ss(3, 16, d) * exp(-sq(fmax(0, d - 16) / 26))); T[I] = l->T[I] + (float)(fade(i, X, Y) - (i == STEM ? .25 : .42) * exp(-d / 5.5)); A[I] = l->A[I];
      Z[I] = (float)(z - r + b + (i == STEM ? 2.5 * (1 - exp(-d / 9)) : 9 * (1 - exp(-d / 46))) + l->H[I] * RELIEF * ss(0, 1.6, d)); } });
    free(l->H); free(l->T); free(l->A); free(l->dist);
  }

  // Light: a lamp from the upper left, low enough to rake the paint, plus an even sky that crevices see less of.
  enum { LS = 40, AZ = 16 }; static double lxs[16][LS], lys[16][LS], lzs[16][LS], flats[16];
  double kx = -.70, ky = -.45, kz = .84, kl = sqrt(kx * kx + ky * ky + kz * kz); kx /= kl; ky /= kl; kz /= kl;
  for (int q = 0; q < 16; q++) for (int i = 0; i < LS; i++) { double r = .42 * sqrt((i + (q * 7 % 16 + .5) / 16) / LS), a = i * 2.399963 + q * 2 * M_PI / 16, px = r * cos(a), py = r * sin(a), X = kx + px * .8, Y = ky + py * .8, Q = kz + (px + py) * .35, l = sqrt(X * X + Y * Y + Q * Q); lxs[q][i] = X / l; lys[q][i] = Y / l; lzs[q][i] = Q / l; flats[q] += Q / l / LS; }
  double hx = kx, hy = ky, hz = kz + 1, hn = sqrt(hx * hx + hy * hy + hz * hz); hx /= hn; hy /= hn; hz /= hn; const double Hx = hx, Hy = hy, Hz = hz; hx = .52; hy = -.55; hz = .66 + 1; hn = sqrt(hx * hx + hy * hy + hz * hz); const double Ox = hx / hn, Oy = hy / hn, Oz = hz / hn;
  PAR(W, y, { for (int x = 0; x < W; x++) {
    size_t I = y * W + x; double z = Z[I]; uint8_t id = Id[I]; int xa = x ? x - 1 : 0, xb = x < W - 1 ? x + 1 : x, ya = y ? (int)y - 1 : 0, yb = y < W - 1 ? (int)y + 1 : (int)y;
    if (Id[y * W + xa] != id) xa = x; if (Id[y * W + xb] != id) xb = x; if (Id[(size_t)ya * W + x] != id) ya = (int)y; if (Id[(size_t)yb * W + x] != id) yb = (int)y;
    double gx = cl((Z[y * W + xb] - Z[y * W + xa]) * K / fmax(1, xb - xa), -3, 3), gy = cl((Z[(size_t)yb * W + x] - Z[(size_t)ya * W + x]) * K / fmax(1, yb - ya), -3, 3), nl = sqrt(gx * gx + gy * gy + 1), nx = -gx / nl, ny = -gy / nl, nz = 1 / nl, dif = 0, vis = 0, jit = hash2(x, (int)y);
    int turn = (x & 3) + 4 * ((int)y & 3); const double *lx = lxs[turn], *ly = lys[turn], *lz = lzs[turn];
    for (int i = 0; i < LS; i++) { double hl = hypot(lx[i], ly[i]), ux = lx[i] / hl, uy = ly[i] / hl, tn = lz[i] / hl, lit = 1;
      for (double t = (1.2 + .8 * jit) / K; t < 34; t = t * 1.22 + .22 / K) { int X = (int)(x + .5 + ux * t * K), Y = (int)(y + .5 + uy * t * K); if (X < 0 || Y < 0 || X >= W || Y >= W) break; double over = Z[(size_t)Y * W + X] - z - t * tn; if (over > 0) { lit = fmin(lit, 1 - cl(over / (.10 + t * .24), 0, 1)); if (lit <= 0) break; } }
      vis += lit / LS; dif += lit * fmax(0, nx * lx[i] + ny * ly[i] + nz * lz[i]) / LS; }
    double sky = 0; for (int i = 0; i < AZ; i++) { double a = (i + jit) * 2 * M_PI / AZ, ux = cos(a), uy = sin(a), h = 0; for (double t = 1.5 / K; t < 50; t = t * 1.4 + .3 / K) { int X = (int)(x + .5 + ux * t * K), Y = (int)(y + .5 + uy * t * K); if (X < 0 || Y < 0 || X >= W || Y >= W) break; h = fmax(h, (Z[(size_t)Y * W + X] - z) / t); } sky += 1 / (1 + h * h) / AZ; }
    E[I] = (float)(.70 * dif / flats[turn] + .30 * sky * (.80 + .20 * (nz - .35 * ny)));
    double lap = 0, rough = 0; { int r1 = (int)lrint(.75 * K), r2 = (int)lrint(1.9 * K); double a1 = 0, a2 = 0; for (int i = 0; i < 8; i++) { static const int ox[8] = {1, 1, 0, -1, -1, -1, 0, 1}, oy[8] = {0, 1, 1, 1, 0, -1, -1, -1}; double f = i & 1 ? .7071 : 1; for (int q = 0; q < 2; q++) { int r = q ? r2 : r1, X = (int)(x + lrint(ox[i] * r * f)), Y = (int)y + (int)lrint(oy[i] * r * f); double zz = X < 0 || Y < 0 || X >= W || Y >= W || Id[(size_t)Y * W + X] != id ? z : Z[(size_t)Y * W + X]; if (q) a2 += zz / 8; else a1 += zz / 8; } } rough = z - a1; lap = z - a2; }
    double wx = (x + .5) / K, wy = (y + .5) / K, glint = .22 + 1.75 * ss(.42, .74, .72 * noise(wx / 2.3 + 40, wy / 2.3) + .28 * noise(wx / 1.1, wy / 1.1 + 90)) * (.45 + .75 * noise(wx / 13, wy / 13 + 20)); double crest = id ? Rim[I] * glint * ss(.26, 1.15, lap) * (.35 + .65 * cl(.55 - 1.1 * (gx * .62 + gy * .78) * -1, 0, 1)) : 0, sheen = Sh[I] * cl(.55 + 5.5 * rough, .1, 2.2);
    double nh = fmax(0, nx * Hx + ny * Hy + nz * Hz);
    S[I] = (float)(vis * (4.2 * fmax(0, pow(nh, 60) - pow(Hz, 60)) + .80 * fmax(0, pow(nh, 14) - pow(Hz, 14))) + 1.6 * sky * fmax(0, pow(fmax(0, nx * Ox + ny * Oy + nz * Oz), 60) - pow(Oz, 60)) + 2.6 * crest + .46 * sheen);
  } });
  // Along an outline a pixel belongs to two surfaces. Record both, each read from its own side.
  static float *out[8]; for (int i = 0; i < 8; i++) out[i] = calloc(N, 4); float *Cv = calloc(N, 4); uint8_t *I1 = calloc(N, 1), *I2 = calloc(N, 1);
  PAR(W, y, { float *src[4]; src[0] = E; src[1] = S; src[2] = T; src[3] = A; for (int x = 0; x < W; x++) {
    size_t I = y * W + x; int a = 0, b = 0; float cov = 1;
    for (int k = LAYERS - 1; k >= 0; k--) { float m = La[k].mask[I]; if (m > .004f) { if (!a) { a = k + 1; cov = m; if (cov > .996f) break; } else if (m > .5f) { b = k + 1; break; } } }
    if (!a) cov = 0; I1[I] = a; I2[I] = b; Cv[I] = cov;
    for (int side = 0; side < 2; side++) { int id = side ? b : a; if (side && cov > .996f) break; size_t J = I; if (Id[I] != id) { double bd = 1e9; for (int j = -3; j <= 3; j++) for (int i = -3; i <= 3; i++) { long X = x + i, Y = (long)y + j; if (X < 0 || Y < 0 || X >= W || Y >= W) continue; size_t Q = (size_t)Y * W + X; if (Id[Q] == id && i * i + j * j < bd) bd = i * i + j * j, J = Q; } }
      for (int k = 0; k < 4; k++) out[side * 4 + k][I] = src[k][J]; }
  } });
  f = fopen(v[2], "wb"); fwrite(&K, 4, 1, f); for (int i = 0; i < 8; i++) fwrite(out[i], 4, N, f); fwrite(Cv, 4, N, f); fwrite(I1, 1, N, f); fwrite(I2, 1, N, f); return fclose(f);
}
