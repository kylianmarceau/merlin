// Bringing another browser's data into Merlin during setup.
import { importSetupProfile, type SetupImportResult } from './setupHost';
export type { BookmarkPlace } from './importedBar';
import { placeImportedBar, type BookmarkPlace, type BookmarkRequests } from './importedBar';

/**
 * Imports the chosen categories. When Merlin's own Bookmarks Bar is still
 * empty, the source's bar moves onto it, as Chrome does on a first import,
 * so the bookmarks people use most appear in the sidebar and the bar.
 */
export async function importBrowserData(windowId: string, browser: { id: string; name: string }, profile: string,
  categories: string[], bookmarks: BookmarkRequests): Promise<{ results: SetupImportResult[]; place?: BookmarkPlace }> {
  const results = await importSetupProfile(windowId, browser.id, profile, categories);
  const imported = results.some(result => result.category === 'bookmarks' && !result.error && (result.found ?? result.count) > 0);
  if (!imported) return { results };
  const place = await placeImportedBar(bookmarks, browser.name).catch((): BookmarkPlace => 'other');
  return { results, place };
}
