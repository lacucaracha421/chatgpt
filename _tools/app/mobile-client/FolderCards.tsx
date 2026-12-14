import './folderCounts.css';
import {ShelfTools} from '../src/shared/ui/BrowseLayout';
import {Fold} from './Fold';
import {useFirstAppearance} from '../src/shared/motion/useFirstAppearance';
import {useEffect,useId,useRef,useState,type ReactNode} from 'react';
import {CoverGroup} from './CoverGroup';
import {api} from './transport';
import {mapBounded,normalizePage} from './model';
import type {Asset,Page,View} from './types';
import type {CharacterIndex} from './characterModel';
import {entryView,folderCardCount,type Entry} from './libraryModel';
import {CountBadge,SectionLabel} from './ui';
import {useLongPress} from '../src/shared/useLongPress';
import {ShelfScroller,useFolderShelfHost} from '../src/shared/ui/ShelfScroller';
import {FolderIcon,UserGroupIcon,UserIcon} from '@heroicons/react/24/outline';
export type CharacterFolderKind='series'|'group'|'character';
/** The character kind of a Library entry, or undefined for an ordinary asset folder. */
export const characterKindOf=(entry:Entry):CharacterFolderKind|undefined=>entry.characterNode?characterFolderKind(entry.characterKind??'series'):undefined;
/** A plain folder node inside a series stays an ordinary folder. */
export const characterFolderKind=(kind:string|undefined):CharacterFolderKind|undefined=>kind==='series'||kind==='group'||kind==='character'?kind:undefined;
/**
 * The PC's squared person/people glyphs, marking character folders apart from asset folders:
 * a series or group shows people, a single character a person.
 */
export function CharacterGlyph({kind}:{kind:CharacterFolderKind}) {
  const Icon=kind==='character'?UserIcon:UserGroupIcon;
  return <Icon className="character-glyph" aria-hidden="true"/>;
}
const KIND_NAMES:Record<CharacterFolderKind,string>={series:'캐릭터 시리즈',group:'캐릭터 그룹',character:'캐릭터'};

/**
 * Tablet counterpart of the PC FolderShelf. The PC component also owns an anchored panel and
 * therefore cannot be mounted here without the desktop BackNavigation provider. ShelfScroller is
 * presentation-only, so it keeps the same wheel, drag and clipped-last-card behaviour on both
 * clients.
 */
export function FolderShelf({label,cards,accessory,ariaLabel,className,cardsId,cardsHidden,hidden=false,appearanceKey,appearanceEnabled=true,appearanceSelector='.folder-shelf__card'}:{label:string;cards:ReactNode[];accessory?:ReactNode;ariaLabel?:string;className?:string;cardsId?:string;cardsHidden?:boolean;hidden?:boolean;appearanceKey?:string;appearanceEnabled?:boolean;
  appearanceSelector?:string}) {
  const host=useFolderShelfHost();
  useFirstAppearance(host,cards.length,!!appearanceKey&&appearanceEnabled&&!cardsHidden&&!hidden,appearanceKey,appearanceSelector);
  return <section ref={host} style={{display:hidden?'none':undefined}} inert={hidden||undefined} aria-hidden={hidden||undefined} className={['folder-shelf',className].filter(Boolean).join(' ')} aria-label={ariaLabel??label}>
    <SectionLabel as="h3" className="folder-shelf__label" title={label} actions={accessory}/>
    {cards.length>0&&<Fold keepMounted open={!cardsHidden} id={cardsId}><ShelfScroller previousLabel="이전 항목" nextLabel="다음 항목">{cards}</ShelfScroller></Fold>}
  </section>;
}

