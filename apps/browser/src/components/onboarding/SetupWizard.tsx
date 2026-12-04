import React, { useEffect, useRef, useState } from 'react';
import { View } from 'react-native';
import type { Appearance, Preferences } from '../../state/types';
import { errorText } from '../../lib/result';
import {
  addMerlinToDock, copyText, installCli, installedSetupApps, isDefaultBrowser, isLiquidGlass, loginItem,
  makeDefaultBrowser, setAppIcon, setLoginItem, setPreference, setupDockStatus, setupImportSources,
} from '../../state/setupHost';
import { useShellPrefs, type ShellPrefs } from '../../state/shellPrefs';
import { setShellPref } from '../../state/shellPrefsStorage';
import { useActions, useSnapshot } from '../../state/window';
import { Glyph, PaletteScope, Text, geometry, setupGeometry, setupInk, space, useTheme, type Palette } from '../ui';
import { CircleButton, PrimaryButton, QuietButton, SecondaryButton, SetupInkScope, TextButton, useSetupInk } from './SetupParts';
import { ImportLinks, ImportPage, SetupPage, headings, useBrowserImport, type SetupValues } from './SetupPages';
import { SetupPreview } from './SetupPreview';
import { SetupJourney, type JourneyEntry } from './SetupJourney';
import {
  browsers, screenOrder, browserPreset, makeSetupCode, nextScreen, readProgress, readSetupCode, route, screens,
  type BrowserId, type Progress, type Screen, type SetupPreferences,
} from './setup';

type ShellPatch = Partial<SetupPreferences & Pick<ShellPrefs, 'workspaceTheme' | 'updateChecks'>>;

function saveShell(patch: ShellPatch) {
  return Promise.all(Object.entries(patch).map(([key, value]) =>
    setShellPref(key as Parameters<typeof setShellPref>[0], value)));
}

function Back({ disabled, onPress }: { disabled: boolean; onPress(): void }) {
  return <CircleButton label="Back" icon="chevron.left" disabled={disabled} onPress={onPress} />;
}

/** The line under the answers: what went wrong, or what just happened. */
function Status({ error, notice }: { error: string; notice: string }) {
  const ink = useSetupInk();
  if (!error && !notice) return null;
  return <View accessibilityLiveRegion="polite" style={{ flexDirection: 'row', alignItems: 'flex-start', gap: space.sm }}>
    <Glyph name={error ? 'exclamationmark.triangle' : 'checkmark'} size={geometry.iconSmall} weight="semibold" color={error ? ink.danger : ink.success} />
    <Text flex={1} variant="label" style={{ color: error ? ink.danger : ink.success }}>{error || notice}</Text>
  </View>;
}

