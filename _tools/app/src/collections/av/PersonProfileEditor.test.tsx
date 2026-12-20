import {fireEvent, render, screen, waitFor, cleanup} from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
import { PersonProfileEditor } from './PersonProfileEditor';
import {profileExpected, type ProfilePerson} from './personProfileFields';
const person:ProfilePerson={displayName:'한국 이름',nameJa:'日本名',stashdbId:'s',stashdbProfile:{heightCm:160,bandIn:32,waistIn:24,hipIn:34},profile:{heightCm:160,bandIn:32,waistIn:24,hipIn:34},profileOverrides:{}};
afterEach(cleanup);
it('sends only touched fields and snaps cm to the integer-inch storage value', async()=>{
  const save=vi.fn().mockResolvedValue(undefined);
  render(<PersonProfileEditor person={person} onClose={()=>{}} onSave={save}/>);
  fireEvent.change(screen.getByLabelText('B (cm)'),{target:{value:'84'}});fireEvent.blur(screen.getByLabelText('B (cm)'));
  expect(screen.getByLabelText('B (cm)')).toHaveValue('84');
  fireEvent.change(screen.getByLabelText('키 (cm)'),{target:{value:''}});
  fireEvent.click(screen.getByText('저장'));
  await waitFor(()=>expect(save).toHaveBeenCalledWith({bandIn:33,heightCm:null},profileExpected(person,{bandIn:33,heightCm:null})));
});
it('keeps explicit empty values and hides source/reset affordances without a StashDB link',()=>{
 render(<PersonProfileEditor person={{...person,stashdbId:null,profileOverrides:{heightCm:null},profile:{heightCm:null}}} onClose={()=>{}} onSave={vi.fn()}/>);
 expect(screen.queryByText('직접 입력')).toBeNull();expect(screen.queryByText('되돌리기')).toBeNull();expect(screen.getAllByText('비움').length).toBeGreaterThan(0);
});
it('validates calendar dates and https URLs without dropping the draft',async()=>{
 const save=vi.fn();render(<PersonProfileEditor person={person} onClose={()=>{}} onSave={save}/>);
 fireEvent.change(screen.getByLabelText('출생 연도'),{target:{value:'2001'}});fireEvent.change(screen.getByLabelText('출생 월'),{target:{value:'02'}});fireEvent.change(screen.getByLabelText('출생 일'),{target:{value:'30'}});
 fireEvent.click(screen.getByText('저장'));await screen.findByRole('alert');expect(save).not.toHaveBeenCalled();expect(screen.getByLabelText('출생 일')).toHaveValue('30');
});
it('retains a dirty draft when closing and validates a manual http link',async()=>{
 const save=vi.fn(),close=vi.fn();render(<PersonProfileEditor person={person} onClose={close} onSave={save}/>);
 fireEvent.click(screen.getByText('링크 추가'));fireEvent.change(screen.getByLabelText('링크 1 URL'),{target:{value:'http://example.com'}});
 expect(screen.getByLabelText('링크 1 URL')).toHaveAttribute('aria-invalid','true');fireEvent.click(screen.getByText('취소'));expect(screen.getByRole('dialog',{name:'편집한 내용을 버릴까요?'})).toBeVisible();expect(close).not.toHaveBeenCalled();
 fireEvent.click(screen.getByText('계속 편집'));expect(screen.getByLabelText('링크 1 URL')).toHaveValue('http://example.com');fireEvent.click(screen.getByText('저장'));expect(save).not.toHaveBeenCalled();
});
it('never rounds an untouched legacy float into manual ownership when its displayed cm is re-entered',async()=>{
 const save=vi.fn(),close=vi.fn();render(<PersonProfileEditor person={{...person,profile:{...person.profile,bandIn:32.2},stashdbProfile:{...person.stashdbProfile,bandIn:32.2}}} onClose={close} onSave={save}/>);
 fireEvent.change(screen.getByLabelText('B (cm)'),{target:{value:'82'}});fireEvent.click(screen.getByText('저장'));await waitFor(()=>expect(close).toHaveBeenCalled());expect(save).not.toHaveBeenCalled();
});

it('freezes opening tokens across an incoming value and reloads only by request',async()=>{
 const save=vi.fn().mockResolvedValue(undefined);const props={onClose:()=>{},onSave:save};
 const {rerender}=render(<PersonProfileEditor person={person} {...props}/>);
 fireEvent.change(screen.getByLabelText('키 (cm)'),{target:{value:'170'}});
 const newer={...person,profile:{...person.profile,heightCm:180},profileOverrides:{heightCm:180}};
 rerender(<PersonProfileEditor person={newer} {...props}/>);
 expect(screen.getByRole('status')).toHaveTextContent('다른 기기에서 바뀌었어요');expect(screen.getByLabelText('키 (cm)')).toHaveValue('170');
 fireEvent.click(screen.getByText('저장'));await waitFor(()=>expect(save).toHaveBeenCalledWith({heightCm:170},{heightCm:{value:160,overridden:false}}));
 fireEvent.click(screen.getByText('새로 불러오기'));expect(screen.getByLabelText('키 (cm)')).toHaveValue('180');expect(screen.queryByRole('status')).toBeNull();
});
