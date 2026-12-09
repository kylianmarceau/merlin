// Writes theme.json: the React shell's colours (tokens.ts) and React
// Native's curves and springs, for tests/theme.rs to compare the Rust port
// with. Run from the repository root while the React shell is still there:
//   node shell/crates/merlin-theme/tests/fixtures/generate.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '../../../../..');
const t = await import(join(root, 'apps/browser/src/components/ui/tokens.ts'));

// React Native's spring maths, cut from its own source rather than retyped.
const springSource = readFileSync(join(root, 'node_modules/react-native/Libraries/Animated/animations/SpringAnimation.js'), 'utf8');
const maths = springSource.slice(springSource.indexOf('const zeta ='), springSource.indexOf('this._lastTime = now;'))
  .replace(/: number/g, '').replace(/this\._toValue/g, 'toValue').replace(/this\._startPosition/g, 'startPosition')
  .replace(/this\._frameTime/g, 'frameTime');
const springAt = new Function('c', 'm', 'k', 'v0', 'toValue', 'startPosition', 'frameTime',
  `${maths}\nreturn [position, velocity];`);

// React Native's bezier.js, types stripped.
const bezierSource = readFileSync(join(root, 'node_modules/react-native/Libraries/Animated/bezier.js'), 'utf8')
  .replace(/'use strict';/, '').replace(/export default function/, 'return function')
  .replace(/\): \(x: number\) => number \{/, ') {').replace(/new Array<number>/, 'new Array')
  .replace(/(\w+): number/g, '$1').replace(/\): number \{/g, ') {');
const bezier = new Function(bezierSource)();

const modes = ['light', 'dark'];
const accents = t.accents;
const out = { palette: {}, siteChrome: [], panelGlass: [], controlGlass: [], shellTint: [], falcon: [], tiles: [], curves: [], springs: [] };
for (const mode of modes) {
  out.palette[mode] = {};
  for (const accent of accents) out.palette[mode][accent] = t.palette(mode, accent);
}
const sites = ['#1A73E8', '#FFFFFF', '#000000', '#E3A21A', '#202124', null, 'red'];
for (const mode of modes) for (const style of t.toolbarColors) for (const site of sites) for (const followShell of [false, true])
  for (const surface of ['#FFFFFF', '#202124', '#3A7BEA', null])
    out.siteChrome.push({ mode, style, site, followShell, surface, chrome: t.siteChrome(mode, site, style, followShell, surface) });
const looks = [
  t.classicLook,
  { on: true, translucent: true, tint: 0, transparency: 0.5 },
  { on: true, translucent: true, tint: 0.4, transparency: 0.2 },
  { on: true, translucent: true, tint: 1, transparency: 0.9 },
  { on: true, translucent: true, tint: 0.6, transparency: 0.75, workspaceColor: '#E8664A' },
  { on: false, translucent: false, tint: 0.3, transparency: 0.1 },
];
for (const mode of modes) for (const accent of ['fern', 'gold']) for (const look of looks) {
  for (const backing of [0, 0.72, 0.82]) out.panelGlass.push({ mode, accent, look, backing, glass: t.panelGlass(mode, accent, look, backing) });
  for (const state of ['rest', 'lit', 'pressed', 'active']) out.controlGlass.push({ mode, accent, look, state, glass: t.controlGlass(mode, accent, look, state) });
}
for (const tint of ['rgba(228, 228, 228, 0.84)', 'rgba(24, 24, 24, 0.86)']) for (const look of looks)
  out.shellTint.push({ tint, look, shell: t.shellTintFor(tint, look) });
for (const mode of modes) for (const accent of accents) for (const space of [undefined, '#101010', '#FFEE00', '#3A7BEA', 'nope'])
  out.falcon.push({ mode, accent, space: space ?? null, falcon: t.startFalcon(mode, accent, space) });
for (const site of ['#000000', '#FFFFFF', '#3A7BEA', '#050505', undefined, 'oops']) for (const dark of [false, true])
  out.tiles.push({ site: site ?? null, dark, tint: t.pinnedTileTint(site, dark), ring: t.pinnedTileRing(site, dark) });
const samples = Array.from({ length: 41 }, (_, i) => i / 40).concat([0.001, 0.333, 0.999]);
for (const p of [[0.16, 1, 0.3, 1], [0.4, 0, 1, 1], [0.25, 0.1, 0.25, 1], [0.2, 0.9, 0.25, 1], [0.25, 0.46, 0.45, 0.94], [0, 0, 1, 1], [0.9, 0, 0.1, 1]]) {
  const ease = bezier(...p);
  out.curves.push({ bezier: p, samples: samples.map(x => [x, ease(x)]) });
}
const response = (r, ratio) => { const w = 2 * Math.PI / r; return { stiffness: w * w, damping: 2 * ratio * w, mass: 1 }; };
const springs = { snappy: { stiffness: 520, damping: 40, mass: 1 }, gentle: { stiffness: 260, damping: 28, mass: 1 },
  sidebar: { stiffness: 854, damping: 46, mass: 1 }, press: response(0.2, 0.9), appear: response(0.3, 0.82),
  slide: response(0.34, 0.9), pop: response(0.32, 0.45), settle: response(0.7, 0.85), overdamped: { stiffness: 100, damping: 40, mass: 1 } };
for (const [name, s] of Object.entries(springs)) for (const [from, to, velocity] of [[0, 1, 0], [0.92, 1, 0], [240, 180, -900]]) {
  const points = [];
  for (let frame = 0; frame <= 90; frame += 3) {
    const time = frame / 60;
    points.push([time, ...springAt(s.damping, s.mass, s.stiffness, -velocity, to, from, time)]);
  }
  out.springs.push({ name, spring: s, from, to, velocity, points });
}
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), 'theme.json'), JSON.stringify(out) + '\n');
