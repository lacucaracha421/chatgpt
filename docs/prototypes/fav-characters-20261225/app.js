{
const $ = s => document.querySelector(s);
const leads = {
  a: '<b>추천안이에요.</b> 카드 아래 화살표를 없애고, 카드를 누르면 입력 양식 대신 오른쪽에 프로필이 열려요. 순서는 카드를 끌거나 오른쪽 클릭으로 바꿔요. 왼쪽 필터 줄은 위쪽 막대로 옮겨 그림이 더 크게 보여요.',
  b: '한 명씩 크게 감상하는 안이에요. 아래 줄에서 고르거나 좌우 화살표로 넘겨요. 분위기는 좋지만 한눈에 보이는 인원이 적고, 순서를 바꾸기는 A보다 불편해요.',
};
const src = [
  ['나래', '별빛 도서관', '만화', 205, 1, 'Narae', '오늘', '12월 25일', '162cm', '한서윤', '문예부', '늘 창가 자리에 앉는 사서. 책갈피를 직접 만들어요.'],
  ['다온', '별빛 도서관', '만화', 28, 0, 'Daon', '', '4월 2일', '171cm', '오하린', '문예부', '말수가 적지만 기억력이 좋아요.'],
  ['소하', '열두 번째 역', '게임', 340, 1, 'Soha', 'D-6', '12월 31일', '158cm', '', '역무원', '막차가 끊긴 역을 지켜요.'],
  ['유리', '소나기', '영화', 190, 0, 'Yuri', '', '', '', '', '', ''],
  ['가을', '열두 번째 역', '게임', 15, 1, 'Gaeul', '', '10월 9일', '165cm', '정다솜', '승객', '매번 같은 칸에 타요.'],
  ['이안', '유리 정원', '게임', 265, 0, 'Ian', 'D-18', '1월 12일', '178cm', '', '정원사', ''],
  ['서리', '유리 정원', '게임', 220, 1, 'Seori', '', '2월 3일', '160cm', '', '', '겨울에만 나타나는 손님.'],
  ['하람', '별빛 도서관', '만화', 50, 0, 'Haram', '', '7월 21일', '174cm', '민지오', '천문부', ''],
  ['로지', '소나기', '영화', 0, 1, 'Rosie', '', '', '', '', '', ''],
  ['미르', '유리 정원', '게임', 160, 0, 'Mir', '', '5월 5일', '', '', '', '온실의 용. 물을 좋아해요.'],
  ['새봄', '열두 번째 역', '게임', 320, 1, 'Saebom', '', '3월 14일', '155cm', '이가온', '견습생', ''],
  ['겨울', '별빛 도서관', '만화', 240, 1, 'Gyeoul', '', '1월 30일', '168cm', '', '졸업생', ''],
];
let people = src.map((r, i) => ({ id: i, name: r[0], series: r[1], scope: r[2], hue: r[3], long: r[4], original: r[5], soon: r[6], birth: r[7], height: r[8], voice: r[9], group: r[10], intro: r[11] }));
let plan = 'a', scope = '전체', series = '', current = 0;

const art = (p, pose = 0) => {
  const hair = `hsl(${p.hue} 34% ${30 + (p.id % 3) * 9}%)`, shade = `hsl(${p.hue} 34% ${22 + (p.id % 3) * 8}%)`;
  const x = [0, -14, 12, 5][pose], s = [1, 1.25, .86, 1.5][pose];
  const back = p.long ? 'M32 62Q28 22 66 20Q104 22 100 62Q102 116 112 150H20Q30 116 32 62Z' : 'M36 60Q32 22 66 22Q100 22 96 60Q97 82 88 90H44Q35 82 36 60Z';
  return `<span class="art"><svg viewBox="0 0 132 170" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs><linearGradient id="g${p.id}${pose}" x1="0" y1="0" x2=".5" y2="1"><stop stop-color="hsl(${p.hue + 30 + pose * 25} 30% 62%)"/><stop offset="1" stop-color="hsl(${p.hue - 15} 34% 34%)"/></linearGradient></defs>
  <rect width="132" height="170" fill="url(#g${p.id}${pose})"/><circle cx="${100 - p.id * 6}" cy="38" r="${20 + p.id % 4 * 7}" fill="#fff" opacity=".13"/>
  <g transform="translate(${66 + x} 85) scale(${s}) translate(-66 -85)"><path d="${back}" fill="${shade}"/><path d="M14 172Q18 122 52 116H80Q114 122 118 172Z" fill="hsl(${p.hue + 180} 20% 28%)"/><path d="M56 88H76V116Q66 128 56 116Z" fill="#dcb39c"/><path d="M44 60Q44 98 66 102Q88 98 88 60Q86 38 66 38Q46 38 44 60Z" fill="#f0d0bb"/>
  <path d="M53 71q5-4 9 0M70 71q5-4 9 0" stroke="#4a3535" stroke-width="2.4" fill="none" stroke-linecap="round"/><path d="M62 87q4 3 8 0" stroke="#a8675c" stroke-width="1.6" fill="none" stroke-linecap="round"/><path d="M40 68Q36 26 66 26Q96 26 92 68Q88 52 78 46Q72 58 56 57Q46 58 40 68Z" fill="${hair}"/></g></svg></span>`;
};
const visible = () => people.filter(p => (scope === '전체' || p.scope === scope) && (!series || p.series === series));
const card = p => `<button class="card${p.id === current ? ' on' : ''}" draggable="true" data-id="${p.id}">${art(p)}<b>${p.name}</b><small>${p.series}</small></button>`;
const facts = p => {
  const rows = [['생일', p.birth && p.birth + (p.soon ? `<em>${p.soon}</em>` : '')], ['키', p.height], ['성우', p.voice], ['소속', p.group]].filter(r => r[1]);
  return (rows.length ? `<dl>${rows.map(r => `<dt>${r[0]}</dt><dd>${r[1]}</dd>`).join('')}</dl>` : '<p class="none">프로필이 비어 있어요.</p>') + (p.intro ? `<p class="intro">${p.intro}</p>` : '');
};
const more = p => `<h3>등장 작품</h3><div class="works"><div class="work"><i style="background:linear-gradient(160deg,hsl(${p.hue + 40} 30% 48%),hsl(${p.hue} 36% 22%))"></i>${p.series}</div></div><h3>에셋</h3><div class="shots">${[1, 2, 3, 0].map(n => art(p, n)).join('')}</div>`;
const acts = '<div class="acts"><button class="tool filled">에셋 보기</button><button class="tool filled">편집</button></div>';

function draw() {
  const list = visible();
  if (!list.some(p => p.id === current)) current = list[0]?.id ?? -1;
  const p = people.find(v => v.id === current);
  $('#lead').innerHTML = leads[plan];
  document.querySelectorAll('[data-plan]').forEach(b => { b.classList.toggle('on', b.dataset.plan === plan); b.setAttribute('aria-pressed', b.dataset.plan === plan); });
  $('#count').textContent = list.length + '명';
  $('#scopes').innerHTML = ['전체', '만화', '게임', '영화'].map(s => `<button class="${s === scope ? 'on' : ''}" data-scope="${s}">${s}</button>`).join('');
  $('#series').textContent = (series || '모든 시리즈') + ' ▾';
  const at = $('.list')?.scrollTop ?? 0, side = $('.film')?.scrollLeft ?? 0;
  if (plan === 'a') {
    const days = list.filter(v => v.soon);
    $('#page').innerHTML = `<div class="list">${days.length ? `<div class="days"><span>다가오는 생일</span>${days.map(v => `<button class="day" data-pick="${v.id}">${art(v, 3)}${v.name}<em>${v.soon}</em></button>`).join('')}</div>` : ''}<div class="grid">${list.map(card).join('')}</div></div>
      ${p ? `<aside class="panel">${art(p)}<h2>${p.name}</h2><p class="sub">${p.original}  ·  ${p.series}</p>${facts(p)}${acts}${more(p)}</aside>` : ''}`;
    $('.list').scrollTop = at;
  } else {
    $('#page').innerHTML = `<div class="stage">${p ? `<div class="back">${art(p)}</div><div class="show">${art(p)}<div class="info"><h2>${p.name}</h2><p class="sub">${p.original}  ·  ${p.series}</p>${facts(p)}${acts}${more(p)}</div>
      <button class="step l" data-step="-1" aria-label="이전 캐릭터"><svg viewBox="0 0 16 16"><path d="M10 3L5 8L10 13"/></svg></button><button class="step r" data-step="1" aria-label="다음 캐릭터"><svg viewBox="0 0 16 16"><path d="M6 3L11 8L6 13"/></svg></button></div>` : ''}<div class="film">${list.map(card).join('')}</div></div>`;
    $('.film').scrollLeft = side;
  }
}
function menu(x, y, rows) {
  const m = $('#menu');
  m.innerHTML = rows.map(r => r ? `<button ${r[2] ? 'disabled' : ''} class="${r[3] ? 'on' : ''}">${r[0]}</button>` : '<hr>').join('');
  m.hidden = false; m.style.left = Math.min(x, 1072 - 190) + 'px'; m.style.top = Math.min(y, 800 - m.offsetHeight - 8) + 'px';
  [...m.querySelectorAll('button')].forEach((b, i) => b.onclick = () => { m.hidden = true; rows.filter(Boolean)[i][1]?.(); draw(); });
}
function move(id, to) { // Hidden people keep their places, as in the app.
  const shown = visible().map(p => p.id), slots = people.map((p, i) => shown.includes(p.id) ? i : -1).filter(i => i >= 0);
  shown.splice(shown.indexOf(id), 1); shown.splice(to, 0, id);
  const by = Object.fromEntries(people.map(p => [p.id, p])); slots.forEach((slot, i) => people[slot] = by[shown[i]]);
}
const spot = el => { const a = el.getBoundingClientRect(), b = $('main').getBoundingClientRect(), k = b.width / $('main').offsetWidth; return [(a.left - b.left) / k, (a.bottom - b.top) / k + 6]; };
document.addEventListener('click', e => {
  const t = e.target.closest('button');
  if (!e.target.closest('#menu')) $('#menu').hidden = true;
  if (!t || t.closest('#menu')) return;
  if (t.dataset.plan) { plan = t.dataset.plan; history.replaceState(null, '', '#' + plan); }
  else if (t.dataset.scope) { scope = t.dataset.scope; series = ''; }
  else if (t.dataset.id) current = +t.dataset.id;
  else if (t.dataset.pick) current = +t.dataset.pick;
  else if (t.dataset.step) { const l = visible(), i = l.findIndex(p => p.id === current); current = l[(i + +t.dataset.step + l.length) % l.length].id; }
  else if (t.id === 'series') return menu(...spot(t), ['', ...new Set(people.filter(p => scope === '전체' || p.scope === scope).map(p => p.series))].map(s => [s || '모든 시리즈', () => series = s, false, s === series]));
  else if (t.id === 'add') return menu(...spot(t), [['에셋 캐릭터에서 선택'], ['직접 등록']]);
  else return;
  draw();
});
document.addEventListener('contextmenu', e => {
  const c = e.target.closest('.card'); if (!c) return; e.preventDefault();
  const id = +c.dataset.id, l = visible(), i = l.findIndex(p => p.id === id), b = $('main').getBoundingClientRect(), k = b.width / $('main').offsetWidth;
  current = id; draw();
  menu((e.clientX - b.left) / k, (e.clientY - b.top) / k, [['에셋 보기'], ['프로필 편집'], ['대표 이미지 변경'], null, ['맨 앞으로', () => move(id, 0), !i], ['앞으로', () => move(id, i - 1), !i], ['뒤로', () => move(id, i + 1), i === l.length - 1], ['맨 뒤로', () => move(id, l.length - 1), i === l.length - 1], null, ['최애에서 제외']]);
});
let drag = -1;
document.addEventListener('dragstart', e => { const c = e.target.closest?.('.card'); if (c) { drag = +c.dataset.id; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', ''); c.classList.add('drag'); } });
document.addEventListener('dragover', e => { const c = e.target.closest?.('.card'); if (drag < 0) return; document.querySelectorAll('.before').forEach(v => v.classList.remove('before')); if (c) { e.preventDefault(); c.classList.add('before'); } });
document.addEventListener('drop', e => { const c = e.target.closest?.('.card'); if (c && drag >= 0 && +c.dataset.id !== drag) { e.preventDefault(); const l = visible().map(p => p.id).filter(id => id !== drag); move(drag, l.indexOf(+c.dataset.id)); } });
document.addEventListener('dragend', () => { drag = -1; draw(); });
const start = location.hash.slice(1); if (leads[start]) plan = start;
function fit() { const f = $('#frame'), w = f.parentElement.clientWidth - 32, k = Math.min(1, Math.max(.6, w / 1280)); f.style.transform = `scale(${k})`; f.style.marginBottom = -800 * (1 - k) + 'px'; f.style.marginRight = -1280 * (1 - k) + 'px'; }
addEventListener('resize', fit); fit(); draw();
}
