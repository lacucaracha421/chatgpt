const $ = selector => document.querySelector(selector);
const paths = {
  book: 'M12 6Q7 3 2 5V20Q7 18 12 21Q17 18 22 20V5Q17 3 12 6V21',
  home: 'M3 10L12 3L21 10V21H14V14H10V21H3Z',
  layers: 'M2 7L12 2L22 7L12 12ZM2 12L12 17L22 12M2 17L12 22L22 17',
  image: 'M3 4H21V20H3ZM3 17L9 11L14 16L17 13L21 17M15 8H16V9H15Z',
  search: 'M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10M15 15L21 21',
  folder: 'M2 5H10L12 8H22V20H2Z',
  people: 'M14 8A4 4 0 1 1 6 8A4 4 0 1 1 14 8M3 21Q3 15 10 15T17 21M17 5Q22 9 17 12M19 15Q22 17 22 20',
  tray: 'M2 14L6 4H18L22 14V20H2ZM2 14H8L10 17H14L16 14H22',
  gear: 'M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12M15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12',
  heart: 'M12 21L3 12C-2 4 8 0 12 7C16 0 26 4 21 12Z',
  grid: 'M3 3H10V10H3ZM14 3H21V10H14ZM3 14H10V21H3ZM14 14H21V21H14Z',
  left: 'M15 5L8 12L15 19', right: 'M9 5L16 12L9 19', down: 'M6 9L12 15L18 9',
  plus: 'M5 12H19M12 5V19', close: 'M5 5L19 19M5 19L19 5',
  check: 'M4 12L10 18L20 6',
  ready: 'M22 12A10 10 0 1 1 2 12A10 10 0 1 1 22 12M7.5 12L11 15.5L17 9',
  star: 'M12 2L15 8.5L22 9.5L17 14.5L18.2 21.5L12 18L5.8 21.5L7 14.5L2 9.5L9 8.5Z',
  expand: 'M4 10V4H10M14 4H20V10M20 14V20H14M10 20H4V14',
  spark: 'M10 4Q11 12 18 13Q11 14 10 22Q9 14 2 13Q9 12 10 4ZM19 2V8M16 5H22',
  info: 'M22 12A10 10 0 1 1 2 12A10 10 0 1 1 22 12M12 11V16M12 7V7.5',
  crop: 'M6 2V18H22M2 6H18V22'
};
function icon(name) {
  return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' + paths[name] + '"/></svg>';
}
document.querySelectorAll('[data-icon]').forEach(el => el.outerHTML = icon(el.dataset.icon));

// The twelve sample portraits share one 4 x 3 sheet. Local files stay in memory.
function paint(element, item) {
  if (!item) {
    element.style.backgroundImage = 'none';
    return;
  }
  const n = item.sample;
  element.style.backgroundImage = item.url ? 'url("' + item.url + '")' : 'url("sera.webp")';
  element.style.backgroundSize = item.url ? 'cover' : '404% 303%';
  element.style.backgroundPosition = item.url ? 'center' :
    ((n % 4 * 101 + .5) / 304 * 100) + '% ' + ((Math.floor(n / 4) * 101 + .5) / 203 * 100) + '%';
}
for (let i = 0; i < 36; i++) {
  const tile = document.createElement('div');
  paint(tile, {sample: (i * 7 + 3) % 12});
  $('#wall').append(tile);
}

const series = $('#series'), group = $('#group'), field = $('#character');
const editor = $('#editor'), viewer = $('#viewer'), grid = $('#grid');
const groups = { '별의 연대기': ['왕립 기사단', '마법 학회', '황실'], '기타 게임': ['하늘 정원', '달빛 항구'], '오리지널': [] };
const registered = { '별의 연대기': ['루나', '레온'], '기타 게임': ['에린'], '오리지널': [] };
const recognitionMinimum = 5;
const recommended = [0, 1, 2, 3, 4, 6, 7, 8];
let items = [], cover, current, drawing, anchor;
const refs = () => items.filter(item => item.reference);
const nameTaken = () => registered[series.value].includes(field.value.trim());
const canRecognize = () => refs().length >= recognitionMinimum;
function options(select, values) {
  select.replaceChildren(...values.map(value => new Option(value || '그룹 없음', value)));
}
function updateGroups() {
  options(group, ['', ...groups[series.value]]);
}
function start(count) {
  items.forEach(item => { if (item.url) URL.revokeObjectURL(item.url); });
  items = Array.from({length: count}, (_, sample) => ({sample, reference: recommended.includes(sample)}));
  cover = items[0];
  field.value = count ? '세라' : '';
  options(series, Object.keys(groups));
  updateGroups();
  if (count) group.selectedIndex = 1;
  $('#history').checked = false;
  draw();
  editor.showModal();
  field.setSelectionRange(field.value.length, field.value.length);
  $('.columns').scrollTop = grid.scrollTop = 0;
}
$('#restart').onclick = () => start(12);
$('#blank').onclick = () => start(0);
$('#cancel').onclick = $('#close').onclick = () => editor.close();
document.querySelectorAll('[data-close]').forEach(button => button.onclick = () => button.closest('dialog').close());
field.oninput = validate;
field.onkeydown = event => {
  if (!event.isComposing && event.key === 'Enter') $('#create').click();
};
function validate() {
  $('#duplicate').hidden = !nameTaken();
  field.setAttribute('aria-invalid', String(nameTaken()));
  $('#create').disabled = !field.value.trim() || nameTaken();
}
series.onchange = () => { updateGroups(); validate(); };
$('#addGroup').onclick = () => {
  $('#groupName').value = '';
  $('#groupName').setCustomValidity('');
  $('#newGroup').showModal();
};
$('#groupName').oninput = event => event.target.setCustomValidity('');
$('#newGroup form').onsubmit = event => {
  event.preventDefault();
  const input = $('#groupName'), name = input.value.trim();
  if (!name || groups[series.value].includes(name)) {
    input.setCustomValidity(name ? '같은 이름의 그룹이 있습니다.' : '그룹 이름을 입력하십시오.');
    input.reportValidity();
    return;
  }
  groups[series.value].push(name);
  updateGroups();
  group.value = name;
  $('#newGroup').close();
  group.focus();
};

