import assert from 'node:assert/strict';
import Module from 'node:module';
import test from 'node:test';
import { EngineClient, type Snapshot } from '../platform/protocol';
import { shellPrefs, defaultShellPrefs } from './shellPrefs';
import { readSpaceCatalog, type Space } from './spaces';
import { createBrowserStore } from './store';

const disk = new Map<string, string>();

// The actual coordinator and preference codecs run here. Only AppKit's
// preference domain and WebKit's data store are replaced in this test process.
function replaceNativeModule(path: string, implementation: object) {
  const id = require.resolve(path);
  const replacement = new Module(id);
  replacement.exports = implementation;
  replacement.loaded = true;
  require.cache[id] = replacement;
}

replaceNativeModule('../platform/shell', {
  setPreference: async (key: string, value: string | null) => {
    if (value === null) disk.delete(key);
    else disk.set(key, value);
  },
});

test('cancel preserves both stores; after a failed WebKit wipe a restart can finish deletion', async t => {
  const removals: string[] = [];
  let webKitUnavailable = true;
  replaceNativeModule('../platform/webkit', {
    removeWebKitData: async (data: string) => {
      removals.push(data);
      if (webKitUnavailable) throw new Error('WebKit data is in use');
    },
  });
  const { createSpaces } = require('./spaceManager') as typeof import('./spaceManager');
  const { setFavouriteFolders, setSpaces } = require('./shellPrefsStorage') as typeof import('./shellPrefsStorage');
  const home: Space = { id: 'shome', name: 'Home', theme: null, icon: 'house' };
  const work: Space = { id: 'swork', name: 'Work', theme: null, icon: 'briefcase', data: 'Profile 1' };
  const catalog = () => readSpaceCatalog(disk.get('spaces') ?? null);
  const errors: string[] = [];
  const engine = new EngineClient('w', { call: async () => '', subscribe: () => () => {} });
  let canDelete = false;
  const request = t.mock.method(engine, 'request', async (method: string, args: { data: string }) => {
    assert.equal(method, 'spaces.deleteData');
    assert.equal(args.data, work.data);
    assert.equal(catalog().spaces.find(s => s.id === work.id)?.deleting, true);
    if (!canDelete) throw new Error('Space deletion was cancelled');
    return null;
  });
  function manager() {
    const store = createBrowserStore('w');
    const snapshot: Snapshot = { session: 'test', windowId: 'w', revision: 1, private: false,
      data: 'Default', activeTabId: null, tabs: [], downloads: [], prompt: null,
      appearance: { mode: 'system', accent: 'fern', reduceMotion: false }, modal: { mode: 'Normal', pending: '', message: '' } };
    store.setState({ engineSnapshot: snapshot, activeSpace: home.id });
    return createSpaces(store, engine, err => errors.push(String(err)));
  }
  await setSpaces([home, work], []);
  const folders = [
    { id: 'home', name: 'Home', members: ['https://a.test', 'https://b.test'] },
    { id: 'work', name: 'Work', members: ['Profile 1|https://a.test', 'Profile 1|https://b.test'] },
  ];
  await setFavouriteFolders(folders, null);
  const coordinator = manager();
  await coordinator.deleteSpace(work.id, null);
  assert.equal(request.mock.callCount(), 0);
  await coordinator.deleteSpace(work.id, work.data!);
  assert.deepEqual(catalog().spaces, [home, work]);
  assert.deepEqual(removals, []);
  assert.match(errors.at(-1)!, /cancelled/);
  canDelete = true;
  await coordinator.deleteSpace(work.id, work.data!);
  assert.match(errors.at(-1)!, /WebKit data is in use/);
  assert.equal(catalog().spaces[1].deleting, true);
  assert.deepEqual(JSON.parse(disk.get('favouriteFolders')!), folders);

  shellPrefs.setState({ ...defaultShellPrefs, ...catalog(), favouriteFolders: JSON.parse(disk.get('favouriteFolders')!) });
  webKitUnavailable = false;
  await manager().deleteSpace(work.id, work.data!);
  assert.deepEqual(catalog().spaces, [home]);
  assert.deepEqual(removals, ['Profile 1', 'Profile 1']);
  assert.deepEqual(JSON.parse(disk.get('favouriteFolders')!), [folders[0]]);
  assert.equal(request.mock.callCount(), 3);

});

test('private favourites and engine choices never write their sites to the preference domain', async () => {
  const { setFavouriteFolders, setSiteEngine } = require('./shellPrefsStorage') as typeof import('./shellPrefsStorage');
  const beforePrivate = new Map(disk);
  await setFavouriteFolders([{ id: 'private', name: 'Private', members: ['a', 'b'] }], 'Default');
  await setSiteEngine('https://private.test', 'webkit', 'Default');
  assert.deepEqual(disk, beforePrivate);
});
