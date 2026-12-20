import test from 'node:test';
import assert from 'node:assert/strict';
await import('../src/picker/model.js');
const M = globalThis.LakomicsPickerModel;
test('only a new Arca Live post page may use the picker', () => {
  for (const url of ['https://arca.live/b/channel/write', 'https://arca.live/b/channel/write?category=a', 'https://arca.live/b/channel/write/']) assert.equal(M.isArcaWriteUrl(url), true, url);
  for (const url of ['https://arca.live/b/channel', 'https://arca.live/b/channel/123456', 'http://arca.live/b/channel/write', 'https://evil.test/b/channel/write', 'https://arca.live.evil.test/b/c/write', 'https://user@arca.live/b/c/write', 'not a url', '']) assert.equal(M.isArcaWriteUrl(url), false, url);
});

test('selection keeps click order and renumbers when one is removed', () => {
  const selection = M.createSelection();
  for (const id of ['c', 'a', 'b']) selection.toggle(id);
  assert.deepEqual(selection.ids(), ['c', 'a', 'b']);
  assert.equal(selection.numberOf('a'), 2);
  assert.equal(selection.toggle('c'), false);
  assert.deepEqual(selection.ids(), ['a', 'b']);
  assert.equal(selection.numberOf('a'), 1); assert.equal(selection.numberOf('b'), 2); assert.equal(selection.numberOf('c'), 0);
  assert.equal(selection.size, 2);
  selection.toggle('c'); assert.equal(selection.numberOf('c'), 3);
  selection.clear(); assert.equal(selection.size, 0);
});

test('jobs track per-image states, failures and the stop flag', () => {
  const jobs = M.createJobs();
  jobs.start(['a', 'b', 'c']);
  assert.deepEqual(jobs.rows().map(r => r.state), ['wait', 'wait', 'wait']);
  jobs.set('a', 'up'); assert.equal(jobs.running(), true);
  jobs.set('a', 'ok'); jobs.set('b', 'bad', 'timeout');
  assert.deepEqual(jobs.counts(), { done: 2, total: 3, failed: 1, ok: 1 });
  assert.deepEqual(jobs.failed(), ['b']);
  assert.equal(jobs.pending(), true);
  jobs.stop(); assert.equal(jobs.stopped, true);
  jobs.start(['b']); assert.equal(jobs.stopped, false);
});

test('bytes survive the base64 hop through the extension messages', () => {
  const bytes = Uint8Array.from({ length: 70000 }, (_, i) => i % 251);
  assert.deepEqual(M.fromBase64(M.toBase64(bytes)), bytes);
});

// ---- characters and groups -----------------------------------------------------------------
const SERIES_FOLDERS = M.cleanFolders([
  { id: 'root', parentId: null, name: '캐릭터', path: ['캐릭터'], imageCount: 0, imageCountWithDescendants: 90 },
  { id: 'ser', parentId: 'root', name: '리버스', path: ['캐릭터', '리버스'], imageCount: 5, imageCountWithDescendants: 90 },
  { id: 'sub', parentId: 'ser', name: '기계', path: ['캐릭터', '리버스', '기계'], imageCount: 4, imageCountWithDescendants: 4 },
  { id: 'other', parentId: null, name: '풍경', path: ['풍경'], imageCount: 3, imageCountWithDescendants: 3 },
]);
const PEOPLE = M.cleanCharacters([
  { kind: 'group', id: 'g1', name: '라플라스', seriesId: 'ser', seriesPath: ['캐릭터', '리버스'], groupId: null, imageCount: 30 },
  { kind: 'character', id: 'c1', name: '라플라스 A', seriesId: 'ser', seriesPath: ['캐릭터', '리버스'], groupId: 'g1', imageCount: 20 },
  { kind: 'character', id: 'c2', name: '아로나', seriesId: 'ser', seriesPath: ['캐릭터', '리버스'], groupId: null, imageCount: 8 },
  { kind: 'character', id: 'c3', name: '낯선 이', seriesId: 'gone', seriesPath: [], groupId: null, imageCount: 1 },
  { kind: 'character', id: 'c1', name: '중복', seriesId: 'ser', seriesPath: [], groupId: null, imageCount: 1 },
  { kind: 'series', id: 'c9', name: 'x', seriesId: 'ser' },
  { kind: 'character', id: 'bad id', name: 'x', seriesId: 'ser' },
  { kind: 'character', id: 'c4', name: ' ', seriesId: 'ser' },
]);

