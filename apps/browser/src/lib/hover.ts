// The window's one hover pop-up (a control's tooltip, a tab's card), kept in
// step with where the pointer is. Each owner (a control, a tab) says when the
// pointer enters and leaves it; the pop-up's place arrives later, once the
// owner has been measured, and only opens if the pointer is still there.
// Before this, a pointer that crossed a control faster than it could be
// measured left a pop-up that nothing would close: the leave had already
// come and gone when the late measurement opened it.

/** The timers a gate runs on; tests pass a fake one. */
export type Clock = { now(): number; after(ms: number, run: () => void): () => void };

export const realClock: Clock = {
  now: () => Date.now(),
  after(ms, run) {
    const timer = setTimeout(run, ms);
    return () => clearTimeout(timer);
  },
};

export type HoverGate<Owner, Place> = {
  /** The pointer came to `owner`. */
  enter(owner: Owner): void;
  /** `owner` was measured: its pop-up opens after a rest (at once while one shows, or just did) if the pointer is still on it. */
  place(owner: Owner, at: Place): void;
  /** The pointer left `owner`. Its pop-up closes (after `close` ms, so it can be reached); one waiting to open never does. */
  leave(owner: Owner): void;
  /** `owner` was pressed: its pop-up goes at once and stays away until the pointer leaves it. */
  press(owner: Owner): void;
  /** `owner` is gone (unmounted, disabled): it no longer holds the pointer or the pop-up. */
  forget(owner: Owner): void;
  /** The pointer is on the pop-up itself (a hover card): it stays. */
  hold(): void;
  /** The pointer left the pop-up itself. */
  release(): void;
  /** A press elsewhere, a scroll, a drag, the window resizing or losing focus: the pop-up goes at once and the next one waits again. */
  dismiss(): void;
};

export function createHoverGate<Owner, Place>({ open, warm, close = 0, show, hide, shown, clock = realClock }: {
  /** How long the pointer rests before the first pop-up opens. */
  open: number;
  /** For how long after one closes the next opens at once. */
  warm: number;
  /** How long a pop-up stays after the pointer leaves its owner (0: it goes at once). */
  close?: number;
  show(owner: Owner, at: Place): void;
  hide(): void;
  /** The owner whose pop-up is showing now, read from where it is drawn, which other code may also clear. */
  shown(): Owner | null;
  clock?: Clock;
}): HoverGate<Owner, Place> {
  /** What the pointer is on, as the owners' own enters and leaves say. */
  let pointer: Owner | null = null;
  let onPopup = false;
  /** Pressed, and quiet until the pointer leaves it. */
  let quiet: Owner | null = null;
  let waiting: { owner: Owner; cancel(): void } | null = null;
  let closing: (() => void) | null = null;
  let warmUntil = 0;

  const stopWaiting = () => { waiting?.cancel(); waiting = null; };
  const stopClosing = () => { closing?.(); closing = null; };
  const put = (cool: boolean) => {
    stopWaiting();
    stopClosing();
    // Gone, the pop-up can't have the pointer either (it never hears it leave once unmounted).
    onPopup = false;
    const was = shown() !== null;
    if (was) hide();
    warmUntil = cool ? 0 : was ? clock.now() + warm : warmUntil;
  };
  // A pop-up whose owner no longer has the pointer, and which the pointer isn't on either, goes.
  const stale = () => {
    const owner = shown();
    return owner !== null && owner !== pointer && !onPopup;
  };
  const closeSoon = () => {
    if (closing || !stale()) return;
    if (close <= 0) { put(false); return; }
    closing = clock.after(close, () => {
      closing = null;
      if (stale()) put(false);
    });
  };
  const reveal = (owner: Owner, at: Place) => {
    stopWaiting();
    stopClosing();
    // A pop-up cleared elsewhere (a key closes a card) took the pointer's place on it along.
    if (shown() === null) onPopup = false;
    show(owner, at);
  };

  return {
    enter(owner) {
      pointer = owner;
      if (shown() === owner) stopClosing();
    },
    place(owner, at) {
      // Measured after the pointer moved on: nothing opens.
      if (pointer !== owner || quiet === owner) return;
      if (shown() !== null || clock.now() < warmUntil) { reveal(owner, at); return; }
      stopWaiting();
      const cancel = clock.after(open, () => {
        waiting = null;
        if (pointer === owner && quiet !== owner) reveal(owner, at);
      });
      waiting = { owner, cancel };
    },
    leave(owner) {
      if (pointer === owner) pointer = null;
      if (quiet === owner) quiet = null;
      if (waiting?.owner === owner) stopWaiting();
      closeSoon();
    },
    press(owner) {
      quiet = owner;
      if (waiting?.owner === owner) stopWaiting();
      if (shown() !== null) put(false);
    },
    forget(owner) {
      if (pointer === owner) pointer = null;
      if (quiet === owner) quiet = null;
      if (waiting?.owner === owner) stopWaiting();
      if (shown() === owner) put(false);
    },
    hold() {
      onPopup = true;
      stopClosing();
    },
    release() {
      onPopup = false;
      closeSoon();
    },
    dismiss() {
      // Whatever is under the pointer now waits for it to leave and come back.
      quiet = pointer;
      onPopup = false;
      put(true);
    },
  };
}
