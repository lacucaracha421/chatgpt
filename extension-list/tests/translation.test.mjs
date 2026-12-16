import { translationObserver } from './translation-observer-fixture.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {memoryCache} from './translation-cache-fixture.mjs';
import {readFile} from 'node:fs/promises';
import {JSDOM} from '../../_tools/app/node_modules/jsdom/lib/api.js';
const service = await readFile(new URL('../src/translate-service.js', import.meta.url), 'utf8');
const coreSources = await Promise.all(['korean-rules', 'korean', 'terms', 'deadline'].map(name => readFile(new URL(`../src/translation/${name}.js`, import.meta.url), 'utf8')));
const ownSender = {id:'fixture-extension',url:'chrome-extension://fixture-extension/options/options.html'};
const content = await readFile(new URL('../src/x-translate.js', import.meta.url), 'utf8');
function fakeTimers(w) {
  let now = 0, nextId = 0;
  const timers = new Map();
  w.Date.now = () => now;
  w.setTimeout = (callback, delay = 0, ...args) => {
    const id = ++nextId;
    timers.set(id, { at: now + Math.max(0, Number(delay) || 0), callback, args });
    return id;
  };
  w.clearTimeout = id => timers.delete(id);
  Object.defineProperty(w, "requestAnimationFrame", { configurable: true, writable: true, value: callback => w.setTimeout(() => callback(now), 16) });
  const flush = async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); };
  async function advance(ms) {
    const end = now + ms;
    for (;;) {
      await flush();
      const next = [...timers.entries()].filter(([, timer]) => timer.at <= end)
        .sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
      if (!next) break;
      now = next[1].at; timers.delete(next[0]); next[1].callback(...next[1].args);
    }
    now = end; await flush();
    for (;;) {
      const next = [...timers.entries()].filter(([, timer]) => timer.at <= end)
        .sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
      if (!next) break;
      timers.delete(next[0]); next[1].callback(...next[1].args); await flush();
    }
  }
  return { advance };
}
function translationWindow(html, handleMessage) {
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window;
  const listeners=[];
  // The background answers an update and then announces it through storage.onChanged, which
  // is how the content script learns the new settings; that path is exercised here too.
  w.chrome={runtime:{sendMessage(message,callback){
    const result=handleMessage(message);
    if(message.type==='translation:update') for(const fn of listeners) fn({'lakomics:translation:v1':{newValue:{enabled:result.enabled}}},'local');
    callback(result);
  }},storage:{onChanged:{addListener(fn){listeners.push(fn);}}}};
  return w;
}
function fixture(initial={}, fetcher, cacheStore=memoryCache()) {
  const memory = structuredClone(initial), calls = [], gets = [], sets = [];
  const context = vm.createContext({ AbortController, setTimeout, clearTimeout, LakomicsTranslationCacheStore: cacheStore,
    chrome:{runtime:{id:ownSender.id},storage:{local:{async get(keys){gets.push(keys); return structuredClone(memory);},async set(v){sets.push(Object.keys(v)); Object.assign(memory,structuredClone(v));},async remove(keys){keys.forEach(k=>delete memory[k]);}}}},
    fetch:async(url,init)=>{calls.push({url,init}); return fetcher ? fetcher(url,init) : {ok:true,json:async()=>({choices:[{message:{content:'안녕하세요 [[LINK_0]]'}}]})};},
  });
  for (const source of coreSources) vm.runInContext(source,context);
  vm.runInContext(service,context);
  return {memory,calls,gets,sets,cacheStore,cache:cacheStore.cache,handle:(message,sender=ownSender)=>context.LakomicsTranslation.handle(message,sender)};
}
const SHARD='lakomics:translation-cache:v4:';
const shardKeys=memory=>Object.keys(memory).filter(key=>key.startsWith(SHARD));
const cachedTexts=memory=>shardKeys(memory).flatMap(key=>memory[key].map(([text])=>text.slice(text.indexOf('\n')+1)));
const legacy = {'xtranslate:gm:oit.settings.v2':{provider:'ollama',openrouterApiKey:'fixture-key',ollamaApiKey:'retired',autoTranslate:true},'xtranslate:gm:oit.cache.v2':{old:'cache'}};
const cyberpunkPost = "Female V (I would've preferred Male), SoulKiller, David Martinez, there's a lot of references to the 2077 event line";
const cyberpunkTranslation = '여성 V(난 남성 V가 더 좋았겠지만), 소울킬러, 데이비드 마르티네즈 등 2077 사건 줄거리를 참조한 부분이 많네';
const chatbotReply = '이 메시지는 번역할 X 게시물이 아니라 대화 상대가 직접 쓴 내용이고 그에 맞춰 답변할게요.\n- **Cyberpunk 2077**: 여러 등장인물을 언급하셨네요.\n어떤 부분이 궁금하신지 원문을 붙여 주세요.';
const translationReply = content => ({ok:true,json:async()=>({choices:[{message:{content}}]})});

test('single post is JSON source data, preserving line breaks and link placeholders',async()=>{
  const text=cyberpunkPost+'\n[[LINK_0]]',f=fixture(legacy,async()=>translationReply(cyberpunkTranslation+'\n[[LINK_0]]'));
  assert.equal((await f.handle({type:'translation:request',text})).ok,true);
  const body=JSON.parse(f.calls[0].init.body),user=body.messages.find(message=>message.role==='user');
  assert.deepEqual(JSON.parse(user.content),{text});
});

test('chatbot answer is retried on fallback, normal translation is accepted and cached',async()=>{
  let calls=0;
  const f=fixture(legacy,async()=>translationReply(++calls===1?chatbotReply:cyberpunkTranslation)),request={type:'translation:request',text:cyberpunkPost};
  assert.equal((await f.handle(request)).text,cyberpunkTranslation);
  assert.deepEqual(f.calls.map(call=>JSON.parse(call.init.body).model),['google/gemini-3.1-flash-lite','google/gemma-4-26b-a4b-it']);
  assert.equal((await f.handle(request)).text,cyberpunkTranslation);assert.equal(f.calls.length,2);
});

test('two rejected answers show invalid translation and are never cached, even without fallback',async()=>{
  for(const fallbackModel of ['google/gemma-4-26b-a4b-it','']){
    const f=fixture({'lakomics:translation:v1':{enabled:true,apiKey:'fixture-key',model:'google/gemini-3.1-flash-lite',fallbackModel}},async()=>translationReply(chatbotReply));
    const request={type:'translation:request',text:cyberpunkPost};
    for(let attempt=1;attempt<=2;attempt++){
      const result=await f.handle(request);assert.equal(result.code,'invalid_translation');assert.equal(result.text,undefined);
      assert.equal(f.calls.length,attempt*2,'a rejected answer must not satisfy the next request from cache');
    }
  }
});

test('guard catches added Markdown, excessive expansion and assistant wording independently',async()=>{
  for(const output of ['- 여성 V와 소울킬러','**여성 V**와 소울킬러','설명을 길게 해 드릴게요. '.repeat(50),'그에 맞춰 답변할게요.','어떤 부분이 궁금하신지 붙여 주세요.','말씀하신 내용은 게임 이야기네요.']){
    const f=fixture(legacy,async()=>translationReply(output));
    assert.equal((await f.handle({type:'translation:request',text:cyberpunkPost})).code,'invalid_translation',output);
  }
});

test('guard accepts source Markdown, short expansions, CJK expansion and ordinary translation vocabulary',async()=>{
  for(const [text,output]of [
    ['- **Female V**','- **여성 V**'],['Hi','안녕하세요 반갑습니다'],
    ['猫'.repeat(90),'고양이가 귀엽다 '.repeat(50)],
    ['Please translate this text and answer the question.','이 글을 번역하고 질문에 답변해 주세요.'],
    ['말씀하신 내용은 게임 이야기네요. And V?','말씀하신 내용은 게임 이야기네요. 그럼 V는?'],
    [cyberpunkPost,cyberpunkTranslation.repeat(3)],
  ]){
    const f=fixture(legacy,async()=>translationReply(output));
    assert.equal((await f.handle({type:'translation:request',text})).text,output.trim());
  }
});

test('batch rejects chatbot text without caching it, allowing the timeline single fallback',async()=>{
  const f=fixture(legacy,async()=>translationReply(JSON.stringify({translations:[{id:'v',text:chatbotReply}]})));
  const batch={type:'translation:request-batch',items:[{id:'v',text:cyberpunkPost}]};
  for(let attempt=1;attempt<=2;attempt++){
    const result=await f.handle(batch);assert.equal(result.items[0].code,'invalid_translation');assert.equal(f.calls.length,attempt);
  }
});

test('migration preserves OpenRouter key and automatic preference, removes retired settings without exposing keys',async()=>{
  const f=fixture({...legacy,'lakomics:translation-cache:v1':[['Hello','옛 번역']]}); const settings=await f.handle({type:'translation:settings'});
  assert.equal(settings.hasApiKey,true); assert.equal(settings.enabled,true); assert.equal(settings.apiKey,undefined);
  assert.equal(f.memory['lakomics:translation:v1'].apiKey,'fixture-key'); assert.equal(Object.keys(f.memory).some(k=>k.startsWith('xtranslate:gm:')),false);
  assert.equal(f.memory['lakomics:translation-cache:v1'],undefined); assert.deepEqual(f.memory['lakomics:translation-cache:v2']||[],[]);
});

test('requests use only Flash Lite, cache repeats and clear cached results',async()=>{
  const f=fixture(legacy); const request={type:'translation:request',text:'Hello [[LINK_0]]'};
  assert.equal((await f.handle(request)).ok,true); await f.handle(request); assert.equal(f.calls.length,1);
  assert.equal(f.calls[0].url,'https://openrouter.ai/api/v1/chat/completions');
  assert.equal(JSON.parse(f.calls[0].init.body).model,'google/gemini-3.1-flash-lite');
  await f.handle({type:'translation:clear'}); await f.handle(request); assert.equal(f.calls.length,2);
  await f.handle({type:'translation:update',enabled:false}); assert.equal((await f.handle(request)).code,'disabled'); assert.equal(f.calls.length,2);
});

