'use strict';
const $=(s,r=document)=>r.querySelector(s),$$=(s,r=document)=>[...r.querySelectorAll(s)];
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));

/* ---------- Icons ---------- */
const IC={
search:'M17.5 11a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0zM16 16l4.5 4.5',note:'M5 4h14v11l-5 5H5zM14 20v-5h5',
swap:'M7 4v15M3.5 15.5L7 19l3.5-3.5M17 20V5M13.5 8.5L17 5l3.5 3.5',pulse:'M3 12h4l3-7 4 14 3-7h4',
more:'M5 11.5v1M12 11.5v1M19 11.5v1',left:'M15 5l-7 7 7 7',right:'M9 5l7 7-7 7',down:'M6 9l6 6 6-6',
release:'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8',pay:'M3 6h18v12H3zM3 10h18',
image:'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4',heart:'M12 20s-7.5-4.6-7.5-10A4.2 4.2 0 0 1 12 7.2 4.2 4.2 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z',
check:'M5 12.5l4.5 4.5L19 7.5',info:'M20.5 12a8.5 8.5 0 1 1-17 0 8.5 8.5 0 0 1 17 0zM12 11v5M12 8v.1',
play:'M8 5v14l11-7z',pause:'M8 5v14M16 5v14',x:'M6 6l12 12M18 6L6 18',
rows:'M3 5h11v6H3zM17 5h4v6h-4zM3 14h5v5H3zM11 14h10v5H11z',grid:'M4 4h7v7H4zM13.5 4h7v7h-7zM4 13.5h7v7H4zM13.5 13.5h7v7h-7z',
cal:'M4 6h16v14H4zM4 10.5h16M8 3.5V7M16 3.5V7',list:'M4 6h16M4 12h16M4 18h16',
album:'M7 4h14v13H7zM3 8v12h13',folder:'M3 6h6l2 2h10v11H3z',inbox:'M4 13l3-8h10l3 8v6H4zM4 13h5l1 2.5h4l1-2.5h5',
all:'M4 5h16v14H4zM4 12h16M12 5v14',tag:'M4 4h8l8 8-8 8-8-8zM8 8v.1',
shuffle:'M4 7h3l10 10h3M4 17h3l3-3M14 10l3-3h3M18 4.5L20.5 7 18 9.5M18 14.5l2.5 2.5-2.5 2.5',
full:'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5',link:'M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7l1-1',
sort:'M7 5v14M3.5 15.5L7 19l3.5-3.5M13 7h8M13 12h6M13 17h4'};
const ic=(n,c='')=>`<svg class="i ${c}" viewBox="0 0 24 24" aria-hidden="true"><path d="${IC[n]}"/></svg>`;
$$('[data-ic]').forEach(e=>e.outerHTML=ic(e.dataset.ic));

/* ---------- Dates ---------- */
const TODAY='2026-12-22',WD='일월화수목금토',P2=n=>String(n).padStart(2,'0');
const dt=k=>{const[a,b,c]=k.split('-').map(Number);return new Date(a,b-1,c)};
const key=d=>`${d.getFullYear()}-${P2(d.getMonth()+1)}-${P2(d.getDate())}`;
const addD=(k,n)=>{const d=dt(k);d.setDate(d.getDate()+n);return key(d)};
const diff=k=>Math.round((dt(k)-dt(TODAY))/864e5);
const md=k=>`${+k.slice(5,7)}월 ${+k.slice(8)}일`,sd=k=>`${+k.slice(5,7)}.${+k.slice(8)}`,wd=k=>WD[dt(k).getDay()];
const dday=k=>{const n=diff(k);return n===0?'오늘':n>0?`D-${n}`:`${-n}일 전`};
const HOL={'2026-12-25':'성탄절','2027-01-01':'신정'};

/* ---------- Illustration engine: every picture is composed as an offline SVG ---------- */
const rng=s=>()=>{s|=0;s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296};
const f=v=>Math.round(v*10)/10;
const mix=(a,b,t)=>{const A=parseInt(a.slice(1),16),B=parseInt(b.slice(1),16);return'#'+[16,8,0].map(s=>Math.round((A>>s&255)*(1-t)+(B>>s&255)*t).toString(16).padStart(2,'0')).join('')};
const P=(d,c,x='')=>`<path d="${d}" fill="${c}" ${x}/>`;
const S=(d,c,w,x='')=>`<path d="${d}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" ${x}/>`;
const B=(x,y,w,h,c,x2='')=>`<rect x="${f(x)}" y="${f(y)}" width="${f(w)}" height="${f(h)}" fill="${c}" ${x2}/>`;
const O=(x,y,r,c,x2='')=>`<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${c}" ${x2}/>`;

