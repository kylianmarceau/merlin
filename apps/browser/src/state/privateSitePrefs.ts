// A private browsing session lasts until its originating profile's last private
// window closes. These site-specific choices live only in the shell process.
import type { Snapshot } from '../platform/protocol';
import type { ShellPrefs } from './shellPrefs';

export type SitePrefs = Pick<ShellPrefs, 'favouriteFolders' | 'siteEngines'>;
export type PrivateSitePrefs = Record<string, Partial<SitePrefs>>;
const empty: SitePrefs = { favouriteFolders: [], siteEngines: {} };

export function privateSession(snapshot: Pick<Snapshot, 'private' | 'privateData' | 'windowId'> | null) {
  if (!snapshot?.private) return null;
  return snapshot.privateData || snapshot.windowId;
}

export function sitePrefs(prefs: ShellPrefs, session: string | null): SitePrefs {
  if (!session) return prefs;
  const choices = prefs.privateSessions[session];
  // Existing routing preferences keep working in private windows. Editing or
  // forgetting them creates a session-local copy; it never changes disk.
  return {
    siteEngines: choices?.siteEngines ?? prefs.siteEngines,
    favouriteFolders: choices?.favouriteFolders ?? empty.favouriteFolders,
  };
}

export function changePrivateSitePrefs(sessions: PrivateSitePrefs, session: string, change: Partial<SitePrefs>): PrivateSitePrefs {
  return { ...sessions, [session]: { ...sessions[session], ...change } };
}

export class PrivateSessionWindows {
  private windows = new Map<string, string>();

  open(window: string, session: string) {
    this.windows.set(window, session);
  }

  /** The session to discard when this was its last window. */
  close(window: string) {
    const session = this.windows.get(window);
    this.windows.delete(window);
    return session && !Array.from(this.windows.values()).includes(session) ? session : null;
  }
}
