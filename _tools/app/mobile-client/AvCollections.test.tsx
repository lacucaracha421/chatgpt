import {setOutboxConnection} from './outboxConnection';
import '@testing-library/jest-dom/vitest';
import {workImageLoads} from './workImageLoads.test-helper';
import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {CollectionDetail, CollectionPage, CollectionSummary} from './collectionModel';

const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:(reason:unknown)=>String(reason)}));
vi.mock('./media',()=>({mediaTicket:vi.fn()}));
import {Collections} from './Collections';
import { PersonPortrait } from './AvCollections';
import {resetPortraitMemory} from './collectionArtwork';
import {PRIVACY_MODE_KEY} from './privacyMode';

const coverArtwork={id:'cover-a',kind:'cover',selected:true,thumbnailAvailable:true,originalAvailable:true};
const spineArtwork={id:'spine-a',kind:'spine',selected:false,thumbnailAvailable:true,originalAvailable:true};
const backArtwork={id:'back-a',kind:'back',selected:false,thumbnailAvailable:true,originalAvailable:true};
const avPeople=[
  {id:'p1',name:'하야세 미오',nameJa:'早瀬みお',role:'performer' as const,order:0,portraitCrop:{artworkId:'cover-a',x:0,y:0,w:.5,h:.75}},
  {id:'p2',name:'아마노 린',nameJa:'天野りん',role:'performer' as const,order:1,portraitCrop:null},
];
const avA:CollectionSummary={id:'av-a',name:'오후의 창가',type:'av',selectedWorkArtworkId:'cover-a',artworkVersions:{'cover-a':{thumbnail:'thumb-a',original:'original-a'}},releaseDate:'2026-08-14',myScore:4,av:{productCode:'LMNS-123',titleJa:'午後の窓辺と、ひとりの時間',maker:'루미너스映像',label:'루미너스·프리미엄',series:'窓辺の午後',genres:['드라마','4K'],releaseDate:'2026-08-14',people:avPeople},showcase:true,createdAt:'2026-08-14T00:00:00Z'};
const avB:CollectionSummary={...avA,id:'av-b',name:'다른 오후',selectedWorkArtworkId:'cover-b',artworkVersions:{'cover-b':{thumbnail:'thumb-b'}},av:{...avA.av,productCode:'LMNS-124',people:[avPeople[0]!]}};
const detail:CollectionDetail={...avA,type:'av',volumes:[],artworks:[coverArtwork,spineArtwork,backArtwork],artworkVersions:{'cover-a':{thumbnail:'thumb-a',original:'original-a'},'spine-a':{thumbnail:'spine-thumb',original:'spine-original'},'back-a':{thumbnail:'back-thumb',original:'back-original'}}};
const page=(items:CollectionSummary[]):CollectionPage=>({ready:true,filterVersion:1,revision:'r1',publishedAt:null,totalCount:items.length,items,nextCursor:null});
const props={active:true,paused:false,backRef:{current:null}};
const openAv=async()=>fireEvent.click(await screen.findByRole('radio',{name:'AV'}));
/** 보기 → 묶기 → 배우, as on the PC; the sheet closes again. */
const groupByPerformer=async()=>{
  fireEvent.click(screen.getByRole('button',{name:'보기'}));
  const sheet=await screen.findByRole('dialog',{name:'보기'});
  fireEvent.click(within(within(sheet).getByRole('radiogroup',{name:'묶기'})).getByRole('radio',{name:'배우'}));
  fireEvent.click(within(sheet).getByRole('button',{name:'닫기'}));
};
beforeEach(()=>{
  vi.stubGlobal('innerWidth',674);
    localStorage.clear();setOutboxConnection('https://test.example');for(const kind of ['game','movie','av'])localStorage.setItem(`lakomics.mobile.collectionView.${kind}.v1`,JSON.stringify({layout:'grid',perRow:4}));mocks.api.mockReset();mocks.native.mockReset();
  mocks.native.mockImplementation(async(_operation,payload)=>({url:`https://example.invalid/${payload.artworkId??'asset'}-${payload.variant}`}));
  mocks.api.mockImplementation(async(path:string)=>{
    if(path.startsWith('/v1/av-inbox'))return {items:[],hasMore:false,nextBefore:null};
    if(path==='/v1/collections/status')return {revision:'r1'};
    if(path==='/v1/collections/releases')return {revision:1,counts:{unread:0,collections:[]},items:[],nextCursor:null,hasMore:false};
    if(path==='/v1/collections/av-a')return {revision:'r1',item:detail};
    if(path.startsWith('/v1/collections?type=av'))return page([avA,avB]);
    return page([]);
  });
});
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.unstubAllGlobals();});

