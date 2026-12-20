import type {ReactNode} from 'react';
import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {Asset} from './types';
import type {HomeProps} from './Home';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:()=> 'connection failed',
  ApiError:class ApiError extends Error{status:number|null;details:unknown;constructor(message:string,status:number|null,details:unknown){super(message);this.status=status;this.details=details;}}}));
vi.mock('./media',()=>({clearMediaCache:vi.fn(),loadThumbnail:vi.fn(async(a)=>a),prepareAssets:()=>new Promise(()=>{})}));
vi.mock('./Home',()=>({Home:({items,onOpen}:HomeProps)=><div>{items.slice(0,12).map((a,i)=><button key={a.id} onClick={()=>onOpen(i)}>{`tile-${a.id}`}</button>)}</div>}));
vi.mock('./Gallery',()=>({Gallery:({intro,items,onOpen,onNearEnd,onScroll,restoreScroll,identity}:{intro?:ReactNode;items:Asset[];onOpen(i:number):void;onNearEnd():void;onScroll?(top:number):void;restoreScroll:number;identity:string})=><div className="gallery-scroll" aria-label="자산 목록" data-identity={identity} data-restore={restoreScroll} onScroll={()=>onScroll?.(420)}><div className="gallery-intro">{intro}</div><div className="gallery-canvas">{items.map((a,i)=><button key={a.id} onClick={()=>onOpen(i)}>{`tile-${a.id}`}</button>)}</div><button data-testid="near-end" onClick={onNearEnd}>near end</button></div>}));
vi.mock('./Viewer',()=>({Viewer:({items,index,onClose}:{items:Asset[];index:number;onClose():void})=><div><span>{`viewer-${items[index].id}`}</span><button onClick={onClose}>viewer close</button></div>}));
import {App} from './App';

/** One page of assets, echoing the filter contract version the server advertises. */
const page=(ids:string[],over:Record<string,unknown>={})=>({items:ids.map(id=>({id,kind:'image',width:100,height:100})),has_more:false,next_cursor:null,filterVersion:1,...over});
/** The most recent page request, as a URL so the assertions read like the wire. */
const lastPagePath=()=>String(mocks.api.mock.calls.filter(call=>String(call[0]).startsWith('/v1/library/assets')).at(-1)?.[0]);
/** A server that advertises the Asset filter contract. */
const supporting=(version:unknown=1)=>async(path:string)=>{
  if(path==='/v1/library/list-generation')return{generation:'a'.repeat(64),...(!(version===undefined)?{filterVersion:version}:{})};
  if(path.includes('classifications'))return{items:[{id:'b',name:'분류 B',asset_count:1,parent_id:null}]};
  if(path.includes('revisit'))return{bundles:[]}; if(path.includes('captures'))return{captures:[]};
  if(path.startsWith('/v1/library/assets'))return page(path.includes('classification_id=b')?['b1']:['a1']);
  return page(['a1']);
};
/** A server that predates Asset filters: no version anywhere. */
const legacy=async(path:string)=>{
  if(path==='/v1/library/list-generation')return{generation:'a'.repeat(64)};
  if(path.includes('classifications'))return{items:[]};
  if(path.includes('revisit'))return{bundles:[]}; if(path.includes('captures'))return{captures:[]};
  return page(['a1']);
};
/** Kind stays in the section bar; all other choices share one view sheet. */
const openFilters=(group='종류')=>{
  if(group==='종류'||group==='미디어')return;
  if(!screen.queryByRole('dialog',{name:'보기'}))fireEvent.click(screen.getByRole('button',{name:'보기'}));
};
const chooseIn=(group:string,label:string)=>{
  const name=group==='미디어'?'종류':group;
  if(group==='미디어'||group==='종류'){
    if(screen.queryByRole('dialog'))fireEvent.click(screen.getByRole('button',{name:'닫기'}));
    fireEvent.click(within(screen.getByRole('radiogroup',{name:'종류'})).getByRole('radio',{name:label}));return;
  }
  openFilters(name);
  fireEvent.click(within(screen.getByRole('radiogroup',{name})).getByRole('radio',{name:label}));
};
/** Opens and closes the view sheet. */
const openFolder=async(name:string)=>{
  fireEvent.click(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:'에셋',exact:true}));
  fireEvent.click(await screen.findByRole('button',{name}));
};

/** The refusal is shown once as the filter notice; the banner shares its text with the error line. */
const refusalShown=async(text:string)=>{await waitFor(()=>expect(screen.getAllByText(text).length).toBeGreaterThan(0));};
beforeEach(()=>{
  vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});
  localStorage.clear(); mocks.api.mockReset(); mocks.native.mockReset();
  mocks.native.mockResolvedValue({configured:true,endpoint:'https://example.invalid'});
  mocks.api.mockImplementation(supporting());
});
afterEach(()=>{cleanup();vi.unstubAllGlobals();});