test('selected translation model persists, clears incompatible cache and is used for later requests',async()=>{
  const f=fixture(legacy); const request={type:'translation:request',text:'Hello [[LINK_0]]'};
  assert.equal((await f.handle(request)).ok,true);
  const changed=await f.handle({type:'translation:update',model:'google/gemma-4-26b-a4b-it'});
  assert.equal(changed.model,'google/gemma-4-26b-a4b-it'); assert.equal(changed.modelLabel,'Gemma 4 26B A4B');
  assert.equal(f.memory['lakomics:translation:v1'].model,'google/gemma-4-26b-a4b-it');
  assert.deepEqual(f.memory['lakomics:translation-cache:v2']||[],[]);
  assert.equal((await f.handle(request)).ok,true); assert.equal(f.calls.length,2);
  assert.equal(JSON.parse(f.calls[1].init.body).model,'google/gemma-4-26b-a4b-it');
});

test('unsupported translation model is rejected without changing the current model',async()=>{
  const f=fixture(legacy);
  const before=await f.handle({type:'translation:settings'});
  const result=await f.handle({type:'translation:update',model:'vendor/not-a-model'});
  assert.equal(result.ok,false); assert.equal(result.code,'invalid_model');
  const after=await f.handle({type:'translation:settings'}); assert.equal(after.model,before.model);
});

test('off or cache clear rejects in-flight results without repopulating the cache',async()=>{
  for(const message of [{type:'translation:clear'},{type:'translation:update',enabled:false}]) {
    let finish, started;
    const ready=new Promise(r=>started=r);
    const f=fixture(legacy,async()=>{started(); return new Promise(r=>finish=r);});
    const pending=f.handle({type:'translation:request',text:'Hello'}); await ready; await f.handle(message);
    finish({ok:true,json:async()=>({choices:[{message:{content:'안녕하세요'}}]})});
    assert.equal((await pending).code,'disabled'); assert.deepEqual(f.memory['lakomics:translation-cache:v2']||[],[]);
  }
});

test('duplicated or unknown placeholders are rejected rather than cached',async()=>{
  for(const content of ['안녕 [[LINK_0]] [[LINK_0]]','안녕 [[LINK_1]]']){
    const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content}}]})}));
    assert.equal((await f.handle({type:'translation:request',text:'Hello [[LINK_0]]'})).code,'invalid_translation');
    assert.deepEqual(f.memory['lakomics:translation-cache:v2']||[],[]);
  }
});

test('a dropped placeholder is accepted so the page can re-attach the link',async()=>{
  const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'링크 없음'}}]})}));
  const result=await f.handle({type:'translation:request',text:'Hello [[LINK_0]]'});
  assert.equal(result.ok,true); assert.equal(result.text,'링크 없음');
});

test('output without Korean is a silent no-translation result, cached, while untranslated Kana stays invalid',async()=>{
  const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'Blue Archive www'}}]})}));
  const first=await f.handle({type:'translation:request',text:'Blue Archive www'});
  assert.equal(first.ok,true); assert.equal(first.text,null); assert.equal(first.untranslated,true);
  const again=await f.handle({type:'translation:request',text:'Blue Archive www'});
  assert.equal(again.text,null); assert.equal(f.calls.length,1);
  const kana=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'ブルアカ最高'}}]})}));
  assert.equal((await kana.handle({type:'translation:request',text:'ブルアカ最高'})).code,'invalid_translation');
});

test('single and batch requests time out at 12 and 18 seconds',async()=>{
  const delays=[], memory=structuredClone(legacy);
  const context=vm.createContext({ AbortController, clearTimeout,
    setTimeout:(callback,delay)=>{ delays.push(delay); return setTimeout(callback,delay===12000||delay===18000?0:delay); },
    chrome:{storage:{local:{async get(){return structuredClone(memory);},async set(v){Object.assign(memory,structuredClone(v));},async remove(){}}}},
    fetch:(url,init)=>new Promise((resolve,reject)=>init.signal.addEventListener('abort',()=>reject(new Error('aborted')))),
  });
  for (const source of coreSources) vm.runInContext(source,context);
  vm.runInContext(service,context);
  assert.equal((await context.LakomicsTranslation.handle({type:'translation:request',text:'Slow post'})).code,'timeout');
  assert.equal((await context.LakomicsTranslation.handle({type:'translation:request-batch',items:[{id:'1',text:'Slow a'},{id:'2',text:'Slow b'}]})).code,'timeout');
  assert.deepEqual(delays.filter(delay=>delay===12000||delay===18000),[12000,12000,18000,18000]);
});

test('Gemini 3.5 Flash Lite is offered while 3.1 Flash Lite stays the default',async()=>{
  const f=fixture({});
  const settings=await f.handle({type:'translation:settings'});
  assert.equal(settings.model,'google/gemini-3.1-flash-lite');
  assert.ok(settings.models.some(model=>model.id==='google/gemini-3.5-flash-lite'&&model.label==='Gemini 3.5 Flash Lite'));
});

test('source snapshots preserve emoji, line breaks and safe clickable links without rendering model HTML',()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">Hello<br><img alt="😀"><a href="https://x.com/hashtag/test">#test</a></div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window; w.__LAKOMICS_TEST__=true; w.IntersectionObserver=class{}; w.eval(content);
  const api=w.LakomicsTranslateContent, element=w.document.querySelector('div'), snapshot=api.source(element);
  assert.equal(snapshot.text,'Hello\n😀[[LINK_0]]'); assert.equal(api.needsTranslation(element,snapshot.text),true);
  api.render(element,snapshot,'<script>bad</script> 안녕하세요 [[LINK_0]]');
  assert.equal(w.document.querySelector('script'),null); assert.equal(w.document.querySelector('.lakomics-translation a').href,'https://x.com/hashtag/test');
  element.lang='ko'; assert.equal(api.needsTranslation(element,'한국어 게시물'),false); w.close();
});

test('mounted translator handles initial scan, recycled tweet text, off and on without stale results', async () => {
  const dom = new JSDOM('<div data-testid="tweetText" lang="en">Hello world</div>', {url:'https://x.com', runScripts:'outside-only',pretendToBeVisual:true});
  const w = dom.window, element = w.document.querySelector('div'), clock = fakeTimers(dom.window);
  let enabled = true, changed, requests = 0;
  element.getBoundingClientRect = () => ({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver = translationObserver(w);
  w.chrome = {runtime:{sendMessage(message, callback) {
    if(message.type==='translation:settings') callback({ok:true,enabled,hasApiKey:true});
    if(message.type==='translation:request') { requests++; callback({ok:true,text:message.text.includes('Changed')?'변경된 글':'안녕하세요'}); return; }
    if(message.type==='translation:request-batch') { requests++; callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:item.text.includes('Changed')?'변경된 글':'안녕하세요'}))}); }
  }}, storage:{onChanged:{addListener(fn) { changed=fn; }}}};
  w.eval(content); await clock.advance(400); assert.equal(w.document.querySelector('.lakomics-translation').textContent,'안녕하세요');
  element.textContent='Changed post'; await clock.advance(500);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'변경된 글');
  enabled=false; changed({'lakomics:translation:v1':{newValue:{enabled:false}}},'local'); await clock.advance(400);
  assert.equal(w.document.querySelector('.lakomics-translation'),null); assert.equal(requests,2);
  enabled=true; changed({'lakomics:translation:v1':{newValue:{enabled:true}}},'local'); await clock.advance(400);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'변경된 글'); assert.equal(requests,3); w.close();
});

test('batch request translates four items in one structured OpenRouter call',async()=>{
  const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:JSON.stringify({translations:[
    {id:'a',text:'안녕 [[LINK_0]]'}, {id:'b',text:'좋은 아침'}, {id:'c',text:'반가워요'}, {id:'d',text:'잘 자요'}
  ]})}}]})}));
  const result=await f.handle({type:'translation:request-batch',items:[
    {id:'a',text:'Hello [[LINK_0]]'}, {id:'b',text:'Good morning'}, {id:'c',text:'Nice to meet you'}, {id:'d',text:'Good night'}
  ]});
  assert.equal(result.ok,true); assert.equal(result.items.length,4); assert.equal(result.items[0].text,'안녕 [[LINK_0]]');
  assert.equal(f.calls.length,1);
  const body=JSON.parse(f.calls[0].init.body);
  assert.equal(body.model,'google/gemini-3.1-flash-lite'); assert.equal(body.response_format.type,'json_schema'); assert.equal(body.provider.require_parameters,true);
});

test('placeholder validation accepts reordered links',async()=>{
  const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'안녕 [[LINK_1]] 그리고 [[LINK_0]]'}}]})}));
  const result=await f.handle({type:'translation:request',text:'Hello [[LINK_0]] and [[LINK_1]]'});
  assert.equal(result.ok,true); assert.equal(result.text,'안녕 [[LINK_1]] 그리고 [[LINK_0]]');
});

test('background scheduler allows four translations in flight',async()=>{
  let active=0,maxActive=0; const releases=[];
  const f=fixture(legacy,async()=>{
    active+=1; maxActive=Math.max(maxActive,active);
    return new Promise(resolve=>releases.push(()=>{active-=1; resolve({ok:true,json:async()=>({choices:[{message:{content:'번역됨'}}]})});}));
  });
  const jobs=['One','Two','Three','Four','Five'].map(text=>f.handle({type:'translation:request',text}));
  await new Promise(resolve=>setTimeout(resolve,20)); assert.equal(maxActive,4);
  releases.shift()(); await new Promise(resolve=>setTimeout(resolve,20)); assert.equal(maxActive,4);
  while(releases.length) releases.shift()();
  await Promise.all(jobs); assert.equal(f.calls.length,5);
});

test('transient server failure retries once before succeeding',async()=>{
  let attempts=0;
  const f=fixture(legacy,async()=>++attempts===1
    ? {ok:false,status:500,headers:{get(){return null;}}}
    : {ok:true,json:async()=>({choices:[{message:{content:'재시도 성공'}}]})});
  const result=await f.handle({type:'translation:request',text:'Retry me'});
  assert.equal(result.ok,true); assert.equal(result.text,'재시도 성공'); assert.equal(attempts,2);
});

