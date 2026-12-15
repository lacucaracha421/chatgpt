(() => {
  'use strict';
  const {icon, cover, sheet, esc, row, btn} = LK;
  const refined = document.documentElement.hasAttribute('data-refined');
  const ids = [0, 2, 8, 10, 7, 6, 4, 3, 1, 5, 11, 9];
  const ja = ['波が過ぎたあと','残り火','ライラックの季節','軌道','苔の森の歌','陽だまりの部屋',
    '真夜中の街','雪原の向こう','リレー','宵の明星','桃色レコード','北へ'];
  const all = ids.map((id, i) => ({
    ...LK.works[id], pages:[8,6,8,7,6,8,7,5,8,6,7,8][i],
    folder:i%2 ? '단편집' : '연재작', views:(id*2531+8103)%12713+805, votes:(id*127+201)%590+12
  }));
  const sources = ['카탈로그','북마크','로컬','소미'];
  const local = all.slice(0,8), somi = all.slice(2,11);
  const catalogMarks = new Set([8,0,7,10,6]), somiMarks = new Set([7,10,8]);
  const pins = new Set(['청춘','아오이 하루']), hidden = new Set(), lastPage = new Map();
  let source = '카탈로그', savedSource = '카탈로그', lang = '한국어', filter = '', folder = '';
  let id = 0, sort = '', reveal = false, shown = [], lastPress;
  // The reading library starts with one fictional, partially read work.
  // Reopening the same title in a different source keeps its own position.
  const history = new Map(refined ? [['카탈로그:0', 2]] : []);
  const historyKey = w => origin()+':'+w.id;
  let selected = false;
  const origin = () => source === '북마크' ? savedSource : source;
  const catalog = () => origin() === '카탈로그';
  const marks = () => catalog() ? catalogMarks : somiMarks;
  const pool = () => origin()==='소미' ? somi : catalog() ? all : local;
  const name = w => catalog() && lang === '일본어' ? ja[w.id] : w.title;
  const work = () => all.find(w => w.id === id);
  const count = n => n.toLocaleString('ko-KR');
  const button = (action, value, label, cls='', attrs='') =>
    `<button class="${cls}" data-act="mg-${action}" data-val="${esc(String(value))}" ${attrs}>${label}</button>`;
  const pressed = active => `aria-pressed="${!!active}"`;
  const matches = (w, f) => !f || w.by===f || w.tags.includes(f);
  const orders = () => source==='북마크' ? ['최근 추가순','최신순'] :
    source==='로컬' ? ['최근 변경순','제목순','작가순','페이지 많은 순'] :
    source==='소미' ? ['최신순','추천순','조회순','오래된순'] :
    ['최신순','조회순','오늘 인기','주간 인기','월간 인기'];
  function query() {
    const q = LK.query.trim().toLowerCase().replace(/^(a|artist|작가|태그):\s*/, '');
    const rows = pool().filter(w =>
      (source !== '북마크' || marks().has(w.id)) &&
      (!folder || folder===w.folder) && matches(w,filter) &&
      (!catalog() || reveal || !w.tags.some(t=>hidden.has(t))) &&
      (!q || [w.title,w.by,w.en,ja[w.id],...w.tags].some(t=>t.toLowerCase().includes(q))));
    const added = [...marks()].reverse();
    const score = {'조회순':w=>w.views, '추천순':w=>w.votes, '페이지 많은 순':w=>w.pages,
      '오늘 인기':w=>w.votes, '주간 인기':w=>w.views+w.votes*10, '월간 인기':w=>w.votes+w.views/50};
    if (score[sort]) rows.sort((a,b)=>score[sort](b)-score[sort](a));
    if (sort==='제목순' || sort==='작가순') {
      const k = sort==='제목순'?'title':'by';
      rows.sort((a,b)=>a[k].localeCompare(b[k],'ko'));
    }
    if (sort==='최근 추가순') rows.sort((a,b)=>added.indexOf(a.id)-added.indexOf(b.id));
    if (sort==='오래된순') rows.reverse();
    return rows;
  }
  function select(next) {
    lastPress = null;
    selected = false;
    source = next;
    sort = orders()[0];
    LK.query = filter = folder = '';
    LK.info = false;
    reveal = false;
    id = query()[0]?.id ?? 0;
  }
  function sidebar() {
    const counts = [all.length,catalogMarks.size+somiMarks.size,local.length,somi.length];
    let html = '<h2>망가</h2>'+sources.map((s,i)=>row('mg-source',s,['globe','bookmark','folder','books'][i],s,source===s,counts[i])).join('');
    if (source==='로컬') return html+'<h2>폴더</h2>'+['','단편집','연재작'].map(f=>
      row('mg-folder',f||'전체','folder',f,f===folder,local.filter(w=>!f||w.folder===f).length)).join('');
    if (!catalog()) return html;
    const index = source==='북마크' ? all.filter(w=>catalogMarks.has(w.id)) : all;
    const entry = (t,icon) => row('mg-filter',t,icon,t,filter===t,index.filter(w=>matches(w,t)).length);
    const frequent = [...new Set(all.filter(w=>catalogMarks.has(w.id)).flatMap(w=>w.tags))]
      .filter(t=>!pins.has(t)).sort((a,b)=>index.filter(w=>matches(w,b)).length-index.filter(w=>matches(w,a)).length);
    if (pins.size) html+='<h2>고정</h2>'+[...pins].map(t=>entry(t,'pin')).join('');
    if (frequent.length) html+='<h2>자주 찾는 태그</h2>'+frequent.slice(0,4).map(t=>entry(t,'tag')).join('');
    const artists = all.filter(w=>catalogMarks.has(w.id)&&!pins.has(w.by)).slice(0,3);
    if (artists.length) html+='<h2>작가</h2>'+artists.map(w=>entry(w.by,'person')).join('');
    return html;
  }
  function bookmark(w) {
    const active = marks().has(w.id);
    const text = active?'북마크 해제':'북마크';
    return button('mark',w.id,icon('bookmark'),'mg-mark',`title="${text}" aria-label="${name(w)} ${text}" ${pressed(active)}`);
  }
  function card(w) {
    const title = name(w);
    const picked = id===w.id && (LK.info || (refined && selected));
    const page = refined && history.get(historyKey(w));
    const detail = catalog() ? (refined ? '선택' : '상세 보기') : '읽기';
    return `<article class="mg-card">
      <button class="mg-open" data-act="mg-select" data-open="mg-read" data-context="mg-options" data-val="${w.id}"
        aria-label="${title} ${detail}" ${pressed(picked)}>
        ${refined?cover(w.id):`<span class="mg-face">${cover(w.id)}<span>${w.pages}p</span></span>`}
        <b>${title}</b><small>${w.by}${refined?' · '+(page?page+1+' / ':'')+w.pages+'쪽':''}</small>
        ${origin()==='소미'?`<small>조회 ${count(w.views)} · 추천 ${w.votes}</small>`:''}
      </button>
      ${source==='로컬'?'':bookmark(w)}
      ${catalog()?button('read',w.id,icon('comic'),'mg-direct',`aria-label="${title} 읽기" title="읽기"`):''}
    </article>`;
  }
  const segment = (action,options,current,label) =>
    `<div class="mg-segment" role="group" aria-label="${label}">${options.map(s=>button(action,s,s,'',pressed(current===s))).join('')}</div>`;
  function inspector(w) {
    if (!w) return '<div class="mg-nothing">선택한 작품 없음</div>';
    const chips = [w.by,...w.tags].map((t,i)=>button('filter',t,(i?'#':'')+t,'mg-tag',`data-context="mg-tagmenu" ${pressed(filter===t)}`)).join('');
    const readLabel = refined && history.has(historyKey(w))?'이어서 읽기':'읽기';
    return `<div class="intro">${cover(w.id)}<h2>${name(w)}</h2>
      <div class="by">${w.by} · ${w.pages}쪽</div></div>
      <div class="actions">${button('read',w.id,icon('comic')+readLabel)}${source==='로컬'?'':bookmark(w)}</div>
      <div class="metaSection"><h3>미리보기</h3><div class="mg-samples">${[0,1,2].map(p=>
        button('sample',p,sheet(p),'',`aria-label="${p+1}쪽 읽기"`)).join('')}</div></div>
      ${catalog()?`<div class="metaSection"><h3>작가 및 태그</h3><div class="mg-tags">${chips}</div>
        <h3>판본</h3>${segment('lang',['한국어','일본어'],lang,'판본')}</div>`:''}
      <dl><dt>원제</dt><dd>${w.en}</dd><dt>출간</dt><dd>${w.year}년</dd>
        ${source==='로컬'?`<dt>폴더</dt><dd>${w.folder}</dd>`:`<dt>조회</dt><dd>${count(w.views)}</dd>`}</dl>`;
  }
  function continueReading() {
    if (LK.query.trim() || folder || filter || source==='북마크') return '';
    const key = [...history.keys()].reverse().find(k=>shown.some(w=>historyKey(w)===k));
    if (!key) return '';
    const w = shown.find(w=>historyKey(w)===key);
    const page = history.get(key);
    const preview = Array.from({length:w.pages},(_,i)=>
      button('resume-page',w.id+'-'+i,sheet(i),'',`aria-label="${name(w)} ${i+1}쪽 읽기" ${i===page?'aria-current="page"':''}`));
    return `<section class="mg-resume" aria-label="이어서 읽기">
      <button data-act="mg-resume" data-val="${w.id}">${cover(w.id)}
        <span class="mg-progress-copy"><small>이어서 읽기</small><strong>${name(w)}</strong>
          <span>${w.by} · ${page+1} / ${w.pages}쪽</span>
          <span class="mg-track"><i style="width:${100*(page+1)/w.pages}%"></i></span>
        </span>
      </button>
      <div class="mg-pages" dir="${rtl?'rtl':'ltr'}">${preview.join('')}</div>
    </section>`;
  }
  function readingTools() {
    const dropdown=(action,label,description)=>button(action,'',label+icon('chevron'),'mg-dropdown',`aria-label="${description} · ${label}"`);
    return '<div class="capsule">'+
      (source==='북마크'?dropdown('sources',savedSource,'북마크 출처'):catalog()?dropdown('languages',lang,'언어'):'')+
      (source==='로컬'?btn('mg-import','plus','로컬 망가 가져오기'):'')+
      (filter?btn('mg-pin','pin',pins.has(filter)?'고정 해제':'고정',filter,pins.has(filter)):'')+
      (filter||folder?btn('mg-clear','cancel','필터 해제'):'')+
      button('sort','',icon('sort')+'<span>'+sort+'</span>','mg-sort',`title="정렬 · ${sort}" aria-label="정렬 · ${sort}"`)+
      btn('mg-more','more','망가 더보기')+'</div>';
  }
  function render() {
    if (!sort) sort = orders()[0];
    shown = query();
    const current = shown.find(w=>w.id===id) || shown[0];
    if (current?.id!==id) selected=false;
    if (current) id=current.id;
    const tools = refined?readingTools():'<div class="capsule">'+(catalog()?button('languages','',lang+icon('chevron'),'mg-dropdown','aria-label="언어"'):'')+
      (source==='로컬'?btn('mg-import','plus','로컬 망가 가져오기'):'')+btn('mg-sort','sort','정렬')+btn('mg-more','more','망가 더보기')+'</div>';
    const heading = filter||folder||source;
    const body = `<div class="mg-content">
      ${refined?continueReading():`<div class="mg-heading"><div class="mg-name"><h2>${heading}</h2>
        ${filter||folder?btn('mg-clear','cancel','필터 해제'):''}
        ${filter?btn('mg-pin','pin',pins.has(filter)?'고정 해제':'고정',filter,pins.has(filter)):''}</div>
        ${source==='북마크'?segment('saved',['카탈로그','소미'],savedSource,'북마크 출처'):segment('order',orders(),sort,'정렬')}</div>`}
      ${reveal?'<div class="mg-banner">숨긴 태그 포함 '+button('reveal','','다시 숨기기','textlink')+'</div>':''}
      ${shown.length?`<div class="mg-grid">${shown.map(card).join('')}</div>`:
        `<div class="mg-nothing">${icon('books')}<b>${source==='북마크'&&!marks().size?'북마크 없음':'검색 결과 없음'}</b>
        ${LK.query||filter||folder?button('clear','','검색 및 필터 해제','textlink'):button('source',origin(),'작품 둘러보기','textlink')}</div>`}
      </div>`;
    if (refined) return {title:heading,subtitle:(filter||folder?source+' · ':'')+shown.length+'개 작품',
      side:sidebar(),tools,body,inspector:current?'<div class="mg-detail">'+inspector(current)+'</div>':'',
      placeholder:catalog()?'제목, 작가 또는 태그':'제목 또는 작가'};
    return {title:'망가',subtitle:`${shown.length}개 작품`,side:sidebar(),tools,body,inspector:inspector(current),
      footer:`<span>${shown.length}개 작품</span><span>${source==='북마크'?savedSource:source} · ${sort}</span>`,
      placeholder:catalog()?'제목, 작가 또는 태그':'제목 또는 작가'};
  }

  let reader = null, spread = true, rtl = true, gap = false, singleCover = false;
  const readerRoot = () => document.querySelector('.mg-reader');
  const step = () => spread?2:1;
  const start = p => spread ? (singleCover && p>0 ? p-(p-1)%2 : p-p%2) : p;
  function read(w, page) {
    if (reader) return;
    const resume = refined ? history.get(historyKey(w)) : origin()==='소미' ? lastPage.get(w.id) : 0;
    reader = {w,page:page??resume??0,overview:false,prefs:false};
    paintReader('exit');
  }
  function currentSpread() {
    const {w,page,overview,prefs} = reader;
    const p = start(page);
    const two = spread && !(singleCover && p===0) && p+1<w.pages;
    const pages = two ? [p,p+1] : [p];
    const visible = two ? `${p+1}–${p+2}` : p+1;
    const paper = (rtl?[...pages].reverse():pages).map(i=>sheet(i)).join('');
    return {w,page,overview,prefs,p,two,pages,visible,paper};
  }
  function paintReader(focus) {
    const {w,page,overview,prefs,p,two,pages,visible,paper} = currentSpread();
    const tool = (a,key,label,on) => btn('mg-'+a,key,label,'',on);
    const nav = delta => button('step',delta,icon((delta===1)!==rtl?'right':'left'),'mg-step',
      `aria-label="${delta===1?'다음 페이지':'이전 페이지'}" ${(delta===1?p+pages.length>=w.pages:p===0)?'disabled':''}`);
    const check = (a,label,on) => button(a,'',label+(on?icon('check'):''),'',pressed(on));
    const active = document.activeElement?.dataset;
    const prev = focus || active?.act?.slice(3);
    const match = prev==='step' ? `[data-val="${active.val}"]` : '';
    LK.overlay(`<div class="mg-reader" role="dialog" aria-modal="true" aria-label="${name(w)} 읽기">
      <div class="mg-top">
        ${tool('exit','left','읽기 닫기')}
        <div><b>${name(w)}</b><small>${w.by}</small></div>
        ${source==='로컬'?'':bookmark(w)}
        ${tool('spread','comic','두 쪽 보기 (V)',spread)}
        ${tool('overview','grid','페이지 목록 (T)',overview)}
        ${tool('prefs','settings','읽기 설정',prefs)}
      </div>
      ${prefs?`<div class="mg-prefs">${check('direction','오른쪽에서 왼쪽으로 읽기',rtl)}
        ${check('cover','표지 단독 보기',singleCover)}${check('gap','페이지 간격',gap)}</div>`:''}
      <div class="mg-stage">${nav(rtl?1:-1)}
        <div class="mg-paper ${two?'mg-pair':''} ${gap?'mg-gap':''}">
          ${paper}
        </div>${nav(rtl?-1:1)}
      </div>
      ${overview?`<div class="mg-strip" dir="${rtl?'rtl':'ltr'}">${Array.from({length:w.pages},(_,i)=>
        button('jump',i,sheet(i)+'<small>'+(i+1)+'</small>','',pressed(pages.includes(i)))).join('')}</div>`:''}
      <div class="mg-progress">
        <input type="range" dir="${rtl?'rtl':'ltr'}" aria-label="페이지 이동" min="1" max="${w.pages}" value="${page+1}" data-input="mg-range">
        <span aria-live="polite">${visible} / ${w.pages}</span>
      </div>
    </div>`);
    const root = readerRoot();
    (root.querySelector(`[data-act="mg-${prev}"]${match}:not(:disabled)`) || root.querySelector('button')).focus({preventScroll:true});
  }
  function turn(delta) {
    const p = start(reader.page);
    const first = singleCover && !p ? 1 : step();
    const next = delta>0 ? p+first : start(p-1);
    if (next>=0 && next<reader.w.pages) reader.page=next;
  }
  function closeReader() {
    const w = reader.w;
    if (refined) {
      const key = historyKey(w);
      history.delete(key);
      if (reader.page>0 && !currentSpread().pages.includes(w.pages-1)) history.set(key,reader.page);
      id=w.id;
      selected=true;
    } else if (origin()==='소미') lastPage.set(w.id,reader.page);
    reader = null;
    LK.overlay('');
    LK.draw();
    document.querySelector(`[data-act="mg-select"][data-val="${w.id}"]`)?.focus({preventScroll:true});
  }
  function toggle(set,x) { if(set.has(x))set.delete(x);else set.add(x); }
  function pickCover(coverButton) {
    id = +coverButton.dataset.val;
    selected=true;
    // Preserve the grid and the original click target for native double-click.
    document.querySelector('.mg-open[aria-pressed=true]')?.setAttribute('aria-pressed','false');
    coverButton.setAttribute('aria-pressed','true');
    const detail=document.querySelector('#inspector .mg-detail');
    if (detail) {
      detail.innerHTML=inspector(work());
      detail.parentElement.scrollTop=0;
    }
  }
  function click(action,v,e,el) {
    const a = action.slice(3);
    if(a==='mark') {
      toggle(marks(),+v);
      if(reader) paintReader('mark');
      else LK.draw();
      return;
    }
    if(reader && readerRoot()) {
      switch(a){
        case 'exit':return closeReader();
        case 'step':turn(+v);break;
        case 'spread':spread=!spread;break;
        case 'direction':rtl=!rtl;break;
        case 'cover':singleCover=!singleCover;break;
        case 'gap':gap=!gap;break;
        case 'overview':reader.overview=!reader.overview;break;
        case 'prefs':reader.prefs=!reader.prefs;break;
        case 'jump':reader.page=+v;reader.overview=false;break;
        default:return;
      }
      return paintReader();
    }
    const menu = (action,choices,current) => LK.menu(el,choices.map(c=>button(action,c,c+(c===current?icon('check'):''))).join(''));
    switch(a) {
      case 'source':select(v);break;
      case 'sources':return menu('saved',['카탈로그','소미'],savedSource);
      case 'saved':savedSource=v;select('북마크');break;
      case 'sort':return menu('order',orders(),sort);
      case 'languages':return menu('lang',['한국어','일본어'],lang);
      case 'lang':lang=v;return LK.draw();
      case 'order':sort=v;break;
      case 'filter':filter=filter===v?'':v;LK.query='';break;
      case 'folder':folder=v;break;
      case 'clear':filter=folder=LK.query='';break;
      case 'pin':toggle(pins,v);return LK.draw();
      case 'reveal':reveal=!reveal;break;
      case 'hide':toggle(hidden,v);filter='';break;
      case 'more':return LK.menu(el,button('random','',icon('shuffle')+'무작위로 읽기','',shown.length?'':'disabled')+
        (catalog()&&hidden.size?button('reveal','',reveal?'다시 숨기기':'숨긴 결과 표시'):'')+
        (filter&&all.some(w=>w.tags.includes(filter))?button('hide',filter,hidden.has(filter)?'태그 차단 해제':'태그 차단'):''));
      case 'import':{
        const next=all.find(w=>!local.includes(w));
        if(!next)return LK.toast('예시 작품을 모두 가져왔어요.');
        return LK.dialog('로컬 망가 가져오기',`<div class="fields"><p>폴더, ZIP, CBZ 형식의 작품을 추가할 수 있어요.</p>
          <div class="mg-file">${cover(next.id)}<div><b>${next.title}.cbz</b><p>${next.by} · ${next.pages}쪽 · ${next.folder}</p></div></div>
          ${button('import-confirm',next.id,'예시 작품 가져오기','primary')}</div>`);
      }
      case 'import-confirm':{
        const w=all.find(w=>w.id===+v);
        if(!local.includes(w))local.unshift(w);
        LK.close();select('로컬');LK.toast(w.title+' 추가 완료');break;
      }
      case 'random':if(shown.length)return read(shown[Math.floor(Math.random()*shown.length)]);return;
      case 'sample':return read(work(),+v);
      case 'resume':return read(all.find(w=>w.id===+v));
      case 'resume-page':{
        const [workId,p]=v.split('-').map(Number);
        return read(all.find(w=>w.id===workId),p);
      }
      case 'inspect':id=+v;selected=true;LK.info=true;return LK.draw();
      case 'first':return read(all.find(w=>w.id===+v),0);
      case 'select':
        if (catalog()) {
          if (refined) return pickCover(el);
          // The inspector reflows the grid on the first click. A second press
          // at the same point still belongs to the original cover.
          const previous = lastPress;
          lastPress = e?.detail ? {id:+v,x:e.clientX,y:e.clientY,time:e.timeStamp} : null;
          if (previous && lastPress && lastPress.time-previous.time<350 && Math.hypot(previous.x-lastPress.x,previous.y-lastPress.y)<5) {
            lastPress = null;
            return read(all.find(w=>w.id===previous.id));
          }
          id=+v; LK.info=true; LK.draw();return;
        }
        return read(all.find(w=>w.id===+v));
      case 'read':return read(all.find(w=>w.id===+v));
      case 'options':{
        const resume=refined && history.has(historyKey({id:v}));
        return LK.menu(el,button('read',v,icon('comic')+(resume?'이어서 읽기':'읽기'))+
          (resume?button('first',v,icon('left')+'처음부터 읽기'):'')+
          (refined?button('inspect',v,icon('panel')+'정보 보기'):'')+
          (source==='로컬'?'':button('mark',v,icon('bookmark')+(marks().has(+v)?'북마크 해제':'북마크'))));
      }
      case 'tagmenu':return LK.menu(el,button('pin',v,icon('pin')+(pins.has(v)?'고정 해제':'고정'))+
        (all.some(w=>w.tags.includes(v))?button('hide',v,hidden.has(v)?'태그 차단 해제':'태그 차단'):''));
      default:return;
    }
    LK.draw(true);
  }
  function key(e) {
    const root=readerRoot();
    if (refined && !root && !e.altKey && !e.ctrlKey && !e.metaKey && e.target.matches('.mg-open')) {
      const item=e.target;
      if (e.key==='Enter') {
        read(all.find(w=>w.id===+item.dataset.val));
        return true;
      }
      if (e.key.startsWith('Arrow')) {
        const cards=[...document.querySelectorAll('.mg-open')];
        const columns=cards.filter(c=>c.getBoundingClientRect().top===cards[0].getBoundingClientRect().top).length;
        const offset={ArrowLeft:-1,ArrowRight:1,ArrowUp:-columns,ArrowDown:columns}[e.key];
        const next=cards[cards.indexOf(item)+offset];
        if (next) {pickCover(next);next.focus();}
        return true;
      }
    }
    if(!root||!reader) return false;
    const k=e.key;
    if(k==='Tab') {
      const tabs=[...root.querySelectorAll('button:not(:disabled),input')];
      const i=tabs.indexOf(document.activeElement);
      tabs[(i+(e.shiftKey?-1:1)+tabs.length)%tabs.length].focus();
      return true;
    }
    if(k==='Escape') {
      if(reader.prefs)reader.prefs=false;
      else if(reader.overview)reader.overview=false;
      else {closeReader();return true;}
    } else if(k==='ArrowRight'||k==='ArrowLeft') turn((k==='ArrowRight')!==rtl?1:-1);
    else if(k==='Home')reader.page=0;
    else if(k==='End')reader.page=reader.w.pages-1;
    else if(k.toLowerCase()==='v') spread=!spread;
    else if(k.toLowerCase()==='t') reader.overview=!reader.overview;
    else return false;
    paintReader();
    return true;
  }
  LK.pages.manga = {render,click,key,context:click,
    input(a,v) {if(a==='mg-range' && reader) {
      reader.page=+v-1;
      const input=readerRoot().querySelector('input');
      const holder=input.parentElement;
      // Keep the captured slider mounted while moving through the pages.
      const {p,two,pages,paper,visible}=currentSpread();
      const box=readerRoot().querySelector('.mg-paper');
      box.classList.toggle('mg-pair',two);
      box.innerHTML=paper;
      holder.lastElementChild.textContent=visible+' / '+reader.w.pages;
      readerRoot().querySelectorAll('.mg-step').forEach(b=>b.disabled=+b.dataset.val===1?p+pages.length>=reader.w.pages:p===0);
      readerRoot().querySelectorAll('[data-act="mg-jump"]').forEach(b=>b.setAttribute('aria-pressed',pages.includes(+b.dataset.val)));
    }},
    enter(target) {
      reader=null;
      if(sources.includes(target))select(target);
      if(target==='픽') {select('카탈로그');queueMicrotask(()=>read(all[0]));}
    }
  };
})();
