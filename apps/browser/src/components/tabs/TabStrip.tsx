import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Animated, PanResponder, ScrollView, View } from 'react-native';
import type { Tab } from '../../state/types';
import { useActions, useSnapshot } from '../../state/window';
import {
  ContextMenu, DragRegion, Fade, SwipeArea, GlassFill, Icon, IconButton, PaletteScope, Text, duration, geometry, radius, space, useColorFade,
  groupColorRoles, opacity, tick, useHeld, useHoverFade, useInteraction, useLatest, usePresence, useSlide, useTheme, useTimeout, Panel, Pressable, type Palette,
} from '../ui';
import { StripGroupChip, chipWidth } from './TabGroups';
import { Favicon } from '../favicon/Favicon';
import { SoundButton, tabTitle as rowTitle } from './TabRow';
import { useSiteChrome } from './siteChrome';
import { useTabHover } from './tabHover';
import { DownloadsButton } from './WindowButtons';
import { SpaceChip, SpaceHint, useSpaceSlide } from './Spaces';
import { dropBefore, dropPlace, itemSlot, layoutStrip, reflow, type Slot, type StripItem, type StripLayout, type StripMetrics } from './stripLayout';

const rowTop = (geometry.strip - geometry.stripTabHeight) / 2;
const rowBand = { position: 'absolute', top: rowTop, height: geometry.stripTabHeight } as const;
// A tab's own view is only its pill, rowTop down the strip: the strip above
// and below it is empty space, which moves the window and zooms it on a
// double click. Inside a tab, its shapes are placed from the pill's top.
const tabBand = { position: 'absolute', top: 0, height: geometry.stripTabHeight } as const;
const tabFace = { ...tabBand, left: 0, right: 0, borderRadius: radius.tab };
const pinFace = { ...tabFace, top: geometry.stripPinInset, height: geometry.stripTabHeight - geometry.stripPinInset * 2,
  left: geometry.stripPinInset, right: geometry.stripPinInset, borderRadius: radius.tab - geometry.stripPinInset };
const tabTop = geometry.strip - geometry.joinedTab;
const metrics: StripMetrics = {
  tab: geometry.stripTab, floor: geometry.stripTabFloor, active: geometry.stripTabActive,
  icon: geometry.stripTabIcon, gap: geometry.stripGap, pinGap: geometry.stripPinGap, dockGap: geometry.stripDockGap,
  trailing: geometry.control + geometry.stripGap, chipWidth,
};
// Room either side of a scrolled lane for the joined tab's ears.
const ear = geometry.joinedEar;

/**
 * An item being dragged. `tabId` is the tab under the pointer (one side of
 * a split view); `out` is set once it has left the tabs for the page, and
 * `released` once it has been let go and waits for the browser's new order.
 */
type Drag = { key: string; tabId: string; dx: number; out: boolean; released: boolean };
type DragHandlers = { onDrag(dx: number, x: number, y: number): void; onDrop(dx: number, cancelled: boolean): void };

/**
 * Tabs across the top of the window, on the tinted shell beside the traffic
 * lights. The active tab grows out of the toolbar like the tab of a folder,
 * in the colour of the site; it slides to whichever tab becomes active.
 * Pinned tabs are icons in a soft group; the others share the width. As in
 * Dia, crowded tabs shrink to a minimum (the active one to a wider one),
 * narrow ones drop their ×, and past that the tabs scroll behind a faded
 * edge. After a close the tabs keep their widths, so the next × comes under
 * the pointer, until it leaves the strip. A split view's two tabs are one
 * piece, as in Ardia.
 * Drag a tab (or a split) to reorder it; pull a tab down onto the page to
 * show it in a split view, or out of the window to give it a window of its
 * own. Empty space moves the window.
 */