test('language detection trusts explicit tags but skips tiny foreign snippets',()=>{
  const dom=new JSDOM('<div data-testid="tweetText">text</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window; w.__LAKOMICS_TEST__=true; w.IntersectionObserver=class{}; w.eval(content);
  const api=w.LakomicsTranslateContent, element=w.document.querySelector('div');
  element.lang='ko'; assert.equal(api.needsTranslation(element,'한국어 게시물'),false);
  element.lang='en'; assert.equal(api.needsTranslation(element,'OK'),false); assert.equal(api.needsTranslation(element,'Hello world'),true);
  element.lang='ja'; assert.equal(api.needsTranslation(element,'猫が好き'),true);
  element.lang='und'; assert.equal(api.needsTranslation(element,'한국어 문장입니다'),false); assert.equal(api.needsTranslation(element,'mostly English words'),true);
  w.close();
});

test('visible tweets use one fast lane request and up to four-item batches',async()=>{
  const html=Array.from({length:9},(_,i)=>`<div data-testid="tweetText" lang="en">Post number ${i} text</div>`).join('');
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window);
  const batches=[]; let singles=0;
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:40,top:10+i*50,bottom:50+i*50});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){singles+=1; callback({ok:true,text:'빠른 번역'});}
    else if(message.type==='translation:request-batch'){batches.push(message.items.length); callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:`번역 ${item.id}`}))});}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(120);
  assert.equal(singles,1); assert.deepEqual(batches,[4,4]); assert.equal(w.document.querySelectorAll('.lakomics-translation').length,9); w.close();
});

test('rate limit header parsing falls back to the default unless the header states a value',()=>{
  const cases=[null,'','   ','soon','-1'];
  return Promise.all(cases.map(header=>{
    const f=fixture(legacy,async()=>({ok:false,status:429,headers:{get(name){return name.toLowerCase()==='retry-after'?header:null;}}}));
    return f.handle({type:'translation:request',text:'Rate limited'}).then(result=>{
      assert.equal(result.code,'http_429',`${JSON.stringify(header)} must stay a rate limit`);
      assert.equal(result.retryAfterMs,1500,`${JSON.stringify(header)} must use the default wait`);
    });
  }));
});

test('an explicit Retry-After of zero is honored instead of the default wait',async()=>{
  const f=fixture(legacy,async()=>({ok:false,status:429,headers:{get(name){return name.toLowerCase()==='retry-after'?'0':null;}}}));
  const result=await f.handle({type:'translation:request',text:'Rate limited'});
  assert.equal(result.code,'http_429'); assert.equal(result.retryAfterMs,0);
});

test('an HTTP-date Retry-After is converted to a bounded wait',async()=>{
  const f=fixture(legacy,async()=>({ok:false,status:429,headers:{get(name){return name.toLowerCase()==='retry-after'?new Date(Date.now()+4000).toUTCString():null;}}}));
  const result=await f.handle({type:'translation:request',text:'Rate limited'});
  assert.equal(result.code,'http_429'); assert.ok(result.retryAfterMs>0&&result.retryAfterMs<=4000,`wait was ${result.retryAfterMs}`);
});

test('a persistent rate limit stops after the documented retries instead of looping',async()=>{
  let attempts=0;
  const f=fixture(legacy,async()=>{attempts+=1; return {ok:false,status:429,headers:{get(){return '0';}}};});
  const results=await Promise.all([f.handle({type:'translation:request',text:'One'}),
    f.handle({type:'translation:request',text:'Two'})]);
  assert.ok(results.every(result=>result.ok===false&&result.code==='http_429'));
  // One attempt plus the single bounded retry the service is allowed to make.
  assert.equal(attempts,4,'a persistent rate limit is retried once per request and then gives up');
});

const contentSettingsKey=(()=>{
  const match=/const SETTINGS = "([^"]+)"/.exec(content);
  return match?match[1]:null;
})();
const serviceSettingsKey=(()=>{
  const match=/const SETTINGS = "([^"]+)"/.exec(service);
  return match?match[1]:null;
})();

test('content script and service worker agree on the lakomics:translation:v1 settings key',()=>{
  assert.equal(contentSettingsKey,'lakomics:translation:v1');
  assert.equal(serviceSettingsKey,'lakomics:translation:v1');
  assert.equal(serviceSettingsKey,contentSettingsKey,'both clients must share one storage key');
});

test('language detection translates short Han and Kana posts but still skips noise',()=>{
  const dom=new JSDOM('<div data-testid="tweetText">text</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window; w.__LAKOMICS_TEST__=true; w.IntersectionObserver=class{}; w.eval(content);
  const api=w.LakomicsTranslateContent, element=w.document.querySelector('div');
  element.lang='ja'; assert.equal(api.needsTranslation(element,'最高'),true);
  element.lang='zh'; assert.equal(api.needsTranslation(element,'谢谢'),true);
  element.lang='en'; assert.equal(api.needsTranslation(element,'OK'),false); assert.equal(api.needsTranslation(element,'AI'),false);
  element.lang='und'; assert.equal(api.needsTranslation(element,'好'),true); assert.equal(api.needsTranslation(element,'한'),false);
  assert.equal(api.needsTranslation(element,'a'),false); assert.equal(api.needsTranslation(element,'한국어'),false); w.close();
});

test('a transient content failure is retried on viewport re-entry but not on unrelated DOM changes',async()=>{
  let requests=0, succeed=false;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Retry this post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests+=1;
    if(!succeed) return {ok:false,code:'network_error'};
    return {ok:true,text:'재시도 성공',items:(message.items||[]).map(item=>({id:item.id,ok:true,text:'재시도 성공'}))};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w); let observer;
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w, value => { observer=value; });
  w.eval(content); await clock.advance(600);
  assert.equal(requests,1); assert.ok(w.document.querySelector('.lakomics-translation').dataset.error==='true');
  // Unrelated DOM churn alone must not re-offer the unchanged failing post.
  for(let round=0;round<4;round+=1){
    w.document.body.append(w.document.createElement('div'));
    await clock.advance(600);
  }
  assert.equal(requests,1,'an unrelated DOM change must not retry an unchanged failed post');
  succeed=true;
  observer.cb([{isIntersecting:false,target:element}]);
  observer.cb([{isIntersecting:true,target:element}]);
  await clock.advance(600);
  assert.equal(requests,2); assert.equal(w.document.querySelector('.lakomics-translation').textContent,'재시도 성공'); w.close();
});

test('repeated unrelated DOM changes cause zero retries of an unchanged failed post',async()=>{
  let requests=0;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Broken post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests+=1;
    return {ok:false,code:'invalid_translation'};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.eval(content); await clock.advance(600);
  assert.equal(requests,1); assert.equal(w.document.querySelector('.lakomics-translation').dataset.error,'true');
  for(let round=0;round<5;round+=1){
    w.document.body.append(w.document.createElement('div'));
    w.document.body.append(w.document.createElement('span'));
    await clock.advance(600);
  }
  assert.equal(requests,1,'unrelated DOM changes must not re-run an unchanged failed post');
  assert.equal(w.document.querySelector('.lakomics-translation').dataset.error,'true');
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 실패 · 다시 보이면 재시도'); w.close();
});

test('a post edited after a failure is translated again with a fresh attempt',async()=>{
  let requests=0, succeed=false;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Broken post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests+=1;
    if(!succeed) return {ok:false,code:'invalid_translation'};
    return {ok:true,text:'고친 번역',items:(message.items||[]).map(item=>({id:item.id,ok:true,text:'고친 번역'}))};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.eval(content); await clock.advance(600);
  assert.equal(requests,1); assert.equal(w.document.querySelector('.lakomics-translation').dataset.error,'true');
  w.document.body.append(w.document.createElement('div')); await clock.advance(600);
  assert.equal(requests,1,'unchanged content must stay parked');
  succeed=true; element.textContent='Fixed post text'; await clock.advance(600);
  assert.equal(requests,2);
  assert.equal(w.document.querySelector('.lakomics-translation').dataset.error,'false');
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'고친 번역'); w.close();
});

test('re-enabling automatic translation resets failure state and translates once',async()=>{
  let enabled=true, succeed=false, requests=0;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Broken post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled,hasApiKey:true};
    if(message.type==='translation:update'){ enabled=message.enabled; return {ok:true,enabled,hasApiKey:true}; }
    requests+=1;
    if(!succeed) return {ok:false,code:'invalid_translation'};
    return {ok:true,text:'복구 번역',items:(message.items||[]).map(item=>({id:item.id,ok:true,text:'복구 번역'}))};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);

  w.eval(content); await clock.advance(600);
  assert.equal(requests,1); assert.ok(w.document.querySelector('.lakomics-translation').dataset.error==='true');
  succeed=true;
  const toggle=w.document.getElementById('lakomics-translation-controls').shadowRoot.getElementById('auto');
  toggle.checked=false;
  w.chrome.runtime.sendMessage({type:'translation:update',enabled:false},()=>{}); await clock.advance(600);
  assert.equal(w.document.querySelector('.lakomics-translation'),null);
  assert.equal(enabled,false);
  toggle.checked=true;
  w.chrome.runtime.sendMessage({type:'translation:update',enabled:true},()=>{}); await clock.advance(600);
  assert.equal(requests,2,'re-enabling translates once, not as a retry loop');
  assert.equal(w.document.querySelector('.lakomics-translation').dataset.error,'false');
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'복구 번역'); w.close();
});

test('initial intersection delivery and DOM changes during a request cannot retry its failure',async()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">Pending post</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, clock=fakeTimers(w), element=w.document.querySelector('div'); let requests=0, finish, observer;
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w, value => { observer=value; });
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else { requests++; finish=callback; }
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(40);
  observer.cb([{isIntersecting:true,target:element}]);
  w.document.body.append(w.document.createElement('aside')); await clock.advance(400);
  finish({ok:false,code:'network_error'}); await clock.advance(400);
  observer.cb([{isIntersecting:true,target:element}]); await clock.advance(400);
  assert.equal(requests,1); w.close();
});

