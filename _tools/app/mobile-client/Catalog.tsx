import { useDelayedBusy } from "../src/shared/useDelayedBusy";
import {useLongPress} from '../src/shared/useLongPress';
import {displayCount} from '../src/shared/displayDate';
import { BusyLabel } from "../src/shared/ui/BusyLabel";
import {useHorizontalWheel} from '../src/shared/ui/useHorizontalWheel';
import {usePublicationCheck} from './usePublicationCheck';
import {useCallback,useEffect,useLayoutEffect,useMemo,useRef,useState,type ReactNode,type MutableRefObject} from 'react';
import {beginScreenTiming,screenReady} from './perf';
import {useAppendArrivals,useLevelMotion} from './motion';
import {swapSegment,type ViewSwap} from '../src/shared/motion/viewSwap';
import {BookmarkToggle} from '../src/shared/ui/BookmarkToggle';
import {catalogDisplayTitle} from '../src/manga/catalogDisplayTitle';
import {BookOpenIcon,MagnifyingGlassIcon,FunnelIcon,AdjustmentsHorizontalIcon,XMarkIcon} from '@heroicons/react/24/outline';
import {BookmarkIcon as BookmarkSolidIcon} from '@heroicons/react/24/solid';
import {TopBar,TopBarSearch} from './TopBar';
import {ArrowPathIcon} from '@heroicons/react/24/outline';
import {syncedLabel} from './CatalogRefresh';
import {Badge,SectionLabel,SegmentedControl,Button,EmptyState,IconButton} from './ui';
import {ViewOptionsSection} from '../src/shared/ui/ViewOptionsSection';
import {api,errorText,native} from './transport';
import {batteryAllowsWarm,warmEnabled,type BatteryState} from './thumbnailWarm';
import {meteredConnection,warmConnection} from './warmNetwork';
import {CatalogCover,catalogCoversKnown,prepareCatalogCovers} from './CatalogCover';
import {IMAGE_READY_CAP_MS} from '../src/shared/motion/viewportImages';
import {catalogScreenTiming} from './catalogPerf';
import {CatalogReader} from './CatalogReader';
import {useTabletCatalogMasked} from './catalogMask';
import {CatalogRefreshBanner,useCatalogRefresh,useNow} from './CatalogRefresh';
import {BottomSheet} from './BottomSheet';
import {usePullToRefresh} from './usePullToRefresh';
import {useSectionShade} from './SectionShade';
import {Scrubber} from './Scrubber';
import {CatalogSettings} from './CatalogSettings';
import {CatalogIndex} from './CatalogIndex';
import {useMangaIndex} from './useMangaIndex';
import {mangaIndexQuery,withMangaIndexQuery} from '../src/manga/mangaIndexModel';
import type {MangaIndexIdentity} from '../src/library/types';
import {CatalogDuplicates,DuplicateReviewEntry,useDuplicateCount} from './CatalogDuplicates';
import {useBookmarks,usePendingRetry} from './useBookmarks';
import {BOOKMARK_CONTRACT_VERSION,type BookmarkAuthority} from './bookmarkOutbox';
import {DEFAULT_CATALOG_QUERY,catalogPath,catalogPathIssue,catalogDetailPath,catalogEditionsPath,catalogReaderPath,catalogTagQuery,catalogError,supportsDisplayPreferences,supportsSuggestions,supportsRepresentativeWrite,catalogRepresentativeBody,CATALOG_REPRESENTATIVE_PATH,type CatalogRepresentativeReply,catalogSuggestionPath,suggestionQuery,utf8Bytes,SUGGESTION_LIMIT,SUGGESTION_TEXT_MAX_BYTES,type CatalogSuggestion,type CatalogQuery,type CatalogItem,type CatalogPage,type CatalogDetail,type CatalogEditions,type CatalogReaderManifest} from './catalogModel';
import {DEFAULT_CATALOG_PREFERENCES,EXCLUDED_TAG_MAX,catalogPreferencesFit,validExcludedTag,clearCatalogPreferences,readCatalogPreferences,writeCatalogPreferences,type CatalogPreferences} from './catalogPreferences';
import {BOOKMARK_SORT_OPTIONS,readBookmarkSort,writeBookmarkSort,type BookmarkSort} from '../src/manga/bookmarkSort';
import './Catalog.css';
import {CatalogCard as ArrivingCard} from './CatalogCard';
import {Somi} from './Somi';
import {BookmarkSourceSwitch,readBookmarkSource,writeBookmarkSource,type BookmarkSource} from '../src/manga/BookmarkSourceSwitch';
import {CATALOG_SOURCES,type CatalogSource} from './catalogSources';

function lruGet<K,V>(map:Map<K,V>,key:K){const value=map.get(key);if(value!==undefined){map.delete(key);map.set(key,value);}return value;}
function lruSet<K,V>(map:Map<K,V>,key:K,value:V,limit:number){map.delete(key);map.set(key,value);while(map.size>limit)map.delete(map.keys().next().value!);}


/** The one background reader-manifest request for the currently selected work. */
type ReaderPrefetch={cacheKey:string;owner:string;controller:AbortController;promise:Promise<CatalogReaderManifest>};
function readerCacheKey(item:Pick<CatalogItem,'provider'|'providerWorkId'>,revision:string,filterKey:string){return `${revision}:${filterKey}:${item.provider}:${item.providerWorkId}`;}
const PROGRESSIVE_THRESHOLD_PAGES=24;
const PROGRESSIVE_INITIAL_PAGES=20;
const HOT_SORT_OPTIONS=[
  {value:'hotDay' as const,label:'오늘',ariaLabel:'오늘 인기'},
  {value:'hotWeek' as const,label:'주간',ariaLabel:'주간 인기'},
  {value:'hotMonth' as const,label:'월간',ariaLabel:'월간 인기'},
];

