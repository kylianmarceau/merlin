// Where a browser import's bookmarks end up. Kept apart from the native import so it can be tested.
import type { BookmarkView } from './types';

type Folder = (folderId?: string) => Promise<BookmarkView>;
type Move = (id: string, parentId: string, index: number) => Promise<unknown>;
type Remove = (id: string) => Promise<unknown>;
export type BookmarkRequests = { folder: Folder; move: Move; remove: Remove };

/** Where imported bookmarks ended up, for the result line. */
export type BookmarkPlace = 'bar' | 'other';

/** The folder the importer files a source's bookmarks under, and its bar inside it (SetupImport.swift). */
export const importFolder = (browser: string) => 'Imported from ' + browser;
const sourceBar = 'Bookmarks Bar';

export async function placeImportedBar(request: BookmarkRequests, browser: string): Promise<BookmarkPlace> {
  // The root lists the Bookmarks Bar first, then Other Bookmarks.
  const [bar, other] = (await request.folder()).items.filter(item => item.folder);
  if (!bar || !other) return 'other';
  if ((await request.folder(bar.id)).items.length) return 'other';
  const folder = (await request.folder(other.id)).items.find(item => item.folder && item.title === importFolder(browser));
  if (!folder) return 'other';
  const inside = await request.folder(folder.id);
  const sourceBarFolder = inside.items.find(item => item.folder && item.title === sourceBar);
  if (!sourceBarFolder) return 'other';
  const items = (await request.folder(sourceBarFolder.id)).items;
  for (const [index, item] of items.entries()) await request.move(item.id, bar.id, index);
  await request.remove(sourceBarFolder.id);
  if (inside.items.length === 1) await request.remove(folder.id);
  return 'bar';
}
