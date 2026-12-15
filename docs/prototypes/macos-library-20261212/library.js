'use strict';
const mode=new URLSearchParams(location.search).get('mode');
const narrow=()=>innerWidth<=730;
const state={cat:mode==='books'?'만화':'모든 작품',id:0,list:mode==='list',sort:'recent',query:'',
  info:!['grid','books','cinema','quick'].includes(mode)&&!narrow(),viewer:['cinema','quick'].includes(mode),
  viewerInfo:false,sidebar:innerWidth>980,dark:mode==='cinema'};
const trail=[state.cat];let cursor=0;
const groups=[
 ['보관함',['모든 작품','books'],['최근 추가','recent'],['쇼케이스','heart'],['별점 4점 이상','star']],
 ['컬렉션',['게임','game'],['만화','comic'],['영화','film']],
 ['감상 상태',['감상 예정','#ff9f0a'],['감상 중','#1583fb'],['감상 완료','#32bb57']]
];
const categories=groups[2].slice(1).map(r=>r[0]);
const orderBy={recent:(a,b)=>a.id-b.id,title:(a,b)=>a.title.localeCompare(b.title,'ko'),year:(a,b)=>b.year-a.year,rating:(a,b)=>b.rating-a.rating};
const selected=()=>works[state.id];
const isInfo=()=>state.viewer?state.viewerInfo:state.info;
const results=$('#items'),query=$('#query'),scroll=$('#scroller');
let visible=[];
const filter=(w,c)=>c==='모든 작품'||c===w.kind||(c==='최근 추가'&&w.id<6)||(c==='쇼케이스'&&w.favorite)||(c==='별점 4점 이상'&&w.rating>=4)||c===categories[w.status];
function currentWorks(){
 const q=state.query.trim().toLowerCase();
 return works.filter(w=>filter(w,state.cat)&&[w.title,w.by,w.en,w.kind,...w.tags].some(v=>v.toLowerCase().includes(q))).sort(orderBy[state.sort]);
}
function side(){
 $('#navigation').innerHTML=groups.map(([title,...rows])=>'<h2>'+title+'</h2>'+rows.map(([cat,symbol])=>
   '<button data-cat="'+cat+'" '+(state.cat===cat?'aria-current="page"':'')+'>'+
   (symbol[0]==='#'?'<i class="dot" style="background:'+symbol+'"></i>':icon(symbol))+
   cat+'<small>'+works.filter(w=>filter(w,cat)).length+'</small></button>').join('')).join('');
 $('#back').disabled=cursor===0;$('#forward').disabled=cursor===trail.length-1;
}
function navigate(cat,push=true){
 if(push&&state.cat!==cat){trail.splice(++cursor);trail.push(cat)}
 state.cat=cat;state.query=query.value='';state.id=-1;
 if(innerWidth<=980)state.sidebar=false;
 render();scroll.scrollTop=0;
}
function layout(){
 document.documentElement.classList.toggle('dark',state.dark);
 $('#window').classList.toggle('no-side',!state.sidebar);
 $('#window').classList.toggle('viewing',state.viewer);
 $('#stage').hidden=$('.toolbar').hidden=state.viewer;
 $('#viewer').hidden=$('.viewerbar').hidden=!state.viewer;
 $('#inspector').hidden=!isInfo()||!selected();
 $('#window').classList.toggle('viewing-info',state.viewer&&isInfo());
 all('[data-action=info]').forEach(b=>{b.setAttribute('aria-pressed',isInfo());b.disabled=!selected()});
 all('[data-action=theme]').forEach(b=>{b.innerHTML=icon(state.dark?'sun':'moon');b.title=b.ariaLabel=state.dark?'라이트 모드':'다크 모드'});
 $('#list').setAttribute('aria-pressed',state.list);
 $('#grid').setAttribute('aria-pressed',!state.list);
 $('#sizes').style.visibility=state.list?'hidden':'';
 $('#heading').textContent=state.cat;
 $('#count').textContent=state.query?'검색 결과 '+visible.length+'개':'작품 '+visible.length+'개';
 $('#clear').hidden=!state.query;
 $('#peek').disabled=!selected();
 $('#selection').textContent=selected()?selected().title+' 선택됨':'';
 all('[data-sort]').forEach(b=>b.setAttribute('aria-pressed',state.sort===b.dataset.sort));
}
function inspector(){
 const w=selected(),host=$('#inspector');
 if(!isInfo()||!w){host.replaceChildren();return}
 const values=w.kind==='게임'?['할 예정','하는 중','다 함']:w.kind==='만화'?['읽을 예정','읽는 중','다 읽음']:['볼 예정','보는 중','다 봄'];
 const extra=w.kind==='게임'?'기기':w.kind==='만화'?'소장 권수':'상영 시간';
 const creator=w.kind==='게임'?'제작사':w.kind==='만화'?'작가':'감독';
 host.innerHTML=`
   <div class="intro">
    ${state.viewer?'':art(w)}
    <h2>${w.title}</h2><p class="by">${w.en} · ${w.year}</p>
    ${state.viewer?'':'<div class="actions"><button data-action="open">'+icon('eye')+'훑어보기</button><button data-action="favorite">'+icon('heart')+'</button></div>'}
   </div>
   <div class="metaSection"><h3>작품 정보</h3><dl>
    <dt>종류</dt><dd>${w.kind}</dd><dt>${creator}</dt><dd>${w.by}</dd><dt>${extra}</dt><dd>${w.format}</dd></dl>
    <div class="chips">${w.tags.map(t=>'<button data-tag="'+t+'" title="이 태그로 검색">'+t+'</button>').join('')}</div>
   </div>
   <div class="metaSection"><h3>내 기록</h3>
    <dl><dt>상태</dt><dd><select id="status" aria-label="감상 상태">${values.map((v,i)=>'<option value="'+i+'" '+(i===w.status?'selected':'')+'>'+v+'</option>').join('')}</select></dd>
     <dt>내 별점</dt><dd class="stars">${[1,2,3,4,5].map(i=>'<button data-star="'+i+'" aria-label="내 별점 '+i+'점">★</button>').join('')}</dd>
    </dl>
    <h3><label for="memo">메모</label></h3>
    <textarea id="memo" placeholder="메모 추가" spellcheck="false" rows="3"></textarea>
    <p class="tip">수정한 내용은 이 창에서만 유지돼요.</p>
   </div>`;
 $('#memo').value=w.memo;
 $('#memo').oninput=e=>w.memo=e.target.value;
 $('#status').onchange=e=>{w.status=Number(e.target.value);updateRecord()};
 host.scrollTop=0;recordButtons();
}
function recordButtons(){
 const w=selected();if(!w)return;
 all('[data-action=favorite]').forEach(b=>{b.setAttribute('aria-pressed',w.favorite);b.title=b.ariaLabel=w.favorite?'쇼케이스에서 빼기':'쇼케이스에 추가'});
 all('[data-star]').forEach(b=>{b.classList.toggle('lit',Number(b.dataset.star)<=w.rating);b.setAttribute('aria-pressed',Number(b.dataset.star)===w.rating);b.title=b.ariaLabel+(Number(b.dataset.star)===w.rating?' · 다시 눌러 해제':'')});
}
function tiles(){
 results.classList.toggle('rows',state.list);
 results.innerHTML=visible.map(w=>`<button role="option" class="tile" data-id="${w.id}" aria-selected="${w.id===state.id}" tabindex="${w.id===state.id?0:-1}">
   ${art(w)}<span class="name"><b>${w.title}</b>${w.favorite?icon('heart'):''}</span>
   <span class="meta">${w.kind} · ${w.year}</span><span class="other">${w.by}</span><span class="other">${w.rating?'★ '+w.rating+'.0':'—'}</span></button>`).join('');
 $('#empty').hidden=visible.length>0;
 if(!visible.length){
  $('#empty h2').textContent=state.query?'검색 결과가 없어요':state.cat+' 작품이 없어요';
  $('#empty button').textContent=state.query?'검색어 지우기':'모든 작품 보기';
 }
}
function preview(){
 if(!state.viewer)return;
 const w=selected(),i=visible.indexOf(w);
 const haze=$('#haze');
 const previous=haze.lastElementChild;
 $('#big').innerHTML=art(w);
 haze.insertAdjacentHTML('beforeend',art(w));
 if(previous){
  previous.getAnimations().forEach(animation=>animation.finish());
  if(matchMedia('(prefers-reduced-motion:reduce)').matches)previous.remove();
  else{
   const transition=haze.lastElementChild.animate([{opacity:0},{opacity:1}],{duration:240,easing:'ease-out'});
   transition.onfinish=()=>previous.remove();
  }
 }
 $('#now').textContent=w.title;$('#pos').textContent=(i+1)+' / '+visible.length;
 $('#big').setAttribute('role','img');$('#big').ariaLabel=w.title+' 표지';
 $('[data-action=prev]').disabled=i<=0;$('[data-action=next]').disabled=i>=visible.length-1;
 $('#film').innerHTML=visible.map(v=>'<button data-item="'+v.id+'" aria-label="'+v.title+'" title="'+v.title+'" '+(v===w?'aria-current="true"':'')+'>'+art(v)+'</button>').join('');
 $('#film [aria-current]')?.scrollIntoView({block:'nearest',inline:'nearest'});
}
function render(){
 visible=currentWorks();
 if(!visible.includes(selected()))state.id=visible[0]?.id??-1;
 if(!visible.length)state.viewer=false;
 side();layout();tiles();inspector();preview();recordButtons();
}
function reveal(focus=false){
 const target=$('.tile[aria-selected=true]');
 if(!target||state.viewer)return;
 target.scrollIntoView({block:'nearest',inline:'nearest'});
 if(focus)target.focus({preventScroll:true});
}
function updateRecord(){
 const hadFocus=results.contains(document.activeElement);
 const w=selected(),i=visible.indexOf(w),sorted=currentWorks();
 if(!sorted.includes(w)){
  state.id=sorted[Math.min(i,sorted.length-1)]?.id??-1;
  render();if(hadFocus)reveal(true);return;
 }
 visible=sorted;side();tiles();recordButtons();
 if(state.viewer&&state.sort==='rating')preview();
 if(hadFocus||state.sort==='rating')reveal(hadFocus);
}
function select(id,focus=false){
 state.id=id;
 all('.tile').forEach(b=>{const on=Number(b.dataset.id)===id;b.setAttribute('aria-selected',on);b.tabIndex=on?0:-1});
 layout();inspector();preview();recordButtons();
 if(!state.viewer)reveal(focus);
}
function move(n){
 const i=visible.indexOf(selected())+n;
 if(visible[i])select(visible[i].id,true);
}
function openViewer(on){
 if(on&&!selected())return;
 if(state.viewer===on)return;
 if(on)state.viewerInfo=false;
 state.viewer=on;layout();inspector();preview();recordButtons();
 if(on)$('#closeView').focus({preventScroll:true});
 else reveal(true);
}
function search(s){
 if(state.viewer)openViewer(false);
 if(narrow())state.info=false;
 query.value=state.query=s;render();scroll.scrollTop=0;query.focus();
}
function changeSize(value){
 const size=$('#size');size.value=value;
 results.style.setProperty('--tile',[104,130,154,196,255][+size.value]+'px');
 $('#sizes button:first-child').disabled=+size.value===0;
 $('#sizes button:last-child').disabled=+size.value===4;
 reveal();
}
function action(type){
 if(type==='sidebar'){if(state.viewer)return;state.sidebar=!state.sidebar;if(innerWidth<=980&&state.sidebar)state.info=false;layout();reveal()}
 if(type==='theme'){state.dark=!state.dark;layout()}
 if(type==='info'){
  if(!selected())return;
  if(state.viewer)state.viewerInfo=!state.viewerInfo;
  else{state.info=!state.info;if(innerWidth<=980)state.sidebar=false}
  layout();inspector();reveal();
 }
 if(type==='help')$('#help').showModal();
 if(type==='favorite'&&selected()){selected().favorite=!selected().favorite;updateRecord()}
 if(type==='open')openViewer(!state.viewer);
 if(type==='prev')move(-1);if(type==='next')move(1);
}
$('#navigation').onclick=e=>{const b=e.target.closest('[data-cat]');if(b)navigate(b.dataset.cat)};
$('#back').onclick=()=>navigate(trail[--cursor],false);
$('#forward').onclick=()=>navigate(trail[++cursor],false);
$('#grid').onclick=()=>{state.list=false;layout();tiles();reveal()};
$('#list').onclick=()=>{state.list=true;layout();tiles();reveal()};
$('#size').oninput=e=>changeSize(e.target.value);
$('#sizes button:first-child').onclick=()=>changeSize(+$('#size').value-1);
$('#sizes button:last-child').onclick=()=>changeSize(+$('#size').value+1);
$('#sortMenu').addEventListener('beforetoggle',e=>{
 if(e.newState!=='open')return;
 const r=$('#sort').getBoundingClientRect();
 Object.assign($('#sortMenu').style,{left:Math.min(r.left,innerWidth-168)+'px',top:(r.bottom+7)+'px'});
});
$('#sortMenu').onclick=e=>{if(e.target.dataset.sort){state.sort=e.target.dataset.sort;$('#sortMenu').hidePopover();render();reveal()}};
$('#minimize').onclick=()=>{$('#window').hidden=true;$('#restore').hidden=false;$('#restore').focus()};
$('#restore').onclick=()=>{$('#window').hidden=false;$('#restore').hidden=true};
$('#maximize').onclick=()=>{document.documentElement.classList.toggle('max');reveal()};
$('#closeView').onclick=()=>openViewer(false);
$('#peek').onclick=()=>openViewer(true);
query.oninput=()=>search(query.value);
$('#clear').onclick=()=>search('');
$('#empty button').onclick=()=>state.query?search(''):navigate('모든 작품');
results.onclick=e=>{const b=e.target.closest('[data-id]');if(b)select(+b.dataset.id,true)};
results.ondblclick=e=>{if(e.target.closest('[data-id]'))openViewer(true)};
$('#film').onclick=e=>{const b=e.target.closest('[data-item]');if(b){select(+b.dataset.item);$('#film [aria-current]')?.focus({preventScroll:true})}};
document.addEventListener('click',e=>{
 const b=e.target.closest('button');if(!b)return;
 if(b.dataset.action)action(b.dataset.action);
 if(b.dataset.star){
  const n=+b.dataset.star;
  selected().rating=selected().rating===n?0:n;updateRecord();
 }
 if(b.dataset.tag){const tag=b.dataset.tag;if(state.viewer)openViewer(false);navigate('모든 작품');search(tag)}
});
document.addEventListener('keydown',e=>{
 if(e.isComposing||e.keyCode===229||$('#help').open||$('#sortMenu').matches(':popover-open')||$('#window').hidden)return;
 const k=e.key.toLowerCase();
 if((e.ctrlKey||e.metaKey)&&(k==='q'||k==='f')){
  e.preventDefault();if(state.viewer)openViewer(false);query.focus();query.select();return;
 }
 if(e.ctrlKey||e.altKey||e.metaKey)return;
 if(k==='escape'){
  if(e.target.matches('textarea,select')){e.target.blur();return}
  if(state.viewer)openViewer(false);
  else if(state.query)search('');
  else if(state.sidebar&&innerWidth<=980)action('sidebar');
  else if(narrow()&&state.info)action('info');
  else reveal(true);
  return;
 }
 if(e.target===query&&(k==='arrowdown'||k==='enter')&&selected()){e.preventDefault();reveal(true);return}
 if(e.target.matches('input,select,textarea,[contenteditable]'))return;
 if(k===' '||k==='enter'){
  if((k===' '&&state.viewer&&e.target===$('#closeView'))||e.target.closest('.tile')||e.target===document.body){
   e.preventDefault();if(!e.repeat)action('open');
  }
  return;
 }
 if(k.startsWith('arrow')&&selected()){
  e.preventDefault();
  const cols=state.viewer||state.list?1:getComputedStyle(results).gridTemplateColumns.split(' ').length;
  move({arrowleft:-1,arrowright:1,arrowup:-cols,arrowdown:cols}[k]);return;
 }
 const shortcut={i:'info',f:'favorite',s:'sidebar',d:'theme','?':'help'}[k];
 if(shortcut&&!e.repeat){e.preventDefault();action(shortcut)}
});
window.addEventListener('resize',()=>{if(innerWidth<=980)state.sidebar=false;layout();reveal()});
render();
