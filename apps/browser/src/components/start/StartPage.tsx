import React, { useEffect, useRef, useState } from 'react';
import { Image, Animated, ScrollView, StyleSheet, TextInput, View } from 'react-native';
import { displayHost, isStartUrl } from '../../lib/format';
import type { Tab } from '../../state/types';
import { useShellPrefs } from '../../state/shellPrefs';
import { useActions, useBrowser, useSnapshot } from '../../state/window';
import { Button, Glass, Gradient, Icon, Panel, PopupRow, Text, font, geometry, opacity, radius, space, startBackdrop, startFalcon, AreaLight, useEscape, useInteraction, useSettle,
  useStartDrift, useTheme, Pressable } from '../ui';
import { Favicon } from '../favicon/Favicon';
import { suggestionDetail, suggestionIcons, useSearch } from '../omnibox/useSearch';

/**
 * The painted falcon, in the space colour, peeks over a frosted search card.
 * Behind it, two slow fields of the same colour and a fine grain. A terminal
 * prompt marks the Go button.
 */
export function StartPage({ tab }: { tab: Tab }) {
  const snapshot = useSnapshot();
  const actions = useActions();
  const { colors, reduceMotion, dark, accent, glass } = useTheme();
  const tones = startFalcon(dark ? 'dark' : 'light', accent, glass.workspaceColor);
  const ambient = useBrowser(s => s.windowKey && s.ambientMotion);
  const quiet = useShellPrefs(s => s.quietNewTab);
  const still = reduceMotion || quiet || !ambient;
  const settle = useSettle(still);
  const search = useSearch();
  const input = useRef<TextInput>(null);
  const [page, setPage] = useState({ width: 0, height: 0 });
  const pageHeight = page.height;
  const artworkHeight = geometry.startFalcon - geometry.startFalconTuck;
  // Anchor the search field to the viewport so it holds still as results appear.
  const artworkTop = Math.max(space.xl, Math.round(pageHeight * 0.36) - artworkHeight);
  const cardTop = artworkTop + artworkHeight;
  // Chromium asks for the address to be focused as a new tab opens; on the
  // start page that is this field.
  const focusRequest = useBrowser(s => s.addressFocus);
  useEffect(() => { input.current?.focus(); }, [focusRequest]);
  const others = snapshot.tabs.filter(t => t.id !== tab.id && !isStartUrl(t.url)).slice(0, 3);
  const ready = search.typing;
  const go = () => { search.submit(false); };
  const escape = useEscape(() => { if (actions.escapePopover()) return; search.reset(); input.current?.blur(); });
  return <View onLayout={e => setPage({ width: e.nativeEvent.layout.width, height: e.nativeEvent.layout.height })}
    style={{ flex: 1, overflow: 'hidden', backgroundColor: colors.startBackground }}>
    <AreaLight still={still} color={tones.areaLight} style={{ position: 'absolute', top: cardTop + geometry.newTabInput - geometry.areaLight / 2,
      left: 0, right: 0, height: geometry.areaLight }} />
    <StartBackdrop still={still} width={page.width} height={page.height} fields={tones.fields} />
    <ScrollView style={{ flex: 1 }} contentContainerStyle={{ flexGrow: 1, alignItems: 'center', paddingTop: artworkTop,
      paddingBottom: space.huge, paddingHorizontal: space.xl }}>
      <Animated.View style={{ width: geometry.palette, maxWidth: '100%', opacity: settle.opacity,
        transform: [{ scale: settle.scale }] }}>
        <StartFalcon tones={[tones.paint, tones.shade, tones.light]} />
        {/* The card blurs what is behind it, the falcon's tail included. Its edge
            is drawn over the blur, so the Surface draws only the shadow. */}
        <Panel fill="fillTransparent" radius="popover" border={null} elevation="popover">
          <Glass material={dark ? 'hud' : 'popover'} blending="within" tint="surfaceStartCard" radius="popover" style={StyleSheet.absoluteFillObject} />
          <View pointerEvents="none" style={[StyleSheet.absoluteFillObject,
            { borderRadius: radius.popover, borderWidth: geometry.hairline, borderColor: colors.surfaceBorder }]} />
          <View style={{ paddingTop: space.sm, paddingHorizontal: space.sm + space.hair, paddingBottom: space.sm + space.hair }}>
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.md, height: geometry.newTabInput, paddingHorizontal: space.sm }}>
              <Icon name="magnifyingglass" tone="iconSecondary" />
              {/* Give AppKit's scrolling field editor a viewport that stays inside the card. */}
              <View style={{ flex: 1, minWidth: 0, overflow: 'hidden' }}>
                <TextInput ref={input} autoFocus blurOnSubmit={false} enableFocusRing={false} accessibilityLabel="Search or enter an address"
                  placeholder="Search or enter an address" placeholderTextColor={colors.textSecondary} selectionColor={colors.textSelection} cursorColor={colors.textPrimary}
                  value={search.text} onChangeText={search.change} onSubmitEditing={go}
                  keyDownEvents={[{ key: 'ArrowDown' }, { key: 'ArrowUp' }, { key: 'Escape' }]}
                  onKeyDown={e => {
                    const key = e.nativeEvent.key;
                    if (key === 'ArrowDown') search.move(1);
                    else if (key === 'ArrowUp') search.move(-1);
                    else if (key === 'Escape') escape();
                  }}
                  onKeyPress={e => { if (e.nativeEvent.key === 'Escape') escape(); }}
                  style={{ color: colors.textPrimary, fontFamily: font.family, fontSize: font.size.input }} />
              </View>
            </View>
            {search.suggestions.length > 0 && <View style={{ gap: space.hair, paddingBottom: space.sm }}>
              {search.suggestions.map((item, index) => <PopupRow key={index} title={item.title || item.url}
                detail={suggestionDetail(item, displayHost(item.url))}
                leading={<Icon name={suggestionIcons[item.kind]} tone={search.selected === index ? 'paletteSelectedText' : 'iconSecondary'} size="small" />}
                selected={search.selected === index} disabled={search.stale} onPress={() => search.open(index, false)} />)}
            </View>}
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.xs + space.hair }}>
              <Button label="Jump to a tab or file" icon="plus" size="small" onPress={() => void actions.command('palette menu')} />
              <View style={{ flex: 1 }} />
              <GoButton ready={ready} onPress={go} />
            </View>
          </View>
        </Panel>
      </Animated.View>
      {snapshot.private
        ? <View style={{ marginTop: space.lg + space.sm }}>
          <Text variant="label" weight="regular" tone="textSecondary" align="center">
            Private window. Its history, cookies and site data go when you close the last private window.
            Downloads and bookmarks you save stay.
          </Text>
        </View>
        : !!others.length && <View style={{ flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', justifyContent: 'center',
          columnGap: space.xs, rowGap: space.xs, marginTop: space.lg + space.sm, maxWidth: geometry.palette }}>
          <Text variant="label" weight="regular" tone="textSecondary" style={{ marginRight: space.xs }}>Open in this window</Text>
          {others.map(t => <PageLink key={t.id} tab={t} onPress={() => void actions.activateTab(t.id)} />)}
        </View>}
    </ScrollView>
  </View>;
}