export function TabStrip({ floating = false }: {
  /** Peeking in over the page while the tabs are hidden: no toolbar to join, so the active tab is a white pill. */
  floating?: boolean;
} = {}) {
  const snapshot = useSnapshot();
  const actions = useActions();
  const { colors, glass } = useTheme();
  const chrome = useSiteChrome();
  const [room, setRoom] = useState(0);
  // Two fingers across the tabs change space, as over Arc's and Zen's sidebar; past the last, a new one.
  const slide = useSpaceSlide(room);
  const [drag, setDrag] = useState<Drag | null>(null);
  const activeId = snapshot.activeTabId;
  const groups = snapshot.groups ?? [];
  const [hold, setHold] = useState(0);
  const full = useMemo(() => layoutStrip(snapshot.tabs, groups, activeId, room, metrics, null, hold),
    [snapshot.tabs, snapshot.groups, activeId, room, hold]);  // eslint-disable-line react-hooks/exhaustive-deps
  // A tab closed under the pointer: the others keep their widths until it leaves the strip.
  const inside = useRef(false);
  const before = useRef({ count: full.count, cells: full.cells });
  useEffect(() => {
    // Read now: the updater runs after this render's `before` has moved on.
    const held = before.current.cells;
    if (full.count < before.current.count && inside.current) setHold(h => Math.max(h, held));
  }, [full.count]);  // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { before.current = { count: full.count, cells: full.cells }; });
  // A tab pulled out of the tabs leaves its place and the others close up;
  // a split's side stays in its split, faded, until it lands.
  const dragged = drag ? [...full.pinned, ...full.open].find(i => i.key === drag.key) ?? null : null;
  const liftedKey = drag?.out && dragged?.tabs.length === 1 ? drag.key : null;
  const layout = useMemo(() => (liftedKey ? layoutStrip(snapshot.tabs, groups, activeId, room, metrics, liftedKey, hold) : full),
    [full, liftedKey]);  // eslint-disable-line react-hooks/exhaustive-deps
  const shown = [...layout.pinned, ...layout.open];
  const lifted = liftedKey ? dragged : null;

  // A dropped tab keeps its new place until Chromium reports the new order (or split).
  const order = snapshot.tabs.map(t => `${t.id}:${t.split ?? ''}`).join(' ');
  useEffect(() => { setDrag(current => (current?.released ? null : current)); }, [order]);
  useTimeout(() => { if (drag?.released) setDrag(null); }, duration.dropSettle, [drag?.released]);

  const laneOf = (item: StripItem) => (item.pinned ? layout.pinned : layout.open);
  const moving = drag && !drag.out ? shown.find(i => i.key === drag.key) : undefined;
  const place = drag && moving ? dropPlace(laneOf(moving), layout.slots, drag.key, drag.dx, moving.pinned ? metrics.pinGap : metrics.gap) : -1;
  const slots = drag && moving && place >= 0 ? reflow(laneOf(moving), layout.slots, drag.key, place) : layout.slots;
  const following = !!drag && !drag.released && !drag.out;
  // A tick at each new place, as in Ardia.
  const lastPlace = useRef(place);
  useEffect(() => {
    if (following && place >= 0 && lastPlace.current >= 0 && place !== lastPlace.current) tick('alignment');
    lastPlace.current = following ? place : -1;
  }, [place, following]);
  /** Where an item is drawn: under the pointer while it is dragged, else in its place. */
  const slotOf = (item: StripItem): Slot | null => {
    if (item === lifted) return itemSlot(item, full.slots);
    const home = itemSlot(item, layout.slots);
    if (following && item.key === drag.key) return home && { ...home, x: home.x + drag.dx };
    return itemSlot(item, slots);
  };
  const holdsActive = (item: StripItem) => item.tabs.some(t => t.id === activeId);
  const activeItem = shown.find(holdsActive) ?? (lifted && holdsActive(lifted) ? lifted : null);
  const joined = activeItem && !activeItem.pinned && !floating ? activeItem : null;

  const dragTo = (key: string, tabId: string, dx: number, x: number, y: number) => {
    const out = actions.tabDragMove(tabId, x, y, y > geometry.strip + geometry.tearOff);
    setDrag({ key, tabId, dx: out ? 0 : dx, out, released: false });
  };
  const release = (key: string, dx: number, cancelled: boolean) => {
    const wasOut = !!drag?.out;
    const result = cancelled ? (actions.tabDragCancel(), wasOut ? 'stayed' : 'reorder') : actions.tabDragEnd();
    // Gone to a split or a window: it stays out of the tabs until the browser says where it went.
    if (result === 'moved') setDrag(current => current && { ...current, released: true });
    else if (result === 'stayed') setDrag(null);
    else drop(key, dx);
  };
  const drop = (key: string, dx: number) => {
    const item = shown.find(i => i.key === key);
    if (!item) { setDrag(null); return; }
    const lane = laneOf(item);
    const to = dropPlace(lane, layout.slots, key, dx, item.pinned ? metrics.pinGap : metrics.gap);
    if (to < 0 || to === lane.indexOf(item)) { setDrag(null); return; }
    setDrag({ key, tabId: item.tabs[0].id, dx, out: false, released: true });
    void actions.moveTab(item.tabs[0].id, dropBefore(snapshot.tabs, lane, key, to));
  };
  const handlers = (key: string, tabId: string): DragHandlers => ({
    onDrag: (dx, x, y) => dragTo(key, tabId, dx, x, y),
    onDrop: (dx, cancelled) => release(key, dx, cancelled),
  });

  const plusX = (layout.scrolls ? layout.lane : layout.end) + metrics.gap;
  const tabsDrawn = <>
    {!drag && layout.chips.map(chip => chip.end > chip.x + chip.width &&
      <View key={`wash:${chip.group.id}`} pointerEvents="none" style={{ ...rowBand, left: chip.x,
        width: chip.end - chip.x, borderRadius: radius.tab, backgroundColor: colors[groupColorRoles[chip.group.color]], opacity: opacity.groupWash }} />)}
    {!floating && <JoinedShape slot={joined ? slotOf(joined) : null} color={chrome.bar} hidden={joined === lifted && !!lifted}
      following={following && joined?.key === drag?.key} />}
    {!!layout.pinned.length && <View pointerEvents="none" style={{ ...rowBand, left: 0,
      width: layout.pinnedEnd, borderRadius: radius.tab, borderWidth: glass.on ? 0 : geometry.stripDockStroke,
      borderColor: colors.tabDivider, backgroundColor: glass.on ? colors.fillTransparent : colors.fillShellGroup }}>
      {glass.on && <GlassFill radius={radius.tab} state="rest" />}
    </View>}
    {layout.chips.map(chip => <StripGroupChip key={`chip:${chip.group.id}`} group={chip.group} x={chip.x} width={chip.width}
      top={rowTop} height={geometry.stripTabHeight} />)}
    {[...shown, ...(lifted ? [lifted] : [])].map(item => {
      const slot = slotOf(item);
      if (!slot) return null;
      const active = holdsActive(item);
      const roles = item === joined ? chrome.roles : null;
      // The joined shape sits behind the whole strip. Give the raised item its own opaque fill.
      const dragFill = following && item.key === drag?.key ? (item === joined ? chrome.bar : colors.surfaceSolid) : undefined;
      if (item.tabs.length > 1) return <StripSplit key={item.key} tabs={item.tabs} slot={slot} activeId={activeId}
        pinned={item.pinned} floating={floating} roles={roles} dragFill={dragFill} handlers={tabId => handlers(item.key, tabId)}
        liftedId={drag?.out && drag.key === item.key ? drag.tabId : null} />;
      const tab = item.tabs[0];
      return <StripTab key={item.key} tab={tab} slot={slot} active={active} pinned={item.pinned} roles={roles}
        dragFill={dragFill} pill={floating && active} lifted={item === lifted} {...handlers(item.key, tab.id)} />;
    })}
  </>;
  // Crowded tabs scroll sideways under two fingers themselves, so then the swipe is theirs.
  return <SwipeArea onSwipe={slide.onSwipe} enabled={slide.enabled && !floating && !drag && !layout.scrolls}
    style={{ position: 'absolute', top: 0, left: 0, right: 0, height: geometry.strip }}>
  <View style={{ flex: 1, flexDirection: 'row', paddingLeft: geometry.sidebarCollapsedInset + space.xs, paddingRight: space.sm + space.hair }}
    onMouseEnter={() => { inside.current = true; }} onMouseLeave={() => { inside.current = false; setHold(0); }}>
    <DragRegion style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0 }} />
    {snapshot.private && <View style={{ height: geometry.strip, justifyContent: 'center', marginRight: space.sm }}>
      <Icon name="eye.slash" tone="iconSecondary" size="small" />
    </View>}
    <View style={{ flex: 1, height: geometry.strip }} pointerEvents="box-none" onLayout={e => setRoom(e.nativeEvent.layout.width)}>
      <Animated.View pointerEvents="box-none" style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, opacity: slide.opacity,
        transform: [{ translateX: slide.x }] }}>
      {room > 0 && <>
        {layout.scrolls
          ? <ScrolledLane layout={layout} activeSlot={activeItem ? itemSlot(activeItem, layout.slots) : null} still={!!drag}>{tabsDrawn}</ScrolledLane>
          : tabsDrawn}
        <PlusButton x={plusX} onPress={() => void actions.openNewTab()} />
      </>}
      </Animated.View>
      <SpaceHint hint={slide.hint} x={slide.x} width={room} />
    </View>
    {!floating && <View style={{ height: geometry.strip, justifyContent: 'center', marginLeft: space.xs, marginRight: space.xs }}>
      <SpaceChip />
    </View>}
    <View style={{ justifyContent: 'center' }}>
      <DownloadsButton />
    </View>
  </View>
  </SwipeArea>;
}

