import {afterEach,beforeEach,expect,it,vi} from 'vitest';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native}));
import {startCollectionWarm} from './collectionWarm';
import {START_DELAY} from './warmScheduler';
import {setWarmEnabled} from './thumbnailWarm';
import {artworkTicket} from './collectionArtwork';
import {clearMediaCache} from './media';
import type {CollectionSummary} from './collectionModel';
const KEY='lakomics.mobile.collectionWarm';
let stop:(()=>void)|undefined,generation:string,revision:string,battery:{charging:boolean;level:number;powerSave:boolean};
let items:CollectionSummary[],delay:number,active:number,peak:number;
const cache=new Set<string>();
const key=(item:Record<string,unknown>)=>JSON.stringify(item.assetId?['asset',item.assetId]:[item.collectionId,item.artworkId,item.variant,item.digest||item.revision]);
const work=(i:number):CollectionSummary=>({id:`c${i}`,name:`Work ${i}`,type:'game',showcase:false,selectedWorkArtworkId:'cover',spineArtworkId:'spine'});
const downloads=()=>mocks.native.mock.calls.filter(([op])=>op==='collectionArtwork'||op==='thumbnail');
const pages=()=>mocks.api.mock.calls.filter(([path])=>path.startsWith('/v1/collections?'));
const progress=()=>JSON.parse(localStorage.getItem(KEY)??'null');
const advance=async(ms=START_DELAY+500)=>{await vi.advanceTimersByTimeAsync(ms);};
beforeEach(()=>{
  vi.useFakeTimers();localStorage.clear();setWarmEnabled(true);cache.clear();generation='account-a/cache-1';revision='r1';
  battery={charging:false,level:80,powerSave:false};items=[work(1),work(2)];delay=0;active=0;peak=0;
  mocks.api.mockImplementation(async(path:string)=>{
    if(path==='/v1/collections/status')return {revision};
    const params=new URL(path,'https://fixture.invalid').searchParams,offset=Number(params.get('cursor')??0);
    const list=items.filter(item=>item.type===params.get('type'));
    return {ready:true,revision,items:list.slice(offset,offset+48),nextCursor:offset+48<list.length?String(offset+48):null};
  });
  mocks.native.mockImplementation(async(op:string,payload:Record<string,unknown>,signal?:AbortSignal)=>{
    if(op==='status')return {battery};
    if(op==='collectionArtworksCached')return {generation,cachedIndices:(payload.items as Record<string,unknown>[]).flatMap((item,index)=>cache.has(key(item))?[index]:[])};
    active++;peak=Math.max(peak,active);
    try{
      if(delay)await new Promise<void>((resolve,reject)=>{const timer=setTimeout(resolve,delay);signal?.addEventListener('abort',()=>{clearTimeout(timer);reject(new DOMException('Cancelled','AbortError'));},{once:true});});
      if(signal?.aborted)throw new DOMException('Cancelled','AbortError');
      cache.add(key(payload));return {url:'https://app.lakomics.local/media-cache/0/test'};
    }finally{active--;}
  });
});
afterEach(()=>{stop?.();stop=undefined;clearMediaCache();vi.useRealTimers();vi.restoreAllMocks();vi.unstubAllGlobals();mocks.api.mockReset();mocks.native.mockReset();});
it('resumes a partially downloaded page across restart without duplicate downloads',async()=>{
  delay=1000;stop=startCollectionWarm('endpoint');await advance(START_DELAY+1100);expect(cache.size).toBe(2);stop();
  delay=0;stop=startCollectionWarm('endpoint');await advance();expect(cache.size).toBe(4);
  expect(downloads().filter(([,p])=>p.collectionId==='c1')).toHaveLength(2);expect(progress().completedAt).not.toBeNull();
});
it('cancels in-flight warming for a foreground cover and waits until it finishes',async()=>{
  delay=5000;stop=startCollectionWarm('endpoint');await advance(START_DELAY+1);expect(active).toBe(2);
  const visible=artworkTicket(work(99),'cover','r1',false,new AbortController().signal);await advance(0);
  expect(active).toBe(1);const before=downloads().length;await advance(4000);expect(downloads()).toHaveLength(before);
  await advance(1000);await visible;delay=0;await advance(3100);expect(progress().completedAt).not.toBeNull();
});
it('cache clear wakes a running owner without an app restart',async()=>{
  stop=startCollectionWarm('endpoint');await advance();mocks.native.mockClear();generation='cache-2';cache.clear();clearMediaCache();await advance(3500);
  expect(downloads()).toHaveLength(4);expect(progress().generation).toBe('cache-2');
});
it.each([{type:'cellular'},{saveData:true}])('does not warm a metered/data-saving link %j',async connection=>{
  vi.stubGlobal('navigator',{...navigator,connection});stop=startCollectionWarm('endpoint');await advance();expect(mocks.api).not.toHaveBeenCalled();
});
it('power loss interrupts a running pair, then waits for charging',async()=>{
  delay=5000;stop=startCollectionWarm('endpoint');await advance(START_DELAY+1);
  battery={charging:false,level:20,powerSave:false};window.dispatchEvent(new Event('lakomics-power'));await advance(3500);expect(active).toBe(0);
  const before=downloads().length;await advance(60_000);expect(downloads()).toHaveLength(before);
  battery={charging:true,level:20,powerSave:false};delay=0;window.dispatchEvent(new Event('lakomics-power'));await advance();expect(progress().completedAt).not.toBeNull();
});
it('a failed download cancels its sibling before a foreground request can arrive',async()=>{
  delay=10_000;const original=mocks.native.getMockImplementation()!;
  mocks.native.mockImplementation((op,payload,signal)=>op==='collectionArtwork'&&payload.artworkId==='cover'?Promise.reject(new Error('offline')):original(op,payload,signal));
  stop=startCollectionWarm('endpoint');await advance(START_DELAY+1);expect(active).toBe(0);expect(progress().completedAt).toBeNull();
});
it('does not mark a page done when native replies without durable cache bytes',async()=>{
  const original=mocks.native.getMockImplementation()!;
  mocks.native.mockImplementation((op,payload,signal)=>op==='collectionArtwork'?Promise.resolve({url:'https://example.invalid/temporary'}):original(op,payload,signal));
  stop=startCollectionWarm('endpoint');await advance();expect(progress().completedAt).toBeNull();expect(pages()).toHaveLength(1);
});