const falconMasks = [require('./start-falcon-paint.png'), require('./start-falcon-shade.png'), require('./start-falcon-light.png')];

/**
 * The painted falcon from three template masks (scripts/render_start_falcon.swift),
 * stacked and tinted: the whole bird, its darker strokes, its pale underside.
 */
function StartFalcon({ tones }: { tones: string[] }) {
  const size = { width: geometry.startFalconWidth, height: geometry.startFalcon };
  return <View accessible={false} pointerEvents="none" style={{ ...size, alignSelf: 'center', marginBottom: -geometry.startFalconTuck }}>
    {/* Keyed by colour: React Native on macOS keeps an image's first tint, and
        the space colour often arrives after the page first draws. */}
    {falconMasks.map((source, i) => <Image key={i + tones[i]} source={source} accessible={false} resizeMode="contain"
      style={{ ...size, position: 'absolute', top: 0, left: 0, tintColor: tones[i] }} />)}
  </View>;
}

/** Two soft fields of the space colour drifting slowly behind the card, under a fine grain. */
function StartBackdrop({ width, height, fields, still }: { still: boolean; width: number; height: number; fields: readonly string[] }) {
  const drift = [useStartDrift(still, 0), useStartDrift(still, 1)];
  if (!width || !height) return null;
  const { fields: startFields, growth, grainTile, grainOpacity } = startBackdrop;
  const columns = Math.ceil(width / grainTile), rows = Math.ceil(height / grainTile);
  return <View pointerEvents="none" style={StyleSheet.absoluteFillObject}>
    {startFields.map((f, i) => <Animated.View key={i} style={{ position: 'absolute', width: f.width, height: f.height,
      left: width * f.x + f.dx - f.width / 2, top: height * f.y + f.dy - f.height / 2,
      transform: [
        { translateX: drift[i].interpolate({ inputRange: [0, 1], outputRange: [0, f.driftX] }) },
        { translateY: drift[i].interpolate({ inputRange: [0, 1], outputRange: [0, f.driftY] }) },
        { scale: drift[i].interpolate({ inputRange: [0, 1], outputRange: [1, growth] }) },
      ] }}>
      <Gradient gradientKind="glow" gradientColors={[fields[i]]} style={{ flex: 1 }} />
    </Animated.View>)}
    <View style={[StyleSheet.absoluteFillObject, { opacity: grainOpacity }]}>
      {Array.from({ length: rows * columns }, (_, i) => <Image key={i} source={require('./start-grain.png')} accessible={false}
        style={{ position: 'absolute', width: grainTile, height: grainTile,
          left: (i % columns) * grainTile, top: Math.floor(i / columns) * grainTile }} />)}
    </View>
  </View>;
}