/**
 * The active tab's outline, in the toolbar's colour, joined to the toolbar
 * with a concave ear at each bottom corner. Each ear is a ring clipped to a
 * square: the ring's inner edge is the curve, so nothing is drawn over the
 * translucent shell. It reaches a point below the strip to cover the card's
 * top edge, so tab and toolbar read as one piece. Under a split view it
 * spans both of its tabs; it fades while the active tab is pulled out.
 */
function JoinedShape({ slot, color, following, hidden }: { slot: Slot | null; color: string; following: boolean; hidden: boolean }) {
  const { colors, reduceMotion } = useTheme();
  const kept = useLatest(slot);
  const { x, width } = useSlide(kept, reduceMotion, following);
  const fill = useColorFade(color, reduceMotion);
  const presence = usePresence(!!slot && !hidden, 'fade', reduceMotion);
  if (!kept || !presence.mounted) return null;
  const ring = ear * 2;
  const rim = geometry.stripTabRimWidth;
  // Position animates on the outer view and opacity on the inner one: they run on different drivers.
  return <Animated.View pointerEvents="none" style={{ position: 'absolute', top: tabTop, left: x, width,
    height: geometry.joinedTab + geometry.hairline }}>
    <Animated.View style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, opacity: presence.progress }}>
      <Animated.View style={{ position: 'absolute', top: rim, left: rim, right: rim, bottom: 0, backgroundColor: fill,
        borderTopLeftRadius: radius.tab, borderTopRightRadius: radius.tab }} />
      <View style={{ position: 'absolute', bottom: 0, left: rim - ear, width: ear, height: ear, overflow: 'hidden' }}>
        <Animated.View style={{ position: 'absolute', left: -ring, top: -ring, width: ring * 2, height: ring * 2, borderRadius: ring,
          borderWidth: ring - ear, borderColor: fill }} />
      </View>
      <View style={{ position: 'absolute', bottom: 0, right: rim - ear, width: ear, height: ear, overflow: 'hidden' }}>
        <Animated.View style={{ position: 'absolute', left: ear - ring, top: -ring, width: ring * 2, height: ring * 2, borderRadius: ring,
          borderWidth: ring - ear, borderColor: fill }} />
      </View>
      <View style={{ position: 'absolute', top: 0, left: 0, right: 0, height: radius.tab, overflow: 'hidden' }}>
        <View style={{ height: radius.tab * 2, borderWidth: rim, borderRadius: radius.tab + rim, borderColor: colors.stripTabRim }} />
      </View>
    </Animated.View>
  </Animated.View>;
}

