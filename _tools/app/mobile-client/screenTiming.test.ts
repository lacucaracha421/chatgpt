import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import { beginScreenTiming, cancelScreenTiming, screenReady, screenTiming } from './perf';
import {resetPerfEnabledForTests} from './perfEnabled';

let request:ReturnType<typeof vi.fn>;
let now=0;
const payloads=()=>request.mock.calls.map(call=>JSON.parse(call[2]));
function root(html=''){
  const host=document.createElement('div');host.innerHTML=html;document.body.append(host);
  const box=()=>({top:0,left:0,right:100,bottom:100,width:100,height:100,x:0,y:0,toJSON(){}});
  host.getBoundingClientRect=box;
  for(const child of host.querySelectorAll('*'))child.getBoundingClientRect=box;
  return host;
}
beforeEach(()=>{
  resetPerfEnabledForTests();
  vi.useFakeTimers();now=10;vi.spyOn(performance,'now').mockImplementation(()=>now);
  request=vi.fn();window.LakomicsNative={request,cancel:vi.fn(),perfEnabled:()=>true};
});
afterEach(()=>{cancelScreenTiming();vi.clearAllTimers();vi.useRealTimers();vi.restoreAllMocks();delete window.LakomicsNative;document.body.innerHTML='';});

it('emits a single fixed-name line from the tap through data and existing image settlement',async()=>{
  const host=root('<span data-perf-image-pending="true"></span><img src="https://private/image">');
  const image=host.querySelector('img')!;let complete=false;
  Object.defineProperty(image,'complete',{get:()=>complete});image.decode=vi.fn();
  const span=screenTiming('album','open')!;
  now=40;span.ready(host);expect(request).not.toHaveBeenCalled();
  vi.advanceTimersByTime(16);
  now=80;host.querySelector('span')!.removeAttribute('data-perf-image-pending');await Promise.resolve();
  expect(request).not.toHaveBeenCalled();complete=true;image.dispatchEvent(new Event('load'));
  span.ready(host);span.finish('canceled');image.dispatchEvent(new Event('error'));
  expect(payloads()).toEqual([{event:'screen',screen:'album',trigger:'open',readyMs:30,imagesReadyMs:70,status:'ok'}]);
  expect(image.decode).not.toHaveBeenCalled();expect(image.loading).not.toBe('eager');expect(JSON.stringify(payloads())).not.toContain('private');
});
it('cancels superseded interactions and does not accept a different screen ready signal',()=>{
  beginScreenTiming('collections','tab');now=20;beginScreenTiming('notes','tab');
  now=30;screenReady('collections',root());expect(request).toHaveBeenCalledTimes(1);
  now=45;screenReady('notes',root());screenReady('notes',root());vi.advanceTimersByTime(16);
  expect(payloads()).toEqual([
    {event:'screen',screen:'collections',trigger:'tab',readyMs:-1,imagesReadyMs:-1,status:'canceled'},
    {event:'screen',screen:'notes',trigger:'tab',readyMs:25,imagesReadyMs:25,status:'ok'},
  ]);
});
it('records errors separately and immediate retained/empty back entries once',()=>{
  beginScreenTiming('collection.work','open');now=60;screenReady('collection.work',root(),'error');
  beginScreenTiming('home','back');now=70;screenReady('home',root());vi.advanceTimersByTime(16);
  expect(payloads()[0]).toMatchObject({readyMs:50,imagesReadyMs:-1,status:'error'});
  expect(payloads()[1]).toMatchObject({screen:'home',trigger:'back',readyMs:10,imagesReadyMs:10,status:'ok'});
});