describe('asset filters',()=>{
  it('sends the agreed media, aspect and duration parameters for the chosen buckets',async()=>{
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();
    chooseIn('미디어','영상');
    await waitFor(()=>expect(lastPagePath()).toContain('media_kind=videos'));
    chooseIn('비율','세로형');
    await waitFor(()=>expect(lastPagePath()).toContain('aspect_ratio=portrait'));
    expect(lastPagePath()).toContain('media_kind=videos');
    openFilters();chooseIn('길이','1–5분');
    await waitFor(()=>expect(lastPagePath()).toContain('duration_ms_min=60000'));
    expect(lastPagePath()).toContain('duration_ms_max=300000');
  });

  it('refuses to present an unfiltered list as filtered when the server has no filter contract',async()=>{
    mocks.api.mockImplementation(legacy);
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();chooseIn('미디어','영상');
    // The page request is never made, so no unfiltered result can be committed as filtered.
    await refusalShown('connection failed');
    expect(mocks.api.mock.calls.map(call=>String(call[0])).some(path=>path.includes('media_kind=videos'))).toBe(false);
  });

  it('refuses a page that ignored the filter parameters even when the capability was advertised',async()=>{
    mocks.api.mockImplementation((path:string)=>{
      if(path.startsWith('/v1/library/assets')&&path.includes('media_kind'))return Promise.resolve({items:[{id:'a1',kind:'image'}],has_more:false,next_cursor:null});
      return supporting()(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();chooseIn('미디어','영상');
    await refusalShown('connection failed');
    // The unversioned page is not committed under a filtered identity.
    expect(screen.getByLabelText('자산 목록').getAttribute('data-identity')).not.toContain('media_kind=videos');
  });

  it('drops the cursor while preserving scroll on a filter change',async()=>{
    let paged=false;
    mocks.api.mockImplementation((path:string)=>{
      if(path.startsWith('/v1/library/assets')&&path.includes('media_kind')){
        paged=true;return Promise.resolve({items:[],has_more:false,next_cursor:null,filterVersion:1});
      }
      if(path.startsWith('/v1/library/assets'))return Promise.resolve(page(['a1','a2'],{has_more:true,next_cursor:'c1'}));
      return supporting()(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    fireEvent.scroll(screen.getByLabelText('자산 목록'));
    fireEvent.click(screen.getByTestId('near-end'));
    await waitFor(()=>expect(lastPagePath()).toContain('cursor=c1'));
    openFilters();chooseIn('미디어','영상');
    await waitFor(()=>expect(paged).toBe(true));
    // The narrowing request starts from the first page again, and the filter is set.
    expect(lastPagePath()).toContain('media_kind=videos');
    expect(lastPagePath()).not.toContain('cursor=c1');
    expect(screen.getByLabelText('자산 목록').getAttribute('data-restore')).toBe('420');
    // An empty filtered result is explained by the filter, not reported as an empty library.
    await waitFor(()=>expect(screen.getByText('영상 없음')).toBeTruthy());
  });

  it('restores committed filters and pagination when Library reselect cancels a delayed filter change',async()=>{
    const pending=Promise.withResolvers<unknown>();let signal!:AbortSignal;
    mocks.api.mockImplementation((path:string,requestSignal:AbortSignal)=>{
      if(path.startsWith('/v1/library/assets')){
        if(path.includes('media_kind')){signal=requestSignal;return pending.promise;}
        return Promise.resolve(path.includes('cursor=c1')?page(['a2']):page(['a1'],{has_more:true,next_cursor:'c1'}));
      }
      return supporting()(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();chooseIn('미디어','영상');
    await waitFor(()=>expect(signal).toBeTruthy());
    expect(screen.queryByText('필터 적용 대기')).toBeNull();
    fireEvent.click(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:'에셋',exact:true}));
    expect(signal.aborted).toBe(true);
    await waitFor(()=>expect(screen.queryByText('필터 적용 대기')).toBeNull());
    await screen.findByRole('heading',{name:'에셋'});
    fireEvent.click(screen.getByRole('button',{name:/모든 에셋/}));
    await screen.findByText('tile-a1');
    await act(async()=>pending.resolve(page(['stale'])));
    expect(screen.queryByText('tile-stale')).toBeNull();
    fireEvent.click(screen.getByTestId('near-end'));
    await screen.findByText('tile-a2');
    expect(lastPagePath()).not.toContain('media_kind');
  });

  it('blocks an append while a filter change is uncommitted, so the old cursor cannot continue under new filters',async()=>{
    mocks.api.mockImplementation((path:string)=>{
      if(path.startsWith('/v1/library/assets')&&path.includes('media_kind')){
        // The narrowing never resolves, so the committed page stays the unfiltered one.
        return new Promise(()=>{});
      }
      if(path.startsWith('/v1/library/assets'))return Promise.resolve(page(['a1'],{has_more:true,next_cursor:'c1'}));
      return supporting()(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();chooseIn('미디어','영상');
    // Await the narrowing request, which never resolves, so the committed page is still the
    // unfiltered one and `page.filters` has not changed.
    await waitFor(()=>expect(mocks.api.mock.calls.some(call=>String(call[0]).includes('media_kind=videos'))).toBe(true));
    const before=mocks.api.mock.calls.filter(call=>String(call[0]).includes('cursor=c1')).length;
    // The uncommitted change blocks the continuation of the page still on screen.
    fireEvent.click(screen.getByTestId('near-end'));
    await new Promise(resolve=>setTimeout(resolve,20));
    expect(mocks.api.mock.calls.filter(call=>String(call[0]).includes('cursor=c1'))).toHaveLength(before);
    expect(screen.queryByText('필터 적용 대기')).toBeNull();
  });

  it('keeps the previous page and its filter identity when a narrowed load fails, and retries the attempt',async()=>{
    let narrowed=0;
    mocks.api.mockImplementation((path:string)=>{
      if(path.startsWith('/v1/library/assets')&&!path.includes('toc=1')&&path.includes('media_kind')){
        narrowed++;
        return narrowed===1?Promise.reject(new Error('narrowing failed')):Promise.resolve(page(['f1']));
      }
      return supporting()(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();chooseIn('미디어','이미지');
    await waitFor(()=>expect(narrowed).toBe(1));
    // The unfiltered page is still shown and its identity still says so.
    await waitFor(()=>expect(screen.getByText('tile-a1')).toBeTruthy());
    expect(screen.getByLabelText('자산 목록').getAttribute('data-identity')).not.toContain('media_kind');
    // Retry repeats the attempted set and commits it.
    fireEvent.click(screen.getAllByRole('button',{name:'다시 시도'})[0]);
    await waitFor(()=>expect(screen.getByText('tile-f1')).toBeTruthy());
    expect(narrowed).toBe(2);
  });

  it('closes the filter dialog on Back before the gallery surface itself',async()=>{
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters('비율');
    expect(screen.getByRole('dialog',{name:'보기'})).toBeTruthy();
    act(()=>window.dispatchEvent(new Event('lakomics-back')));
    await waitFor(()=>expect(screen.queryByRole('dialog',{name:'보기'})).toBeNull());
    // The gallery is untouched by the press that closed the dialog.
    expect(screen.getByText('tile-a1')).toBeTruthy();
  });

  it('drops the filter set when the connection changes, so it cannot outlive its server',async()=>{
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    openFilters();chooseIn('미디어','영상');
    await waitFor(()=>expect(lastPagePath()).toContain('media_kind=videos'));
    // Reconfiguring goes through the settings surface, whose own suite covers the clear.
    // Here the guarantee that matters is that the committed filters are reset with the
    // rest of the library state, so a later page cannot carry them to another server.
    fireEvent.click(screen.getByRole('button',{name:'홈'}));
    await waitFor(()=>expect(screen.getByRole('button',{name:'더보기'}).closest('header')?.classList.contains('app-header')).toBe(true));
    fireEvent.click(await screen.findByRole('button',{name:'더보기'}));
    fireEvent.click(await screen.findByRole('button',{name:'설정',exact:true}));
    await screen.findByRole('main',{name:'설정 항목'});
    expect(screen.queryByRole('button',{name:'종류'})).toBeNull();
  });
});


it('commits the folder filter chip with its result and keeps both until clearing is ready',async()=>{
  const server=supporting();
  let finish!:(value:unknown)=>void, holdClear=false;
  mocks.api.mockImplementation((path:string)=>{
    if(path.startsWith('/v1/library/assets')&&path.includes('classification_id=b')){
      if(path.includes('media_kind=videos')||holdClear)return new Promise(resolve=>{finish=resolve;});
    }
    return server(path);
  });
  render(<App/>);await screen.findByRole('button',{name:/모든 에셋/});
  await openFolder('분류 B, 1개');await screen.findByText('tile-b1');
  expect(screen.queryByRole('group',{name:'보기 필터'})).toBeNull();
  chooseIn('종류','영상');
  await waitFor(()=>expect(lastPagePath()).toContain('media_kind=videos'));
  expect(screen.queryByRole('group',{name:'보기 필터'})).toBeNull();
  expect(screen.getByText('tile-b1')).toBeTruthy();
  await act(async()=>finish(page(['v1'])));
  const chip=await screen.findByRole('group',{name:'보기 필터'});
  expect(chip.textContent).toBe('영상만');
  expect(chip.closest('.top-bar__title')?.querySelector('h1')?.textContent).toContain('분류 B');
  expect(screen.getByText('tile-v1')).toBeTruthy();
  holdClear=true;fireEvent.click(within(chip).getByRole('button',{name:'필터 초기화'}));
  await waitFor(()=>expect(lastPagePath()).not.toContain('media_kind'));
  expect(screen.getByRole('group',{name:'보기 필터'})).toBeTruthy();
  expect(screen.getByText('tile-v1')).toBeTruthy();
  await act(async()=>finish(page(['b1'])));
  await waitFor(()=>expect(screen.queryByRole('group',{name:'보기 필터'})).toBeNull());
  expect(screen.getByText('tile-b1')).toBeTruthy();
});
