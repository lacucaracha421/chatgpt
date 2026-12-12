import { BusyLabel } from "../src/shared/ui/BusyLabel";
import {screenReady} from './perf';
import {catalogPerfEnabled} from './catalogPerf';
import {useCallback,useLayoutEffect,useEffect,useRef,useState,type FocusEvent} from 'react';
import {ArrowLeftIcon,BookOpenIcon,EllipsisHorizontalIcon} from '@heroicons/react/24/outline';
import {MediaZoomControls} from './MediaZoomControls';
import {Dialog,DialogDescription,IconButton,Button} from './ui';
import {decodeImage} from './media';
import {catalogImageTicket} from './catalogMedia';
import {fitTransform} from './model';
import type {CatalogReaderManifest,CatalogReaderPage} from './catalogModel';
import './CatalogReader.css';
import {ReaderControlBar} from '../src/manga/ReaderControlBar';
import {useTabletCatalogMasked} from './catalogMask';
import {ActionSheet} from './ActionSheet';
import {BookmarkToggle} from '../src/shared/ui/BookmarkToggle';
import {useDelayedBusy} from '../src/shared/useDelayedBusy';

type Transform={scale:number;x:number;y:number};
/** Share of the stage width on each side whose tap turns the page. */
export const SIDE_TAP=0.3;
function ReaderPage({workId,manifestRevision,page,isTarget,transform,onRefresh,onFailure,onReady,onDispose,attempt,source,refreshable}:{workId:string;manifestRevision:string;page:CatalogReaderPage;isTarget:boolean;transform?:Transform;onRefresh():void;onFailure():void;onReady(index:number,ratio:number):void;onDispose(index:number):void;attempt:number;source?:'kHentai'|'somi';refreshable:boolean}){
  const [src,setSrc]=useState(''),[failed,setFailed]=useState(false),[retry,setRetry]=useState(0);
  const targetRef=useRef(isTarget);targetRef.current=isTarget;
  useEffect(()=>{if(isTarget)catalogImageTicket.drain?.();},[isTarget]);
  useEffect(()=>{
    setFailed(false);const controller=new AbortController();
    void catalogImageTicket({workId,revision:manifestRevision,kind:'page',index:page.index,url:page.url,...(source==='somi'?{source}:{})},controller.signal,()=>targetRef.current).then(async ticket=>{
      if(controller.signal.aborted)return;
      if(!ticket.url.startsWith('https://app.lakomics.local/media-cache/')&&!(import.meta.env.DEV&&ticket.url.startsWith('data:image/')))throw new Error('Invalid catalog page');
      const decoded=await decodeImage(ticket.url,controller.signal);if(controller.signal.aborted)return;
      setSrc(ticket.url);onReady(page.index,decoded.naturalWidth/decoded.naturalHeight||page.width!/page.height!||2/3);
    }).catch(()=>{if(!controller.signal.aborted){setFailed(true);onFailure();}});
    return()=>controller.abort();
  },[workId,manifestRevision,page.index,page.url,retry,attempt]);
  useEffect(()=>()=>onDispose(page.index),[page.index,onDispose]);
  const style=transform?{transform:`translate(${transform.x}px, ${transform.y}px) scale(${transform.scale})`}:undefined;
  return <div className="catalog-reader-page" data-perf-image-pending={catalogPerfEnabled()&&!src&&!failed?"true":undefined} data-page={page.index}>
    {src?<img src={src} alt={`${page.index+1}페이지`} draggable={false} style={style} onError={()=>{setSrc('');setFailed(true);onFailure();}}/>:failed?<div className="catalog-reader-page-error"><span>페이지를 불러오지 못했습니다.</span><div><Button size="sm" variant="ghost" onClick={()=>setRetry(v=>v+1)}>다시 시도</Button>{refreshable&&<Button size="sm" variant="ghost" onClick={onRefresh}>주소 갱신</Button>}</div></div>:<div className="catalog-reader-page-loading"><BusyLabel busy>페이지 불러오는 중…</BusyLabel></div>}
  </div>;
}

export function CatalogReader(props: Parameters<typeof CatalogReaderContent>[0]) {
  const privacy = useTabletCatalogMasked();
  useEffect(() => { if (privacy) props.onClose(); }, [privacy, props.onClose]);
  return privacy ? <span className="privacy-mask" aria-label="비공개 모드"/> : <CatalogReaderContent {...props}/>;
}