function ShelfFolderCard({entry,items,characters,paused,onSelect,onActions,onVisible}:{entry:Entry;items:Asset[];characters?:CharacterIndex;paused:boolean;onSelect():void;onActions?():void;onVisible(id:string,visible:boolean):void}) {
  const press=useLongPress({enabled:!!onActions,onLongPress:()=>onActions?.()});
  const host=useRef<HTMLElement>(null),[visible,setVisible]=useState(false);
  useEffect(()=>{
    if(!host.current)return;
    if(!window.IntersectionObserver){setVisible(true);onVisible(entry.id,true);return;}
    const observer=new IntersectionObserver(records=>{const next=records.some(record=>record.isIntersecting);setVisible(next);onVisible(entry.id,next);},{rootMargin:'120px'});
    observer.observe(host.current);return()=>observer.disconnect();
  },[entry.id,onVisible]);
  const kind=characterKindOf(entry);
  const count=folderCardCount(entry);
  return <article className="folder-shelf__card" ref={host}>
    <button type="button" className="folder-shelf__card-open" {...press.bind} onClick={press.click(onSelect)} aria-label={`${entry.name}${count===undefined?'':`, ${count}장`}`}>
      <span className="folder-thumbnail"><CoverGroup items={kind?characterCovers(entry,characters):items} paused={paused||!visible}/></span>
      <strong><span className="folder-shelf__icon">{kind?<CharacterGlyph kind={kind}/>:<FolderIcon aria-hidden="true"/>}</span><span className="folder-shelf__name">{entry.name}</span></strong>
      {count!==undefined&&<small>{count.toLocaleString()}장</small>}
    </button>
  </article>;
}

