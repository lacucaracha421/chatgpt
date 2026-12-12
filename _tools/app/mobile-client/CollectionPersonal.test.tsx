import {workImageLoads} from './workImageLoads.test-helper';
import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import {setOutboxConnection} from './outboxConnection';
const CONNECTION='https://a.example';
import type {CollectionDetail, CollectionPage} from './collectionModel';

const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',async()=>{
  const actual=await vi.importActual<typeof import('./transport')>('./transport');
  return {...actual,api:mocks.api,native:mocks.native};
});
vi.mock('./media',()=>({mediaTicket:vi.fn()}));
import {ApiError} from './transport';
import {Collections} from './Collections';
import {CollectionPersonal, type PersonalEdits} from './CollectionPersonal';
import {readCollectionEdit, readCollectionEdits} from './collectionEditOutbox';

const LIBRARY='e'.repeat(32);
const base:CollectionDetail={id:'w',name:'밤의 도서관',type:'manga',showcase:false,myScore:3,description:'PC 메모',overview:'provider',volumes:[],artworks:[]};
let item:CollectionDetail, revision:string, capable:boolean, recordCapable:boolean, command:(body:Record<string,unknown>)=>unknown;
const page=():CollectionPage=>({ready:true,filterVersion:1,revision,publishedAt:null,items:[item],nextCursor:null});
const commands=()=>mocks.api.mock.calls.filter(([path])=>path==='/v1/collections/personal-edits').map(([, ,body])=>body as Record<string,unknown>);

beforeEach(()=>{setOutboxConnection(CONNECTION);
  // These detail tests use an explicit grid; the default shelf picks on the first tap.
  localStorage.clear();for(const kind of ['game','manga','movie','av'])localStorage.setItem(`lakomics.mobile.collectionView.${kind}.v1`,JSON.stringify({layout:'grid',perRow:4}));mocks.api.mockReset();mocks.native.mockReset();
  item={...base};revision='r1';capable=true;recordCapable=true;
  command=body=>{
    // A tiny server: apply, bump the revision, answer with a receipt.
    const key=body.field==='memo'?'description':body.field as 'myScore'|'showcase'|'status'|'ownedPlatform';
    item={...item,[key]:body.value};revision='r2';
    return {version:1,operationId:body.operationId,collectionId:body.collectionId,field:body.field,value:body.value,sequence:1,revision,changed:true};
  };
  mocks.api.mockImplementation(async(path:string,_signal:unknown,body?:Record<string,unknown>)=>{
    if(path==='/v1/collections/status')return capable?{revision,capabilities:{collectionPersonalEdit:true,collectionTrackingEdit:true,collectionRecordEdit:recordCapable},libraryId:LIBRARY}:{revision,capabilities:{collectionPersonalEdit:false}};
    if(path==='/v1/collections/personal-edits'){const reply=command(body!);if(reply instanceof Error)throw reply;return reply;}
    if(path.startsWith('/v1/collections?'))return page();
    // These tests do not exercise provider binding; answer like a server without it.
    if(path.startsWith('/v1/collections/bindings/'))throw new ApiError('x',404,{detail:'Not Found'});
    return {revision,item};
  });
  mocks.native.mockResolvedValue({url:'https://example.invalid/cover',expires_in:300});
});
afterEach(()=>{cleanup();vi.restoreAllMocks();});

async function openDetail(){
  render(<Collections active paused={false} backRef={{current:null}}/>);
  fireEvent.click(await screen.findByText(base.name));
  await screen.findByRole('region',{name:'내 기록'});
}
const personal=()=>screen.getByRole('region',{name:'내 기록'});
const memoSection=()=>screen.getByRole('region',{name:'내 메모'});
/** Showcase and 신간 알림 sit in the detail's top bar. */
const actions=()=>screen.getByRole('group',{name:'작품 동작'});

