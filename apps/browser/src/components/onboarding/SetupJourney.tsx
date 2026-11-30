import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { AccessibilityInfo, Animated, Image, ScrollView, StyleSheet, View, type NativeScrollEvent, type NativeSyntheticEvent } from 'react-native';
import { DragRegion, Fade, JourneyPage, SnowJourney, Text, WelcomeFilm, curve, duration, font, geometry, setupGeometry, snowfieldArt as art, space, useTheme } from '../ui';
import { SecondaryButton, useSetupInk } from './SetupParts';
import { screenOrder, screens, type Screen } from './setup';
import { Snowfield, wordmark } from './Snowfield';

const poster = require('./flight-poster.jpg');
const chapters = ['Browser presets', 'Navigation', 'Tab behavior', 'Appearance', 'Search & privacy', 'Pinned sites', 'macOS', 'Command line', 'Your workspace'];
// A destination for each question, including the short preset and Skip routes.
const stations = new Map(screenOrder.map((screen, index) => [screen, index + 1]));
export type JourneyEntry = { screen: Screen; title: string; detail: string };

type Props = {
  opening: boolean; take: number; onEnter(): void; onEdit(screen: Screen): void;
  entries: JourneyEntry[]; screen: Screen; title: string; detail: string; question: string; preview?: React.ReactNode;
  children: React.ReactNode; compact: boolean; size: { width: number; height: number };
};

