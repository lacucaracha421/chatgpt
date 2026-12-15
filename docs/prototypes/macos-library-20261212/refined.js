// Mac layout study. Pane sizes and disclosures only live in the current window.
LK.layout=(()=>{
 const root=document.documentElement,win=$('#window'),nav=$('#navigation');
 const collapsed=new Set(),narrow=matchMedia('(max-width:980px)');
 let lastNav,wideSidebar=true;
 const limits={nav:[180,295,'--bar'],info:[245,380,'--ins']};
 function setupDivider(el){
   const pane=el.dataset.pane,[min,max,name]=limits[pane],direction=pane==='nav'?1:-1;
   const panel=pane==='nav'?$('#sidebar'):$('#inspector');
   const width=()=>panel.offsetWidth||min;
   const report=()=>el.setAttribute('aria-valuenow',Math.round(width()));
   function change(w){
     root.style.setProperty(name,Math.round(Math.max(min,Math.min(max,w)))+'px');
     report();
   }
   el.setAttribute('aria-valuemin',min);el.setAttribute('aria-valuemax',max);
   report();
   const observer=new ResizeObserver(report);
   observer.observe(panel);
   let origin=0,start=0;
   el.addEventListener('pointerdown',e=>{
     if(e.button!==0)return;
     e.preventDefault();el.setPointerCapture(e.pointerId);
     origin=e.clientX;start=width();el.classList.add('sizing');
   });
   el.addEventListener('pointermove',e=>{
     if(el.hasPointerCapture(e.pointerId))change(start+direction*(e.clientX-origin));
   });
   el.onlostpointercapture=()=>el.classList.remove('sizing');
   el.ondblclick=()=>{root.style.removeProperty(name);report()};
   el.onkeydown=e=>{
     if(!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;
     e.preventDefault();e.stopPropagation();
     change(e.key==='Home'?min:e.key==='End'?max:width()+(e.key==='ArrowLeft'?-10:10)*direction);
   };
 }
 function sidebar(){
   if(win.dataset.page==='home')$('#search').hidden=!win.classList.contains('no-side');
   if(!narrow.matches)wideSidebar=!win.classList.contains('no-side');
   else if(!win.classList.contains('no-side'))$('#sidebar [data-act=sidebar]').focus();
 }
 function start(){
   all('[data-pane]').forEach(setupDivider);
   narrow.addEventListener('change',()=>{
     win.classList.toggle('no-side',narrow.matches||!wideSidebar);
     sync(win.dataset.page);
   });
   document.addEventListener('pointerdown',e=>{
     if(narrow.matches&&!e.target.closest('#sidebar,#showbar,#modal,#menu'))win.classList.add('no-side');
   });
   document.addEventListener('keydown',e=>{
     if(narrow.matches&&e.key==='Escape'&&!win.classList.contains('no-side')&&!$('#modal').open&&$('#menu').hidden&&$('#overlay').hidden){
       win.classList.add('no-side');$('#showbar').focus();e.preventDefault();e.stopImmediatePropagation();
     }
   },true);
   nav.addEventListener('click',e=>{
     if(narrow.matches&&e.target.closest('[data-act]')&&!e.target.closest('h2'))win.classList.add('no-side');
   });
 }
 function navigation(area){
   for(const [i,h] of [...nav.querySelectorAll(':scope > h2')].entries()){
     const label=h.firstChild.textContent.trim(),key=area+'/'+label;
     const group=document.createElement('div');
     group.id='section-'+i;
     while(h.nextElementSibling&&!h.nextElementSibling.matches('h2,.as-rule'))group.append(h.nextElementSibling);
     h.after(group);
     const button=document.createElement('button');
     button.className='disclose';
     button.setAttribute('aria-controls',group.id);
     button.innerHTML=LK.icon('chevron')+'<span>'+LK.esc(label)+'</span>';
     h.firstChild.replaceWith(button);
     function set(open){
       if(open)collapsed.delete(key);else collapsed.add(key);
       group.hidden=!open;button.setAttribute('aria-expanded',String(open));
     }
     const active=group.querySelector('[aria-current]')?.dataset.val;
     const next=active&&key+'/'+active;
     set(!collapsed.has(key)||!!next&&next!==lastNav);
     if(next)lastNav=next;
     button.onclick=()=>set(group.hidden);
   }
 }
 function sync(area){
   $('#search').hidden=area==='home'&&!win.classList.contains('no-side');
   const info=$('[data-act=info]');
   info.title=info.ariaLabel=$('#inspector').hidden?'정보 패널 보기 (I)':'정보 패널 가리기 (I)';
   $('#scroller').setAttribute('aria-label',$('#heading').textContent);
 }
 return {start,navigation,sync,sidebar};
})();
