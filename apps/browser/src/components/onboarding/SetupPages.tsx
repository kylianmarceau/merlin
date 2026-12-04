import React, { useCallback, useEffect, useState } from 'react';
import { Image, TextInput, View } from 'react-native';
import {
  openImportAccess, openSetupImportTool, setupImportProfiles, type SetupImportProfile, type SetupImportResult,
} from '../../state/setupHost';
import { importBrowserData, type BookmarkPlace } from '../../state/browserImport';
import type { Appearance } from '../../state/types';
import { useActions, useSnapshot } from '../../state/window';
import { errorText } from '../../lib/result';
import { CatalogTile, TileGrid } from './SetupMarks';
import { CheckCard, ChoiceCard, GroupLabel, Notice, OptionCard, QuietButton, SecondaryButton, SegmentRow, TextButton, useSetupInk } from './SetupParts';
import type { ShellPrefs } from '../../state/shellPrefs';
import { useAppIcons } from '../../state/system';
import { KeyCap, PictureChoice, Slider, Text, type SymbolName, font, geometry, radius, setupLayout as L, setupTypeface, space, useTheme } from '../ui';
import { ThemeEditor } from '../settings/ThemeEditor';
import { browsers, favorites, searchEngines, type BrowserId, type Progress, type Screen, type Source, type SetupPreferences } from './setup';
import type { readSetupCode } from './setup';

export const headings: Record<Screen, [string, string]> = {
  source: ['Which browser feels like home?', 'Merlin starts from its settings. You can change any of them later.'],
  import: ['Bring your things along', 'Merlin copies them from this Mac. Nothing is uploaded, and the other browser stays as it is.'],
  layout: ['Where do your tabs belong?', 'See how each layout feels in your window.'],
  address: ['Place the address bar', 'Choose where navigation sits when tabs are in the sidebar.'],
  command: ['Place the command bar', 'Choose where Merlin searches when you press ⌘L.'],
  newTab: ['Open a new tab', 'Choose what you see when you press ⌘T.'],
  position: ['Place new tabs', 'Choose where a new tab lands in your tab list.'],
  tidy: ['Manage inactive tabs', 'Keep them open or move them to Recently Closed after a set time.'],
  startup: ['Pick up where you left off', 'Choose what Merlin opens when you return.'],
  sharing: ['Share tabs between windows', 'Choose whether normal windows show the same tab list.'],
  habits: ['Customize tab shortcuts', 'Make your favorite sites and link actions easier to reach.'],
  color: ['Choose a workspace colour', 'Pick a colour or blend up to three colours for your window.'],
  appearance: ['Set your appearance', 'Follow macOS or choose a light or dark window.'],
  material: ['Choose a window material', 'Set how buttons, fields, and panels look.'],
  frame: ['Frame the page', 'Adjust the space between the page and the window.'],
  siteColor: ['Choose a toolbar colour', 'Keep your workspace colour or let each site tint the toolbar.'],
  details: ['Set the finishing details', 'Choose an app icon, toolbar behavior, and bookmarks bar.'],
  search: ['Choose a search engine', 'Merlin uses it when you enter search terms.'],
  privacy: ['Set your privacy controls', 'Choose what Merlin blocks and which updates it checks for.'],
  favorites: ['Pin your favorite sites', 'Keep the sites you visit most within reach when you open Merlin.'],
  system: ['Make Merlin at home', 'Choose how Merlin fits into macOS. Continue applies the selected changes.'],
  links: ['Open links from other apps', 'Choose where links from Mail, Messages, and other apps appear.'],
  cli: ['Use Merlin from Terminal', 'Install the Merlin CLI to open pages, list tabs, and work with workspaces from your Mac.'],
  finish: ['Your workspace is ready', 'Start browsing or try Merlin’s keyboard shortcuts in the field guide.'],
};

