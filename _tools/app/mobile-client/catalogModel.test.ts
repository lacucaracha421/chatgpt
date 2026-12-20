import {describe,it,expect} from 'vitest';
import { DEFAULT_CATALOG_QUERY, catalogError, catalogPath, catalogPathIssue, catalogTagQuery, wireExcludedTags } from './catalogModel';
const params=(path:string)=>new URL(path,'https://example.invalid').searchParams;
describe('catalog read identities',()=>{
  it('quotes a tag value without turning it into an expression',()=>{expect(catalogTagQuery('artist','a" OR b\\')).toBe('artist:"a\\" OR b\\\\"');});
});
describe('catalog device filters',()=>{
  it('sends the user text byte-for-byte and adds no filter parameters by default',()=>{
    const path=catalogPath({...DEFAULT_CATALOG_QUERY,text:'작가 AND tag:"밤"'},null);
    expect(params(path).get('text')).toBe('작가 AND tag:"밤"');
    expect(params(path).has('categories')).toBe(false);expect(params(path).has('excludedTags')).toBe(false);expect(params(path).has('searchMode')).toBe(false);
    expect([...params(path).keys()]).toEqual(['provider','language','text','sort','scope','revealBlocked','limit']);
  });
  it('sends exact namespace/value pairs and collapses duplicates',()=>{
    const path=catalogPath({...DEFAULT_CATALOG_QUERY,excludedTags:[{namespace:'female',value:'scat'}]},null);
    expect(JSON.parse(params(path).get('excludedTags')!)).toEqual([{namespace:'female',value:'scat'}]);
    expect(wireExcludedTags([{namespace:'artist',value:'foo'},{namespace:'artist',value:'foo'}])).toEqual([{namespace:'artist',value:'foo'}]);
    // Sorted so the frozen cursor identity is stable across devices.
    expect(wireExcludedTags([{namespace:'parody',value:'b'},{namespace:'artist',value:'a'}])).toEqual([{namespace:'artist',value:'a'},{namespace:'parody',value:'b'}]);
    // A namespaced entry is a tag lookup, never a title substring search.
    expect(params(catalogPath({...DEFAULT_CATALOG_QUERY,text:'',excludedTags:[{namespace:'female',value:'scat'}]},null)).get('text')).toBe('');
  });
  it('keeps a cursor-only follow-up free of re-sent filters',()=>{
    const next=catalogPath({...DEFAULT_CATALOG_QUERY,categories:[1],excludedTags:[{namespace:'female',value:'scat'}]},'signed/+',{searchMode:true});
    expect([...params(next).keys()]).toEqual(['cursor']);
  });
});
const manyTags=(count:number)=>{const value='x'.repeat(24);return Array.from({length:count},(_,i)=>({namespace:'artist',value:`${value}${i}`}));};
describe('catalog wire bounds',()=>{
  it('reports an over-large filter instead of composing a rejected request',()=>{
    const over={...DEFAULT_CATALOG_QUERY,categories:[] as number[],excludedTags:manyTags(64)};
    expect(catalogPathIssue(over)).toBe('filterTooLarge');
    expect(catalogPathIssue({...DEFAULT_CATALOG_QUERY,excludedTags:[{namespace:'female',value:'scat'}]})).toBe('none');
  });
});

describe('catalogError',()=>{
  it('tells a work gone from the source site and an unavailable work apart from a missing catalog route',()=>{
    expect(catalogError({status:404,details:{detail:'work not found on k-hentai'}})).toBe('원본 사이트에서 이 작품을 찾을 수 없습니다. 삭제됐을 수 있으니 다른 판본이 있으면 그쪽을 열어 보세요.');
    expect(catalogError({status:404,details:{detail:'Catalog work is unavailable'}})).toBe('지금 목록에서는 이 작품을 볼 수 없습니다. 새로고침해 주세요.');
    expect(catalogError({status:404,details:{detail:'Not Found'}})).toBe('서버에 모바일 카탈로그 기능이 필요합니다.');
    expect(catalogError({status:404})).toBe('서버에 모바일 카탈로그 기능이 필요합니다.');
  });
});