const SER={
rail:{name:'야간열차 은하선',pal:[['#141a3c','#4a4f96','#2f3570','#1f2450','#10132e','#ffd27a'],['#3a2a5e','#ea8b7c','#7a4672','#4c2f5c','#261a3c','#ffe3a6'],['#0f2b3d','#3f8c96','#21586a','#163c4d','#0a1d29','#fff0b8']],sc:['train','window','space','window','ridge','train']},
light:{name:'등대지기의 겨울',pal:[['#8fb7c9','#eaf0ee','#6f98ad','#3f6a82','#1f3f54','#fff1c9'],['#0f2433','#3a6b80','#22485d','#173646','#0b1e2a','#ffcf70'],['#d9b6a6','#f6e6d0','#9a8f9f','#5d667f','#2e3c55','#fff6de']],sc:['lighthouse','sea','snow','lighthouse','sea']},
green:{name:'온실의 마녀',pal:[['#dfe9c6','#a3cd9b','#6ea67c','#3c7758','#1c4536','#fff3b8'],['#f3d7c4','#e79d8a','#8fa26b','#566f46','#2b3f2c','#fff0d0'],['#1d3b3a','#4f8a70','#2f6a58','#1c4a41','#0f2b29','#f6e08c']],sc:['glass','leaves','field','glass','leaves']},
rain:{name:'비의 도시 07',pal:[['#1a1f2b','#36707f','#27424f','#1b2c38','#0e1820','#ff6f7d'],['#2a1c3d','#96477a','#4c2c5c','#2e1d42','#170f26','#5fe0d8'],['#33414a','#a9b8b4','#5f7276','#3d4d54','#1e282d','#ffc84f']],sc:['city','umbrella','city','window','umbrella']},
bread:{name:'골목 탐정 단팥',pal:[['#f6c98a','#f7ead0','#d98b5a','#a6553c','#5a2e2a','#fff6df'],['#27314f','#7a6590','#473e68','#30294b','#1a172d','#ffbf69'],['#b9d3cf','#f3ecd6','#c98f63','#8a5344','#46302f','#ffe9a8']],sc:['alley','fish','alley','snow','fish']},
photo:{name:'',pal:[['#5d7f96','#e4d8c4','#7d8f98','#4d616c','#22313a','#fff4dc'],['#e0956b','#f7dba6','#8d6b6d','#534757','#241f30','#fff3cf'],['#a8bcc0','#e8ebe6','#8ea3a3','#5f7a76','#33504c','#ffffff'],['#22304a','#7d6f8f','#3e4562','#262c45','#121626','#f5e6c8']],sc:['ridge','sea','ridge','field','leaves']}};
const SK=['rail','light','green','rain','bread'];

const CH={};
[['yuzu','유즈','rail','승무원','bob','flat','#f0b24a','#3c5fa8','#2b3a78','#ffd27a','cap'],
['kai','카이','rail','승무원','short','spiky','#2c3357','#5aa0c4','#5a6399','#e8e8f4','phones'],
['mir','미르','rail','승객','long','center','#cfd8ee','#8a6fd0','#7c5fa8','#fff2c4','star'],
['oren','오렌','rail','승객','short','side','#8a4b3a','#3d2a22','#c96f4a','#f4dcc0','glasses'],
['haeon','해온','light','등대','long','side','#2d4a5e','#3f86ab','#f1ede2','#c9584c','scarf'],
['bart','바르트','light','등대','short','side','#d8d5cc','#4a5a66','#263d4d','#c9a35a','beard'],
['arin','아린','light','항구','pony','flat','#b5533c','#2f6d58','#2f5f7a','#f4e6c8',''],
['label','라벨','green','마녀','twin','center','#744479','#c0564f','#2f3b34','#e9c46a','witch'],
['sol','솔','green','마녀','buns','flat','#3f6b4e','#a66a2e','#f0d9b5','#d9705c',''],
['eden','이든','green','정원사','short','spiky','#d9c28a','#4c7a4f','#7f9f63','#fff6dc',''],
['jinseo','진서','rain','07구역','bob','side','#272c3a','#ee5f70','#1f2a35','#ff6f7d','phones'],
['roro','로로','rain','07구역','twin','flat','#5fd0c8','#c23f78','#f2f2f0','#ff6f7d',''],
['haru','하루','rain','관리국','short','center','#8b8fa3','#5a6ea8','#3b4a66','#d9e2f2','glasses'],
['pat','단팥','bread','탐정단','buns','side','#5a2e2a','#5a2a20','#d9824f','#fff0d0','scarf'],
['shu','슈','bread','탐정단','bob','center','#f3dfae','#a05a3a','#8c4f45','#fff3d8',''],
['dochi','도치','bread','이웃','short','spiky','#b37a4a','#3a2a20','#6a7f52','#f0e2c0','']
].forEach(a=>{const[id,name,s,g,back,bang,hair,eye,fit,acc,item]=a;CH[id]={id,name,s,g,back,bang,hair,eye,fit,acc,item}});
const CK=Object.keys(CH);

