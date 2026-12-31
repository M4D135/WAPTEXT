;(()=>{
 'use strict';
 // Palette commune, y compris les axes et les séries des graphiques SVG.
 const html=document.documentElement;
 const media=window.matchMedia('(prefers-color-scheme: dark)');
 const reduced=window.matchMedia('(prefers-reduced-motion: reduce)');
 const style=document.createElement('style');
 style.id='wx-theme';
 style.textContent=`
 :root{
  color-scheme:light;--wx-bg:#f5f7fb;--wx-soft:#f0f5fc;--wx-raised:#fff;--wx-grid:#d6e1f3;--wx-axis:#506582;--wx-ring:#fff;
  --wx-hover:#e6efff;--wx-accent:#125ce0;--wx-warn:#8c4a0b;--wx-purple:#6747c7;
  --wx-1:#2867e8;--wx-2:#009a87;--wx-3:#8852e1;--wx-4:#ea8d28;--wx-5:#d94972;--wx-6:#0096c0;--wx-7:#77a637;--wx-8:#596ea6;
  --wx-popup-shadow:0 12px 40px #19387028,0 2px 6px #1938700e;
 }
 :root[data-theme=dark]{
  color-scheme:dark;--navy:#e2edff;--ink:#edf3ff;--secondary:#b1c2dd;--surface:#162338;--line:#30435e;--blue:#8ebeff;
  --teal:#57dfbc;--teal-soft:#113e3a;--danger:#ff93a7;--shadow:0 2px 3px #01061124,0 7px 19px #01061124;
  --wx-bg:#0d1626;--wx-soft:#111d31;--wx-raised:#1d2e47;--wx-grid:#344861;--wx-axis:#b5c7e4;--wx-ring:#17263d;
  --wx-hover:#233d63;--wx-accent:#8ebeff;--wx-warn:#ffc678;--wx-purple:#c0aaff;--wx-amber:#44321e;--wx-red:#472438;
  --wx-1:#73aaff;--wx-2:#42d7bb;--wx-3:#b99aff;--wx-4:#ffb75a;--wx-5:#ff88a9;--wx-6:#4ccded;--wx-7:#acdb71;--wx-8:#93a7e8;
  --wx-field:#0f1c30;--wx-stroke:#415977;--wx-outline:#cdddF5;--wx-popup-shadow:0 14px 44px #01061580,0 1px 5px #01061555;
  --wx-banner:radial-gradient(ellipse at 99% 0%,#343566 0,transparent 58%),linear-gradient(112deg,#17263e,#16344a);
  --wx-card:var(--surface);background:var(--wx-bg);color:var(--ink);scrollbar-color:#46617f var(--wx-soft)
 }
 #wxTheme{border-color:var(--line);background:var(--surface);color:var(--secondary);border-radius:11px;width:36px;height:36px;padding:0;flex:none}
 #wxTheme svg{width:18px;height:18px;stroke-width:1.9}#wxTheme span{display:none}
 /* Le nom du bouton dès qu’il tient, le mode choisi ensuite. */
 #target{text-overflow:ellipsis}
 @media(min-width:1366px){#wxTheme{width:auto;padding:0 9px;gap:6px;font-size:12px}#wxTheme>span{display:inline}}
 @media(min-width:1281px) and (max-width:1499px){body>header{gap:10px}}
 @media(min-width:1600px){#wxTheme{padding:0 12px;gap:8px}#wxTheme span{display:inline}}
 #wxTheme:hover:not(:disabled),#wxTheme[aria-expanded=true]{background:var(--wx-hover);color:var(--wx-accent);border-color:var(--wx-accent)}
 #wxThemeMenu{position:fixed;z-index:1000;width:min(238px,calc(100vw - 20px));max-height:calc(100vh - 80px);overflow:auto;
  border:1px solid var(--line);background:var(--wx-raised);color:var(--ink);box-shadow:var(--wx-popup-shadow);padding:7px;
  border-radius:15px;animation:wx-menu-in .14s ease-out;transform-origin:top right}
 #wxThemeMenu .wx-heading{display:flex;align-items:center;font-size:12px;line-height:20px;font-weight:650;letter-spacing:.1px;
  padding:4px 10px 8px;color:var(--secondary);border-bottom:1px solid var(--line);margin:0 2px 5px}
 #wxThemeMenu button{border:1px solid transparent;width:100%;padding:9px 10px;display:grid;grid-template-columns:20px 1fr 17px;
  text-align:left;gap:12px;background:transparent;color:var(--ink);font-weight:550;min-height:40px;margin-top:2px}
 #wxThemeMenu button svg{height:18px;width:18px}
 #wxThemeMenu button span{display:block}
 #wxThemeMenu small{display:block;font-size:11.5px;font-weight:450;margin-top:2px;color:var(--secondary)}
 #wxThemeMenu button[aria-checked=true]{background:var(--wx-hover);color:var(--wx-accent);font-weight:650}
 #wxThemeMenu button[aria-checked=false] svg:last-child{visibility:hidden}
 #wxThemeMenu button:hover:not(:disabled){background:var(--wx-soft);color:var(--wx-accent)}
 #wxThemeMenu button:focus-visible{outline:2px solid var(--wx-accent);outline-offset:-2px}
 @keyframes wx-menu-in{from{opacity:0;transform:translateY(-4px) scale(.99)}to{opacity:1;transform:none}}
 @media(prefers-reduced-motion:no-preference){
  :root.wx-switching :is(aside,header,footer,.card,dialog,.page-head,.db-metric,#wxTheme,.inset,.segment,.target-wrap,#finder,input,select,textarea){
   transition:color .15s ease,border-color .15s ease,background-color .15s ease,box-shadow .15s ease}
 }
 @media(max-width:410px){#wxTheme{width:31px;height:32px;min-height:32px;border-radius:9px}#finder,#apiOpen{width:31px;min-height:32px;height:32px}#accountBtn .avatar{width:32px;height:32px}}
 @media(max-width:350px){header{padding-inline:6px;gap:4px}.target-wrap{padding-inline:4px}}
 /* La partie suivante complète les anciennes couleurs fixes sans modifier le mode clair. */
 & body{background:var(--wx-bg);color:var(--ink)}
 & aside{background:var(--surface);border-color:var(--line)}
 & :is(header,footer){background:#111e33f0;border-color:var(--line)}
 & .brand{border-color:var(--line)}
 & :is(.brand strong,h1,.page-head h2,#accountBtn){color:var(--ink)}
 & :is(nav,main,.wc-legend,.db-table,.pc-holder,.pa-holder,.q-wrap,dialog,#quickRows,#pkgRows,#fleetScroll){scrollbar-color:#49617f transparent}
 & nav::-webkit-scrollbar-thumb{background:#49617f}
 & nav h2{color:#97afd0}
 @media(max-width:1010px){& nav h2{background:var(--line)}}
 & nav button{color:#ccdaf1}
 & nav button svg{color:#91abc9}
 & nav button:hover:not(:disabled){background:#233854;color:#f4f8ff}
 & nav button[aria-current=page],& nav button[aria-current=page]:hover:not(:disabled){
  background:linear-gradient(116deg,#244779,#263665);color:#bfdaff;border-color:#4874b5;box-shadow:0 2px 9px #080f2333}
 & nav button[aria-current=page] svg{color:#99c6ff}
 & nav button[aria-current=page]:after{background:linear-gradient(#aa89ff,#47cafa)}
 & #native{color:#c4ddff;border-color:#3a577c;background:#1a3050}
 & #native:hover{color:var(--ink);background:var(--wx-hover)}
 & :is(#finder,.target-wrap){background:var(--wx-field);color:var(--secondary);border-color:var(--wx-stroke)}
 & #finder:hover{color:var(--blue);border-color:var(--blue);background:var(--wx-soft)}
 & .target-wrap input#target{border:none;background:none;color:var(--ink)}
 & :is(#targetInfo,#today){border-color:var(--wx-stroke);color:var(--secondary)}
 & kbd{border-color:var(--wx-stroke);box-shadow:0 1px var(--wx-stroke);background:var(--surface)}
 & #apiOpen{color:#a7cdff;background:#183561;border-color:#3e68a5}
 & #apiOpen .light{border-color:#78afff;box-shadow:0 0 0 3px #79b4ff29}
 & #apiOpen.is-online{color:#80ead1;background:#113f3d;border-color:#2d756b}
 & #apiOpen.is-online .light{background:#52e5c4;border-color:#52e5c4;box-shadow:0 0 0 3px #58e8c624}
 & #apiOpen:hover{filter:brightness(1.16)}
 & .head-tools .tag{background:#132239e8;border-color:#536884}
 & .card{background:var(--wx-card);border-color:var(--line)}
 & .card.tint,& dialog{color:var(--ink);background:var(--surface);border-color:#3a5071}
 & dialog{box-shadow:var(--wx-popup-shadow)}
 & dialog::backdrop{background:#020815a6;backdrop-filter:blur(5px)}
 & :is(.inset,.panel-log,#delta,.at-filter){color:var(--ink);background:var(--wx-soft);border-color:var(--line)}
 & :is(.card .divider,#apiDialog .dialog-content .apiSteps,#apiDialog #logPane[open],#perm-confirm .per-diff>div,#serverDesk .sv-row,#queries .q-recent){border-color:var(--line)}
 & :is(input:not([type=checkbox],[type=radio]),select,textarea,.list-box textarea,#autoRefresh){color:var(--ink);background:var(--wx-field);border-color:var(--wx-stroke)}
 & :is(input,textarea)::placeholder{color:#97abc7}
 & :is(input:not([type=checkbox],[type=radio]),select,textarea):focus,& .target-wrap:focus-within{
  border-color:var(--blue);box-shadow:0 0 0 3px #518cff35}
 & :is(input,textarea)[readonly],& #apiDialog #apiUser[readonly]{background:var(--wx-soft);color:#cadeff}
 & :is(option,optgroup){color:var(--ink);background:var(--wx-soft)}
 & :is(input,textarea,button,select):disabled{opacity:.64}
 :where(&) button{background:#245bcc;color:#fff}
 & button.outline,& .quick button{background:var(--wx-raised);color:var(--wx-outline);border-color:var(--wx-stroke)}
 & :is(button.outline,.quick button,#homeLinks button):hover:not(:disabled){background:var(--wx-hover);color:#ecf5ff;border-color:#729ad1}
 & button.outline[aria-pressed=true]{background:var(--wx-hover);color:#b4d6ff;border-color:var(--wx-accent)}
 & button.link{color:var(--blue)}
 & button.soft,& button.link:hover:not(:disabled){background:#1d3b64;color:#a6cdff}
 & button.soft:hover:not(:disabled){background:#274c7a;color:#c2dfff}
 & button.danger{background:#b12449;color:white}
 & button.danger:hover:not(:disabled){background:#d32e55}
 & button.red,& button.link.red{color:var(--danger)}
 & button.red:hover:not(:disabled){color:#ffc4d0;background:var(--wx-red)}
 & :is(.segment,#viewsBar .segment,#pageModes,#apiModeBar,#queries .q-head .segment,.wx-config .wc-toolbar .segment){
  background:var(--wx-field);border-color:var(--line)}
 & :is(.segment,#apiModeBar) button{color:var(--secondary);background:transparent}
 & :is(.segment,#apiModeBar) button:hover:not(:disabled){background:var(--wx-raised);color:var(--ink)}
 & :is(.segment,#apiModeBar,#queries .q-head .segment) button[aria-pressed=true]{color:#b4d6ff;background:var(--wx-hover);box-shadow:inset 0 0 0 1px #416ca3}
 & #pageModes button[aria-pressed=true]{color:#b4d6ff}
 & #pageModes::before{background:var(--wx-hover);box-shadow:inset 0 0 0 1px #416ca3}
 & .tag{color:#c8d6ed;background:#2c3d56}
 & :is(.tag.blue,.note,#delta){color:#b8d6ff;background:#1b3659;border-color:#345984}
 & :is(.tag.ok,.note.success,.icon-box.green){color:var(--teal);background:var(--teal-soft);border-color:#2c6359}
 & :is(.tag.warn,.note.warning,.icon-box.amber,#machines .pc-warn,#machines .pc-hint,#imaging-confirm .im-ask){color:var(--wx-warn);background:var(--wx-amber);border-color:#745537}
 & :is(.icon-box.red,.pa-admin .tag.bad,#machines .pc-bad,#dashboard .tag.db-error,#queries .q-error,#apiDialog #apiMsg[data-kind=error]){color:var(--danger);background:var(--wx-red);border-color:#7f3b50}
 & :is(.counts .rejected,.counts .rejected b,#dashboard .db-late,.pa-admin .pa-metric.warn strong,.wx-graph .wc-note){color:var(--wx-warn)}
 & :is(#queries .q-recent small,.pa-admin .pa-metric.bad strong,#imaging-confirm code,#formMessage[data-kind=error]){color:var(--danger)}
 & :is(.terminal,#apiDialog #logsText){background:#091528;color:#c9ecf7;border:1px solid var(--line)}
 & :is(#apiDialog #logsHint,#apiDialog #personalState,#apiDialog #apiSource,#apiDialog #logPane summary,.path,#quickRows button){color:var(--wx-outline)}
 & #apiDialog summary,& #apiDialog #logPane summary:before{color:var(--blue)}
 & #apiDialog #apiActions{background:linear-gradient(90deg,transparent 0%,#162338fb 65%)}
 & #quickRows button:hover{background:var(--wx-hover)}
 & .profile.selected{border-color:#689ce0}
 & :is(footer,footer svg){color:#c3d2eb}
 & footer[data-kind=error],& footer[data-kind=error] svg{color:var(--danger)}
 & footer[data-kind=warn],& footer[data-kind=warn] svg{color:var(--wx-warn)}
 & footer[data-kind=ok],& footer[data-kind=ok] svg{color:var(--teal)}
 /* Inventaire et tableaux, y compris les colonnes fixes au défilement. */
 & :is(#dashboard .db-banner,#machines .pc-banner,#queries .q-head,#serverDesk .sv-banner,.pa-admin .pa-hero){
  color:var(--ink);border-color:#394f72;background:var(--wx-banner)}
 & :is(#dashboard .db-banner h2,#machines .pc-banner h2,#queries .q-head .q-title,.pa-admin .pa-card h2,#perm-panel .per-person,.pa-admin .pa-choice strong){color:var(--ink)}
 & :is(#dashboard .db-banner .small,#machines .pc-banner small,#dashboard .db-metric .db-caption,#perm-panel .per-line small,.pa-admin .pa-pages,.pa-admin .pa-pages input,#machines th:not([aria-sort]) button.link){color:var(--secondary)}
 & #dashboard .db-metric{
  --tone:var(--blue)!important;--tint:#1d3b62!important;
  background:linear-gradient(135deg,#192a44 8%,var(--surface) 44%,var(--tint) 142%);border-color:var(--line)}
 & #dashboard .db-metric[data-scope=online]{--tone:var(--teal)!important;--tint:#15443f!important}
 & #dashboard .db-metric[data-scope=upgrade]{--tone:var(--wx-warn)!important;--tint:#49361e!important}
 & #dashboard .db-metric[data-scope=error]{--tone:var(--danger)!important;--tint:#4d243b!important}
 & #dashboard .db-metric[data-scope=stale]{--tone:var(--wx-purple)!important;--tint:#3a305f!important}
 & #dashboard .db-metric:is(:hover,[aria-pressed=true]){background:linear-gradient(145deg,#1e304a,var(--tint));border-color:var(--tone);box-shadow:var(--shadow)}
 & #dashboard :is(.db-meter,.db-bands){background:#32445c}
 &:not([data-palette=distinct]) #dashboard :is(.db-swatch,.db-bands>div){filter:brightness(1.3) saturate(.87)}
 & #dashboard :is(.db-create,.db-views .db-view){background:var(--wx-soft)}
 & #dashboard .db-view button{color:var(--wx-outline)}
 & #dashboard :is(.db-view button:hover,.db-version-keys button:hover,.db-version-keys [aria-pressed=true]){background:var(--wx-hover);color:var(--blue)}
 & #dashboard .db-view button:last-child:hover{background:var(--wx-red);color:var(--danger)}
 /* Le tableau commun, .tw, porte déjà ces couleurs : ses lignes cochées, courantes et groupées doivent rester visibles. */
 & :is(#dashboard,#machines,#queries,.pa-admin,#fleetTable,#atelier,#serverDesk) :is(td,th):not(.tw *){background:var(--surface);border-color:var(--line)}
 & :is(#dashboard,#machines,#queries,.pa-admin,#fleetTable,#atelier,#serverDesk) th,& #pkgRows>.between:first-child{background:#223550;color:#bfd0ea}
 & :is(#dashboard,#machines,#queries,#fleetTable) tr:not(.tw tr)>:is(:first-child,:nth-child(2)){box-shadow:1px 0 var(--line)}
 & :is(#dashboard,#machines,#queries,.pa-admin,#fleetTable,#atelier,#serverDesk) tbody tr:hover:not(.tw-on) td{background:#1e3553}
 & :is(.pa-admin .pa-metric,#serverDesk .sv-tile,#imaging .pa-metric,#perm-panel .per-line,.pa-admin button.pa-choice,#perm-panel .per-person,#atelier .at-grid button){
  color:var(--ink);background:var(--wx-raised);border-color:var(--line)}
 & :is(.pa-admin .pa-metric strong,.pa-admin details>summary,#serverDesk .sv-tile strong,.pa-admin .pa-choice svg,#atelier details summary){color:var(--blue)}
 & .pa-admin .pa-metric.ok strong{color:var(--teal)}
 & :is(.pa-admin .pa-tips,#atelier .at-filter){color:var(--wx-outline)}
 & :is(.pa-admin .pa-empty,#queries .q-plain,#perm-panel .per-sidebar,#atelier .at-filter){background:var(--wx-soft);border-color:var(--line)}
 & :is(.pa-admin .pa-choice[aria-pressed=true],#perm-panel .per-person[aria-pressed=true],#atelier .at-tabs [aria-selected=true],
   #atelier .at-tabs button:hover,#atelier .at-grid button:hover,#atelier .at-options button:hover,#atelier button[aria-pressed=true]){
  color:#b9daff;background:var(--wx-hover);border-color:#5e94e4;box-shadow:inset 0 0 0 1px #5e94e4}
 & .pa-admin .pa-choice[aria-pressed=true] :is(strong,svg){color:#b9daff}
 & #perm-panel .per-line.is-changed{background:var(--wx-amber);border-color:#8c6336}
 & .wx-graph{border-color:var(--line);background:linear-gradient(125deg,#14243a,#18253d 72%,#232c50)}
 & .wx-graph :is(.wc-title,.wc-center strong,.wc-item){color:var(--ink)}
 & .wx-graph small{color:var(--secondary)}
 & .wx-graph :is(.wc-tip,.wc-item.on,.wc-item:focus-visible){background:var(--wx-hover);color:#c4deff}
 & .wx-graph .wc-chart text{fill:var(--wx-axis)}
 & .wx-graph .wc-chart [stroke="#d6e1f3"]{stroke:var(--wx-grid)}
 & .wx-graph .wc-chart [stroke="#889db9"]{stroke:var(--wx-axis)}
 & .wx-graph .wc-chart [stroke="#2d65e7"]{stroke:var(--wx-1)}
 & .wx-graph .wc-chart [stroke="#fff"]{stroke:var(--wx-ring)}
 & .wx-graph .wc-chart :is([fill="#245ce0"],[fill="#175ce2"]){fill:var(--wx-1)}
 @media(forced-colors:active){
  #wxThemeMenu button[aria-checked=true],& nav button[aria-current=page],& .segment button[aria-pressed=true]{outline:1px solid Highlight;outline-offset:-1px}
 }`.replaceAll('&',':root[data-theme="dark"]');
 document.head.append(style);
 const names={light:'Clair',dark:'Sombre',system:'Système'};
 const paths={
  light:'M12 2v2m0 16v2M2 12h2m16 0h2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42M4.93 19.07l1.42-1.42m11.3-11.3 1.42-1.42M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0',
  dark:'M20.9 13A9 9 0 0 1 11 3.1a9 9 0 1 0 9.9 9.9ZM17 3v4m-2-2h4',
  system:'M4 4h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V6q0-2 2-2Zm8 14v3m-4 0h8M2 14h20',
  check:'m5 12 4 4L19 6'
 };
 function icon(mode){
  const n=document.createElementNS('http://www.w3.org/2000/svg','svg');
  n.setAttribute('viewBox','0 0 24 24');n.setAttribute('aria-hidden','true');
  const path=document.createElementNS(n.namespaceURI,'path');path.setAttribute('d',paths[mode]);n.append(path);return n
 }
 const menu=document.createElement('div'),toggle=document.createElement('button'),title=document.createElement('div'),hint=document.createElement('small');
 toggle.id='wxTheme';toggle.type='button';toggle.setAttribute('aria-haspopup','menu');toggle.setAttribute('aria-expanded','false');
 toggle.setAttribute('aria-controls','wxThemeMenu');toggle.setAttribute('aria-label','Thème de l’interface');
 menu.id='wxThemeMenu';menu.hidden=true;menu.setAttribute('role','menu');menu.setAttribute('aria-label','Apparence');
 title.className='wx-heading';title.textContent='Apparence';title.setAttribute('role','presentation');menu.append(title);
 document.getElementById('accountBtn').before(toggle);document.body.append(menu);
 let mode='system',transition;
 const choices=Object.keys(names).map(key=>{
  const item=document.createElement('button'),text=document.createElement('span');
  item.setAttribute('role','menuitemradio');item.type='button';item.dataset.themeChoice=key;item.tabIndex=-1;
  text.textContent=names[key];if(key==='system'){text.append(hint);hint.setAttribute('aria-hidden','true')}
  item.append(icon(key),text,icon('check'));menu.append(item);
  item.addEventListener('click',()=>{
   close(true);if(mode===key)return;
   render(key,true);window.wxSaveStyle?.({theme:key})
  });
  return item
 });
 function render(next,animate=false){
  if(!Object.prototype.hasOwnProperty.call(names,next))return;
  const resolved=next==='system'?(media.matches?'dark':'light'):next;
  if(animate&&html.dataset.theme!==resolved&&!reduced.matches){
   clearTimeout(transition);html.classList.add('wx-switching');
   transition=setTimeout(()=>html.classList.remove('wx-switching'),200)
  }
  mode=next;html.dataset.theme=resolved;html.dataset.themeMode=mode;
  const label=document.createElement('span'),chosen=document.createElement('span');
  chosen.textContent=' '+(mode==='system'?'Windows':names[mode].toLowerCase());label.append('Thème',chosen);
  toggle.replaceChildren(icon(mode),label);
  toggle.title='Thème · '+names[mode]+(mode==='system'?' ('+names[resolved].toLowerCase()+')':'');
  toggle.setAttribute('aria-description',toggle.title);
  hint.textContent='Windows · '+names[media.matches?'dark':'light'];
  for(const entry of choices)entry.setAttribute('aria-checked',String(entry.dataset.themeChoice===mode));
  window.dispatchEvent(new CustomEvent('wxTheme',{detail:{theme:mode,resolved}}))
 }
 function reposition(){
  if(menu.hidden)return;
  const anchor=toggle.getBoundingClientRect();
  menu.style.top=Math.round(anchor.bottom+8)+'px';
  menu.style.left=Math.max(10,Math.min(innerWidth-menu.offsetWidth-10,Math.round(anchor.right-menu.offsetWidth)))+'px'
 }
 function open(index){
  menu.hidden=false;toggle.setAttribute('aria-expanded','true');reposition();
  (choices[index]||choices.find(n=>n.getAttribute('aria-checked')==='true')).focus({preventScroll:true})
 }
 function close(restore=false){
  if(menu.hidden)return;
  menu.hidden=true;toggle.setAttribute('aria-expanded','false');if(restore)toggle.focus({preventScroll:true})
 }
 toggle.addEventListener('click',()=>menu.hidden?open():close(true));
 toggle.addEventListener('keydown',e=>{
  if(['ArrowDown','ArrowUp'].includes(e.key)){e.preventDefault();open(e.key==='ArrowDown'?0:choices.length-1)}
 });
 menu.addEventListener('keydown',e=>{
  const index=choices.indexOf(document.activeElement);
  if(e.key==='Tab'){close(true);return}
  if(e.key==='Escape'){e.preventDefault();e.stopPropagation();close(true);return}
  const move={ArrowDown:(index+1)%choices.length,ArrowUp:(index+choices.length-1)%choices.length,Home:0,End:choices.length-1};
  if(Number.isInteger(move[e.key])){e.preventDefault();choices[move[e.key]].focus()}
 });
 const outside=e=>{if(!menu.hidden&&!menu.contains(e.target)&&!toggle.contains(e.target))close()};
 document.addEventListener('pointerdown',outside,true);document.addEventListener('focusin',outside,true);
 window.addEventListener('resize',reposition);window.addEventListener('blur',()=>close());
 new MutationObserver(()=>{if(toggle.closest('[inert]'))close()}).observe(toggle.parentNode,{attributes:true,attributeFilter:['inert']});
 window.addEventListener('wxPrefs',e=>{if(typeof e.detail?.theme==='string')render(e.detail.theme)});
 media.addEventListener('change',()=>render(mode,true));
 render(mode)
})();