export function SetupJourney({ opening, take, onEnter, onEdit, entries, screen, title, detail, question, preview, children, compact, size }: Props) {
  const ink = useSetupInk();
  const { reduceMotion } = useTheme();
  const scroll = useRef<ScrollView>(null);
  const motion = useRef(new Animated.Value(0)).current;
  const [muted, setMuted] = useState(false);
  const [endedTake, setEndedTake] = useState(-1);
  const [atOpening, setAtOpening] = useState(opening);
  const frames = useRef(new Map<Screen, { y: number; height: number }>());
  const [layoutVersion, setLayoutVersion] = useState(0);
  const offset = useRef(0);
  const tween = useRef(0);
  const pending = useRef<{ id: Screen; distance: number } | undefined>(undefined);
  const [leaving, setLeaving] = useState<Screen>();
  const previous = useRef(screen);
  const previousTake = useRef(take);
  const lastContent = useRef<React.ReactNode>(null);
  const outgoing = useRef<React.ReactNode>(null);
  const openingHeight = Math.max(1, size.height);
  const headerPad = compact ? 26 : Math.max(46, Math.min(100, size.width * .065));
  const chapterHeight = Math.max(1, size.height);
  const stopScroll = useCallback(() => { cancelAnimationFrame(tween.current); tween.current = 0; }, []);
  useEffect(() => stopScroll, [stopScroll]);

  const goTo = useCallback((to: number, distance = 1) => {
    stopScroll();
    const from = offset.current;
    if (reduceMotion || Math.abs(from - to) < 2) {
      scroll.current?.scrollTo({ y: to, animated: false });
      setLeaving(undefined);
      return;
    }
    const start = performance.now();
    const travelTime = duration.chapterScroll + Math.min(240, 80 * Math.log2(Math.max(1, distance)));
    // Animate only explicit navigation. Wheel and momentum events keep their native timing.
    function step(now: number) {
      const t = Math.min(1, (now - start) / travelTime);
      const u = curve.chapter(t);
      scroll.current?.scrollTo({ y: from + (to - from) * u, animated: false });
      if (t < 1) tween.current = requestAnimationFrame(step);
      else { tween.current = 0; setLeaving(undefined); }
    }
    tween.current = requestAnimationFrame(step);
  }, [reduceMotion, stopScroll]);
  function arrive() {
    const arrival = pending.current;
    const id = arrival?.id;
    const frame = id && frames.current.get(id);
    if (!id || !frame) return;
    pending.current = undefined;
    goTo(frame.y, arrival.distance);
    AccessibilityInfo.announceForAccessibility(entries.find(e => e.screen === id)?.title ?? title);
  }
  useLayoutEffect(() => {
    if (screen !== previous.current) {
      outgoing.current = lastContent.current;
      setLeaving(previous.current);
      pending.current = { id: screen, distance: Math.abs(stations.get(screen)! - stations.get(previous.current)!) };
      previous.current = screen;
      // A newly inserted section first needs its native layout.
      const tick = requestAnimationFrame(arrive);
      return () => cancelAnimationFrame(tick);
    }
  }, [screen]);
  useLayoutEffect(() => {
    if (previousTake.current === take) return;
    previousTake.current = take;
    setAtOpening(true);
    goTo(0);
  }, [take, goTo]);
  const onScroll = (event: NativeSyntheticEvent<NativeScrollEvent>) => {
    const y = event.nativeEvent.contentOffset.y;
    offset.current = y;
    const inFilm = opening && y < openingHeight * .97;
    setAtOpening(inFilm);
    if (opening && !inFilm) onEnter();
  };
  const filmAlpha = motion.interpolate({ inputRange: [0, openingHeight * .13, openingHeight * .96], outputRange: [1, 1, 0], extrapolate: 'clamp' });
  const linger = motion.interpolate({ inputRange: [0, openingHeight], outputRange: [0, openingHeight], extrapolate: 'clamp' });
  const film = opening && !reduceMotion;
  const activeIndex = entries.findIndex(entry => entry.screen === screen);
  // Keep the departing chapter under the viewport until reverse scrolling has landed.
  const displayed = leaving || previous.current !== screen ? entries : entries.slice(0, activeIndex + 1);
  const stops = useMemo(() => {
    const anchors = film ? [{ y: 0, station: 0 }] : [];
    return anchors.concat(entries.slice(0, displayed.length).map(({ screen: id }, index) => ({
      y: frames.current.get(id)?.y ?? (index + Number(film)) * chapterHeight,
      station: stations.get(id)!,
    })));
  }, [film, entries, displayed.length, chapterHeight, layoutVersion]);
  const activeBody = <View style={{ width: '100%', maxWidth: art.measure, alignSelf: 'center', gap: compact ? 22 : 36 }}>
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.lg }}>
      <Text variant="mono" style={{ color: ink.steps, fontSize: font.size.caption, letterSpacing: art.folioTracking }}>{String(screens[screen]).padStart(2, '0')} / 09</Text>
      <View style={{ height: geometry.hairline, width: art.rule, backgroundColor: ink.progressFill }} />
      <Text variant="section" style={{ color: ink.steps, letterSpacing: art.folioTracking }}>{chapters[screens[screen] - 1]}</Text>
      <View style={{ flex: 1 }} />
      {!!question && <Text variant="mono" style={{ color: ink.steps, fontSize: font.size.caption }}>{question}</Text>}
    </View>
    <View style={{ flexDirection: compact ? 'column' : 'row', alignItems: compact ? 'stretch' : 'flex-start', gap: compact ? 20 : Math.min(85, size.width * .065) }}>
      <View style={{ ...(compact ? {} : { flex: 0.94 }), gap: space.lg }}>
        <Text accessibilityRole="header" style={{ fontSize: compact ? art.compactTitle : Math.min(art.title, size.width * .047), lineHeight: compact ? art.compactLine : Math.min(art.titleLine, size.width * .052),
          fontWeight: font.weight.light, letterSpacing: compact ? art.compactTracking : art.titleTracking, color: ink.title }}>{title}</Text>
        <Text style={{ maxWidth: art.copyWidth, fontSize: font.size.title, lineHeight: art.bodyLine, color: ink.subtitle }}>{detail}</Text>
        {preview && <View style={{ height: compact ? 150 : Math.min(242, size.height * .30), marginTop: compact ? 0 : 14 }}>{preview}</View>}
      </View>
      <View style={{ ...(compact ? {} : { flex: 1 }), gap: space.md }}>{children}</View>
    </View>
  </View>;
  useLayoutEffect(() => { lastContent.current = activeBody; });
  return <View style={{ flex: 1 }}>
    <Snowfield />
    <SnowJourney style={{ flex: 1 }} stops={stops} still={reduceMotion}>
    <Fade titlebar end={false} style={{ flex: 1 }}>
    <Animated.ScrollView ref={scroll} automaticallyAdjustContentInsets={false} keyboardShouldPersistTaps="handled" removeClippedSubviews={false}
      showsVerticalScrollIndicator={false} scrollEventThrottle={16} onScrollBeginDrag={() => { stopScroll(); setLeaving(undefined); }}
      onContentSizeChange={arrive}
      onScroll={Animated.event([{ nativeEvent: { contentOffset: { y: motion } } }], { useNativeDriver: true, listener: onScroll })}>
      {film && <View style={{ height: openingHeight }}>
        <Animated.View style={[StyleSheet.absoluteFill, { opacity: filmAlpha, transform: [{ translateY: linger }] }]}>
          <Image accessible={false} source={poster} resizeMode="cover" style={{ width: '100%', height: '100%' }} />
          <WelcomeFilm key={take} accessible accessibilityRole="image" accessibilityLabel="Snow swirls into the Merlin falcon. Drag through the grains to stir them."
            accessibilityHint="Scroll down for setup, press Escape to continue, or M to toggle sound."
            style={StyleSheet.absoluteFill} inView={atOpening} soundEnabled={atOpening && !muted}
            onFinished={() => { setEndedTake(take); onEnter(); }} onToggleMute={() => setMuted(m => !m)} onContinue={() => goTo(openingHeight)} />
        </Animated.View>
      </View>}
      {displayed.map((entry, index) => {
        const active = entry.screen === screen;
        const departing = !active && (leaving === entry.screen || previous.current === entry.screen);
        const before = index < activeIndex;
        const measured = frames.current.get(entry.screen);
        const top = measured?.y ?? (index + Number(film)) * chapterHeight;
        const bottom = top + Math.max(0, (measured?.height ?? chapterHeight) - chapterHeight);
        // The native compositor takes over during travel. These transforms also
        // carry the page on devices where a Metal drawable is unavailable.
        const range = [top - chapterHeight * .68, top, Math.max(top + 1, bottom), bottom + chapterHeight * .58];
        const panel = reduceMotion ? undefined : {
          opacity: motion.interpolate({ inputRange: range, outputRange: [0, 1, 1, 0], extrapolate: 'clamp' }),
          transform: [{ translateY: motion.interpolate({ inputRange: range,
            outputRange: [-chapterHeight * .43, 0, 0, chapterHeight * .34], extrapolate: 'clamp' }) }],
        };
        return <Animated.View key={entry.screen} style={panel} onLayout={({ nativeEvent: { layout } }) => {
          const known = frames.current.get(entry.screen);
          if (known?.y !== layout.y || known.height !== layout.height) setLayoutVersion(version => version + 1);
          frames.current.set(entry.screen, { y: layout.y, height: layout.height });
          if (pending.current?.id === entry.screen) arrive();
        }}>
          <JourneyPage station={stations.get(entry.screen)!} style={{ minHeight: active ? chapterHeight : Math.max(chapterHeight, frames.current.get(entry.screen)?.height ?? 0),
          paddingHorizontal: headerPad, paddingTop: Math.min(100, Math.max(56, size.height * .105)), paddingBottom: art.sectionInset,
          justifyContent: 'center' }}>
          {active ? activeBody : departing ? <View pointerEvents="none" accessibilityElementsHidden>{leaving === entry.screen ? outgoing.current : lastContent.current}</View> :
            <View style={{ alignSelf: 'center', width: '100%', maxWidth: art.measure, alignItems: 'flex-start', gap: space.lg }}>
              <Text variant="mono" style={{ color: ink.steps }}>{String(screens[entry.screen]).padStart(2, '0')} / 09    {chapters[screens[entry.screen] - 1]}</Text>
              <Text accessibilityRole="header" style={{ fontSize: compact ? 32 : 43, lineHeight: compact ? 39 : 52, letterSpacing: art.compactTracking, color: ink.title }}>{entry.title}</Text>
              <Text style={{ color: ink.subtitle, fontSize: font.size.title, lineHeight: art.bodyLine }}>{entry.detail}</Text>
              <SecondaryButton label={before ? 'Revisit this question' : 'Return to current question'} onPress={() => before ? onEdit(entry.screen) : goTo(frames.current.get(screen)?.y ?? 0)} />
            </View>}
          </JourneyPage>
        </Animated.View>;
      })}
    </Animated.ScrollView>
    </Fade>
    </SnowJourney>
    {film && atOpening && <Animated.View pointerEvents="none" style={[StyleSheet.absoluteFill, { opacity: filmAlpha }]}>
      <View pointerEvents="none" style={{ position: 'absolute', top: geometry.titlebar, left: geometry.titlebar }}>
        <Image accessible={false} source={wordmark} resizeMode="contain" style={{ width: setupGeometry.filmWordmarkWidth, height: setupGeometry.filmWordmarkHeight, tintColor: art.wordmark }} />
      </View>
      {endedTake === take && <View pointerEvents="none" style={{ position: 'absolute', bottom: space.xl, alignSelf: 'center', alignItems: 'center', gap: space.sm }}>
        <Text variant="mono" style={{ color: art.cue, fontSize: font.size.caption, letterSpacing: art.folioTracking }}>Scroll to set up</Text>
        <View style={{ width: geometry.hairline, height: font.line.title, backgroundColor: art.cueLine }} />
      </View>}
    </Animated.View>}
    <DragRegion style={{ position: 'absolute', top: 0, left: 0, right: 0, height: geometry.titlebar }} />
  </View>;
}
