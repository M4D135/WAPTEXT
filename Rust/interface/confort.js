;(()=>{
 'use strict';
 // Confort de lecture : densité, taille du texte et contraste, sans toucher à Windows.
 const html=document.documentElement,REST={density:'comfort',text:100,contrast:'normal'};
 const choices={
  density:['Densité',[['comfort','Confort'],['compact','Compact'],['dense','Très compact']]],
  text:['Taille du texte',[[100,'100 %'],[115,'115 %'],[130,'130 %']]],
  contrast:['Contraste',[['normal','Normal'],['high','Renforcé']]]
 };
 icons.text='M3 19L8.5 5L14 19M5 14.5H12M21 12V19M21 15.5A2.7 2.7 0 1 1 15.6 15.5A2.7 2.7 0 1 1 21 15.5Z';
 const card=el('section','card'),buttons=[];
 card.id='wxComfort';
 const about=el('div','fill'),rows=el('div','wx-comfort');
 about.append(el('h2','','Confort de lecture'),el('small','','Appliqué tout de suite, dans WAPTEXT seulement. Windows garde ses propres réglages.'));
 for(const [key,[title,list]] of Object.entries(choices)){
  const group=el('div','field'),bar=el('div','segment'),name=el('span','',title);
  name.id='wxComfort-'+key;bar.setAttribute('role','group');bar.setAttribute('aria-labelledby',name.id);
  for(const [value,label] of list){
   const b=button(label,'','',()=>choose({[key]:value}));
   b.type='button';b.dataset.comfort=key;b.dataset.value=value;buttons.push([b,key,value]);bar.append(b)
  }
  group.append(name,bar);rows.append(group)
 }
 const back=button('Affichage d’origine','','link',()=>choose({...REST}));
 back.type='button';back.id='wxComfortReset';
 card.append(icon('text'),about,back,rows);
 // En tête de page, une fois les autres cartes posées par leurs modules.
 queueMicrotask(()=>$('Reglages').prepend(card));

 let wanted={...REST},off=false,zoom=REST.text;
 // La fenêtre Windows agrandit toute la page, comme un navigateur. Les seuils
 // d’affichage suivent donc la largeur utile, repli du menu compris.
 function enlarge(size){zoom=size;try{bridge?.postMessage({action:'Zoom',text:size})}catch{}}
 function draw(){
  const shown=off?REST:wanted;
  html.dataset.density=shown.density;html.dataset.contrast=shown.contrast;
  for(const [b,key,value] of buttons)b.setAttribute('aria-pressed',String(wanted[key]===value));
  back.hidden=Object.keys(REST).every(key=>wanted[key]===REST[key]);
  if(shown.text!==zoom)enlarge(shown.text)
 }
 function choose(change){
  // Ctrl + molette change la taille sans prévenir. Cliquer sur la taille choisie la redonne.
  if(Object.keys(change).every(key=>wanted[key]===change[key])){if(change.text)enlarge(zoom);return}
  // Le bouton qui remet l’origine disparaît. Le curseur reste dans la carte.
  if(document.activeElement===back)buttons[0][0].focus();
  Object.assign(wanted,change);draw();window.wxSaveStyle(change)
 }
 window.addEventListener('wxPrefs',({detail})=>{
  for(const [key,[,list]] of Object.entries(choices))if(list.some(([value])=>value===detail?.[key]))wanted[key]=detail[key];
  // Les fonctions coupées arrivent dans le même message, avant que Fonctionnalités ne les applique.
  if(Array.isArray(detail?.disabled))off=detail.disabled.includes('comfort');
  draw()
 });
 window.addEventListener('wxFeaturesChanged',()=>{off=window.wxFeatures?.can('comfort')===false;draw()});
 draw();

 // Le mode Confort est l’affichage d’origine : aucune règle. Les deux autres
 // resserrent les hauteurs, jamais la taille du texte ni la largeur des colonnes.
 const tight=':root:is([data-density=compact],[data-density=dense])',sharp=':root[data-contrast=high]';
 document.head.append(el('style','',`
 #wxComfort{display:grid;grid-template-columns:auto minmax(0,1fr) auto;align-items:start;gap:10px;padding:13px 17px}
 #wxComfort>svg{width:18px;height:18px;color:var(--wx-accent)}
 #wxComfort h2{font-size:15px;margin-bottom:4px}
 #wxComfort .wx-comfort{grid-column:2/-1;display:flex;flex-wrap:wrap;gap:12px 22px}
 #wxComfort .segment{display:flex;flex-wrap:nowrap;width:fit-content;max-width:100%}
 #wxComfort .segment button{padding-inline:12px}

 :root[data-density=compact]{--d-cell:4px;--d-card:12px;--d-gap:10px;--d-line:31px;--d-pad:4px;--d-nav:26px;--d-head:50px;--tw-pad:3px}
 :root[data-density=dense]{--d-cell:1px;--d-card:8px;--d-gap:7px;--d-line:27px;--d-pad:2px;--d-nav:24px;--d-head:44px;--tw-pad:1px}
 & :is(body>header,aside>.brand){height:var(--d-head)}
 & main{padding-block:var(--d-gap)}
 & .page-head{margin-bottom:var(--d-gap)}
 & nav button{min-height:var(--d-nav);padding-block:2px}
 & #nav button.wx-disclosure{min-height:24px;padding-block:2px}
 & #nav h2.wx-group{margin-block:4px 0}
 & #native{margin-block:5px 7px}
 & :is(.page,.stack,.card,.ws-out .card){gap:var(--d-gap)}
 & :is(.card,.ws-out .card){padding:var(--d-card) calc(var(--d-card) + 4px)}
 & :is(.inset,.note,.ws-out .ws-metric){padding-block:var(--d-pad)}
 & body>footer{min-height:30px;padding-block:2px}
 :where(&) :is(button,button.link,.segment button){min-height:var(--d-line);padding-block:var(--d-pad)}
 :where(&) :is(input:not([type=checkbox],[type=radio]),select){padding-block:calc(var(--d-pad) + 1px)}
 & :is(#main,dialog) table:not(.tw table) :is(td,th){padding-block:var(--d-cell)}
 & :is(#main,dialog) :is(td,th) .tag{padding-block:1px}
 & :is(#main,dialog) :is(td,th) :is(button,select){min-height:18px;padding-block:0}
 & .ws-out details{padding-block:var(--d-pad)}
 & #Lieux [data-places] th{padding-block:0}
 & #Lieux [data-places] th button{padding-block:var(--d-cell)}
 & #main .db-metric{min-height:0;padding-block:var(--d-card)}
 `.replaceAll('&',tight)+`
 & {--secondary:#2d3b50;--line:#74849d;--wx-axis:#33435a}
 &[data-theme=dark]{--secondary:#dde7f6;--line:#7890b3;--wx-stroke:#8aa2c5;--wx-axis:#dde7f6}
 & :is(.card.tint,.card,button.outline,.quick button,dialog,kbd){border-color:var(--line)}
 & button.outline[aria-pressed=true]{border-color:var(--wx-accent)}
 & #pageModes button[aria-pressed=true]{color:var(--wx-accent)}
 & :is(input:not([type=checkbox],[type=radio]),select,textarea){border-color:var(--wx-stroke,var(--line))}
 & body>header :is(#finder,.target-wrap,#openLots){border-color:var(--wx-stroke,var(--line))}
 & :is(#finder,#finder kbd,nav h2,footer,th,.db-caption,.db-share,.db-banner .small,.pc-banner small){color:var(--secondary)}
 & :is(.segment,#apiModeBar) button:not([aria-pressed=true],[aria-selected=true]){color:var(--secondary)}
 :where(&) .tag{color:var(--secondary)}
 & :is(input,textarea)::placeholder{color:color-mix(in srgb,var(--secondary) 78%,var(--surface))}
 & :is(button,input,textarea,select):disabled{opacity:.75}
 `.replaceAll('&',sharp)))
})();