export type SetupValues = {
  progress: Progress;
  shell: ShellPrefs;
  appearance: Appearance;
  layout: 'top' | 'side';
  startup: 'last' | 'start';
  search?: string;
  managedSearch: boolean;
  blocking: { enabled: boolean; automatic: boolean };
  blockingAvailable: boolean;
  glassAvailable: boolean;
  favorites: string[];
  icon?: string;
  system: { default: boolean; dock: boolean; login: boolean; trial: boolean;
    alreadyDefault: boolean; alreadyDocked: boolean; alreadyLogin: boolean };
  hostOptions: boolean;
  code: string;
  codeEntry: boolean;
  codeReview: ReturnType<typeof readSetupCode>;
  sidebar: boolean;
  installed: boolean;
  wantsCli: boolean;
  /** Browsers installed on this Mac, or whose data is still here. */
  foundBrowsers: BrowserId[];
  /** Ask every question even with a browser's settings as the start. */
  customize: boolean;
};

type SetupKey = keyof SetupPreferences | 'workspaceTheme' | 'updateChecks';
type PageActions = {
  option<K extends SetupKey>(key: K, value: ShellPrefs[K]): void;
  appearance(patch: Partial<Appearance>): void;
  layout(value: SetupValues['layout']): void;
  startup(value: SetupValues['startup']): void;
  search(value: string): void;
  blocking(value: Partial<SetupValues['blocking']>): void;
  icon(value: string): void;
  system(value: Partial<SetupValues['system']>): void;
  favorite(id: string): void;
  source(value: Source): void;
  customize(value: boolean): void;
  code(value: string): void;
  copyCode(): void;
  selectCli(value: boolean): void;
};

type Choice<T> = readonly [T, string, string?];

function Rows<T extends string | number | boolean>({ label, value, choices, onChange }: {
  label: string; value: T; choices: readonly Choice<T>[]; onChange(value: T): void;
}) {
  return <View accessibilityRole="radiogroup" accessibilityLabel={label} style={{ gap: L.optionGap }}>
    {choices.map(([id, title, detail]) => <OptionCard key={String(id)} title={title} detail={detail}
      selected={value === id} onPress={() => onChange(id)} />)}
  </View>;
}

function Switch({ label, detail, icon, value, onChange, disabled }: {
  label: string; detail?: string; icon?: SymbolName; value: boolean; onChange(value: boolean): void; disabled?: boolean;
}) {
  return <CheckCard title={label} detail={detail} icon={icon} value={value} onChange={onChange} disabled={disabled} />;
}

function Shortcut({ keys, children }: { keys: string; children: string }) {
  const ink = useSetupInk();
  return <View style={{ flexDirection: 'row', alignItems: 'center', gap: space.md, minHeight: geometry.controlLarge }}>
    <View style={{ width: geometry.rowTall }}><KeyCap>{keys}</KeyCap></View>
    <Text flex={1} variant="callout" style={{ color: ink.subtitle }}>{children}</Text>
  </View>;
}

export function SetupSlider({ title, value, unit, onChange }: {
  title: string; value: number; unit: string; onChange(value: number): void;
}) {
  const ink = useSetupInk();
  return <ChoiceCard style={{ flexDirection: 'row', alignItems: 'center', gap: space.sm, minHeight: L.tile, paddingLeft: space.lg, paddingRight: space.md }}>
    <Text variant="calloutStrong" style={{ flex: 1, color: ink.title }}>{title}</Text>
    <Slider label={title} value={value} valueText={unit} onChange={onChange} />
    <Text variant="label" style={{ minWidth: geometry.titlebar, color: ink.rowSubtitle, textAlign: 'right' }}>{unit}</Text>
  </ChoiceCard>;
}

function Group({ label, children }: { label: string; children: React.ReactNode }) {
  return <View style={{ gap: L.labelGap }}><GroupLabel>{label}</GroupLabel>{children}</View>;
}