it('edits my rating from the sheet and shows the confirmed value',async()=>{
  await openDetail();
  const row=await within(personal()).findByRole('button',{name:/내 별점 ★ 3.0 \/ 5/});
  fireEvent.click(row);
  const sheet=await screen.findByRole('dialog',{name:'내 별점'});
  expect(within(sheet).getByRole('radio',{name:'미평가'})).toBeTruthy();
  expect(within(sheet).getAllByRole('radio')).toHaveLength(12);
  fireEvent.click(within(sheet).getByRole('radio',{name:'4.5점'}));
  await waitFor(()=>expect(commands()).toHaveLength(1));
  expect(commands()[0]).toMatchObject({version:1,libraryId:LIBRARY,collectionId:'w',field:'myScore',value:4.5,expected:3});
  await waitFor(()=>expect(readCollectionEdits()).toEqual({}));
  await waitFor(()=>expect(within(personal()).getByRole('button',{name:/내 별점 ★ 4.5 \/ 5/})).toBeTruthy());
  // Unrated is a real choice, and 0.0 is a rating rather than 미평가.
  fireEvent.click(within(personal()).getByRole('button',{name:/내 별점/}));
  fireEvent.click(within(await screen.findByRole('dialog',{name:'내 별점'})).getByRole('radio',{name:'0.0점'}));
  await waitFor(()=>expect(commands().at(-1)).toMatchObject({value:0,expected:4.5}));
});

it('keeps a queued value visible as 전송 대기 and survives a remount',async()=>{
  command=()=>new Error('연결 시간이 초과되었습니다.');
  await openDetail();
  fireEvent.click(within(actions()).getByRole('button',{name:/쇼케이스/}));
  await waitFor(()=>expect(commands()).toHaveLength(1));
  const toggle=within(actions()).getByRole('button',{name:/쇼케이스, 전송 대기/});
  expect(toggle.getAttribute('aria-pressed')).toBe('true');
  expect(toggle.classList.contains('is-pending')).toBe(true);
  const id=readCollectionEdit('w','showcase')!.operationId;
  cleanup();
  await openDetail();
  expect(within(actions()).getByRole('button',{name:/쇼케이스, 전송 대기/}).getAttribute('aria-pressed')).toBe('true');
  expect(readCollectionEdit('w','showcase')!.operationId).toBe(id);
});

it('keeps fields read-only without errors while the server lacks the capability',async()=>{
  capable=false;
  await openDetail();
  await act(async()=>{});
  expect(within(personal()).queryAllByRole('button')).toHaveLength(0);
  expect(within(personal()).getByText('★ 3.0 / 5')).toBeTruthy();
  // Showcase is off, so the read-only bar has nothing to show for it.
  expect(within(actions()).queryByRole('button')).toBeNull();
  expect(within(actions()).queryByRole('img',{name:/쇼케이스/})).toBeNull();
  // The memo stays visible, but offers no editing.
  expect(within(memoSection()).getByText('PC 메모')).toBeTruthy();
  expect(within(memoSection()).queryByRole('button')).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
  expect(commands()).toHaveLength(0);
});