test('a non-transient failure retries once on viewport re-entry, then stays parked',async()=>{
  let requests=0, observer;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Invalid post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests++; return {ok:false,code:'invalid_translation'};
  });
  const clock=fakeTimers(w), element=w.document.querySelector('div');
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w, value => { observer=value; });
  w.eval(content); await clock.advance(400);
  for(let i=0;i<4;i++) {
    observer.cb([{isIntersecting:false,target:element}]);
    observer.cb([{isIntersecting:true,target:element}]);
    await clock.advance(400);
  }
  assert.equal(requests,2);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 실패 · 자동 번역을 껐다 켜면 재시도'); w.close();
});

test('content rate-limit cooldown survives DOM churn and re-entry and eventually stops',async()=>{
  let requests=0, observer;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Rate limited post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests++; return {ok:false,code:'http_429',retryAfterMs:2000};
  });
  const clock=fakeTimers(w), element=w.document.querySelector('div');
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w, value => { observer=value; });
  w.eval(content); await clock.advance(40);
  w.document.body.append(w.document.createElement('aside')); await clock.advance(400);
  observer.cb([{isIntersecting:false,target:element}]);
  observer.cb([{isIntersecting:true,target:element}]); await clock.advance(400);
  assert.equal(requests,1,'DOM and viewport events must not bypass Retry-After');
  await clock.advance(6000);
  assert.equal(requests,3,'stop after three failed content requests, including the initial one');
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 요청 한도 · 자동 재시도 중단');
  w.document.body.append(w.document.createElement('aside'));
  observer.cb([{isIntersecting:false,target:element}]);
  observer.cb([{isIntersecting:true,target:element}]); await clock.advance(10000);
  assert.equal(requests,3); w.close();
});

test('a cache clear removes parked failures and requests the visible post again',async()=>{
  let requests=0, changed;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Invalid post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests++; return {ok:false,code:'invalid_translation'};
  });
  const clock=fakeTimers(w), element=w.document.querySelector('div');
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.chrome.storage.onChanged.addListener=fn=>{changed=fn;};
  w.eval(content); await clock.advance(400);
  changed({'lakomics:translation-cache-cleared':{newValue:1}},'local'); await clock.advance(400);
  assert.equal(requests,2); w.close();
});

test('editing a post during an in-flight request translates its new text',async()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">Old post text</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, clock=fakeTimers(w), element=w.document.querySelector('div'); let requests=0, finish;
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(++requests===1) finish=callback;
    else callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'새 번역'}))});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(40);
  element.textContent='New post text'; await clock.advance(400);
  finish({ok:true,text:'옛 번역'}); await clock.advance(400);
  assert.equal(requests,2); assert.equal(w.document.querySelector('.lakomics-translation').textContent,'새 번역'); w.close();
});

test('translator uses a compact floating icon popover and themed translation card',async()=>{
  const dom=new JSDOM('<body style="background:rgb(0,0,0)"><div data-testid="tweetText" lang="en">Hello <a href="https://x.com/hashtag/test">#test</a></div></body>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, element=w.document.querySelector('[data-testid="tweetText"]'), clock=fakeTimers(dom.window);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70}); w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true,model:'google/gemma-4-26b-a4b-it',modelLabel:'Gemma 4 26B A4B'});
    else if(message.type==='translation:request') callback({ok:true,text:'안녕 [[LINK_0]]'});
    else if(message.type==='translation:request-batch') callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'안녕 [[LINK_0]]'}))});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(450);
  const host=w.document.getElementById('lakomics-translation-controls'), shadow=host.shadowRoot;
  assert.ok(shadow.getElementById('translator-button')); assert.equal(shadow.getElementById('translator-popover').hidden,true);
  assert.equal(shadow.querySelector('.model').textContent,'Gemma 4 26B A4B');
  shadow.getElementById('translator-button').click(); assert.equal(shadow.getElementById('translator-popover').hidden,false);
  const card=w.document.querySelector('.lakomics-translation'); assert.equal(card.dataset.theme,'lights-out');
  assert.equal(card.querySelector('a').textContent,'#test'); assert.match(w.document.head.textContent,/29,\s*155,\s*240/); w.close();
});

test('X cache clear reports a failure inside the translation panel and lets the user retry', async t => {
  const dom = new JSDOM('<body></body>', {url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w = dom.window, clock = fakeTimers(w);
  t.after(() => w.close());
  w.IntersectionObserver = translationObserver(w);
  let attempts = 0;
  w.chrome = {runtime:{sendMessage(message,callback) {
    if (message.type === 'translation:clear') callback({ok: ++attempts > 1});
    else callback({ok:true,enabled:false,hasApiKey:true});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(50);
  const root = w.document.getElementById('lakomics-translation-controls').shadowRoot;
  root.getElementById('translator-button').click();
  const clear = root.getElementById('clear'), panel = root.getElementById('translator-popover');
  await clear.onclick({isTrusted:true});
  assert.match(panel.textContent, /캐시를 비우지 못/);
  assert.match(clear.textContent, /재시도/);
  await clear.onclick({isTrusted:true});
  assert.match(panel.textContent, /캐시를 비웠/);
  assert.equal(attempts, 2);
});

test('rate limit honors Retry-After and retries without invalidating the key',async()=>{
  let attempts=0;
  const f=fixture(legacy,async()=>++attempts===1
    ? {ok:false,status:429,headers:{get(name){return name.toLowerCase()==='retry-after'?'0':null;}}}
    : {ok:true,json:async()=>({choices:[{message:{content:'한도 복구'}}]})});
  const result=await f.handle({type:'translation:request',text:'Rate limited'});
  assert.equal(result.ok,true); assert.equal(result.text,'한도 복구'); assert.equal(attempts,2);
  const settings=await f.handle({type:'translation:settings'}); assert.equal(settings.hasApiKey,true);
});

test('invalid item in the non-fast-lane batch falls back alone without discarding valid translations',async()=>{
  const html='<div data-testid="tweetText" lang="en">Fast post</div><div data-testid="tweetText" lang="en">First post</div><div data-testid="tweetText" lang="en">Second post</div>';
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window); let batchCalls=0,singleCalls=0;
  const positions=[[350,390],[10,50],[60,100]];
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:40,top:positions[i][0],bottom:positions[i][1]});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){singleCalls+=1; callback({ok:true,text:message.text==='Fast post'?'빠른 번역':'두 번째 번역'});}
    else if(message.type==='translation:request-batch'){batchCalls+=1; const first=message.items.find(item=>item.text==='First post'), second=message.items.find(item=>item.text==='Second post'); callback({ok:true,items:[{id:first.id,ok:true,text:'첫 번째 번역'},{id:second.id,ok:false,code:'invalid_translation'}]});}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(150);
  assert.equal(batchCalls,1); assert.equal(singleCalls,2); assert.deepEqual([...w.document.querySelectorAll('.lakomics-translation')].map(n=>n.textContent),['빠른 번역','첫 번째 번역','두 번째 번역']); w.close();
});

test('one X tab keeps the fast lane and first batch in flight together',async()=>{
  const html=Array.from({length:8},(_,i)=>`<div data-testid="tweetText" lang="en">Concurrent post ${i}</div>`).join('');
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window);
  let active=0,maxActive=0,batchCalls=0,singleCalls=0;
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:35,top:5+i*40,bottom:40+i*40});
  w.IntersectionObserver=translationObserver(w);
  const finish=(callback,result)=>{active+=1; maxActive=Math.max(maxActive,active); w.setTimeout(()=>{active-=1; callback(result);},120);};
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){singleCalls+=1; finish(callback,{ok:true,text:'빠른 번역'});}
    else if(message.type==='translation:request-batch'){batchCalls+=1; finish(callback,{ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:`번역 ${item.id}`}))});}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(380);
  assert.equal(singleCalls,1); assert.equal(batchCalls,2); assert.equal(maxActive,2); assert.equal(w.document.querySelectorAll('.lakomics-translation').length,8); w.close();
});

test('runtime mounts as soon as body exists without waiting for DOMContentLoaded',()=>{
  const dom=new JSDOM('<body></body>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window;
  Object.defineProperty(w.document,'readyState',{configurable:true,value:'loading'});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){if(message.type==='translation:settings') callback({ok:true,enabled:false,hasApiKey:true});}},storage:{onChanged:{addListener(){}}}};
  w.eval(content);
  assert.ok(w.document.getElementById('lakomics-translation-controls')); w.close();
});

test('initial visible tweet scan starts a translation without the 120 ms debounce',async()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">Immediate translation text</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window; let requests=0;
  const element=w.document.querySelector('[data-testid="tweetText"]'), clock=fakeTimers(dom.window); element.getBoundingClientRect=()=>({width:300,height:50,top:10,bottom:60});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type.startsWith('translation:request')){requests+=1; callback(message.type.endsWith('batch')?{ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'즉시 번역'}))}:{ok:true,text:'즉시 번역'});}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(40);
  assert.equal(requests,1); w.close();
});
test('first visible tweet uses a single fast lane while the next batch starts concurrently',async()=>{
  const html=Array.from({length:5},(_,i)=>`<div data-testid="tweetText" lang="en">Fast lane post ${i}</div>`).join('');
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window);
  let singleCalls=0,batchCalls=0,releaseBatches=[];
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:40,top:280+i*45,bottom:320+i*45});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){singleCalls+=1; callback({ok:true,text:'가장 먼저 번역'});}
    else if(message.type==='translation:request-batch'){batchCalls+=1; releaseBatches.push(()=>callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:`배치 ${item.id}`}))}));}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(40);
  assert.equal(singleCalls,1); assert.equal(batchCalls,1); assert.equal(w.document.querySelectorAll('.lakomics-translation').length,1);
  releaseBatches.forEach(finish=>finish()); await clock.advance(30); assert.equal(w.document.querySelectorAll('.lakomics-translation').length,5); w.close();
});
test('a no-translation result shows no card and is not requested again',async()=>{
  let requests=0;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Blue Archive</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests+=1; return {ok:true,text:null,untranslated:true};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.eval(content); await clock.advance(400);
  for(let round=0;round<3;round+=1){ w.document.body.append(w.document.createElement('div')); await clock.advance(400); }
  assert.equal(requests,1); assert.equal(w.document.querySelector('.lakomics-translation'),null);
  assert.equal(w.document.querySelector('#lakomics-translation-controls').shadowRoot.querySelector('#status').textContent,''); w.close();
});