function SourcePage({ values: v, actions: a }: { values: SetupValues; actions: PageActions }) {
  const ink = useSetupInk();
  const { colors } = useTheme();
  if (v.codeEntry) return v.codeReview ? <CodeReview review={v.codeReview} /> :
    <TextInput value={v.code} onChangeText={a.code} accessibilityLabel="Merlin setup code" autoFocus
      placeholder="MERLIN1:…" placeholderTextColor={ink.rowSubtitle} multiline selectionColor={colors.focusRing}
      style={{ color: ink.title, backgroundColor: ink.card, minHeight: L.field, borderRadius: radius.card, borderWidth: geometry.hairline,
        borderColor: ink.tileBorder, paddingHorizontal: space.md, paddingVertical: space.sm + space.hair, ...setupTypeface,
        fontSize: font.size.label, lineHeight: font.line.label }} />;
  const found = browsers.filter(b => v.foundBrowsers.includes(b.id));
  const others = browsers.filter(b => !v.foundBrowsers.includes(b.id) && b.id !== 'helium');
  const source = v.progress.source;
  const preset = browsers.find(b => b.id === source);
  const tile = (browser: { id: Source; name: string }) => <CatalogTile key={browser.id} id={browser.id} label={browser.name}
    selected={source === browser.id} onPress={() => a.source(browser.id)} />;
  return <>
    {!!found.length && <Group label="On this Mac"><TileGrid label="On this Mac">{found.map(tile)}</TileGrid></Group>}
    <View style={{ marginTop: found.length ? L.groupGap - L.optionGap : 0 }}>
      <Group label={found.length ? 'Other browsers' : 'Browsers'}>
        <TileGrid label="Other browsers">{[...others.map(tile), tile({ id: 'fresh', name: 'Start from scratch' })]}</TileGrid>
      </Group>
    </View>
    <View style={{ marginTop: L.groupGap - L.optionGap }}>
      <CheckCard title="Review every setting" value={preset ? v.customize : source === 'fresh'} disabled={!preset} onChange={a.customize}
        detail={preset ? `Otherwise Merlin keeps ${preset.name}’s choices` : source === 'fresh' ? 'Starting from scratch asks everything' : 'Or choose Start from scratch'} />
    </View>
  </>;
}

function CodeReview({ review }: { review: NonNullable<SetupValues['codeReview']> }) {
  const engine = review.engine && searchEngines.find(([id]) => id === review.engine)?.[1];
  const lines = [
    review.layout === 'side' ? 'Tabs in the sidebar' : 'Tabs across the top',
    `${review.mode[0].toUpperCase()}${review.mode.slice(1)} appearance`,
    review.startup === 'last' ? 'Restore tabs at launch' : 'Start fresh at launch',
    review.shell.sharedTabs ? 'Windows share their tabs' : 'Each window keeps its own tabs',
    ...(engine ? [engine + ' for search'] : []),
    ...(review.blocking ? [review.blocking.enabled ? 'Ad and tracker blocking on' : 'Ad and tracker blocking off'] : []),
    `${review.favorites.length} pinned ${review.favorites.length === 1 ? 'site' : 'sites'}`,
  ];
  return <Notice icon="checkmark.seal.fill" title="This code sets up">{lines.join('\n')}</Notice>;
}

const importCategories = [
  { id: 'bookmarks', icon: 'bookmark', title: 'Bookmarks', detail: 'Folders and the bookmarks bar' },
  { id: 'history', icon: 'clock.arrow.circlepath', title: 'History', detail: 'Pages from the last 90 days' },
  { id: 'tabs', icon: 'square.on.square', title: 'Open tabs', detail: 'Including pinned tabs' },
] as const satisfies readonly { id: string; icon: SymbolName; title: string; detail: string }[];
const arcDetails: Record<string, string> = { bookmarks: 'Pinned tabs and folders from your sidebar', tabs: 'Favorites and Today tabs' };

function thousands(value: number) {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}

/** What an import of one category did, in a line. */
export function importOutcome(result: SetupImportResult, place?: BookmarkPlace): { text: string; tone: 'success' | 'danger' | 'quiet' } {
  if (result.error) return { text: result.access ? 'macOS didn’t allow Merlin to read this.' : result.error, tone: 'danger' };
  const found = result.found ?? result.count + (result.skipped ?? 0);
  if (!found) return { text: 'Nothing to bring over', tone: 'quiet' };
  if (!result.count) return { text: 'Already in Merlin', tone: 'quiet' };
  const n = thousands(result.count);
  switch (result.category) {
    case 'bookmarks': return { text: `${n} added to ${place === 'bar' ? 'your Bookmarks Bar' : 'Other Bookmarks'}`, tone: 'success' };
    case 'history': return { text: `${n} ${result.count === 1 ? 'page' : 'pages'} added to History`, tone: 'success' };
    default: return { text: `${n} ${result.count === 1 ? 'tab' : 'tabs'} opened`, tone: 'success' };
  }
}

