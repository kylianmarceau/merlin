import { test } from 'node:test';
import assert from 'node:assert/strict';
import { accents, contrastRatio, palette, startFalcon } from './tokens';

test('the falcon takes the accent when the space has no colour of its own', () => {
  assert.equal(startFalcon('light', 'ocean').paint, '#1F6688');
  assert.equal(startFalcon('dark', 'ocean').paint, '#79BCDD');
});

test("the falcon follows the space's own colour", () => {
  assert.equal(startFalcon('light', 'ocean', '#A13749').paint, '#A13749');
});

test('a space colour as dark as the page is lifted until the falcon reads', () => {
  for (const mode of ['light', 'dark'] as const) {
    const page = palette(mode, 'ocean').startBackground;
    for (const colour of ['#1A1A1A', '#2F5266', '#F4F4F4', '#FFF8E0']) {
      assert.ok(contrastRatio(startFalcon(mode, 'ocean', colour).paint, page) >= 3, `${colour} in ${mode}`);
    }
  }
});

test('the strokes are darker and the underside lighter than the paint in every colour', () => {
  const lightness = (hex: string) => parseInt(hex.slice(1, 3), 16) + parseInt(hex.slice(3, 5), 16) + parseInt(hex.slice(5, 7), 16);
  for (const accent of accents) for (const mode of ['light', 'dark'] as const) {
    const { paint, shade, light } = startFalcon(mode, accent);
    assert.ok(lightness(shade) < lightness(paint) && lightness(paint) < lightness(light), `${accent} in ${mode}`);
  }
});

test('the colour behind the card stays faint', () => {
  const alpha = (rgba: string) => Number(/,\s*([\d.]+)\)$/.exec(rgba)![1]);
  for (const accent of accents) for (const mode of ['light', 'dark'] as const) {
    const { fields, areaLight } = startFalcon(mode, accent);
    for (const colour of [...fields, areaLight]) assert.ok(alpha(colour) <= 0.25, `${accent} in ${mode}: ${colour}`);
  }
});