function bust(c,blink,smile){
  const H=c.hair,D=mix(H,'#141226',.3),sk='#f7dcc8',ss='#e2ab92',K='#2a2230',F=c.fit,FD=mix(F,'#141226',.3);
  const sh='M-55 -20C-62 -88 62 -88 55 -20C56 6 52 24 44 34L-44 34C-52 24 -56 6 -55 -20Z';
  const back={short:P(sh,D),
    bob:P('M-61 -16C-68 -92 68 -92 61 -16C67 22 66 52 52 68C30 60 -30 60 -52 68C-66 52 -67 22 -61 -16Z',D),
    long:P('M-59 -18C-66 -94 66 -94 59 -18C62 50 84 120 74 210L-74 210C-84 120 -62 50 -59 -18Z',D),
    pony:P('M26 -66C104 -96 118 30 80 118C80 52 66 2 42 -28Z',D)+P(sh,D),
    twin:P('M-46 -48C-112 -56 -120 50 -88 124C-82 70 -66 30 -50 6ZM46 -48C112 -56 120 50 88 124C82 70 66 30 50 6Z',D)+P(sh,D),
    buns:O(-45,-64,23,D)+O(45,-64,23,D)+O(-47,-68,14,H,'opacity=".6"')+O(43,-68,14,H,'opacity=".6"')+P(sh,D)}[c.back];
  const bang={
    flat:'M-52 8C-66 -86 66 -86 52 8C50 -10 47 -20 42 -28C20 -17 -20 -17 -42 -28C-47 -20 -50 -10 -52 8Z',
    side:'M-52 8C-66 -86 66 -86 52 8C50 -14 44 -30 30 -44C12 -22 -18 -13 -44 -14C-48 -8 -50 0 -52 8Z',
    spiky:'M-52 8C-66 -86 66 -86 52 8C50 -8 47 -18 42 -28L31 -11L20 -30L7 -9L-6 -30L-19 -10L-30 -29L-42 -12C-48 -8 -50 0 -52 8Z',
    center:'M-52 14C-66 -86 66 -86 52 14C48 -14 30 -34 2 -50C-30 -34 -48 -14 -52 14Z'}[c.bang];
  let g=back;
  g+=P('M-114 200C-112 126 -64 106 -16 93L16 93C64 106 112 126 114 200L118 620L-118 620Z',F)+P('M40 101C80 114 112 134 114 200L118 620L62 620C66 400 70 190 40 101Z',FD,'opacity=".55"');
  g+=P('M-16 46L16 46L18 97Q0 122 -18 97Z',ss);
  g+=P('M-24 91L0 136L24 91L15 88L0 114L-15 88Z',c.acc)+S('M0 138L0 400',FD,2.5);
  if('short pony buns twin'.includes(c.back))g+=O(-46,8,8,ss)+O(46,8,8,ss);
  g+=P('M-45 -20C-48 18 -32 46 -9 58Q0 62 9 58C32 46 48 18 45 -20C44 -62 -44 -62 -45 -20Z',sk);
  g+=P(bang,'#8a3b3b','opacity=".2" transform="translate(0 6)"');
  g+=`<ellipse cx="-29" cy="25" rx="8" ry="4.5" fill="#ee7f74" opacity=".34"/><ellipse cx="29" cy="25" rx="8" ry="4.5" fill="#ee7f74" opacity=".34"/>`;
  for(const x of[-19,19]){
    if(blink)g+=S(`M${x-9} 9Q${x} 16 ${x+9} 9`,K,2.8);
    else g+=`<ellipse cx="${x}" cy="9" rx="7" ry="9.6" fill="${mix(c.eye,'#14101e',.28)}"/><ellipse cx="${x}" cy="13" rx="4.8" ry="4.8" fill="${mix(c.eye,'#ffffff',.25)}"/><ellipse cx="${x}" cy="8" rx="3" ry="4.4" fill="#17121f"/>`+O(x-2.6,4.6,2.4,'#fff')+S(`M${x-10} 3Q${x} -5 ${x+10} 3`,K,3);
    g+=S(`M${x-8} -11Q${x} -15 ${x+8} -11`,D,2.2);
  }
  g+=S('M-1 24L1 25',ss,2.4);
  g+=smile===2?P('M-8 35Q0 38 8 35Q5 46 0 46Q-5 46 -8 35Z','#a8433f'):S(smile?'M-7 37Q0 42 7 37':'M-4 38L4 38','#8f4038',2.3);
  if(c.item==='beard')g+=P('M-45 12C-42 48 -24 66 0 74C24 66 42 48 45 12C38 31 24 33 13 31Q0 27 -13 31C-24 33 -38 31 -45 12Z',H)+S('M-7 41Q0 45 7 41','#8f4038',2.3);
  g+=P(bang,H)+S('M-35 -46C-16 -59 14 -59 33 -47','#ffffff',4.5,'opacity=".24"');
  if(c.item==='glasses')g+=S('M-5 10a14 14 0 1 1 -28 0a14 14 0 1 1 28 0M33 10a14 14 0 1 1 -28 0a14 14 0 1 1 28 0M-5 8Q0 5 5 8',K,2.4);
  if(c.item==='phones')g+=S('M-58 0C-64 -94 64 -94 58 0','#e6e6ec',6.5)+B(-67,-8,17,34,c.acc,'rx="8"')+B(50,-8,17,34,c.acc,'rx="8"');
  if(c.item==='star')g+=P('M48 24l3 8 8 3-8 3-3 8-3-8-8-3 8-3z',c.acc)+P('M-48 24l3 8 8 3-8 3-3 8-3-8-8-3 8-3z',c.acc);
  if(c.item==='scarf')g+=P('M-42 84C-20 106 20 106 42 84L50 108C22 136 -22 136 -50 108Z',c.acc)+P('M18 116L44 108L54 190L28 194Z',mix(c.acc,'#141226',.18));
  if(c.item==='cap')g+=P('M-59 -36C-62 -106 62 -106 59 -36Z',F)+P('M-64 -34C-34 -52 34 -52 64 -34C42 -22 -42 -22 -64 -34Z',FD)+S('M-58 -42C-30 -58 30 -58 58 -42',c.acc,4)+O(0,-66,7,c.acc);
  if(c.item==='witch')g+=P('M-46 -54C-32 -100 -18 -146 34 -164C22 -134 38 -92 46 -54Z',F)+S('M-45 -58Q0 -44 45 -58',c.acc,9)+`<ellipse cx="0" cy="-50" rx="94" ry="15" fill="${FD}"/>`+P('M-52 -52Q0 -38 52 -52Q30 -66 0 -66Q-30 -66 -52 -52Z',F);
  return g;
}
const figure=c=>B(-9,-16,7,17,'#1b1a26')+B(2,-16,7,17,'#1b1a26')+P('M-13 -64C-20 -44 -23 -26 -26 -10Q0 -3 26 -10C23 -26 20 -44 13 -64Z',c.fit)+P('M4 -64L13 -64C20 -44 23 -26 26 -10L10 -7Z','#101018','opacity=".25"')+(c.back==='long'?P('M-13 -80C-16 -56 -17 -44 -14 -34L14 -34C17 -44 16 -56 13 -80Z',c.hair):'')+O(0,-77,13.5,c.hair)+B(-12,-67,24,6,c.acc,'rx="3"');

