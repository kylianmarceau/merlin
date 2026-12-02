import { useEffect, useMemo, useRef } from 'react';
import type { View } from 'react-native';
import type { HoverCard } from '../../state/types';
import { useActions } from '../../state/window';

/**
 * The pointer entering and leaving a tab (a sidebar row, a tab across the
 * top, a pinned tile), for its hover card. The tab is measured after the
 * pointer arrives; the card opens only if the pointer is still on it then.
 * A tab that unmounts under the pointer (closed, or the tabs moved from the
 * sidebar to the top) lets go of the card, as it never hears the pointer
 * leave. `reach` stretches the card's anchor up and down past the tab, so a
 * card below a tab across the top keeps its place under the strip.
 */
export function useTabHover(tabId: string, ref: React.RefObject<View | null>, side: HoverCard['side'], reach = 0) {
  const actions = useActions();
  const on = useRef(false);
  const id = useRef(tabId);
  id.current = tabId;
  // Gone, or showing another tab now: the tab it showed lets go.
  useEffect(() => () => {
    if (on.current) actions.forgetTab(tabId);
    on.current = false;
  }, [actions, tabId]);
  return useMemo(() => ({
    /** Whether the pointer is on the tab, as its own enter and leave said last. */
    get hovered() { return on.current; },
    hover(over: boolean) {
      on.current = over;
      const tab = id.current;
      if (!over) { actions.leaveTab(tab); return; }
      actions.enterTab(tab);
      ref.current?.measureInWindow((x, y, width, height) =>
        actions.hoverTab(tab, { x, y: y - reach, width, height: height + reach * 2 }, side));
    },
  }), [actions, ref, side, reach]);
}
