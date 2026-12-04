import React from 'react';
import { useColorScheme, View } from 'react-native';
import { GlassScope, PaletteScope, Plate, Text, TypefaceScope, font, palette, radius, setupGeometry as g, setupLayout as L, space, trafficLightColors } from '../ui';
import { MockWindow, demos, type Demo, type Shape } from './previews/MockWindow';
import type { SetupValues } from './SetupPages';
import { useSetupInk } from './SetupParts';
import { browserPreset, browsers, type Screen } from './setup';

const centered = { alignItems: 'center', justifyContent: 'center' } as const;
const row = { flexDirection: 'row', alignItems: 'center' } as const;

function demoFor(screen: Screen, v: SetupValues): Demo {
  const s = v.shell;
  switch (screen) {
    case 'source': case 'layout': case 'address': case 'habits': case 'finish': return demos.tabs;
    case 'command': return s.commandBarPlacement === 'centred' ? demos.cmdlCentred : demos.cmdlField;
    case 'newTab': return s.newTabPopup ? demos.newTabBar : demos.newTabPage;
    case 'position': return s.newTabPosition === 'top' ? demos.newTabTop : s.newTabPosition === 'adjacent' ? demos.newTabNext : demos.newTabEnd;
    case 'tidy': return s.tabTidyHours === 'off' ? demos.tidyKeep : demos.tidyAuto;
    case 'startup': return v.startup === 'start' ? demos.quitFresh : demos.quitRestore;
    case 'sharing': return s.sharedTabs ? demos.windowsShared : demos.windowsSeparate;
    case 'appearance': return v.appearance.mode === 'light' ? demos.appearanceLight : v.appearance.mode === 'dark' ? demos.appearanceDark : demos.appearanceSystem;
    case 'material': return s.interfaceStyle === 'glass' && v.glassAvailable ? demos.glass : demos.classic;
    case 'siteColor': return ['workspace', 'white'].includes(s.toolbarColor) ? demos.siteOff : demos.siteOn;
    case 'links': return s.externalLinks === 'compact' ? demos.linksSmall : demos.linksTab;
    case 'search': return demos.newTabPage;
    case 'favorites': return demos.favourites;
    default: return demos.still;
  }
}

/** The window as setup has it so far; on the first question, as the chosen browser's settings would make it. */
function shapeFor(screen: Screen, v: SetupValues, dark: boolean): Shape {
  const preset = screen === 'source' && browsers.some(b => b.id === v.progress.source)
    ? browserPreset(v.progress.source as Parameters<typeof browserPreset>[0]) : undefined;
  const side = preset ? preset.layout === 'side' : v.sidebar;
  const address = preset?.shell.addressBar ?? v.shell.addressBar;
  const toolbar = preset?.shell.toolbarColor ?? v.shell.toolbarColor;
  return {
    top: !side, addressInSidebar: side && address === 'sidebar', dark,
    siteColor: !['workspace', 'white'].includes(toolbar), frame: v.shell.borderlessMode ? 0 : v.shell.pageFrame,
    accent: v.appearance.accent, theme: v.shell.workspaceTheme ?? null,
  };
}

/** One window that stays through setup, sized to the stage. */
function MockStage({ v, screen, dark }: { v: SetupValues; screen: Screen; dark: boolean }) {
  const [box, setBox] = React.useState<{ width: number; height: number } | null>(null);
  const width = box ? Math.max(0, Math.min(g.mockMaxWidth, box.width, box.height * g.mockAspect)) : 0;
  return <View style={{ flex: 1, alignSelf: 'stretch', ...centered }} onLayout={e => setBox(e.nativeEvent.layout)}>
    {width > 0 && <MockWindow width={width} height={width / g.mockAspect} shape={shapeFor(screen, v, dark)} demo={demoFor(screen, v)} favorites={v.favorites} />}
  </View>;
}

/** The CLI, in a terminal window of its own. */
function Terminal({ installed }: { installed: boolean }) {
  const ink = useSetupInk();
  const line = (prompt: boolean, text: string, dim = false) => <Text key={text} variant="mono"
    style={{ color: prompt ? ink.terminalText : dim ? ink.terminalDim : ink.terminalText }}>
    {prompt ? <Text variant="mono" style={{ color: ink.terminalPrompt }}>{'~ % '}</Text> : null}{text}</Text>;
  return <View style={{ width: `${L.terminal * 100}%`, borderRadius: radius.window, overflow: 'hidden' }}>
    <Plate fill={ink.terminal} radius={radius.window} edge={ink.terminalBorder}
      shadow={{ color: ink.lift, opacity: 0.28, radius: space.xxl, offsetY: space.md }}
      style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0 }} />
    <View style={[row, { gap: space.sm, paddingHorizontal: space.md, height: space.xxl }]}>
      {trafficLightColors.map(color => <View key={color} style={{ width: g.stepDot * 2, height: g.stepDot * 2, borderRadius: radius.pill, backgroundColor: color }} />)}
      <Text flex={1} align="center" variant="caption" style={{ color: ink.terminalDim, marginRight: space.huge }}>zsh</Text>
    </View>
    <View style={{ paddingHorizontal: space.lg, paddingBottom: space.lg, paddingTop: space.xs, gap: space.xs }}>
      {line(true, 'merlin open github.com')}
      {line(true, 'merlin tabs')}
      {line(false, '1  Field notes — fieldnotes.blog', true)}
      {line(false, '2  Trail map — maps.example', true)}
      {line(true, installed ? 'which merlin' : 'merlin --help')}
      {line(false, installed ? '~/.local/bin/merlin' : 'Install the CLI to use these commands.', true)}
      <Text variant="mono" style={{ color: ink.terminalText, fontSize: font.size.label }}>{'~ % ▍'}</Text>
    </View>
  </View>;
}

export function SetupPreview({ values: v, screen }: { values: SetupValues; screen: Screen; compact?: boolean }) {
  const system = useColorScheme();
  const mode = v.appearance.mode === 'system' ? system === 'dark' ? 'dark' : 'light' : v.appearance.mode;
  const shape = shapeFor(screen, v, mode === 'dark');
  const summary = screen === 'cli' ? 'Preview of the Merlin command line'
    : `Preview of your Merlin setup, ${shape.top ? 'tabs on top' : 'tabs in the sidebar'}, ${shape.addressInSidebar ? 'address in the sidebar' : 'address in the toolbar'}, ${mode} appearance`;
  const translucent = v.shell.interfaceStyle === 'glass';
  const look = { on: v.glassAvailable && translucent, translucent, tint: v.shell.glassTintWithTheme ? v.shell.glassTintAmount : 0,
    transparency: v.shell.glassTransparency, workspaceColor: v.shell.workspaceTheme?.stops[0] };
  return <TypefaceScope value={null}><PaletteScope roles={palette(mode, v.appearance.accent)}><GlassScope look={look}>
    <View pointerEvents="none" accessible accessibilityLabel={summary} accessibilityElementsHidden style={{ flex: 1, ...centered }}>
      {screen === 'cli' ? <Terminal installed={v.installed} /> : <MockStage v={v} screen={screen} dark={mode === 'dark'} />}
    </View>
  </GlassScope></PaletteScope></TypefaceScope>;
}