const sky=(w,h)=>`<rect width="${w}" height="${h}" fill="url(#g)"/>`;
const stars=(w,h,r,n,c)=>{let s='';while(n--)s+=O(r()*w,r()*h,.6+r()*1.5,c,`opacity="${f(.3+r()*.7)}"`);return s};
const hills=(w,h,y,a,c,r,n=5)=>{let d=`M-10 ${h+5}L-10 ${f(y)}`;const st=(w+20)/n;for(let i=0;i<n;i++){const x=-10+st*(i+1);d+=`Q${f(x-st/2)} ${f(y-a*(.4+r()*.8))} ${f(x)} ${f(y+(r()-.5)*a*.5)}`}return P(d+`L${w+10} ${h+5}Z`,c)};
const peaks=(w,h,y,a,c,r,n=5)=>{let d=`M-10 ${h+5}L-10 ${f(y)}`;const st=(w+20)/n;for(let i=0;i<n;i++){const x=-10+st*i;d+=`L${f(x+st*(.35+r()*.3))} ${f(y-a*(.5+r()*.7))}L${f(x+st)} ${f(y+r()*a*.2)}`}return P(d+`L${w+10} ${h+5}Z`,c)};
const cloud=(x,y,s,c,o)=>`<g fill="${c}" opacity="${o}" transform="translate(${f(x)} ${f(y)}) scale(${f(s)})"><rect width="90" height="10" rx="5"/><rect x="18" y="-9" width="50" height="12" rx="6"/><rect x="-26" y="8" width="80" height="8" rx="4"/></g>`;
const leaf=(x,y,l,a,c,c2)=>`<g transform="translate(${f(x)} ${f(y)}) rotate(${f(a)}) scale(${f(l/100)})">${P('M0 0C28 -30 76 -24 100 0C76 24 28 30 0 0Z',c)+S('M4 0L92 0M28 0L42 -13M28 0L42 13M52 0L66 -11M52 0L66 11',c2,2)}</g>`;
const SC={
train(w,h,p,r){
  let s=sky(w,h)+stars(w,h*.6,r,45,p[5]);const mx=w*(.18+r()*.6);
  s+=O(mx,h*.24,h*.15,p[5],'opacity=".14"')+O(mx,h*.24,h*.1,p[5])+hills(w,h,h*.62,h*.16,p[2],r)+hills(w,h,h*.72,h*.12,p[3],r,4);
  const y=h*.66,q=h*.25;s+=B(-5,y,w+10,h*.4,p[4]);
  for(let x=-q*r();x<w;x+=q)s+=P(`M${f(x+q*.12)} ${h+5}L${f(x+q*.12)} ${f(y+q*.55)}A${f(q*.38)} ${f(q*.38)} 0 0 1 ${f(x+q*.88)} ${f(y+q*.55)}L${f(x+q*.88)} ${h+5}Z`,p[3]);
  const th=h*.1,e=w*.76;s+=P(`M${f(e)} ${f(y-th*.6)}L${w+10} ${f(y-th*1.3)}L${w+10} ${f(y+2)}L${f(e)} ${f(y-th*.2)}Z`,p[5],'opacity=".28"')+P(`M-10 ${f(y-th)}L${f(e-th)} ${f(y-th)}Q${f(e)} ${f(y-th)} ${f(e+th*.3)} ${f(y-3)}L-10 ${f(y-3)}Z`,mix(p[1],'#ffffff',.12))+B(-10,y-th*.28,e+th*.8,th*.1,p[5],'opacity=".8"');
  for(let x=8;x<e-th*1.5;x+=th*.86)s+=B(x,y-th*.78,th*.6,th*.36,p[5],'rx="2"');return s},
window(w,h,p,r){
  const x=w*.08,y=h*.1,a=w*.84,b=h*.6;
  let s=`<clipPath id="c"><rect x="${f(x)}" y="${f(y)}" width="${f(a)}" height="${f(b)}" rx="${f(h*.05)}"/></clipPath>`+B(0,0,w,h,p[4]);
  s+=`<g clip-path="url(#c)">${sky(w,h)+stars(w,h*.5,r,34,p[5])+O(w*(.25+r()*.5),h*.3,h*.09,p[5])+cloud(w*r()*.7,h*.38,h/420,p[5],.35)+hills(w,h,h*.56,h*.16,p[2],r)+hills(w,h,h*.66,h*.1,p[3],r,4)}${P(`M${f(x+a*.1)} ${f(y+b)}L${f(x+a*.32)} ${f(y)}L${f(x+a*.42)} ${f(y)}L${f(x+a*.2)} ${f(y+b)}Z`,'#fff','opacity=".09"')}</g>`;
  s+=`<rect x="${f(x)}" y="${f(y)}" width="${f(a)}" height="${f(b)}" rx="${f(h*.05)}" fill="none" stroke="${p[3]}" stroke-width="${f(h*.022)}"/>`+B(x-6,y+b,a+12,h*.03,p[2],'rx="4"');
  for(let i=0;i<3;i++){const u=w*(.2+i*.3);s+=S(`M${f(u)} 0L${f(u)} ${f(h*.09)}`,p[2],3)+`<circle cx="${f(u)}" cy="${f(h*.125)}" r="${f(h*.032)}" fill="none" stroke="${p[5]}" stroke-width="3.5"/>`}
  return s+B(-10,h*.82,w*.52,h*.3,p[3],'rx="16"')+B(w*.54,h*.82,w*.52,h*.3,p[3],'rx="16"')},
space(w,h,p,r){
  const m=Math.min(w,h),x=w*(.3+r()*.4),y=h*.38,q=m*.25,t=-24+r()*16;
  const ring=k=>`<g transform="translate(${f(x)} ${f(y)}) rotate(${f(t)})"><path d="M${f(-q*1.75)} 0A${f(q*1.75)} ${f(q*.42)} 0 0 ${k} ${f(q*1.75)} 0" fill="none" stroke="${p[5]}" stroke-width="${f(q*.11)}"/></g>`;
  return sky(w,h)+stars(w,h,r,80,'#fff')+ring(1)+O(x,y,q,mix(p[1],p[5],.4))+P(`M${f(x-q*.9)} ${f(y+q*.42)}A${f(q)} ${f(q)} 0 0 0 ${f(x+q)} ${f(y)}A${f(q*1.3)} ${f(q*1.1)} 0 0 1 ${f(x-q*.9)} ${f(y+q*.42)}Z`,p[2],'opacity=".7"')+ring(0)+O(w*.86,h*.16,m*.035,p[5])+hills(w,h,h*.88,h*.12,p[4],r)},
ridge(w,h,p,r){
  let s=sky(w,h)+O(w*(.2+r()*.6),h*.3,h*.08,p[5],'opacity=".95"')+cloud(w*r()*.6,h*.2,h/380,p[5],.5);
  s+=peaks(w,h,h*.58,h*.3,mix(p[2],p[1],.4),r)+peaks(w,h,h*.68,h*.24,p[2],r,4)+peaks(w,h,h*.77,h*.16,p[3],r,6)+B(0,h*.77,w,h*.3,mix(p[1],p[3],.55));
  for(let i=0;i<16;i++)s+=B(r()*w,h*(.79+r()*.2),w*(.05+r()*.2),1.6,p[5],'opacity=".4" rx="1"');return s+hills(w,h,h*.97,h*.08,p[4],r)},
lighthouse(w,h,p,r){
  const x=w*(.66+r()*.12),y=h*.2;let s=sky(w,h)+stars(w,h*.4,r,16,p[5])+cloud(w*.08,h*.3,h/340,p[5],.5);
  s+=B(0,h*.66,w,h*.4,p[3]);for(let i=0;i<26;i++)s+=B(r()*w,h*(.68+r()*.3),w*(.03+r()*.14),2,p[2],'rx="1"');
  s+=P(`M${f(x)} ${f(y+9)}L-10 ${f(h*.06)}L-10 ${f(h*.38)}Z`,p[5],'opacity=".34"')+P(`M${f(x)} ${f(y+9)}L${w+10} ${f(h*.14)}L${w+10} ${f(h*.28)}Z`,p[5],'opacity=".34"');
  s+=P(`M${f(w*.42)} ${h+5}C${f(w*.5)} ${f(h*.76)} ${f(w*.55)} ${f(h*.7)} ${f(w*.62)} ${f(h*.69)}L${w+10} ${f(h*.66)}L${w+10} ${h+5}Z`,p[4]);
  const T=(a,b,c)=>{const v=t=>h*(.032+.024*t);return P(`M${f(x-v(a))} ${f(y+h*.5*a+20)}L${f(x+v(a))} ${f(y+h*.5*a+20)}L${f(x+v(b))} ${f(y+h*.5*b+20)}L${f(x-v(b))} ${f(y+h*.5*b+20)}Z`,c)};
  s+=T(0,1,'#f4efe4')+T(.16,.36,'#c9584c')+T(.56,.76,'#c9584c');
  return s+B(x-h*.05,y+16,h*.1,6,p[4])+B(x-h*.026,y-6,h*.052,23,p[5])+P(`M${f(x-h*.042)} ${f(y-5)}L${f(x)} ${f(y-h*.055)}L${f(x+h*.042)} ${f(y-5)}Z`,'#c9584c')},
sea(w,h,p,r){
  const x=w*(.25+r()*.5),y=h*.56,q=h*.15;let s=sky(w,h)+cloud(w*r()*.4,h*.2,h/300,p[5],.55)+cloud(w*(.5+r()*.3),h*.33,h/420,p[5],.4)+O(x,y,q*1.5,p[5],'opacity=".2"')+O(x,y,q,p[5])+B(0,y,w,h,p[3])+B(0,y,w,h*.06,p[2]);
  for(let i=0;i<9;i++){const a=q*(1.7-i*.1)*(.6+r()*.5);s+=B(x-a/2,y+6+i*h*.045,a,h*.013,p[5],'rx="3" opacity=".7"')}
  for(let i=0;i<3;i++){const u=w*(.1+r()*.8),v=h*(.12+r()*.24);s+=S(`M${f(u-9)} ${f(v-4)}Q${f(u-4)} ${f(v-7)} ${f(u)} ${f(v)}Q${f(u+4)} ${f(v-7)} ${f(u+9)} ${f(v-4)}`,p[4],2)}
  return s+hills(w,h,h*.98,h*.1,p[4],r,3)},
snow(w,h,p,r){
  let s=sky(w,h)+hills(w,h,h*.56,h*.2,p[2],r)+hills(w,h,h*.7,h*.1,mix(p[1],'#ffffff',.3),r,3);
  for(let x=-10+r()*20;x<w;){const a=h*(.12+r()*.1),b=h*(.12+r()*.1),y=h*.86;s+=B(x,y-b,a,b+9,r()<.5?p[3]:p[4])+P(`M${f(x-8)} ${f(y-b)}L${f(x+a/2)} ${f(y-b-a*.5)}L${f(x+a+8)} ${f(y-b)}Z`,'#f3f5f7')+B(x+a*.2,y-b*.7,a*.22,b*.3,p[5])+B(x+a*.58,y-b*.7,a*.22,b*.3,p[5]);x+=a*(1.15+r()*.5)}
  s+=hills(w,h,h*.9,h*.04,'#eef1f4',r,3);for(let i=0;i<60;i++)s+=O(r()*w,r()*h,1+r()*2.6,'#fff','opacity=".85"');return s},
glass(w,h,p,r){
  let s=sky(w,h)+O(w*.7,h*.2,h*.1,p[5],'opacity=".8"')+hills(w,h,h*.7,h*.14,p[2],r);const c=mix(p[0],'#ffffff',.6),n=5;
  for(let i=0;i<=n;i++)s+=S(`M${f(w*i/n)} ${h}L${f(w*i/n)} ${f(h*.36)}Q${f(w*i/n)} ${f(h*.1)} ${f(w/2)} ${f(h*.02)}`,c,3,'opacity=".75"');
  s+=S(`M0 ${f(h*.36)}L${w} ${f(h*.36)}M0 ${f(h*.62)}L${w} ${f(h*.62)}`,c,3,'opacity=".75"');
  for(let i=0;i<22;i++){const k=i%2;s+=leaf(k?w+8:-8,h*(.4+r()*.65),h*(.2+r()*.2),k?180+(r()-.4)*80:(r()-.6)*80,[p[2],p[3],p[4]][i%3],p[1])}
  for(let i=0;i<7;i++)s+=O(w*r(),h*(.75+r()*.22),h*.018,p[5]);return s},
leaves(w,h,p,r){
  let s=B(0,0,w,h,p[4]);const m=Math.max(w,h);for(let i=0;i<34;i++)s+=leaf(r()*w,r()*h,m*(.2+r()*.24),r()*360,[p[3],p[3],p[2],mix(p[2],p[1],.5)][Math.min(3,i/9|0)],i<18?p[4]:p[3]);
  for(let i=0;i<9;i++){const x=r()*w,y=r()*h;for(let j=0;j<5;j++)s+=O(x+Math.cos(j*1.257)*m*.016,y+Math.sin(j*1.257)*m*.016,m*.013,p[5]);s+=O(x,y,m*.009,p[2])}return s},
field(w,h,p,r){
  let s=sky(w,h)+O(w*.3,h*.24,h*.09,p[5])+cloud(w*.5,h*.18,h/330,p[5],.6)+hills(w,h,h*.5,h*.14,p[2],r)+hills(w,h,h*.62,h*.1,p[3],r,3);
  for(let i=0;i<90;i++){const t=i/90,y=h*(.62+t*.4),x=r()*w,q=1.5+t*7;s+=S(`M${f(x)} ${f(y)}L${f(x)} ${f(y+q*4)}`,p[4],1+t)+O(x,y,q,i%3?p[5]:mix(p[0],'#e8685c',.5))+O(x,y,q*.4,p[3])}return s},
city(w,h,p,r){
  let s=sky(w,h)+O(w*.75,h*.17,h*.08,p[5],'opacity=".85"');
  [p[2],p[3],p[4]].forEach((c,l)=>{for(let x=-10;x<w;){const a=h*(.09+r()*.1),y=h*(.24+l*.17+r()*.16);s+=B(x,y,a+1,h-y,c);for(let j=0;j<10;j++)if(r()<.75)s+=B(x+a*(.14+(j%3)*.27),y+12+(j/3|0)*h*.05,a*.14,h*.018,p[5],`opacity="${f(.25+r()*.6)}"`);if(l===1&&r()<.4)s+=B(x+a*.3,y+h*.06,a*.36,h*.17,p[5],'rx="3"')+B(x+a*.4,y+h*.08,a*.16,h*.1,p[4],'rx="2"');x+=a+(l>1?h*.03:0)}});
  s+=B(0,h*.9,w,h*.1,p[4]);for(let i=0;i<14;i++)s+=B(r()*w,h*(.91+r()*.08),w*.09,2,p[5],'opacity=".4"');
  let d='';for(let i=0;i<48;i++){const x=r()*w*1.1,y=r()*h;d+=`M${f(x)} ${f(y)}l-5 22`}return s+S(d,'#fff',1.1,'opacity=".33"')},
umbrella(w,h,p,r){
  let s=B(0,0,w,h,p[3]);const m=Math.min(w,h);for(let i=0;i<24;i++)s+=B(r()*w,r()*h,w*.12,2,p[2]);
  for(let i=0;i<11;i++){const x=((i%4)+.2+r()*.6)*w/4,y=((i/4|0)+.2+r()*.6)*h/3,q=m*(.12+r()*.07),a=r()*60,c=[p[5],p[1],mix(p[1],'#ffffff',.55)][i%3];let g=O(4,7,q,'#000','opacity=".3"');
    for(let j=0;j<8;j++){const u=j*Math.PI/4,v=u+Math.PI/4;g+=P(`M0 0L${f(Math.cos(u)*q)} ${f(Math.sin(u)*q)}Q${f(Math.cos(u+.39)*q*.98)} ${f(Math.sin(u+.39)*q*.98)} ${f(Math.cos(v)*q)} ${f(Math.sin(v)*q)}Z`,j%2?c:mix(c,'#101020',.2))}
    s+=`<g transform="translate(${f(x)} ${f(y)}) rotate(${f(a)})">${g+O(0,0,q*.07,p[4])}</g>`}
  let d='';for(let i=0;i<40;i++)d+=`M${f(r()*w)} ${f(r()*h)}l-4 16`;return s+S(d,'#fff',1.1,'opacity=".35"')},
alley(w,h,p,r){
  let s=sky(w,h)+O(w*.5,h*.3,h*.1,p[5],'opacity=".8"')+B(w*.36,h*.42,w*.28,h*.5,p[2])+P(`M${f(w*.33)} ${f(h*.42)}L${f(w*.5)} ${f(h*.33)}L${f(w*.67)} ${f(h*.42)}Z`,p[4])+B(w*.45,h*.6,w*.1,h*.24,p[5]);
  s+=P(`M0 0L${f(w*.2)} 0L${f(w*.38)} ${f(h*.34)}L${f(w*.38)} ${f(h*.82)}L0 ${h}Z`,p[3])+P(`M${w} 0L${f(w*.8)} 0L${f(w*.62)} ${f(h*.34)}L${f(w*.62)} ${f(h*.82)}L${w} ${h}Z`,p[4])+P(`M0 ${h}L${f(w*.38)} ${f(h*.82)}L${f(w*.62)} ${f(h*.82)}L${w} ${h}Z`,mix(p[3],p[1],.25));
  for(let i=0;i<3;i++){const x=w*(.04+i*.11),y=h*(.4+i*.03),q=w*.075*(1-i*.16);s+=B(x,y,q,h*.13,p[5],'rx="2" opacity=".85"')+B(w-x-q,y,q,h*.13,p[5],'rx="2" opacity=".6"')+P(`M${f(x-4)} ${f(y+h*.18)}L${f(x+q+6)} ${f(y+h*.19)}L${f(x+q+10)} ${f(y+h*.23)}L${f(x-6)} ${f(y+h*.23)}Z`,i%2?'#d9604c':'#f2e4c8')}
  [.14,.25].forEach((y,k)=>{s+=S(`M0 ${f(h*y)}Q${f(w/2)} ${f(h*(y+.16))} ${w} ${f(h*y)}`,p[4],2);for(let i=1;i<6;i++){const t=i/6,v=h*(y+.32*t*(1-t));s+=O(w*t,v+h*.03,h*.05,p[5],'opacity=".22"')+O(w*t,v+h*.03,h*.026,(i+k)%2?'#ee7355':p[5])}});return s},
fish(w,h,p,r){
  let s=B(0,0,w,h,p[1]);const q=Math.min(w,h)/3.1,c=mix(p[2],'#e3a157',.45),d=mix(p[3],'#7a3f20',.4);
  for(let y=q*.2,k=0;y<h+q;y+=q*.72,k++)for(let x=(k%2)*q*.62-q*.3;x<w+q;x+=q*1.24)
    s+=`<g transform="translate(${f(x)} ${f(y)}) rotate(${f(-8+r()*16)}) scale(${f(q/88)})">${P('M2 4C16 -20 46 -20 62 -2L80 -16L76 4L82 22L62 10C46 28 16 26 2 4Z','#000','opacity=".16"')+P('M0 0C14 -22 44 -22 60 -4L78 -18L74 2L80 19L60 7C44 24 14 22 0 0Z',c)+S('M22 -13Q30 0 22 14M34 -10Q40 -3 34 3M34 3Q40 9 34 14M46 -8Q51 0 46 8M66 -7L70 -4M66 6L71 8',d,2.4)+O(12,-3,2.8,d)}</g>`;return s}};