/** A pan responder for dragging a tab, made once, that always calls the latest handlers. */
function useTabPan({ onDrag, onDrop }: DragHandlers) {
  const latest = useRef({ onDrag, onDrop });
  latest.current = { onDrag, onDrop };
  return useMemo(() => PanResponder.create({
    onMoveShouldSetPanResponderCapture: (_, g) => Math.hypot(g.dx, g.dy) > space.xs,
    onPanResponderMove: (_, g) => latest.current.onDrag(g.dx, g.moveX, g.moveY),
    onPanResponderRelease: (_, g) => latest.current.onDrop(g.dx, false),
    onPanResponderTerminate: (_, g) => latest.current.onDrop(g.dx, true),
    onPanResponderTerminationRequest: () => false,
  }), []);
}

const tabTitle = (tab: Tab) => rowTitle(tab);

function StripTitle({ title, available, active, sleeping, secondary }: {
  title: string; available: number; active: boolean; sleeping?: boolean; secondary?: boolean;
}) {
  const fade = Math.min(geometry.stripTitleFadeMax, Math.max(geometry.stripTitleFadeMin, available / 3));
  // The title is laid out far wider than the tab and only faded out, and a
  // view takes clicks wherever it is laid out, faded or not: without this the
  // last tab's title took every click on the empty strip to its right.
  return <Fade style={{ flex: 1, minWidth: 0, opacity: sleeping ? opacity.sleeping : 1 }} endLength={fade}>
    <View pointerEvents="none">
      <Text variant="row" lines={1} ellipsizeMode="clip" style={{ width: geometry.titleRun }}
        tone={active ? 'tabTextActive' : secondary ? 'textSecondary' : 'tabText'} weight={active ? 'medium' : undefined}>{title}</Text>
    </View>
  </Fade>;
}

