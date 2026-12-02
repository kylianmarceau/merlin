import assert from 'node:assert/strict';
import { test } from 'node:test';
import { importFolder, placeImportedBar, type BookmarkRequests } from './importedBar';
import type { BookmarkItem } from './types';

type Node = { id: string; title: string; children?: Node[]; url?: string };

/** A bookmark model in memory, answering the shell's bookmark requests. */
function model(bar: Node[], other: Node[]) {
  const root: Node = { id: '', title: 'All bookmarks', children: [
    { id: '1', title: 'Bookmarks bar', children: bar }, { id: '2', title: 'Other bookmarks', children: other }] };
  const find = (id: string, node = root): Node | undefined =>
    node.id === id ? node : node.children?.map(child => find(id, child)).find(Boolean);
  const parentOf = (id: string, node = root): Node | undefined =>
    node.children?.some(child => child.id === id) ? node : node.children?.map(child => parentOf(id, child)).find(Boolean);
  const item = (node: Node): BookmarkItem => ({ id: node.id, title: node.title, folder: !!node.children, editable: true, url: node.url });
  const request: BookmarkRequests = {
    folder: async id => {
      const folder = find(id ?? '')!;
      return { path: [], items: folder.children!.map(item), folderId: folder.id };
    },
    move: async (id, parentId, index) => {
      const from = parentOf(id)!;
      const node = from.children!.find(child => child.id === id)!;
      from.children = from.children!.filter(child => child !== node);
      find(parentId)!.children!.splice(index, 0, node);
    },
    remove: async id => { const from = parentOf(id)!; from.children = from.children!.filter(child => child.id !== id); },
  };
  return { root, request, find };
}

const imported = () => [{ id: '10', title: importFolder('Dia'), children: [
  { id: '11', title: 'Bookmarks Bar', children: [{ id: '12', title: 'Docs', url: 'https://example.test/docs' },
    { id: '13', title: 'Work', children: [{ id: '14', title: 'Tracker', url: 'https://example.test/t' }] }] },
] }];

test('an imported bar moves onto an empty Bookmarks Bar and its emptied folders go', async () => {
  const { request, find } = model([], imported());
  assert.equal(await placeImportedBar(request, 'Dia'), 'bar');
  assert.deepEqual(find('1')!.children!.map(node => node.title), ['Docs', 'Work']);
  assert.equal(find('10'), undefined);
  assert.deepEqual(find('2')!.children, []);
});

test('a Bookmarks Bar that already has bookmarks is left alone', async () => {
  const { request, find } = model([{ id: '5', title: 'Mine', url: 'https://example.test/mine' }], imported());
  assert.equal(await placeImportedBar(request, 'Dia'), 'other');
  assert.deepEqual(find('1')!.children!.map(node => node.id), ['5']);
  assert.ok(find('11'));
});

test('the source folder stays when it holds more than its bar', async () => {
  const other = imported();
  other[0].children!.push({ id: '20', title: 'Bookmarks Menu', children: [{ id: '21', title: 'Menu item', url: 'https://example.test/m' }] });
  const { request, find } = model([], other);
  assert.equal(await placeImportedBar(request, 'Dia'), 'bar');
  assert.deepEqual(find('10')!.children!.map(node => node.title), ['Bookmarks Menu']);
});