const cache=new Map();
function art(o){
  const k=JSON.stringify(o);if(cache.has(k))return cache.get(k);
  const{w,h}=o,p=SER[o.s].pal[o.p||0],r=rng(o.seed||7),cs=(o.c||[]).map(i=>CH[i]);
  let b=SC[o.sc](w,h,p,r);
  if(cs.length&&o.m==='fig'){
    const u=h*.0036;cs.forEach((c,i)=>{const x=w*(o.x??.42)+(i-(cs.length-1)/2)*u*58;b+=`<ellipse cx="${f(x)}" cy="${f(h*.95)}" rx="${f(u*32)}" ry="${f(u*5)}" fill="#000" opacity=".28"/><g transform="translate(${f(x)} ${f(h*.95)}) scale(${f(u*100)/100})">${figure(c)}</g>`});
  }else if(cs.length){
    const u=Math.min(w,h)/(cs.length>1?268:216)*(o.k||1),y=h*(o.y??.5);
    cs.forEach((c,i)=>{const x=w*(o.x??(.5+(r()-.5)*.14))+(cs.length>1?(i?1:-1)*62*u:0),t=(r()-.5)*13,fl=r()<.5?-1:1;
      b+=`<g transform="translate(${f(x)} ${f(y+(i?9*u:0))}) rotate(${f(t)}) scale(${Math.round(fl*u*100)/100} ${Math.round(u*100)/100})">${bust(c,r()<.2,r()*3|0)}</g>`});
    b+=`<rect width="${w}" height="${h}" fill="${p[0]}" opacity=".1"/>`;
  }
  const u='data:image/svg+xml,'+encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><linearGradient id="g" x2="0" y2="1"><stop stop-color="${p[0]}"/><stop offset="1" stop-color="${p[1]}"/></linearGradient>${b}</svg>`);
  cache.set(k,u);return u;
}
const face=id=>{const k='f'+id;if(!cache.has(k)){const c=CH[id],p=SER[c.s].pal[c.id.length%2];cache.set(k,'data:image/svg+xml,'+encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="140" height="140" viewBox="-74 -82 148 148"><rect x="-74" y="-82" width="148" height="148" fill="${mix(p[1],p[0],.25)}"/>${bust(c,false,1)}</svg>`))}return cache.get(k)};
const im=(src,alt='')=>`<img src="${src}" alt="${esc(alt)}" draggable="false" decoding="sync">`;