function StripClose({ title, onPress, onFocus, onBlur, focusable }: {
  title: string; onPress(): void; onFocus?(): void; onBlur?(): void; focusable?: boolean;
}) {
  return <IconButton label={`Close ${title}`} tip="Close tab" keys={['⌘', 'W']} icon="xmark" size="small"
    art={<Icon name="xmark" size="chevron" weight="semibold" />}
    onPress={onPress} onFocus={onFocus} onBlur={onBlur} focusable={focusable} />;
}

type StripTabProps = DragHandlers & {
  tab: Tab; slot: Slot; active: boolean; pinned: boolean; dragFill?: string;
  /** The active tab drawn as a white pill, when there is no toolbar for it to join. */
  pill?: boolean;
  /** Pulled out of the tabs: it fades while the page shows where it can go. */
  lifted: boolean;
  /** The site's colours, for the active tab, which sits on the joined shape. */
  roles: Partial<Palette> | null;
};

const StripTab = React.memo(function StripTab({ tab, slot, active, pinned, dragFill, lifted, roles, pill = false, onDrag, onDrop }: StripTabProps) {
  const actions = useActions();
  const { colors, reduceMotion, glass } = useTheme();
  const { focused, handlers } = useInteraction();
  const [hovered, setHovered] = useState(false);
  const [closeFocused, setCloseFocused] = useState(false);
  const iconOnly = pinned || (!active && slot.width < geometry.stripTabTitleMin);
  const dragging = dragFill !== undefined;
  const { x, width } = useSlide(slot, reduceMotion, dragging);
  const there = usePresence(!lifted, 'fade', reduceMotion);
  const wash = useHoverFade(!active && hovered && !dragging, reduceMotion);
  // The active tab's × waits for the joined shape to land under it, so it
  // never shows outside its tab while the shape slides; a hovered tab's
  // fades in at once.
  const landed = useHeld(active, reduceMotion ? duration.instant : duration.slide);
  const closeOn = !pinned && !dragging && !lifted && (active || slot.width >= geometry.stripTabCloseMin) &&
    (hovered || focused || closeFocused || (active && (reduceMotion || landed)));
  const close = usePresence(closeOn, 'fade', reduceMotion);
  const pan = useTabPan({ onDrag, onDrop });
  const ref = useRef<View>(null);
  const title = tabTitle(tab);
  const sound = tab.audible || tab.muted;
  const showSound = sound && (!tab.muted || hovered);
  const trailing = geometry.stripCloseInset + (Number(showSound) + Number(closeOn || close.mounted)) * geometry.iconButton;
  const titleRoom = slot.width - geometry.stripLabelInset - geometry.favicon - geometry.stripLabelGap - trailing;
  const face = pinned ? pinFace : tabFace;
  // The card sits under the strip, not just under the pill.
  const card = useTabHover(tab.id, ref, 'below', rowTop);
  const hover = (on: boolean) => { setHovered(on); card.hover(on); };
  // A tab that slides under a resting pointer (its neighbour closed) moves
  // its card along once it has settled, rather than leaving it where the
  // tab was when the pointer met it.
  useTimeout(() => { if (card.hovered) card.hover(true); }, reduceMotion ? duration.instant : duration.slide, [slot.x, slot.width]);
  const label = `${tab.pinned ? 'Pinned: ' : ''}${title}${tab.loading ? ', loading' : ''}${tab.muted ? ', muted' : tab.audible ? ', playing audio' : ''}${
    tab.engine === 'webkit' ? ', in WebKit' : ''}`;
  const body = <Animated.View ref={ref} {...pan.panHandlers} onMouseEnter={() => hover(true)} onMouseLeave={() => hover(false)}
    style={{ position: 'absolute', top: rowTop, left: x, width, height: geometry.stripTabHeight, zIndex: dragging ? 2 : undefined }}>
    <Animated.View style={{ flex: 1, opacity: there.progress }}>
      {dragging && <View pointerEvents="none" style={{ ...face, backgroundColor: dragFill }} />}
      {pill && !pinned && !dragging && <Panel fill="tabActive" radius="tab" elevation="tab" border="tabActiveBorder" style={tabFace} />}
      {pinned && active && !glass.on && !dragging && <View pointerEvents="none" style={{ ...pinFace,
        borderWidth: geometry.stripDockStroke, borderColor: colors.tabActiveBorder, backgroundColor: colors.tabActive }} />}
      <ContextMenu onOpen={() => { actions.closeHoverCard(); void actions.tabMenu(tab.id); }} style={{ flex: 1 }}>
        <Pressable accessibilityRole="button" accessibilityState={{ selected: active }} accessibilityLabel={label}
          focusable {...handlers}
          keyDownEvents={[{ key: 'Enter' }, { key: ' ' }]} onKeyDown={e => {
            if (e.nativeEvent.key === 'Enter' || e.nativeEvent.key === ' ') void actions.activateTab(tab.id);
          }}
          // Like a folder tab: it comes forward as soon as it is pressed.
          onPressIn={() => { actions.closeHoverCard(); if (!active) void actions.activateTab(tab.id); }}
          style={{ flex: 1, flexDirection: 'row', alignItems: 'center', gap: geometry.stripLabelGap, justifyContent: iconOnly ? 'center' : 'flex-start',
            paddingLeft: iconOnly ? 0 : geometry.stripLabelInset, paddingRight: iconOnly ? 0 : trailing }}>
          {({ pressed }) => <>
            {(!pinned || !glass.on) && <Animated.View pointerEvents="none" style={{ ...face,
              backgroundColor: colors[pressed ? 'tabPressed' : 'tabHoverInset'], opacity: pressed && !dragging ? 1 : wash }} />}
            {glass.on && pinned && !dragging && (active || hovered || pressed) && <View pointerEvents="none" style={pinFace}>
              <GlassFill radius={pinFace.borderRadius} state={pressed ? 'pressed' : active ? 'active' : 'lit'} />
            </View>}
            <View style={{ width: geometry.favicon, height: geometry.favicon, alignItems: 'center', justifyContent: 'center' }}>
              <Favicon tab={tab} busy={tab.loading && !active} badges />
            </View>
            {!iconOnly && <StripTitle title={title} available={titleRoom} active={active} sleeping={tab.discarded} />}
          </>}
        </Pressable>
      </ContextMenu>
      {focused && <View pointerEvents="none" style={{ ...face, borderWidth: geometry.focusRing, borderColor: colors.focusRing }} />}
      {!iconOnly && <View pointerEvents="box-none" style={{ ...tabBand, right: geometry.stripCloseInset, flexDirection: 'row', alignItems: 'center' }}>
        {/* A muted tab's icon says so; its unmute button waits for the pointer. */}
        {showSound && <SoundButton tab={tab} title={title} />}
        {(closeOn || close.mounted) && <Animated.View pointerEvents={closeOn ? 'auto' : 'none'}
          accessibilityElementsHidden={!closeOn} style={{ opacity: close.progress }}>
          <StripClose title={title} focusable={closeOn} onFocus={() => setCloseFocused(true)} onBlur={() => setCloseFocused(false)}
            onPress={() => { actions.closeHoverCard(); void actions.closeTab(tab.id); }} />
        </Animated.View>}
      </View>}
      {/* An icon-only tab (pinned, or crowded) shows its sound as a small badge you can press. */}
      {iconOnly && showSound && <View style={{ position: 'absolute', right: -space.hair,
        top: (geometry.strip - space.xs) / 2 - geometry.iconButton - rowTop }}>
        <SoundButton tab={tab} title={title} />
      </View>}
    </Animated.View>
  </Animated.View>;
  // Always in a scope, so a tab becoming active or not keeps its views.
  return <PaletteScope roles={roles}>{body}</PaletteScope>;
});

