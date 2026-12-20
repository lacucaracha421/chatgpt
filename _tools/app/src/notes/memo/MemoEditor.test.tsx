import { useState } from 'react';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { MemoEditor, type MemoEditorProps } from './MemoEditor';
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); });
function surface(body: string, options: Partial<MemoEditorProps> = {}) {
  const changes = vi.fn();
  function Harness() {
    const [value, setValue] = useState(body);
    return <div data-testid="memo-pane" style={{ overflowY: 'auto' }}><div data-testid="body">{value}</div><MemoEditor noteId="one" body={value} {...options} onChange={(next, structural) => { changes(next, structural); setValue(next); }}/></div>;
  }
  render(<Harness/>); return changes;
}
const rows = () => screen.getAllByRole('textbox', { name: '메모 본문' }) as HTMLTextAreaElement[];
const texts = () => rows().map(row => row.value);
const body = () => screen.getByTestId('body').textContent;
function dragRects() {
  const sections = [...document.querySelectorAll<HTMLElement>('[data-memo-section]')];
  sections.forEach((section, index) => vi.spyOn(section, 'getBoundingClientRect').mockReturnValue({
    top: 100 + index * 120, bottom: 200 + index * 120, height: 100, left: 0, right: 500, width: 500, x: 0, y: 100 + index * 120, toJSON: () => ({}),
  }));
  return sections.map(section => section.querySelector<HTMLElement>('.memo-section-head')!);
}
const mouse = { pointerType: 'mouse', pointerId: 1, button: 0, clientX: 20, clientY: 110 };
it.each(['text', 'todo'] as const)('reorders %s sections after 4px, previews without saves, and persists once on drop', mode => {
  const line = mode === 'todo' ? '- [ ] ' : '';
  const changes = surface(`${line}top\n## A\n${line}a\n## B\n${line}b\n## C\n${line}c`);
  const heads = dragRects(); const untouched = rows()[1]!;
  fireEvent.pointerDown(heads[0]!, mouse);
  fireEvent.pointerMove(window, { ...mouse, clientY: 113 });
  expect(document.querySelector('.memo-section--dragging')).toBeNull();
  fireEvent.pointerMove(window, { ...mouse, clientY: 114 });
  expect(heads[0]!.closest('section')).toHaveClass('memo-section--dragging');
  fireEvent.pointerMove(window, { ...mouse, clientY: 390 });
  expect(document.querySelector('.memo-section-drop')).toBeInTheDocument();
  expect(heads[1]!.closest('section')!.style.transform).toBe('translateY(-120px)');
  expect(changes).not.toHaveBeenCalled();
  fireEvent.pointerUp(window, { ...mouse, clientY: 390 });
  expect(changes).toHaveBeenCalledExactlyOnceWith(`${line}top\n## B\n${line}b\n## C\n${line}c\n## A\n${line}a`, true);
  expect(screen.getAllByRole('heading').map(head => head.textContent)).toEqual(['B', 'C', 'A']);
  expect(rows()[3]).toBe(untouched);
  expect(document.querySelector('.memo-section-drop')).toBeNull();
});
it('cancels an active drag with Escape or pointercancel without saving', () => {
  const changes = surface('## A\na\n## B\nb'); const heads = dragRects();
  for (const cancel of ['escape', 'pointercancel']) {
    fireEvent.pointerDown(heads[0]!, mouse);
    fireEvent.pointerMove(window, { ...mouse, clientY: 280 });
    if (cancel === 'escape') fireEvent.keyDown(window, { key: 'Escape' });
    else fireEvent.pointerCancel(window, mouse);
    fireEvent.pointerUp(window, mouse);
    expect(document.querySelector('.memo-section--dragging')).toBeNull();
  }
  expect(changes).not.toHaveBeenCalled(); expect(body()).toBe('## A\na\n## B\nb');
});
it('removes/joins with Backspace and never merges the first item into a heading', () => {
  surface('## A\n- [ ] first\n- [ ]\n- [ ] next\n## B\n- [ ] last');
  const empty = rows()[1]!; empty.focus(); empty.setSelectionRange(0, 0);
  fireEvent.keyDown(empty, { key: 'Backspace' });
  expect(texts()).toEqual(['first', 'next', 'last']); expect(rows()[0]).toHaveFocus(); expect(rows()[0]!.selectionStart).toBe(5);
  const next = rows()[1]!; next.focus(); next.setSelectionRange(0, 0); fireEvent.keyDown(next, { key: 'Backspace' });
  expect(texts()).toEqual(['firstnext', 'last']); expect(rows()[0]!.selectionStart).toBe(5);
  rows()[1]!.focus(); rows()[1]!.setSelectionRange(0, 0); fireEvent.keyDown(rows()[1]!, { key: 'Backspace' });
  expect(body()).toBe('## A\n- [ ] firstnext\n## B\n- [ ] last');
});
it('moves todo items between sections and the untitled top without creating sections', async () => {
  surface('- [ ] top\n## A\n- [ ] a\n## B\n- [ ] b');
  await userEvent.click(screen.getAllByRole('button', { name: '다른 섹션으로 옮기기' })[1]!);
  expect(await screen.findByRole('menuitem', { name: '제목 없음' })).toBeInTheDocument();
  expect(screen.queryByRole('menuitem', { name: '섹션으로 만들기' })).toBeNull();
  await userEvent.click(screen.getByRole('menuitem', { name: 'B' }));
  expect(body()).toBe('- [ ] top\n## A\n## B\n- [ ] b\n- [ ] a');
});
it('splits multiline paste, retaining task states and treating pasted headings as plain items', () => {
  surface('- [ ] ab\n- [ ] untouched');
  const untouched = rows()[1]!; rows()[0]!.setSelectionRange(1, 1);
  fireEvent.paste(rows()[0]!, { clipboardData: { getData: () => 'one\n* [X] two\n## title' } });
  expect(body()).toBe('- [ ] aone\n- [x] two\n- [ ] ## titleb\n- [ ] untouched');
  expect(texts()).toEqual(['aone', '## titleb', 'untouched']); expect(rows()[2]).toBe(untouched);
  expect(rows()[1]).toHaveFocus();
});
it('ignores composition keys and save echoes until composition commits without remounting', () => {
  const changes = vi.fn();
  const view = render(<MemoEditor noteId="one" body={'## A\n한\n## B\nother'} onChange={changes}/>);
  const area = rows()[0]!; area.focus();
  fireEvent.compositionStart(area); fireEvent.change(area, { target: { value: '한국' } });
  for (const key of ['Enter', 'Backspace', 'ArrowUp', 'ArrowDown']) fireEvent.keyDown(area, { key, isComposing: true });
  fireEvent.keyDown(area, { key: 'Enter', keyCode: 229 }); expect(changes).not.toHaveBeenCalled();
  view.rerender(<MemoEditor noteId="one" body={'## A\n한\n## B\nother updated'} onChange={changes}/>);
  expect(rows()[0]).toBe(area); expect(area.value).toBe('한국');
  fireEvent.compositionEnd(area); expect(changes).toHaveBeenCalledWith('## A\n한국\n## B\nother updated', false);
});
it('renames, moves and confirms deletion of sections', async () => {
  surface('## A\na\n## B\nb');
  await userEvent.click(screen.getByRole('button', { name: 'B 더보기' })); await userEvent.click(await screen.findByRole('menuitem', { name: '이름 바꾸기' }));
  const rename = screen.getByRole('textbox', { name: '섹션 이름' }); fireEvent.change(rename, { target: { value: 'renamed' } }); fireEvent.keyDown(rename, { key: 'Enter' });
  expect(body()).toBe('## A\na\n## renamed\nb');
  await userEvent.click(screen.getByRole('button', { name: 'renamed 더보기' })); await userEvent.click(await screen.findByRole('menuitem', { name: '위로' }));
  expect(body()).toBe('## renamed\nb\n## A\na');
  await userEvent.click(screen.getByRole('button', { name: 'renamed 더보기' })); await userEvent.click(await screen.findByRole('menuitem', { name: '섹션 삭제' }));
  expect(screen.getByRole('dialog', { name: '섹션 삭제' })).toBeInTheDocument(); expect(body()).not.toBe('');
  await userEvent.click(screen.getByRole('button', { name: '삭제' })); expect(body()).toBe('## A\na');
});
it('restores a rejected draft without replacing its textarea node', () => {
  render(<MemoEditor noteId="one" body="valid" onChange={() => false}/>);
  const area = rows()[0]!; fireEvent.change(area, { target: { value: 'rejected' } });
  expect(rows()[0]).toBe(area); expect(area.value).toBe('valid');
});

