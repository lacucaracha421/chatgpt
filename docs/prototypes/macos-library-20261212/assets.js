(() => {
  const {btn,icon,esc,row,works,pic,cover} = LK;
  const refined=document.documentElement.hasAttribute('data-refined');
  const names = ['여름의 정거장','붉은 우산','라일락 정원','푸른 궤도','숲의 기억','오후의 빛','야간 드라이브','북쪽의 겨울','결승선까지','보랏빛 성','낮잠과 레코드','저녁 바다','고래의 노래','등불 축제','초여름의 들판','오늘의 플레이리스트'];
  const folders = ['일러스트','컨셉 아트','배경화면'];
  const albums = ['마음에 들어요','여름의 빛','색감 참고'];
  const durations = {4:42,7:135,13:68,17:24,21:192,24:55};
  const files = [0,1,21,2,3, 17,4,5,25,6, 7,18,8,9,16, 10,23,11,24,12, 20,13,19,14,15, 22,26,27].map((n,id) => {
    const w = works[n>=16?n-16:n%12];
    return {id,n,title:n<16 ? names[n] : w.title, artist:w.by, handle:'@'+w.en.toLowerCase(), tags:[...w.tags,n>=16?'표지':[1,2,8,11,13,15].includes(n)?'인물':'풍경'],
      folder:id%6===5?'미분류':folders[n%3], albums:id%4===0?[albums[1]]:n%5===0?[albums[2]]:[],
      fav:[0,3,6,8,13,17,21,24].includes(id), day:id<15?12:11,
      ratio:n>=16 ? .75:[1.5,.95,1.13,1.5,.91,1.5,1.2,1.5][n%8],
      duration:durations[id]||0};
  });
  const local = LK.local?.assets;
  if(local?.length) {
    files.forEach(f=>{
      const source=local[f.n];
      if(!source)return;
      f.title=source.title||'이름 없음';
      f.artist=source.artist||'작가 미상';
      f.handle=source.handle||'';
      f.tags=[...(source.tags||[])];
      f.duration=0;
      f.fav=!!source.favorite;
      f.srcRatio=source.width/source.height||1;
      f.ratio=Math.min(1.8,Math.max(.6,f.srcRatio));
    });
    for(const [n,duration] of [[3,32],[6,84]]){
      const w=works[n];
      files.push({id:files.length,n,videoSample:true,duration,day:11,title:w.title,artist:w.by,handle:'',tags:w.tags.slice(),
        folder:folders[0],albums:[],fav:false,ratio:1.5,srcRatio:1.5});
    }
  }
  const sorts = ['최신순','오래된순','좋아요순','랜덤'];
  let scope='전체', media='전체', sort=0, cols=5, dates=true, waterfall=false, privacy=false;
  let focus=0, anchor=0, selected=new Set(), visible=[], reviewed=false, filter='', customList=[];
  const minutes = d => Math.floor(d/60)+':'+String(d%60).padStart(2,'0');
  const art = f => f.videoSample ? LK.scene(f.n) : !local?.length && f.n>=16 ? cover(f.n-16) : pic(f.n);
  const thumb = f => '<span class="as-img" style="--src:'+(f.srcRatio||(f.n>=16 ? .75:1.5))+'">'+(privacy ? icon('lock') : art(f))+'</span>';
  const action = (a,v,label,cls='') => `<button class="${cls}" data-act="as-${a}" data-val="${esc(String(v))}">${label}</button>`;
  const tool = (a,i,t,v='',active=false) => btn('as-'+a,i,t,String(v),active);
  const fileName = f => esc(f.title)+(local?.length?'':f.duration?'.mp4':'.jpg');
  const is = (f,key) => {
    if(key==='휴지통') return f.trash;
    if(f.trash) return false;
    if(key==='마음에 들어요') return f.fav;
    if(key==='쇼츠') return f.duration && f.duration<=60;
    if(key==='영상') return f.duration;
    if(key==='이미지') return !f.duration;
    if(key==='유사 이미지') return !reviewed && (f.id===0 || f.n===16);
    if(key==='비교') return customList.includes(f.id);
    return ['전체','작가'].includes(key) || f.artist===key || f.folder===key || f.albums.includes(key);
  };
  function list() {
    const q = LK.query.trim().toLowerCase();
    const entries = files.filter(f => is(f,scope) && (media==='전체'||(media==='영상')===!!f.duration) && (!filter || f.tags.includes(filter)) &&
      [f.title,f.artist,f.handle,f.folder,...f.tags].join(' ').toLowerCase().includes(q));
    return entries.sort((a,b)=>sort===3 ? a.rand-b.rand : sort===2 ? Number(b.fav)-Number(a.fav) || a.id-b.id :
      sort===1 ? a.day-b.day || b.id-a.id : b.day-a.day || a.id-b.id);
  }
  function enter(target) {
    scope=target || '전체'; media='전체'; filter=''; selected.clear(); LK.query='';
    focus=anchor=list()[0]?.id;
  }
  function go(target) { enter(target); LK.draw(true); }
  function sidebar() {
    const place=(key,i)=>row('as-go',key,i,key,scope===key,String(files.filter(f=>is(f,key)).length));
    const heading=(label,type)=>`<h2 class="as-heading">${label}${tool('new','plus','새 '+label,type)}</h2>`;
    return '<h2>보관함</h2>'+place('전체','grid')+row('as-go','작가','person','작가',scope==='작가',String(new Set(files.filter(f=>!f.trash).map(f=>f.artist)).size))+
      place('미분류','folder')+place('영상','video')+place('유사 이미지','group')+
      heading('폴더','folder')+folders.map(k=>place(k,'folder')).join('')+
      heading('앨범','album')+albums.map((k,i)=>place(k,i?'album':'heart')).join('')+'<div class="as-rule"></div>'+place('휴지통','trash');
  }
  const targets = () => selected.size ? [...selected] : focus==null ? [] : [focus];
  function tile(f) {
    return `<div class="as-card" draggable="${scope!=='휴지통'}" style="--ratio:${f.ratio}" data-val="${f.id}" data-act="as-select" data-open="as-open" data-context="as-context" role="option" aria-label="${fileName(f)}" tabindex="${focus===f.id?0:-1}" aria-selected="${selected.has(f.id)}" data-current="${focus===f.id}">
      ${thumb(f)}${f.duration?`<span class="as-time">${icon('play')}${minutes(f.duration)}</span>`:''}
      <span class="as-love">${tool('fav','heart','좋아요',f.id,f.fav)}</span>
      ${!privacy?'<span class="as-glass">'+tool('open','zoom','빠른 확대 미리보기',f.id)+'</span>':''}
      <span class="as-check">${icon('check')}</span></div>`;
  }
  function grid(group) {
    if(waterfall) return `<div class="as-falls" style="--cols:${cols}">${group.map(tile).join('')}</div>`;
    let out='', rem=group.length;
    const lines=Math.ceil(rem/cols);
    for(let i=lines;i;i--) {
      const n=Math.ceil(rem/i), slice=group.slice(group.length-rem,group.length-rem+n);
      out+=`<div class="as-line" style="width:${lines===1?Math.min(100,100*n/cols):100}%">${slice.map(tile).join('')}</div>`;
      rem-=n;
    }
    return out;
  }
  function content() {
    const flags = [filter && '#'+filter, media!=='전체' && media, sort && sorts[sort]].filter(Boolean);
    const chips=flags.length?`<div class="as-flags">${action('reset','',esc(flags.join(' · '))+icon('close'),'soft')}</div>`:'';
    if(!visible.length) return chips+`<div class="as-empty">${icon(scope==='휴지통'?'trash':'image')}<h2>${LK.query||filter?'검색 결과 없음':scope==='유사 이미지'?'검토 완료':'자산 없음'}</h2>${action('all','','전체 보기','textlink')}</div>`;
    if(scope==='작가') {
      const artists=[...new Set(visible.map(f=>f.artist))];
      return chips+'<div class="as-artists">'+artists.map(name=>{
        const set=visible.filter(f=>f.artist===name);
        return action('go',name,`<span class="as-collage">${set.slice(0,2).map(f=>'<span>'+thumb(f)+'</span>').join('')}</span><strong>${esc(name)}</strong><small>${set.length}장</small>`);
      }).join('')+'</div>';
    }
    const compare=['유사 이미지','비교'].includes(scope);
    const groups=dates && sort<2 && !compare && !LK.query ? [...new Set(visible.map(f=>f.day))] : [0];
    return chips+`<div class="as-gallery" role="listbox" aria-label="에셋" aria-multiselectable="true">${groups.map(day=>{
      const set=visible.filter(f=>!day||day===f.day);
      const heading=day?`2026년 12월 ${day}일`:compare?'나란히 보기':LK.query?'검색 결과':'모든 항목';
      return `<section><div class="as-date"><h2>${heading}</h2><span>${set.length}개</span>${action('group',day,'선택','textlink')}</div>${compare?'<div class="as-compare">'+set.map(tile).join('')+'</div>':grid(set)}</section>`;
    }).join('')}</div>`;
  }
  function inspector() {
    if(scope==='작가') return '<div class="as-empty">'+icon('person')+'<h2>작가</h2><p>작가를 고르면 모은 그림을 볼 수 있어요.</p></div>';
    const f=files[targets()[0]];
    if(!f) return '<div class="as-empty">선택한 자산이 없습니다.</div>';
    if(selected.size>1) return `<div class="as-summary"><div class="as-compare">${targets().slice(0,4).map(id=>'<span>'+thumb(files[id])+'</span>').join('')}</div>
      <h2>${selected.size}개 선택</h2>${options()}</div>`;
    const known=f.artist!=='작가 미상';
    const siblings=files.filter(x=>x.id!==f.id && !x.trash && (known?x.artist===f.artist:x.tags.some(t=>f.tags.includes(t)))).slice(0,4);
    return `<div class="as-info">
      ${action('open',f.id,thumb(f)+'<span class="as-sr">감상 화면으로 열기</span>','as-hero')}
      <div class="intro"><h2>${esc(f.title)}</h2><p class="by">${action('go',f.artist,esc(f.artist),'textlink')}${f.handle?' · '+esc(f.handle):''}</p></div>
      <div class="actions">${action('open',f.id,icon(f.duration?'play':'eye')+'감상')}${tool('fav','heart','좋아요',f.id,f.fav)}</div>
      <div class="as-label">기록${tool('edit','edit','출처 정보 편집')}</div>
      <dl><dt>파일</dt><dd>${fileName(f)}</dd><dt>가져옴</dt><dd>2026. 12. ${f.day}.</dd>
        <dt>폴더</dt><dd>${action('go',f.folder,esc(f.folder),'textlink')}</dd>
        <dt>종류</dt><dd>${f.duration?'영상 · '+minutes(f.duration):'이미지'}</dd>
        <dt>작가</dt><dd>${known?action('go',f.artist,'작가 페이지 '+icon('right'),'textlink'):action('assign','artist','작가 지정 '+icon('right'),'textlink')}</dd></dl>
      <div class="as-label">태그${tool('tag','plus','태그 추가')}</div>
      <div class="chips">${f.tags.map(t=>action('tagged',t,esc(t))).join('')}</div>
      ${siblings.length?'<div class="as-label">'+(known?'같은 작가':'태그가 비슷한 그림')+'</div><div class="as-related">'+siblings.map(x=>action('open',x.id,thumb(x)+'<span class="as-sr">'+esc(x.title)+'</span>')).join('')+'</div>':''}
      <div class="as-tail">${action('menu','',icon('more')+'추가 작업','soft')}</div></div>`;
  }
  function footer() {
    if(scope==='작가') return '<span>작가별로 보기</span>'+action('all','','전체 보기','textlink');
    const choose=selected.size;
    const buttons=scope==='휴지통'?action('trash','restore','복원','textlink'):scope==='유사 이미지'?action('keep','','둘 다 유지','textlink'):choose?
      (refined?action('assign','album',icon('album')+'앨범에 추가')+action('assign','folder',icon('folder')+'폴더로 이동')+action('assign','character',icon('person')+'캐릭터 지정'):tool('assign','person','캐릭터 지정','character')+tool('assign','album','앨범에 추가','album'))+tool('menu','more','선택 항목 메뉴')+tool('clear','close','선택 해제'):
      action('open',focus,icon('eye')+'감상 <kbd>Enter</kbd>');
    return `<span class="as-buttons">${visible.length ? buttons:''}</span><span aria-live="polite">${choose?choose+'개 선택':visible.length+'개 항목'}</span>
      <div class="as-size">${tool('zoom','minus','작게','1')}<input type="range" aria-label="썸네일 크기" min="1" max="5" value="${7-cols}" data-input="as-size">${tool('zoom','plus','크게','-1')}</div>`;
  }
  function render() {
    visible=list();
    selected=new Set([...selected].filter(id=>visible.some(f=>f.id===id)));
    if(!visible.some(f=>f.id===focus)) focus=anchor=visible[0]?.id;
    const tools='<div class="capsule">'+['전체','이미지','영상'].map(v=>`<button class="as-type" aria-pressed="${media===v}" data-act="as-type" data-val="${v}">${v}</button>`).join('')+'</div><div class="capsule">'+tool('view','filter','보기')+tool('add','plus','파일 가져오기')+'</div>';
    return {title:scope==='전체'?'모든 에셋':scope, subtitle:scope==='작가'?new Set(visible.map(f=>f.artist)).size+'명':visible.length+'개 항목'+(local&&!refined?' · 시연용 분류':''),
      tools,side:sidebar(),body:content(),inspector:inspector(),footer:footer(),placeholder:'에셋 검색'};
  }
  const $ = selector=>document.querySelector(selector);
  function sync() {
    document.querySelectorAll('.as-card').forEach(card=>{
      const id=+card.dataset.val;
      card.dataset.current=focus===id;
      card.tabIndex=focus===id?0:-1;
      card.setAttribute('aria-selected',selected.has(id));
    });
    if($('#inspector')) $('#inspector').innerHTML=inspector();
    if($('#stage footer')) $('#stage footer').innerHTML=footer();
  }
  function pick(id,e={}) {
    if(!visible.some(f=>f.id===id)) return;
    const toggle=e.ctrlKey||e.metaKey;
    if(e.shiftKey) {
      const pos=n=>visible.findIndex(f=>f.id===n);
      const a=Math.max(0,pos(anchor)), b=pos(id);
      if(!toggle) selected.clear();
      visible.slice(Math.min(a,b),Math.max(a,b)+1).forEach(f=>selected.add(f.id));
    } else {
      anchor=id;
      if(toggle) selected.has(id)?selected.delete(id):selected.add(id);
      else selected.clear();
    }
    focus=id;
    sync();
    const el=$('.as-card[data-current=true]');
    el?.focus({preventScroll:true});
    el?.scrollIntoView({block:'nearest'});
  }
  function open(id) {
    if(privacy) return LK.toast('비공개 모드를 해제하면 볼 수 있어요');
    const pool=visible.some(f=>f.id===id)?visible:[files[id]];
    LK.preview(pool.map(f=>({title:f.title,art:art(f),subtitle:f.artist+(f.duration?' · '+minutes(f.duration):'')})),
      pool.findIndex(f=>f.id===id), i=>{
        const f=pool[i];
        if(!visible.includes(f)) { enter(f.artist); LK.draw(true); }
        LK.draw();pick(f.id);
      },i=>tool('love','heart','좋아요 (F)',pool[i].id,pool[i].fav));
  }
  function options() {
    if(scope==='휴지통') return action('trash','restore',icon('refresh')+'복원');
    const targetsNow=targets().map(id=>files[id]);
    const assign=(k,i,t)=>action('assign',k,icon(i)+t);
    return (targetsNow.length>1 && targetsNow.every(f=>f.duration)?action('compare','',icon('video')+'선택한 영상 비교'):'')+
      assign('album','album','앨범에 추가')+(albums.includes(scope)?action('remove','',icon('minus')+'이 앨범에서 빼기'):'')+
      assign('folder','folder','폴더로 이동')+assign('artist','person','작가 지정')+assign('character','group','캐릭터 지정')+
      action('tag','',icon('tag')+'태그 추가')+action('trash','',icon('trash')+'휴지통으로');
  }
  function viewMenu(el) {
    const toggle=(label,key,on)=>action('viewset',key, (on?icon('check'):'<i class="as-indent"></i>')+label);
    LK.menu(el,'<h3>배치</h3>'+toggle('같은 높이','rows',!waterfall)+toggle('폭포수','falls',waterfall)+
      '<hr><h3>정렬</h3>'+sorts.map((s,i)=>toggle(sort===3 && i===3?'다시 섞기':s,i,sort===i)).join('')+'<hr>'+
      toggle('날짜 구분','dates',dates)+toggle('비공개 모드','private',privacy));
  }
  const labels={folder:'폴더',album:'앨범',artist:'작가',character:'캐릭터'};
  function promptFor(k,mode) {
    const items=k==='folder'?folders:k==='album'?albums:k==='artist'?[...new Set(files.map(f=>f.artist))]:['하루','소라','유키','기타'];
    const suggested=mode==='assign'?items.map(v=>`<option>${esc(v)}</option>`).join(''):'';
    const name=mode==='new'?'새 '+labels[k]:mode==='edit'?'출처 정보 편집':mode==='tag'?'태그 추가':labels[k]+({folder:'로 이동',album:'에 추가'}[k]||' 지정');
    const field=(id,text,value='')=>`<input id="as-${id}" aria-label="${text}" placeholder="${text}" value="${esc(value)}" maxlength="36">`;
    const form=mode==='edit'?field('value','제작자 이름',files[targets()[0]].artist)+field('handle','계정명',files[targets()[0]].handle):
      suggested && ['folder','album'].includes(k)?`<select id="as-value" aria-label="${labels[k]}">${suggested}</select>`:
      field('value','이름').replace('<input','<input list="as-list"')+'<datalist id="as-list">'+suggested+'</datalist>';
    LK.dialog(name,`<div class="fields">${form}${k==='character'?'<p>선택한 에셋을 시리즈 폴더로 옮깁니다.</p>':''}
      ${action('save',mode+'-'+k,mode==='assign'?targets().length+'개 적용':'저장','primary')}</div>`);
    $('#as-value')?.focus();
  }
  function update(message) { LK.close(); selected.clear(); LK.draw(); LK.toast(message); }
  function classify(f,text,album){
    if(!album)f.folder=text;
    else if(text===albums[0])f.fav=true;
    else if(!f.albums.includes(text))f.albums.push(text);
  }
  let dragged=[];
  document.addEventListener('dragstart',e=>{
    const card=e.target.closest('.as-card');
    if(!card||scope==='휴지통')return;
    const id=Number(card.dataset.val);
    dragged=selected.has(id)?targets():[id];
    e.dataTransfer.effectAllowed='copyMove';
    e.dataTransfer.setData('text/plain',dragged.length+'개 에셋');
  });
  function destination(e){
    const el=e.target.closest('[data-act="as-go"]'),name=el?.dataset.val;
    if(dragged.length&&(folders.includes(name)||albums.includes(name)))return el;
  }
  for(const type of ['dragenter','dragover'])document.addEventListener(type,e=>{
    const el=destination(e);
    if(!el)return;
    e.preventDefault();
    el.classList.add('as-drop');
    e.dataTransfer.dropEffect=folders.includes(el.dataset.val)?'move':'copy';
  });
  document.addEventListener('dragleave',e=>destination(e)?.classList.remove('as-drop'));
  document.addEventListener('dragend',()=>{dragged=[];document.querySelectorAll('.as-drop').forEach(b=>b.classList.remove('as-drop'))});
  document.addEventListener('drop',e=>{
    const el=destination(e);
    if(!el)return;
    e.preventDefault();
    const name=el.dataset.val,album=albums.includes(name);
    dragged.forEach(id=>classify(files[id],name,album));
    const n=dragged.length;dragged=[];
    update(n+'개 · '+name+(album?' 앨범에 추가했어요':' 폴더로 옮겼어요'));
  });
  function save(value) {
    const [mode,k]=value.split('-'), text=$('#as-value').value.trim();
    if(!text) return $('#as-value').focus();
    if(mode==='new') {
      if([...folders,...albums,'전체','작가','유사 이미지','휴지통','영상','쇼츠','미분류','비교'].includes(text)) return LK.toast('이미 사용 중인 이름입니다');
      (k==='folder'?folders:albums).push(text);
      LK.close(); go(text); return;
    }
    if(k==='character' && !folders.includes('시리즈')) folders.push('시리즈');
    targets().forEach(id=>{
      const f=files[id];
      if(mode==='edit') {f.artist=text; f.handle=$('#as-handle').value.trim();}
      else if(mode==='tag') { if(!f.tags.includes(text)) f.tags.push(text); }
      else if(k==='album'||k==='folder')classify(f,text,k==='album');
      else if(k==='character') {
        f.folder='시리즈'; f.character=text;
        if(!f.tags.includes(text)) f.tags.push(text);
      } else if(k==='artist') { f.artist=text; f.handle=files.find(x=>x!==f&&x.artist===text)?.handle || ''; }
      else f.folder=text;
    });
    update('변경사항을 저장했어요');
  }
  function resize(v) {
    cols=Math.max(2,Math.min(6,v));
    $('#scroller').innerHTML=content();
    const slider=$('.as-size input'); if(slider)slider.value=7-cols;
  }
  function click(a,v,e,el) {
    switch(a) {
      case 'as-info':LK.info=true;LK.draw();break;
      case 'as-go': go(v);break;
      case 'as-all': go('전체');break;
      case 'as-view':viewMenu(el);break;
      case 'as-viewset':
        if(v==='dates') dates=!dates;
        else if(v==='private') privacy=!privacy;
        else if(v==='falls'||v==='rows') waterfall=v==='falls';
        else {sort=+v;if(sort===3) files.forEach(f=>f.rand=Math.random());}
        LK.draw(true);break;
      case 'as-type':
        if(scope==='영상'||scope==='쇼츠')scope='전체';
        media=v;selected.clear();LK.draw(true);break;
      case 'as-reset':sort=0;filter='';media='전체';LK.draw(true);break;
      case 'as-tagged':enter('전체');filter=v;LK.draw(true);break;
      case 'as-zoom':resize(cols+(+v));break;
      case 'as-select':pick(+v,e);break;
      case 'as-open':open(+v);break;
      case 'as-clear':selected.clear();sync();break;
      case 'as-group': {
        const ids=visible.filter(f=>!+v||f.day===+v).map(f=>f.id);
        selected=new Set(+v&&ids.every(id=>selected.has(id))?[]:ids);
        focus=anchor=ids[0]; sync();break;
      }
      case 'as-menu':LK.menu(el,options());break;
      case 'as-new':promptFor(v,'new');break;
      case 'as-assign':promptFor(v,'assign');break;
      case 'as-edit':promptFor('','edit');break;
      case 'as-tag':promptFor('','tag');break;
      case 'as-save':save(v);break;
      case 'as-love':files[+v].fav=!files[+v].fav;LK.refreshPreview();break;
      case 'as-fav':files[+v].fav=!files[+v].fav;LK.draw();break;
      case 'as-remove':
        targets().forEach(id=>{const f=files[id];if(scope===albums[0]) f.fav=false;else f.albums=f.albums.filter(k=>k!==scope);});
        update('앨범에서 뺐어요');break;
      case 'as-trash':
        targets().forEach(id=>files[id].trash=v!=='restore');
        update(v?'복원했어요':'휴지통으로 옮겼어요');break;
      case 'as-keep':reviewed=true;LK.draw();break;
      case 'as-compare':customList=targets();go('비교');break;
      case 'as-add':
        LK.dialog('파일 가져오기','<div class="fields"><div class="as-import">'+thumb(files[0])+'</div>'+(local?.length?esc(files[0].title):'바닷가의 정거장.jpg')+action('import','','미분류로 가져오기','primary')+'</div>');break;
      case 'as-import': {
        const id=files.length;files.push({...files[0],id,day:13,title:local?.length?files[0].title:'바닷가의 정거장',folder:'미분류',tags:['여름'],albums:[],fav:false,trash:false});
        sort=0;LK.close();go('미분류');break;
      }
    }
  }
  function key(e) {
    if(!visible.length||!$('.as-gallery') || e.target.closest?.('button') && ['Enter',' '].includes(e.key)) return false;
    const k=e.key.toLowerCase(),i=visible.findIndex(f=>f.id===focus);
    if((e.ctrlKey||e.metaKey)&&k==='a') click('as-group','0');
    else if(e.ctrlKey||e.altKey||e.metaKey) return false;
    else if(k==='enter')open(focus);
    else if(k===' ')pick(focus,{ctrlKey:true});
    else if(k==='escape' && selected.size) click('as-clear');
    else if(k==='delete' && scope!=='휴지통') click('as-trash','');
    else if(k==='f')click('as-fav',String(focus));
    else if(k==='i'){LK.info=!LK.info;LK.draw();}
    else if(k==='c')promptFor('character','assign');
    else if(k.startsWith('arrow')) {
      const cards=[...document.querySelectorAll('.as-card')], c=cards[i], step=k==='arrowup'||k==='arrowleft'?-1:1;
      let next=i+step;
      if(['arrowup','arrowdown'].includes(k)) {
        const box=c.getBoundingClientRect(), x=box.left+box.width/2, y=step>0?box.bottom:box.top;
        let nearest=Infinity;
        cards.forEach((card,j)=>{
          const rect=card.getBoundingClientRect(), dy=step>0?rect.top-y:y-rect.bottom;
          if(dy<0) return;
          const score=Math.hypot(rect.left+rect.width/2-x,dy*2);
          if(score<nearest) {nearest=score;next=j;}
        });
      }
      if(visible[next])pick(visible[next].id,e);
    } else return false;
    return true;
  }
  LK.pages.assets={render,enter,click,key,
    results(){return privacy?[]:files.filter(f=>!f.trash)},
    homeCounts(){
      const count = scope=>files.filter(f=>is(f,scope)).length;
      return {pairs:count('유사 이미지')===2?1:0,unsorted:count('미분류'),videos:count('영상'),shorts:count('쇼츠'),likes:count('마음에 들어요')};
    },
    input(a,v){if(a==='as-size')resize(7-Number(v));},
    context(a,v,e,el){
      if(a!=='as-context')return;
      if(!selected.has(+v))pick(+v);
      LK.menu(el,'<h3>'+targets().length+'개 선택</h3>'+options()+'<hr>'+action('info','',icon('panel')+'정보 열기'));
    }
  };
})();