type StripSplitProps = {
  tabs: Tab[]; slot: Slot; activeId: string | null; pinned: boolean; floating: boolean; dragFill?: string;
  /** The side pulled out of the tabs, which fades until it lands. */
  liftedId: string | null;
  roles: Partial<Palette> | null;
  handlers(tabId: string): DragHandlers;
};

/**
 * A split view's tabs as one piece, as in Ardia: the split symbol, then each
 * side's icon and title with a hairline between them, on a soft pill of its
 * own so the pair reads as one. When either side is the active tab the
 * joined shape runs under both, and the focused side's title is the
 * stronger. Press a side to focus it; drag either to move the split; pull
 * one down onto the page to take it out of the split.
 */
const StripSplit = React.memo(function StripSplit({ tabs, slot, activeId, pinned, floating, dragFill, liftedId, roles, handlers }: StripSplitProps) {
  const { colors, reduceMotion, glass } = useTheme();
  const dragging = dragFill !== undefined;
  const { x, width } = useSlide(slot, reduceMotion, dragging);
  const active = tabs.some(t => t.id === activeId);
  const gap = pinned ? metrics.pinGap : metrics.gap;
  const sideWidth = (slot.width - gap * (tabs.length - 1)) / tabs.length;
  const body = <Animated.View
    style={{ position: 'absolute', top: rowTop, left: x, width, height: geometry.stripTabHeight, zIndex: dragging ? 2 : undefined }}>
    {dragging && <View pointerEvents="none" style={{ ...(pinned ? pinFace : tabFace), backgroundColor: dragFill }} />}
    {active && pinned && !dragging && <View pointerEvents="none" style={{ ...pinFace,
      backgroundColor: glass.on ? colors.fillTransparent : colors.tabActive }}>
      {glass.on && <GlassFill radius={pinFace.borderRadius} state="active" />}
    </View>}
    {active && floating && !pinned && !dragging && <Panel fill="tabActive" radius="tab" elevation="tab" border="tabActiveBorder" style={tabFace} />}
    {!active && !pinned && !dragging && <View pointerEvents="none" style={{ ...tabFace, backgroundColor: colors.splitChip }} />}
    <View style={{ flex: 1, flexDirection: 'row', gap }}>
      {tabs.map((tab, i) => <SplitSide key={tab.id} tab={tab} first={i === 0} focused={tab.id === activeId} inActive={active}
        width={sideWidth} pinned={pinned} gap={gap} lifted={tab.id === liftedId} {...handlers(tab.id)} />)}
    </View>
  </Animated.View>;
  return <PaletteScope roles={roles}>{body}</PaletteScope>;
});