function tool(css, label, symbol, action) {
  const button = document.createElement('button');
  button.className = css;
  button.title = label;
  button.setAttribute('aria-label', label);
  button.innerHTML = icon(symbol);
  button.onclick = action;
  return button;
}
function draw() {
  grid.replaceChildren();
  items.forEach((item, index) => {
    const tile = document.createElement('div');
    tile.className = 'tile';
    const title = (index + 1) + '번 이미지';
    const photo = tool('photo', title + ' 레퍼런스', 'check', () => {
      if (!item.reference && refs().length >= 25) {
        $('#hint').textContent = '레퍼런스는 최대 25장까지 선택할 수 있습니다.';
        return;
      }
      item.reference = !item.reference;
      update();
    });
    paint(photo, item);
    const star = tool('overlay pick', title + ' 대표로 지정', 'star', () => { cover = item; update(); });
    const expand = tool('overlay expand', title + ' 크게 보기', 'expand', () => view(item));
    tile.append(photo, star, expand);
    grid.append(tile);
  });
  if (!items.length) grid.innerHTML = '<div class="empty">' + icon('image') + '이미지를 추가하거나 이름만으로 시작할 수 있습니다.</div>';
  update();
}
function update() {
  const n = refs().length, ready = canRecognize();
  items.forEach((item, i) => {
    const [photo, star] = grid.children[i].children;
    photo.setAttribute('aria-pressed', String(item.reference));
    photo.innerHTML = '<span class="mark">' + (item.reference ? icon('check') : '') + '</span>';
    star.setAttribute('aria-pressed', String(item === cover));
  });
  const hero = $('#cover');
  paint(hero, cover);
  hero.setAttribute('aria-label', cover ? '대표 이미지 크게 보기' : '대표 이미지 추가');
  hero.innerHTML = cover ? '<span class="caption">' + icon('star') + '대표 이미지</span><span class="overlay">' + icon('expand') + '</span>' : icon('plus') + '이미지 추가';
  $('#total').textContent = items.length + '장';
  $('#refs').textContent = '레퍼런스 ' + n + '장';
  if (items.length > 25) $('#refs').textContent += ' / 최대 25장';
  $('#suggest').hidden = !items.length;
  $('#suggestLabel').textContent = items.length <= recommended.length ? '전체 선택' : '추천 ' + recommended.length + '장';
  $('#clear').hidden = !items.length;
  $('#clear').disabled = !n;
  $('#status').classList.toggle('ready', ready);
  $('#status').innerHTML = ready ? icon('ready') + '자동 인식 켜짐' : icon('info') + '수동 분류';
  $('#reason').textContent = ready
    ? '레퍼런스 최소 ' + recognitionMinimum + '장 · 권장 ' + recommended.length + '장'
    : '레퍼런스 ' + (recognitionMinimum - n) + '장을 더 선택하면 자동 인식이 켜집니다.';
  $('#history').disabled = !ready;
  if (!ready) $('#history').checked = false;
  $('#hint').innerHTML = items.length ? icon('star') + '대표 이미지 지정　 ' + icon('expand') + '인물 영역 지정 · 이미지 빼기' : '나중에 캐릭터 설정에서 이미지를 추가할 수 있습니다.';
  $('#add').disabled = items.length >= 200;
  validate();
}
$('#clear').onclick = () => { items.forEach(item => item.reference = false); update(); };
$('#suggest').onclick = () => {
  const priority = item => Number(recommended.includes(item.sample));
  const picks = new Set([...items].sort((a, b) => priority(b) - priority(a)).slice(0, recommended.length));
  items.forEach(item => item.reference = picks.has(item));
  update();
};
$('#cover').onclick = () => cover ? view(cover) : $('#add').click();
$('#add').onclick = () => $('#files').click();
$('#files').onchange = async event => {
  const files = Array.from(event.target.files);
  event.target.value = '';
  const target = items;
  let skipped = 0;
  for (const file of files) {
    if (target !== items || !editor.open) return;
    if (items.length >= 200 || !file.type.startsWith('image/')) { skipped++; continue; }
    const url = URL.createObjectURL(file);
    const image = new Image();
    image.src = url;
    try { await image.decode(); }
    catch { URL.revokeObjectURL(url); skipped++; continue; }
    if (target !== items || !editor.open) { URL.revokeObjectURL(url); return; }
    items.push({url, aspect: image.naturalWidth / image.naturalHeight, reference: false});
  }
  cover ??= items[0];
  draw();
  grid.scrollTop = grid.scrollHeight;
  if (skipped) $('#hint').textContent = skipped + '개 제외 · 표시 가능한 이미지만 최대 200장까지 추가됩니다.';
};