export type BrowserImport = ReturnType<typeof useBrowserImport>;

/** The import step's state, kept by the wizard so its footer can run it. */
export function useBrowserImport(browser: { id: BrowserId; name: string } | undefined) {
  const { windowId } = useSnapshot();
  const actions = useActions();
  const [profiles, setProfiles] = useState<SetupImportProfile[]>();
  const [listing, setListing] = useState<{ error?: string; access?: boolean }>({});
  const [profile, setProfile] = useState('');
  const [categories, setCategories] = useState<string[]>(importCategories.map(c => c.id));
  const [results, setResults] = useState<SetupImportResult[]>([]);
  const [place, setPlace] = useState<BookmarkPlace>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [reload, setReload] = useState(0);
  useEffect(() => {
    if (!browser) return;
    let mounted = true;
    setProfiles(undefined);
    setResults([]);
    setError('');
    void setupImportProfiles(browser.id).then(reply => {
      if (!mounted) return;
      setProfiles(reply.profiles);
      setListing({ error: reply.error, access: reply.access });
      setProfile(previous => reply.profiles.some(p => p.id === previous) ? previous : reply.profiles[0]?.id ?? '');
    });
    return () => { mounted = false; };
  }, [browser?.id, reload]);
  const run = useCallback(async (only?: string[]) => {
    if (!browser || !profile) return;
    const chosen = only ?? categories;
    setBusy(true);
    setError('');
    try {
      const report = await importBrowserData(windowId, browser, profile, chosen, {
        folder: folderId => actions.request('bookmarks.folder', folderId ? { folderId } : {}),
        move: (id, parentId, index) => actions.request('bookmarks.move', { id, parentId, index }),
        remove: id => actions.request('bookmarks.remove', { id }),
      });
      setResults(previous => [...previous.filter(r => !chosen.includes(r.category)), ...report.results]);
      if (report.place) setPlace(report.place);
    } catch (reason) { setError(errorText(reason)); }
    finally { setBusy(false); }
  }, [actions, browser, categories, profile, windowId]);
  const failed = results.filter(r => r.error).map(r => r.category);
  return {
    browser, profiles, listing, profile, categories, results, place, busy, error, failed,
    ran: results.length > 0, blocked: !!listing.access || results.some(r => r.access),
    chooseProfile(id: string) { setProfile(id); setResults([]); },
    toggle(id: string, on: boolean) { setCategories(previous => on ? [...previous, id] : previous.filter(c => c !== id)); },
    run, retry: () => run(failed), check: () => setReload(n => n + 1),
    openAccess: () => void openImportAccess().then(opened => { if (!opened) setError('Open System Settings › Privacy & Security › Full Disk Access.'); }),
    tool: (category: 'passwords' | 'bookmarks') => void openSetupImportTool(windowId, category).catch(reason => setError(errorText(reason))),
  };
}

