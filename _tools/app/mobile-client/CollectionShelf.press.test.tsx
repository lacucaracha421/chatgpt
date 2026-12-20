import {act,cleanup,render} from '@testing-library/react';
import {readFileSync} from 'node:fs';
import {afterEach,expect,it,vi} from 'vitest';
vi.mock('./collectionArtwork',()=>({useCoverUrl:()=>null}));
import {ShelfTile} from './CollectionShelf';
const css=readFileSync('mobile-client/collectionShelf.css','utf8');
afterEach(()=>{cleanup();vi.useRealTimers();vi.unstubAllGlobals();});
it('marks shelf covers for containment in both picked and unpicked states',()=>{
  const item={id:'work',name:'작품',type:'game' as const};
  const view=render(<ShelfTile item={item} revision="1" active privacy={false} picked={false} onTap={()=>{}}/>);
  expect(view.container.querySelector('button')?.classList.contains('collection-cover-cell')).toBe(true);
  view.rerender(<ShelfTile item={item} revision="1" active privacy={false} picked onTap={()=>{}}/>);
  expect(view.container.querySelector('button.collection-cover-cell[aria-selected="true"]')).toBeTruthy();
});
it('keeps the picked cover above a settling neighbour',()=>{
  const type='game' as const;
  vi.useFakeTimers();
  vi.stubGlobal('matchMedia',()=>({matches:false}));
  const style=document.createElement('style');
  style.textContent=readFileSync('src/collections/CollectionBrowser.css','utf8')+
    readFileSync('src/collections/case/LightCase.css','utf8').replace(/^@import[^\n]*\n/,'')+
    readFileSync('src/collections/collectionShelfRules.css','utf8')+css;
  document.head.append(style);
  try {
    const draw=(picked:number)=><div className="mobile-collections"><div className="collection-list collection-list--shelf">{[0,1].map(index=>
      <div className="collection-list__cell" key={index}><ShelfTile item={{id:String(index),name:'작품',type}} revision="1" active privacy={false} picked={picked===index} onTap={()=>{}}/></div>)}</div></div>;
    const view=render(draw(1));
    const box=view.container.querySelector('.cs-box');
    view.rerender(draw(0));
    const cells=view.container.querySelectorAll<HTMLElement>('.collection-list__cell');
    expect(cells[1].querySelector('[data-settling]')).not.toBeNull();
    const layer=(index:number)=>Number(getComputedStyle(cells[index]).zIndex);
    expect(layer(0)).toBeGreaterThan(layer(1));
    const settling=layer(1);
    act(()=>vi.advanceTimersByTime(420));
    expect(layer(1)).toBeLessThan(settling);
    expect(layer(0)).toBeGreaterThan(layer(1));
    expect(view.container.querySelector('.cs-box')).toBe(box);
  } finally {style.remove();}
});