test('a link the translation dropped is re-attached at the end and stays clickable',()=>{
  const dom=new JSDOM('<div data-testid="tweetText">Hi <a href="https://x.com/hashtag/tag">#tag</a> and <a href="https://example.com/">site</a></div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window; w.__LAKOMICS_TEST__=true; w.IntersectionObserver=class{}; w.eval(content);
  const api=w.LakomicsTranslateContent, element=w.document.querySelector('div'), snapshot=api.source(element);
  api.render(element,snapshot,'[[LINK_1]] 안녕');
  const card=w.document.querySelector('.lakomics-translation');
  assert.equal(card.textContent,'site 안녕 #tag');
  assert.deepEqual([...card.querySelectorAll('a')].map(a=>a.href),['https://example.com/','https://x.com/hashtag/tag']); w.close();
});

test('a slow batch does not hold the other slot: the next group starts as soon as a slot frees',async()=>{
  const html=Array.from({length:13},(_,i)=>`<div data-testid="tweetText" lang="en">Slot post ${i}</div>`).join('');
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window);
  let singles=0; const batches=[];
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:35,top:5+i*40,bottom:40+i*40});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){singles+=1; w.setTimeout(()=>callback({ok:true,text:'빠른 번역'}),50);}
    else if(message.type==='translation:request-batch'){batches.push(()=>callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:`번역 ${item.id}`}))}));}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(100);
  // The fast lane finished while the first batch is still out: the freed slot already
  // carries the next batch instead of waiting for the slow one.
  assert.equal(singles,1); assert.equal(batches.length,2);
  batches.forEach(release=>release()); await clock.advance(50);
  assert.equal(w.document.querySelectorAll('.lakomics-translation').length,9);
  batches.slice(2).forEach(release=>release()); await clock.advance(50);
  assert.equal(w.document.querySelectorAll('.lakomics-translation').length,13); w.close();
});

test('posts scrolled into view send the one nearest the centre alone first',async()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">First screen post</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, clock=fakeTimers(dom.window), sent=[]; let observer;
  const first=w.document.querySelector('div'); first.getBoundingClientRect=()=>({width:300,height:40,top:350,bottom:390});
  w.IntersectionObserver=translationObserver(w, value => { observer=value; });
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){sent.push(['single',message.text]); callback({ok:true,text:'단독 번역'});}
    else if(message.type==='translation:request-batch'){sent.push(['batch',message.items.map(item=>item.text)]); callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'묶음 번역'}))});}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(200);
  first.getBoundingClientRect=()=>({width:300,height:40,top:-200,bottom:-160});
  const added=['Edge post','Centre post','Lower post'].map((text,i)=>{const el=w.document.createElement('div'); el.dataset.testid='tweetText'; el.lang='en'; el.textContent=text; const top=[20,360,700][i]; el.getBoundingClientRect=()=>({width:300,height:40,top,bottom:top+40}); w.document.body.append(el); return el;});
  w.dispatchEvent(new w.Event('scroll'));
  await clock.advance(400);
  assert.deepEqual(sent.slice(1)[0],['single','Centre post']);
  assert.equal(sent.slice(1).length,2); w.close();
});

test('a slow request shows a quiet pending line that the result replaces, fast answers never flash it',async()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">Slow post text</div><div data-testid="tweetText" lang="en">Fast post text</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, clock=fakeTimers(dom.window), [slow,fast]=w.document.querySelectorAll('[data-testid="tweetText"]'); let release;
  slow.getBoundingClientRect=()=>({width:300,height:20,top:370,bottom:390}); fast.getBoundingClientRect=()=>({width:300,height:20,top:10,bottom:30});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request') release=()=>callback({ok:true,text:'느린 번역'});
    else callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'빠른 번역'}))});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(100);
  assert.equal(fast.nextElementSibling.textContent,'빠른 번역');
  assert.equal(slow.nextElementSibling?.className==='lakomics-translation',false);
  await clock.advance(299);
  assert.equal(slow.nextElementSibling?.className==='lakomics-translation',false);
  await clock.advance(1);
  assert.equal(slow.nextElementSibling.dataset.state,'pending'); assert.equal(slow.nextElementSibling.textContent,'번역 중…');
  release(); await clock.advance(10);
  assert.equal(slow.nextElementSibling.textContent,'느린 번역'); assert.equal(slow.nextElementSibling.dataset.state,undefined);
  assert.equal(w.document.querySelectorAll('.lakomics-translation').length,2); w.close();
});

test('a long original folds to two lines behind a toggle that never opens the post; short originals stay open',async()=>{
  const dom=new JSDOM('<article><div data-testid="tweetText" lang="en">Long post text</div></article><article><div data-testid="tweetText" lang="en">Short post text</div></article>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, clock=fakeTimers(dom.window), [long,short]=w.document.querySelectorAll('[data-testid="tweetText"]'); let opened=0;
  long.getBoundingClientRect=()=>({width:300,height:80,top:10,bottom:90}); short.getBoundingClientRect=()=>({width:300,height:20,top:100,bottom:120});
  w.document.addEventListener('click',()=>{opened+=1;});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request') callback({ok:true,text:'번역'});
    else callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'번역'}))});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(200);
  assert.equal(long.dataset.lakomicsCollapsed,'true'); assert.equal(short.dataset.lakomicsCollapsed,undefined);
  const toggle=w.document.querySelector('.lakomics-translation-toggle');
  assert.equal(toggle.textContent,'원문 펼치기'); assert.equal(toggle.getAttribute('aria-expanded'),'false');
  toggle.click();
  assert.equal(long.dataset.lakomicsCollapsed,'false'); assert.equal(toggle.textContent,'원문 접기'); assert.equal(opened,0);
  await clock.advance(400);
  assert.equal(w.document.querySelectorAll('.lakomics-translation-toggle').length,1,'the toggle must not trigger a rescan loop'); w.close();
});

test('the floating translation button has an accessible name and no hover tooltip',()=>{
  const dom=new JSDOM('<body></body>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window;
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){if(message.type==='translation:settings') callback({ok:true,enabled:false,hasApiKey:true});}},storage:{onChanged:{addListener(){}}}};
  w.eval(content);
  const button=w.document.getElementById('lakomics-translation-controls').shadowRoot.getElementById('translator-button');
  assert.equal(button.getAttribute('aria-label'),'AI 번역'); assert.equal(button.hasAttribute('title'),false); w.close();
});

test('requests turn reasoning off (minimal where mandatory) and ask OpenRouter for the lowest-latency provider',async()=>{
  const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'번역'}}]})}));
  await f.handle({type:'translation:request',text:'Hello'});
  let body=JSON.parse(f.calls[0].init.body);
  assert.equal(body.model,'google/gemini-3.1-flash-lite'); assert.deepEqual(body.reasoning,{enabled:false}); assert.equal(body.provider.sort,'latency');
  await f.handle({type:'translation:update',model:'google/gemini-3.5-flash-lite'});
  await f.handle({type:'translation:request-batch',items:[{id:'a',text:'One'},{id:'b',text:'Two'}]});
  body=JSON.parse(f.calls.at(-1).init.body);
  assert.deepEqual(body.reasoning,{effort:'minimal'}); assert.equal(body.provider.sort,'latency'); assert.equal(body.provider.require_parameters,true);
});

test('the Gemma sub model answers when the main model times out, errors or answers badly, and can be turned off',async()=>{
  const models=[];
  let mode='error';
  const f=fixture(legacy,async(url,init)=>{
    const body=JSON.parse(init.body); models.push(body.model);
    if(body.model==='google/gemma-4-26b-a4b-it') return {ok:true,json:async()=>({choices:[{message:{content:'보조 번역'}}]})};
    if(mode==='error') return {ok:false,status:503,headers:{get(){return null;}}};
    return {ok:true,json:async()=>({choices:[{message:{content:'ブルアカ'}}]})};
  });
  const settings=await f.handle({type:'translation:settings'});
  assert.equal(settings.fallbackModel,'google/gemma-4-26b-a4b-it');
  assert.equal((await f.handle({type:'translation:request',text:'Server error post'})).text,'보조 번역');
  assert.deepEqual(models,['google/gemini-3.1-flash-lite','google/gemma-4-26b-a4b-it']);
  mode='invalid'; models.length=0;
  assert.equal((await f.handle({type:'translation:request',text:'Invalid answer post'})).text,'보조 번역');
  assert.deepEqual(models,['google/gemini-3.1-flash-lite','google/gemma-4-26b-a4b-it']);
  models.length=0;
  assert.equal((await f.handle({type:'translation:request',text:'Batch leftover',fallback:true})).text,'보조 번역');
  assert.deepEqual(models,['google/gemma-4-26b-a4b-it']);
  const off=await f.handle({type:'translation:update',fallbackModel:''});
  assert.equal(off.fallbackModel,''); mode='error'; models.length=0;
  assert.equal((await f.handle({type:'translation:request',text:'No sub model post'})).code,'http_503');
  assert.deepEqual(models,['google/gemini-3.1-flash-lite','google/gemini-3.1-flash-lite']);
  assert.equal((await f.handle({type:'translation:update',fallbackModel:'google/gemini-3.1-flash-lite'})).fallbackModel,'','the sub model cannot equal the main model');
});

test('auth failures never fall back to the sub model',async()=>{
  const models=[];
  const f=fixture(legacy,async(url,init)=>{models.push(JSON.parse(init.body).model); return {ok:false,status:401,headers:{get(){return null;}}};});
  assert.equal((await f.handle({type:'translation:request',text:'Auth post'})).code,'http_401');
  assert.deepEqual(models,['google/gemini-3.1-flash-lite']);
});

test('posts just below the viewport are translated ahead, after the ones on screen',async()=>{
  const html=['On screen post','Ahead post','Far below post'].map(text=>`<div data-testid="tweetText" lang="en">${text}</div>`).join('');
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window), sent=[];
  const tops=[300, w.innerHeight+400, w.innerHeight*4];
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:40,top:tops[i],bottom:tops[i]+40});
  let options; w.IntersectionObserver=translationObserver(w, value => { options=value.options; });
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(message.type==='translation:request'){sent.push(message.text); callback({ok:true,text:'번역'});}
    else {sent.push(...message.items.map(item=>item.text)); callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'번역'}))});}
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(200);
  assert.deepEqual(sent,['On screen post','Ahead post']);
  assert.equal(options.rootMargin,`${w.innerHeight*.25}px 0px ${w.innerHeight*1.5}px 0px`); w.close();
});

