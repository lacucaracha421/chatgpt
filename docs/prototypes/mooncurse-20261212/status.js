const $ = selector => document.querySelector(selector);
const sprites = {
  moon:'00001111000/00111000000/01110000000/01100000010/11100000111/11100000010/11110000000/01111000001/01111111110/00111111100/00001110000',
  heart:'01110001110/11111011111/11011111111/11011111111/11111111111/01111111110/00111111100/00011111000/00001110000/00000100000',
  star:'00000100000/00000100000/00001110000/01001110010/00111111100/11111011111/00111111100/01001110010/00001110000/00000100000/00000100000',
  drop:'00000100000/00000100000/00001110000/00011111000/00111111100/01101111110/01101111110/01110111110/01111111110/00111111100/00011111000',
  gem:'00000100000/00001110000/00011011000/00111011100/01111011110/11111011111/01111011110/00111011100/00011011000/00001110000/00000100000',
  seal:'10000100001/11001110011/01111111110/01100000110/11011011011/11011011011/01100100110/00111111100/00010101000/00011111000',
  shield:'00001110000/01111111110/11111000001/11111000001/11111000001/01111000010/01111000010/00111000100/00011001000/00001110000',
  eye:'00000000000/00011111000/00100000100/01001110010/10011111001/01001110010/00100000100/00011111000/00000000000'
};
function icon(key,color='#f3cf8e'){
  const pixels=sprites[key].split('/').map((row,y)=>[...row].map((bit,x)=>
    bit==='1' ? `M${x} ${y}h1v1h-1z` : '').join('')).join('');
  return `<svg aria-hidden="true" viewBox="0 0 11 11" shape-rendering="crispEdges"><path fill="${color}" d="${pixels}"/></svg>`;
}
const tabs=['기본 능력','에로 스테이터스','저주 각인'];
const stats=[
  ['생명력',182,240,'heart','#f57787'],['마력',96,128,'drop','#74bbff'],
  ['공격력',43,100,'star','#ffc26a'],['방어력',58,100,'shield','#87d9cb'],
  ['마법력',72,100,'gem','#bba2ff'],['정신력',80,100,'eye','#9bb1ff'],
  ['흥분도',48,100,'heart','#ff608e'],['감도',55,100,'star','#f293ce'],
  ['성욕',46,100,'drop','#ee7fb6'],['수치심',64,100,'eye','#a890f5'],
  ['타락도',35,100,'moon','#be77f6'],['유혹 저항',56,100,'shield','#79cbdc']
].map(([name,base,max,sprite,color])=>({name,base,max,sprite,color}));
const curses=[
  {name:'몽마의 입맞춤',sprite:'heart',rank:2,mods:{흥분도:24,감도:16},text:'꿈속의 입맞춤이 깨어난 뒤에도 입술에 열기를 남긴다.'},
  {name:'가시의 코르셋',sprite:'gem',rank:1,mods:{방어력:10,수치심:-12,성욕:15},text:'검은 가시가 몸을 조일수록 갑옷은 단단해지고 욕망은 깊어진다.'},
  {name:'음욕의 낙인',sprite:'seal',rank:3,mods:{타락도:18,'유혹 저항':-20,정신력:-12,마법력:14},text:'아랫배의 문양이 마력을 증폭시키며 유혹에 맞설 의지를 갉아먹는다.'}
];
const state={tab:1,row:0,sealed:new Set()};
const signed=n=>n>0?'+'+n:String(n);
function value(stat){
  const delta=curses.reduce((sum,c,i)=>sum+(state.sealed.has(i)?0:c.mods[stat.name]||0),0);
  return Math.min(stat.max,Math.max(0,stat.base+delta));
}
function render(){
  const {tab,row,sealed}=state;
  const list=tab===2?curses:stats.slice(tab*6,tab*6+6);
  const current=list[row];
  const id=tab===2?row:curses.findIndex(c=>current.name in c.mods);
  const curse=curses[id];
  const locked=sealed.has(id);
  $('nav').innerHTML=tabs.map((name,i)=>`<button data-tab="${i}" aria-pressed="${tab===i}">${icon(['shield','heart','seal'][i],i===1?'#ff86ad':'#efcf92')}${name}</button>`).join('');
  $('#sheet').innerHTML=`<h2>${['전투 능력','에로 수치','새겨진 저주'][tab]}<span>${['ABILITIES','EROS','CURSES'][tab]}　◆　0${tab+1}</span></h2>`+
    list.map((item,i)=>{
      const start=`<button class="row" data-row="${i}" aria-pressed="${row===i}">${icon(item.sprite,item.color||'#ff89b2')}`;
      if(tab===2) return start+`${item.name}<span style="margin-left:auto" class="gold">Lv.${item.rank}</span>　${sealed.has(i)?'봉인':'발동'}</button>`;
      const n=value(item), d=n-item.base;
      return start+`<span class="label">${item.name}</span><span class="track"><i style="width:${100*n/item.max}%;--fill:${item.color}"></i></span>
        <span class="value">${n}<em> / ${item.max}</em></span><span class="delta">${d?signed(d):''}</span></button>`;
    }).join('')+(tab===2?`<div class="summary"><h2>저주 효과</h2>${Object.entries(curse.mods).map(([k,v])=>k+' '+signed(v)).join('　')}</div>`:'');
  $('.detail').innerHTML=curse?`<div>${icon('seal','#fc89aa')}${curse.name} <small>Lv.${curse.rank}</small></div>
    <p>${curse.text}</p><div class="hint">${locked?'봉인 중':tab===2?'발동 중':current.name+' '+current.base+' '+signed(curse.mods[current.name])+' = '+value(current)}　·　활성 저주 ${curses.length-sealed.size}개
    <button data-toggle="${id}">${locked?'봉인 해제':'저주 봉인'}</button></div>`:
    `<div>${icon(current.sprite,current.color)}${current.name}</div><p>현재 이 능력치에 영향을 주는 저주가 없습니다.</p><div class="hint">기본 수치　${current.base}</div>`;
}
function select(tab,row){
  state.tab=tab;
  state.row=row;
  render();
}
function toggle(id){
  if(state.sealed.has(id))state.sealed.delete(id);
  else state.sealed.add(id);
  render();
}
document.addEventListener('click',e=>{
  const button=e.target.closest('button');
  if(!button)return;
  const {tab,row,toggle:id}=button.dataset;
  if(button.id==='reset'){state.sealed.clear();select(1,0);return}
  if(tab!==undefined)select(+tab,0);
  if(row!==undefined)select(state.tab,+row);
  if(id!==undefined)toggle(+id);
  const selector=tab!==undefined?'nav [aria-pressed=true]':row!==undefined?'.row[aria-pressed=true]':'[data-toggle]';
  $(selector)?.focus({preventScroll:true});
});
document.addEventListener('keydown',e=>{
  if(e.altKey||e.ctrlKey||e.metaKey)return;
  const {tab,row}=state;
  const len=tab===2?curses.length:6;
  if(e.key==='Enter' && !e.target.matches('#reset,[data-toggle]')){
    e.preventDefault();
    if(!e.repeat)$('[data-toggle]')?.click();
    return;
  }
  if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return;
  e.preventDefault();
  if(e.key==='ArrowLeft'||e.key==='ArrowRight')select((tab+(e.key==='ArrowLeft'?2:1))%3,0);
  else select(tab,(row+(e.key==='ArrowUp'?len-1:1))%len);
  $('.row[aria-pressed=true]').focus();
});
$('#moon').innerHTML=icon('moon');
render();