export function ImportPage({ importer: m }: { importer: BrowserImport }) {
  const ink = useSetupInk();
  const name = m.browser?.name ?? 'your browser';
  if (m.blocked) return <Notice icon="lock.shield" title={`Let Merlin read ${name}’s data`}
    actions={<><SecondaryButton label="Open Privacy Settings" icon="arrow.up.forward.app" onPress={m.openAccess} />
      <QuietButton label="Check again" onPress={() => { m.check(); }} /></>}>
    {`macOS protects what ${name} keeps on this Mac. In System Settings › Privacy & Security › Full Disk Access, turn on Merlin, then check again.`}
  </Notice>;
  if (!m.profiles) return <Text variant="callout" style={{ color: ink.subtitle }}>Looking for {name} on this Mac…</Text>;
  if (!m.profiles.length) return <Notice icon="exclamationmark.triangle" title={`Merlin didn’t find ${name}’s data`}
    actions={<QuietButton label="Check again" onPress={m.check} />}>
    {m.listing.error || `Open ${name} once so it saves its data, then check again.`}
  </Notice>;
  return <>
    {m.profiles.length > 1 && <View style={{ marginBottom: L.groupGap - L.optionGap }}>
      <Group label={`${name} profile`}>
        <View accessibilityRole="radiogroup" accessibilityLabel={`${name} profile`} style={{ gap: L.optionGap }}>
          {m.profiles.map(p => <OptionCard key={p.id} title={p.name} selected={p.id === m.profile} onPress={() => m.chooseProfile(p.id)} />)}
        </View>
      </Group>
    </View>}
    {importCategories.map(c => {
      const result = m.results.find(r => r.category === c.id);
      const done = !!result && !result.error;
      return <CheckCard key={c.id} icon={c.icon} title={c.title}
        detail={m.browser?.id === 'arc' ? arcDetails[c.id] ?? c.detail : c.detail}
        status={result ? importOutcome(result, m.place) : m.busy && m.categories.includes(c.id) ? { text: 'Bringing it over…', tone: 'quiet' } : undefined}
        value={done || m.categories.includes(c.id)} locked={m.busy || done} onChange={on => m.toggle(c.id, on)} />;
    })}
  </>;
}

/** Quiet ways to bring in what setup can't read directly. */
export function ImportLinks({ importer: m }: { importer: BrowserImport }) {
  return <>
    <TextButton label="Import passwords from a file…" icon="key" disabled={m.busy} onPress={() => m.tool('passwords')} />
    <TextButton label="Import a bookmarks file…" icon="doc" disabled={m.busy} onPress={() => m.tool('bookmarks')} />
  </>;
}

function IconChoices({ icon, onChange }: { icon?: string; onChange(value: string): void }) {
  const { choices, current } = useAppIcons(32);
  if (!choices.length) return null;
  return <View style={{ gap: L.labelGap, marginBottom: L.groupGap - L.optionGap }}>
    <GroupLabel>App icon</GroupLabel>
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: space.sm }}>
      {choices.map(choice => <PictureChoice key={choice.id} title={choice.name} size="icon"
        selected={(icon ?? current) === choice.id} onPress={() => onChange(choice.id)}>
        <Image accessible={false} source={{ uri: choice.preview }} style={{ width: geometry.control, height: geometry.control }} />
      </PictureChoice>)}
    </View>
  </View>;
}

