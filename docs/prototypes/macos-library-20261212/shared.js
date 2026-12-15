'use strict';
const $ = s => document.querySelector(s);
const all = s => [...document.querySelectorAll(s)];
const paths = {
 sidebar:'M8 4v16M5 4h14a2 2 0 012 2v12a2 2 0 01-2 2H5a2 2 0 01-2-2V6a2 2 0 012-2Z',
 panel:'M16 4v16M5 4h14a2 2 0 012 2v12a2 2 0 01-2 2H5a2 2 0 01-2-2V6a2 2 0 012-2Z',
 left:'m15 5-7 7 7 7',right:'m9 5 7 7-7 7',
 list:'M8 6h13M8 12h13M8 18h13M3 6h.6M3 12h.6M3 18h.6',
 grid:'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
 sort:'M7 4v16m-4-4 4 4 4-4M17 20V4m-4 4 4-4 4 4',
 search:'M16.5 10A6.8 6.8 0 113 10a6.8 6.8 0 0113.5 0ZM15 15l6 6',
 minus:'M4 12h16',plus:'M4 12h16M12 4v16',
 moon:'M20.7 14.2A9 9 0 019.8 3.3a9 9 0 1010.9 10.9Z',
 sun:'M17 12a5 5 0 11-10 0 5 5 0 0110 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.4 1.4M17.6 17.6 19 19M5 19l1.4-1.4M17.6 6.4 19 5',
 cancel:'M21 12a9 9 0 11-18 0 9 9 0 0118 0ZM9 9l6 6m0-6-6 6',
 heart:'M20.8 6.7c2.2 4.7-3.1 9.6-8.8 13.4C6.3 16.3 1 11.4 3.2 6.7c1.7-3.5 6.6-3.7 8.8.1 2.2-3.8 7.1-3.6 8.8-.1Z',
 help:'M21 12a9 9 0 11-18 0 9 9 0 0118 0ZM9.7 9.1a2.4 2.4 0 114 1.7c-1.2 1-1.7 1.1-1.7 2.6m0 3h.01',
 eye:'M1.8 12S5 5.6 12 5.6 22.2 12 22.2 12 19 18.4 12 18.4 1.8 12 1.8 12ZM15.2 12a3.2 3.2 0 11-6.4 0 3.2 3.2 0 016.4 0Z',
 books:'M3 4h4v16H3zM9 4h4v16H9zM15 5l4-1 3 15-4 1Z',
 game:'M8.3 6h7.4c3 0 4 2.2 5.6 10 .6 3-2.6 4-4.2 1.8L15 15H9l-2.1 2.8c-1.6 2.2-4.8 1.2-4.2-1.8C4.3 8.2 5.3 6 8.3 6ZM6 11h4m-2-2v4m7-1h.1m2-2h.1',
 film:'M4 4h16v16H4zM8 4v16m8-16v16M4 9h4m-4 6h4m8-6h4m-4 6h4M8 12h8',
 comic:'M12 7c-3-2-6-2-10-2v13c4 0 7 0 10 2 3-2 6-2 10-2V5c-4 0-7 0-10 2v13',
 recent:'M3 10a9 9 0 119 11 9 9 0 01-8-5M2 5l1 5 5-1M12 7v5l3 2',
 reference:'M4 6h4V3h13v13h-3M3 7h14v14H3zM4 18l4-5 4 4 2-2 3 3M12 11h.1',
 star:'m12 2 3 6.5 7 .9-5.2 5 1.3 7-6.1-3.5-6.1 3.5 1.3-7-5.2-5 7-.9Z',
};
function icon(name){return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+paths[name]+'"/></svg>'}
all('[data-icon]').forEach(n=>{n.innerHTML=icon(n.dataset.icon);if(n.ariaLabel)n.title=n.ariaLabel});

// Local, fictional data. The illustration atlas contains four columns and three rows.
const works=[
 ['파도가 지나간 뒤','After Tide','만화','아오이 하루',2024,'1–8권',5,1,1,'여름 · 청춘','마지막 장의 등대와 첫 장의 바다가 이어진다. 다음에는 둘을 나란히 놓고 보고 싶다.'],
 ['잿불','Ember','게임','Studio Kuro',2025,'PC',4,0,1,'액션 · 시대극','바람이 불 때마다 달라지는 먹선이 좋다.'],
 ['라일락의 계절','Lilac','만화','우미 소라',2023,'1–5권',5,1,2,'일상 · 로맨스',''],
 ['궤도','Orbit','영화','에밀 강',2026,'122분',0,0,0,'우주 · SF','주말에 큰 화면으로 보기.'],
 ['이끼 숲의 노래','Moss','게임','Fern & Field',2024,'Switch',4,1,1,'모험 · 판타지','오래된 사원에서 등불을 찾았다.'],
 ['햇살이 머문 방','Sunroom','영화','로사 리',2022,'106분',4,0,2,'여름 · 여행',''],
 ['자정의 거리','Midnight','영화','하세 유',2025,'98분',5,1,2,'도시 · 드라마','비 내리는 골목의 색이 오래 남는다.'],
 ['설원 너머','Snowline','만화','시노 유키',2021,'1–3권',0,0,0,'여행 · 일상',''],
 ['릴레이','Relay','만화','나가이 소우',2020,'1–12권',4,0,2,'스포츠 · 청춘',''],
 ['저녁별','Vesper','게임','Bell Tower',2026,'PS5',0,0,0,'액션 · 판타지',''],
 ['복숭아 레코드','Peach','만화','윤여름',2025,'1–2권',5,1,2,'일상 · 음악','고양이가 나오는 페이지를 다시 보자.'],
 ['북쪽으로','North','영화','하나 린',2022,'114분',3,0,1,'여행 · 드라마','']
].map(([title,en,kind,by,year,format,rating,favorite,status,tags,memo],id)=>({
 id,title,en,kind,by,year,format,rating,favorite:!!favorite,status,tags:tags.split(' · '),memo
}));
function art(w){
 const x=(w.id%4*101.25+.625)/305*100,y=(Math.floor(w.id/4)*101.25+.625)/203.75*100;
 return '<span class="art" aria-hidden="true" style="--x:'+x+'%;--y:'+y+'%"></span>';
}
