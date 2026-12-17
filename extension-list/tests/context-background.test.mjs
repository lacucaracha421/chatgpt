import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFile} from 'node:fs/promises';
const source=await readFile(new URL('../src/context-menu/background.js',import.meta.url),'utf8');
const manifest=JSON.parse(await readFile(new URL('../manifest.json',import.meta.url),'utf8'));
const offscreenSource=await readFile(new URL('../src/context-menu/offscreen.js',import.meta.url),'utf8');
const sender={id:'fixture',url:'https://example.test/page',tab:{id:7,index:3,title:'A page'}};
const plain=value=>JSON.parse(JSON.stringify(value));
function fixture(){
  const tabs=[],offscreen=[],messages=[];
  let contexts=[];
  const ctx={URL,chrome:{runtime:{id:'fixture',getURL:path=>'chrome-extension://fixture/'+path,getContexts:async()=>contexts,sendMessage(message,callback){messages.push(message);callback({ok:true});}},offscreen:{createDocument:async value=>{offscreen.push(value);contexts=[{}];}},tabs:{create:async value=>tabs.push(value)}}};
  vm.runInNewContext(source,ctx);
  return {handle:(message,who=sender)=>ctx.LakomicsContextBackground.handle(message,who),tabs,offscreen,messages};
}
test('async clipboard uses a single offscreen document, validates senders and never touches page clipboard',async()=>{
  const f=fixture();await Promise.all([f.handle({type:'context:clipboard',text:'日本語'}),f.handle({type:'context:clipboard',text:'English'})]);assert.equal(f.offscreen.length,1);assert.deepEqual(plain(f.offscreen[0].reasons),['CLIPBOARD']);assert.deepEqual(f.messages.map(value=>value.text),['日本語','English']);
  assert.equal((await f.handle({type:'context:clipboard',text:'hi'},{})).code,'forbidden_sender');assert.equal((await f.handle({type:'context:clipboard',text:'x'.repeat(40001)})).code,'invalid_text');
  await f.handle({type:'context:settings'});assert.equal(f.tabs[0].url,'chrome-extension://fixture/options/options.html#image-key');
});
test('clipboard and offscreen permissions with isolated classic collector bundles',()=>{
  for(const permission of ['clipboardWrite','offscreen'])assert.ok(manifest.permissions.includes(permission));
  for(const bundle of manifest.content_scripts.filter(entry=>entry.js?.includes('src/content.js'))){assert.notEqual(bundle.world,'MAIN');for(const file of ['model','surfaces','image','page','menu'])assert.ok(bundle.js.includes(`src/context-menu/${file}.js`));assert.ok(bundle.js.indexOf('src/context-menu/page.js')<bundle.js.indexOf('src/context-menu/menu.js'));assert.ok(bundle.js.indexOf('src/context-menu/menu.js')<bundle.js.indexOf('src/content.js'));}
  assert.ok(manifest.commands['toggle-page-translate']);
  assert.deepEqual(manifest.web_accessible_resources,[{resources:['src/context-menu/menu.css'],matches:['https://*/*','http://*/*']}]);
});
test('offscreen writes clipboard with execCommand, rejects page senders',()=>{
  let listener,copied,removed=false;
  const elements=[];
  const ctx={document:{body:{append:node=>elements.push(node)},createElement:()=>({value:'',select(){},remove(){removed=true;}}),execCommand:command=>{copied={command,text:elements.at(-1).value};return true;}},chrome:{runtime:{id:'fixture',onMessage:{addListener(fn){listener=fn;}}}}};
  vm.runInNewContext(offscreenSource,ctx);const dispatch=(message,sender={id:'fixture'})=>{let result;listener({type:'context:offscreen',...message},sender,value=>result=value);return result;};
  assert.equal(dispatch({operation:'clipboard',text:'日本語'}).ok,true);assert.deepEqual(copied,{command:'copy',text:'日本語'});assert.equal(removed,true);
  assert.equal(dispatch({operation:'clipboard',text:'bad'},{id:'fixture',tab:{id:1}}).code,'forbidden_sender');assert.equal(copied.text,'日本語');
});
