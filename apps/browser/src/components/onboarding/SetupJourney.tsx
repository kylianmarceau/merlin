import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { AccessibilityInfo, Animated, Image, ScrollView, StyleSheet, View, type NativeScrollEvent, type NativeSyntheticEvent } from 'react-native';
import { DragRegion, Fade, Glyph, JourneyPage, SnowJourney, Text, WelcomeFilm, curve, duration, font, geometry, setupGeometry, setupLayout as L,
  snowfieldArt as art, space, useTheme } from '../ui';
import { TextButton, useSetupInk } from './SetupParts';
import { chapters, screenOrder, screens, type Screen } from './setup';
import { Snowfield, wordmark } from './Snowfield';

const poster = require('./flight-poster.jpg');
// A destination for each question, including the short preset and Skip routes.
const stations = new Map(screenOrder.map((screen, index) => [screen, index + 1]));
export type JourneyEntry = { screen: Screen; title: string; detail: string };

type Props = {
  opening: boolean; take: number; onEnter(): void; onEdit(screen: Screen): void;
  entries: JourneyEntry[]; screen: Screen; title: string; detail: string;
  /** This question's place in its chapter, for the rail. */
  step: { index: number; count: number }; preview?: React.ReactNode;
  /** The answers; then the status line, the actions, and quiet links under them. */
  children: React.ReactNode; status?: React.ReactNode; actions: React.ReactNode; links?: React.ReactNode;
  compact: boolean; size: { width: number; height: number };
};

/** Nine short segments, one a chapter: done ones filled, the current one filled as far as its questions go. */
function ChapterRail({ chapter, step }: { chapter: number; step: Props['step'] }) {
  const ink = useSetupInk();
  return <View accessible accessibilityLabel={`Step ${chapter} of ${chapters.length}, ${chapters[chapter - 1]}`}
    style={{ flexDirection: 'row', alignItems: 'center', gap: L.railLabelGap }}>
    <View style={{ flexDirection: 'row', gap: L.railGap }}>
      {chapters.map((name, index) => {
        const filled = index + 1 < chapter ? 1 : index + 1 === chapter ? (step.index + 1) / Math.max(1, step.count) : 0;
        return <View key={name} style={{ width: L.railSegment, height: L.rail, borderRadius: L.rail / 2, overflow: 'hidden', backgroundColor: ink.progressTrack }}>
          <View style={{ width: `${filled * 100}%`, height: '100%', backgroundColor: ink.progressFill }} />
        </View>;
      })}
    </View>
    <Text variant="label" weight="semibold" style={{ color: ink.steps }}>{chapters[chapter - 1]}</Text>
  </View>;
}