function CatalogReaderContent({manifest,title,onClose,onRefresh,refreshing,bookmark,initialPage=1,onPage,refreshable=true}:{manifest:CatalogReaderManifest;title:string;onClose():void;onRefresh():void;refreshing:boolean;bookmark?:{desired:boolean;pending:boolean;disabled:boolean;failure:string;toggle():void};initialPage?:number;onPage?(page:number):void;refreshable?:boolean}){
  const bookmarkBusy=useDelayedBusy(!!bookmark?.pending);
  const totalPages=Math.max(manifest.pages.length,manifest.totalPages??0);
  const initial=Math.max(0,Math.min(Math.max(totalPages,1)-1,initialPage-1));
  const [current,setCurrent]=useState(initial),[chrome,setChrome]=useState(false),[transform,setTransform]=useState<Transform>({scale:1,x:0,y:0});
  const [target,setTarget]=useState(initial);
  const savedPage=useRef(initial);
  useEffect(()=>{if(savedPage.current!==current){savedPage.current=current;onPage?.(current+1);}},[current,onPage]);
  const [scrubbing,setScrubbing]=useState(false),[controlsFocused,setControlsFocused]=useState(false),[menuOpen,setMenuOpen]=useState(false);
  const keyboardFocus=useRef(false);
  const [attempt,setAttempt]=useState(0),[failedPages,setFailedPages]=useState<number[]>([]);
  const [ready,setReady]=useState<Record<number,number>>({});
  const pageReady=useCallback((index:number,ratio:number)=>setReady(old=>old[index]===ratio?old:{...old,[index]:ratio}),[]);
  const pageDisposed=useCallback((index:number)=>setReady(old=>{if(!old[index])return old;const next={...old};delete next[index];return next;}),[]);
  const [bounds,setBounds]=useState({width:window.innerWidth,height:window.innerHeight});
  const [stageElement,setStageElement]=useState<HTMLDivElement|null>(null);
  useLayoutEffect(()=>{if(stageElement)screenReady('catalog.reader',stageElement);});
  const landscape=bounds.width>bounds.height;
  const targetStart=landscape&&target>0?target-(target%2===0?1:0):target;
  const targetPages=manifest.pages.slice(targetStart,targetStart+(landscape&&targetStart>0?2:1));
  useEffect(()=>{if(targetPages.length>0&&targetPages.every(page=>ready[page.index]))setCurrent(target);},[target,landscape,ready,manifest.pages]);
  const start=landscape&&current>0?current-(current%2===0?1:0):current;
  const shown=manifest.pages.slice(start,start+(landscape&&start>0?2:1));
  const pageRatio=(page:CatalogReaderPage)=>ready[page.index]||(page.width&&page.height?page.width/page.height:2/3);
  const blankCover=landscape&&start===0&&shown.length>0;
  const spreadRatio=shown.reduce((sum,page)=>sum+pageRatio(page),0)+(blankCover?pageRatio(shown[0]):0)||2/3;
  const spreadWidth=Math.min(bounds.width,bounds.height*spreadRatio);
  // Navigation and page labels follow the requested page, not the one still on screen while it loads.
  const next=landscape?(targetStart===0?1:targetStart+2):target+1;
  const previous=landscape?(targetStart<=1?0:targetStart-2):target-1;
  const targetSpan=landscape&&targetStart>0&&targetStart+1<totalPages?2:1;
  const pageLabel=targetSpan>1?`${targetStart+1}–${targetStart+2}`:targetStart+1;
  const stage=useRef<HTMLDivElement>(null),autoRefresh=useRef(false);
  const bindStage=useCallback((node:HTMLDivElement|null)=>{stage.current=node;setStageElement(node);},[]);
  const gesture=useRef({points:new Map<number,{x:number;y:number}>(),startX:0,startY:0,distance:0,scale:1,lastX:0,lastY:0,moved:false,pinched:false});
  const refreshOnce=()=>{if(refreshable&&!autoRefresh.current){autoRefresh.current=true;onRefresh();}};
  const change=(next:number)=>{if(next>=0&&next<totalPages){setTarget(next);setTransform({scale:1,x:0,y:0});}};
  const distance=()=>{const [a,b]=[...gesture.current.points.values()];return a&&b?Math.hypot(a.x-b.x,a.y-b.y):0;};
  const clamp=(scale:number,x:number,y:number)=>{
    const rect=stage.current?.getBoundingClientRect();if(!rect)return {scale,x,y};
    const aspect=spreadRatio;
    return fitTransform(scale,x,y,rect.width,rect.height,aspect);
  };
  useEffect(()=>{if(!stageElement)return;const update=()=>{if(stageElement.clientWidth&&stageElement.clientHeight)setBounds({width:stageElement.clientWidth,height:stageElement.clientHeight});};update();if(!window.ResizeObserver)return;const observer=new ResizeObserver(update);observer.observe(stageElement);return()=>observer.disconnect();},[stageElement]);
  useEffect(()=>{if(current>=totalPages)setCurrent(Math.max(0,totalPages-1));},[current,totalPages]);
  useEffect(()=>{setTransform({scale:1,x:0,y:0});gesture.current.points.clear();},[current,landscape,manifest.providerWorkId]);
  useEffect(()=>{if(!chrome||scrubbing||controlsFocused)return;const timer=setTimeout(()=>setChrome(false),3500);return()=>clearTimeout(timer);},[chrome,scrubbing,controlsFocused,transform.scale]);
  const barFocus = {
    onPointerDownCapture:()=>{keyboardFocus.current=false;setControlsFocused(false);},
    onKeyDownCapture:()=>{setControlsFocused(true);setChrome(true);},
    onFocusCapture:(event:FocusEvent<HTMLElement>)=>{setControlsFocused(keyboardFocus.current||event.target.matches(':focus-visible'));setChrome(true);},
    onBlurCapture:(event:FocusEvent<HTMLElement>)=>{if(!event.currentTarget.contains(event.relatedTarget as Node|null))setControlsFocused(false);},
  };
  const pool=manifest.pages.filter(page=>shown.some(p=>p.index===page.index)||(page.index>=Math.max(0,targetStart-2)&&page.index<=targetStart+targetPages.length+1));
  return <Dialog open title="만화 읽기" variant="fullscreen" openFocus="surface" onClose={onClose} onKeyDown={event=>{
    if(event.key==='Tab')keyboardFocus.current=true;
    if(event.target instanceof HTMLInputElement||transform.scale>1)return;if(event.key==='ArrowLeft'){event.preventDefault();change(next);}if(event.key==='ArrowRight'){event.preventDefault();change(previous);}
  }}>
    <DialogDescription className="sr-only">세로는 한 페이지, 가로는 오른쪽에서 왼쪽으로 두 페이지를 붙여 표시합니다. 첫 표지는 오른쪽, 왼쪽은 빈 페이지입니다. 상단 버튼이나 두 손가락으로 확대하고 확대하지 않은 상태에서 좌우로 넘깁니다. 화면 왼쪽을 탭하면 다음 페이지, 오른쪽을 탭하면 이전 페이지로 넘어가고, 가운데를 탭하면 정보 표시가 나타납니다.</DialogDescription>
    <div className={`catalog-reader ${chrome?'chrome-visible':''}`}>
      <div ref={bindStage} className="catalog-reader-stage" aria-label="만화 페이지" onPointerDown={event=>{
        if(event.button>0)return;event.currentTarget.setPointerCapture?.(event.pointerId);const g=gesture.current;g.points.set(event.pointerId,{x:event.clientX,y:event.clientY});
        if(g.points.size===1)Object.assign(g,{startX:event.clientX,startY:event.clientY,lastX:event.clientX,lastY:event.clientY,moved:false,pinched:false});
        if(g.points.size===2){g.distance=distance();g.scale=transform.scale;g.pinched=true;}
      }} onPointerMove={event=>{
        const g=gesture.current;if(!g.points.has(event.pointerId))return;g.points.set(event.pointerId,{x:event.clientX,y:event.clientY});
        if(Math.hypot(event.clientX-g.startX,event.clientY-g.startY)>8)g.moved=true;
        if(g.points.size===2&&g.distance>0){const scale=Math.min(5,Math.max(1,g.scale*distance()/g.distance));setTransform(t=>clamp(scale,t.x,t.y));}
        else if(transform.scale>1){const dx=event.clientX-g.lastX,dy=event.clientY-g.lastY;setTransform(t=>clamp(t.scale,t.x+dx,t.y+dy));}
        g.lastX=event.clientX;g.lastY=event.clientY;
      }} onPointerUp={event=>{
        const g=gesture.current;if(!g.points.has(event.pointerId))return;g.points.delete(event.pointerId);
        if(g.points.size===1){const remaining=[...g.points.values()][0];g.lastX=remaining.x;g.lastY=remaining.y;}
        const dx=event.clientX-g.startX,dy=event.clientY-g.startY;
        if(g.points.size===0&&!g.pinched&&transform.scale===1&&Math.abs(dx)>56&&Math.abs(dx)>Math.abs(dy)*1.2)change(dx>0?next:previous);
        else if(g.points.size===0&&!g.moved&&!g.pinched){
          // Side taps turn pages (right-to-left: the left edge is the next page); the middle shows the bars.
          const rect=event.currentTarget.getBoundingClientRect(),at=rect.width>0?(event.clientX-rect.left)/rect.width:.5;
          if(transform.scale===1&&at<SIDE_TAP)change(next);
          else if(transform.scale===1&&at>1-SIDE_TAP)change(previous);
          else setChrome(v=>!v);
        }
      }} onPointerCancel={()=>gesture.current.points.clear()}>
        <div className="catalog-reader-spread" style={{width:spreadWidth||'100%',height:spreadWidth?spreadWidth/spreadRatio:'100%',transform:`translate(${transform.x}px, ${transform.y}px) scale(${transform.scale})`}}>
          {pool.map(page=><div key={`${manifest.providerWorkId}:${page.index}`} className="catalog-reader-leaf" style={{display:shown.some(p=>p.index===page.index)?undefined:'none',flex:`0 0 ${pageRatio(page)/spreadRatio*100}%`,order:page.index}}><ReaderPage refreshable={refreshable} source={manifest.provider} workId={manifest.providerWorkId} manifestRevision={manifest.publicationRevision} page={page} isTarget={targetPages.some(p=>p.index===page.index)} onRefresh={onRefresh} onReady={pageReady} onDispose={pageDisposed} attempt={attempt} onFailure={()=>{setFailedPages(old=>old.includes(page.index)?old:[...old,page.index]);if(targetPages.some(p=>p.index===page.index))refreshOnce();}}/></div>)}
          {blankCover&&<div className="catalog-reader-blank" aria-hidden="true" style={{flex:`0 0 ${pageRatio(shown[0])/spreadRatio*100}%`,order:1}}/>}
        </div>
        <BusyLabel busy={target!==current&&!targetPages.some(page=>failedPages.includes(page.index))} idle={target!==current&&targetPages.some(page=>failedPages.includes(page.index))&&<span className="reader-loading-next" role="status"><Button size="sm" onClick={()=>{setFailedPages([]);setAttempt(n=>n+1);}}>다시 시도</Button></span>}><span className="reader-loading-next" role="status">{`${target+1}페이지 준비 중…`}</span></BusyLabel>
      </div>
      <header className="catalog-reader-bar" {...barFocus}>
        <IconButton label="읽기 닫기" icon={ArrowLeftIcon} onClick={onClose}/>
        <div><strong>{title}</strong>{bookmark&&<span className="catalog-reader-bookmark-status" role={bookmark.failure?'alert':'status'}>{bookmark.failure||(bookmarkBusy?'저장 대기':'')}</span>}</div>
        <MediaZoomControls scale={transform.scale} onZoom={scale=>setTransform(current=>clamp(scale,current.x,current.y))}/>
        {bookmark&&<BookmarkToggle label={bookmark.desired?'북마크 해제':'북마크'} bookmarked={bookmark.desired} disabled={bookmark.disabled} aria-busy={bookmark.pending} onClick={bookmark.toggle}/>}
        <IconButton label="읽기 메뉴" icon={EllipsisHorizontalIcon} onClick={()=>setMenuOpen(true)}/>
      </header>
      {menuOpen&&<ActionSheet target={{thumb:<BookOpenIcon/>,name:title}} items={[{id:'refresh-pages',label:'페이지 주소 갱신',icon:'refresh',disabled:refreshing,run:onRefresh}]} onClose={()=>setMenuOpen(false)}/>}
      <footer className="catalog-reader-footer" {...barFocus}>
        <ReaderControlBar page={target+1} pageLabel={pageLabel} total={totalPages} direction="rtl"
          onPageChange={page=>change(page-1)} onNext={()=>change(next)} onPrevious={()=>change(previous)}
          nextDisabled={next>=totalPages} previousDisabled={target===0}
          onScrubbingChange={active=>{setScrubbing(active);if(active)setChrome(true);}}/>
      </footer>
    </div>
  </Dialog>;
}