function showMoreWindow(url, html) {
  const dom=new JSDOM(html,{url,runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(w), sent=[];
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:30,top:10+i*40,bottom:40+i*40});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') return callback({ok:true,enabled:true,hasApiKey:true});
    if(message.type==='translation:request'){sent.push(message.text); return callback({ok:true,text:'번역'});}
    sent.push(...message.items.map(item=>item.text)); callback({ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:'번역'}))});
  }},storage:{onChanged:{addListener(){}}}};
  return {w,clock,sent};
}
const mainTweet=(more,quote='')=>`<article data-testid="tweet" tabindex="-1"><div data-testid="tweetText" lang="en" id="main">Beginning of a long post</div>${more}${quote}<a href="/author/status/100"><time>now</time></a></article>`;
const reply=`<article data-testid="tweet" tabindex="0"><div data-testid="tweetText" lang="en" id="reply">A truncated reply</div><button data-testid="tweet-text-show-more-link" id="reply-more">Show more</button><a href="/other/status/200"><time>now</time></a></article>`;
const quoteCard=`<div role="link" tabindex="0"><div data-testid="tweetText" lang="en" id="quote">A truncated quote</div><button data-testid="tweet-text-show-more-link" id="quote-more">Show more</button></div>`;

test('the main tweet on its own page is expanded in place before its full text is translated; replies and quotes are untouched',async()=>{
  const {w,clock,sent}=showMoreWindow('https://x.com/author/status/100',mainTweet('<button data-testid="tweet-text-show-more-link" id="more">Show more</button>',quoteCard)+reply);
  const clicks=[];
  for(const id of ['more','reply-more','quote-more']) w.document.getElementById(id).addEventListener('click',()=>{clicks.push(id);});
  // X swaps in the full text a moment later and drops the control.
  w.document.getElementById('more').addEventListener('click',()=>w.setTimeout(()=>{
    w.document.getElementById('main').textContent='Beginning of a long post and the rest of it'; w.document.getElementById('more').remove();
  },300));
  w.eval(content); await clock.advance(1000);
  assert.deepEqual(clicks,['more']);
  assert.equal(sent.includes('Beginning of a long post'),false,'the truncated text must not be sent');
  assert.equal(sent.filter(text=>text==='Beginning of a long post and the rest of it').length,1);
  assert.ok(sent.includes('A truncated reply')); assert.ok(sent.includes('A truncated quote'));
  assert.equal(w.document.getElementById('main').nextElementSibling.textContent,'번역'); w.close();
});

test('the main tweet falls back to its visible text when Show more does not expand it',async()=>{
  const {w,clock,sent}=showMoreWindow('https://x.com/author/status/100',mainTweet('<button data-testid="tweet-text-show-more-link" id="more">Show more</button>'));
  let clicks=0; w.document.getElementById('more').addEventListener('click',()=>{clicks+=1;});
  w.eval(content); await clock.advance(1000);
  assert.equal(clicks,1); assert.deepEqual(sent,[]);
  await clock.advance(1000);
  assert.deepEqual(sent,['Beginning of a long post']); assert.equal(clicks,1);
  await clock.advance(2000); assert.equal(clicks,1,'expansion is attempted once'); w.close();
});

test('Show more is never pressed when it would navigate: links, timeline posts and non-main tweets',async()=>{
  const cases=[
    ['https://x.com/author/status/100',mainTweet('<a href="/author/status/100" data-testid="tweet-text-show-more-link" id="more">Show more</a>')],
    ['https://x.com/home',mainTweet('<button data-testid="tweet-text-show-more-link" id="more">Show more</button>').replace('tabindex="-1"','tabindex="0"')],
    ['https://x.com/author/status/999',mainTweet('<button data-testid="tweet-text-show-more-link" id="more">Show more</button>').replace('tabindex="-1"','tabindex="0"')],
  ];
  for(const [url,html] of cases){
    const {w,clock,sent}=showMoreWindow(url,html);
    let clicks=0; w.document.getElementById('more').addEventListener('click',event=>{clicks+=1; event.preventDefault();});
    w.eval(content); await clock.advance(200);
    assert.equal(clicks,0,url); assert.deepEqual(sent,['Beginning of a long post'],url); w.close();
  }
});

test('the main tweet is recognized by its own timestamp link when X drops the focus marker',async()=>{
  const {w,clock,sent}=showMoreWindow('https://x.com/author/status/100',mainTweet('<button data-testid="tweet-text-show-more-link" id="more">Show more</button>').replace('tabindex="-1"','tabindex="0"'));
  let clicks=0; w.document.getElementById('more').addEventListener('click',()=>{clicks+=1;});
  w.eval(content); await clock.advance(200);
  assert.equal(clicks,1); assert.deepEqual(sent,[]); w.close();
});

const claudeAnswer = (text, stop='end_turn') => ({ok:true,json:async()=>({content:[{type:'thinking',thinking:''},{type:'text',text}],stop_reason:stop})});
const claudeSettings = (extra={}) => ({'lakomics:translation:v1':{enabled:true,apiKey:'or-key',anthropicApiKey:'ant-key',model:'anthropic:claude-haiku-5-5',fallbackModel:'',...extra}});

test('Claude models call the Anthropic Messages API directly with their own key',async()=>{
  const f=fixture(claudeSettings(),async()=>claudeAnswer('안녕하세요 [[LINK_0]]'));
  const settings=await f.handle({type:'translation:settings'});
  assert.equal(settings.provider,'anthropic'); assert.equal(settings.hasApiKey,true);
  assert.equal(settings.hasOpenRouterKey,true); assert.equal(settings.hasAnthropicKey,true);
  assert.equal(JSON.stringify(settings).includes('ant-key'),false);
  const result=await f.handle({type:'translation:request',text:'Hello [[LINK_0]]'});
  assert.equal(result.ok,true); assert.equal(result.text,'안녕하세요 [[LINK_0]]');
  const call=f.calls[0];
  assert.equal(call.url,'https://api.anthropic.com/v1/messages');
  assert.equal(call.init.headers['x-api-key'],'ant-key'); assert.equal(call.init.headers['anthropic-version'],'2023-06-01');
  assert.equal(call.init.headers.authorization,undefined);
  const body=JSON.parse(call.init.body);
  assert.equal(body.model,'claude-haiku-5-5'); assert.match(body.system,/natural Korean/);
  assert.equal(body.messages.length,1); assert.equal(body.messages[0].role,'user');
  assert.deepEqual(JSON.parse(body.messages[0].content),{text:'Hello [[LINK_0]]'});
  assert.deepEqual(body.thinking,{type:'disabled'});
  for (const field of ['temperature','reasoning','provider','response_format']) assert.equal(field in body,false);
});

test('Claude batches use structured output and Sonnet runs at low effort',async()=>{
  const f=fixture(claudeSettings({model:'anthropic:claude-sonnet-5-5'}),async()=>claudeAnswer(JSON.stringify({translations:[{id:'a',text:'안녕'},{id:'b',text:'좋은 아침'}]})));
  const result=await f.handle({type:'translation:request-batch',items:[{id:'a',text:'Hello'},{id:'b',text:'Good morning'}]});
  assert.equal(result.ok,true); assert.deepEqual(result.items.map(item=>item.text),['안녕','좋은 아침']);
  const body=JSON.parse(f.calls[0].init.body);
  assert.equal(body.model,'claude-sonnet-5-5'); assert.deepEqual(body.thinking,{type:'between_tools'});
  assert.equal(body.output_config.effort,'low'); assert.equal(body.output_config.format.type,'json_schema');
  assert.deepEqual(body.output_config.format.schema.required,['translations']);
});

test('a missing Anthropic key stops Claude without calling it, and a Claude cut-off is not cached',async()=>{
  const missing=fixture(claudeSettings({anthropicApiKey:''}));
  assert.equal((await missing.handle({type:'translation:settings'})).hasApiKey,false);
  assert.equal((await missing.handle({type:'translation:request',text:'Hello'})).code,'api_key_missing');
  assert.equal(missing.calls.length,0);
  const cut=fixture(claudeSettings(),async()=>claudeAnswer('안녕하','max_tokens'));
  const cutResult=await cut.handle({type:'translation:request',text:'Hello'});
  assert.equal(cutResult.ok,false); assert.equal(cutResult.code,'invalid_translation');
});

test('a Claude main model can fall back to an OpenRouter sub model with its key',async()=>{
  const f=fixture(claudeSettings({fallbackModel:'google/gemini-3.1-flash-lite'}),async url=>url.includes('anthropic')
    ? {ok:false,status:529,headers:{get:()=>null}}
    : {ok:true,json:async()=>({choices:[{message:{content:'번역됨'}}]})});
  const result=await f.handle({type:'translation:request',text:'Hello'});
  assert.equal(result.ok,true); assert.equal(result.text,'번역됨');
  assert.deepEqual(f.calls.map(call=>call.url),['https://api.anthropic.com/v1/messages','https://openrouter.ai/api/v1/chat/completions']);
  assert.equal(f.calls[1].init.headers.authorization,'Bearer or-key');
});

test('saving an Anthropic key keeps the OpenRouter key',async()=>{
  const f=fixture(legacy);
  await f.handle({type:'translation:update',anthropicApiKey:'  new-ant  '});
  const stored=f.memory['lakomics:translation:v1'];
  assert.equal(stored.anthropicApiKey,'new-ant'); assert.equal(stored.apiKey,'fixture-key');
});

test('a sub model without its key never hides the main model failure',async()=>{
  const f=fixture(claudeSettings({anthropicApiKey:'',model:'google/gemini-3.1-flash-lite',fallbackModel:'anthropic:claude-haiku-5-5'}),
    async()=>({ok:false,status:503,headers:{get:()=>null}}));
  const result=await f.handle({type:'translation:request',text:'Hello'});
  assert.equal(result.ok,false); assert.equal(result.code,'http_503');
  assert.equal(f.calls.every(call=>call.url.includes('openrouter')),true);
});