const zoom = $('#zoom');
function view(item) {
  current = item;
  drawing = false;
  anchor = null;
  paint(zoom, item);
  const ratio = item.aspect || .75;
  zoom.style.aspectRatio = ratio;
  zoom.style.width = 'min(60vw, ' + (52 * ratio) + 'dvh, 400px)';
  $('#position').textContent = '이미지 ' + (items.indexOf(item) + 1) + ' / ' + items.length;
  $('#previous').disabled = $('#next').disabled = items.length < 2;
  $('#setCover').disabled = cover === item;
  $('#setCover').textContent = cover === item ? '대표 이미지' : '대표로 지정';
  showRegion(item.region);
  if (!viewer.open) viewer.showModal();
}
function showRegion(box) {
  const region = $('#region');
  region.hidden = !box;
  if (box) Object.assign(region.style, box);
  zoom.classList.toggle('drawing', drawing);
  $('#cropHelp').textContent = drawing ? '이미지에서 인물 영역을 드래그해 지정하십시오.' :
    box ? '체크한 레퍼런스에서 지정한 인물만 인식합니다.' : '여러 인물이 있으면 인식할 영역을 지정할 수 있습니다.';
  $('#regionButton').innerHTML = icon('crop') + (drawing ? '지정 취소' : box ? '영역 해제' : '인물 영역 지정');
}
$('#regionButton').onclick = () => {
  if (current.region) current.region = null;
  else drawing = !drawing;
  showRegion(current.region);
};
zoom.onpointerdown = event => {
  if (!drawing) return;
  zoom.setPointerCapture(event.pointerId);
  anchor = [event.offsetX, event.offsetY];
};
function regionAt(event) {
  const x = Math.min(zoom.clientWidth, Math.max(0, event.offsetX));
  const y = Math.min(zoom.clientHeight, Math.max(0, event.offsetY));
  const [a,b] = anchor;
  return {left: Math.min(x,a) + 'px', top: Math.min(y,b) + 'px', width: Math.abs(x-a) + 'px', height: Math.abs(y-b) + 'px'};
}
zoom.onpointermove = event => { if (anchor) showRegion(regionAt(event)); };
zoom.onpointerup = event => {
  if (!anchor) return;
  const box = regionAt(event);
  anchor = null;
  if (parseFloat(box.width) >= 10 && parseFloat(box.height) >= 10) {
    for (const k of ['left','top','width','height']) {
      const dimension = ['left','width'].includes(k) ? zoom.clientWidth : zoom.clientHeight;
      box[k] = parseFloat(box[k]) / dimension * 100 + '%';
    }
    current.region = box;
    drawing = false;
  }
  showRegion(current.region);
};
zoom.onpointercancel = () => { anchor = null; showRegion(current.region); };
function step(offset) { view(items[(items.indexOf(current) + items.length + offset) % items.length]); }
$('#previous').onclick = () => step(-1);
$('#next').onclick = () => step(1);
viewer.onkeydown = event => {
  if (event.key === 'ArrowLeft') step(-1);
  if (event.key === 'ArrowRight') step(1);
};
$('#setCover').onclick = () => { cover = current; update(); viewer.close(); };
$('#remove').onclick = () => {
  items.splice(items.indexOf(current),1);
  if (cover === current) cover = items[0];
  if (current.url) URL.revokeObjectURL(current.url);
  viewer.close();
  draw();
  $('#cover').focus();
};

$('#create').onclick = () => {
  editor.close();
  $('.resultArt').hidden = !cover;
  paint($('.resultArt'), cover);
  $('#resultTitle').textContent = field.value.trim();
  $('#summary').textContent = series.value + '　›　' + (group.value || '그룹 없음') +
    '\n이미지 ' + items.length + '장 연결 · 레퍼런스 ' + refs().length + '장\n' +
    (canRecognize() ? '자동 인식 켜짐' : '수동 분류') + ($('#history').checked ? ' · 과거 미분류 이미지 포함' : '');
  $('#result').showModal();
};
$('#edit').onclick = () => { $('#result').close(); editor.showModal(); };
start(12);