test('characters from the PC are cleaned like folders (kind, ids, names, counts)', () => {
  assert.deepEqual(PEOPLE.map(e => `${e.kind}:${e.id}`), ['group:g1', 'character:c1', 'character:c2', 'character:c3']);
  assert.equal(PEOPLE[1].groupId, 'g1'); assert.equal(PEOPLE[0].groupId, null);
  assert.deepEqual(M.cleanCharacters(undefined), []); assert.deepEqual(M.cleanCharacters('x'), []);
  assert.deepEqual(M.cleanScope({ kind: 'group', id: 'g1', extra: 1 }), { kind: 'group', id: 'g1' });
  assert.equal(M.cleanScope({ kind: 'series', id: 'g1' }), null); assert.equal(M.cleanScope({ kind: 'group', id: '../x' }), null); assert.equal(M.cleanScope(null), null);
  assert.equal(M.mapFailure({ status: 404, code: 'pickerScopeNotFound' }), 'scopeGone');
});

test('popover search is flat, matches names only and keeps path hints and counts', () => {
  const found = M.treeRows(SERIES_FOLDERS, PEOPLE, { query: '라플라스' });
  assert.deepEqual(found.map(r => `${r.kind}:${r.entry.id}@${r.depth}`), ['group:g1@0', 'character:c1@0']);
  assert.ok(found.every(r => !r.hasChildren && !r.open && !r.ancestorOnly));
  assert.deepEqual(found[0].match, [0, 4]);
  assert.deepEqual(found.map(r => r.secondary), ['캐릭터 › 리버스', '캐릭터 › 리버스']);
  assert.deepEqual(found.map(r => r.entry.imageCount), [30, 20]);
  assert.deepEqual(M.treeRows(SERIES_FOLDERS, PEOPLE, { query: 'a' }).map(r => r.entry.id), ['c1']);
  const loose = M.treeRows(SERIES_FOLDERS, PEOPLE, { query: '아로나' });
  assert.deepEqual(loose.map(r => r.entry.id), ['c2']);
  assert.equal(loose[0].secondary, '캐릭터 › 리버스');
  const folder = M.treeRows(SERIES_FOLDERS, PEOPLE, { query: '기계' });
  assert.deepEqual(folder.map(r => r.entry.id), ['sub']);
  assert.equal(folder[0].secondary, '캐릭터 › 리버스');
  assert.deepEqual(M.treeRows(SERIES_FOLDERS, PEOPLE, { query: '없는 이름' }), []);
});

test('same-named search results keep their distinct paths and counts', () => {
  const folders = M.cleanFolders([
    { id: 'a', name: 'First', path: ['First'] },
    { id: 'b', name: 'Second', path: ['Second'] },
  ]);
  const characters = M.cleanCharacters([
    { kind: 'character', id: 'one', name: '린네', seriesId: 'a', seriesPath: ['First'], imageCount: 51 },
    { kind: 'character', id: 'two', name: '린네', seriesId: 'b', seriesPath: ['Second'], imageCount: 12 },
  ]);
  assert.deepEqual(M.treeRows(folders, characters, { query: '린네' }).map(row =>
    [row.entry.id, row.depth, row.secondary, row.entry.imageCount]),
    [['one', 0, 'First', 51], ['two', 0, 'Second', 12]]);
});