/** Covers readied before a replacing list commits: the portrait first screen. */
const FIRST_SCREEN_COVERS=12;
/** Hidden background prewarm per-cover timeout: long enough for an uncached CDN download. */
const WARM_COVER_CAP_MS=10_000;
/** The cover revision a page without a publication revision is shown under (see `revision` below). */
const NO_REVISION='0'.repeat(64);
const SOURCES=CATALOG_SOURCES;
function CatalogContent({combined,active,visible=active,prefetch=false,paused,backRef,endpoint='',openDuplicates=0,onReturnHome,source,onSourceChange,onReady,bookmarkSwitch,sectionSource}:{combined?:boolean;active:boolean;visible?:boolean;prefetch?:boolean;paused:boolean;backRef:MutableRefObject<(()=>boolean)|null>;endpoint?:string;
  /** Bumped by Home's 중복 판본 tile: opens the duplicate-edition review. */
  openDuplicates?:number;
  /** Set while 중복 검토 was opened from Home: closing it returns there. */
  onReturnHome?:()=>void;source?:CatalogSource;onSourceChange?(source:CatalogSource):void;onReady?():void;bookmarkSwitch?:ReactNode;sectionSource?:CatalogSource}){
  const editionWheel=useHorizontalWheel();
  const [bookmarkSort,setBookmarkSort]=useState<BookmarkSort>(readBookmarkSort);
  const [preferences,setPreferences]=useState<CatalogPreferences>(()=>readCatalogPreferences(endpoint));
  const [query,setQuery]=useState<CatalogQuery>(()=>({...DEFAULT_CATALOG_QUERY,...preferences})),[draft,setDraft]=useState('');
  const [settings,setSettings]=useState(false);
  const [indexFilter,setIndexFilter]=useState<MangaIndexIdentity|null>(null);
  const [duplicates,setDuplicates]=useState(false);
  useEffect(()=>{if(openDuplicates)setDuplicates(true);},[openDuplicates]);
  const closeDuplicates=useCallback(()=>{setDuplicates(false);onReturnHome?.();},[onReturnHome]);
  const duplicateCount=useDuplicateCount(settings, endpoint);
  const [preferenceCheck,setPreferenceCheck]=useState(0);
  // The list is the first page plus the pages appended while scrolling.
  const [more,setMore]=useState<{items:CatalogItem[];nextCursor:string|null}|null>(null);
  const [moreBusy,setMoreBusy]=useState(false),[moreError,setMoreError]=useState('');
  const [sheet,setSheet]=useState<'view'|null>(null);
  const moreRequest=useRef<AbortController|null>(null);
  const restartedFor=useRef<string|null>(null);
  const [page,setPage]=useState<CatalogPage|null>(null),[refresh,setRefresh]=useState(0);
  const [busy,setBusy]=useState(false),[error,setError]=useState(''),[countError,setCountError]=useState('');
  const [countRetry,setCountRetry]=useState(0);
  const [selected,setSelected]=useState<CatalogItem|null>(null),[detail,setDetail]=useState<CatalogDetail|null>(null);
  const selectedKey=selected?`${selected.provider}:${selected.providerWorkId}`:null;
  const [heldDetail,setHeldDetail]=useState<{context:string;publicationRevision:string;filterKey:string}|null>(null);
  const [detailError,setDetailError]=useState(''),[detailRefresh,setDetailRefresh]=useState(0);
  const [editions,setEditions]=useState<CatalogEditions|null>(null),[editionCursor,setEditionCursor]=useState<string|null>(null),[editionError,setEditionError]=useState('');
  const privacy = useTabletCatalogMasked();
  const listEnabled=!paused&&(active||(prefetch&&!privacy));
  const warmStatusAttempted=useRef(false),warmListAttempted=useRef(false);
  const warmCoversAttempted=useRef(false);
  const listPending=useRef(false);
  const [reader,setReader]=useState<CatalogReaderManifest|null>(null),[readerBusy,setReaderBusy]=useState(false),[readerError,setReaderError]=useState('');
  const shownScope=useRef<CatalogQuery['scope']|null>(null),swapOwner=useRef({}).current;
  const section=useRef<HTMLElement>(null),committed=useRef(''),list=useRef<HTMLDivElement>(null),scroll=useRef(0),publication=useRef<string|null>(null);
  const authorityCursor=useRef<number|null|undefined>(undefined);
  const published=page?.publicationRevision;
  const statusPath='/v1/mobile-catalog/status';

  const [capability,setCapability]=useState<'checking'|'supported'|'unsupported'|'failed'>('checking');
  const [capabilityRetry,setCapabilityRetry]=useState(0);
  // Tag autocomplete, offered only by a server that advertises it.
  const [suggestable,setSuggestable]=useState(false);
  const [refreshSupported,setRefreshSupported]=useState(false);
  // Representative-edition choice (parity U23): the server republishes at once; the PC applies it later.
  const [representativeWritable,setRepresentativeWritable]=useState(false);
  const [representativeSaving,setRepresentativeSaving]=useState(false),[representativeError,setRepresentativeError]=useState<{message:string;selected:string|null}|null>(null);
  const ownPublication=useRef<string|null>(null);
  const [suggestOpen,setSuggestOpen]=useState(false),[options,setOptions]=useState<CatalogSuggestion[]>([]),[activeOption,setActiveOption]=useState(-1);
  const [searchOpen,setSearchOpen]=useState(false);
  const suggestRequest=useRef(0),searchInput=useRef<HTMLInputElement>(null),suggestionList=useRef<HTMLUListElement>(null);
  const activePreferences=preferences.categories!==null||preferences.excludedTags.length>0;
  const [authority,setAuthority]=useState<BookmarkAuthority|null>(null);
  const onStatus=useCallback((reply:unknown,changed:boolean)=>{
    // The authority is re-read on every check, because a server can start or stop
    // advertising the write capability without the publication moving.
    const status=reply as {authorityLibraryId?:string|null;authorityEpoch?:number|null;authorityContractVersion?:number|null;authorityCursor?:number|null;capabilities?:{bookmarkWrite?:boolean;refreshRequest?:boolean}};
    setCapability(supportsDisplayPreferences(status)?'supported':'unsupported');
    setSuggestable(supportsSuggestions(status));
    setRefreshSupported(status.capabilities?.refreshRequest===true);
    setRepresentativeWritable(supportsRepresentativeWrite(status));
    const epoch=status.authorityEpoch;
    const nextCursor=typeof status.authorityCursor==='number'?status.authorityCursor:null;
    const bookmarkChanged=authorityCursor.current!==undefined&&authorityCursor.current!==nextCursor;
    authorityCursor.current=nextCursor;
    setAuthority(status.authorityLibraryId!=null&&status.capabilities?.bookmarkWrite===true&&typeof epoch==='number'&&epoch>=1
      ?{libraryId:status.authorityLibraryId,epoch,contractVersion:status.authorityContractVersion??BOOKMARK_CONTRACT_VERSION}
      :null);
    const next=(reply as {publicationRevision?:string|null}).publicationRevision;
    // This device's own representative choice republished the catalog: refresh in place
    // instead of closing the open work.
    if(changed&&next&&next===ownPublication.current){ownPublication.current=null;refreshBookmarks();}
    else if(changed)reload();
    else if(bookmarkChanged)refreshBookmarks();
  },[selected]);
  const searchMode=capability==='supported';
  const suggestions=suggestable&&searchMode;
  useEffect(()=>{
    // Only typing asks: 120 ms after the last keystroke, and a reply that is no longer
    // the latest request is dropped even when the transport ignores the abort.
    const text=draft.trim(),request=++suggestRequest.current;
    if(!suggestions||!suggestOpen||!active||paused||!text||utf8Bytes(text)>SUGGESTION_TEXT_MAX_BYTES){setOptions([]);setActiveOption(-1);return;}
    const controller=new AbortController();
    const timer=window.setTimeout(()=>{
      void api<{items?:CatalogSuggestion[]}>(catalogSuggestionPath(text,query.revealBlocked),controller.signal).then(reply=>{
        if(controller.signal.aborted||request!==suggestRequest.current)return;
        setOptions(Array.isArray(reply.items)?reply.items.slice(0,SUGGESTION_LIMIT):[]);setActiveOption(-1);
      }).catch(()=>{if(!controller.signal.aborted&&request===suggestRequest.current)setOptions([]);});
    },120);
    return()=>{window.clearTimeout(timer);controller.abort();};
  },[draft,suggestions,suggestOpen,active,paused,query.revealBlocked]);
  useEffect(()=>{
    if(activeOption<0)return;
    suggestionList.current?.children[activeOption]?.scrollIntoView?.({block:'nearest'});
  },[activeOption]);
  const listboxOpen=suggestions&&suggestOpen&&options.length>0;
  usePublicationCheck(active&&!paused&&!reader,statusPath,published,onStatus,30_000,{
    retryKey:capabilityRetry,
    onError:()=>setCapability(current=>current==='checking'?'failed':current),
  });
  useEffect(()=>{
    // The hidden list needs the capability decision, but must never subscribe to polling.
    if(active||!listEnabled||capability!=='checking'||warmStatusAttempted.current)return;
    warmStatusAttempted.current=true;
    const controller=new AbortController();
    void api(statusPath,controller.signal).then(reply=>{if(!controller.signal.aborted)onStatus(reply,false);},()=>{if(!controller.signal.aborted)setCapability('failed');});
    return()=>controller.abort();
  },[active,listEnabled]);
  const bookmarks=useBookmarks({active:active&&!paused,authority});
  const index=useMangaIndex({active:active&&!paused,open:settings,authority,query,revision:refresh});
  const catalogQuery={...query,text:withMangaIndexQuery(query.text,mangaIndexQuery(indexFilter)),sort:indexFilter&&query.scope!=='bookmarked'?'latest' as const:query.sort};
  const pendingWork=selected?bookmarks.hasPending(selected.provider,selected.providerWorkId):false;
  usePendingRetry(active&&!paused,pendingWork,bookmarks.flush);
  const pageCache=useRef(new Map<string,CatalogPage>()),detailCache=useRef(new Map<string,CatalogDetail>()),editionCache=useRef(new Map<string,CatalogEditions>()),readerCache=useRef(new Map<string,CatalogReaderManifest>());
  // Detail, edition and reader caches are keyed by the filter identity as well as the
  // publication. A work the user just excluded is rejected by the server for this
  // filter, so a cache entry written under a wider filter must not be served for it.
  const filterKey=JSON.stringify([query.categories,query.excludedTags]);
  // A device exclusion refreshes the list while the open work keeps its original read context.
  const detailContext=heldDetail?.context??page?.context;
  const detailRevision=heldDetail?.publicationRevision??page?.publicationRevision;
  const detailFilterKey=heldDetail?.filterKey??filterKey;
  const tagPress=useLongPress({enabled:capability==='supported',onLongPress:({target})=>{
    const button=target instanceof Element?target.closest<HTMLElement>('[data-tag-namespace]'):null;
    if(!button)return;
    const tag={namespace:button.dataset.tagNamespace!,value:button.dataset.tagValue!};
    if(tag.namespace==='language')return;
    const excluded=preferences.excludedTags.some(item=>item.namespace===tag.namespace&&item.value===tag.value);
    if(!validExcludedTag(tag)){setReaderError('이 태그는 회피 태그로 저장할 수 없습니다.');return;}
    const next={...preferences,excludedTags:excluded?preferences.excludedTags.filter(item=>item.namespace!==tag.namespace||item.value!==tag.value):[...preferences.excludedTags,tag]};
    if(!excluded&&(next.excludedTags.length>EXCLUDED_TAG_MAX||!catalogPreferencesFit(next))){setReaderError('회피 태그가 너무 많습니다.');return;}
    if(!detailContext||!detailRevision)return;
    setHeldDetail({context:detailContext,publicationRevision:detailRevision,filterKey:detailFilterKey});
    setReaderError('');
    setPreferences(next);writeCatalogPreferences(endpoint,next);
    for(const controller of prefetches.current.values())controller.abort();
    prefetches.current.clear();pageCache.current.clear();
    resetMore();scroll.current=0;
    setQuery(current=>({...current,categories:next.categories,excludedTags:next.excludedTags}));
  }});
  const prefetches=useRef(new Map<string,AbortController>()),readerRequest=useRef<AbortController|null>(null),readerPrefetch=useRef<ReaderPrefetch|null>(null);
  // A setting this server cannot honor must not become an unfiltered list.
  const preferencesBlocked=activePreferences&&capability==='unsupported';
  const path=catalogPath(catalogQuery,null,{searchMode}),key=`${path}:${refresh}`;
  // A composed request the server or the native transport would reject is reported
  // instead of sent, so an over-long filter cannot fail silently.
  const wireIssue=catalogPathIssue(catalogQuery,{searchMode});

  // The list waits for the capability decision, so it is fetched once with the right
  // search mode. Ordinary browsing also waits, but only for this one reply.
  const listReady=(capability==='supported'||capability==='unsupported')&&!preferencesBlocked&&wireIssue==='none';

  const readerOwner = `${active}:${paused}:${selected?.provider ?? ''}:${selected?.providerWorkId ?? ''}:${page?.publicationRevision ?? ''}:${page?.context ?? ''}:${key}`;
  const currentReaderOwner = useRef(readerOwner); currentReaderOwner.current = readerOwner;
  useEffect(() => {
    readerRequest.current?.abort(); readerRequest.current = null;
    readerPrefetch.current?.controller.abort(); readerPrefetch.current = null;
    setReader(null); setReaderBusy(false); setReaderError('');
    return () => { readerRequest.current?.abort(); readerPrefetch.current?.controller.abort(); };
  }, [readerOwner]);

  const resetPublicationCaches=(revision:string|null)=>{
    if(publication.current&&revision&&publication.current!==revision){pageCache.current.clear();detailCache.current.clear();editionCache.current.clear();readerCache.current.clear();}
    if(revision)publication.current=revision;
  };
  const prefetchNext=(result:CatalogPage)=>{
    if(!active||paused)return;
    if(!result.nextCursor||!result.publicationRevision)return;const next=catalogPath(catalogQuery,result.nextCursor,{searchMode});
    if(pageCache.current.has(next)||prefetches.current.has(next))return;
    const controller=new AbortController();prefetches.current.set(next,controller);
    void api<CatalogPage>(next,controller.signal).then(value=>{if(!controller.signal.aborted&&value.publicationRevision===result.publicationRevision)lruSet(pageCache.current,next,value,12);}).catch(()=>{}).finally(()=>{if(prefetches.current.get(next)===controller)prefetches.current.delete(next);});
  };
  useEffect(()=>()=>{for(const controller of prefetches.current.values())controller.abort();readerRequest.current?.abort();readerPrefetch.current?.controller.abort();},[]);
  useEffect(()=>{
    if(!listEnabled||!listReady||committed.current===key)return;
    if(!active){if(warmListAttempted.current)return;warmListAttempted.current=true;}
    const cached=lruGet(pageCache.current,path);
    // A list replacing a shown one (카탈로그 ⇄ 북마크, a new sort) keeps the old cards until the new
    // first screen's covers are decoded, capped like the PC's first viewport, so the new cards never
    // appear as empty boxes that fill in one by one.
    const replacing=!!page&&active;
    const firstScreen=(value:CatalogPage)=>value.items.slice(0,FIRST_SCREEN_COVERS);
    const controller=new AbortController(),scope=query.scope;
    // 카탈로그 ⇄ 북마크 is a segment switch: the shared view swap moves the prepared list in from the
    // side of the chosen source once it commits; other replacements (sort, language) commit in place.
    let swap:ViewSwap|null=null;
    const present=(apply:()=>void)=>{
      const commit=()=>{if(controller.signal.aborted)return;shownScope.current=scope;apply();};
      const from=shownScope.current;
      if(!replacing||from===null||from===scope){commit();return;}
      const forward=SOURCES.findIndex(source=>source.value===scope)>=SOURCES.findIndex(source=>source.value===from);
      swap=swapSegment(swapOwner,{forward,target:list.current,still:list.current?.querySelector<HTMLElement>(':scope > .section-shade-rows, :scope > .ui-section-bar'),commit});
    };
    if(cached&&(!replacing||catalogCoversKnown(firstScreen(cached),cached.publicationRevision??NO_REVISION))){
      present(()=>{resetPublicationCaches(cached.publicationRevision);committed.current=key;resetMore();setPage(cached);setBusy(false);setError('');});
      return()=>{controller.abort();swap?.cancel();};
    }
    listPending.current=true;setBusy(true);setError('');setCountError('');
    void (cached?Promise.resolve(cached):api<CatalogPage>(path,controller.signal)).then(async result=>{
      if(controller.signal.aborted)return;
      if(replacing)await prepareCatalogCovers(firstScreen(result),result.publicationRevision??NO_REVISION,controller.signal,IMAGE_READY_CAP_MS);
      if(controller.signal.aborted)return;
      resetPublicationCaches(result.publicationRevision);lruSet(pageCache.current,path,result,12);
      present(()=>{committed.current=key;resetMore();setPage(result);setBusy(false);if(list.current)list.current.scrollTop=0;});
    }).catch(reason=>{if(!controller.signal.aborted){setError(catalogError(reason)||errorText(reason));setBusy(false);}}).finally(()=>{if(!controller.signal.aborted)listPending.current=false;});
    return()=>{controller.abort();swap?.cancel();listPending.current=false;};
  },[listEnabled,key,path,query,listReady]);
  useEffect(()=>{
    if(active||!prefetch||paused||privacy||!page||committed.current!==key||warmCoversAttempted.current)return;
    const controller=new AbortController(),connection=warmConnection();
    const allowed=()=>!controller.signal.aborted&&document.visibilityState!=='hidden'&&navigator.onLine!==false&&!meteredConnection()&&warmEnabled();
    if(!allowed())return;
    // One low-priority pass after the hidden first page commits. A foreground
    // activation cancels it; nearby cards then join any already prepared covers.
    let idle:number|undefined,timer=0;
    const stop=()=>{controller.abort();if(idle!==undefined)window.cancelIdleCallback?.(idle);window.clearTimeout(timer);};
    const prepare=async()=>{
      if(!allowed())return;
      warmCoversAttempted.current=true;
      const status=await native<{battery?:BatteryState}>('status',{},controller.signal);
      if(!allowed()||!batteryAllowsWarm(status.battery))return;
      // Sequential tickets keep this hidden work below foreground image traffic.
      for(const item of page.items.slice(0,FIRST_SCREEN_COVERS)){
        if(!allowed())return;
        const ticket=new AbortController(),cancel=()=>ticket.abort();
        controller.signal.addEventListener('abort',cancel,{once:true});
        try{await prepareCatalogCovers([item],page.publicationRevision??NO_REVISION,ticket.signal,WARM_COVER_CAP_MS,false);}
        finally{ticket.abort();controller.signal.removeEventListener('abort',cancel);}
      }
    };
    const run=()=>{void prepare().catch(()=>{}).finally(()=>controller.abort());};
    // Android WebView may never grant an idle period on a still page; the timeout bounds the wait.
    if(window.requestIdleCallback)idle=window.requestIdleCallback(run,{timeout:1000});
    else timer=window.setTimeout(run,0);
    const visibility=()=>{if(document.visibilityState==='hidden')stop();};
    const events=['lakomics-pause','lakomics-power','lakomics-network','offline','lakomics-thumbnail-warm-toggle'];
    events.forEach(event=>window.addEventListener(event,stop));
    document.addEventListener('visibilitychange',visibility);
    connection?.addEventListener?.('change',stop);
    return()=>{stop();events.forEach(event=>window.removeEventListener(event,stop));document.removeEventListener('visibilitychange',visibility);connection?.removeEventListener?.('change',stop);};
  },[active,prefetch,paused,privacy,page,key]);
  useEffect(()=>{
    // A canceled/failed warm-up gets the ordinary user-initiated retry. A live
    // warm request keeps its owner through activation and is never duplicated.
    if(active&&warmListAttempted.current&&!listPending.current&&committed.current!==key)setRefresh(value=>value+1);
  },[active]);
  useEffect(()=>{
    if(active&&!paused&&page&&committed.current===key)prefetchNext(page);
    else {for(const controller of prefetches.current.values())controller.abort();prefetches.current.clear();}
  },[active,paused,page,key]);
  useEffect(()=>{
    if(!active||paused||!listReady||!page?.countToken||page.countStatus==='ready')return;
    const controller=new AbortController(),countToken=page.countToken;setCountError('');
    void api<{publicationRevision:string;totalCount:number}>(`/v1/mobile-catalog/count?${new URLSearchParams({token:countToken})}`,controller.signal).then(count=>{
      if(!controller.signal.aborted)setPage(current=>current?.countToken===countToken&&current.publicationRevision===count.publicationRevision?{...current,totalCount:count.totalCount,countStatus:'ready'}:current);
    }).catch(reason=>{if(!controller.signal.aborted){setCountError(catalogError(reason)||errorText(reason));setPage(current=>current?.countToken===countToken?{...current,countStatus:'unavailable'}:current);}});
    return()=>controller.abort();
  },[active,paused,page?.countToken,countRetry,listReady]);
  useEffect(()=>{
    // Settings is a modal over the catalog, so Back closes it first and leaves the
    // list, its scroll position and the open detail exactly as they were.
    backRef.current=()=>{if(duplicates){closeDuplicates();return true;}if(sheet){setSheet(null);return true;}if(settings){setSettings(false);return true;}if(reader){closeReader();return true;}if(selected){setSelected(null);return true;}return false;};return()=>{backRef.current=null;};
  },[duplicates,sheet,settings,reader,selected,backRef,closeDuplicates]);
  // Back from a work shows the list where it was, before the first paint.
  useLayoutEffect(()=>{if(!selected&&list.current)list.current.scrollTop=scroll.current;},[selected]);
  useEffect(()=>{
    if(!selected||!detailContext||!detailRevision||!active||paused)return;
    const cacheKey=`${detailRevision}:${detailFilterKey}:${selected.provider}:${selected.providerWorkId}`,cached=lruGet(detailCache.current,cacheKey);
    if(cached){setDetail(cached);setDetailError('');return;}
    const controller=new AbortController();setDetail(null);setDetailError('');
    void api<{publicationRevision:string;item:CatalogDetail&{bookmarkRevision?:number}}>(catalogDetailPath(selected,detailContext),controller.signal).then(result=>{if(!controller.signal.aborted&&result.publicationRevision===detailRevision){lruSet(detailCache.current,cacheKey,result.item,48);setDetail(result.item);if(typeof result.item.bookmarkRevision==='number')bookmarks.observe(result.item.provider,result.item.providerWorkId,result.item.bookmarkRevision,result.item.bookmarked);}}).catch(reason=>{if(!controller.signal.aborted)setDetailError(catalogError(reason)||errorText(reason));});
    return()=>controller.abort();
  // Keyed by the work's identity, not the object: a bookmark toggle replaces `selected` with a
  // copy carrying the new mark, and that must not re-run the detail load under the open page.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  },[selectedKey,detailContext,detailRevision,active,paused,detailRefresh,detailFilterKey]);
  useEffect(()=>{
    if(!selected||!detailContext||!detailRevision||!active||paused)return;
    const requestPath=catalogEditionsPath(selected.groupId,detailContext,editionCursor),cacheKey=`${detailRevision}:${detailFilterKey}:${requestPath}`,cached=lruGet(editionCache.current,cacheKey);
    if(cached){setEditions(cached);setEditionError('');return;}
    const controller=new AbortController();setEditionError('');
    void api<CatalogEditions>(requestPath,controller.signal).then(result=>{if(!controller.signal.aborted&&result.publicationRevision===detailRevision){lruSet(editionCache.current,cacheKey,result,48);setEditions(result);}}).catch(reason=>{if(!controller.signal.aborted)setEditionError(catalogError(reason)||errorText(reason));});
    return()=>controller.abort();
  },[selected?.groupId,detailContext,detailRevision,editionCursor,active,paused,detailRefresh,detailFilterKey]);
  useEffect(()=>{
    // Start fetching the reader manifest as soon as a work is opened (in parallel with detail).
    // For long works, request the initial prefix so the reader can open immediately.
    if(privacy||!active||paused||!listReady||!selected||!detailContext||!detailRevision||reader)return;
    const owner=readerOwner,revision=detailRevision,cacheKey=readerCacheKey(selected,revision,detailFilterKey);
    if(readerPrefetch.current?.cacheKey===cacheKey&&readerPrefetch.current.owner===owner)return;
    readerPrefetch.current?.controller.abort();readerPrefetch.current=null;
    if(lruGet(readerCache.current,cacheKey))return;
    const controller=new AbortController();
    const initial=selected.fileCount>PROGRESSIVE_THRESHOLD_PAGES?PROGRESSIVE_INITIAL_PAGES:undefined;
    const promise=api<CatalogReaderManifest>(catalogReaderPath(selected,detailContext,initial),controller.signal);
    readerPrefetch.current={cacheKey,owner,controller,promise};
    // A transport that ignores abort must still be unable to publish stale work.
    void promise.then(result=>{
      if(controller.signal.aborted||currentReaderOwner.current!==owner||result.publicationRevision!==revision||result.provider!==selected.provider||result.providerWorkId!==selected.providerWorkId)return;
      if(result.complete!==false)lruSet(readerCache.current,cacheKey,result,24);
    }).catch(()=>{/* Background work stays invisible; the 읽기 action is the retry path. */}).finally(()=>{if(readerPrefetch.current?.controller===controller)readerPrefetch.current=null;});
  // Identity keys, so a bookmark toggle (a new `selected`/`detail` copy) does not re-request it.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  },[privacy,active,paused,listReady,selectedKey,detailContext,detailRevision,reader,readerOwner,detailFilterKey]);

  const readerCompleteRequest=useRef<AbortController|null>(null);
  function closeReader(){readerRequest.current?.abort();readerRequest.current=null;readerCompleteRequest.current?.abort();readerCompleteRequest.current=null;setReaderBusy(false);setReader(null);}
  useEffect(()=>{if(privacy){closeReader();readerPrefetch.current?.controller.abort();readerPrefetch.current=null;}},[privacy]);
  const loadReader=(force=false)=>{
    if(!force)beginScreenTiming('catalog.reader','open');
    if(privacy||!active||paused||!selected||!detailContext||!detailRevision)return;const owner=readerOwner;const cacheKey=readerCacheKey(selected,detailRevision,detailFilterKey);
    if(!force){const cached=lruGet(readerCache.current,cacheKey);if(cached){setReader(cached);setReaderError('');return;}}
    readerRequest.current?.abort();readerCompleteRequest.current?.abort();readerCompleteRequest.current=null;
    const controller=new AbortController();readerRequest.current=controller;setReaderBusy(true);setReaderError('');
    // An explicit Read adopts the request that is already in flight for this exact
    // publication/work/context instead of asking the server for a second copy. A forced
    // refresh discards that request and asks the server for a fresh manifest.
    const running=readerPrefetch.current,reusable=!force&&running&&running.cacheKey===cacheKey&&running.owner===owner?running:null;
    // A forced refresh must not adopt the background request, and the background request
    // must not publish itself after the user asked for fresh data.
    if(running&&!reusable){running.controller.abort();readerPrefetch.current=null;}
    const initial=!force&&selected.fileCount>PROGRESSIVE_THRESHOLD_PAGES?PROGRESSIVE_INITIAL_PAGES:undefined;
    const request=reusable?reusable.promise:api<CatalogReaderManifest>(catalogReaderPath(selected,detailContext,initial),controller.signal);
    const workRef=selected,knownTotal=detail?.fileCount??selected.fileCount;
    void request.then(result=>{
      if(controller.signal.aborted||currentReaderOwner.current!==owner||result.publicationRevision!==detailRevision||result.provider!==workRef.provider||result.providerWorkId!==workRef.providerWorkId)return;
      if(result.complete!==false){
        lruSet(readerCache.current,cacheKey,result,24);
        setReader(result);
        return;
      }
      setReader({...result,totalPages:Math.max(result.pages.length,knownTotal)});
      // Join the already-running server stream to upgrade silently to the full page list.
      const follow=new AbortController();readerCompleteRequest.current=follow;
      void api<CatalogReaderManifest>(catalogReaderPath(workRef,detailContext),follow.signal).then(full=>{
        if(follow.signal.aborted||currentReaderOwner.current!==owner||full.publicationRevision!==detailRevision||full.provider!==workRef.provider||full.providerWorkId!==workRef.providerWorkId)return;
        lruSet(readerCache.current,cacheKey,{...full,complete:true},24);
        setReader(current=>current&&current.provider===full.provider&&current.providerWorkId===full.providerWorkId?{...full,complete:true}:current);
      }).catch(()=>{/* Retry/refresh inside reader handles recovery if completion fails. */}).finally(()=>{if(readerCompleteRequest.current===follow)readerCompleteRequest.current=null;});
    }).catch(reason=>{if(!controller.signal.aborted)setReaderError(catalogError(reason)||errorText(reason));}).finally(()=>{if(readerRequest.current===controller){readerRequest.current=null;setReaderBusy(false);}});
  };
  function visibleEditionBookmark(item:CatalogEditions['items'][number]){
    if(detail?.provider===item.provider&&detail.providerWorkId===item.providerWorkId){
      return bookmarks.stateFor(detail.provider,detail.providerWorkId,detail.bookmarked,detail.bookmarkRevision);
    }
    return bookmarks.stateFor(item.provider,item.providerWorkId,item.bookmarked);
  }
  function visibleGroupBookmark(item:CatalogItem){
    const direct=bookmarks.stateFor(item.provider,item.providerWorkId,item.bookmarked);
    if(direct.pending&&direct.desired)return {desired:true,pending:true};
    if(editions?.groupId===item.groupId&&editions.items.length===editions.totalCount){
      const states=editions.items.map(visibleEditionBookmark);
      return {desired:states.some(state=>state.desired),pending:states.some(state=>state.pending)};
    }
    if(direct.pending&&!direct.desired&&item.versionCount===1)return {desired:false,pending:true};
    return {desired:item.hasBookmarkedVersion,pending:direct.pending};
  }
  function applyBookmarkPresentation(provider:'kHentai',providerWorkId:string,desired:boolean){
    const groupId=selected?.provider===provider&&selected.providerWorkId===providerWorkId?selected.groupId:null;
    const completeEditions=groupId&&editions?.groupId===groupId&&editions.items.length===editions.totalCount?editions.items:null;
    const groupDesired=(item:CatalogItem)=>{
      if(!groupId||item.groupId!==groupId)return item.hasBookmarkedVersion;
      if(desired)return true;
      if(completeEditions)return completeEditions.some(version=>version.providerWorkId!==providerWorkId&&visibleEditionBookmark(version).desired);
      return item.versionCount===1?false:item.hasBookmarkedVersion;
    };
    const project=(item:CatalogItem)=>item.groupId===groupId?{...item,bookmarked:item.providerWorkId===providerWorkId?desired:item.bookmarked,hasBookmarkedVersion:groupDesired(item)}:item;
    setPage(current=>current?{...current,items:current.items.map(project)}:current);
    setMore(current=>current?{...current,items:current.items.map(project)}:current);
    setSelected(current=>current&&current.provider===provider&&current.providerWorkId===providerWorkId?{...current,bookmarked:desired,hasBookmarkedVersion:groupDesired(current)}:current);
    setDetail(current=>current&&current.provider===provider&&current.providerWorkId===providerWorkId?{...current,bookmarked:desired}:current);
    setEditions(current=>current?{...current,items:current.items.map(item=>item.provider===provider&&item.providerWorkId===providerWorkId?{...item,bookmarked:desired}:item)}:current);
    pageCache.current.clear();detailCache.current.clear();editionCache.current.clear();
  }
  function resetMore(){moreRequest.current?.abort();moreRequest.current=null;setMore(null);setMoreBusy(false);setMoreError('');}
  function change(next:Partial<CatalogQuery>){setQuery(current=>({...current,...next}));resetMore();setSelected(null);setReader(null);scroll.current=0;}
  // The 인기 sorts only cover works posted in the last day/week/month (as on the PC), so
  // a search under them misses almost every match. A search is shown newest first; the
  // browsing sort is set aside and comes back when the search is cleared.
  const [browseSort,setBrowseSort]=useState<CatalogQuery['sort']|null>(null);
  function search(text:string){
    const searching=text.trim()!=='';
    if(query.scope==='bookmarked'){change({text});return;}
    if(searching&&browseSort===null){setBrowseSort(query.sort);change({text,sort:'latest'});}
    else if(!searching&&browseSort!==null){setBrowseSort(null);change(query.scope==='all'?{text,sort:browseSort}:{text});}
    else change({text});
  }
  function chooseSuggestion(option:CatalogSuggestion){
    const text=suggestionQuery(option.value);
    setDraft(text);setSuggestOpen(false);setOptions([]);setActiveOption(-1);search(text);searchInput.current?.blur();
  }
  function suggestionKey(event:React.KeyboardEvent<HTMLInputElement>){
    if(!listboxOpen)return;
    if(event.key==='ArrowDown'||event.key==='ArrowUp'){
      event.preventDefault();const step=event.key==='ArrowDown'?1:-1;
      // Past either end returns to the typed text, as on the PC.
      setActiveOption(current=>{const next=current+step;return next>=options.length?-1:next<-1?options.length-1:next;});
    }else if(event.key==='Enter'&&activeOption>=0&&options[activeOption]){event.preventDefault();chooseSuggestion(options[activeOption]);}
    else if(event.key==='Escape'){event.preventDefault();event.stopPropagation();setSuggestOpen(false);setActiveOption(-1);}
  }
  /** Append the next cursor page. A different publication restarts the list from the top. */
  const nextCursor=more?more.nextCursor:page?.nextCursor??null;
  function loadMore(){
    if(!active||paused||!listReady||!page?.ready||!nextCursor||moreRequest.current||busy||committed.current!==key||moreError)return;
    const revision=page.publicationRevision,owner=key,requestPath=catalogPath(catalogQuery,nextCursor,{searchMode});
    const accept=(result:CatalogPage)=>{
      if(result.publicationRevision!==revision){
        // Restart once per newer publication; a server that keeps answering the first
        // page from the older one must not make the list reload forever.
        if(restartedFor.current===result.publicationRevision){setMoreError('목록이 갱신되었습니다. 당겨서 새로고침해 주세요.');return;}
        restartedFor.current=result.publicationRevision;reload();return;
      }
      lruSet(pageCache.current,requestPath,result,12);
      setMore(current=>({items:[...(current?.items??[]),...result.items],nextCursor:result.nextCursor}));prefetchNext(result);
    };
    const cached=lruGet(pageCache.current,requestPath);if(cached){accept(cached);return;}
    const controller=new AbortController();moreRequest.current=controller;setMoreBusy(true);setMoreError('');
    void api<CatalogPage>(requestPath,controller.signal).then(result=>{if(!controller.signal.aborted&&committed.current===owner)accept(result);})
      .catch(reason=>{if(!controller.signal.aborted)setMoreError(catalogError(reason)||errorText(reason));})
      .finally(()=>{if(moreRequest.current===controller){moreRequest.current=null;setMoreBusy(false);}});
  }
  /**
   * Commit the panel's setting.
   *
   * An unchanged setting is not a filter change: applying it again must leave the
   * cursor, the displayed page and the scroll position exactly as they were. Only a
   * real change resets the list, and only then are the page/detail/edition/reader
   * caches cleared, because a response fetched under the wider filter could
   * otherwise be shown for the narrower one. The unsent search draft is untouched.
   */
  function applyPreferences(next:CatalogPreferences,revealBlocked=query.revealBlocked){
    setSettings(false);
    const unchanged=JSON.stringify(preferences)===JSON.stringify(next);
    if(unchanged){if(revealBlocked!==query.revealBlocked)change({revealBlocked});return;}
    setPreferences(next);
    writeCatalogPreferences(endpoint,next);
    reload();setPage(null);setDetail(null);setEditions(null);
    change({categories:next.categories,excludedTags:next.excludedTags,revealBlocked});
  }
  function resetPreferences(){
    clearCatalogPreferences(endpoint);
    setPreferences({...DEFAULT_CATALOG_PREFERENCES});
    setSettings(false);
    setPreferenceCheck(value=>value+1);
    reload();setPage(null);setDetail(null);setEditions(null);
    change({categories:null,excludedTags:[]});
  }
  function openSettings(){setSettings(true);}
  async function chooseRepresentative(selectedId:string|null){
    // The handle the editions were read with; the server resolves it like the PC does.
    const groupId=selected?.groupId;
    if(!editions||!groupId||representativeSaving)return;
    setRepresentativeSaving(true);setRepresentativeError(null);
    try{
      const reply=await api<CatalogRepresentativeReply>(CATALOG_REPRESENTATIVE_PATH,undefined,catalogRepresentativeBody(groupId,selectedId),'POST');
      if(reply.publicationRevision!==page?.publicationRevision)ownPublication.current=reply.publicationRevision;
      editionCache.current.clear();
      setEditions(current=>current&&{...current,selectedProviderWorkId:reply.selectedProviderWorkId,representativePending:reply.pending});
    }catch(reason){setRepresentativeError({message:catalogError(reason)||errorText(reason)||'대표 판본을 바꾸지 못했습니다.',selected:selectedId});}
    finally{setRepresentativeSaving(false);}
  }
  function open(item:CatalogItem){setHeldDetail(null);scroll.current=list.current?.scrollTop??0;setSelected(item);setEditionCursor(null);setEditions(null);setRepresentativeError(null);setReader(null);setReaderError('');}
  function refreshBookmarks(){for(const controller of prefetches.current.values())controller.abort();prefetches.current.clear();pageCache.current.clear();detailCache.current.clear();editionCache.current.clear();committed.current='';setRefresh(n=>n+1);if(selected)setDetailRefresh(n=>n+1);}
  function reload(){for(const controller of prefetches.current.values())controller.abort();prefetches.current.clear();pageCache.current.clear();detailCache.current.clear();editionCache.current.clear();readerCache.current.clear();committed.current='';resetMore();setSelected(null);setReader(null);setRefresh(n=>n+1);}
  // The endpoint identifies the server whose filters these are, so a different
  // server must never inherit them. The capability decision belongs to one server
  // too, so it returns to `checking` for the new endpoint.
  const endpointRef=useRef(endpoint);
  useEffect(()=>{
    if(endpointRef.current===endpoint)return;endpointRef.current=endpoint;
    setCapability('checking');setSuggestable(false);
    const stored=readCatalogPreferences(endpoint);
    setPreferences(stored);
    setQuery(current=>({...current,categories:stored.categories,excludedTags:stored.excludedTags}));
    reload();
    // `reload` only touches refs and setters, so it needs no dependency entry.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  },[endpoint]);

  const refreshState=useCatalogRefresh({supported:refreshSupported,active:active&&!paused&&!selected&&!!page?.ready,language:query.language,publication:page?.publicationRevision??null,endpoint,onPublished:reload});
  const now=useNow(active&&!paused);
  const listPull=usePullToRefresh(list,reload,busy,!active||paused||!!selected||!!reader);
  const items=(()=>{const seen=new Set<string>(),all:CatalogItem[]=[];for(const item of [...(page?.items??[]),...(more?.items??[])]){const id=`${item.provider}:${item.groupId}`;if(!seen.has(id)){seen.add(id);all.push(item);}}return all;})();
  // Cards added by a page append rise in once each; a newly committed first page (its own items
  // array; a count or bookmark update keeps or merely re-projects it) shows at once.
  const arrivals=useAppendArrivals(page?.items,items.map(item=>`${item.provider}:${item.groupId}`));
  // Saved 회피 태그 are the user's default, so they keep the chip neutral; only a narrowed
  // category set or the blocked switch differs from that default and lights the chip.
  const filterCount=(preferences.categories!==null?1:0)+(query.revealBlocked?1:0)+(indexFilter?1:0);
  const defaultTags=preferences.excludedTags.length;
  const nearEnd=(element:HTMLElement)=>element.scrollTop+element.clientHeight>=element.scrollHeight-600;
  // A first page shorter than the screen cannot be scrolled, so it asks for the next page itself.
  useEffect(()=>{if(!selected&&list.current&&page?.ready&&nextCursor&&nearEnd(list.current))loadMore();});
  const LANGUAGES:Record<CatalogQuery['language'],string>={korean:'한국어',japanese:'일본어',all:'전체 언어'};
  const SORTS:Record<CatalogQuery['sort'],string>={latest:'최신순',bookmarkAdded:BOOKMARK_SORT_OPTIONS[1].label,views:'조회순',hotDay:'오늘 인기',hotWeek:'이번 주 인기',hotMonth:'이번 달 인기'};
  const bookmarkScope=query.scope==='bookmarked';
  const viewControls=<div className="ui-segmented ui-segmented--full-width catalog-view-controls" role="group" aria-label="카탈로그 보기">
    <button type="button" className="ui-segmented__cell" aria-haspopup="dialog" aria-label="보기" onClick={()=>setSheet('view')}><AdjustmentsHorizontalIcon aria-hidden="true"/>보기</button>
    <button type="button" className={`ui-segmented__cell${filterCount?' is-active':''}`} aria-haspopup="dialog" aria-label={filterCount?`필터 ${filterCount}개 적용`:defaultTags?`필터, 기본 회피 태그 ${defaultTags}개`:'필터'} disabled={!active} onClick={openSettings}><FunnelIcon aria-hidden="true"/>필터{filterCount>0?<span className="catalog-view-count numeric">{filterCount}</span>:defaultTags>0&&<span className="catalog-view-default">기본</span>}</button>
  </div>;
  // 카탈로그 · 북마크 is the list's first row; scrolled away, the top bar pulls it down.
  useEffect(()=>{if(source&&source!=='somi'&&query.scope!==source)change(source==='bookmarked'?{scope:source,sort:bookmarkSort}:{scope:source,sort:query.sort==='bookmarkAdded'?'latest':query.sort});},[source]);
  const sources=useSectionShade<CatalogSource>({label:'카탈로그 출처',options:SOURCES,value:sectionSource??query.scope,onChange:scope=>{if(onSourceChange){onSourceChange(scope);return;}if(scope==='somi')return;if(scope!==query.scope)change(scope==='bookmarked'?{scope,sort:bookmarkSort}:{scope,sort:query.sort==='bookmarkAdded'?'latest':query.sort});},extra:viewControls},{active:active&&!paused&&!selected&&!reader&&!settings&&!duplicates});
  const revision=page?.publicationRevision??NO_REVISION;
  const shownList=active&&!paused&&!selected&&!reader&&!privacy&&page?.ready&&committed.current===key;
  const shownListKey=shownList?committed.current:null;
  useLayoutEffect(()=>{
    if(shownListKey&&list.current)return catalogScreenTiming(list.current);
  },[shownListKey,revision]);
  const scrubberSort=useMemo(()=>query.sort==='latest' ? {kind:'date' as const,values:items.map(item=>item.posted)} : {kind:'fallback' as const},[items,query.sort]);

  useLayoutEffect(()=>{if(readerError)screenReady('catalog.reader',section.current,'error');});
  useLevelMotion(section,active?(selected?'detail':'list'):null,selected?1:0);
  // Search lives in the shared bar: the magnifier opens it, and it stays open while a query is set.
  const refreshMenu={title:'카탈로그',entries:[{id:'catalog-refresh',group:'action' as const,label:`새로고침${syncedLabel(page?.publishedAt,now)?` · ${syncedLabel(page?.publishedAt,now)}`:''}`,icon:<ArrowPathIcon/>,disabled:refreshState.sending||refreshState.running||busy,run:()=>{
    if(refreshState.sending||refreshState.running||busy)return;
    if(!refreshState.supported)reload();else if(refreshState.language==='all')setRefreshLanguage(true);else void refreshState.request(refreshState.language);
  }}]};
  const [refreshLanguage,setRefreshLanguage]=useState(false);
  const localFind={scope:'카탈로그',run:(value:string)=>{setDraft(value);setSearchOpen(true);setSuggestOpen(false);search(value);}};
  const searching=searchOpen||!!draft||!!query.text;
  const closeSearch=()=>{setSuggestOpen(false);setSearchOpen(false);setDraft('');if(query.text)search('');};
  const showCapability=useDelayedBusy(capability==='checking');
  const showDetail=useDelayedBusy(!!selected&&!detail&&!detailError);
  const showBookmark=useDelayedBusy(!!detail&&bookmarks.stateFor(detail.provider,detail.providerWorkId,detail.bookmarked,detail.bookmarkRevision).pending);
  const searchForm=<>
        <form className="top-bar__search catalog-search" role="search" onSubmit={event=>{event.preventDefault();setSuggestOpen(false);search(draft);(document.activeElement as HTMLElement|null)?.blur();}}>
          <MagnifyingGlassIcon aria-hidden="true"/><input ref={searchInput} autoFocus={searchOpen} aria-label="카탈로그 검색" enterKeyHint="search" value={draft} onChange={event=>{setDraft(event.target.value);setSuggestOpen(true);}} onKeyDown={suggestionKey} onBlur={()=>{setSuggestOpen(false);setActiveOption(-1);}} placeholder="제목, 작가, 태그 검색" autoComplete="off"
            {...(suggestions?{role:'combobox','aria-autocomplete':'list' as const,'aria-expanded':listboxOpen,'aria-controls':'catalog-suggestions','aria-activedescendant':listboxOpen&&activeOption>=0?`catalog-suggestion-${activeOption}`:undefined}:{})}/>
          {draft&&<IconButton label="검색어 지우기" icon={XMarkIcon} onClick={()=>{setDraft('');if(query.text)search('');}}/>}
          {listboxOpen&&<ul ref={suggestionList} id="catalog-suggestions" className="catalog-suggestions" role="listbox" aria-label="태그 추천">{options.map((option,index)=><li key={option.value} id={`catalog-suggestion-${index}`} role="option" aria-selected={index===activeOption} className="catalog-suggestion" onMouseDown={event=>event.preventDefault()} onClick={()=>chooseSuggestion(option)}><span className="catalog-suggestion__value">{option.value}</span>{option.label&&option.label!==option.value&&<span className="catalog-suggestion__label">{option.label}</span>}{typeof option.count==='number'&&<span className="catalog-suggestion__count numeric">{option.count.toLocaleString()}</span>}</li>)}</ul>}
        </form>
  </>;
  useLayoutEffect(()=>{if(active&&source!=='somi'&&(!source||query.scope===source)&&(duplicates||selected||(!busy&&committed.current===key&&page)||page?.ready===false||capability==='failed'))onReady?.();},[active,source,query.scope,duplicates,selected,busy,key,page,capability,onReady]);
  return <section ref={section} className="mobile-catalog" style={{display:visible?combined&&!selected?'contents':'flex':'none'}} aria-label="만화 카탈로그">
    {refreshLanguage&&<BottomSheet title="가져올 언어" onClose={()=>setRefreshLanguage(false)}><div role="radiogroup" aria-label="가져올 언어">{(['korean','japanese'] as const).map(value=><button key={value} className="sheet-option" role="radio" aria-checked={false} onClick={()=>{setRefreshLanguage(false);void refreshState.request(value);}}>{value==='korean'?'한국어':'일본어'}<span className="radio-dot"/></button>)}</div></BottomSheet>}
    <div className="catalog-content" style={{display:selected?'none':combined?'contents':undefined}}>
      {searching?<TopBarSearch title="카탈로그" search={localFind} menu={refreshMenu} loading={(source==='somi'||busy||refreshState.sending||refreshState.running)&&'카탈로그 불러오는 중'} onClose={closeSearch}>{searchForm}</TopBarSearch>
      :<TopBar barRef={sources.barRef} loading={(source==='somi'||busy||refreshState.sending||refreshState.running)&&'카탈로그 불러오는 중'} title={<>{combined?'북마크':sources.title('카탈로그')}{!combined&&page?.countStatus==='ready'&&page.totalCount!=null&&<span className="numeric muted catalog-total">{displayCount(page.totalCount)}</span>}</>}
        itemAction={!bookmarkScope&&!indexFilter&&!query.text?<SegmentedControl className="catalog-topbar-quick" label="인기 정렬" options={HOT_SORT_OPTIONS} value={catalogQuery.sort as 'hotDay'|'hotWeek'|'hotMonth'} onChange={value=>{if(query.sort!==value)change({sort:value});}}/>:undefined}
        search={localFind} menu={refreshMenu}/>}
      {combined?<div className="catalog-bookmark-controls">{sources.inline}{bookmarkSwitch}</div>:!searching&&sources.shade}
      <div ref={list} className="catalog-scroll" onScroll={event=>{scroll.current=event.currentTarget.scrollTop;if(nearEnd(event.currentTarget))loadMore();}}>
        {listPull}
        {combined?<SectionLabel title="카탈로그" count={page?.totalCount??undefined}/>:<>{sources.inline}{bookmarkSwitch}</>}
        {indexFilter&&<div className="catalog-index-token"><span>{indexFilter.label}</span><button type="button" aria-label={`${indexFilter.label} 필터 빼기`} onClick={()=>setIndexFilter(null)}>×</button></div>}
        <CatalogRefreshBanner state={refreshState}/>
        {browseSort!==null&&browseSort!=='latest'&&query.sort==='latest'&&!bookmarkScope&&<p className="catalog-search-note muted" style={{margin:'0 0 8px',fontSize:12}}>검색 중 최신순 표시</p>}
        {error&&<div className="inline-error" role="alert">{error}<Button onClick={()=>{committed.current='';setRefresh(n=>n+1);}}>다시 시도</Button></div>}{countError&&<div className="catalog-count-error">개수 확인 실패<Button size="sm" variant="ghost" onClick={()=>setCountRetry(n=>n+1)}>다시 시도</Button></div>}
        {wireIssue!=='none'?<EmptyState title="검색 조건 초과" hint={wireIssue==='filterTooLarge'?'숨긴 태그·분류가 너무 많음 · 일부 해제 필요':'검색어·숨긴 태그 조건이 너무 김 · 검색어 축소 필요'} action={<Button onClick={openSettings}>필터 열기</Button>}/>:capability==='checking'||showCapability?(showCapability?<EmptyState role="status" title="카탈로그 준비 중…"/>:<div role="status"/>):capability==='failed'?<EmptyState title="서버 상태 확인 실패" hint="연결 확인 후 재시도" action={<Button onClick={()=>{setCapability('checking');setCapabilityRetry(n=>n+1);}}>다시 시도</Button>}/>:preferencesBlocked?<EmptyState title="기기 설정 사용 불가" hint="서버 업데이트 후 숨긴 태그 자동 적용 · 초기화 시 필터 없이 열람 가능" action={<Button onClick={resetPreferences}>설정 지우고 계속</Button>}/>:page?.ready===false?<EmptyState icon={BookOpenIcon} title="공유된 카탈로그 없음" hint="PC 설정 › 온라인 카탈로그에서 모바일 게시 필요"/>:page?.ready&&<>{items.length?<div className="catalog-grid">{items.map(item=>{const state=visibleGroupBookmark(item),id=`${item.provider}:${item.groupId}`;return <ArrivingCard key={id} arriving={arrivals.arriving(id)} onArrived={()=>arrivals.arrived(id)} disabled={busy||committed.current!==key||source==='somi'} onClick={()=>open(item)}>{arrival=><><div className="catalog-cover"><CatalogCover item={item} revision={revision} active={active&&!paused&&!selected&&!reader} arrival={arrival}/><Badge variant="scrim" className="catalog-cover-pages">{item.fileCount}p</Badge>{state.desired&&shownScope.current!=='bookmarked'&&<BookmarkSolidIcon className={`catalog-saved${state.pending?' catalog-saved--pending':''}`} aria-label={state.pending?'북마크 저장 대기':'북마크됨'}/>}</div><strong aria-description={catalogDisplayTitle(item.title)!==item.title?item.title:undefined}>{catalogDisplayTitle(item.title)}</strong><span>{item.artists.join(' · ')}</span></>}</ArrivingCard>;})}</div>:<EmptyState title="검색 결과 없음" hint="검색어 또는 필터 변경"/>}
          <BusyLabel busy={!!(moreBusy)}><p className="hint catalog-more-status" role="status">더 불러오는 중…</p></BusyLabel>
          {moreError&&<div className="inline-error" role="alert"><span>{moreError}</span><Button variant="ghost" onClick={()=>{setMoreError('');window.setTimeout(loadMore);}}>다시 시도</Button></div>}
          {items.length>0&&!nextCursor&&!moreBusy&&<p className="hint catalog-more-status">마지막 작품입니다</p>}</>}
        <Scrubber scrollRef={list} total={items.length} sort={scrubberSort} hidden={!active||paused||!!selected||!!reader||settings||duplicates||sheet!==null||suggestOpen} onEndReached={loadMore}/>
      </div>
    </div>
    {selected&&<div className="catalog-detail">
      <TopBar back={{label:'카탈로그 목록으로',onClick:()=>setSelected(null)}} crumbs={<button className="top-bar__crumbs" onClick={()=>setSelected(null)}>카탈로그 ›</button>}/>
      {detailError?<div role="alert" className="inline-error">{detailError}<Button onClick={()=>setDetailRefresh(n=>n+1)}>다시 시도</Button></div>:!detail||showDetail?showDetail&&<p role="status" className="hint catalog-detail-status">작품을 불러오는 중…</p>:<>
        <div className="catalog-detail-intro"><div className="catalog-detail-cover"><CatalogCover item={{...selected,thumbnailUrl:detail.thumbnailUrl}} revision={revision} active={active&&!paused&&!reader}/></div>
          <div className="catalog-detail-identity"><h2>{catalogDisplayTitle(detail.title)}</h2>{catalogDisplayTitle(detail.title)!==detail.title&&<p className="catalog-detail-alt"><span className="sr-only">원제 </span>{detail.title}</p>}{detail.titleJpn&&detail.titleJpn!==detail.title&&<p className="catalog-detail-alt">{detail.titleJpn}</p>}{selected.artists.length>0&&<p className="catalog-detail-credit">{selected.artists.join(' · ')}</p>}<p className="catalog-detail-facts">{detail.fileCount}페이지 · 조회 {detail.views.toLocaleString()}</p></div></div>
        {(()=>{const state=bookmarks.stateFor(detail.provider,detail.providerWorkId,detail.bookmarked,detail.bookmarkRevision);return <><div className="catalog-primary-actions"><Button variant="primary" className="catalog-read-action" disabled={privacy||readerBusy} onClick={()=>loadReader(false)}><BookOpenIcon/><BusyLabel busy={!!(readerBusy)} idle={'읽기'}>페이지 확인 중…</BusyLabel></Button><BookmarkToggle className={`catalog-bookmark-action${state.pending?' catalog-bookmark-pending':''}`} label={showBookmark?state.desired?'북마크 저장 중':'북마크 해제 중':state.desired?'북마크 해제':'북마크'} bookmarked={state.desired} data-toggle-key={`${detail.provider}:${detail.providerWorkId}`} disabled={!authority&&!state.pending} onClick={()=>{const desired=!state.desired;bookmarks.toggle(detail.provider,detail.providerWorkId,desired);applyBookmarkPresentation(detail.provider,detail.providerWorkId,desired);}}/></div>{/* One status line that always keeps its height, so 저장 대기 and a failure never push the page. */}<span className={`catalog-bookmark-state${bookmarks.failure?' catalog-bookmark-error':''}`} role={bookmarks.failure?'alert':'status'}>{bookmarks.failure||(state.pending?'저장 대기':'')}</span></>;})()}{readerError&&<p className="catalog-reader-error">{readerError}</p>}
      </>}
      <section className="catalog-editions" aria-label="카탈로그 판본"><SectionLabel as="h3" title="판본" count={editions?.totalCount} actions={representativeWritable&&detail&&editions&&editions.totalCount>1?<>
        <Button variant="quiet" aria-pressed={editions.selectedProviderWorkId===detail.providerWorkId} disabled={representativeSaving||editions.selectedProviderWorkId===detail.providerWorkId} onClick={()=>void chooseRepresentative(detail.providerWorkId)}><BusyLabel busy={representativeSaving} idle="대표로 지정">저장 중…</BusyLabel></Button>
        <Button variant="quiet" aria-pressed={editions.selectedProviderWorkId===null} disabled={representativeSaving||editions.selectedProviderWorkId===null} onClick={()=>void chooseRepresentative(null)}>자동 선택</Button>
      </>:undefined}/>{(representativeError||editions?.representativePending)&&<p className="catalog-representative-state" role={representativeError?'alert':'status'}>{representativeError?<>{representativeError.message}<Button variant="quiet" onClick={()=>void chooseRepresentative(representativeError.selected)}>다시 시도</Button></>:'PC 반영 대기'}</p>}{editionError?<div role="alert">{editionError}<Button onClick={()=>setDetailRefresh(n=>n+1)}>다시 시도</Button></div>:<div ref={editionWheel} className="catalog-edition-row">{editions?.items.map(item=>{const state=visibleEditionBookmark(item);return <button key={item.providerWorkId} className="catalog-edition" aria-current={detail?.providerWorkId===item.providerWorkId?'true':undefined} onClick={()=>setSelected(current=>current?{...current,...item}:current)}><div className="catalog-cover"><CatalogCover item={{...selected,...item}} revision={revision} active={active&&!paused&&!reader}/></div><span>{catalogDisplayTitle(item.title)}</span><small className="catalog-edition-meta" aria-label={`${item.fileCount}p${editions.selectedProviderWorkId===item.providerWorkId?' · 대표':''}${state.desired?' · 북마크':''}${state.pending?' · 저장 대기':''}`}><span className="numeric" aria-hidden="true">{item.fileCount}p</span>{editions.selectedProviderWorkId===item.providerWorkId&&<span className="catalog-edition-representative" aria-hidden="true">대표</span>}<BookmarkSolidIcon aria-hidden="true" className={`catalog-edition-mark${state.desired?' is-on':''}${state.pending?' is-pending':''}`}/></small></button>;})}</div>}{(editionCursor||editions?.nextCursor)&&<div className="catalog-edition-paging">{editionCursor&&<Button variant="ghost" onClick={()=>setEditionCursor(null)}>처음 판본</Button>}{editions?.nextCursor&&<Button variant="ghost" onClick={()=>setEditionCursor(editions.nextCursor)}>다음 판본</Button>}</div>}</section>
      {detail&&detail.tagGroups.length>0&&<section className="catalog-tags" aria-label="태그" {...tagPress.bind}><SectionLabel as="h3" title="태그"/><dl>{detail.tagGroups.map(group=><div key={group.namespace}><dt>{group.namespace}</dt><dd>{group.values.map(value=>{
        const excluded=group.namespace!=='language'&&preferences.excludedTags.some(tag=>tag.namespace===group.namespace&&tag.value===value);
        const label=group.labels?.[value]??value;
        return <button key={value} className={`catalog-tag${excluded?' catalog-tag--excluded':''}`} data-tag-namespace={group.namespace} data-tag-value={value} aria-label={excluded?`${label} (회피 중)`:undefined} onClick={tagPress.click(()=>{const text=catalogTagQuery(group.namespace,value);setDraft(text);search(text);})}>{label}</button>;
      })}</dd></div>)}</dl><p className="hint">탭: 태그 검색 · 길게 누르기: 이 기기에서 숨김</p></section>}
    </div>}
    {!privacy&&reader&&selected&&<CatalogReader manifest={reader} title={catalogDisplayTitle(detail?.title??selected.title)} onClose={closeReader} onRefresh={()=>loadReader(true)} refreshing={readerBusy} bookmark={(()=>{const item=detail??selected;const state=bookmarks.stateFor(item.provider,item.providerWorkId,item.bookmarked,'bookmarkRevision' in item?item.bookmarkRevision:undefined);return {desired:state.desired,pending:state.pending,disabled:!authority&&!state.pending,failure:bookmarks.failure,toggle:()=>{const desired=!state.desired;bookmarks.toggle(item.provider,item.providerWorkId,desired);applyBookmarkPresentation(item.provider,item.providerWorkId,desired);}};})()}/>}
    {sheet==='view'&&<BottomSheet title="보기" onClose={()=>setSheet(null)}><div className="ui-view-options__content">
      <ViewOptionsSection title="언어"><SegmentedControl<CatalogQuery['language']> label="카탈로그 언어" fullWidth options={(Object.keys(LANGUAGES) as CatalogQuery['language'][]).map(value=>({value,label:LANGUAGES[value]}))} value={query.language} onChange={value=>{if(query.language!==value)change({language:value});}}/></ViewOptionsSection>
      <ViewOptionsSection title="정렬"><div role="radiogroup" aria-label="카탈로그 정렬">{(bookmarkScope?BOOKMARK_SORT_OPTIONS.map(option=>option.value):(Object.keys(SORTS) as CatalogQuery['sort'][]).filter(value=>value!=='bookmarkAdded')).map(value=><button key={value} className="sheet-option" role="radio" aria-checked={catalogQuery.sort===value} disabled={!!indexFilter&&!bookmarkScope} onClick={()=>{if(bookmarkScope){setBookmarkSort(value as BookmarkSort);writeBookmarkSort(value as BookmarkSort);}if(query.sort!==value)change({sort:value});}}>{SORTS[value]}<span className="radio-dot"/></button>)}</div></ViewOptionsSection>
    </div></BottomSheet>}
    <CatalogSettings key={preferenceCheck} open={settings} preferences={preferences} revealBlocked={query.revealBlocked} capability={capability} onClose={()=>setSettings(false)} onApply={applyPreferences} onReset={resetPreferences} index={<CatalogIndex index={index} filter={indexFilter} onFilter={row=>{setIndexFilter(row);setSettings(false);}}/>} tools={<DuplicateReviewEntry count={duplicateCount} onOpen={()=>{setSettings(false);setDuplicates(true);}}/>}/>
    {duplicates&&<CatalogDuplicates context={page?.context??null} active={active&&!paused} onClose={closeDuplicates}/>}
  </section>;
}

/** Retain each source's list and scroll state when visiting the other source. */
export function Catalog(props:Omit<Parameters<typeof CatalogContent>[0],'source'|'onSourceChange'|'visible'|'onReady'|'bookmarkSwitch'|'sectionSource'|'combined'>){
  const [source,setSource]=useState<CatalogSource>('all'),[shownView,setShownView]=useState<'catalog'|'board'|'bookmarks'>('catalog'),[somiVisited,setSomiVisited]=useState(false);
  const [bookmarkSource,setBookmarkSource]=useState<BookmarkSource>(readBookmarkSource);
  const combined=source==='bookmarked'&&bookmarkSource==='all';
  const [catalogBookmarksReady,setCatalogBookmarksReady]=useState(false);
  const split=combined&&shownView==='catalog'&&catalogBookmarksReady&&props.active;
  const wantsSomi=source==='somi'||(source==='bookmarked'&&bookmarkSource==='somi');
  const targetView:'catalog'|'board'|'bookmarks'=wantsSomi?source==='bookmarked'?'bookmarks':'board':'catalog';
  const requestedView=useRef(targetView);requestedView.current=targetView;
  const catalogBack=useRef<(()=>boolean)|null>(null),somiBack=useRef<(()=>boolean)|null>(null);
  const choose=(next:CatalogSource)=>{if(next==='somi'||(next==='bookmarked'&&bookmarkSource!=='catalog'))setSomiVisited(true);setSource(next);};
  const chooseBookmarks=(next:BookmarkSource)=>{setBookmarkSource(next);writeBookmarkSource(next);if(next!=='catalog')setSomiVisited(true);};
  const bookmarkSwitch=source==='bookmarked'?<BookmarkSourceSwitch value={bookmarkSource} onChange={chooseBookmarks} fullWidth/>:undefined;
  const somiReady=useCallback(()=>{if(requestedView.current!=='catalog')setShownView(requestedView.current);},[]);
  const catalogReady=useCallback(()=>{
    if(requestedView.current!=='catalog')return;
    setCatalogBookmarksReady(source==='bookmarked');
    setShownView('catalog');
  },[source]);
  useEffect(()=>{props.backRef.current=()=> (split&&somiBack.current?.())||(shownView==='catalog'?catalogBack:somiBack).current?.()||false;return()=>{props.backRef.current=null;};},[props.backRef,shownView,split]);
  useEffect(()=>{if(props.openDuplicates)setSource('all');},[props.openDuplicates]);
  return <div className={split?'catalog-bookmark-panes':'catalog-single-pane'}>
    <CatalogContent {...props} combined={split} active={props.active&&(!wantsSomi||shownView==='catalog')} visible={props.active&&shownView==='catalog'} prefetch={!wantsSomi&&props.prefetch} backRef={catalogBack} source={wantsSomi?'somi':source} sectionSource={source} bookmarkSwitch={bookmarkSwitch} onSourceChange={choose} onReady={catalogReady}/>
    {somiVisited&&<Somi combined={split} active={props.active&&(wantsSomi||combined)} visible={props.active&&(shownView!=='catalog'||split)} bookmarked={targetView==='bookmarks'||combined} source={source} bookmarkSwitch={bookmarkSwitch} paused={props.paused} backRef={somiBack} onSourceChange={choose} onReady={somiReady}/>}
  </div>;
}