it('replaces fields between notes so an unfinished composition cannot enter the next note', () => {
  const changes = vi.fn();
  const view = render(<MemoEditor noteId="first" body="original" onChange={changes}/>);
  const area = rows()[0]!; fireEvent.compositionStart(area); fireEvent.change(area, { target: { value: '조합' } });
  view.rerender(<MemoEditor noteId="second" body="next" onChange={changes}/>);
  expect(rows()[0]).not.toBe(area); expect(rows()[0]).toHaveValue('next'); expect(rows()[0]).toHaveFocus();
  fireEvent.compositionEnd(area); expect(changes).not.toHaveBeenCalled();
});

it('keeps a composing section name mounted after blur and commits only after compositionend', async () => {
  const changes = surface('## A\nbody');
  await userEvent.click(screen.getByRole('button', { name: 'A 더보기' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: '이름 바꾸기' }));
  const name = screen.getByRole('textbox', { name: '섹션 이름' });
  fireEvent.compositionStart(name);
  fireEvent.input(name, { target: { value: 'ㅎ' }, isComposing: true });
  fireEvent.keyDown(name, { key: 'Enter' });
  await userEvent.click(rows()[0]!);
  expect(screen.getByRole('textbox', { name: '섹션 이름' })).toBe(name);
  expect(changes).not.toHaveBeenCalled();
  fireEvent.input(name, { target: { value: '한' }, isComposing: true });
  fireEvent.compositionEnd(name, { data: '한' });
  expect(body()).toBe('## 한\nbody');
  expect(screen.queryByRole('textbox', { name: '섹션 이름' })).not.toBeInTheDocument();
});