/** The round Go button: quiet until there is something to go to. */
export function GoButton({ ready, onPress }: { ready: boolean; onPress(): void }) {
  const { colors, dark } = useTheme();
  const lightPrompt = ready ? !dark : dark;
  return <Pressable accessibilityRole="button" accessibilityLabel="Go" accessibilityState={{ disabled: !ready }} disabled={!ready}
    onPress={onPress}
    style={({ pressed }) => ({ width: geometry.button + space.xs, height: geometry.button + space.xs, borderRadius: radius.pill,
      alignItems: 'center', justifyContent: 'center', backgroundColor: colors[ready ? 'buttonPrimary' : 'fillControl'],
      opacity: pressed ? opacity.pressed : 1 })}>
    <Image source={lightPrompt ? require('./merlin-prompt-light.png') : require('./merlin-prompt.png')} accessible={false} resizeMode="contain"
      style={{ width: geometry.startPrompt, height: geometry.startPrompt, opacity: ready ? 1 : opacity.dim }} />
  </Pressable>;
}

/**
 * One of the window's other pages: its icon and title on a soft pill of its
 * own, so neighbours never run together; a long title shrinks to fit the
 * pill and ends in an ellipsis.
 */
function PageLink({ tab, onPress }: { tab: Tab; onPress(): void }) {
  const { colors } = useTheme();
  const { hovered, handlers } = useInteraction();
  return <Pressable accessibilityRole="button" accessibilityLabel={tab.title || tab.url} onPress={onPress} {...handlers}
    style={({ pressed }) => ({ flexDirection: 'row', alignItems: 'center', gap: space.xs + space.hair, maxWidth: geometry.pageLinkMax,
      height: geometry.control, paddingHorizontal: space.sm + space.hair, borderRadius: radius.pill,
      backgroundColor: colors[pressed ? 'fillPressed' : hovered ? 'fillHover' : 'fillTransparent'] })}>
    <Favicon tab={tab} />
    <Text variant="label" weight="regular" tone={hovered ? 'textPrimary' : 'tabText'} lines={1} style={{ flexShrink: 1 }}>
      {tab.title || tab.url}</Text>
  </Pressable>;
}
