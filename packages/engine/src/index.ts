import { createElement, type ComponentType } from 'react';
import { requireNativeModule, requireNativeViewManager } from 'expo-modules-core';
import type { ViewProps } from 'react-native';
import { EngineClient, EngineEventHub, type Transport } from './protocol';
export * from './protocol';

type NativeEngine = {
  call(windowId: string, method: string, args: string): Promise<string>;
  /** Older engines return the list and throw when there is none. */
  setupImportProfiles(browser: string): Promise<SetupImportProfile[] | SetupImportProfiles>;
  setupImport(windowId: string, browser: string, profile: string, categories: string[]): Promise<SetupImportResult[]>;
  setupImportSources?(): Promise<string[]>;
  openImportAccess?(): Promise<boolean>;
  addListener(name: 'browserEvent', listener: (event: { json: string }) => void): { remove(): void };
};

export type SetupImportProfile = { id: string; name: string };
/** A browser's profiles, or why there are none: `access` when macOS privacy protection refused the read. */
export type SetupImportProfiles = { profiles: SetupImportProfile[]; error?: string; access?: boolean };
/** `found` is how many the source had; `skipped` were already in Merlin. */
export type SetupImportResult = { category: string; count: number; found?: number; skipped?: number; error?: string; access?: boolean };

export async function setupImportProfiles(browser: string): Promise<SetupImportProfiles> {
  try {
    const reply = await requireNativeModule<NativeEngine>('MerlinEngine').setupImportProfiles(browser);
    return Array.isArray(reply) ? { profiles: reply } : reply;
  } catch (reason) {
    return { profiles: [], error: reason instanceof Error ? reason.message : String(reason) };
  }
}

/** Browsers whose data is on this Mac, whether or not the app is still installed. */
export async function setupImportSources(): Promise<string[]> {
  const native = requireNativeModule<NativeEngine>('MerlinEngine');
  return native.setupImportSources ? native.setupImportSources() : [];
}

/** Opens Privacy & Security › Full Disk Access. False when this engine can't. */
export async function openImportAccess(): Promise<boolean> {
  const native = requireNativeModule<NativeEngine>('MerlinEngine');
  return native.openImportAccess ? native.openImportAccess() : false;
}

export function importSetupProfile(windowId: string, browser: string, profile: string, categories: string[]) {
  return requireNativeModule<NativeEngine>('MerlinEngine').setupImport(windowId, browser, profile, categories);
}

export async function openSetupImportTool(windowId: string, category: 'passwords' | 'bookmarks') {
  const reply = JSON.parse(await requireNativeModule<NativeEngine>('MerlinEngine')
    .call(windowId, 'setup.openImportTool', JSON.stringify({ category })));
  if (!reply.ok) throw new Error(reply.error || 'Merlin couldn’t open the file importer.');
}

// Every window's root runs in the same JavaScript runtime: one native
// subscription parses each event once and hands it to every window's
// listeners, instead of each listener parsing every event itself.
let hub: EngineEventHub | undefined;

/**
 * `onParse`, for timing traces: how long each event took to parse and check,
 * and its size. Each event is parsed once, whichever windows listen.
 */
export function connectEngine(windowId: string, onParse?: (ms: number, bytes: number) => void): EngineClient {
  // A missing engine is an integration error, never a reason to invent browser state.
  const native = requireNativeModule<NativeEngine>('MerlinEngine');
  hub ??= new EngineEventHub(listener => native.addListener('browserEvent', listener));
  const events = hub;
  const transport: Transport = {
    call: (id, method, args) => native.call(id, method, args),
    subscribe: listener => events.subscribe(windowId, listener, onParse),
  };
  return new EngineClient(windowId, transport);
}

export type PageViewProps = ViewProps & { windowId: string; tabId: string };
let Page: ComponentType<PageViewProps> | undefined;
/** A tab's web page, or the window's extension popup ("extension-popup"). */
export function PageView(props: PageViewProps) {
  Page ??= requireNativeViewManager<PageViewProps>('MerlinEngine', 'Page');
  return createElement(Page, props);
}