it('lets the tablet back gesture close its own menu before the note', async () => {
  const backRef: { current: (() => boolean) | null } = { current: null };
  render(<MemoEditor noteId="n" body={'## A\n- [ ] 우유\n## B\n- [ ] 계란'} touch onChange={() => true} backRef={backRef} />);
  expect(backRef.current?.()).toBe(false);
  fireEvent.contextMenu(screen.getAllByRole('textbox')[0]!.closest('.memo-item')!);
  expect(await screen.findByRole('menuitem', { name: 'B' })).toBeInTheDocument();
  let handled = false;
  act(() => { handled = backRef.current?.() ?? false; });
  expect(handled).toBe(true);
  await waitFor(() => expect(screen.queryByRole('menuitem', { name: 'B' })).toBeNull());
  expect(backRef.current?.()).toBe(false);
});

it('preserves whole pasted text, task markup and fences in one body', async () => {
  const changes = surface('original');
  const area = rows()[0]!; area.select();
  await userEvent.paste('first\n# x\n```\n## code\n```\n- [x] literal\n');
  expect(rows()).toHaveLength(1);
  expect(area.value).toBe('first\n# x\n```\n## code\n```\n- [x] literal\n');
  expect(body()).toBe('first\n\\# x\n```\n## code\n```\n- [x] literal\n');
  expect(changes).toHaveBeenCalledExactlyOnceWith(body(), false);
});
it('returns to the whole memo when deletion leaves fewer than two section chips', async () => {
  surface('top\n## A\na\n## B\nb');
  await userEvent.click(within(screen.getByLabelText('메모 섹션')).getByRole('button', { name: 'A' }));
  await userEvent.click(screen.getByRole('button', { name: 'A 더보기' }));
  expect(screen.queryByRole('menuitem', { name: '섹션 풀기' })).toBeNull();
  await userEvent.click(await screen.findByRole('menuitem', { name: '섹션 삭제' }));
  await userEvent.click(screen.getByRole('button', { name: '삭제' }));
  expect(screen.queryByLabelText('메모 섹션')).toBeNull(); expect(texts()).toEqual(['top', 'b']);
});

it('preserves the existing fence rule and leaves the body untouched if a section would be inside an open fence', async () => {
  const changes = surface('```\n# code');
  await userEvent.click(screen.getByRole('button', { name: '섹션 추가' }));
  expect(changes).not.toHaveBeenCalled(); expect(body()).toBe('```\n# code');
  expect(screen.getByRole('status')).toHaveTextContent('코드 블록을 닫은 뒤');
});
