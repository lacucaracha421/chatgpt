'use strict';
Object.assign(paths,{
 home:'M3 10 12 3l9 7v10a1 1 0 01-1 1h-6v-7h-4v7H4a1 1 0 01-1-1Z',
 image:'M3 5q0-2 2-2h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2ZM3 17l5-5 5 5 3-3 5 5M17 8a2 2 0 11-4 0 2 2 0 014 0Z',
 folder:'M2 6q0-2 2-2h5l2 2h9q2 0 2 2v10q0 2-2 2H4q-2 0-2-2ZM2 9h20',
 album:'M4 9h16q2 0 2 2l-1 8q0 2-2 2H5q-2 0-2-2l-1-8q0-2 2-2ZM4 6h16M6 3h12',
 person:'M16 8a4 4 0 11-8 0 4 4 0 018 0ZM4 21c0-9 16-9 16 0Z',
 tag:'M3 4v7l10 10 8-8L11 3H4ZM8 8h.5',bookmark:'M5 4q0-1 1-1h12q1 0 1 1v17l-7-5-7 5Z',
 calendar:'M3 7q0-2 2-2h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2ZM7 3v4m10-4v4M3 10h18M8 15h2m4 0h2',
 pin:'M15 3l6 6-3 1-4 5v4l-9-9h4l5-4ZM9 15l-6 6',more:'M5 12h.1m6.9 0h.1m6.9 0h.1',
 edit:'M12 5H5q-2 0-2 2v12q0 2 2 2h12q2 0 2-2v-7M18 3l3 3-10 10-4 1 1-4Z',
 filter:'M3 7h4m4 0h10M3 17h10m4 0h4M11 7a2 2 0 11-4 0 2 2 0 014 0ZM17 17a2 2 0 11-4 0 2 2 0 014 0Z',
 check:'m4 12 5 5 11-11',send:'M2 11 22 3l-7 18-4-7ZM11 14 22 3',
 clock:'M21 12a9 9 0 11-18 0 9 9 0 0118 0ZM12 6v6l4 2',play:'M7 4v16l12-8Z',
 download:'M12 3v12m-5-5 5 5 5-5M3 16v4h18v-4',upload:'M12 15V3m-5 5 5-5 5 5M3 16v4h18v-4',
 note:'M4 3h16v14l-4 4H4ZM4 8h16M8 12h8m-8 4h5',
 trash:'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
 close:'M5 5l14 14M5 19 19 5',chevron:'m6 9 6 6 6-6',
 shuffle:'M3 6h3c6 0 6 12 12 12h3m-3-3 3 3-3 3M3 18h3q2 0 4-3m4-6q2-3 4-3h3m-3-3 3 3-3 3',
 link:'M10 7l3-3a5 5 0 017 7l-3 3M7 10l-3 3a5 5 0 007 7l3-3m-6 1 9-9',
 arrow:'M3 12h18m-7-7 7 7-7 7',zoom:paths.search+'M7 10h6m-3-3v6',
 group:'M13 8a4 4 0 11-8 0 4 4 0 018 0ZM2 20c0-8 14-8 14 0ZM16 5a3 3 0 010 6m1 3q5 0 5 6',
 refresh:'M21 9a9 9 0 10-.5 8M21 3v6h-6',video:'M3 6h12v12H3ZM15 10l6-4v12l-6-4',
 bolt:'M13 2 4 14h7l-1 8L20 9h-8Z',globe:'M22 12a10 10 0 11-20 0 10 10 0 0120 0ZM2 12h20M12 2q-8 10 0 20 8-10 0-20',
 expand:'M4 10V4h6m4 0h6v6m0 4v6h-6m-4 0H4v-6',lock:'M5 10h14v11H5ZM8 10V7a4 4 0 018 0v3M12 14v3',
 copy:'M9 9h12v12H9ZM5 15H3V3h12v2',showcase:paths.heart
});
paths.settings=paths.filter;
window.LK=(()=>{
 const refined=document.documentElement.hasAttribute('data-refined');
 const labels={home:['홈','home'],assets:['에셋','image'],collection:['컬렉션','books'],manga:['망가','comic']};
 const pages={},local=window.LK_SAMPLE||{},history=[],prefs={home:true,assets:!refined,collection:true,manga:false};
 const win=$('#window'),scroll=$('#scroller'),ins=$('#inspector'),nav=$('#navigation'),query=$('#query'),modal=$('#modal'),menuBox=$('#menu'),over=$('#overlay');
 let area='home',index=-1,peek=null,toastTimer,match=0,previousFocus=null;
 const page=()=>pages[area];
 const esc=s=>String(s??'').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'","&#39;");
 const btn=(a,i,label,val='',pressed=false)=>`<button data-act="${a}" data-val="${esc(val)}" aria-label="${esc(label)}" title="${esc(label)}" aria-pressed="${pressed}">${icon(i)}</button>`;
 const row=(a,t,i,v='',selected=false,num='')=>`<button data-act="${a}" data-val="${esc(v)}"${selected?' aria-current="page"':''}>${icon(i)}<span>${esc(t)}</span><small>${esc(num)}</small></button>`;
 const cover=i=>art(works[i]);
 const atlas=(i,rows,cls)=>`<span aria-hidden="true" class="${cls}" style="background-size:406% ${rows*101.5}%;background-position:${(i%4*101.5+.75)/306*100}% ${(Math.floor(i/4)*101.5+.75)/(rows*101.5-100)*100}%"></span>`;
 const sheet=i=>atlas(i,2,'sheet');
 const pic=i=>local.assets?.[i]?'<img alt="" class="pic" src="'+esc(local.assets[i].url)+'">':atlas(i,4,'pic');
 const palettes={graphite:'그래파이트',forest:'포레스트',plum:'플럼',clay:'테라코타',blue:'기존 블루'};
 function choosePalette(name){
   const root=document.documentElement;
   root.dataset.palette=Object.hasOwn(palettes,name)?name:'blue';
   const choice=root.dataset.palette;
   $('#palette-name').textContent=palettes[choice];
   $('#palette-toggle').title='강조색 · '+palettes[choice];
   all('#palette button').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.val===choice)));
 }
 function setupPalette(){
   const requested=new URLSearchParams(location.search).get('accent')||document.documentElement.dataset.palette;
   const swatches=Object.entries(palettes).map(([key,name])=>
     `<button data-act="tone" data-val="${key}" data-palette="${key}" title="${name}" aria-label="${name}">${icon('check')}</button>`
   ).join('');
   $('.sidefoot').insertAdjacentHTML('beforebegin',`<section id="palette" aria-label="강조색" ${requested?'':'hidden'}>
     <div>강조색 <strong id="palette-name"></strong></div><div>${swatches}</div>
   </section>`);
   $('#theme').insertAdjacentHTML('beforebegin',`<button id="palette-toggle" data-act="palette" aria-label="강조색 선택" aria-controls="palette" aria-expanded="${!!requested}"><i></i></button>`);
   choosePalette(requested);
 }
 function start(){
   if(refined)LK.layout.start();
   else setupPalette();
   if(new URLSearchParams(location.search).get('mode')==='dark')theme();
   if(innerWidth<=980)win.classList.add('no-side');
   if(!refined)$('.sidetop').insertAdjacentHTML('afterbegin',btn('find','search','통합 검색 (Ctrl Q)'));
   if(!refined&&local.assets){
     const link=$('.sidefoot a');link.href='workspace.html';link.innerHTML=icon('reference')+'예시 자료';
     link.title='가상 자료로만 구성된 목업 열기';
   }
   const first=location.hash.slice(1)||document.documentElement.dataset.workspace;
   go(Object.hasOwn(labels,first)?first:'home');
 }
 function go(next,target='',push=true){
   if(!labels[next])return;
   close();overlay('');peek=null;
   if(push&&index>=0)history[index].y=scroll.scrollTop;
   if(push){history.splice(++index);history.push({next,target,y:0})}
   prefs[area]=LK.info;area=next;LK.info=prefs[next];LK.query='';
   location.hash!==('#'+next)&&window.history.replaceState(null,'',location.href.split('#')[0]+'#'+next);
   if(innerWidth<=980)win.classList.add('no-side');
   page().enter?.(target);
   draw(true);nav.scrollTop=0;
 }
 function travel(dir){
   history[index].y=scroll.scrollTop;
   index+=dir;
   const {next,target,y}=history[index];
   go(next,target,false);scroll.scrollTop=y;
 }
 function draw(reset=false){
   const y=scroll.scrollTop,r=ins.scrollTop,n=nav.scrollTop;
   const view=page().render();
   win.dataset.page=area;
   nav.innerHTML='<div id="areas">'+Object.entries(labels).map(([k,[t,i]])=>row('go',t,i,k,k===area)).join('')+'</div>'+view.side;
   if(refined)LK.layout.navigation(area);
   nav.scrollTop=n;
   document.title='Lakomics · '+labels[area][0];
   $('[data-act=info]').hidden=!view.inspector;$('#heading').textContent=view.title;$('#count').textContent=view.subtitle||'';
   $('#tools').innerHTML=view.tools||'';
   $('#back').disabled=index<=0;$('#forward').disabled=index===history.length-1;
   if(query.value!==LK.query)query.value=LK.query;
   query.placeholder=view.placeholder||'검색';query.readOnly=area==='home';
   $('#clear').hidden=!LK.query;
   scroll.innerHTML=view.body;
   ins.hidden=!(LK.info&&view.inspector); ins.innerHTML=ins.hidden?'':view.inspector;
   $('[data-act=info]').setAttribute('aria-pressed',String(!ins.hidden));
   $('footer').innerHTML=view.footer||'';$('footer').hidden=!view.footer;
   if(refined)LK.layout.sync(area);
   if(reset){scroll.scrollTop=ins.scrollTop=0}else{scroll.scrollTop=y;ins.scrollTop=r}
 }
 function menu(el,html){
   menuBox.innerHTML=html;menuBox.hidden=false;
   const b=el.getBoundingClientRect();
   menuBox.style.left=Math.max(8,Math.min(b.left,innerWidth-menuBox.offsetWidth-12))+'px';
   menuBox.style.top=Math.max(8,Math.min(innerHeight-menuBox.offsetHeight-8,b.bottom+6))+'px';
 }
 function dialog(title,html){
   menuBox.hidden=true;
   modal.innerHTML=`<div class="dlg-title"><h2 id="modal-title">${esc(title)}</h2>${btn('dismiss','close','닫기')}</div>`+html;
   if(!modal.open)modal.showModal();
 }
 function close(){modal.close();menuBox.hidden=true}
 function toast(t){
   const el=$('#toast');el.hidden=false;el.textContent=t;
   clearTimeout(toastTimer);toastTimer=setTimeout(()=>el.hidden=true,2400);
 }
 function overlay(html){
   if(over.hidden&&html)previousFocus=document.activeElement;
   over.hidden=!html;over.innerHTML=html;
   for(const el of all('#sidebar,#lights,main'))el.inert=!!html;
   if(!html&&previousFocus?.isConnected)previousFocus.focus({preventScroll:true});
   if(!html)previousFocus=null;
 }
 function preview(list,i,exit,tools){
   if(!list.length)return;
   peek={list,i,exit,tools};show(i);
 }
 function show(i){
   const {list,tools}=peek;
   const w=list[i];if(!w)return;
   peek.i=i;
   overlay(`<section id="viewer" aria-label="감상">
     <div id="haze">${w.art}</div>
     <div class="viewerbar">
       <button id="closeView" aria-label="이전 화면" class="capsule" data-act="exit">${icon('left')}목록으로</button>
       <div class="viewtitle"><strong>${esc(w.title)}</strong><small>${esc(w.subtitle)} · ${i+1} / ${list.length}</small></div>
       <div class="capsule">${tools?.(i)||''}${btn('theme',themeIcon(),'화면 모드 전환')}</div>
     </div>
     <div id="artbox">${btn('step','left','이전','-1')}<div id="big">${w.art}</div>${btn('step','right','다음','1')}</div>
     <div id="film">${list.map((f,j)=>`<button data-act="jump" data-val="${j}" title="${esc(f.title)}"${i===j?' aria-current="true"':''}>${f.art}</button>`).join('')}</div>
   </section>`);
   $('#film [aria-current]').scrollIntoView({block:'nearest',inline:'nearest'});
   all('[data-act=step]').forEach(b=>b.disabled=!list[i+Number(b.dataset.val)]);
 }
 function exitPreview(){
   const {exit,i}=peek;peek=null;overlay('');exit?.(i);
 }
 function themeIcon(){return document.documentElement.classList.contains('dark')?'sun':'moon'}
 function theme(){
   document.documentElement.classList.toggle('dark');
   all('[data-act=theme]').forEach(b=>b.innerHTML=icon(themeIcon()));
 }
 function finder(){
   dialog('통합 검색',`<label class="findbar">${icon('search')}<input placeholder="작품, 작가, 태그, 앨범 또는 메뉴" id="find" autocomplete="off"></label><div id="matches"></div>`);
   $('#find').focus();search('');
 }
 function search(value){
   const entries=[['마음에 들어요','에셋 · 앨범','heart','assets:마음에 들어요'],['미분류','에셋 · 폴더','folder','assets:미분류'],
    ['북마크','망가','bookmark','manga:북마크'],['발매 캘린더','컬렉션','calendar','collection:발매 캘린더'],
    ...Object.entries(labels).map(([k,[t,i]])=>[t,'메뉴',i,k]),
    ...pages.collection.results().map(w=>[w.title,w.kind+' · '+w.by,'books','collection:'+w.id,w.tags.join(' ')]),
    ...works.map(w=>[w.title,'망가 · '+w.by,'comic','manga:카탈로그',w.tags.join(' ')]),
    ...pages.assets.results().map(f=>[f.title,'에셋 · '+f.artist,'image','assets:전체',f.tags.join(' ')])];
   const q=value.trim().toLowerCase();
   const hits=entries.filter(([t,sub,,,tags])=>(t+' '+sub+' '+(tags||'')).toLowerCase().includes(q)).slice(0,12);
   $('#matches').innerHTML=hits.map(([t,sub,i,v])=>`<button data-act="go" data-val="${esc(v)}" ${['manga:카탈로그','assets:전체'].includes(v)?'data-term="'+esc(t)+'"':''}>${icon(i)}<b>${esc(t)}</b><small>${esc(sub)}</small></button>`).join('')||'<p>검색 결과가 없어요.</p>';
   match=0;highlight();
 }
 function highlight(){
   all('#matches button').forEach((b,i)=>{b.classList.toggle('hit',i===match);if(i===match)b.scrollIntoView({block:'nearest'})});
 }
 function help(){
   dialog('Lakomics',`<p>PC용 인터랙티브 목업 · ${local.assets?'에셋과 컬렉션에 내 자료 일부 표시':'샘플 라이브러리'}</p>
     <dl><dt>통합 검색</dt><dd>Ctrl Q</dd><dt>화면 내 검색</dt><dd>Ctrl F</dd><dt>정보 패널</dt><dd>I</dd>
     <dt>에셋 선택 · 감상</dt><dd>Space · Enter</dd><dt>컬렉션 표지 · 상세</dt><dd>Space · Enter</dd>
     <dt>망가 두 쪽 보기 · 페이지 목록</dt><dd>V · T</dd><dt>라이트 · 다크</dt><dd>D</dd></dl>
     <p>기록, 분류, 전송은 화면에서만 시연해요. 새로고침하면 초기화돼요.</p><a class="textlink" href="library.html">첫 번째 컬렉션 시안 보기 →</a>`);
 }
 function act(e){
   const kind=e.type==='contextmenu'?'context':e.type==='dblclick'?'open':'act';
   const el=e.target.closest('[data-'+kind+']');
   if(!el||el.disabled)return;
   const a=el.dataset[kind],v=el.dataset.val??'';
   if(kind==='context'){e.preventDefault();page().context?.(a,v,e,el);return}
   if(el.closest('#menu'))menuBox.hidden=true;
   switch(a){
     case 'go':{
       const [dest,target]=v.split(':');go(dest,target);
       if(el.dataset.term){LK.query=el.dataset.term;draw(true)}
       break;
     }
     case 'tone':choosePalette(v);break;
     case 'palette':
       $('#palette').hidden=!$('#palette').hidden;
       el.setAttribute('aria-expanded',String(!$('#palette').hidden));break;
     case 'theme':theme();break;
     case 'sidebar':toggleSide();break;
     case 'info':LK.info=!LK.info;draw();break;
     case 'help':help();break;
     case 'find':finder();break;
     case 'dismiss':close();break;
     case 'exit':exitPreview();break;
     case 'step':show(peek.i+Number(v));break;
     case 'jump':show(Number(v));break;
     default:page().click?.(a,v,e,el);
   }
 }
 function toggleSide(){
   win.classList.toggle('no-side');
   if(refined)LK.layout.sidebar();
 }
 function shortcuts(e){
   const key=e.key.toLowerCase(),mod=e.ctrlKey||e.metaKey;
   if(!menuBox.hidden&&key==='escape'){menuBox.hidden=true;return true}
   if(modal.open){
     if(e.target.id==='find'){
       const items=all('#matches button');
       if(key==='enter'){items[match]?.click();return true}
       if(items.length&&['arrowdown','arrowup'].includes(key)){
         match=(match+(key==='arrowdown'?1:-1)+items.length)%items.length;highlight();return true;
       }
     }
     return false;
   }
   if(peek){
     if(['escape',' '].includes(key))exitPreview();
     else if(key==='arrowleft'||key==='arrowright')show(peek.i+(key==='arrowleft'?-1:1));
     else if(key==='d')theme();
     else if(key==='f'&&$('#overlay [data-act=as-love]'))$('#overlay [data-act=as-love]').click();
     else return false;
     return true;
   }
   if(!over.hidden)return page().key?.(e);
   if(mod&&['q','f'].includes(key)){if(key==='q'||area==='home')finder();else query.focus();return true}
   if(e.target.matches('input:not([type=range]),textarea,select')){
     if(key==='escape'){e.target.blur();if(e.target===query){LK.query='';draw(true)}return true}
     return false;
   }
   if(page().key?.(e))return true;
   if(mod||e.altKey)return false;
   if(key==='i'&&!$('[data-act=info]').hidden){LK.info=!LK.info;draw()}
   else if(key==='d')theme();
   else if(key==='s')toggleSide();
   else return false;
   return true;
 }
 for(const t of ['click','dblclick','contextmenu'])document.addEventListener(t,act);
 for(const t of ['input','change'])document.addEventListener(t,e=>{
   const el=e.target;
   if(el===query){if(t==='input'){LK.query=el.value;draw(true)}return}
   if(el.id==='find'){if(t==='input')search(el.value);return}
   if(el.dataset[t])page()[t]?.(el.dataset[t],el.value,e,el);
 });
 document.addEventListener('keydown',e=>{if(!e.isComposing&&shortcuts(e))e.preventDefault()});
 document.addEventListener('pointerdown',e=>{if(!menuBox.contains(e.target))menuBox.hidden=true});
 modal.addEventListener('click',e=>{if(e.target===modal&&!modal.matches(':hover'))close()});
 $('#back').onclick=()=>travel(-1);$('#forward').onclick=()=>travel(1);
 if(!refined){
 $('#maximize').onclick=()=>document.documentElement.classList.toggle('max');
 $('#minimize').onclick=()=>{win.hidden=true;$('#restore').hidden=false};
 $('#restore').onclick=()=>{win.hidden=false;$('#restore').hidden=true};
 }
 $('#clear').onclick=()=>{LK.query='';draw(true);query.focus()};
 query.onclick=()=>{if(area==='home')finder()};
 return {local,pages,works,icon,esc,cover,sheet,pic,scene:i=>atlas(i,4,'pic'),btn,row,go,draw,menu,dialog,close,toast,preview,refreshPreview(){if(peek)show(peek.i)},overlay,start,info:true,query:''};
})();