/* ---------- Sample library ---------- */
const TT={train:['고가 위의 막차','밤을 건너는 열차'],window:['창가 자리','차창 너머'],space:['고리 행성','정거장 바깥'],ridge:['능선','호수의 아침'],lighthouse:['등대 불빛','곶의 끝'],sea:['해 지는 바다','수평선'],snow:['눈 내린 마을','첫눈'],glass:['유리 온실','온실의 오후'],leaves:['잎 그늘','무성한 여름'],field:['꽃밭','바람 부는 언덕'],city:['비 오는 07구역','젖은 네온'],umbrella:['우산들','횡단보도 위'],alley:['등불 골목','시장 뒷길'],fish:['붕어빵 한 판','팥 냄새']};
const ARTISTS=['모과','이설빈','파도상점','야간매점','온새','구월달'],ALBUMS=['배경 참고','색감','표지 후보','겨울 모음'],FOLDERS=['수집/2026-12','수집/2026-11','작업/참고','스캔'];
const ITEMS=[],BY={},ID={};
{
  const r=rng(2212),pick=a=>a[r()*a.length|0];let id=1000;
  for(let d='2026-11-09';d<=TODAY;d=addD(d,1)){
    const n=d===TODAY?9:Math.max(0,Math.round(r()*13.5-1));
    for(let j=0;j<n;j++){
      const q=r(),photo=q<.12,s=photo?'photo':q<.38?'rail':q<.55?'light':q<.7?'green':q<.87?'rain':'bread',pool=CK.filter(k=>CH[k].s===s),v=r();
      let c=photo||v<.16?[]:[pick(pool)];if(!photo&&v>.76){const e=pick(pool.filter(k=>k!==c[0]));c.push(e)}
      const vid=r()<.13,ra=vid?pick([16/9,16/9,9/16]):photo?pick([3/2,4/3,2/3]):pick([2/3,3/4,1,4/3,4/5,16/10,5/7]);
      const h=Math.round(400/Math.sqrt(ra)),w=Math.round(h*ra),sc=pick(SER[s].sc);
      const fig=c.length&&!['window','umbrella','fish','leaves','space'].includes(sc)&&r()<.36,t=pick(TT[sc]);
      const sorted=!(diff(d)>-9&&!photo&&r()<.2),W=Math.round((ra>=1?2400+r()*1700:(2400+r()*1700)*ra)/8)*8;
      const it={id:'a'+(++id),date:d,time:`${P2(9+j*13/Math.max(n,1)|0)}:${P2(r()*60|0)}`,kind:vid?'영상':photo?'사진':'일러스트',series:sorted&&!photo?s:null,chars:sorted?c:[],
        title:sorted&&c.length?`${c.map(k=>CH[k].name).join(' · ')}, ${t}`:t,artist:photo?'직접 촬영':pick(ARTISTS),album:r()<.3?pick(ALBUMS):null,folder:r()<.75?(d<'2026-12'?FOLDERS[1]:FOLDERS[0]):pick(FOLDERS.slice(2)),
        fav:r()<.16,mb:f(vid?14+r()*70:1.2+r()*8),W,H:Math.round(W/ra),ra,dur:vid?8+(r()*40|0):0,sorted,bg:SER[s].pal[0][2],
        art:{s,p:r()*SER[s].pal.length|0,sc,c,m:fig?'fig':'bust',seed:id,w,h}};
      it.bg=SER[s].pal[it.art.p][2];ITEMS.push(it);ID[it.id]=it;(BY[d]??=[]).push(it);
    }
  }
}
const src=it=>art(it.art),saved=d=>BY[d]||[];
const count=fn=>ITEMS.reduce((n,i)=>n+(fn(i)?1:0),0);

