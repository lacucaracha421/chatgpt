// Style of the Arca Live picker panel. It is a string (not a web-accessible file) so the closed
// shadow root can adopt it synchronously and the panel never appears unstyled.
globalThis.LakomicsPickerCss = String.raw`
:host{all:initial;--p-bg:#f7f7f8;--p-raised:#fff;--p-field:#e9e9ed;--p-line:#d3d3d9;--p-line-soft:#dedee3;--p-text:#1f1f23;--p-muted:#55555d;--p-faint:#676771;--p-hover:#e2e2e7;--p-press:#fff;--p-accent:#303035;--p-on-accent:#fff;--p-accent-hover:#424248;--p-focus:#5e6d92;--p-ok:#26815e;--p-danger:#bd4238;--p-tile:#dedee3;--p-scrim:#151518ca;--p-shadow:-6px 0 24px #1818211a;--ui:"Pretendard Variable",Pretendard,"Malgun Gothic","Segoe UI",sans-serif;--ease:cubic-bezier(.2,0,0,1);color-scheme:light}
:host([data-theme="dark"]){--p-bg:#242428;--p-raised:#2b2b30;--p-field:#35353a;--p-line:#414147;--p-line-soft:#35353b;--p-text:#f5f5f7;--p-muted:#bdbdc5;--p-faint:#aaaab3;--p-hover:#36363c;--p-press:#444449;--p-accent:#dedee4;--p-on-accent:#1c1c20;--p-accent-hover:#eeeef3;--p-focus:#a4b4dc;--p-ok:#70d5ae;--p-danger:#ff9d97;--p-tile:#303036;--p-shadow:-8px 0 24px #0004;color-scheme:dark}
*{box-sizing:border-box}[hidden]{display:none!important}
.lk{position:absolute;inset:0 auto 0 0;width:var(--panel-width);display:flex;flex-direction:column;background:var(--p-bg);border-left:1px solid var(--p-line);color:var(--p-text);font:400 15px/20px var(--ui);-webkit-font-smoothing:antialiased;opacity:1;transition:opacity 140ms var(--ease) 60ms}
.dock.leaving{animation:lkOut 140ms var(--ease) both}
:host{transition:width 200ms var(--ease)}
:host([data-folded="true"]){transition-delay:90ms}
.dock{position:absolute;inset:0;box-shadow:var(--p-shadow);color:var(--p-text);font:400 15px/20px var(--ui);animation:lkIn 200ms var(--ease) both}
:host([data-overlay="true"]) .dock{box-shadow:-12px 0 36px rgb(0 0 0/.32)}
.clip{position:absolute;inset:0;overflow:hidden;background:var(--p-bg)}
:host([data-folded="true"]) .lk{opacity:0;pointer-events:none;transition:opacity 90ms var(--ease)}
.rail{position:absolute;inset:0 0 0 auto;width:56px;display:flex;flex-direction:column;align-items:center;gap:8px;padding:8px 0 12px;background:var(--p-bg);border-left:1px solid var(--p-line);opacity:0;pointer-events:none;transition:opacity 90ms var(--ease)}
:host([data-folded="true"]) .rail{opacity:1;pointer-events:auto;transition:opacity 120ms var(--ease) 200ms}
.rail .sq{width:40px;height:32px}
.rail-items{display:flex;flex-direction:column;align-items:center;gap:8px;flex:1;min-height:0;overflow:hidden;width:100%}
.rail-thumb{position:relative;flex:none;width:40px;height:40px;border:0;padding:0;overflow:hidden;background:var(--p-tile)}
.rail-thumb img{display:block;width:100%;height:100%;object-fit:cover}
.rail-thumb .num{top:2px;left:2px;min-width:16px;height:16px;line-height:16px;padding:0 3px;font-size:11px}
.rail-more,.rail-count{font-size:12px;color:var(--p-muted);font-variant-numeric:tabular-nums}
.rail .btn{width:40px;padding:0}
.resize{position:absolute;z-index:20;top:0;bottom:0;left:0;width:8px;cursor:col-resize;touch-action:none;outline-offset:-2px}
.resize:focus-visible{outline:2px solid var(--p-focus)}
.resize::before{content:"";position:absolute;inset:0 auto 0 0;width:2px;background:var(--p-muted);opacity:0}
.resize::after{content:"";position:absolute;top:calc(50% - 16px);left:3px;width:2px;height:32px;border-left:2px dotted var(--p-muted);opacity:0}
.resize:hover::before,.resize:hover::after,.resize:focus-visible::before,.resize:focus-visible::after,:host([data-dragging]) .resize::before,:host([data-dragging]) .resize::after{opacity:1}
:host([data-dragging]),:host([data-dragging]) .lk{transition:none!important}
.tree-section{padding:8px 12px 4px;color:var(--p-muted);font-size:12px;font-weight:600}
.dock .ic{width:16px;height:16px;flex:none;fill:none;stroke:currentColor;stroke-width:1.5;stroke-linecap:round;stroke-linejoin:round}
.dock button{font:inherit;color:inherit;cursor:pointer}
.dock button:focus-visible,.lk [tabindex]:focus-visible,.lk input:focus-visible{outline:2px solid var(--p-focus);outline-offset:-2px}
.lk{container-type:inline-size;user-select:none;-webkit-tap-highlight-color:transparent}
.lk-head{flex:none;display:flex;align-items:center;gap:6px;height:52px;padding:0 10px 0 16px;border-bottom:1px solid var(--p-line-soft)}
.lk-mark{width:18px;height:20px;margin-right:2px}
.lk-head strong{font:700 16px var(--ui);letter-spacing:-.5px}
.caption{color:var(--p-faint);font-size:12px}
.lk-head .sq:first-of-type{margin-left:auto}
.lk .folder{flex:none;min-width:0;display:flex;align-items:center;gap:8px;margin:12px 14px 0;height:36px;padding:0 12px;border:0;border-radius:7px;background:var(--p-field);text-align:left;font-size:14px}
.folder .leaf{font-weight:600;min-width:0;text-overflow:ellipsis;overflow:hidden}
.folder .par{max-width:65%}
.cnt{margin-left:auto;font-size:12px;font-variant-numeric:tabular-nums;color:var(--p-muted);white-space:nowrap}
.fast,.shortcuts,.lk-sub,.lk-sub .scope,.order,.order button{display:flex;align-items:center;min-width:0}
.fast{flex:none;height:42px;margin:0 8px 0 14px;gap:4px}
.shortcuts{gap:2px;color:var(--p-muted)}
.shortcuts button.cbtn{display:block;flex:0 1 auto;font-size:13px;min-width:0;overflow:hidden;text-overflow:ellipsis;padding:0 8px}
.shortcuts button[aria-pressed="true"]{color:var(--p-text)!important;background:var(--p-field)}
.fast button.history{margin-left:auto;font-size:13px;gap:6px}
.lk-sub{flex:none;justify-content:space-between;gap:6px;margin:0 14px 9px}
.lk-sub .scope{padding:0;gap:6px;font-size:12px;border:0;background:none;color:var(--p-muted);white-space:nowrap}
.lk .order{margin-left:auto;padding:2px;border-radius:7px;background:color-mix(in srgb,var(--p-bg),black 16%)}
.lk .order button{border:none;background:none;gap:5px;color:var(--p-muted);border-radius:6px;white-space:nowrap;font-size:13px;height:31px;padding:0 10px}
.lk .order button[aria-checked="true"]{background:var(--p-press);color:var(--p-text);font-weight:600}
.folder:hover{background:color-mix(in srgb,var(--p-field) 70%,var(--p-hover))}
.folder .ic{color:var(--p-muted)}
.folder .path{flex:1;min-width:0;display:flex;overflow:hidden;white-space:nowrap}
.folder .par{color:var(--p-muted);overflow:hidden;text-overflow:ellipsis;flex:0 1 auto;min-width:0}
.folder .none{color:var(--p-muted)}
.cbtn{display:inline-flex;align-items:center;gap:4px;height:28px;padding:0 8px;flex:none;border:0;border-radius:4px;background:transparent;color:var(--p-muted)!important;white-space:nowrap}
.cbtn:hover{background:var(--p-hover);color:var(--p-text)!important}
.cbtn.sq{width:28px;padding:0;justify-content:center}
.rail .sq{width:40px}
.cbtn .kb{margin-left:4px;font-size:12px;color:var(--p-faint)}
.cbtn[disabled]{opacity:.4;cursor:default}
.sw{position:relative;width:32px;height:18px;flex:none;border-radius:9px;background:color-mix(in srgb,var(--p-text) 22%,var(--p-field))}
.sw::before{content:"";position:absolute;left:3px;top:3px;width:12px;height:12px;border-radius:50%;background:var(--p-bg);transition:transform 120ms var(--ease)}
.sw.on{background:var(--p-accent)}.sw.on::before{background:var(--p-on-accent);transform:translateX(14px)}
.body{flex:1;min-height:0;position:relative;display:flex;flex-direction:column;border-top:1px solid var(--p-line-soft)}
.grid{flex:1;min-height:0;overflow-y:auto;overscroll-behavior:contain;display:grid;grid-template-columns:repeat(var(--columns,3),minmax(0,1fr));grid-auto-rows:max-content;gap:4px;padding:0 8px 8px;align-content:start;align-items:start;scrollbar-width:thin;scrollbar-color:var(--p-line) transparent}
.grid .more{grid-column:1/-1;display:flex;align-items:center;justify-content:center;gap:8px;height:40px;margin:4px 0;background:var(--p-field);border:0;border-radius:7px;font-size:14px}
.grid .more:hover{background:var(--p-press)}
.grid[inert]{pointer-events:none}
.grid .row{display:contents}
.tile{position:relative;border-radius:4px;touch-action:pan-y pinch-zoom;width:100%;aspect-ratio:1/1;overflow:hidden;background:var(--p-tile);outline:none;cursor:pointer;user-select:none}
.tile img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;display:block}
.tile.sel::after{content:"";position:absolute;inset:0;box-shadow:inset 0 0 0 2px var(--p-accent),inset 0 0 0 3px rgb(0 0 0/.28);pointer-events:none}
.tile:focus-visible::before{content:"";position:absolute;inset:0;z-index:3;box-shadow:inset 0 0 0 2px var(--p-focus);pointer-events:none}
.num{position:absolute;left:4px;top:4px;z-index:2;min-width:20px;height:20px;padding:0 6px;border-radius:5px;background:var(--p-accent);color:var(--p-on-accent);font:600 12px/20px var(--ui);text-align:center;font-variant-numeric:tabular-nums}
.num.bad{background:var(--p-danger);color:#fff}
.tile img,.tray img,.rail img{-webkit-user-drag:none;pointer-events:none}
.tile .quick,.done{position:absolute;bottom:0;z-index:2;display:grid;place-items:center;padding:0;border:none;background:none}
.tile .quick{right:0;width:38px;height:38px;opacity:0;pointer-events:none;transition:opacity 90ms var(--ease);color:white}
.tile .quick .ic,.done{background:var(--p-scrim);border-radius:6px;width:26px;height:26px;padding:5px;stroke-width:2}
.tile:hover .quick,.tile:focus-within .quick{opacity:1;pointer-events:auto}
.tile .quick:hover .ic{background:#111}
.tile .quick:disabled{opacity:.35}
.done{left:6px;bottom:6px;width:23px;height:23px;padding:0;color:#70d5ae;pointer-events:none}
.done .ic{stroke-width:2.5}
.peek{position:absolute;z-index:8;right:calc(100% + 14px);width:max-content;max-width:min(440px,100vw - var(--panel-width) - 28px);padding:5px;border:1px solid var(--p-line);border-radius:10px;background:var(--p-bg);box-shadow:0 10px 34px #0006;font:13px/20px var(--ui);color:var(--p-muted);text-align:center;pointer-events:none;animation:popIn 100ms var(--ease)}
.peek img{display:block;width:auto;max-width:100%;max-height:min(67vh,640px);border-radius:6px;margin:0 auto 5px}
.actions{flex:none;border-top:1px solid var(--p-line);padding:9px 14px 12px}
.tray{min-width:0;padding-bottom:10px}
.tray-title,.tray-row,.tray .strip{display:flex;align-items:center;gap:6px;min-width:0}
.tray-title{font-size:13px;margin-bottom:6px}
.tray-title small{border-left:1px solid var(--p-line);color:var(--p-muted);padding-left:8px;font-size:12px;white-space:nowrap}
.tray-title button{margin-left:auto}
.tray-row{gap:3px}
.tray-row button.sq{width:24px;height:54px}
.tray-row:has(.sq:first-child:disabled):has(.sq:last-child:disabled) .sq{display:none}
.tray .strip{flex:1;overflow-x:auto;overscroll-behavior:contain;scrollbar-width:none;touch-action:none;align-self:stretch}
.tray .t{position:relative;flex:none;width:54px;height:54px;overflow:hidden;cursor:grab;border-radius:5px}
.t.dragging{opacity:.45;cursor:grabbing}
.t.target::after{content:"";position:absolute;inset:0;border:3px solid var(--p-accent);border-radius:5px}
.foot{display:flex;align-items:center;gap:6px;min-width:0}
.lk .foot .cbtn{height:36px;font-size:14px;padding:0 4px}
.lk .foot .btn{height:38px;padding:0 15px;font-size:14px;border-radius:7px}
.foot .busy{white-space:nowrap;text-overflow:ellipsis;overflow:hidden}
@container (max-width:320px){
 .lk-sub{margin-inline:9px}.lk-sub .scope{font-size:11px;gap:4px}.order .ic,.tray-title small,.kb,.shortcuts>.ic{display:none}
 .lk .order button{padding:0 7px;font-size:12px}.lk .foot .btn{padding:0 8px;font-size:13px}
 .actions{padding-inline:8px}.fast{margin-inline:6px}.shortcuts button.cbtn{padding:0 5px}
}
.tray .t img{width:100%;height:100%;object-fit:cover;display:block}
.tray .t .num{left:2px;top:2px;min-width:16px;height:16px;padding:0 4px;font-size:11px;line-height:16px}
.tray .t .x{position:absolute;right:2px;top:2px;width:16px;height:16px;display:grid;place-items:center;border:0;padding:0;border-radius:4px;background:var(--p-scrim);color:#fff!important;opacity:0}
.tray .t:hover .x,.tray .t:focus-within .x,.tray .t:focus .x{opacity:1}.tray .t .x .ic{width:12px;height:12px}
.foot .sp{flex:1}
.foot .busy{font-size:12px;color:var(--p-faint)}
.btn{display:inline-flex;align-items:center;justify-content:center;gap:4px;height:32px;padding:0 12px;flex:none;border:1px solid var(--p-line);border-radius:4px;background:var(--p-bg);color:var(--p-text);white-space:nowrap}
.btn.primary{border-color:var(--p-accent);background:var(--p-accent);color:var(--p-on-accent)!important;font-weight:600;font-variant-numeric:tabular-nums}
.btn.primary:hover{background:var(--p-accent-hover)}
.btn[disabled]{opacity:.4;cursor:default}
.job{flex:none;max-height:calc(32px + 4 * 48px + 4px);overflow-y:auto;border-top:1px solid var(--p-line);padding:0 8px 4px 16px}
.slab{display:flex;align-items:center;gap:8px;height:32px;font-size:12px;color:var(--p-faint)}
.slab::before{content:"";width:5px;height:5px;flex:none;background:var(--p-muted)}
.slab .rule{flex:1;height:1px;background:linear-gradient(90deg,var(--p-line),transparent)}
.slab .c{font-variant-numeric:tabular-nums}
.jr{display:flex;align-items:center;gap:8px;height:48px;border-top:1px solid var(--p-line-soft)}
.jr .num{position:static;flex:none}
.jr .th{flex:none;width:40px;height:40px;background:var(--p-tile);position:relative;overflow:hidden}
.jr .th img{width:100%;height:100%;object-fit:cover;display:block}
.jr .st{flex:1;min-width:0;display:flex;align-items:center;gap:4px;white-space:nowrap}
.jr .st small{margin-left:4px;font-size:12px;color:var(--p-faint);overflow:hidden;text-overflow:ellipsis}
.jr.ok .st{color:var(--p-ok)}.jr.bad .st{color:var(--p-danger)}.jr.up .st{color:var(--p-muted)}.jr.wait .st{color:var(--p-faint)}
.note{flex:none;display:flex;align-items:center;gap:8px;min-height:40px;padding:0 8px 0 16px;border-top:1px solid var(--p-line);color:var(--p-muted)}
.note .ic{color:var(--p-danger)}
.note span{flex:1}
.empty{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px;padding:32px;text-align:center}
.empty .big{width:32px;height:32px;color:var(--p-faint);stroke-width:1.25}
.empty b{font-weight:600}
.empty small{font-size:12px;color:var(--p-faint);max-width:240px}
.empty .btn{margin-top:8px}
.skel{flex:1;display:grid;grid-template-columns:repeat(var(--columns,3),minmax(0,1fr));grid-auto-rows:max-content;gap:2px;align-content:start;animation:breathe 2.4s ease-in-out infinite}
.skel i{display:block;aspect-ratio:1/1;background:var(--p-tile)}
.pop{position:absolute;z-index:10;inset:104px 9px auto;max-height:calc(100% - 116px);display:flex;flex-direction:column;border:1px solid var(--p-line);border-radius:12px;background:var(--p-raised);box-shadow:0 12px 32px #0005;padding:8px;animation:popIn 140ms var(--ease)}
.find-row{flex:none;display:flex;align-items:center;gap:5px;margin-bottom:6px}
.pop .search{flex:1;min-width:0;display:flex;align-items:center;gap:8px;height:36px;padding:0 10px;border-radius:7px;background:var(--p-field);color:var(--p-text);user-select:text}
.pop .hide-keys{display:none;flex-direction:column;gap:0}
.hide-keys svg.ic:last-child{height:11px}
:host([data-panel-keyboard="true"]) .pop .hide-keys{display:flex}
:host([data-panel-keyboard="true"]) .lk .pop{inset:0;max-height:none;border:none;background:var(--p-bg);box-shadow:none}
:host([data-panel-keyboard="true"]) .pop .trow{height:46px}
.pop .search .ic{color:var(--p-muted)}
.pop .search input{flex:1;min-width:0;height:100%;border:0;outline:0;background:transparent;color:inherit;font:inherit}
.pop .search input::placeholder{color:var(--p-faint)}
.pop .search:focus-within{box-shadow:0 0 0 1px var(--p-focus)}
.pop .tree{flex:1;min-height:0;overflow-y:auto;overscroll-behavior:contain}
.trow{display:flex;align-items:center;gap:4px;height:32px;padding:0 8px;border-radius:2px;white-space:nowrap;cursor:pointer}
.trow:hover{background:var(--p-hover)}
.trow .tw{width:16px;height:16px;flex:none;color:var(--p-muted);display:grid;place-items:center;border:0;background:transparent;padding:0}
.trow .ki{color:var(--p-faint)}
.trow.me .ki{color:var(--p-text)}
.trow .nm{flex:1;min-width:0;display:flex;align-items:baseline;gap:8px;overflow:hidden}
.trow .nmt{flex:0 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis}
.trow .nm.two .nmt{max-width:70%}
.trow .sec{flex:1 1 0;min-width:0;overflow:hidden;text-overflow:ellipsis;font-size:12px;color:var(--p-faint)}
.trow .n{font-size:12px;color:var(--p-faint);font-variant-numeric:tabular-nums}
.trow .cur{width:5px;height:5px;flex:none;margin-left:8px;background:var(--p-accent)}
.trow.me .nm{font-weight:600}
.trow.kf{background:var(--p-hover)}
.trow.anc .nm{color:var(--p-faint)}
.trow mark{background:none;color:inherit;font-weight:700;text-decoration:underline;text-underline-offset:3px}
.pop .none{padding:12px;color:var(--p-muted)}
.sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap}
@keyframes lkIn{from{opacity:0;transform:translateX(16px)}to{opacity:1;transform:none}}
@keyframes lkOut{to{opacity:0;transform:translateX(16px)}}
@keyframes popIn{from{opacity:0;transform:translateY(4px)}to{opacity:1;transform:none}}
@keyframes breathe{50%{opacity:.55}}
.sheet-handle,.sheet-scrim,.remembered-caret{display:none}
:host([data-sheet="true"]){transition:height 200ms var(--ease);transition-delay:0}
:host([data-sheet="true"][data-panel-keyboard="true"]){transition:none}
:host([data-sheet="true"]) .dock{border-radius:14px 14px 0 0;animation:sheetIn 200ms var(--ease) both;font-size:17px;line-height:22px}
:host([data-sheet="true"]) .dock.leaving{animation:sheetOut 140ms var(--ease) both}
:host([data-sheet="true"]) .clip{border-radius:14px 14px 0 0}
:host([data-sheet="true"]) .lk{top:22px;border-left:0;font-size:15px;line-height:22px;transition:opacity 140ms var(--ease) 90ms}
:host([data-sheet="true"][data-folded="true"]) .lk{transition:opacity 90ms var(--ease)}
:host([data-sheet="true"]) .sheet-handle{display:grid;place-items:center;position:absolute;z-index:21;top:0;left:0;right:0;width:100%;height:22px;padding:0;border:0;background:var(--p-bg);border-radius:14px 14px 0 0;touch-action:none;cursor:grab}
.sheet-handle span{width:50px;height:5px;border-radius:3px;background:var(--p-muted)}
:host([data-sheet="true"][data-folded="true"]) .sheet-handle{height:12px}
:host([data-sheet="true"]) .job{max-height:192px;padding:0 12px 4px}
:host([data-sheet="true"]) .slab{height:44px}
:host([data-sheet="true"]) :is(.slab,.jr .st small,.foot .busy,.empty small,.trow .sec,.trow .n,.tree-section,.done){font-size:13px}
:host([data-sheet="true"]) .foot{order:3}
:host([data-sheet="true"]) .jr{height:48px}
:host([data-sheet="true"]) .jr .cbtn{height:44px}
:host([data-sheet="true"]) .rail{top:12px;bottom:0;left:0;right:0;width:100%;height:60px;flex-direction:row;gap:8px;padding:0 12px;border-left:0;transition:opacity 90ms var(--ease)}
:host([data-sheet="true"][data-folded="true"]) .rail{transition:opacity 140ms var(--ease) 90ms}
:host([data-sheet="true"]) .rail-items{flex-direction:row;width:auto;height:48px;gap:8px}
:host([data-sheet="true"]) .rail .btn{width:auto;height:44px;padding:0 16px}
:host([data-sheet="true"]) .rail-count,:host([data-sheet="true"]) .rail-more{font-size:13px;white-space:nowrap}
:host([data-sheet="true"]) .rail .sq{transform:rotate(90deg)}
:host([data-sheet="true"]) .sheet-scrim{display:block;position:absolute;bottom:100%;left:0;right:0;height:36px;background:rgb(0 0 0/.5);opacity:0;pointer-events:none;transition:opacity 140ms var(--ease)}
:host([data-sheet="true"][data-full="true"]) .sheet-scrim{opacity:1;pointer-events:auto}
:host([data-sheet="true"]) .remembered-caret{display:block;position:fixed;width:2px;background:var(--p-accent);pointer-events:none}
:host(:is([data-sheet="true"],[data-touch="true"])) .lk{--tap:44px}
:host([data-touch="true"]) .resize{display:none}
.lk .sq,.lk .scope,.lk .folder,.lk .fast button,.lk .trow,.lk .search{min-height:var(--tap,0)}
.lk .sq,.lk .trow button.tw{min-width:var(--tap,0)}
.lk .order button{min-height:calc(var(--tap, 4px) - 4px)}
.lk .quick{min-width:var(--tap,0);min-height:var(--tap,0)}
.lk .foot button{min-height:var(--tap,0)}
:host(:is([data-sheet="true"],[data-touch="true"])) :is(.quick,.tray .t .x){opacity:1;pointer-events:auto}
:host(:is([data-sheet="true"],[data-touch="true"])) .quick .ic{width:28px;height:28px}
:host(:is([data-sheet="true"],[data-touch="true"])) .tray .t{width:68px;height:68px}
:host(:is([data-sheet="true"],[data-touch="true"])) .tray .t .x{top:0;right:0;width:32px;height:32px;background:none;place-items:start end}
:host(:is([data-sheet="true"],[data-touch="true"])) .tray .t .x .ic{margin:3px;width:22px;height:22px;padding:3px;background:var(--p-scrim);border-radius:5px}
:host(:is([data-sheet="true"],[data-touch="true"])) .pop input{font-size:17px}
:host(:is([data-sheet="true"],[data-touch="true"])) .kb{display:none}
:host(:is([data-sheet="true"],[data-touch="true"])) .fast{height:48px}
:host(:is([data-sheet="true"],[data-touch="true"])) .pop{top:52px;max-height:calc(100% - 64px)}
:host([data-sheet="true"]) .peek{right:50%;top:auto;bottom:calc(100% + 8px);translate:50% 0;max-width:86vw}
:host([data-sheet="true"]) .peek img{max-height:max(160px,100dvh - var(--sheet-height) - 56px);max-width:min(82vw,520px)}
:host([data-sheet="true"][data-full="true"]) .peek{bottom:auto;top:8px}
:host([data-sheet="true"][data-full="true"]) .peek img{max-height:35vh}
:host([data-sheet="true"]) .lk{display:grid;grid-template-columns:minmax(0,1fr) auto;grid-template-rows:48px 56px minmax(0,1fr) auto auto auto}
:host([data-sheet="true"]) .lk-head{grid-area:1/1/2/-1;border:0;height:48px}
:host([data-sheet="true"]) .caption{display:none}
:host([data-sheet="true"]) .folder{grid-area:1/1/2/-1;z-index:1;margin:2px 116px 2px 146px;font-size:16px}
:host([data-sheet="true"]) .fast{grid-area:2/1;align-self:center}
:host([data-sheet="true"]) .lk-sub{grid-area:2/2;margin:0 14px 0 2px;gap:15px}
:host([data-sheet="true"]) .body{grid-area:3/1/4/-1;min-height:0}
:host([data-sheet="true"]) .job{grid-area:4/1/5/-1;max-height:min(150px,23dvh)}
:host([data-sheet="true"]) .note{grid-area:5/1/6/-1}
:host([data-sheet="true"]) .actions{grid-area:6/1/7/-1;padding:8px 14px max(10px,env(safe-area-inset-bottom))}
:host([data-sheet="true"]) .pop{inset:52px 12px auto;max-height:calc(100% - 62px)}
:host([data-sheet="true"]) .grid{gap:6px;padding:0 12px 8px;scrollbar-width:none}
:host([data-sheet="true"]) .rail.empty-rail :is(.rail-count,.rail-items,.rail-insert,.btn){display:none}
:host([data-sheet="true"]) .rail.empty-rail .sq{display:flex;flex:1;transform:none;gap:8px}
:host([data-sheet="true"]) .rail.empty-rail .sq .ic{transform:rotate(90deg)}
:host([data-sheet="true"]) .rail.empty-rail .sq:after{content:"Lakomics 그림 넣기"}
@media(min-width:640px){
 :host([data-sheet="true"]) .actions:has(.tray:not([hidden])){display:grid;grid-template-columns:minmax(0,1fr) auto;gap:16px;align-items:end}
 :host([data-sheet="true"]) .tray{padding-bottom:0}
 :host([data-sheet="true"]) .actions:has(.tray:not([hidden])) .foot{padding-bottom:12px}
}
@media(max-width:639px){
 :host([data-sheet="true"]) .lk-head strong,.shortcuts>.ic,.tray-title small{display:none}
 :host([data-sheet="true"]) .folder{margin-left:52px;margin-right:110px}
 :host([data-sheet="true"]) .lk-sub{gap:6px}
 :host([data-sheet="true"]) .tray{padding-bottom:5px}
 :host([data-sheet="true"]) .fast{margin-left:6px}
}
@media(max-width:490px){
 :host([data-sheet="true"]) .shortcuts,:host([data-sheet="true"]) .order .ic{display:none}
 :host([data-sheet="true"]) .lk-sub{margin-right:6px}.lk .order button{padding:0 6px}
 :host([data-sheet="true"]) .cnt{display:none}
}
@keyframes sheetIn{from{transform:translateY(100%)}to{transform:translateY(0)}}
@keyframes sheetOut{to{transform:translateY(100%)}}
@media(prefers-reduced-motion:reduce){.dock,.dock.leaving,.pop,.peek,.skel{animation:none}:host,.lk,.rail,.tray,.sw::before,.quick{transition:none!important}}
@media(prefers-reduced-motion:reduce){:host([data-sheet="true"]) .dock,:host([data-sheet="true"]) .dock.leaving{animation:none}:host([data-sheet="true"]) .sheet-scrim,:host([data-sheet="true"]) .lk,:host([data-sheet="true"]) .rail{transition:none}}
@media(forced-colors:active){.lk{border-left:1px solid CanvasText;background:Canvas;color:CanvasText}.tile.sel::after{box-shadow:inset 0 0 0 3px Highlight}.num,.btn.primary{background:Highlight;color:HighlightText;border-color:Highlight}}
`;
