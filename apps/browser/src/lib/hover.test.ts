import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHoverGate, type Clock } from './hover';

function fakeClock() {
  let now = 0;
  let timers: { at: number; run(): void }[] = [];
  const clock: Clock = {
    now: () => now,
    after(ms, run) {
      const timer = { at: now + ms, run };
      timers.push(timer);
      return () => { timers = timers.filter(t => t !== timer); };
    },
  };
  const advance = (ms: number) => {
    now += ms;
    for (;;) {
      const due = timers.filter(t => t.at <= now).sort((a, b) => a.at - b.at)[0];
      if (!due) return;
      timers = timers.filter(t => t !== due);
      due.run();
    }
  };
  return { clock, advance, pending: () => timers.length };
}

function gate(close = 0) {
  const time = fakeClock();
  let showing: { owner: string; at: string } | null = null;
  const g = createHoverGate<string, string>({
    open: 500, warm: 300, close, clock: time.clock,
    show: (owner, at) => { showing = { owner, at }; },
    hide: () => { showing = null; },
    shown: () => showing?.owner ?? null,
  });
  return { g, ...time, showing: () => showing, clear: () => { showing = null; } };
}

test('a pop-up opens after the pointer rests on its owner, and goes when it leaves', () => {
  const { g, advance, showing } = gate();
  g.enter('new-tab');
  g.place('new-tab', 'below');
  advance(499);
  assert.equal(showing(), null);
  advance(1);
  assert.deepEqual(showing(), { owner: 'new-tab', at: 'below' });
  g.leave('new-tab');
  assert.equal(showing(), null);
});

test('a measurement that arrives after the pointer left opens nothing, ever', () => {
  // The stuck "New tab" tooltip: enter, leave, then the late measurement.
  const { g, advance, showing, pending } = gate();
  g.enter('new-tab');
  g.leave('new-tab');
  g.place('new-tab', 'below');
  advance(10_000);
  assert.equal(showing(), null);
  assert.equal(pending(), 0);
});

test('the same holds for a card that waits before closing', () => {
  const { g, advance, showing } = gate(200);
  g.enter('tab-1');
  g.leave('tab-1');
  g.place('tab-1', 'card');
  advance(10_000);
  assert.equal(showing(), null);
});

test('a leave from the last owner, arriving after the next one was entered, does not cancel the next one', () => {
  const { g, advance, showing } = gate();
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.enter('b');
  g.leave('a');
  assert.equal(showing(), null, 'a goes');
  g.place('b', 'b');
  assert.deepEqual(showing(), { owner: 'b', at: 'b' }, 'b opens at once, the tooltips being warm');
});

test('an owner entered but never measured does not keep the last pop-up open', () => {
  const { g, advance, showing } = gate(200);
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.enter('b'); // b has no pop-up of its own and never places one
  g.leave('a');
  advance(200);
  assert.equal(showing(), null);
});

test('the next pop-up opens at once just after one closed, and waits again later', () => {
  const { g, advance, showing } = gate();
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.leave('a');
  g.enter('b');
  g.place('b', 'b');
  assert.equal(showing()?.owner, 'b');
  g.leave('b');
  advance(301);
  g.enter('c');
  g.place('c', 'c');
  assert.equal(showing(), null);
  advance(500);
  assert.equal(showing()?.owner, 'c');
});

test('a card stays while the pointer crosses onto it, and goes once it leaves the card too', () => {
  const { g, advance, showing } = gate(200);
  g.enter('tab');
  g.place('tab', 'card');
  advance(500);
  g.leave('tab');
  advance(100);
  g.hold();
  advance(1000);
  assert.equal(showing()?.owner, 'tab');
  g.release();
  advance(199);
  assert.equal(showing()?.owner, 'tab');
  advance(1);
  assert.equal(showing(), null);
});

test('coming back from the card to its tab keeps it', () => {
  const { g, advance, showing } = gate(200);
  g.enter('tab');
  g.place('tab', 'card');
  advance(500);
  g.leave('tab');
  g.hold();
  g.release();
  g.enter('tab');
  advance(1000);
  assert.equal(showing()?.owner, 'tab');
});

test('a press puts the pop-up away until the pointer leaves, even if its owner is measured again', () => {
  const { g, advance, showing } = gate();
  g.enter('tab');
  g.place('tab', 'card');
  advance(500);
  g.press('tab');
  assert.equal(showing(), null);
  g.place('tab', 'moved'); // the tab slid under the resting pointer and measured itself again
  advance(10_000);
  assert.equal(showing(), null);
  g.leave('tab');
  g.enter('tab');
  g.place('tab', 'again');
  advance(500);
  assert.equal(showing()?.owner, 'tab');
});

test('dismissing (a resize, the window going to the back) closes it and the next waits again', () => {
  const { g, advance, showing } = gate(200);
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.dismiss();
  assert.equal(showing(), null);
  g.place('a', 'a');
  advance(10_000);
  assert.equal(showing(), null, 'the owner under the pointer stays quiet until it is entered again');
  g.leave('a');
  g.enter('b');
  g.place('b', 'b');
  assert.equal(showing(), null, 'not warm');
  advance(500);
  assert.equal(showing()?.owner, 'b');
});

test('an owner that goes away while its pop-up shows takes the pop-up with it', () => {
  const { g, advance, showing, pending } = gate(200);
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.forget('a');
  assert.equal(showing(), null);
  g.enter('b');
  g.place('b', 'b');
  g.forget('b');
  advance(10_000);
  assert.equal(showing(), null);
  assert.equal(pending(), 0);
});

test('a pop-up cleared elsewhere is not counted as showing', () => {
  const { g, advance, showing, clear } = gate(200);
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  clear(); // e.g. a keypress closed the card from the store
  g.leave('a');
  g.enter('b');
  g.place('b', 'b');
  assert.equal(showing(), null);
  advance(500);
  assert.equal(showing()?.owner, 'b');
});

test('a card closed while the pointer was on it does not keep the next one open', () => {
  const { g, advance, showing, clear } = gate(200);
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.leave('a');
  g.hold();
  clear(); // a key closed it from the store; the unmounted card never says the pointer left
  g.enter('b');
  g.place('b', 'b');
  advance(500);
  assert.equal(showing()?.owner, 'b');
  g.leave('b');
  advance(200);
  assert.equal(showing(), null);
});

test('a card pressed from inside goes, and the next card still closes when left', () => {
  const { g, advance, showing } = gate(200);
  g.enter('a');
  g.place('a', 'a');
  advance(500);
  g.leave('a');
  g.hold();
  g.dismiss(); // pressed one of its buttons
  g.enter('b');
  g.place('b', 'b');
  advance(500);
  g.leave('b');
  advance(200);
  assert.equal(showing(), null);
});