let EV=[];
const rel=(date,title,type,s,p,sc,c,watch=true)=>EV.push({id:'r'+EV.length,date,k:'release',title,type,watch,a:{s,p,sc,c,seed:EV.length+40}});
const pay=(date,title,amt)=>EV.push({id:'p'+EV.length,date,k:'pay',title,amt});
const memo=(date,title)=>{const e={id:'m'+EV.length+Math.random().toString(36).slice(2,6),date,k:'memo',title};EV.push(e);return e};
rel('2026-11-12','야간열차 은하선 6권','만화','rail',1,'window',['oren']);rel('2026-11-27','온실의 마녀 드라마 CD','음반','green',2,'leaves',['sol']);
rel('2026-12-03','온실의 마녀 4권','만화','green',0,'glass',['label']);rel('2026-12-11','골목 탐정 단팥 시즌 2','애니','bread',1,'alley',['pat','shu']);
rel('2026-12-18','비의 도시 07 사운드트랙','음반','rain',1,'umbrella',['roro']);rel('2026-12-22','등대지기의 겨울 화보집','화집','light',2,'lighthouse',['haeon']);
rel('2026-12-24','야간열차 은하선 7권','만화','rail',0,'train',['yuzu','kai']);rel('2026-12-29','비의 도시 07 리마스터','게임','rain',0,'city',['jinseo']);
rel('2027-01-08','온실의 마녀 극장판','영화','green',1,'field',['label','eden']);rel('2027-01-14','골목 탐정 단팥 2권','만화','bread',0,'alley',['pat']);
rel('2027-01-21','등대지기의 겨울 2부','게임','light',1,'sea',['arin']);rel('2027-01-28','야간열차 은하선 설정집','화집','rail',2,'space',['mir']);
rel('2026-12-23','슈의 아침 반죽','만화','bread',2,'fish',['shu'],false);rel('2026-12-26','관리국 하루 일지','소설','rain',2,'city',['haru'],false);rel('2026-12-30','바르트의 항해도','화집','light',0,'sea',['bart'],false);
pay('2026-11-05','클라우드 보관 2TB',11900);pay('2026-11-15','만화 구독',9900);pay('2026-12-05','클라우드 보관 2TB',11900);pay('2026-12-15','만화 구독',9900);
pay('2026-12-26','리마스터 예약 잔금',54800);pay('2027-01-05','클라우드 보관 2TB',11900);pay('2027-01-15','만화 구독',9900);
memo('2026-11-24','스캔 폴더 이름 정리');memo('2026-12-09','겨울 배경 참고 따로 모으기');memo('2026-12-22','은하선 7권 한정판 수령 매장 확인');memo('2026-12-31','올해의 그림 100장 고르기');
const evOn=d=>EV.filter(e=>e.date===d&&(e.k!=='release'||e.watch)).sort((a,b)=>'release pay memo'.indexOf(a.k)-'release pay memo'.indexOf(b.k));
const relArt=(e,v)=>art({...e.a,...(v==='wide'?{w:660,h:260,x:.76,y:.52,k:.98}:v==='cell'?{w:300,h:210,x:.6,y:.46}:{w:240,h:340,y:.48,x:.5})});
const won=n=>n.toLocaleString('ko-KR')+'원';
