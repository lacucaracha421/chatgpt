import { cleanup, renderHook, waitFor } from '@testing-library/react';
import {useState} from 'react';
import {afterEach, describe, expect, it, vi} from 'vitest';
import { AssetListChanged, assetTocPath, fetchAssetRange, readAssetToc, useAssetToc, type AssetRangeList, type AssetToc, type AssetTocPage } from './assetToc';
import {EMPTY_FILTERS} from './assetFilters';
import type {Asset, Page, View} from './types';

const mocks=vi.hoisted(()=>({api:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,errorText:(error:Error)=>error.message}));
afterEach(()=>{cleanup();vi.clearAllMocks();});
const G='a'.repeat(64),view:View={tab:'library',title:'All'};
const assets=(start:number,count:number):Asset[]=>Array.from({length:count},(_,i)=>({id:String(start+i),kind:'image',thumbnail_available:false}));
const toc:AssetToc={tocVersion:1,listGeneration:G,totalCount:1000,sort:'newest',buckets:[{key:'2026-09',startIndex:0,count:600,startCursor:null},{key:'2025-12',startIndex:600,count:400,startCursor:'bucket-600'}]};
const initial:AssetRangeList={toc,ranges:[{startIndex:0,items:assets(0,40),nextCursor:'40',hasMore:true}]};
const reply=(start:number,count=40):Page=>({items:assets(start,count),next_cursor:String(start+count),has_more:start+count<1000,list_generation:G});

it('uses the bucket start cursor and includes the bucket first item',async()=>{
  const read=vi.fn(async()=>reply(600)),controller=new AbortController();
  const range=await fetchAssetRange(initial,600,40,read,controller.signal);
  expect(read).toHaveBeenCalledWith('bucket-600',controller.signal);
  expect(range.startIndex).toBe(600);expect(range.items[0].id).toBe('600');
});
it('refuses changed generations before publishing any fetched rows',async()=>{
  await expect(fetchAssetRange(initial,600,40,async()=>({...reply(600),list_generation:'b'.repeat(64)}),new AbortController().signal)).rejects.toBeInstanceOf(AssetListChanged);
});
it('keeps query filters, sort, album identity and the current device offset on TOC requests',()=>{
  const filters={media:'videos' as const,aspect:'portrait' as const,duration:'under_30s' as const,sort:'oldest' as const};
  const url=new URL(assetTocPath({...view,classification:'folder'},filters,540),'https://test');
  expect(Object.fromEntries(url.searchParams)).toMatchObject({toc:'1',utcOffsetMinutes:'540',sort:'oldest',classification_id:'folder',media_kind:'videos',aspect_ratio:'portrait',duration_ms_max:'30000'});
  expect(url.searchParams.has('cursor')).toBe(false);expect(url.searchParams.has('limit')).toBe(false);
  const album=new URL(assetTocPath({...view,album:{id:'a',libraryId:'l',epoch:4}},EMPTY_FILTERS),'https://test');
  expect(album.pathname).toBe('/v1/albums/assets');expect(Object.fromEntries(album.searchParams)).toMatchObject({albumId:'a',libraryId:'l',epoch:'4',utcOffsetMinutes:String(-new Date().getTimezoneOffset())});
});
it.each([400,404,422,'offline'])('silently falls back when TOC fails: %s',async(status)=>{
  mocks.api.mockRejectedValueOnce(new Error(String(status)));
  expect(await readAssetToc(view,EMPTY_FILTERS,new AbortController().signal)).toBeNull();
});

describe('App range integration',()=>{
  type Host=Page&AssetTocPage&{version:number;generation:string;view:View;filters:typeof EMPTY_FILTERS;cursor:null};
  const seed=():Host=>({...reply(0),version:1,generation:G,view,filters:EMPTY_FILTERS,cursor:null,tocRequest:Promise.resolve(toc)});
  it('refreshes cached bucket semantics without losing loaded ranges',async()=>{
    const cached={...seed(),assetRanges:initial};
    const updated={...toc,utcOffsetMinutes:540,buckets:[{...toc.buckets[0],key:'2026-10'},toc.buckets[1]]};
    const hook=renderHook(()=>{const [page,setPage]=useState({...cached,tocRequest:Promise.resolve(updated)});return useAssetToc(page,setPage,vi.fn(),vi.fn());});
    await waitFor(()=>expect(hook.result.current?.toc.utcOffsetMinutes).toBe(540));
    expect(hook.result.current?.ranges).toBe(initial.ranges);
  });
});