function SplitSide({ tab, first, focused, inActive, width, pinned, gap, lifted, onDrag, onDrop }: DragHandlers & {
  tab: Tab; first: boolean; focused: boolean; inActive: boolean; width: number; pinned: boolean; gap: number; lifted: boolean;
}) {
  const actions = useActions();
  const { colors, reduceMotion } = useTheme();
  const { focused: keyFocus, handlers } = useInteraction();
  const [hovered, setHovered] = useState(false);
  const [closeFocused, setCloseFocused] = useState(false);
  const there = usePresence(!lifted, 'fade', reduceMotion);
  const pan = useTabPan({ onDrag, onDrop });
  const title = tabTitle(tab);
  const iconOnly = pinned || width < geometry.stripTabTitleMin;
  const closing = !pinned && !lifted && width >= geometry.stripTabCloseMin && (hovered || keyFocus || closeFocused);
  const trailing = geometry.stripCloseInset + (closing ? geometry.iconButton : 0);
  const iconRoom = geometry.favicon + geometry.stripLabelGap + (first ? geometry.iconSmall + geometry.stripLabelGap : 0);
  const titleRoom = width - geometry.stripLabelInset - iconRoom - trailing;
  return <Animated.View {...pan.panHandlers} onMouseEnter={() => setHovered(true)} onMouseLeave={() => setHovered(false)}
    style={{ flex: 1, opacity: there.progress }}>
    {(keyFocus || (!focused && hovered)) && <View pointerEvents="none" style={{ ...(pinned ? pinFace : tabFace),
      backgroundColor: colors[focused ? 'fillTransparent' : 'tabHoverInset'],
      borderWidth: keyFocus ? geometry.focusRing : 0, borderColor: colors.focusRing }} />}
    {!first && <View pointerEvents="none" style={{ position: 'absolute', left: -(gap + geometry.hairline) / 2, top: (geometry.strip - geometry.iconSmall) / 2,
      width: geometry.hairline, height: geometry.iconSmall, backgroundColor: colors.tabDivider }} />}
    <ContextMenu onOpen={() => void actions.tabMenu(tab.id)} style={{ flex: 1 }}>
      <Pressable accessibilityRole="button" accessibilityState={{ selected: focused }}
        accessibilityLabel={`Split view: ${title}${tab.loading ? ', loading' : ''}${tab.audible ? ', playing audio' : ''}`}
        focusable {...handlers}
        keyDownEvents={[{ key: 'Enter' }, { key: ' ' }]} onKeyDown={e => {
          if (e.nativeEvent.key === 'Enter' || e.nativeEvent.key === ' ') void actions.activateTab(tab.id);
        }}
        onPressIn={() => { if (!focused) void actions.activateTab(tab.id); }}
        style={{ flex: 1, flexDirection: 'row', alignItems: 'center', gap: geometry.stripLabelGap, justifyContent: iconOnly ? 'center' : 'flex-start',
          paddingLeft: iconOnly ? 0 : geometry.stripLabelInset, paddingRight: iconOnly ? 0 : trailing }}>
        {first && !iconOnly && <Icon name="rectangle.split.2x1" size="small" tone="iconSecondary" />}
        <View style={{ width: geometry.favicon, height: geometry.favicon, alignItems: 'center', justifyContent: 'center' }}>
          <Favicon tab={tab} busy={tab.loading && !focused} badges />
        </View>
        {!iconOnly && <StripTitle title={title} available={titleRoom} active={focused} secondary={inActive} sleeping={tab.discarded} />}
      </Pressable>
    </ContextMenu>
    {closing && <View pointerEvents="box-none" style={{ ...tabBand, right: geometry.stripCloseInset, justifyContent: 'center' }}>
      <StripClose title={title} focusable onFocus={() => setCloseFocused(true)} onBlur={() => setCloseFocused(false)}
        onPress={() => void actions.closeTab(tab.id)} />
    </View>}
  </Animated.View>;
}

