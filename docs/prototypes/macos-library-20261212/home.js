(() => {
  const {icon, cover, works, esc, row, btn} = LK;
  const refined = document.documentElement.hasAttribute('data-refined');
  const today = '2026-12-12';
  const weekdays = [...'일월화수목금토'];
  const pad = n => String(n).padStart(2, '0');
  const iso = d => [d.getFullYear(), pad(d.getMonth()+1), pad(d.getDate())].join('-');
  const date = key => new Date(key + 'T12:00:00');
  function offset(key, days) {
    const d = date(key);
    d.setDate(d.getDate()+days);
    return iso(d);
  }
  function shift(key, months) {
    const d = date(key);
    const last = new Date(d.getFullYear(), d.getMonth()+months+1, 0).getDate();
    d.setMonth(d.getMonth()+months, Math.min(d.getDate(), last));
    return iso(d);
  }
  const label = key => {
    const d = date(key);
    return `${d.getMonth()+1}월 ${d.getDate()}일 ${weekdays[d.getDay()]}요일`;
  };
  const amount = n => hidden ? '••••' : '₩'+n.toLocaleString('ko-KR');
  const types = {release:'발매', memo:'날짜 메모', pay:'결제 예정', spent:'지출'};
  const holidays = {'2026-12-25':'성탄절', '2027-01-01':'신정'};
  const records = {
    '2026-11-28': {work:8, volume:12},
    '2026-12-01': {memo:'12월 독서 목록'},
    '2026-12-03': {work:2,volume:5},
    '2026-12-04': {spent:16800},
    '2026-12-05': {spent:10900},
    '2026-12-06': {work:4},
    '2026-12-08': {memo:'도서관 반납'},
    '2026-12-09': {spent:32000},
    '2026-12-11': {work:3,saved:10},
    '2026-12-12': {work:0,volume:8,memo:'서점에서 신간 찾아보기',saved:12},
    '2026-12-14': {pay:'클라우드',bill:3300},
    '2026-12-16': {work:10,volume:2},
    '2026-12-18': {work:9},
    '2026-12-19': {memo:'겨울 영화 모임'},
    '2026-12-22': {pay:'전자책 구독',bill:9900},
    '2026-12-24': {work:7,volume:3},
    '2026-12-27': {memo:'올해의 작품 고르기'},
    '2026-12-30': {pay:'스트리밍',bill:13500},
  };
  let selected=today, month=today.slice(0,7), agenda=false, hidden=false;
  let quick='다음에 볼 영화\n궤도, 북쪽으로';
  let opened=false, queued=false;
  const visible = new Set(Object.keys(types));
  const workName = r => works[r.work].title + (r.volume ? ' '+r.volume+'권' : '');
  function events(key) {
    const r = records[key] || {};
    const rows = [];
    if (visible.has('release') && r.work != null)
      rows.push(`<span class="home-release">${cover(r.work)}<b>${esc(works[r.work].title)}${r.volume ? '<small>'+r.volume+'권</small>' : ''}</b></span>`);
    if (visible.has('memo') && r.memo?.trim()) rows.push(`<span class="home-badge home-memo">${esc(r.memo.trim())}</span>`);
    if (visible.has('pay') && r.pay) rows.push(`<span class="home-badge home-pay">${r.pay}${refined && !agenda ? `<small>${amount(r.bill)}</small>` : ''}</span>`);
    if (visible.has('spent') && r.spent) rows.push(`<span class="home-badge home-spent">${amount(r.spent)}</span>`);
    return rows.join('');
  }
  function cell(key) {
    const d=date(key), day=d.getDay(), r=records[key] || {};
    const current=key===selected;
    const saved = r.saved ? `<i class="home-saved" title="저장한 이미지 ${r.saved}장">${refined ? icon('image')+r.saved : ''}</i>` : '';
    const number = refined && d.getDate()===1 && !key.startsWith(month) ? `<small>${d.getMonth()+1}월</small> 1` : d.getDate();
    return `<button type="button" class="home-day" data-act="home-select" data-val="${key}"
      data-we="${day===0 || day===6}" data-out="${!key.startsWith(month)}" aria-pressed="${current}"
      ${key===today?'aria-current="date"':''} tabindex="${current?0:-1}">
      <span class="home-dayno"><span>${holidays[key]||''}</span><strong aria-label="${label(key)}">${number}</strong></span>
      <span class="home-events">${events(key)}</span>
      ${saved}
    </button>`;
  }
  const monthNav = () => `<div class="capsule home-monthnav">${btn('home-month','left','이전 달','-1')}
    <button data-act="home-today">오늘</button>${btn('home-month','right','다음 달','1')}</div>`;
  function calendar() {
    const first = month+'-01';
    const start = offset(first,-date(first).getDay());
    const year = month.slice(0,4), number = Number(month.slice(5));
    let days;
    if (agenda) {
      const items = Object.keys(records).filter(key => key.startsWith(month) && events(key)).sort();
      days = '<div class="home-agenda">'+(items.map(key => {
        const d=date(key), r=records[key];
        return `<button data-act="home-select" data-val="${key}" aria-pressed="${selected===key}">
          <time>${d.getDate()}일 <small>${weekdays[d.getDay()]}</small></time>
          <span class="home-events">${events(key)}</span>
          ${visible.has('pay') && r.pay ? amount(r.bill) : ''}${icon('right')}</button>`;
      }).join('') || '<p>이 달에 표시할 일정이 없어요.</p>') + '</div>';
    } else {
      days = `<div class="home-week">${weekdays.map(w=>'<span>'+w+'</span>').join('')}</div>
        <div class="home-grid" role="group" aria-label="${year}년 ${number}월 날짜 선택">
          ${Array.from({length:42},(_,i)=>cell(offset(start,i))).join('')}
        </div>`;
    }
    const head = refined ? '' : `<div class="home-head"><h2><span>${year}년</span> ${number}월</h2>${monthNav()}</div>`;
    return `<section class="home-calendar">${head}${days}</section>`;
  }
  function sidebar() {
    return '<h2>캘린더</h2>'+Object.entries(types).map(([type,title]) =>
      `<button class="home-filter home-${type}" data-act="home-filter" data-val="${type}" aria-pressed="${visible.has(type)}">
        <span>${icon('check')}</span>${title}</button>`).join('')+
      '<h2>바로가기</h2>'+row('go','발매 캘린더','calendar','collection:발매 캘린더')+
      row('go','신간','books','collection:신간')+row('home-album','카드 앨범','album')+
      row('home-write','빠른 메모','note','quick');
  }
  function dailyTools() {
    const pack = opened?'home-album':'home-pack';
    if (refined) return `
      <button class="home-task" data-act="${pack}">${icon('album')}오늘의 카드<span>${opened?'앨범 보기':'팩 뜯기'}</span>${icon('right')}</button>
      <button class="home-task" data-act="home-send">${icon('send')}전송<span>${queued?'전송 대기':''}</span>${icon('right')}</button>`;
    return `<section class="home-pair">
      <button data-act="${pack}"><span class="home-pack">${cover(2)}${cover(opened?9:6)}</span>
        <span>오늘의 카드<small>${opened?'앨범 보기':'팩 뜯기'}</small></span></button>
      <button data-act="home-send">${icon('send')}전송</button>
    </section>`;
  }
  function inspector() {
    const r = records[selected] || {};
    const w = works[r.work];
    const d = date(selected);
    const {pairs,unsorted} = LK.pages.assets?.homeCounts?.() || {pairs:1,unsorted:4};
    const relative = selected===today?'오늘':selected===offset(today,1)?'내일':selected===offset(today,-1)?'어제':'';
    const release = w && visible.has('release') ? `<button class="home-detail" data-act="${LK.local.works?'home-release':'go'}" data-val="collection:${r.work}">
      ${cover(r.work)}<span>${w.kind} 발매<strong>${esc(workName(r))}</strong>${esc(w.by)}</span>${icon('right')}</button>` : '';
    const money = (visible.has('pay') && r.pay) || (visible.has('spent') && r.spent) ?
      `<div class="home-money">${r.pay || '쓴 돈'}<b>${amount(r.bill || r.spent)}</b></div>` : '';
    const dayNote = `<textarea rows="2" id="home-date-note" aria-label="${label(selected)} 메모" data-input="home-note" maxlength="300" placeholder="이날의 메모를 남기세요">${esc(r.memo||'')}</textarea>`;
    return `<div class="home-ins">
      <div class="home-insdate"><h2>${d.getMonth()+1}월 ${d.getDate()}일 <small>${weekdays[d.getDay()]}요일</small></h2><span>${relative}</span></div>
      ${release}${money}
      ${r.saved ? `<button class="home-task" data-act="go" data-val="assets:전체">${icon('image')}저장한 이미지 <span>${r.saved}장</span>${icon('right')}</button>` : ''}
      ${refined ? `<label class="home-jot" title="날짜 메모">${icon('note')}${dayNote}</label>` : '<h3>날짜 메모</h3>'+dayNote}
      ${pairs || unsorted ? `<section><h3>오늘 할 것</h3>
        ${pairs ? `<button class="home-task" data-act="go" data-val="assets:유사 이미지">${icon('copy')}유사 이미지 검토<span>${pairs}쌍</span>${icon('right')}</button>` : ''}
        ${unsorted ? `<button class="home-task" data-act="go" data-val="assets:미분류">${icon('folder')}미분류 에셋<span>${unsorted}개</span>${icon('right')}</button>` : ''}
      </section>` : ''}
      ${refined ? '' : dailyTools()}
      <section><h3>오늘의 픽</h3><div class="home-picks">
        ${[['comic','망가','manga:픽'],['video','비디오','assets:영상'],['play','쇼츠','assets:쇼츠']].map(([i,t,v])=>
          `<button data-act="go" data-val="${v}">${icon(i)}${t}</button>`).join('')}
      </div></section>
      ${refined ? `<div class="home-utilities">${dailyTools()}</div>` : ''}
      <section><h3>빠른 메모<button class="textlink" data-act="home-notes">메모 전체</button></h3>
        <textarea id="home-quick-note" rows="3" aria-label="빠른 메모" data-input="home-quick" placeholder="빠른 메모">${esc(quick)}</textarea>
      </section></div>`;
  }
  function footer() {
    const current = Object.entries(records).filter(([key])=>key.startsWith(month));
    const total = key => amount(current.reduce((sum,[,r])=>sum+(r[key]||0),0));
    return `<div class="home-totals"><button aria-label="${hidden?'금액 표시':'금액 숨기기'}" data-act="home-hide">${icon(hidden?'lock':'eye')}</button>
      쓴 돈 <b>${total('spent')}</b><span>예정</span><b>${total('bill')}</b></div>
      <button class="home-cal-link" data-act="go" data-val="collection:발매 캘린더">발매 캘린더${icon('right')}</button>`;
  }

  function focusDay() {
    const day = document.querySelector('[data-act="home-select"][data-val="'+selected+'"]');
    day?.focus({preventScroll:true});
    if (refined && !agenda) day?.scrollIntoView({block:'nearest'});
  }
  function select(key, show=false) {
    selected=key;
    month=key.slice(0,7);
    if (show) LK.info=true;
    LK.draw();
    focusDay();
    if (show) document.querySelector('#inspector').scrollTop=0;
  }
  function write(which) {
    LK.info=true;
    LK.draw();
    const box=document.querySelector(which==='quick'?'#home-quick-note':'#home-date-note');
    box?.focus();
    box?.scrollIntoView({block:'nearest'});
  }
  function transfer() {
    LK.dialog('전송 미리보기', `<div class="home-transfer">
      ${cover(0)}<div><b>${esc(works[0].title)}.jpg</b><p>4.8 MB · 태블릿</p></div>
      <button class="soft" data-act="home-queue">${queued?'대기 취소':'대기열에 추가'}</button>
    </div><p class="home-hint">${queued?'전송 대기 · ':''}예시 파일로만 표시되며 기기로 전송되지 않아요.</p>`);
  }
  function click(action,value) {
    switch(action){
      case 'home-select': select(value,true); break;
      case 'home-month': select(shift(selected,Number(value))); break;
      case 'home-today': select(today); break;
      case 'home-write': write(value); break;
      case 'home-release':{
        const w=works[records[selected].work];
        LK.preview([{title:w.title,art:cover(w.id),subtitle:'발매 일정'}],0,()=>{});
        break;
      }
      case 'home-format': agenda=value==='agenda'; LK.draw(true); break;
      case 'home-filter':
        if (visible.has(value)) visible.delete(value); else visible.add(value);
        LK.draw();
        document.querySelector('[data-act="home-filter"][data-val="'+value+'"]')?.focus({preventScroll:true});
        break;
      case 'home-hide': hidden=!hidden; LK.draw(); break;
      case 'home-send': transfer(); break;
      case 'home-queue': queued=!queued; if(refined) LK.draw(); transfer(); break;
      case 'home-pack':
        LK.dialog('오늘의 카드', `<div class="home-cards">${[0,9,2].map(id=>cover(id)).join('')}</div>
          <button class="home-keep primary" data-act="home-keep">앨범에 담기</button>`);
        break;
      case 'home-keep': opened=true; LK.close(); LK.draw(); LK.toast('카드 3장을 앨범에 담았어요.'); break;
      case 'home-album':
        LK.preview((opened?[0,9,2,4,6,11]:[4,6,11]).map(id=>({title:works[id].title,art:cover(id),subtitle:'카드 앨범'})),0,()=>{});
        break;
      case 'home-notes':
        LK.dialog('메모 전체', `<div class="home-notes"><button data-act="home-revisit" data-val="quick"><b>빠른 메모</b><span>${esc(quick)}</span></button>
          ${Object.keys(records).filter(key=>records[key].memo?.trim()).sort().map(key=>
            `<button data-act="home-revisit" data-val="${key}"><b>${label(key)}</b><span>${esc(records[key].memo)}</span></button>`).join('')}</div>`);
        break;
      case 'home-revisit': LK.close(); if(value!=='quick'){selected=value;month=value.slice(0,7);} write(value); break;
    }
    // Redrawing replaces the toolbar controls. Keep keyboard focus on repeatable actions.
    if (refined && ['home-month','home-today','home-format','home-hide'].includes(action)) {
      const target = value ? `[data-val="${value}"]` : '';
      document.querySelector(`[data-act="${action}"]${target}`)?.focus({preventScroll:true});
    }
  }
  LK.pages.home={
    render(){
      const title = refined ? `${month.slice(0,4)}년 ${Number(month.slice(5))}월` : '홈';
      return {title,subtitle:refined?'':label(today),side:sidebar(),placeholder:'통합 검색',
        tools:`${refined ? monthNav() : ''}<div class="capsule">${btn('home-format','calendar','월간 달력','month',!agenda)}${btn('home-format','list','일정 목록','agenda',agenda)}</div>
          <div class="capsule">${btn('home-write','edit','선택한 날에 메모 쓰기')}</div>`,
        body:calendar(),inspector:inspector(),footer:footer()};
    },
    click,
    input(action,value){
      if(action==='home-quick') quick=value;
      if(action==='home-note'){
        (records[selected] ||= {}).memo=value;
        const target = document.querySelector('[data-act="home-select"][data-val="'+selected+'"] .home-events');
        if(target) target.innerHTML=events(selected);
      }
    },
    key(event){
      if(event.altKey||event.ctrlKey||event.metaKey||!event.target.closest?.('.home-grid')) return false;
      const step={ArrowRight:1,ArrowLeft:-1,ArrowDown:7,ArrowUp:-7}[event.key];
      if (step) select(offset(selected,step));
      else if(event.key==='PageUp'||event.key==='PageDown') select(shift(selected,event.key==='PageUp'?-1:1));
      else if(event.key==='Home') select(today);
      else if(event.key==='Enter') write();
      else return false;
      return true;
    }
  };
})();
