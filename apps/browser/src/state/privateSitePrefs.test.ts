import assert from 'node:assert/strict';
import test from 'node:test';
import { changePrivateSitePrefs, privateSession, PrivateSessionWindows, sitePrefs } from './privateSitePrefs';
import { defaultShellPrefs } from './shellPrefs';

test('Private folder and engine changes belong to their originating profile only', () => {
  const folder = { id: 'f', name: 'Private', members: ['https://a.test', 'https://b.test'] };
  const sessions = changePrivateSitePrefs({}, 'Profile 1', { favouriteFolders: [folder] });
  const prefs = { ...defaultShellPrefs, privateSessions: changePrivateSitePrefs(sessions, 'Profile 1', {
    siteEngines: { 'https://a.test': 'webkit' },
  }) };
  assert.deepEqual(sitePrefs(prefs, 'Profile 1'), { favouriteFolders: [folder], siteEngines: { 'https://a.test': 'webkit' } });
  assert.deepEqual(sitePrefs(prefs, 'Default'), { favouriteFolders: [], siteEngines: {} });
  assert.deepEqual(sitePrefs(prefs, null).favouriteFolders, []);
  assert.deepEqual(sitePrefs(prefs, null).siteEngines, {});
});

test('Private choices end with the last window from the same profile', () => {
  const windows = new PrivateSessionWindows();
  windows.open('a', 'Profile 1');
  windows.open('b', 'Profile 1');
  windows.open('c', 'Default');
  assert.equal(windows.close('a'), null);
  assert.equal(windows.close('c'), 'Default');
  assert.equal(windows.close('b'), 'Profile 1');
  assert.equal(privateSession({ private: true, windowId: 'a' }), 'a');
  assert.equal(privateSession({ private: true, windowId: 'a', privateData: 'Profile 1' }), 'Profile 1');
  assert.equal(privateSession({ private: false, windowId: 'a' }), null);
});

test('private sessions inherit routing until a local change, independently of folders', () => {
  const site = 'https://video.test';
  const prefs = { ...defaultShellPrefs, siteEngines: { [site]: 'webkit' as const },
    privateSessions: changePrivateSitePrefs({}, 'Default', { favouriteFolders: [] }) };
  assert.equal(sitePrefs(prefs, 'Default').siteEngines[site], 'webkit');
  const edited = { ...prefs, privateSessions: changePrivateSitePrefs(prefs.privateSessions, 'Default', { siteEngines: {} }) };
  assert.equal(sitePrefs(edited, 'Default').siteEngines[site], undefined);
  assert.equal(sitePrefs(edited, 'Profile 1').siteEngines[site], 'webkit');
  assert.equal(sitePrefs(edited, null).siteEngines[site], 'webkit');
});