/**
 * Tabs wider than the lane scroll sideways, as in Dia, fading out at
 * whichever edge has more beyond it. The active tab is brought into view
 * when it changes; a drag holds the lane still.
 */
function ScrolledLane({ layout, activeSlot, still, children }: React.PropsWithChildren<{
  layout: StripLayout; activeSlot: Slot | null; still: boolean;
}>) {
  const scroller = useRef<ScrollView>(null);
  const offset = useRef(0);
  const viewport = layout.lane + ear;
  const content = layout.end + ear * 2;
  const [edges, setEdges] = useState({ start: false, end: true });
  const seen = (x: number) => setEdges({ start: x > 1, end: x + viewport < content - 1 });
  // Brings the active tab into view; again once a new size has been laid out, as the scroll stops at the old one.
  const target = useLatest(activeSlot);
  const reveal = () => {
    const slot = target;
    if (!slot) return;
    const left = slot.x, right = slot.x + slot.width + ear * 2;
    const x = offset.current;
    const to = left < x ? left : right > x + viewport ? right - viewport : x;
    if (to !== x) scroller.current?.scrollTo({ x: to, animated: true });
  };
  useEffect(reveal, [activeSlot?.x, activeSlot?.width, viewport]);  // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { seen(offset.current); }, [content, viewport]);  // eslint-disable-line react-hooks/exhaustive-deps
  return <Fade start={edges.start} end={edges.end} titlebar
    style={{ position: 'absolute', left: -ear, top: 0, width: viewport, height: geometry.strip + geometry.hairline }}>
    <ScrollView ref={scroller} horizontal showsHorizontalScrollIndicator={false} scrollEnabled={!still} scrollEventThrottle={16}
      onScroll={e => { offset.current = e.nativeEvent.contentOffset.x; seen(offset.current); }} onContentSizeChange={reveal}
      contentContainerStyle={{ width: content, height: geometry.strip + geometry.hairline }}>
      {/* The scroll view sits over the strip's own drag region, so the lane's empty space carries one too. */}
      <DragRegion style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0 }} />
      <View pointerEvents="box-none" style={{ position: 'absolute', left: ear, top: 0, bottom: 0, width: layout.end }}>{children}</View>
    </ScrollView>
  </Fade>;
}

/** New Tab after the last tab; it glides with the tabs as they open and close, rather than jumping ahead of them. */
function PlusButton({ x, onPress }: { x: number; onPress(): void }) {
  const { reduceMotion } = useTheme();
  const slide = useSlide({ x, width: 0 }, reduceMotion);
  return <Animated.View style={{ ...rowBand, left: slide.x, justifyContent: 'center' }}>
    <IconButton label="New tab" icon="plus" onPress={onPress} />
  </Animated.View>;
}
