import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {finishStartupTiming,observeStartupSplash,resetStartupTimingForTests,startupMark,startupRequest,startupRoute} from './startupPerf';
import {resetPerfEnabledForTests} from './perfEnabled';

let now:number,request:ReturnType<typeof vi.fn>;
beforeEach(()=>{
  resetPerfEnabledForTests();
  now=20;vi.spyOn(performance,'now').mockImplementation(()=>now);
  request=vi.fn();window.LakomicsNative={request,cancel:vi.fn(),perfEnabled:()=>true};
  resetStartupTimingForTests();
});
afterEach(()=>{delete window.LakomicsNative;document.body.innerHTML='';vi.restoreAllMocks();});
it('does no timing, observation or logging when disabled',()=>{
  window.LakomicsNative!.perfEnabled=()=>false;
  const observer=vi.spyOn(window,'MutationObserver');
  startupMark('firstReactRenderMs');expect(startupRequest('api',{path:'/v1/library/assets'})).toBeUndefined();
  observeStartupSplash();finishStartupTiming();
  expect(observer).not.toHaveBeenCalled();expect(performance.now).not.toHaveBeenCalled();expect(request).not.toHaveBeenCalled();
});
it('emits one summary with navigation offsets, cancellations, exact reissues and page counts',()=>{
  startupMark('firstReactRenderMs');
  const path='/v1/collections?type=manga&limit=48&cursor=secret';
  const cancel=startupRequest('api',{path});now=50;cancel?.('canceled');cancel?.('ok');
  now=60;const retry=startupRequest('api',{path});now=80;retry?.('ok');
  now=90;startupRequest('api',{path:'/v1/collections?type=manga&limit=48&cursor=another-secret'});
  startupMark('homeReadyMs');now=110;startupMark('viewportImagesReadyMs');
  now=120;finishStartupTiming();finishStartupTiming();
  const payloads=request.mock.calls.map(call=>JSON.parse(call[2]));
  expect(payloads.filter(p=>p.event==='startup')).toEqual([expect.objectContaining({
    firstReactRenderMs:20,homeReadyMs:90,viewportImagesReadyMs:110,splashEndMs:120,
    requests:[{name:'collections.manga',firstStartMs:20,firstEndMs:50,lastEndMs:80,issued:3,cancelled:1,reissued:1,pending:1}],
  })]);
  expect(JSON.stringify(payloads)).not.toContain('secret');
  expect(startupRequest('notesState',{})).toBeUndefined();
});
it('never logs dynamic route segments, query strings or arbitrary operation names',()=>{
  expect(startupRoute('api',{path:'/v1/library/assets?token=secret'})).toBe('library.assets');
  expect(startupRoute('api',{path:'/v1/home/covers/private-name/media-ticket?token=secret'})).toBe('home.coverTicket');
  expect(startupRoute('api',{path:'/v1/collections/private-title?token=secret'})).toBe('collections.work');
  expect(startupRoute('api',{path:'/v1/collections?type=private-title'})).toBe('collections');
  expect(startupRoute('private-title',{})).toBe('other');
});
it.each([
  ['/v1/albums/commands','albums.commands'],
  ['/v1/albums/baseline?after=private','albums.baseline'],
  ['/v1/albums/changes','albums.changes'],
  ['/v1/classifications/authority/commands','classifications.authority.commands'],
  ['/v1/classifications/authority/baseline','classifications.authority.baseline'],
  ['/v1/classifications/authority/changes','classifications.authority.changes'],
  ['/v1/home/upcoming/wishlist','home.upcoming.wishlist'],
  ['/v1/collections/bindings/status','collections.bindings.status'],
  ['/v1/collections/bindings/search/kakao?query=private','collections.bindings.search.kakao'],
  ['/v1/collections/bindings/search/mangadex?query=private','collections.bindings.search.mangadex'],
  ['/v1/collections/bindings/requests?collectionId=private','collections.bindings.requests'],
  ['/v1/collections/bindings/requests/private/cancel','collections.bindings.requests'],
  ['/v1/library/assets?subtree=1&classification_id=private','library.assets.subtree'],
  ['/v1/library/assets?tag=private','library.assets.search'],
  ['/v1/library/assets?artist=private','library.assets.search'],
  ['/v1/library/assets?classification_id=private','library.assets'],
  ['/v1/library/search/description?q=private','library.search.description'],
  ['/v1/collections/bindings/search/private?query=private','collections.detail'],
  ['/v1/collections/private-id?token=private','collections.work'],
  ['/v1/collections/people/private-id','collections.people'],
  ['/v1/collections/private-id/artworks/private-art/media-ticket','collections.artworkTicket'],
  ['/v1/collections/authority/status','collections.authority.status'],
  ['/v1/collections/authority/baseline?after=private','collections.authority.baseline'],
  ['/v1/collections/authority/changes?after=private','collections.authority.changes'],
  ['/v1/collections/authority/trash','collections.authority.trash'],
  ['/v1/collections/authority/commands','collections.authority.commands'],
  ['/v1/collections/personal-edits','collections.personal-edits'],
  ['/v1/collections/releases','collections.releases'],
  ['/v1/collections/releases/acknowledge','collections.releases.acknowledge'],
  ['/v1/collections/status','collections.status'],
])('classifies %s without retaining any query or identity',(path,name)=>{
  expect(startupRoute('api',{path})).toBe(name);
});
