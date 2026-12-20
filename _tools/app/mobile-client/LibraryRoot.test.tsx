import {render,openScreenSearch} from './screenSearchTest';
import {useState} from 'react';
import {act,cleanup,fireEvent,screen,waitFor} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {LibraryRoot} from './LibraryRoot';
import {FolderCards} from './FolderCards';
import {mergeLibraryEntries} from './libraryModel';
import type {CharacterIndex} from './characterModel';
import {resetHomeSourceCache} from './homeCache';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn(),thumbnail:vi.fn(async(asset)=>asset)}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:String}));
vi.mock('./media',()=>({loadThumbnail:mocks.thumbnail}));
const characters:CharacterIndex={version:1,authority:'pc',authorityEpoch:0,capabilities:{read:true,write:false},ready:true,revision:'a'.repeat(64),publishedAt:null,nodes:[
 {id:'series:s',kind:'series',sourceId:'s',seriesId:'s',parentId:null,name:'블루 아카이브',description:'',thumbnailAssetId:'series-cover',manualOnly:false,excluded:false},
 {id:'group:g',kind:'group',sourceId:'g',seriesId:'s',parentId:'series:s',name:'학생회',description:'',thumbnailAssetId:'group-cover',manualOnly:false,excluded:false},
 {id:'character:c',kind:'character',sourceId:'c',seriesId:'s',parentId:'group:g',name:'유우카',description:'',thumbnailAssetId:'character-cover',manualOnly:false,excluded:false}
],scopes:[]};
const entries=mergeLibraryEntries([{id:'game',name:'게임',parent_id:null,asset_count:20},{id:'s',name:'블루 아카이브',parent_id:'game',asset_count:10}],characters);
const props={entries,characters,recentFolders:['s'],items:[{id:'all-cover',kind:'image',preview:'data:image/png;base64,AA'}],total:20,paused:false,busy:false,revision:1,onSelect:vi.fn(),onOpenArtist:vi.fn(),onRefresh:vi.fn(),albumTree:null,albumError:'',segment:'folders' as const,onSegment:vi.fn(),restoreScroll:0,onScroll:vi.fn()};
beforeEach(()=>{
 localStorage.clear();resetHomeSourceCache();vi.stubGlobal('ResizeObserver',class{observe(){}unobserve(){}disconnect(){}});
 mocks.api.mockReset().mockImplementation(async(path:string)=>path==='/v1/library/artists'?{artists:[]}:{items:[{id:'cover',kind:'image',preview:'data:image/png;base64,AA'}],has_more:false,next_cursor:null});
});
afterEach(()=>{cleanup();vi.clearAllMocks();vi.unstubAllGlobals();});
it('searches nested albums from the unified field and opens a Library scope',async()=>{
 const tree={adopted:true,libraryId:'a'.repeat(32),epoch:1,code:'',albums:[{id:'a',parentId:null,name:'앨범 A',iconKey:null,colorKey:null},{id:'b',parentId:'a',name:'여행',iconKey:null,colorKey:null}]};
 function Root(){const [segment,onSegment]=useState<'folders'|'albums'>('folders');return <LibraryRoot {...props} albumTree={tree} segment={segment} onSegment={onSegment}/>;}
 render(<Root/>);fireEvent.click(screen.getByRole('radio',{name:'앨범'}));
 await screen.findByText('앨범 A');expect(screen.queryByText('여행')).toBeNull();
 openScreenSearch();
 fireEvent.change(screen.getByRole('searchbox',{name:'에셋 찾기'}),{target:{value:'여행'}});
 const result=screen.getByRole('button',{name:'여행'});
 expect(result.className).toBe('asset-search-result');
 fireEvent.click(result);expect(props.onSelect).toHaveBeenLastCalledWith(expect.objectContaining({album:{id:'b',libraryId:tree.libraryId,epoch:1}}));
 expect(screen.queryByRole('dialog')).toBeNull();
 fireEvent.change(screen.getByRole('searchbox',{name:'에셋 찾기'}),{target:{value:'missing'}});
 await screen.findByText('검색 결과 없음');
});
it('keeps folder thumbnails mounted while switching to albums and back',async()=>{
 const tree={adopted:true,libraryId:'a'.repeat(32),epoch:1,code:'',albums:[{id:'a',parentId:null,name:'앨범 A',iconKey:null,colorKey:null}]};
 function Root(){const [segment,onSegment]=useState<'folders'|'albums'>('folders');return <LibraryRoot {...props} albumTree={tree} segment={segment} onSegment={onSegment}/>;}
 render(<Root/>);
 const folderImage=await waitFor(()=>{const image=document.querySelector('.library-root-folders img');if(!image)throw new Error('folder thumbnail not ready');return image;});
 fireEvent.click(screen.getByRole('radio',{name:'앨범'}));await screen.findByText('앨범 A');
 fireEvent.click(screen.getByRole('radio',{name:'분류'}));
 expect(document.querySelector('.library-root-folders img')).toBe(folderImage);
});
it('loads only visible folder covers with two concurrent reads and aborts them when paused',async()=>{
 const observers:{callback:IntersectionObserverCallback;target?:Element}[]=[];
 vi.stubGlobal('IntersectionObserver',class{entry:{callback:IntersectionObserverCallback;target?:Element};constructor(callback:IntersectionObserverCallback){this.entry={callback};observers.push(this.entry);}observe(target:Element){this.entry.target=target;}disconnect(){}});
 const folders=Array.from({length:6},(_,i)=>({id:String(i),name:`폴더 ${i}`,parent_id:null,asset_count:1}));
 const signals:AbortSignal[]=[];const release:(()=>void)[]=[];
 mocks.api.mockImplementation((_path,signal)=>new Promise(resolve=>{signals.push(signal);release.push(()=>resolve({items:[],has_more:false,next_cursor:null}));}));
 const view=render(<FolderCards items={folders} entries={folders} paused={false} revision={1} onSelect={()=>{}}/>);
 expect(mocks.api).not.toHaveBeenCalled();
 act(()=>observers.slice(0,4).forEach(o=>o.callback([{isIntersecting:true,target:o.target}] as IntersectionObserverEntry[],{} as IntersectionObserver)));
 await waitFor(()=>expect(mocks.api).toHaveBeenCalledTimes(2));
 await act(async()=>release[0]());await waitFor(()=>expect(mocks.api).toHaveBeenCalledTimes(3));
 expect(mocks.api.mock.calls.every(([path])=>String(path).includes('limit=3'))).toBe(true);
 view.rerender(<FolderCards items={folders} entries={folders} paused revision={1} onSelect={()=>{}}/>);
 expect(signals.every(signal=>signal.aborted)).toBe(true);
});
it('marks character folders apart from asset folders with a glyph and a card class',()=>{
 const view=render(<FolderCards items={entries} entries={entries} characters={characters} paused revision={1} onSelect={()=>{}}/>);
 const cards=[...view.container.querySelectorAll('.library-folder')];
 const game=cards.find(card=>card.textContent?.includes('게임'))!,series=cards.find(card=>card.textContent?.includes('블루 아카이브'))!;
 expect(game.classList.contains('is-character')).toBe(false);expect(game.querySelector('.character-glyph')).toBeNull();
 expect(series.classList.contains('is-character')).toBe(true);expect(series.querySelector('.character-glyph')).not.toBeNull();
 expect(series.getAttribute('aria-description')).toBe('캐릭터 시리즈');
});