it('shows the memo for manga beside the overview and edits it with a counter',async()=>{
  item={...base,type:'movie',overview:'줄거리'};
  await openDetail();
  expect(screen.getByText('줄거리', {selector: '.collection-overview'})).toBeTruthy();
  expect(within(memoSection()).getByText('PC 메모')).toBeTruthy();
  fireEvent.click(within(memoSection()).getByRole('button',{name:'편집'}));
  const sheet=await screen.findByRole('dialog',{name:'내 메모'});
  const box=within(sheet).getByRole('textbox',{name:'내 메모'}) as HTMLTextAreaElement;
  expect(box.value).toBe('PC 메모');
  expect(within(sheet).getByText('5 / 2,000')).toBeTruthy();
  fireEvent.change(box,{target:{value:'가'.repeat(2001)}});
  expect(within(sheet).getByText('2,001 / 2,000')).toBeTruthy();
  expect((within(sheet).getByRole('button',{name:'저장'}) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(box,{target:{value:'  새 메모  '}});
  fireEvent.click(within(sheet).getByRole('button',{name:'저장'}));
  await waitFor(()=>expect(commands()[0]).toMatchObject({field:'memo',value:'새 메모',expected:'PC 메모'}));
  await waitFor(()=>expect(within(memoSection()).getByText('새 메모')).toBeTruthy());
});

it('keeps a changed work memo through Back and an unsuccessful local save until the retry succeeds',async()=>{
  await openDetail();
  fireEvent.click(within(memoSection()).getByRole('button',{name:'편집'}));
  const box=await screen.findByRole('textbox',{name:'내 메모'});
  fireEvent.change(box,{target:{value:'태블릿 초안'}});
  fireEvent(window,new Event('lakomics-back'));
  fireEvent.click(screen.getByRole('button',{name:'계속 편집'}));
  const storage=vi.spyOn(Storage.prototype,'setItem').mockImplementation(()=>{throw new DOMException('full','QuotaExceededError');});
  fireEvent.click(screen.getByRole('button',{name:'저장'}));
  expect(within(screen.getByRole('dialog',{name:'내 메모'})).getByRole('alert')).toBeTruthy();
  expect(screen.getByRole('textbox',{name:'내 메모'})).toHaveProperty('value','태블릿 초안');
  expect(commands()).toHaveLength(0);
  storage.mockRestore();
  fireEvent.click(screen.getByRole('button',{name:'저장'}));
  await waitFor(()=>expect(commands()[0]).toMatchObject({field:'memo',value:'태블릿 초안'}));
  expect(screen.queryByRole('dialog',{name:'내 메모'})).toBeNull();
});

it.each([
  {sheet:'memo', label:'내 메모', typed:'태블릿 초안', field:'memo', value:'태블릿 초안', expected:base.description},
  {sheet:'owned-0', label:'소장 권수', typed:'5', field:'ownedVolumes', value:{editionIndex:0,count:5}, expected:{editionIndex:0,count:3}},
] as const)('keeps the original PC value when a cached work refreshes during a $field edit',({sheet,label,typed,field,value,expected})=>{
  const close=vi.fn(), edit=vi.fn().mockReturnValue(true);
  const edits:PersonalEdits={supported:true,trackingSupported:true,recordSupported:true,failure:'',notice:'',
    visible:(_id,_field,value)=>({value,pending:false,conflict:null}),edit:vi.fn(),resolveConflict:vi.fn()};
  const cached={...base,ownedVolumes:[{editionIndex:0,count:3}]};
  const view=render(<CollectionPersonal item={cached} sheet={sheet} onSheet={close} edits={edits}/>);
  fireEvent.change(screen.getByRole('textbox',{name:label}),{target:{value:typed}});
  const fresh={...base,description:'PC에서 수정',ownedVolumes:[{editionIndex:0,count:4}]};
  view.rerender(<CollectionPersonal item={fresh} sheet={sheet} onSheet={close} edits={{...edits,edit}}/>);
  if(field==='ownedVolumes'){
    edit.mockReturnValueOnce(false);
    fireEvent.click(screen.getByRole('button',{name:'저장'}));
    expect(close).not.toHaveBeenCalled();
    expect(screen.getByRole('alert')).toBeTruthy();
    expect(screen.getByRole('textbox',{name:label})).toHaveProperty('value',typed);
  }
  fireEvent.click(screen.getByRole('button',{name:'저장'}));
  expect(edit).toHaveBeenLastCalledWith(base.id,field,value,expected);
  expect(close).toHaveBeenCalledWith(null);
});

it('asks about a memo the PC changed meanwhile, then overwrites',async()=>{
  command=body=>body.expected==='PC 메모'
    ?new ApiError('x',409,{detail:{code:'collectionPersonalConflict',message:'m',current:'PC가 바꾼 메모'}})
    :{version:1,operationId:body.operationId,collectionId:'w',field:'memo',value:body.value,sequence:2,revision:'r3',changed:true};
  await openDetail();
  fireEvent.click(within(memoSection()).getByRole('button',{name:'편집'}));
  const sheet=await screen.findByRole('dialog',{name:'내 메모'});
  fireEvent.change(within(sheet).getByRole('textbox',{name:'내 메모'}),{target:{value:'모바일 초안'}});
  fireEvent.click(within(sheet).getByRole('button',{name:'저장'}));
  const choice=await screen.findByRole('dialog',{name:'PC에서 메모가 바뀌었습니다'});
  expect(within(choice).getByText('PC가 바꾼 메모')).toBeTruthy();
  expect(within(choice).getByText('모바일 초안')).toBeTruthy();
  expect(commands()).toHaveLength(1);
  fireEvent.click(within(choice).getByRole('button',{name:'덮어쓰기'}));
  await waitFor(()=>expect(commands()).toHaveLength(2));
  expect(commands()[1]).toMatchObject({expected:'PC가 바꾼 메모',value:'모바일 초안'});
  // Overwriting changes the payload, so it goes out under a new operation id.
  expect(commands()[1].operationId).not.toBe(commands()[0].operationId);
  await waitFor(()=>expect(readCollectionEdits()).toEqual({}));
});

it('discards the draft on a memo conflict',async()=>{
  command=()=>new ApiError('x',409,{detail:{code:'collectionPersonalConflict',message:'m',current:'PC가 바꾼 메모'}});
  await openDetail();
  fireEvent.click(within(memoSection()).getByRole('button',{name:'편집'}));
  const sheet=await screen.findByRole('dialog',{name:'내 메모'});
  fireEvent.change(within(sheet).getByRole('textbox',{name:'내 메모'}),{target:{value:'버릴 메모'}});
  fireEvent.click(within(sheet).getByRole('button',{name:'저장'}));
  fireEvent.click(within(await screen.findByRole('dialog',{name:'PC에서 메모가 바뀌었습니다'})).getByRole('button',{name:'버리기'}));
  expect(readCollectionEdits()).toEqual({});
  expect(within(memoSection()).queryByText('버릴 메모')).toBeNull();
  expect(commands()).toHaveLength(1);
});

it('says briefly why an edit for a deleted Collection went back',async()=>{
  command=()=>new ApiError('x',404,{detail:{code:'collectionNotFound',message:'m'}});
  await openDetail();
  fireEvent.click(within(actions()).getByRole('button',{name:/쇼케이스/}));
  expect(await within(personal()).findByRole('alert')).toHaveProperty('textContent',expect.stringContaining('PC에서 삭제'));
  expect(readCollectionEdits()).toEqual({});
  expect(within(actions()).getByRole('button',{name:'쇼케이스'}).getAttribute('aria-pressed')).toBe('false');
});

it('does not show an edit the device could not store as queued',async()=>{
  await openDetail();
  vi.spyOn(Storage.prototype,'setItem').mockImplementation(()=>{throw new DOMException('full','QuotaExceededError');});
  fireEvent.click(within(actions()).getByRole('button',{name:/쇼케이스/}));
  expect((await within(personal()).findByRole('alert')).textContent).toBe('기기에 저장하지 못했습니다.');
  expect(within(actions()).getByRole('button',{name:'쇼케이스'}).classList.contains('is-pending')).toBe(false);
  expect(within(actions()).getByRole('button',{name:'쇼케이스'}).getAttribute('aria-pressed')).toBe('false');
  expect(commands()).toHaveLength(0);
});

describe('artwork across a confirmed Showcase edit',()=>{
  // The list card's cover, then the work screen's book (its front face).
  const artwork=()=>['.collection-grid:not(.collection-showcase) .collection-art img', '.collection-detail .tablet-work > div[aria-hidden="false"] .manga-bb-front img:not([aria-hidden="true"])']
    .flatMap(selector=>[...document.querySelectorAll<HTMLImageElement>(selector)]);
  const detailCalls=()=>mocks.api.mock.calls.filter(([path])=>path==='/v1/collections/w');
  const artworkCalls=()=>mocks.native.mock.calls.filter(([op])=>op==='collectionArtwork');
  /** The list card loads before the detail opens (a hidden list does not load artwork). */
  async function openWithArtwork(){
    render(<Collections active paused={false} backRef={{current:null}}/>);
    await waitFor(()=>expect(artwork()).toHaveLength(1));
    fireEvent.click(screen.getByText(base.name));
    await screen.findByRole('region',{name:'내 기록'});
    await waitFor(()=>expect(artwork()).toHaveLength(2));
  }

  it('keeps the same image elements and URLs when only the publication revision moved',async()=>{
    item={...base,selectedWorkArtworkId:'cover',artworkVersions:{cover:{thumbnail:'a'.repeat(64),original:'b'.repeat(64)}}};
    // Native answers a digest-keyed cache URL, which does not depend on the revision.
    mocks.native.mockImplementation(async(_op:string,payload:{digest:string})=>({url:`https://app.lakomics.local/media-cache/1/${payload.digest.slice(0,8)}`}));
    await openWithArtwork();
    const before=artwork(),sources=before.map(image=>image.getAttribute('src')),requested=artworkCalls().length;
    fireEvent.click(within(actions()).getByRole('button',{name:/쇼케이스/}));
    await waitFor(()=>expect(readCollectionEdits()).toEqual({}));
    await waitFor(()=>expect(detailCalls().length).toBeGreaterThan(1));
    await waitFor(()=>expect(within(actions()).getByRole('button',{name:'쇼케이스'}).getAttribute('aria-pressed')).toBe('true'));
    await act(async()=>{});
    expect(revision).toBe('r2');
    const after=artwork();
    expect(after.map(image=>image.getAttribute('src'))).toEqual(sources);
    after.forEach((image,index)=>expect(image).toBe(before[index]));
    expect(document.querySelector('.collection-art-placeholder')).toBeNull();
    expect(artworkCalls()).toHaveLength(requested);
  });

  it('keeps showing the old image until a revision-keyed replacement is ready',async()=>{
    item={...base,selectedWorkArtworkId:'cover'};
    const next=Promise.withResolvers<{url:string}>();
    mocks.native.mockImplementation(async(_op:string,payload:{revision:string})=>payload.revision==='r1'?{url:'https://example.invalid/r1'}:next.promise);
    await openWithArtwork();
    await act(async()=>document.querySelectorAll('img').forEach(image=>fireEvent.load(image)));
    const before=artwork();
    fireEvent.click(within(actions()).getByRole('button',{name:/쇼케이스/}));
    await waitFor(()=>expect(artworkCalls().some(([, payload])=>payload.revision==='r2')).toBe(true));
    // Waiting for the new ticket never falls back to the placeholder.
    expect(document.querySelector('.collection-art-placeholder')).toBeNull();
    expect(artwork().map(image=>image.getAttribute('src'))).toEqual(['https://example.invalid/r1','https://example.invalid/r1']);
    await act(async()=>next.resolve({url:'https://example.invalid/r2'}));
    // Ticket readiness stages the next work; the actual book and backdrop must decode too.
    await waitFor(()=>expect(document.querySelector('[data-work-pending] .manga-bb-front img')?.getAttribute('src')).toBe('https://example.invalid/r2'));
    const pending=document.querySelector('[data-work-pending]')!;
    const replacement=pending.querySelector<HTMLImageElement>('.manga-bb-front img')!;
    const decode=Promise.withResolvers<void>();
    Object.defineProperty(pending.querySelector('.work-backdrop img')!, 'decode', {value:()=>decode.promise});
    await act(async()=>pending.querySelectorAll('img').forEach(image=>fireEvent.load(image)));
    expect(artwork()[1]).toBe(before[1]);
    expect(artwork()[1].getAttribute('src')).toBe('https://example.invalid/r1');
    await act(async()=>decode.resolve());
    await waitFor(()=>expect(artwork()[1].getAttribute('src')).toBe('https://example.invalid/r2'));
    expect(artwork()[1]).toBe(replacement);
    expect(artwork()[0].getAttribute('src')).toBe('https://example.invalid/r1');
    fireEvent.click(screen.getByRole('button',{name:'뒤로'}));
    await waitFor(()=>expect(artwork()[0].getAttribute('src')).toBe('https://example.invalid/r2'));
    expect(document.querySelector('.collection-scroll .collection-art-placeholder')).toBeNull();
    expect(artwork()[0]).toBe(before[0]);
  });
});

it('moves the Showcase switch once: no flip back between the server receipt and the refreshed detail',async()=>{
  await openDetail();
  // The refreshed detail arrives late, so the screen still holds the pre-edit value after the receipt.
  let release!:()=>void;const late=new Promise<void>(resolve=>{release=resolve;});
  const fallback=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation(async(path:string,signal:unknown,body?:Record<string,unknown>)=>{
    if(path==='/v1/collections/w'){await late;}
    return fallback(path,signal,body);
  });
  const button=within(actions()).getByRole('button',{name:'쇼케이스'});
  const slot=button.querySelector('.collection-bar-pending')!;
  const pressed:(string|null)[]=[];
  const observer=new MutationObserver(()=>pressed.push(button.getAttribute('aria-pressed')));
  observer.observe(button,{attributes:true,attributeFilter:['aria-pressed']});
  fireEvent.click(button);
  expect(button.getAttribute('aria-pressed')).toBe('true');
  await waitFor(()=>expect(commands()).toHaveLength(1));
  await waitFor(()=>expect(readCollectionEdits()).toEqual({}));
  // Confirmed, detail not yet re-read: still on, same switch and the same (now empty) pending slot.
  expect(button.getAttribute('aria-pressed')).toBe('true');
  expect(button.classList.contains('is-pending')).toBe(false);
  await act(async()=>{release();});
  await waitFor(()=>expect(mocks.api.mock.calls.filter(([path])=>path==='/v1/collections/w').length).toBeGreaterThan(1));
  expect(within(actions()).getByRole('button',{name:'쇼케이스'})).toBe(button);
  expect(button.querySelector('.collection-bar-pending')).toBe(slot);
  observer.disconnect();
  expect(pressed.every(value=>value==='true')).toBe(true);
  expect(button.getAttribute('aria-pressed')).toBe('true');
});

describe('work record (상태 · 기기)',()=>{
  const game:CollectionDetail={...base,type:'game',platforms:'PC · PS5',status:'unplayed',ownedPlatform:'PC'};
  const row=(name:RegExp)=>within(personal()).getByRole('button',{name});

  it('edits 상태 from a sheet with the PC labels and keeps the chosen value without a flip back',async()=>{
    item={...game};
    await openDetail();
    const button=await within(personal()).findByRole('button',{name:'상태 안 함, 바꾸기'});
    fireEvent.click(button);
    const sheet=await screen.findByRole('dialog',{name:'상태'});
    expect(within(sheet).getAllByRole('radio').map(node=>node.textContent)).toEqual(['미입력','다 함','하는 중','안 함']);
    expect(within(sheet).getByRole('radio',{name:'안 함'}).getAttribute('aria-checked')).toBe('true');
    // The refreshed detail arrives late: the row must never show 안 함 again in between.
    let release!:()=>void;const late=new Promise<void>(resolve=>{release=resolve;});
    const fallback=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation(async(path:string,signal:unknown,body?:Record<string,unknown>)=>{if(path==='/v1/collections/w')await late;return fallback(path,signal,body);});
    const seen:string[]=[];
    const observer=new MutationObserver(()=>seen.push(button.getAttribute('aria-label')??''));
    observer.observe(button,{attributes:true,attributeFilter:['aria-label']});
    fireEvent.click(within(sheet).getByRole('radio',{name:'하는 중'}));
    expect(button.getAttribute('aria-label')).toBe('상태 하는 중, 전송 대기, 바꾸기');
    await waitFor(()=>expect(commands()).toHaveLength(1));
    expect(commands()[0]).toMatchObject({version:1,libraryId:LIBRARY,collectionId:'w',field:'status',value:'playing',expected:'unplayed'});
    await waitFor(()=>expect(readCollectionEdits()).toEqual({}));
    expect(button.getAttribute('aria-label')).toBe('상태 하는 중, 바꾸기');
    await act(async()=>{release();});
    await waitFor(()=>expect(mocks.api.mock.calls.filter(([path])=>path==='/v1/collections/w').length).toBeGreaterThan(1));
    observer.disconnect();
    expect(seen.every(label=>label.startsWith('상태 하는 중'))).toBe(true);
    expect(row(/^상태/)).toBe(button);
    // The printed booklet fills the same status box.
    expect(document.querySelector('.case-manual .case-status-box.is-filled')?.getAttribute('data-status')).toBe('playing');
    // 미입력 is a real choice and clears the record.
    fireEvent.click(button);
    fireEvent.click(within(await screen.findByRole('dialog',{name:'상태'})).getByRole('radio',{name:'미입력'}));
    await waitFor(()=>expect(commands().at(-1)).toMatchObject({field:'status',value:null,expected:'playing'}));
    await waitFor(()=>expect(row(/^상태 미입력/)).toBeTruthy());
  });

  it('edits 기기 from the shared platform list, for games only',async()=>{
    item={...game};
    await openDetail();
    fireEvent.click(await within(personal()).findByRole('button',{name:'기기 PC, 바꾸기'}));
    const sheet=await screen.findByRole('dialog',{name:'기기'});
    // Only the five owned-device values, whatever the work lists.
    expect(within(sheet).getAllByRole('radio').map(node=>node.textContent)).toEqual(['미입력','Switch','Switch 2','PS4','PS5','PC']);
    fireEvent.click(within(sheet).getByRole('radio',{name:'Switch 2'}));
    await waitFor(()=>expect(commands()[0]).toMatchObject({field:'ownedPlatform',value:'Switch 2',expected:'PC'}));
    await waitFor(()=>expect(readCollectionEdits()).toEqual({}));
    expect(row(/^기기 Switch 2, 바꾸기/)).toBeTruthy();
    cleanup();
    // A manga has 상태 (editable, 미입력 when the PC recorded none) but no 기기 row.
    item={...base};
    await openDetail();
    expect(await within(personal()).findByRole('button',{name:'상태 미입력, 바꾸기'})).toBeTruthy();
    expect(within(personal()).queryByRole('button',{name:/^기기/})).toBeNull();
    fireEvent.click(within(personal()).getByRole('button',{name:'상태 미입력, 바꾸기'}));
    expect(within(await screen.findByRole('dialog',{name:'상태'})).getAllByRole('radio').map(node=>node.textContent)).toEqual(['미입력','모으는 중','다 모음']);
  });

  it('shows the published 상태 and 기기 read-only while the PC is not on version 3',async()=>{
    item={...game};recordCapable=false;
    await openDetail();
    await act(async()=>{});
    expect(within(personal()).queryByRole('button',{name:/^상태/})).toBeNull();
    expect(within(personal()).getByText('상태').nextElementSibling?.textContent).toBe('안 함');
    expect(within(personal()).getByText('기기').nextElementSibling?.textContent).toBe('PC');
    // My rating is still editable, and nothing was sent.
    expect(within(personal()).getByRole('button',{name:/내 별점/})).toBeTruthy();
    expect(commands()).toHaveLength(0);
  });
});

describe('manga detail layout',()=>{
  const manga:CollectionDetail={...base,author:'서유진',publisher:'대원씨아이',year:2021,genres:'Action, Romance, isekai, Slice of Life, Action',
    volumes:[1,2,3,4].map(n=>({id:`v${n}`,volumeNumber:n,editionIndex:0,displayLabel:`${n}권`})),releaseWatch:{enabled:true,available:true},ownedVolumes:[{editionIndex:0,count:2}]};
  const column=()=>document.querySelector('.collection-detail .tablet-work__info') as HTMLElement;

  it('puts the facts, Korean genres, my rating and owned volumes in the information below the book',async()=>{
    item={...manga};
    await openDetail();
    const info=within(column());
    expect(info.getByRole('heading',{level:1,name:'밤의 도서관'})).toBeTruthy();
    const facts=info.getByRole('region',{name:'작품 정보'});
    expect(within(facts).getByText('서유진')).toBeTruthy();
    expect(within(facts).getByText('대원씨아이')).toBeTruthy();
    expect(within(facts).getByText('2021')).toBeTruthy();
    expect(within(info.getByRole('list',{name:'장르'})).getAllByRole('listitem').map(li=>li.textContent)).toEqual(['액션','로맨스','이세계','일상']);
    // 내 기록 lives in the information: rating and owned volumes, both editable.
    expect(column().contains(personal())).toBe(true);
    fireEvent.click(within(personal()).getByRole('button',{name:/내 별점 ★ 3.0 \/ 5/}));
    expect(await screen.findByRole('dialog',{name:'내 별점'})).toBeTruthy();
    fireEvent.keyDown(document.activeElement??document.body,{key:'Escape'});
    await waitFor(()=>expect(screen.queryByRole('dialog',{name:'내 별점'})).toBeNull());
    // The top bar carries Showcase (off) and 신간 알림 (on) as toggles.
    expect(within(actions()).getByRole('button',{name:'쇼케이스'}).getAttribute('aria-pressed')).toBe('false');
    expect(within(info.getByRole('region',{name:'소장'})).getByRole('button',{name:'신간 알림'}).getAttribute('aria-pressed')).toBe('true');
    // The bookcase marks the volumes not owned; the provider overview stays hidden.
    expect(screen.getByRole('button',{name:'3권 보기'}).classList.contains('manga-spine--missing')).toBe(true);
    expect(screen.getByRole('button',{name:'2권 보기'}).classList.contains('manga-spine--missing')).toBe(false);
    expect(screen.queryByText('provider')).toBeNull();
    const owned=within(info.getByRole('region',{name:'소장'})).getByRole('button',{name:'소장 2권까지, 바꾸기'});
    const sections=[...column().querySelectorAll(':scope > section')].map(section=>section.getAttribute('aria-label'));
    expect(sections).toEqual(['소장','내 기록','내 메모','작품 정보']);
    expect(owned.textContent).toContain('2권까지 / 전체 4권');
    fireEvent.click(owned);
    expect(await screen.findByRole('dialog',{name:'소장 권수'})).toBeTruthy();
  });

  it('shows Showcase membership read-only in the bar while the server lacks the capability',async()=>{
    item={...manga,showcase:true};capable=false;
    await openDetail();
    await act(async()=>{});
    expect(within(actions()).queryByRole('button',{name:/쇼케이스/})).toBeNull();
    expect(within(actions()).getByRole('img',{name:'쇼케이스에 추가됨'})).toBeTruthy();
    expect(within(personal()).queryByRole('button',{name:/내 별점/})).toBeNull();
  });
});

let stopWorkImages: (() => void) | undefined;
beforeEach(() => { stopWorkImages = workImageLoads(); });
afterEach(() => { stopWorkImages?.(); });