export function SetupJourney({ opening, take, onEnter, onEdit, entries, screen, title, detail, step, preview, children, status, actions, links, compact, size }: Props) {
  const ink = useSetupInk();
  const { reduceMotion } = useTheme();
  const scroll = useRef<ScrollView>(null);
  const motion = useRef(new Animated.Value(0)).current;
  const [muted, setMuted] = useState(false);
  const [endedTake, setEndedTake] = useState(-1);
  const [atOpening, setAtOpening] = useState(opening);
  const [chapterInView, setChapterInView] = useState(!opening);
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
  const gutter = Math.max(L.gutterMin, Math.min(L.gutterMax, size.width * L.gutterShare));
  const columnGap = Math.max(L.gapMin, Math.min(L.gapMax, size.width * L.gapShare));
  const frame = Math.min(L.frame, size.width - gutter * 2);
  const stageWidth = Math.min(L.stageMax, frame - L.column - columnGap);
  const stageHeight = compact ? L.compactStage : Math.max(0, stageWidth / setupGeometry.mockAspect);
  // Hang the page from a fixed line, so a longer answer list never moves what's above it.
  const hang = Math.max(L.topMin, (size.height - Math.max(L.block, stageHeight + L.headerGap * 2)) / 2);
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
    setChapterInView(false);
    goTo(0);
  }, [take, goTo]);
  const onScroll = (event: NativeSyntheticEvent<NativeScrollEvent>) => {
    const y = event.nativeEvent.contentOffset.y;
    offset.current = y;
    setChapterInView(!opening || y > 0);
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
  const titleStyle = { fontSize: compact ? L.compactTitle : L.title, lineHeight: compact ? L.compactTitleLine : L.titleLine,
    letterSpacing: compact ? L.compactTracking : L.titleTracking, fontWeight: font.weight.semibold, color: ink.title } as const;
  const stage = preview && <View style={{ height: stageHeight, width: compact ? '100%' : stageWidth }}>{(!film || chapterInView) && preview}</View>;
  const activeBody = <View style={{ width: frame, alignSelf: 'center', flexDirection: 'row', alignItems: 'flex-start',
    justifyContent: compact ? 'center' : 'space-between', gap: columnGap }}>
    <View style={{ width: compact ? '100%' : L.column, maxWidth: compact ? L.compactColumn : undefined }}>
      <ChapterRail chapter={screens[screen]} step={step} />
      <Text accessibilityRole="header" style={{ ...titleStyle, marginTop: L.headerGap }}>{title}</Text>
      <Text style={{ marginTop: L.titleGap, fontSize: L.body, lineHeight: L.bodyLine, color: ink.subtitle }}>{detail}</Text>
      {compact && stage && <View style={{ marginTop: L.answersGap }}>{stage}</View>}
      <View style={{ marginTop: L.answersGap, gap: L.optionGap }}>{children}</View>
      {status && <View style={{ marginTop: L.optionGap * 2 }}>{status}</View>}
      <View style={{ marginTop: L.actionsGap, flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: space.sm }}>{actions}</View>
      {links && <View style={{ marginTop: L.optionGap * 2, flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', columnGap: L.linkGap }}>{links}</View>}
    </View>
    {!compact && stage && <View style={{ marginTop: font.line.label + L.headerGap }}>{stage}</View>}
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
          <WelcomeFilm key={take} accessible accessibilityRole="image" accessibilityLabel="Sand from a Martian canyon swirls into the Merlin falcon. Drag through the grains to stir them."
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
          paddingHorizontal: gutter, paddingTop: hang, paddingBottom: L.bottom,
          justifyContent: active ? 'flex-start' : 'center' }}>
          {active ? activeBody : departing ? <View pointerEvents="none" accessibilityElementsHidden>{leaving === entry.screen ? outgoing.current : lastContent.current}</View> :
            <View style={{ alignSelf: 'center', width: frame, alignItems: 'flex-start' }}>
              <View style={{ width: compact ? '100%' : L.column, gap: L.titleGap }}>
                <Text variant="label" weight="semibold" style={{ color: ink.steps }}>{chapters[screens[entry.screen] - 1]}</Text>
                <Text accessibilityRole="header" style={{ fontSize: L.summaryTitle, lineHeight: L.summaryLine, letterSpacing: L.compactTracking,
                  fontWeight: font.weight.semibold, color: ink.title }}>{entry.title}</Text>
                <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.sm }}>
                  {before && <Glyph name="checkmark" size={geometry.iconSmall} weight="bold" color={ink.success} />}
                  <Text style={{ flex: 1, fontSize: L.body, lineHeight: L.bodyLine, color: ink.subtitle }}>{entry.detail}</Text>
                </View>
                <TextButton label={before ? 'Change this answer' : 'Back to the current question'} icon={before ? 'pencil' : 'arrow.down'}
                  onPress={() => before ? onEdit(entry.screen) : goTo(frames.current.get(screen)?.y ?? 0)} />
              </View>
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
        <Text variant="body" style={{ color: art.cue }}>Scroll to set up</Text>
        <View style={{ width: geometry.hairline, height: font.line.title, backgroundColor: art.cueLine }} />
      </View>}
    </Animated.View>}
    <DragRegion style={{ position: 'absolute', top: 0, left: 0, right: 0, height: geometry.titlebar }} />
  </View>;
}
