// Check Korean product strings in the PC app and its native editor.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const editor = join(root, '_tools/app/src-tauri/src/library/home_editor');
const nouns = new Set(['필요', '좋아요', '주요', '개요', '중요', '요요']);
const retired = new Map([
  ['기존 Lakomics', '현재 화면에서 할 수 있는 동작 안내'],
  ['자동 인식 결과 확인', '자동 분류 확인'],
  ['보류 후보', '추가 후보'],
  ['위치 틀림', '위치만 틀림'],
  ['미등록으로 이동', '미등록으로 옮기기'],
  ['미매칭 보관처', '기본 보관 폴더'],
  ['새로 고침', '새로고침'],
  ['다시 불러오기', '다시 시도 / 새로고침'],
  ['검색 결과가 없', '검색 결과 없음'],
  ['태그 제거', '태그 빼기'],
  ['좋아요 취소', '좋아요'],
  ['유사 검토', '유사 이미지 검토'],
]);

function* sources(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== 'tests' && entry.name !== 'target') yield* sources(path);
    } else if (/\.(rs|slint)$/.test(entry.name) && !/(_check|_tests|^tests|^scenario|^bench)\.rs$/.test(entry.name)) {
      yield path;
    }
  }
}

function issue(value) {
  for (const [old, replacement] of retired) {
    if (value.includes(old)) return old + ' → ' + replacement;
  }
  if (/^휴지통으로 (이동|보내기)$/.test(value)) return '휴지통으로';
  for (const [word] of value.matchAll(/[가-힣]+요(?![가-힣])/gu)) {
    if (!nouns.has(word) || value.includes('게 좋아요.')) return '해요체 표현 ' + word;
  }
}

let scanned = 0;
let errors = 0;
for (const file of [
  ...sources(join(root, 'desktop/src')),
  ...sources(join(root, 'desktop/crates')),
  editor + '.rs',
  ...sources(editor),
]) {
  const lines = readFileSync(file, 'utf8').split(/\r?\n/);
  for (const [index, line] of lines.entries()) {
    if (/^\s*\/\//.test(line)) continue;
    for (const [, value] of line.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
      if (!/[가-힣]/.test(value)) continue;
      scanned++;
      const reason = issue(value);
      if (!reason) continue;
      console.error('%s:%d: %s (%s)', relative(root, file), index + 1, reason, value);
      errors++;
    }
  }
}
console.log('Korean UI literals: %d scanned, %d flagged', scanned, errors);
if (errors || !scanned) process.exitCode = 1;
