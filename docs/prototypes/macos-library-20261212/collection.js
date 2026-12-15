(()=>{
 'use strict';
 const {icon,btn,row,esc,cover,local}=LK;
 const refined=document.documentElement.hasAttribute('data-refined');
 const kinds={게임:'game',만화:'comic',영화:'film',AV:'video'};
 const states={게임:['미입력','하는 중','다 함','안 함'],만화:['미입력','모으는 중','다 모음'],영화:['미입력','보는 중','다 봄','안 봄'],AV:['미입력','안 봄','다 봄']};
 const sortLabels=['추가일','발매일','제목','내 별점'];
 const library=(local.works||LK.works).map(w=>{
   if(w.url)return {...w};
   const count=Number(w.format.match(/–(\d+)권/)?.[1]||0);
   return {...w,platform:w.kind==='게임'?w.format:'',added:'2026-12-'+String(12-w.id).padStart(2,'0'),
     volumes:Array.from({length:count},(_,n)=>({number:n+1,physical:n<count-1,digital:n===count-1&&w.status===2}))};
 });
 const releases=[['12월 11일',3,'공개'],['12월 12일',0,'8권 발매'],['12월 16일',10,'2권 발매'],['12월 18일',9,'발매'],['12월 24일',7,'3권 발매']];
 let scope='모든 작품',view='grid',sort='',ascending=false,group=false,picked=0,size=150,visible=[],detail=false;
 const current=()=>library.find(w=>w.id===picked);
 const match=(w,s)=>s==='모든 작품'||s===w.kind||s==='쇼케이스'&&w.favorite||s==='별점 4점 이상'&&w.rating>=4;
 const artFor=w=>w.url?`<img class="art co-cover" alt="" src="${esc(w.url)}">`:w.id<LK.works.length?cover(w.id):`<span class="art co-blank">${icon(kinds[w.kind])}</span>`;
 const action=(a,t,v='',cls='')=>`<button data-act="co-${a}" data-val="${esc(v)}" class="${cls}">${t}</button>`;
 const options=(a,values,val)=>`<select data-change="co-${a}" aria-label="${a==='status'?'상태':'소유 기기'}">${values.map(t=>`<option ${t===val?'selected':''}>${t}</option>`).join('')}</select>`;
 const marked=on=>on?icon('check'):'';
 const fav=w=>btn('co-fav','heart',w.favorite?'쇼케이스에서 빼기':'쇼케이스에 추가',w.id,w.favorite);
 function enter(target){
   scope=target||'모든 작품';segment=0;
   if(/^\d+$/.test(scope)){
     picked=Number(scope);scope='모든 작품';LK.info=true;
     queueMicrotask(focusItem);
   }else picked=-1;
   LK.query='';
 }
 function side(){
   function item(t,i){return row('co-scope',t,i,t,t===scope,library.filter(w=>match(w,t)).length)}
   return '<h2>보관함</h2>'+item('모든 작품','grid')+item('쇼케이스','heart')+item('별점 4점 이상','star')+
     '<h2>분류</h2>'+Object.entries(kinds).map(([t,i])=>item(t,i)).join('')+
     '<h2>둘러보기</h2>'+[['발매 캘린더','calendar'],['신간','comic'],['캐릭터','group'],['연결 점검','link']].map(([t,i])=>row('co-scope',t,i,t,scope===t)).join('');
 }
 function collection(){
   const q=LK.query.toLowerCase().trim();
   const found=library.filter(w=>match(w,scope)&&[w.kind,w.title,w.by,w.en,w.format,...w.tags].join(' ').toLowerCase().includes(q));
   const field={'추가일':'added','발매일':'year','제목':'title','내 별점':'rating'}[sort];
   if(field)found.sort((a,b)=>(ascending?1:-1)*String(a[field]||'').localeCompare(String(b[field]||''),'ko',{numeric:true}));
   return found;
 }
 function tile(w){
   const sub=[w.kind,w.year,refined&&w.kind==='만화'?w.format:''].filter(Boolean).join(' · ');
   return `<button class="tile" data-act="co-pick" data-open="co-detail" data-context="co-options" data-val="${w.id}" title="${esc(w.title)}" aria-selected="${w.id===picked}">
     ${artFor(w)}<span class="name"><b>${esc(w.title)}</b>${w.favorite?icon('heart'):''}</span>
     <span class="meta">${esc(sub)}</span><span class="other">${esc(w.by)}</span><span class="other">${'★'.repeat(w.rating)}</span></button>`;
 }
 function shelf(){
   const groups=new Map();
   for(const w of visible){
     const label=!group?'':scope==='게임'?(w.platform||'기기 미입력'):scope==='영화'?(w.by||'감독 미입력'):w.year?w.year+'년':'연도 미입력';
     if(!groups.has(label))groups.set(label,[]);
     groups.get(label).push(w);
   }
   const layout=[...groups].map(([k,v])=>(k?'<h3 class="co-heading">'+esc(k)+'</h3>':'')+
     `<div class="co-shelf ${view}" style="--tile:${size}px">${v.map(tile).join('')}</div>`).join('');
   if(scope==='AV')return '<div class="co-tabs">'+action('av','배우','','soft')+action('av','수신함','','soft')+'</div>'+layout+(layout?'':empty());
   return layout||empty();
 }
 function empty(){
   return `<div id="empty">${icon('books')}<h2>${LK.query?'검색 결과가 없어요':'표시할 작품이 없어요'}</h2>${LK.query?action('reset','검색어 지우기'):action('add','작품 추가','직접 입력')}</div>`;
 }
 function totals(w){
   const vols=w.volumes||[];
   const count=vols.filter(v=>v.digital||v.physical).length;
   return vols.length?(count||w.recorded?count+' / '+vols.length+'권':'소장 미입력'):'권 정보 없음';
 }
 function record(w){
   const date=String(w.added||'').slice(0,10).replaceAll('-','. ');
   return `<section class="metaSection co-fields"><h3>내 기록${action('edit',icon('edit')+'편집',w.id,'textlink')}</h3>
     <dl><dt>들인 날</dt><dd>${esc(date)||'미입력'}</dd><dt>상태</dt><dd>${options('status',states[w.kind],states[w.kind][w.status])}</dd>
     <dt>내 별점</dt><dd class="stars">${[1,2,3,4,5].map(n=>`<button aria-label="${n}점" data-act="co-rate" data-val="${n}" class="${w.rating>=n?'lit':''}">★</button>`).join('')}</dd>
     ${w.kind==='게임'?'<dt>소유 기기</dt><dd>'+options('platform',['미입력','Switch','Switch 2','PS4','PS5','PC'],w.platform)+'</dd>':''}
     ${w.kind==='만화'?'<dt>소장 권수</dt><dd>'+action('detail',totals(w)+icon('right'),w.id,'textlink')+'</dd>':''}</dl></section>
     ${w.tags.length?`<div class="chips">${w.tags.map(t=>action('tag',esc(t),t)).join('')}</div>`:''}
     <section class="metaSection"><h3>메모</h3><textarea id="memo" data-input="co-memo" aria-label="작품 메모" placeholder="메모 추가" rows="3">${esc(w.memo)}</textarea></section>`;
 }
 function volumeStrip(w,offset=0){
   const list=w.volumes;
   if(!list?.length)return '';
   const first=Math.max(0,Math.min(offset,Math.floor((list.length-1)/4)*4));
   const labels=['이전 권','다음 권'];
   const arrows=list.length>4?[-1,1].map((d,i)=>{
     const disabled=i?first+4>=list.length:first===0;
     return `<button data-act="co-strip" data-val="${first+4*d}" aria-label="${labels[i]}" title="${labels[i]}" ${disabled?'disabled':''}>${icon(i?'right':'left')}</button>`;
   }).join(''):'';
   const thumbs=list.slice(first,first+4).map((v,i)=>{
     const owned=[v.physical&&'종이책',v.digital&&'전자책'].filter(Boolean).join(' · ');
     const name=esc(v.number)+'권';
     return `<button data-act="co-volume" data-val="${first+i}" title="${name} 표지 보기${owned?' · '+owned:''}">
       ${v.url?artFor(v):'<span class="art co-paper">'+icon('comic')+'</span>'}
       <span>${owned?icon('check'):''}${name}</span></button>`;
   }).join('');
   return `<section class="co-strip">
      <div><h3>권별 표지</h3><span>${esc(list[0].number)}–${esc(list.at(-1).number)}권</span>${arrows}</div>
      <div>${thumbs}</div>
    </section>`;
 }
 function workSummary(w){
   const facts=[w.kind,w.year,w.kind!=='만화'&&w.format].filter(Boolean);
   return `<div class="co-summary">
     <div class="co-label">${icon(kinds[w.kind])}${esc(facts.join(' · '))}</div>
     <div class="co-identity"><h2>${esc(w.title)}</h2>${fav(w)}</div>
     ${w.by?'<p>'+esc(w.by)+'</p>':''}
     <div class="co-open">${action('detail','상세 보기',w.id,'primary')}
       ${btn('co-preview','eye','표지 훑어보기 (Space)')}</div></div>
     ${volumeStrip(w)}${record(w)}`;
 }
 function inspector(w){
   if(!w)return '';
   if(refined)return workSummary(w);
   return `<div class="intro co-intro"><button class="co-thumb" data-act="co-preview" title="표지 훑어보기">${artFor(w)}</button>
     <h2>${esc(w.title)}</h2><p class="by">${esc([w.by,w.year].filter(Boolean).join(' · '))}</p></div>
     <div class="actions">${action('detail',icon('books')+'상세 보기',w.id)}${fav(w)}</div>${record(w)}`;
 }
 function volume(w,v,i){
   return `<article><button data-act="co-volume" data-val="${i}" aria-label="${esc(v.number)}권 표지 확대">${v.url?artFor(v):artFor(w)}</button>
      <b>${esc(v.number)}권</b><div>${['종이책','전자책'].map((t,j)=>`<button data-act="co-own" data-val="${i}-${j}" aria-pressed="${!!v[j?'digital':'physical']}">${t}</button>`).join('')}</div></article>`;
 }
 function showDetail(){
   const w=current(),i=visible.indexOf(w);
   if(!w)return;
   const y=$('.co-detail')?.scrollTop||0;
   detail=true;
   LK.overlay(`<div class="co-detail"><div class="co-bar"><button class="capsule" aria-label="목록으로" data-act="co-back">${icon('left')}목록으로</button>
     <strong>${refined?esc(scope)+' · '+(i+1)+' / '+visible.length:esc(w.title)}</strong><div class="capsule">${fav(w)}${btn('co-move','left','이전 작품',-1)}${btn('co-move','right','다음 작품',1)}</div></div>
     <div class="co-focus"><div class="co-glow">${artFor(w)}</div>
       <button data-act="co-preview" title="표지 확대" class="co-hero">${artFor(w)}</button>
       <section class="co-main"><p>${esc([w.kind,w.year].filter(Boolean).join(' · '))}</p><h1>${esc(w.title)}</h1><p>${esc(w.by)}</p>
       <div>${esc(w.format)}</div>${action('preview',icon('eye')+'표지 훑어보기','','soft')}</section>
       <aside>${record(w)}</aside>
     </div>
     ${w.kind==='만화'&&w.volumes?.length?`<section class="co-vol"><h2>권별 소장 <small>${totals(w)}</small></h2><div>${w.volumes.map((v,j)=>volume(w,v,j)).join('')}</div></section>`:''}
     </div>`);
   all('[data-act="co-move"]').forEach(b=>b.disabled=!visible[i+Number(b.dataset.val)]);
   $('.co-detail').scrollTop=y;
 }
 function update(){
   if(detail)showDetail();else LK.draw();
 }
 function focusItem(){
   $('.co-shelf [aria-selected=true]')?.scrollIntoView({block:'nearest'});
 }
 function leave(){
   detail=false;LK.overlay('');LK.draw();focusItem();
 }
 function showPreview(volumeIndex){
   const w=current(),vols=volumeIndex!==undefined;
   const list=vols?w.volumes.map(v=>({art:v.url?artFor(v):artFor(w),title:w.title+' '+v.number+'권',subtitle:'만화'})):
     visible.map(v=>({title:v.title,art:artFor(v),subtitle:v.kind}));
   LK.preview(list,vols?volumeIndex:visible.indexOf(w),i=>{
     if(!vols)picked=visible[i].id;
     update();if(!detail)focusItem();
   });
 }
 function sample(id){
   const w=LK.works[id];
   if(w)LK.preview([{title:w.title,art:cover(id),subtitle:'홈 · 발매 일정'}],0,()=>{});
 }
 let segment=0;
 function special(){
   const query=LK.query.trim().toLowerCase();
   const heading=t=>'<h2>'+t+'</h2>';
   const tabs=labels=>'<div class="co-tabs">'+labels.map((t,i)=>action('segment',t,i,segment===i?'primary':'soft')).join('')+'</div>';
   const matches=w=>w.title.toLowerCase().includes(query);
   if(scope==='발매 캘린더'||scope==='신간'){
     const comics=scope==='신간';
     const items=releases.filter(([,id])=>(LK.works[id].kind==='만화')===comics&&matches(LK.works[id])&&(!segment||id!==3&&id!==7));
     return tabs(comics?['한국 정발','일본']:['발매 예정','관심 목록'])+heading('2026년 12월')+(items.map(([d,id,t])=>`<button class="co-release" data-act="co-release" data-val="${id}"><time>${d}</time>${cover(id)}<b>${LK.works[id].title}</b><span>${t}</span>${icon('right')}</button>`).join('')||empty());
   }
   if(scope==='캐릭터'){
     const names=local.works?['라이오스','링크','요츠바','마키세 크리스']:['마리','아키라','하루','유키'];
     return heading('캐릭터')+names.map((t,i)=>t.includes(query)?action('locate',icon('person')+'<b>'+t+'</b><span>'+esc(library[i].title)+'</span>'+icon('right'),library[i].id,'co-release'):'').join('');
   }
   return tabs(['미연결','일부 권','제외'])+heading('Kakao 연결 점검')+
     (library.filter(w=>w.kind==='만화').filter((w,i)=>i%2===segment&&matches(w)).map(w=>action('locate',artFor(w)+'<b>'+esc(w.title)+'</b><span>'+esc(w.by)+'</span>'+icon('right'),w.id,'co-release')).join('')||'<p>점검할 작품이 없어요.</p>');
 }
 function render(){
   const other=['발매 캘린더','신간','캐릭터','연결 점검'].includes(scope);
   visible=collection();
   if(!visible.some(w=>w.id===picked))picked=visible[0]?.id??-1;
   const tools=`<div class="capsule">${btn('co-view','grid','격자','grid',view==='grid')}${btn('co-view','books','책장','bookshelf',view==='bookshelf')}${btn('co-view','list','목록','rows',view==='rows')}</div>
     <div class="capsule">${btn('co-sort','sort','정렬 및 그룹')}${btn('co-new','plus','새 컬렉션')}</div>`;
   return {title:scope,subtitle:other?'컬렉션 · 예시':visible.length+'개 작품',side:side(),placeholder:'작품, 작가, 장르 검색',
     tools:other?'':tools, body:other?'<section class="co-special">'+special()+'</section>':shelf(),
     inspector:other?'':inspector(current()),
     footer:other||!visible.length?'':`${action('preview',icon('eye')+'훑어보기 <kbd>Space</kbd>')}<span id="selection">${esc(current().title)}</span>
       <div id="sizes">${btn('co-zoom','minus','표지 작게',-15)}<input id="size" type="range" min="105" max="240" step="15" data-input="co-size" value="${size}" aria-label="표지 크기">${btn('co-zoom','plus','표지 크게',15)}</div>`};
 }
 function edit(w,via='직접 입력'){
   const type=({IGDB:'게임',MangaDex:'만화',TMDB:'영화'})[via]||w?.kind||(kinds[scope]?scope:'게임');
   LK.dialog(w?'작품 편집':'새 컬렉션 · '+via,`<form class="fields" id="co-form">
     <label>작품명<input required maxlength="120" name="title" value="${esc(w?.title)}" placeholder="작품명"></label>
     <label>분류<select name="kind" ${w?'disabled':''}>${Object.keys(kinds).map(t=>`<option ${type===t?'selected':''}>${t}</option>`).join('')}</select></label>
     <label>작가 · 제작사 · 감독<input name="by" maxlength="100" value="${esc(w?.by)}"></label>
     <label>발매 연도<input type="number" name="year" min="1000" max="9999" value="${esc(w?.year)}"></label>
     ${via==='직접 입력'?'':'<p>외부 검색 없이 입력한 정보로 미리 봐요.</p>'}
     <button class="primary">${w?'변경 사항 적용':'추가'}</button></form>`);
   const form=$('#co-form');
   form.elements.title.focus();
   form.onsubmit=e=>{
     e.preventDefault();
     const v=Object.fromEntries(new FormData(form));if(!v.title.trim())return;
     if(w)Object.assign(w,v);
     else{
       picked=library.length;scope=v.kind;LK.query='';
       library.push({...v,id:picked,en:'',format:'',favorite:false,rating:0,status:0,tags:[],volumes:[],memo:'',added:'2026-12-12'});
     }
     LK.close();update();focusItem();
   };
 }
 function click(a,v,e,el){
   const w=current();
   switch(a){
     case 'co-scope':enter(v);LK.draw(true);return;
     case 'co-reset':LK.query='';LK.draw(true);return;
     case 'co-pick':
       picked=+v;
       all('.co-shelf .tile').forEach(b=>b.setAttribute('aria-selected',b.dataset.val===v));
       $('#selection').textContent=current().title;
       $('#inspector').innerHTML=inspector(current());$('#inspector').scrollTop=0;
       el.blur();return;
     case 'co-locate':scope='모든 작품';picked=+v;LK.query='';LK.info=true;LK.draw();focusItem();return;
     case 'co-release':if(local.works)sample(+v);else click('co-locate',v);return;
     case 'co-segment':segment=+v;LK.draw();return;
     case 'co-tag':if(detail)leave();scope='모든 작품';LK.query=v;LK.draw(true);return;
     case 'co-options':return LK.menu(el,action('detail',icon('books')+'상세 보기',v)+action('fav',icon('heart')+(library[+v].favorite?'쇼케이스에서 빼기':'쇼케이스에 추가'),v)+action('edit',icon('edit')+'작품 편집',v));
     case 'co-view':view=v;LK.draw();focusItem();return;
     case 'co-sort':return LK.menu(el,'<h3>정렬</h3>'+sortLabels.map(t=>action('order',t+marked(sort===t),t)).join('')+'<hr>'+action('reverse',icon('sort')+(ascending?'오름차순':'내림차순'))+'<hr>'+action('group',(scope==='게임'?'기기':scope==='영화'?'감독':'연도')+'별로 묶기'+marked(group)));
     case 'co-order':sort=v;ascending=v==='제목';LK.draw(true);return;
     case 'co-reverse':if(!sort)sort='추가일';ascending=!ascending;LK.draw(true);return;
     case 'co-group':group=!group;LK.draw(true);return;
     case 'co-new':return LK.menu(el,[['IGDB','게임'],['MangaDex','만화'],['TMDB','영화']].map(([p,t])=>action('add',icon(kinds[t])+p+'에서 '+t+' 추가',p)).join('')+'<hr>'+action('add',icon('edit')+'직접 입력','직접 입력'));
     case 'co-add':return edit(null,v);
     case 'co-av':return LK.toast('이 시안에는 AV 자료가 없어요.');
     case 'co-edit':return edit(library[+v]);
     case 'co-fav':library[+v].favorite=!library[+v].favorite;break;
     case 'co-preview':return showPreview();
     case 'co-detail':if(detail){$('.co-vol')?.scrollIntoView();return}picked=+v;return showDetail();
     case 'co-back':return leave();
     case 'co-rate':w.rating=w.rating===+v?0:+v;break;
     case 'co-zoom':size=Math.max(105,Math.min(240,size+Number(v)));break;
     case 'co-move':{
       const next=visible[visible.indexOf(w)+Number(v)];
       if(next){picked=next.id;$('.co-detail').scrollTop=0}break;
     }
     case 'co-volume':return showPreview(+v);
     case 'co-strip':{
       const prev=el===document.querySelector('[data-act=co-strip]');
       $('.co-strip').outerHTML=volumeStrip(w,+v);
       if(e.detail===0){
         const arrows=all('[data-act=co-strip]');
         (arrows[prev?0:1]?.disabled?arrows[prev?1:0]:arrows[prev?0:1])?.focus({preventScroll:true});
       }
       return;
     }
     case 'co-own':{
       const [i,j]=v.split('-'),k=+j?'digital':'physical';
       w.volumes[i][k]=!w.volumes[i][k];w.recorded=true;break;
     }
     default:return;
   }
   update();
 }
 function key(e){
   if(e.ctrlKey||e.metaKey||e.altKey||!current())return false;
   if(e.target.closest?.('button')&&[' ','Enter'].includes(e.key)){
     if(!refined||!e.target.matches('.tile'))return false;
     picked=Number(e.target.dataset.val);
   }
   const k=e.key.toLowerCase();
   if(k===' ')showPreview();
   else if(k==='escape'&&detail)leave();
   else if(k==='enter'&&!detail)showDetail();
   else if(k==='f')click('co-fav',picked);
   else if(k==='arrowleft'||k==='arrowright'||!detail&&['arrowdown','arrowup'].includes(k)){
     const cols=view==='rows'?1:getComputedStyle($('.co-shelf [aria-selected=true]').parentElement).gridTemplateColumns.split(' ').length;
     const delta={arrowleft:-1,arrowright:1,arrowdown:cols,arrowup:-cols}[k];
     if(detail)click('co-move',delta);
     else{
       const next=visible[visible.indexOf(current())+delta];
       if(next){picked=next.id;LK.draw();focusItem()}
     }
   }else return false;
   return true;
 }
 LK.pages.collection={render,click,key,enter,context:click,results:()=>library,
   change(a,v){
     const w=current();
     if(a==='co-status')w.status=states[w.kind].indexOf(v);
     if(a==='co-platform')w.platform=v==='미입력'?'':v;
   },
   input(a,v){
     if(a==='co-memo')current().memo=v;
     if(a==='co-size'){size=+v;all('.co-shelf').forEach(el=>el.style.setProperty('--tile',size+'px'))}
   }};
})();