export function characterCovers(entry:Entry,index?:CharacterIndex):Asset[] {
  const node=index?.nodes.find(node=>node.id===entry.characterNode);
  return node?.thumbnailAssetId?[{id:node.thumbnailAssetId,kind:'image',contentRating:index?.contentRatings?.[node.thumbnailAssetId]??null}]:[];
}
export function FolderCard({id,name,count,items,paused,childrenLabel,kind,onSelect,onActions,onVisible}:{id:string;name:string;count?:number;items:Asset[];paused:boolean;childrenLabel?:string;/** Marks a character folder (glyph and card tint); absent for an asset folder. */kind?:CharacterFolderKind;onSelect():void;/** Long press opens the card's action sheet. */onActions?():void;onVisible(id:string,visible:boolean):void}) {
  const press=useLongPress({enabled:!!onActions,onLongPress:()=>onActions?.()});
  const host=useRef<HTMLButtonElement>(null),[visible,setVisible]=useState(false);
  useEffect(()=>{
    if(!host.current)return;
    if(!window.IntersectionObserver){setVisible(true);onVisible(id,true);return;}
    const observer=new IntersectionObserver(records=>{const next=records.some(r=>r.isIntersecting);setVisible(next);onVisible(id,next);},{rootMargin:'120px'});
    observer.observe(host.current);return()=>observer.disconnect();
  },[id,onVisible]);
  return <button ref={host} className={`library-folder${kind?' is-character':''}`} {...press.bind} onClick={press.click(onSelect)} aria-label={count===undefined?name:`${name}, ${count}개`} aria-description={kind?KIND_NAMES[kind]:undefined}><span className="folder-thumbnail"><CoverGroup items={items} paused={paused||!visible}/>{count!==undefined&&<CountBadge variant="scrim" className="folder-thumbnail__count" value={count}/>}</span><span className="folder-caption">{kind&&<CharacterGlyph kind={kind}/>}<strong>{name}</strong></span>{childrenLabel&&<small>{childrenLabel}</small>}</button>;
}
export function FolderCards({items,entries,characters,paused,revision,onSelect,onActions,strip=false,subtree=false}:{items:Entry[];entries:Entry[];characters?:CharacterIndex;paused:boolean;revision:number;onSelect(view:View):void;/** Long press on a plain folder card; character folders have no sheet. */onActions?(entry:Entry):void;strip?:boolean;/** The server serves subtree listings, so a card's cover is the newest image anywhere below it. */subtree?:boolean}) {
  const host=useRef<HTMLDivElement>(null);
  useFirstAppearance(host,items.length,!paused,"classification-folders",".library-folder");
  const {covers,onVisible}=useFolderCovers(items,paused,revision,entries,subtree);
  const [folded,setFolded]=useState(false);
  const stripId=useId();
  const kind=items.every(entry=>characterKindOf(entry)==='series')?'시리즈':'폴더';
  // The gallery's strip has no entrance of its own: it arrives with the folder's quiet fade.
  if(strip)return <div className="folder-strip">
    <FolderShelf label={`${kind} ${items.length}`} cardsId={stripId} cardsHidden={folded}
      accessory={<ShelfTools label={kind} controls={stripId}
        folded={folded} setFolded={setFolded}/>}
      cards={items.map(entry=><ShelfFolderCard key={entry.id} entry={entry} items={covers[entry.id]??[]} characters={characters} paused={paused} onSelect={()=>onSelect(entryView(entry))} onActions={onActions&&!entry.characterNode?()=>onActions(entry):undefined} onVisible={onVisible}/>)} />
  </div>;
  return <div ref={host} className={strip?'library-children':'library-folder-grid'}>{items.map(entry=><FolderCard key={entry.id} id={entry.id} name={entry.name} kind={characterKindOf(entry)} count={folderCardCount(entry)} items={entry.characterNode?characterCovers(entry,characters):covers[entry.id]??[]} paused={paused} childrenLabel={entries.some(item=>item.parent_id===entry.id)?`하위 폴더 ${entries.filter(item=>item.parent_id===entry.id).length}`:undefined} onSelect={()=>onSelect(entryView(entry))} onActions={onActions&&!entry.characterNode?()=>onActions(entry):undefined} onVisible={onVisible}/>)}</div>;
}
const coverDate=(asset:Asset)=>asset.collected_at??asset.created_at??'';
/** Plain subfolders under `id`, nearest first, that hold assets: covers for a folder with few direct assets. */
function coverDescendants(entries:Entry[],id:string,limit=6):Entry[]{
  const found:Entry[]=[];let level=[id];
  while(level.length&&found.length<limit){
    const next=entries.filter(item=>!item.characterNode&&item.parent_id!=null&&level.includes(item.parent_id));
    found.push(...next.filter(item=>item.asset_count>0));level=next.map(item=>item.id);
  }
  return found.slice(0,limit);
}
async function folderCoverPage(id:string,signal:AbortSignal,subtree=false):Promise<Asset[]>{
  const params=new URLSearchParams({classification_id:id,limit:'3'});
  if(subtree)params.set('subtree','1');
  return normalizePage(await api<Page>(`/v1/library/assets?${params}`,signal)).items.slice(0,3);
}
export function useFolderCovers(items:Entry[],paused:boolean,revision:number,entries:Entry[]=[],subtree=false){
  const [visible,setVisible]=useState<Set<string>>(new Set()),[covers,setCovers]=useState<Record<string,Asset[]>>({});
  const completed=useRef({key:'',ids:new Set<string>()});
  const retryBudget=useRef({key:'',count:0});
  const [retry,setRetry]=useState(0);
  const onVisible=useRef((id:string,show:boolean)=>setVisible(old=>{if(old.has(id)===show)return old;const next=new Set(old);if(show)next.add(id);else next.delete(id);return next;})).current;
  const key=JSON.stringify([revision,subtree,items.map(item=>item.id)]),visibleKey=[...visible].sort().join(',');
  useEffect(()=>{
    if(paused||!revision){retryBudget.current={key,count:0};return;}
    if(completed.current.key!==key)completed.current={key,ids:new Set()};
    if(retryBudget.current.key!==key)retryBudget.current={key,count:0};
    const pending=items.filter(item=>visible.has(item.id)&&!item.characterNode&&!completed.current.ids.has(item.id));
    const controller=new AbortController();
    let failed=false,timer=0;
    void mapBounded(pending,2,async item=>{
      try{let found=await folderCoverPage(item.id,controller.signal,subtree),incomplete=false;
        // A folder that keeps its assets in subfolders (e.g. 기타) borrows their newest ones; a
        // server with subtree listings already answered with the newest anywhere below it.
        if(!subtree&&found.length<3){
          const more=await mapBounded(coverDescendants(entries,item.id),2,child=>folderCoverPage(child.id,controller.signal).catch(()=>{incomplete=true;return [] as Asset[];}),controller.signal);
          const seen=new Set(found.map(asset=>asset.id));
          found=[...found,...more.flat().filter(asset=>!seen.has(asset.id)&&seen.add(asset.id)).sort((a,b)=>coverDate(b).localeCompare(coverDate(a)))].slice(0,3);
        }
        if(!controller.signal.aborted){if(incomplete)failed=true;else completed.current.ids.add(item.id);setCovers(old=>({...old,[item.id]:found}));}
      }catch{failed=true;/* A missing cover must not block navigation. */}
    },controller.signal).then(()=>{
      if(controller.signal.aborted||!failed)return;
      const delay=[1000,3000,10_000][retryBudget.current.count];
      if(delay===undefined)return;
      retryBudget.current.count++;
      timer=window.setTimeout(()=>setRetry(value=>value+1),delay);
    }).catch(()=>{});
    return()=>{controller.abort();window.clearTimeout(timer);};
  },[key,visibleKey,paused,revision,retry]);
  return {covers,onVisible};
}
