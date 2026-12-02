import React, { createContext, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { Animated, View } from 'react-native';
import { KeyCap } from './KeyCap';
import { createHoverGate } from '../../lib/hover';
import { duration, presenceStyle, useLatest, usePresence } from './motion';
import { Panel } from './Panel';
import type { Frame } from './Popover';
import { Text } from './Text';
import { useTheme } from './theme';
import { geometry, space } from './tokens';

/**
 * What a control's tooltip says, as in Dia: what it does, its shortcut as
 * keys ("⌘", "["), and an optional second line ("Hold to see history").
 */
export type TooltipSpec = { text: string; keys?: string[]; detail?: string };
type Shown = TooltipSpec & { frame: Frame };
/** One control's claim on the tooltip: who it is, so a late leave from one control never closes the next one's. */
type Owner = object;
type Api = {
  enter(owner: Owner): void;
  place(owner: Owner, spec: TooltipSpec, frame: Frame, covered: boolean): void;
  leave(owner: Owner): void;
  press(owner: Owner): void;
  forget(owner: Owner): void;
  cover(): () => void;
};
const TooltipContext = createContext<Api | null>(null);
/** Inside a modal sheet, dialog or peek (TooltipCover). */
const CoverScope = createContext(false);

/**
 * Holds the window's one tooltip and draws it above everything. A tooltip
 * waits half a second under a still pointer; while one is showing, or just
 * after, the next appears at once as the pointer moves along the controls.
 * It opens only for the control the pointer is on when it has been measured
 * (lib/hover.ts), and goes when the window resizes or goes to the back.
 */
export function TooltipLayer({ bounds, suppress = false, active = true, children }: React.PropsWithChildren<{
  bounds: { width: number; height: number };
  /** A tab's hover card is showing: no tooltip opens over or beside it (a row's close button under the pointer). */
  suppress?: boolean;
  /** The window is in front; when it goes to the back the tooltip goes. */
  active?: boolean;
}>) {
  const [shown, setShown] = useState<Shown | null>(null);
  const current = useRef<Owner | null>(null);
  const covers = useRef(0);
  const quiet = useRef(suppress);
  quiet.current = suppress;
  const gate = useMemo(() => createHoverGate<Owner, Shown>({
    open: duration.hoverCard, warm: duration.hoverWarm,
    show(owner, tip) { current.current = owner; setShown(tip); },
    hide() { current.current = null; setShown(null); },
    shown: () => current.current,
  }), []);
  const api = useMemo<Api>(() => ({
    enter: gate.enter,
    place(owner, spec, frame, covered) {
      // Hover reaches controls under a modal too (tracking areas ignore what
      // is drawn over them), so only those inside it may show a tooltip.
      if ((covers.current > 0 && !covered) || quiet.current) return;
      gate.place(owner, { ...spec, frame });
    },
    leave: gate.leave,
    press: gate.press,
    forget: gate.forget,
    cover() {
      covers.current += 1;
      gate.dismiss();
      return () => { covers.current -= 1; };
    },
  }), [gate]);
  useEffect(() => () => gate.dismiss(), [gate]);
  useEffect(() => { if (suppress || !active) gate.dismiss(); }, [suppress, active, gate]);
  // A resize (full screen, a zoom) moves the controls out from under the tooltip.
  useEffect(() => { gate.dismiss(); }, [bounds.width, bounds.height, gate]);
  return <TooltipContext.Provider value={api}>
    {children}
    <Bubble tip={suppress ? null : shown} bounds={bounds} />
  </TooltipContext.Provider>;
}

function Bubble({ tip, bounds }: { tip: (TooltipSpec & { frame: Frame }) | null; bounds: { width: number; height: number } }) {
  const { reduceMotion } = useTheme();
  const kept = useLatest(tip);
  const presence = usePresence(!!tip, 'fade', reduceMotion);
  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  useEffect(() => { setSize(null); }, [kept?.text, kept?.detail, kept?.keys?.join(' ')]);
  if (!kept || !presence.mounted) return null;
  const { frame } = kept;
  const gap = space.xs + space.hair;
  // Under the control, centred on it; above it when there's no room below.
  const below = frame.y + frame.height + gap;
  const height = size?.height ?? 0;
  const top = below + height > bounds.height - space.sm ? frame.y - gap - height : below;
  const width = size?.width ?? 0;
  const left = Math.max(space.sm, Math.min(bounds.width - width - space.sm, frame.x + frame.width / 2 - width / 2));
  return <Animated.View pointerEvents="none" onLayout={e => {
    const { width: w, height: h } = e.nativeEvent.layout;
    if (!size || size.width !== w || size.height !== h) setSize({ width: w, height: h });
  }}
    style={[{ position: 'absolute', top, left, maxWidth: geometry.tooltip, opacity: size ? 1 : 0 }, size ? presenceStyle(presence.progress, 'fade') : null]}>
    <Panel fill="surfacePopoverSolid" radius="sm" elevation="menu" style={{ paddingHorizontal: space.sm, paddingVertical: space.xs + space.hair }}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.sm }}>
        <Text variant="label" weight="regular">{kept.text}</Text>
        {!!kept.keys?.length && <View style={{ flexDirection: 'row', gap: space.hair }}>
          {kept.keys.map((key, i) => <KeyCap key={`${i}:${key}`}>{key}</KeyCap>)}
        </View>}
      </View>
      {!!kept.detail && <Text variant="caption" tone="textSecondary">{kept.detail}</Text>}
    </Panel>
  </Animated.View>;
}

/**
 * Hover handlers that show `spec` beside the view `ref` points at. Without
 * a TooltipLayer above (a pop-up window) they do nothing. A press puts the
 * tooltip away until the pointer leaves, so it never sits over the popover
 * or menu the press opened. A control that goes away, or loses its tooltip,
 * while its tooltip shows takes the tooltip with it.
 */
export function useTooltip(spec: TooltipSpec | null, ref: React.RefObject<View | null>) {
  const api = useContext(TooltipContext);
  const covered = useContext(CoverScope);
  const latest = useRef(spec);
  latest.current = spec;
  const owner = useRef<Owner>({}).current;
  const none = spec === null;
  useEffect(() => { if (none) api?.forget(owner); }, [none, api, owner]);
  useEffect(() => () => api?.forget(owner), [api, owner]);
  return useMemo(() => ({
    enter() {
      if (!api || !latest.current) return;
      api.enter(owner);
      ref.current?.measureInWindow((x, y, width, height) => {
        // The gate drops it if the pointer has left since.
        if (latest.current) api.place(owner, latest.current, { x, y, width, height }, covered);
      });
    },
    press() { api?.press(owner); },
    leave() { api?.leave(owner); },
  }), [api, ref, covered, owner]);
}

/**
 * Wraps a modal's content (a sheet, a dialog, a peek over a scrim): while
 * one is up, controls under it show no tooltips, only those inside it.
 */
export function TooltipCover({ children }: React.PropsWithChildren) {
  const api = useContext(TooltipContext);
  useEffect(() => api?.cover(), [api]);
  return <CoverScope.Provider value>{children}</CoverScope.Provider>;
}