test('Claude models allow six requests in flight; OpenRouter allows four',async()=>{
  for (const [settings,expected] of [[claudeSettings(),6],[legacy,4]]) {
    let active=0,maxActive=0; const releases=[];
    const f=fixture(settings,async()=>{
      active+=1; maxActive=Math.max(maxActive,active);
      return new Promise(resolve=>releases.push(()=>{active-=1; resolve(claudeAnswer('번역됨'));}));
    });
    assert.equal((await f.handle({type:'translation:settings'})).concurrency,expected);
    const jobs=Array.from({length:6},(_,i)=>f.handle({type:'translation:request',text:`Post ${i}`}));
    await new Promise(resolve=>setTimeout(resolve,20)); assert.equal(maxActive,expected);
    while(releases.length) { releases.shift()(); await new Promise(resolve=>setTimeout(resolve,5)); }
    await Promise.all(jobs);
  }
});

test('the prompt revision discards old caches and later wakes read only requested shards',async()=>{
  const old=Array.from({length:40},(_,i)=>[`old ${i}`,`오래됨 ${i}`]);
  const f=fixture({...legacy,'lakomics:translation-cache:v2':old,'lakomics:translation-cache:v3:0':old},async()=>({ok:true,json:async()=>({choices:[{message:{content:'새 번역'}}]})}));
  assert.equal((await f.handle({type:'translation:request',text:'old 7'})).text,'새 번역');
  assert.equal(f.calls.length,1);
  assert.equal(f.memory['lakomics:translation-cache:v2'],undefined);
  assert.equal(f.memory['lakomics:translation:storage-v4'],true);
  assert.equal(f.memory['lakomics:translation-cache:v3:0'],undefined);
  await new Promise(resolve=>setTimeout(resolve,1700));
  assert.deepEqual(cachedTexts(f.cache),['old 7']);
  // A restarted worker reads settings and single shards, never the whole storage area.
  const again=fixture(structuredClone(f.memory),undefined,f.cacheStore);
  assert.equal((await again.handle({type:'translation:request',text:'old 7'})).text,'새 번역');
  assert.equal(again.calls.length,0);
  assert.equal(again.gets.some(keys=>keys===null||keys===undefined),false);
  assert.equal(again.sets.length,0,'unchanged settings are not rewritten');
  assert.equal(again.cacheStore.reads.length,2,'each worker reads only the requested shard');
});

test('the cache keeps recently used translations and writes only the touched shard after a burst',async()=>{
  const f=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'새 번역'}}]})}));
  assert.equal((await f.handle({type:'translation:request',text:'new a'})).text,'새 번역');
  assert.equal((await f.handle({type:'translation:request',text:'new a'})).text,'새 번역');
  assert.equal(f.calls.length,1);
  const before=f.sets.length;
  assert.deepEqual(cachedTexts(f.cache),[],'not written yet');
  await new Promise(resolve=>setTimeout(resolve,1700));
  assert.deepEqual(f.sets.slice(before),[], 'cache writes never broadcast through storage.local');
  assert.equal(f.cacheStore.writes.filter(batch=>batch.length).length,1);
  assert.deepEqual(cachedTexts(f.cache),['new a']);
});

test('a full shard evicts its least recently used entry',async()=>{
  // Fill one shard past its limit with texts that hash to the same shard.
  const probe=fixture(legacy,async()=>({ok:true,json:async()=>({choices:[{message:{content:'번역'}}]})}));
  await probe.handle({type:'translation:request',text:'seed'}); await new Promise(resolve=>setTimeout(resolve,1700));
  const target=shardKeys(probe.cache)[0];
  const same=[]; for(let i=0;same.length<96;i++){
    const text=`post ${i}`;
    const key='0\n'+text;
    let hash=2166136261; for(let j=0;j<key.length;j++) hash=Math.imul(hash^key.charCodeAt(j),16777619);
    if(SHARD+((hash>>>0)%16)===target) same.push(text);
  }
  const stored=same.slice(0,94).map(text=>['0\n'+text,`옛 ${text}`]);
  const f=fixture({...legacy,'lakomics:translation:storage-v4':true,[target]:stored},async()=>({ok:true,json:async()=>({choices:[{message:{content:'새 번역'}}]})}));
  assert.equal((await f.handle({type:'translation:request',text:same[0]})).text,`옛 ${same[0]}`);
  assert.equal((await f.handle({type:'translation:request',text:same[94]})).text,'새 번역');
  await new Promise(resolve=>setTimeout(resolve,1700));
  const texts=f.cache[target].map(([text])=>text.slice(text.indexOf('\n')+1));
  assert.equal(texts.length,94); assert.equal(texts.includes(same[0]),true); assert.equal(texts.includes(same[1]),false);
  assert.deepEqual(texts.slice(-2),[same[0],same[94]]);
});

test('clearing the cache cancels a pending write and announces the clear',async()=>{
  const f=fixture(legacy);
  assert.equal((await f.handle({type:'translation:request',text:'Hello [[LINK_0]]'})).ok,true);
  assert.equal((await f.handle({type:'translation:clear'})).ok,true);
  await new Promise(resolve=>setTimeout(resolve,1700));
  assert.deepEqual(cachedTexts(f.cache),[]);
  assert.equal(typeof f.memory['lakomics:translation-cache-cleared'],'number');
});

test('one X tab uses the request slots the selected model allows',async()=>{
  const html=Array.from({length:16},(_,i)=>`<div data-testid="tweetText" lang="en">Concurrent post ${i}</div>`).join('');
  const dom=new JSDOM(html,{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true}); const w=dom.window, clock=fakeTimers(dom.window);
  let active=0,maxActive=0;
  for(const [i,el] of [...w.document.querySelectorAll('[data-testid="tweetText"]')].entries()) el.getBoundingClientRect=()=>({width:300,height:35,top:5+i*40,bottom:40+i*40});
  w.IntersectionObserver=translationObserver(w);
  const finish=(callback,result)=>{active+=1; maxActive=Math.max(maxActive,active); w.setTimeout(()=>{active-=1; callback(result);},120);};
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true,concurrency:4});
    else if(message.type==='translation:request') finish(callback,{ok:true,text:'빠른 번역'});
    else if(message.type==='translation:request-batch') finish(callback,{ok:true,items:message.items.map(item=>({id:item.id,ok:true,text:`번역 ${item.id}`}))});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(500);
  assert.equal(maxActive,4); assert.equal(w.document.querySelectorAll('.lakomics-translation').length,16); w.close();
});

test('a transient failure retries by itself twice, then waits for re-entry',async()=>{
  let requests=0;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Flaky post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests+=1; return {ok:false,code:'timeout'};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.eval(content); await clock.advance(600);
  assert.equal(requests,1);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 연결 실패 · 곧 자동 재시도');
  await clock.advance(4500); assert.equal(requests,2);
  await clock.advance(15500); assert.equal(requests,3);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 연결 실패 · 다시 보이면 재시도');
  await clock.advance(60000); assert.equal(requests,3,'no endless automatic retries'); w.close();
});

test('"다시 시도" re-requests a parked failure at once without a reload',async()=>{
  let requests=0, succeed=false;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Parked post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests+=1;
    return succeed ? {ok:true,text:'다시 성공',items:(message.items||[]).map(item=>({id:item.id,ok:true,text:'다시 성공'}))} : {ok:false,code:'invalid_translation'};
  });
  const element=w.document.querySelector('div'), clock=fakeTimers(w);
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  let retryHandler;
  const addListener=w.EventTarget.prototype.addEventListener;
  w.EventTarget.prototype.addEventListener=function(type,handler,...args){
    if(type==='click' && this.classList?.contains('lakomics-translation-retry')) retryHandler=handler;
    return addListener.call(this,type,handler,...args);
  };
  w.eval(content); await clock.advance(600);
  const retry=w.document.querySelector('.lakomics-translation-retry');
  assert.equal(retry.textContent,'다시 시도');
  let bubbled=false; w.document.body.addEventListener('click',()=>{bubbled=true;});
  succeed=true; retry.click(); await clock.advance(400);
  assert.equal(requests,1,'synthetic clicks must not start API work');
  retryHandler({isTrusted:true,preventDefault(){},stopPropagation(){}}); await clock.advance(400);
  assert.equal(bubbled,false,'the button never opens the post');
  assert.equal(requests,2); assert.equal(w.document.querySelector('.lakomics-translation').textContent,'다시 성공');
  assert.equal(w.document.querySelector('.lakomics-translation-retry'),null); w.close();
});

test('a reply that never comes frees its slot after the watchdog and retries',async()=>{
  const dom=new JSDOM('<div data-testid="tweetText" lang="en">Lost reply</div>',{url:'https://x.com',runScripts:'outside-only',pretendToBeVisual:true});
  const w=dom.window, clock=fakeTimers(w), element=w.document.querySelector('div'); let requests=0;
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.chrome={runtime:{sendMessage(message,callback){
    if(message.type==='translation:settings') callback({ok:true,enabled:true,hasApiKey:true});
    else if(++requests>1) callback({ok:true,text:'복구됨',items:(message.items||[]).map(item=>({id:item.id,ok:true,text:'복구됨'}))});
  }},storage:{onChanged:{addListener(){}}}};
  w.eval(content); await clock.advance(1000);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 중…');
  await clock.advance(43000);
  assert.equal(w.document.querySelector('.lakomics-translation').textContent,'번역 연결 실패 · 곧 자동 재시도');
  await clock.advance(4500);
  assert.equal(requests,2); assert.equal(w.document.querySelector('.lakomics-translation').textContent,'복구됨'); w.close();
});

test('a long rate-limit cooldown is handed back at once and a sub model answers meanwhile',async()=>{
  let calls=0;
  const f=fixture({'lakomics:translation:v1':{enabled:true,apiKey:'or-key',model:'google/gemini-3.1-flash-lite',fallbackModel:'google/gemma-4-26b-a4b-it'}},
    async(_url,init)=>{
      calls+=1;
      return JSON.parse(init.body).model==='google/gemini-3.1-flash-lite'
        ? {ok:false,status:429,headers:{get(name){return name.toLowerCase()==='retry-after'?'30':null;}}}
        : {ok:true,json:async()=>({choices:[{message:{content:'보조 번역'}}]})};
    });
  const first=await f.handle({type:'translation:request',text:'One'});
  assert.equal(first.ok,true); assert.equal(first.text,'보조 번역');
  const started=Date.now();
  const second=await f.handle({type:'translation:request',text:'Two'});
  assert.ok(Date.now()-started<1000,'the cooling main model is not slept through');
  assert.equal(second.ok,true); assert.equal(calls,3,'the cooling model is skipped, not called again');
});