export function SetupWizard({ firstRun, onEnter }: { firstRun: boolean; onEnter(): void }) {
  const actions = useActions();
  const snapshot = useSnapshot();
  const { reduceMotion } = useTheme();
  const [opening, setOpening] = useState(firstRun && !reduceMotion);
  const [take, setTake] = useState(0);
  const replayIntro = reduceMotion ? undefined : () => { setOpening(true); setTake(n => n + 1); };
  const ink = setupInk.light;
  const shell = useShellPrefs(prefs => prefs);
  const [progress, setProgress] = useState(() => readProgress(snapshot.welcomeProgress));
  const [preferences, setPreferences] = useState<Preferences>();
  const [patch, setPatch] = useState<ShellPatch>({});
  const [appearance, setAppearance] = useState<Partial<Appearance>>({});
  const [layout, setLayout] = useState<'top' | 'side'>();
  const [startup, setStartup] = useState<'last' | 'start'>();
  const [search, setSearch] = useState<string>();
  const [blocking, setBlocking] = useState<Partial<{ enabled: boolean; automatic: boolean }>>({});
  const [icon, setIcon] = useState<string>();
  const [system, setSystem] = useState({ default: false, dock: false, login: false, alreadyDefault: false, alreadyDocked: false, alreadyLogin: false, trial: false });
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const [codeEntry, setCodeEntry] = useState(false);
  const [customize, setCustomize] = useState(false);
  const [codeReview, setCodeReview] = useState<ReturnType<typeof readSetupCode>>(null);
  const [size, setSize] = useState({ width: setupGeometry.width as number, height: setupGeometry.height as number });
  const [code, setCode] = useState('');
  const [wantsCli, setWantsCli] = useState(true);
  const [installed, setInstalled] = useState(false);
  const [favoriteDraft, setFavoriteDraft] = useState<string[]>();
  const [hostOptions, setHostOptions] = useState(false);
  const working = useRef(false);
  const drafts = useRef(new Map<Screen, {
    patch: ShellPatch; appearance: Partial<Appearance>; layout: typeof layout; startup: typeof startup;
    search: typeof search; blocking: typeof blocking; icon: typeof icon; favorites: typeof favoriteDraft;
  }>());
  const screen = progress.screen;
  const [entries, setEntries] = useState<JourneyEntry[]>(() => [{ screen, title: headings[screen][0], detail: headings[screen][1] }]);
  const [foundBrowsers, setFoundBrowsers] = useState<BrowserId[]>([]);
  useEffect(() => {
    // Installed browsers, and ones whose data is still here after the app went.
    void Promise.allSettled([installedSetupApps(browsers.map(b => b.bundle)), setupImportSources()]).then(([apps, data]) => {
      const bundles = apps.status === 'fulfilled' ? apps.value : [];
      const sources = data.status === 'fulfilled' ? data.value : [];
      setFoundBrowsers(browsers.filter(b => bundles.includes(b.bundle) || sources.includes(b.id)).map(b => b.id));
    });
  }, []);
  const group = screens[screen];
  const chosenLayout = layout ?? (snapshot.modal.tabLayout === 'top' ? 'top' : 'side');
  const selectedSearch = search ?? preferences?.engines.find(engine => engine.id === preferences.engine)?.setupKey;
  const sourceBrowser = browsers.find(b => b.id === progress.source);
  const importable = !!sourceBrowser && foundBrowsers.includes(sourceBrowser.id);
  const importer = useBrowserImport(importable ? sourceBrowser : undefined);
  const visible = route(progress, chosenLayout, isLiquidGlass(), importable);
  const values: SetupValues = {
    progress, shell: { ...shell, ...patch }, appearance: { ...snapshot.appearance, ...appearance }, layout: chosenLayout,
    startup: startup ?? preferences?.startup ?? 'last', search: selectedSearch, managedSearch: !!preferences?.engineManaged,
    blocking: { enabled: blocking.enabled ?? preferences?.adblock.enabled ?? true,
      automatic: blocking.automatic ?? preferences?.adblock.automatic ?? false },
    blockingAvailable: !!preferences?.adblock.available, glassAvailable: isLiquidGlass(),
    favorites: favoriteDraft ?? progress.favorites, icon, system, hostOptions, code, codeEntry, codeReview,
    sidebar: chosenLayout === 'side', installed, wantsCli, foundBrowsers, customize: progress.source === 'fresh' || customize,
  };

  useEffect(() => {
    let mounted = true;
    void actions.request('settings.get', {}).then(result => { if (mounted) setPreferences(result); }, () => {});
    return () => { mounted = false; };
  }, [actions, screen]);

  useEffect(() => {
    if (screen !== 'system') return;
    let mounted = true;
    void Promise.allSettled([isDefaultBrowser(), setupDockStatus(), loginItem()]).then(([browser, dock, login]) => {
      if (!mounted) return;
      const alreadyLogin = login.status === 'fulfilled' && ['enabled', 'requiresApproval'].includes(login.value);
      setSystem(previous => ({ ...previous,
        alreadyDefault: browser.status === 'fulfilled' && browser.value,
        alreadyDocked: dock.status === 'fulfilled' && dock.value, alreadyLogin }));
      setHostOptions(true);
    });
    return () => { mounted = false; };
  }, [screen]);

  async function perform(task: () => Promise<void>) {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError('');
    setNotice('');
    try { await task(); }
    catch (reason) { setError(errorText(reason)); }
    finally { setBusy(false); working.current = false; }
  }

  async function changeScreen(next: Progress, skipped = false) {
    if (!await actions.advanceWelcome('setup', next)) throw new Error('Merlin couldn’t save your place.');
    setEntries(previous => {
      const forward = screenOrder.indexOf(next.screen) > screenOrder.indexOf(screen);
      const trail = (forward ? previous.filter(e => screenOrder.indexOf(e.screen) <= screenOrder.indexOf(screen)) : previous)
        .map(e => e.screen === screen ? { ...e, detail: skipped ? 'Skipped this group.' : selectionDetail(screen, values) } : e);
      if (!trail.some(e => e.screen === next.screen)) {
        trail.push({ screen: next.screen, title: headings[next.screen][0], detail: headings[next.screen][1] });
      }
      return trail.sort((a, b) => screenOrder.indexOf(a.screen) - screenOrder.indexOf(b.screen));
    });
    const draft = drafts.current.get(next.screen);
    setProgress(next);
    setLayout(draft?.layout);
    setStartup(draft?.startup);
    setSearch(draft?.search);
    setAppearance(draft?.appearance ?? {});
    setPatch(draft?.patch ?? {});
    setIcon(draft?.icon);
    setBlocking(draft?.blocking ?? {});
    setCodeEntry(false);
    setCodeReview(null);
    setFavoriteDraft(draft?.favorites);
  }

  async function setPreferenceValue<K extends 'engine' | 'startup' | 'tabs' | 'adblock' | 'adblockUpdates'>(key: K, value: unknown) {
    setPreferences(await actions.request('settings.set', { key, value }));
  }

  /** Chromium refuses to make the current default search engine the default again, so only a change is sent. */
  async function setEngine(key: string) {
    // Read it now: on a new profile the list loads after setup opens.
    const now = await actions.request('settings.get', {});
    setPreferences(now);
    if (now.engineManaged || now.engines.find(engine => engine.id === now.engine)?.setupKey === key) return;
    await setPreferenceValue('engine', key);
  }

  async function applyPreset(source: Exclude<Progress['source'], '' | 'fresh'>) {
    const preset = browserPreset(source);
    await saveShell(preset.shell);
    await setPreferenceValue('tabs', preset.layout);
    await setPreferenceValue('startup', 'last');
    if (!preferences?.engineManaged) await setEngine(preset.engine);
  }

  async function advance(move: 'next' | 'back' | 'skip') {
    await perform(async () => {
      if (move === 'back' && codeEntry) { setCodeEntry(false); setCodeReview(null); return; }
      let selected = progress;
      if (screen === 'source' && move !== 'back') {
        selected = move === 'skip' ? { ...progress, source: '', custom: true } :
          { ...progress, custom: progress.source === 'fresh' || customize };
        if (selected.source && selected.source !== 'fresh') await applyPreset(selected.source);
      }
      if (move === 'next' && screen !== 'source') {
        if (layout) await setPreferenceValue('tabs', layout);
        if (startup) await setPreferenceValue('startup', startup);
        if (search) await setEngine(search);
        if (blocking.enabled !== undefined) await setPreferenceValue('adblock', blocking.enabled);
        if (blocking.automatic !== undefined) await setPreferenceValue('adblockUpdates', blocking.automatic);
        if (Object.keys(patch).length) await saveShell(patch);
        if (Object.keys(appearance).length && !await actions.setAppearance(appearance))
          throw new Error('Merlin couldn’t save this appearance.');
        if (icon) await setAppIcon(icon);
        if (screen === 'favorites') selected = { ...selected, favorites: values.favorites };
        if (screen === 'system') {
          if ((system.default || system.trial) && !await makeDefaultBrowser())
            throw new Error('macOS didn’t make Merlin the default. You can try again or skip this group.');
          if (system.trial) await setPreference('defaultBrowserCheckIn', String(Date.now() + 7 * 86400000));
          if (system.dock && !await addMerlinToDock()) throw new Error('The Dock didn’t save the change.');
          if (system.login) {
            const state = await setLoginItem(true);
            if (state !== 'enabled' && state !== 'requiresApproval') throw new Error('macOS didn’t add Merlin to Login Items.');
          }
        }
        if (screen === 'cli' && wantsCli && !installed) {
          await installCli();
          setInstalled(true);
          setNotice('Installed at ~/.local/bin/merlin. If your shell can’t find it, add ~/.local/bin to PATH.');
          return;
        }
      }
      if (move === 'back') {
        drafts.current.set(screen, { patch, appearance, layout, startup, search, blocking, icon, favorites: favoriteDraft });
      } else {
        drafts.current.delete(screen);
      }
      const path = route(selected, chosenLayout, values.glassAvailable, importable && selected.source === progress.source && move !== 'skip');
      await changeScreen({ ...selected, screen: nextScreen(screen, path, move) }, move === 'skip');
    });
  }

  async function applyCode() {
    const parsed = codeReview;
    if (!parsed) return;
    await perform(async () => {
      await saveShell({ ...parsed.shell, workspaceTheme: parsed.theme });
      await setPreferenceValue('tabs', parsed.layout);
      await setPreferenceValue('startup', parsed.startup);
      if (parsed.engine && !preferences?.engineManaged) await setEngine(parsed.engine);
      if (parsed.blocking && preferences?.adblock.available) {
        await setPreferenceValue('adblock', parsed.blocking.enabled);
        await setPreferenceValue('adblockUpdates', parsed.blocking.automatic);
      }
      if (!await actions.setAppearance({ accent: parsed.accent, mode: parsed.mode })) throw new Error('Merlin couldn’t apply this appearance.');
      await changeScreen({ screen: 'layout', source: '', custom: true, favorites: parsed.favorites });
    });
  }

  function startBrowsing() {
    void perform(async () => {
      if (!await actions.advanceWelcome('browse')) throw new Error('Merlin couldn’t close setup.');
    });
  }

  const compact = size.width < setupGeometry.compactWidth;
  const question = visible.filter(item => screens[item] === group);
  const back = <Back disabled={busy || importer.busy} onPress={() => void advance('back')} />;
  const skip = <QuietButton label="Skip" disabled={busy || importer.busy} onPress={() => void advance('skip')} />;
  let actionsRow: React.ReactNode;
  let links: React.ReactNode;
  if (codeEntry) {
    actionsRow = <>
      {back}
      <PrimaryButton label={codeReview ? 'Apply setup code' : 'Review code'} disabled={busy || !code.trim()}
        onPress={() => codeReview ? void applyCode() : void perform(async () => {
          const parsed = readSetupCode(code);
          if (!parsed) throw new Error('This isn’t a valid Merlin setup code.');
          setCodeReview(parsed);
        })} />
    </>;
  } else if (screen === 'import') {
    const ready = !!importer.profiles?.length && !importer.blocked;
    actionsRow = <>
      {back}
      {importer.ran ? <PrimaryButton label="Continue" disabled={busy || importer.busy} onPress={() => void advance('next')} />
        : <PrimaryButton label={importer.busy ? 'Importing…' : 'Import'} disabled={busy || importer.busy || !ready || !importer.categories.length}
          onPress={() => void importer.run()} />}
      {importer.ran && !!importer.failed.length && <SecondaryButton label="Try again" disabled={importer.busy} onPress={() => void importer.retry()} />}
      {!importer.ran && skip}
    </>;
    links = ready && <ImportLinks importer={importer} />;
  } else if (screen === 'finish') {
    actionsRow = <>
      {back}
      <PrimaryButton label="Start browsing" disabled={busy} onPress={startBrowsing} />
      <SecondaryButton label="Take the Tour" disabled={busy}
        onPress={() => void perform(async () => {
          if (!await actions.advanceWelcome('tutorial')) throw new Error('Merlin couldn’t open the field guide.');
        })} />
    </>;
    links = <TextButton label="Copy a setup code for another Mac" icon="doc.on.doc" disabled={busy} onPress={copyCode} />;
  } else {
    actionsRow = <>
      {screen !== 'source' && back}
      <PrimaryButton label={screen === 'cli' && wantsCli && !installed ? 'Install' :
        screen === 'favorites' && values.favorites.length ? 'Pin ' + values.favorites.length + (values.favorites.length === 1 ? ' site' : ' sites') : 'Continue'}
        disabled={busy || screen === 'source' && !progress.source || screen === 'system' && !hostOptions}
        onPress={() => void advance('next')} />
      {skip}
      {screen === 'source' && <SecondaryButton label={entries.length === 1 && !snapshot.welcomeProgress?.source ? 'Start browsing with defaults' : 'Start browsing'}
        disabled={busy} onPress={startBrowsing} />}
    </>;
    if (screen === 'source') links = <>
      <TextButton label="Use a setup code" icon="doc.on.doc" onPress={() => { setError(''); setCodeEntry(true); }} />
      {replayIntro && <TextButton label="Replay intro" icon="play" onPress={replayIntro} />}
    </>;
  }

  function copyCode() {
    void perform(async () => {
      await copyText(makeSetupCode({ layout: values.layout, startup: values.startup, mode: values.appearance.mode,
        accent: values.appearance.accent, engine: values.search || undefined, favorites: values.favorites,
        blocking: values.blockingAvailable ? values.blocking : undefined,
        theme: shell.workspaceTheme }, shell));
      setNotice('Setup code copied. Paste it on another Mac during setup.');
    });
  }

  const importName = sourceBrowser?.name ?? 'your browser';
  const title = codeEntry ? 'Bring your Merlin setup' : screen === 'import' ? `Bring your ${importName} things along` : headings[screen][0];
  const detail = codeEntry ? (codeReview ? 'Check what it changes, then apply it.' : 'Paste a code copied from Merlin on another Mac.') : headings[screen][1];
  const preview = <SetupPreview values={values} screen={screen} compact={compact} />;
  const roles: Partial<Palette> = { contentBackground: ink.card, textPrimary: ink.title, textSecondary: ink.subtitle, borderSubtle: ink.tileBorder,
    borderDefault: ink.outlineBorder, fillControl: ink.button, fillControlHover: ink.buttonHover, fillHover: ink.outlinedHover,
    buttonPrimary: ink.primary, buttonPrimaryHover: ink.primaryHover, textOnPrimary: ink.primaryText, sidebarFallback: ink.tile };
  return <View onLayout={event => setSize(event.nativeEvent.layout)} style={{ flex: 1, backgroundColor: ink.canvas }}>
    <SetupInkScope value={ink}><PaletteScope roles={roles}>
      <SetupJourney opening={opening && !reduceMotion} take={take} onEnter={onEnter} entries={entries}
        onEdit={id => void perform(async () => {
          drafts.current.set(screen, { patch, appearance, layout, startup, search, blocking, icon, favorites: favoriteDraft });
          await changeScreen({ ...progress, screen: id });
        })}
        size={size} screen={screen} compact={compact} title={title} detail={detail}
        step={{ index: Math.max(0, question.indexOf(screen)), count: question.length }} preview={preview}
        status={<Status error={error || importer.error} notice={notice} />} actions={actionsRow} links={links}>
        {screen === 'import' ? <ImportPage importer={importer} /> :
        <SetupPage screen={screen} values={values} busy={busy} actions={{
          option: (key, value) => setPatch(previous => ({ ...previous, [key]: value })),
          appearance: value => setAppearance(previous => ({ ...previous, ...value })),
          layout: setLayout, startup: setStartup, search: setSearch,
          blocking: value => setBlocking(previous => ({ ...previous, ...value })),
          icon: setIcon, system: value => setSystem(previous => ({ ...previous, ...value })),
          source: source => setProgress(previous => ({ ...previous, source })), customize: setCustomize,
          code: value => { setCode(value); setCodeReview(null); },
          favorite: id => setFavoriteDraft(previous => {
            const current = previous ?? progress.favorites;
            return current.includes(id) ? current.filter(value => value !== id) : [...current, id];
          }),
          selectCli: setWantsCli, copyCode,
        }} />}
      </SetupJourney>
    </PaletteScope></SetupInkScope>
  </View>;
}