export function SetupPage({ screen, values: v, actions: a, busy }: {
  screen: Screen; values: SetupValues; actions: PageActions; busy: boolean;
}) {
  const option = <K extends SetupKey>(key: K) => (value: ShellPrefs[K]) => a.option(key, value);
  const pick = <K extends SetupKey>(key: K, label: string, choices: readonly Choice<ShellPrefs[K] & (string | number | boolean)>[]) =>
    <Rows<ShellPrefs[K] & (string | number | boolean)> label={label}
      value={v.shell[key] as ShellPrefs[K] & (string | number | boolean)} choices={choices} onChange={option(key)} />;
  const toggle = (key: 'adaptiveFavorites' | 'undoReopensTab' | 'groupLinkTabs' | 'glassTintWithTheme' | 'hideToolbarOnScroll', label: string) =>
    <Switch label={label} value={v.shell[key]} onChange={option(key)} />;
  switch (screen) {
    case 'source': return <SourcePage values={v} actions={a} />;
    case 'import': return null;
    case 'layout': return <Rows label="Tab layout" value={v.layout} onChange={a.layout}
      choices={[[ 'side', 'In the sidebar', 'A vertical list of tabs' ], ['top', 'Across the top', 'A tab strip above the page']]} />;
    case 'address': return pick('addressBar', 'Address bar', [['toolbar', 'In the toolbar', 'Above the page, with the back and forward buttons'], ['sidebar', 'In the sidebar', 'Above your tabs, leaving the page more room']]);
    case 'command': return pick('commandBarPlacement', 'Command bar', [['field', 'Under the address', 'Drops down from the address field'], ['centred', 'In the centre', 'Floats over the page']]);
    case 'newTab': return pick('newTabPopup', 'New Tab behavior', [[false, 'The New Tab page', 'Your favourite sites and a search field'], [true, 'The command bar', 'Start typing right away']]);
    case 'position': return pick('newTabPosition', 'New tab placement', [
      ['end', v.sidebar ? 'At the bottom' : 'On the right', 'After the other tabs'],
      ['top', v.sidebar ? 'At the top' : 'On the left', 'Before the other tabs'],
      ['adjacent', v.sidebar ? 'Below the current tab' : 'Beside the current tab', 'Right after the tab you’re on'],
    ]);
    case 'tidy': return <>
      <Rows label="Inactive tabs" value={v.shell.tabTidyHours !== 'off'} onChange={enabled => a.option('tabTidyHours', enabled ? '12' : 'off')}
        choices={[[false, 'Keep them open', 'Tabs stay until you close them'], [true, 'Tidy them up', 'Close the ones you haven’t used in a while']]} />
      {v.shell.tabTidyHours !== 'off' && <SegmentRow title="Tidy after" value={v.shell.tabTidyHours}
        options={[['12', '12 hours'], ['24', 'A day'], ['168', 'A week']]} onChange={option('tabTidyHours')} />}
    </>;
    case 'startup': return <Rows label="At launch" value={v.startup} onChange={a.startup}
      choices={[[ 'last', 'Restore my tabs', 'Pick up where you left off' ], ['start', 'Start fresh', 'Open to a new tab']]} />;
    case 'sharing': return pick('sharedTabs', 'Window behavior', [[false, 'Separate', 'Each window has its own tabs'],
      [true, 'Shared', 'Normal windows show the same open tabs']]);
    case 'habits': return <>
      {toggle('adaptiveFavorites', 'Favorite tiles grow with the sidebar')}
      <SegmentRow title="Peek a link with" value={v.shell.peekModifier} options={[['shift', '⇧-click'], ['option', '⌥-click'], ['off', 'Off']]}
        onChange={option('peekModifier')} />
      {toggle('undoReopensTab', '⌘Z reopens tabs outside text fields')}
      {toggle('groupLinkTabs', '⌘-click groups related tabs')}
    </>;
    case 'color': return <ThemeEditor accent={v.appearance.accent} theme={v.shell.workspaceTheme}
      onAccent={accent => a.appearance({ accent })} onTheme={option('workspaceTheme')} />;
    case 'appearance': return <Rows label="Appearance" value={v.appearance.mode} onChange={mode => a.appearance({ mode })}
      choices={[[ 'system', 'System', 'Follow your Mac' ], ['light', 'Light', 'Always light'], ['dark', 'Dark', 'Always dark']]} />;
    case 'material': return <>
      {pick('interfaceStyle', 'Window material', [['glass', 'Liquid Glass', 'Buttons and panels catch the light'], ['classic', 'Classic', 'Solid and quiet']])}
      {v.shell.interfaceStyle === 'glass' && toggle('glassTintWithTheme', 'Tint the glass with the workspace colour')}
      {v.shell.interfaceStyle === 'glass' && v.shell.glassTintWithTheme &&
        <SetupSlider title="Tint strength" value={v.shell.glassTintAmount} unit={Math.round(v.shell.glassTintAmount * 100) + '%'} onChange={option('glassTintAmount')} />}
    </>;
    case 'frame': {
      const frame = v.shell.borderlessMode ? 0 : v.shell.pageFrame;
      const setFrame = (next: number) => { a.option('borderlessMode', false); a.option('pageFrame', next); };
      return <>
        <Rows label="Page frame" value={frame} onChange={setFrame} choices={[[8, 'Framed', 'Rounded corners with a little room around the page'], [4, 'Thin', 'A slim frame and softer corners'],
          [0, 'Edge to edge', 'The page meets the window and the sidebar']]} />
        <SetupSlider title="Thickness" value={frame / 12} unit={frame + ' pt'} onChange={value => setFrame(Math.round(value * 12))} />
      </>;
    }
    case 'siteColor': return <Rows label="Toolbar colour" value={!['workspace', 'white'].includes(v.shell.toolbarColor)} onChange={on => a.option('toolbarColor', on ? 'match' : 'workspace')}
      choices={[[true, 'Use the site colour', 'The toolbar blends into the page'], [false, 'Use the workspace colour', 'The same colour on every site']]} />;
    case 'details': return <>
      <IconChoices icon={v.icon} onChange={a.icon} />
      {toggle('hideToolbarOnScroll', 'Hide the toolbar while scrolling')}
      <SegmentRow title="Bookmarks bar" value={v.shell.bookmarksBar} options={[['always', 'Always'], ['newTab', 'New Tab'], ['never', 'Never']]}
        onChange={option('bookmarksBar')} />
    </>;
    case 'search': return v.managedSearch ? <Notice icon="lock" title="Your organization chooses the search engine" /> :
      <TileGrid label="Search engine">
        {searchEngines.map(([id, name]) => <CatalogTile key={id} id={id} label={name} onPress={() => a.search(id)} selected={v.search === id} />)}
      </TileGrid>;
    case 'privacy': return <>
      <Switch icon="hand.raised" label="Block ads and trackers" detail={v.blockingAvailable ? 'Pages load faster and follow you less' : 'Not available in this build'}
        value={v.blocking.enabled} disabled={!v.blockingAvailable} onChange={enabled => a.blocking({ enabled })} />
      <Switch icon="arrow.clockwise" label="Update filter lists automatically" detail="Fetch new lists as the old ones expire"
        value={v.blocking.automatic} disabled={!v.blockingAvailable} onChange={automatic => a.blocking({ automatic })} />
      <Switch icon="arrow.down.circle" label="Check for Merlin updates automatically" detail="Check GitHub for a new release every eight hours"
        value={v.shell.updateChecks} onChange={option('updateChecks')} />
    </>;
    case 'favorites': return <TileGrid>
      {favorites.map(site => <CatalogTile key={site.id} id={site.id} label={site.label} multiple
        selected={v.favorites.includes(site.id)} onPress={() => a.favorite(site.id)} />)}
    </TileGrid>;
    case 'system': return <>
      <Switch icon="globe" label="Set Merlin as default browser" detail="Open web links in Merlin" disabled={!v.hostOptions || v.system.alreadyDefault}
        value={v.system.default || v.system.alreadyDefault} onChange={value => a.system({ default: value, trial: false })} />
      {!v.system.alreadyDefault && !v.system.default && <Switch icon="clock" label="Try Merlin for seven days" detail="Check in on this Mac after a week"
        value={v.system.trial} onChange={trial => a.system({ trial })} />}
      <Switch icon="rectangle.stack" label="Keep Merlin in the Dock" detail="Keep the app within reach" disabled={!v.hostOptions || v.system.alreadyDocked}
        value={v.system.dock || v.system.alreadyDocked} onChange={dock => a.system({ dock })} />
      <Switch icon="arrow.clockwise" label="Open Merlin at login" detail="Ready when you sign in" disabled={!v.hostOptions || v.system.alreadyLogin}
        value={v.system.login || v.system.alreadyLogin} onChange={login => a.system({ login })} />
    </>;
    case 'links': return pick('externalLinks', 'External links', [['compact', 'Compact Merlin window', 'A small window for the link'],
      ['tab', 'A new tab', 'In your main Merlin window']]);
    case 'cli': return <Switch icon="chevron.left.forwardslash.chevron.right" label="Install the Merlin CLI" detail={v.installed ? 'Installed at ~/.local/bin/merlin' : 'Adds merlin to ~/.local/bin'}
      value={v.wantsCli || v.installed} disabled={v.installed || busy} onChange={a.selectCli} />;
    case 'finish': return <>
      <Shortcut keys="⌘T">{v.shell.newTabPopup ? 'Open the command bar' : 'Open a new tab'}</Shortcut>
      <Shortcut keys="⌘L">{v.shell.commandBarPlacement === 'centred' ? 'Search from the centre of the window' : 'Search from the address field'}</Shortcut>
      <Shortcut keys="⌘S">{v.sidebar ? 'Hide the sidebar' : 'Hide the tab strip'}</Shortcut>
      {v.shell.undoReopensTab && <Shortcut keys="⌘Z">Reopen a closed tab outside text fields</Shortcut>}
    </>;
  }
}
