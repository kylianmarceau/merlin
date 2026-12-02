import React from 'react';
import { Animated, Image, View, type ImageSourcePropType } from 'react-native';
import { Icon, Pressable, Text, pressScale, setupGeometry, setupLayout as L, space, useInteraction, usePressScale, useTheme } from '../ui';
import { CheckRing, ChoiceCard, useSetupInk } from './SetupParts';

// Local product marks keep the catalog available offline and avoid requests to third parties during setup.
const marks: Record<string, ImageSourcePropType> = {
  arc: require('./marks/arc.png'),
  bing: require('./marks/bing.png'),
  brave: require('./marks/brave.png'),
  calendar: require('./marks/calendar.png'),
  chrome: require('./marks/chrome.png'),
  dia: require('./marks/dia.png'),
  docs: require('./marks/docs.png'),
  drive: require('./marks/drive.png'),
  duckduckgo: require('./marks/duckduckgo.png'),
  ecosia: require('./marks/ecosia.png'),
  edge: require('./marks/edge.png'),
  figma: require('./marks/figma.png'),
  firefox: require('./marks/firefox.png'),
  github: require('./marks/github.png'),
  gmail: require('./marks/gmail.png'),
  google: require('./marks/google.png'),
  helium: require('./marks/helium.png'),
  kagi: require('./marks/kagi.png'),
  linear: require('./marks/linear.png'),
  notion: require('./marks/notion.png'),
  outlook: require('./marks/outlook.png'),
  safari: require('./marks/safari.png'),
  slack: require('./marks/slack.png'),
  spotify: require('./marks/spotify.png'),
  startpage: require('./marks/startpage.png'),
  youtube: require('./marks/youtube.png'),
  zen: require('./marks/zen.png'),
};

export function Mark({ id, size = setupGeometry.catalogIcon }: { id: string; size?: number }) {
  if (!marks[id]) return <View style={{ width: size, height: size, alignItems: 'center', justifyContent: 'center' }}>
    <Icon name="sparkles" tone="iconSecondary" />
  </View>;
  return <Image accessible={false} source={marks[id]} resizeMode="contain" style={{ width: size, height: size, borderRadius: id === 'github' ? size / 2 : size / 5 }} />;
}

export function CatalogTile({ id, label, selected, onPress, multiple = false }: {
  id: string; label: string; selected: boolean; onPress(): void; multiple?: boolean;
}) {
  const { reduceMotion } = useTheme();
  const ink = useSetupInk();
  const { hovered, focused, handlers } = useInteraction();
  const [down, setDown] = React.useState(false);
  const scale = usePressScale(down, pressScale.tile, reduceMotion);
  return <Pressable accessibilityRole={multiple ? 'checkbox' : 'radio'} accessibilityLabel={label}
    accessibilityState={multiple ? { checked: selected } : { selected }} onPress={onPress} {...handlers}
    onPressIn={() => setDown(true)} onPressOut={() => setDown(false)} style={{ flex: 1 }}>
    <Animated.View style={{ transform: [{ scale }] }}>
      <ChoiceCard selected={selected} hovered={hovered} focused={focused}
        style={{ minHeight: L.tile, flexDirection: 'row', paddingLeft: space.md, paddingRight: space.sm + space.hair, alignItems: 'center', gap: space.sm + space.hair }}>
        <Mark id={id} size={L.tileIcon} />
        <Text flex={1} variant="calloutStrong" lines={1} style={{ color: ink.title }}>{label}</Text>
        {selected && <CheckRing on small />}
      </ChoiceCard>
    </Animated.View>
  </Pressable>;
}

/** Tiles two to a row with even gaps; an odd last tile keeps its column's width. */
export function TileGrid({ children, label }: { children: React.ReactNode[]; label?: string }) {
  const rows: React.ReactNode[][] = [];
  children.forEach((child, index) => { if (index % 2 === 0) rows.push([child]); else rows[rows.length - 1].push(child); });
  return <View accessibilityRole="radiogroup" accessibilityLabel={label} style={{ gap: L.optionGap }}>
    {rows.map((row, index) => <View key={index} style={{ flexDirection: 'row', gap: L.optionGap }}>
      {row}{row.length === 1 && <View style={{ flex: 1 }} />}
    </View>)}
  </View>;
}