// A scrolled-back chapter records the choices made there.
function selectionDetail(screen: Screen, v: SetupValues): string {
  const s = v.shell;
  switch (screen) {
    case 'source': return browsers.find(b => b.id === v.progress.source)?.name ? 'Starting from ' + browsers.find(b => b.id === v.progress.source)?.name : 'Starting from scratch';
    case 'import': return 'Brought over what you chose';
    case 'layout': return v.sidebar ? 'Tabs in the sidebar' : 'Tabs along the top';
    case 'address': return s.addressBar === 'sidebar' ? 'In the sidebar' : 'In the toolbar';
    case 'command': return s.commandBarPlacement === 'centred' ? 'In the centre' : 'Under the address field';
    case 'newTab': return s.newTabPopup ? 'Open the command bar' : 'Open the New Tab page';
    case 'position': return 'New tab position · ' + s.newTabPosition;
    case 'tidy': return s.tabTidyHours === 'off' ? 'Keep inactive tabs open' : 'Tidy after ' + s.tabTidyHours + ' hours';
    case 'startup': return v.startup === 'last' ? 'Restore the last session' : 'Open a fresh window';
    case 'sharing': return s.sharedTabs ? 'Shared tabs' : 'Separate windows';
    case 'habits': return 'Peek at links with ' + s.peekModifier;
    case 'color': return s.workspaceTheme?.stops.join('  ·  ') || v.appearance.accent;
    case 'appearance': return 'Window appearance · ' + v.appearance.mode;
    case 'material': return 'Window material · ' + s.interfaceStyle;
    case 'frame': return s.borderlessMode ? 'Borderless window' : 'Page frame · ' + s.pageFrame;
    case 'siteColor': return ['workspace', 'white'].includes(s.toolbarColor) ? 'Workspace colour' : 'Match the website';
    case 'details': return 'Bookmarks bar · ' + s.bookmarksBar;
    case 'search': return v.search || 'Use the current search engine';
    case 'privacy': return v.blocking.enabled ? 'Content blocking on' : 'Content blocking off';
    case 'favorites': return v.favorites.length ? v.favorites.join('  ·  ') : 'No pinned sites';
    case 'system': return [v.system.default || v.system.alreadyDefault ? 'Default browser' : '', v.system.dock || v.system.alreadyDocked ? 'In the Dock' : '',
      v.system.login || v.system.alreadyLogin ? 'Open at login' : ''].filter(Boolean).join('  ·  ') || 'Use current macOS settings';
    case 'links': return s.externalLinks === 'compact' ? 'Open a compact window' : 'Open a tab';
    case 'cli': return v.installed ? 'Merlin CLI installed' : 'Use Merlin without the CLI';
    case 'finish': return headings.finish[1];
  }
}