describe('tablet AV collections',()=>{
  it('groups the 작품 list by performer from 보기 and opens the performer page from a heading',async()=>{
    render(<Collections {...props}/>);
    await openAv();
    expect(await screen.findByText('오후의 창가')).toBeTruthy();
    expect(document.querySelector('.collection-grid')).toBeTruthy();
    await groupByPerformer();
    // The shared grouping: 오후의 창가 has both performers, so it stands under each; the grid keeps its flat covers.
    const list=await screen.findByRole('group',{name:'AV 작품 목록'});
    expect([...list.querySelectorAll('.performer-group-heading')].map(heading=>heading.getAttribute('aria-label'))).toEqual(['하야세 미오 2편','아마노 린 1편']);
    expect(list.querySelectorAll('.collection-list__cell')).toHaveLength(3);
    expect(JSON.parse(localStorage.getItem('lakomics.mobile.collectionView.av.v1')!)).toMatchObject({grouping:'performer'});
    const mio=screen.getByRole('button',{name:'하야세 미오 2편'});
    // The performer page: header band, 프로필 counts from the published works, the shelf, co-performers and labels.
    fireEvent.click(mio);
    const profile=await screen.findByRole('region',{name:'프로필 정보'});
    expect(screen.getByRole('heading',{level:1,name:'하야세 미오'})).toBeTruthy();
    expect(screen.getByLabelText('내 서재 통계')).toHaveTextContent('내 작품 2편 · 단독 1');
    expect(screen.getByLabelText('내 서재 통계')).toHaveTextContent('발매 8.14');
    expect(screen.getByLabelText('내 서재 통계')).toHaveTextContent('평균 ★4.0');
    expect(screen.getByRole('button',{name:'아마노 린 1편'})).toBeTruthy();
    expect(screen.getByRole('region',{name:'레이블'}).textContent).toContain('루미너스·프리미엄');
    fireEvent.click(screen.getByRole('radio',{name:'단독'}));
    await waitFor(()=>expect(screen.getByRole('group',{name:'배우 작품 선반'}).querySelectorAll('.collection-card')).toHaveLength(1));
    fireEvent.click(screen.getByRole('radio',{name:'전체'}));
    // A first tap turns the case to the front; a second opens the work, and Back returns to the performer.
    const work=()=>screen.getByRole('group',{name:'배우 작품 선반'}).querySelector('[data-collection-id="av-a"]') as HTMLElement;
    await waitFor(()=>expect(work()).toBeTruthy());
    fireEvent.click(work());expect(work().getAttribute('aria-selected')).toBe('true');
    fireEvent.click(work());
    expect(await screen.findByRole('article',{name:'AV 작품 화면'})).toBeTruthy();
    fireEvent.click(screen.getByRole('button',{name:'뒤로'}));
    expect(await screen.findByRole('region',{name:'프로필 정보'})).toBeTruthy();
    fireEvent.click(screen.getByRole('button',{name:'뒤로'}));
    expect(await screen.findByRole('button',{name:'하야세 미오 2편'})).toBeTruthy();
  });

  it('retries a failed send with the same request id',async()=>{
    const base=mocks.api.getMockImplementation()!;
    let failed=true;
    mocks.api.mockImplementation(async(path:string)=>{
      if(path==='/v1/av-lookups'){
        if(failed){failed=false;throw new Error('offline');}
        return {requestId:'retry',sequence:1,receivedAt:'2026-09-28T10:00:00Z'};
      }
      return base(path);
    });
    render(<Collections {...props}/>);
    await openAv();
    fireEvent.click(screen.getByRole('button',{name:'더보기'}));fireEvent.click(screen.getByRole('button',{name:'품번 보내기'}));
    const input=await screen.findByRole('textbox',{name:'품번'});
    fireEvent.change(input,{target:{value:'SSIS-001'}});
    fireEvent.click(screen.getByRole('button',{name:'보내기'}));
    await screen.findByText(/오프라인이라 품번을 보내지 못했어요/);
    const retry=screen.getByRole('button',{name:'다시 보내기'});
    fireEvent.click(retry);
    await screen.findByText(/SSIS-001을 보냈어요/);
    const calls=mocks.api.mock.calls.filter(([path])=>path==='/v1/av-lookups');
    expect(calls).toHaveLength(2);
    expect((calls[0]![2] as {requestId:string}).requestId).toBe((calls[1]![2] as {requestId:string}).requestId);
  });

  describe('the published person on the performer page',()=>{
    const mioPerson={id:'p1',memo:'첫 작품부터 좋았다\n두 번째 줄',favorite:true,
      profile:{source:'stashdb',name:'Hayase Mio',aliases:[],birthDate:'2000-03-04',heightCm:158,bandIn:34,waistIn:23,hipIn:34,cup:'E',breastType:'NATURAL',careerStart:2021,careerEnd:null,
        urls:[{site:'Twitter',url:'https://x.com/mio'},{site:'Twitter',url:'https://x.com/mio'},{site:'Evil',url:'javascript:alert(1)'}]},
      portrait:{source:'commons',author:'Photographer',license:'CC BY-SA 4.0',licenseUrl:null,sourceUrl:'https://commons.wikimedia.org/wiki/File:Mio.jpg'}};
    const openMio=async()=>{
      render(<Collections {...props}/>);
      await openAv();
      await screen.findByText('오후의 창가');
      await groupByPerformer();
      fireEvent.click(await screen.findByRole('button',{name:/하야세 미오/}));
    };
    const withPerson=(reply:(path:string)=>Promise<unknown>)=>{
      const base=mocks.api.getMockImplementation()!;
      mocks.api.mockImplementation(async(path:string)=>path.startsWith('/v1/collections/people/')?reply(path):base(path));
    };

    it('never pops the person parts in: the first load waits, and a switch keeps the shown performer until the next is ready',async()=>{
      const pending=new Map<string,(value:unknown)=>void>();
      withPerson(path=>new Promise(resolve=>pending.set(path,resolve)));
      await openMio();
      await waitFor(()=>expect(pending.has('/v1/collections/people/p1')).toBe(true));
      expect(screen.queryByRole('region',{name:'프로필 정보'})).toBeNull();
      await act(async()=>{pending.get('/v1/collections/people/p1')!({person:mioPerson});});
      expect(await screen.findByRole('region',{name:'내 메모'})).toBeTruthy();
      fireEvent.click(screen.getByRole('button',{name:'아마노 린 1편'}));
      await waitFor(()=>expect(pending.has('/v1/collections/people/p2')).toBe(true));
      // Still Mio, inert, with her memo; Rin's page replaces it in one step.
      expect(screen.getByRole('heading',{level:1}).textContent).toBe('하야세 미오');
      expect(screen.getByRole('article',{name:'AV 배우'}).hasAttribute('inert')).toBe(true);
      expect(screen.getByRole('region',{name:'내 메모'})).toBeTruthy();
      await act(async()=>{pending.get('/v1/collections/people/p2')!({person:{...mioPerson,id:'p2',memo:null,favorite:false,profile:null,portrait:null}});});
      await waitFor(()=>expect(screen.getByRole('heading',{level:1}).textContent).toBe('아마노 린'));
      expect(screen.getByRole('article',{name:'AV 배우'}).hasAttribute('inert')).toBe(false);
      expect(screen.queryByRole('region',{name:'내 메모'})).toBeNull();
      expect(screen.queryByRole('img',{name:'즐겨찾기한 배우'})).toBeNull();
    });
  });

  describe('published portrait images',()=>{
    const image=(sha:string)=>({sha256:sha.repeat(64).slice(0,64),sizeBytes:1000,contentType:'image/jpeg',width:300,height:400});
    const mio=(sha:string|null,crop=avPeople[0]!.portraitCrop)=>({...avPeople[0]!,portraitCrop:crop,portraitImage:sha?image(sha):null});
    const homeCalls=()=>mocks.native.mock.calls.filter(([op])=>op==='homeCover').map(([,payload])=>(payload as {sha256:string}).sha256);
    const cropCalls=()=>mocks.native.mock.calls.filter(([op])=>op==='collectionArtwork');
    const portrait=(name='하야세 미오')=>screen.getByLabelText(`${name} 사진`);
    const visibleImages=()=>[...portrait().querySelectorAll('img')].filter(node=>node.getAttribute('data-stable-image-loading')!=='true').map(node=>node.getAttribute('src'));
    beforeEach(()=>{resetPortraitMemory();mocks.native.mockImplementation(async(op:string,payload:{sha256?:string;artworkId?:string})=>({url:op==='homeCover'?`https://example.invalid/portrait/${payload.sha256!.slice(0,1)}`:`https://example.invalid/${payload.artworkId}`}));});
    afterEach(()=>{vi.unstubAllGlobals();});

    it('keeps the shown image until the next one is decoded',async()=>{
      const decodes:(()=>void)[]=[];
      vi.stubGlobal('Image',class {src='';decode(){return new Promise<void>(resolve=>decodes.push(resolve));}});
      const view=render(<PersonPortrait person={mio('a')} current={avA} items={[avA]} revision="r1"/>);
      await waitFor(()=>expect(decodes).toHaveLength(1));
      // Not decoded yet: initials, never an empty image.
      expect(portrait().querySelector('img')).toBeNull();expect(portrait().textContent).toBe('하미');
      await act(async()=>{decodes[0]!();});
      await waitFor(()=>expect(visibleImages()).toEqual(['https://example.invalid/portrait/a']));
      view.rerender(<PersonPortrait person={mio('b')} current={avA} items={[avA]} revision="r1"/>);
      await waitFor(()=>expect(decodes).toHaveLength(2));
      expect(visibleImages()).toEqual(['https://example.invalid/portrait/a']);
      expect(portrait().querySelector('img[src$="/portrait/b"]')).toBeNull();
      await act(async()=>{decodes[1]!();});
      // The new image loads in the hidden slot; the old one stays until it has loaded.
      const next=await waitFor(()=>{const node=portrait().querySelector('img[src$="/portrait/b"]');expect(node).not.toBeNull();return node!;});
      expect(visibleImages()).toEqual(['https://example.invalid/portrait/a']);
      fireEvent.load(next);
      await waitFor(()=>expect(visibleImages()).toEqual(['https://example.invalid/portrait/b']));
    });

    it('shows initials only and requests nothing in privacy mode',async()=>{
      localStorage.setItem(PRIVACY_MODE_KEY,'1');
      render(<PersonPortrait person={mio('a')} current={avA} items={[avA]} revision="r1"/>);
      await act(async()=>{});
      expect(homeCalls()).toHaveLength(0);expect(cropCalls()).toHaveLength(0);
      expect(portrait().querySelector('img')).toBeNull();expect(portrait().textContent).toBe('하미');
    });

  });

  it('removes AV from the type tabs while privacy mode is enabled',async()=>{
    localStorage.setItem('lakomics.mobile.privacyMode','1');
    render(<Collections {...props}/>);
    await waitFor(()=>expect(screen.queryByRole('radio',{name:'AV'})).toBeNull());
    expect(screen.getByRole('radio',{name:'게임'})).toBeTruthy();
  });
});

let stopWorkImages: (() => void) | undefined;
beforeEach(() => { stopWorkImages = workImageLoads(); });
afterEach(() => { stopWorkImages?.(); });