test('page churn leaves old posts alone while added, edited and recycled text is translated',async t=>{
  const requests=[];
  const w=translationWindow('<article><div data-testid="tweetText" lang="en">First post</div><time>1m</time></article><div id="feed"></div>',
    message=>{
      if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
      requests.push(message.text);
      return {ok:true,text:`Translated: ${message.text}`};
    });
  const clock=fakeTimers(w); w.IntersectionObserver=translationObserver(w);
  const rect=()=>({width:300,height:60,top:10,bottom:70});
  const first=w.document.querySelector('[data-testid="tweetText"]'); first.getBoundingClientRect=rect;
  w.eval(content); await clock.advance(400);
  assert.deepEqual(requests,['First post']);
  let scans=0; const query=w.document.querySelectorAll.bind(w.document);
  w.document.querySelectorAll=selector=>{ if(selector==='[data-testid="tweetText"]') scans++; return query(selector); };
  w.document.querySelector('time').textContent='2m';
  w.document.querySelector('article').setAttribute('href','/status/1');
  w.document.getElementById('feed').append(w.document.createElement('span'));
  await clock.advance(400); assert.equal(scans,0);
  first.firstChild.data='First post, edited';
  await clock.advance(400); assert.equal(scans,0);
  assert.equal(first.nextElementSibling.textContent,'Translated: First post, edited');
  const next=w.document.createElement('article'); next.innerHTML='<div data-testid="tweetText" lang="en">Second post</div>';
  const second=next.firstChild; second.getBoundingClientRect=rect;
  w.document.getElementById('feed').append(next);
  await clock.advance(400); assert.equal(scans,0);
  assert.equal(second.nextElementSibling.textContent,'Translated: Second post');
  next.remove(); await clock.advance(400);
  assert.equal(next.querySelector('.lakomics-translation'),null);
  second.firstChild.data='Recycled post';
  w.document.getElementById('feed').append(next);
  await clock.advance(400);
  assert.equal(second.nextElementSibling.textContent,'Translated: Recycled post');
  assert.deepEqual(requests,['First post','First post, edited','Second post','Recycled post']);
  t.diagnostic(`document tweet queries after initial scan: ${scans}`);
  w.close();
});

test('a rejected sub model key never hides or replaces the Claude answer',async()=>{
  const urls=[];
  const f=fixture(claudeSettings({fallbackModel:'google/gemini-3.1-flash-lite'}),async url=>{
    urls.push(url);
    if(url.includes('openrouter')) return {ok:false,status:401,headers:{get(){return null;}}};
    return urls.length===1 ? {ok:false,status:529,headers:{get(){return null;}}} : claudeAnswer('클로드 번역');
  });
  assert.equal((await f.handle({type:'translation:request',text:'Overloaded post'})).code,'http_529');
  assert.equal((await f.handle({type:'translation:request',text:'Invalid earlier',fallback:true})).text,'클로드 번역');
});

test('a key rejection blocks the tab, then one quiet recheck resumes translation',async()=>{
  let requests=0;
  const w=translationWindow('<div data-testid="tweetText" lang="en">Valid key post</div>',message=>{
    if(message.type==='translation:settings') return {ok:true,enabled:true,hasApiKey:true};
    requests++; return requests===1 ? {ok:false,code:'http_401'} : {ok:true,text:'다시 번역됨'};
  });
  const clock=fakeTimers(w), element=w.document.querySelector('div');
  element.getBoundingClientRect=()=>({width:300,height:60,top:10,bottom:70});
  w.IntersectionObserver=translationObserver(w);
  w.eval(content); await clock.advance(400);
  assert.equal(requests,1); assert.equal(w.document.querySelector('.lakomics-translation[data-error="false"]'),null);
  await clock.advance(30500);
  assert.equal(requests,2);
  assert.equal(w.document.querySelector('.lakomics-translation[data-error="false"]')?.textContent,'다시 번역됨'); w.close();
});


test('empty key saves retain credentials; confirmed clears remove only the named provider and never expose keys', async () => {
  const f = fixture(claudeSettings());
  for (const apiKey of ['', '   ']) {
    const result = await f.handle({type:'translation:update', apiKey, anthropicApiKey:apiKey});
    assert.equal(result.hasOpenRouterKey, true); assert.equal(result.hasAnthropicKey, true);
    assert.equal(result.apiKey, undefined); assert.equal(result.anthropicApiKey, undefined);
    assert.equal(f.memory['lakomics:translation:v1'].apiKey, 'or-key');
    assert.equal(f.memory['lakomics:translation:v1'].anthropicApiKey, 'ant-key');
  }
  assert.equal((await f.handle({type:'translation:update', apiKey:'', clearApiKey:true}, {...ownSender,url:'https://x.com',frameId:0,tab:{id:3}})).ok, false);
  const cleared = await f.handle({type:'translation:update', apiKey:'', clearApiKey:true});
  assert.equal(cleared.hasOpenRouterKey, false); assert.equal(cleared.hasAnthropicKey, true);
  const both = await f.handle({type:'translation:update', anthropicApiKey:'', clearAnthropicApiKey:true});
  assert.equal(both.hasAnthropicKey, false);
  assert.equal(both.apiKey, undefined); assert.equal(both.anthropicApiKey, undefined);
});


test('Neuralwatt key saves privately, blank saves preserve it, and explicit clear blocks requests', async () => {
  const f = fixture(claudeSettings());
  const saved = await f.handle({type: 'translation:update', neuralwattApiKey: '  nw-key  ', model: 'neuralwatt:deepseek-v4-flash'});
  assert.equal(saved.provider, 'neuralwatt'); assert.equal(saved.hasApiKey, true); assert.equal(saved.hasNeuralwattKey, true);
  assert.equal(saved.concurrency, 6); assert.equal(saved.neuralwattApiKey, undefined);
  assert.equal(f.memory['lakomics:translation:v1'].apiKey, 'or-key');
  assert.equal(f.memory['lakomics:translation:v1'].anthropicApiKey, 'ant-key');
  assert.equal(f.memory['lakomics:translation:v1'].neuralwattApiKey, 'nw-key');
  for (const neuralwattApiKey of ['', '   ']) assert.equal((await f.handle({type: 'translation:update', neuralwattApiKey})).hasNeuralwattKey, true);
  assert.ok(saved.imageModels.some(item => item.id === 'neuralwatt:deepseek-v4.1-flash'));
  assert.ok(saved.imageModels.some(item => item.id === 'neuralwatt:deepseek-v4.1-flash-flex'));
  assert.ok(!saved.imageModels.some(item => item.id === 'neuralwatt:deepseek-v4-flash'));
  assert.equal((await f.handle({type: 'translation:update', imageModel: 'neuralwatt:deepseek-v4-flash'})).code, 'invalid_model');
  const cleared = await f.handle({type: 'translation:update', clearNeuralwattApiKey: true});
  assert.equal(cleared.hasNeuralwattKey, false); assert.equal(cleared.hasApiKey, false);
  assert.equal((await f.handle({type: 'translation:request', text: 'Hello'})).code, 'api_key_missing');
  assert.equal(f.calls.length, 0);
});

test('a Neuralwatt sub model without its key preserves the main provider failure', async () => {
  const f = fixture(claudeSettings({fallbackModel: 'neuralwatt:deepseek-v4-flash'}), async () => ({ok: false, status: 503, headers: {get: () => null}}));
  assert.equal((await f.handle({type: 'translation:request', text: 'Hello'})).code, 'http_503');
  assert.equal(f.calls.length, 1);
  assert.equal(f.calls[0].url, 'https://api.anthropic.com/v1/messages');
});

test('a post over one request is translated in pieces and joined with its breaks; a far longer one says it is too long',async()=>{
  const paragraph=n=>`Paragraph ${n} `+'word '.repeat(1100).trim();  // about 5,500 characters each
  const text=[1,2,3].map(paragraph).join('\n\n')+'\n[[LINK_0]]';
  const f=fixture(legacy,async(url,init)=>{
    const source=JSON.parse(JSON.parse(init.body).messages.find(message=>message.role==='user').content).text;
    return translationReply(`문단 ${source.match(/Paragraph (\d)/)[1]}${source.includes('[[LINK_0]]')?'\n[[LINK_0]]':''}`);
  });
  const result=await f.handle({type:'translation:request',text});
  assert.equal(result.ok,true);
  assert.equal(result.text,'문단 1\n\n문단 2\n\n문단 3\n[[LINK_0]]');
  assert.equal(f.calls.length,3);
  await f.handle({type:'translation:request',text}); assert.equal(f.calls.length,3);  // every piece is cached
  assert.equal((await f.handle({type:'translation:request',text:'a '.repeat(15001)})).code,'text_too_long');
  assert.equal(f.calls.length,3);
});

test('batch accepts up to eight items and deduplicates identical uncached posts in one call',async()=>{
  const f=fixture(legacy,async(url,init)=>{
    const posts=JSON.parse(JSON.parse(init.body).messages[1].content).posts;
    return translationReply(JSON.stringify({translations:posts.map(post=>({id:post.id,text:`번역:${post.text}`}))}));
  });
  const items=[
    {id:'0',text:'Same post'}, {id:'1',text:'Same post'},
    {id:'2',text:'Post 2'}, {id:'3',text:'Post 3'}, {id:'4',text:'Post 4'},
    {id:'5',text:'Post 5'}, {id:'6',text:'Post 6'}, {id:'7',text:'Post 7'},
  ];
  const result=await f.handle({type:'translation:request-batch',items});
  assert.equal(result.ok,true);
  assert.equal(result.items.length,8);
  assert.equal(result.items[0].text,'번역:Same post');
  assert.equal(result.items[1].text,'번역:Same post');
  assert.equal(JSON.parse(JSON.parse(f.calls[0].init.body).messages[1].content).posts.length,7);
});
