;(()=>{
 'use strict';
 // Deux palettes pour les graphiques. L’accessible sépare les teintes pour un œil qui confond le
 // rouge et le vert, puis donne une forme à chacune. Le libellé reste écrit dans les deux cas.
 // Tout passe par la feuille de style : changer de palette ne recalcule et ne redessine rien.
 const html=document.documentElement,NAMES={standard:'Palette standard',distinct:'Palette accessible'};
 // Écarts vérifiés par calcul en deutéranopie et en protanopie, sur le fond clair puis sur le fond sombre.
 const HUES={light:['#2554cb','#059893','#9e70f2','#b78321','#991416','#a5459f','#557a09','#485265'],
  dark:['#579ef1','#0ab98d','#9f54d5','#db8803','#ed2c4d','#ca80bd','#5a8600','#717e92']};
 // Carré, rond, losange, triangle, croix, barre, triangle retourné, anneau. Une forme par teinte.
 const POINTS=[[8,8,92,8,92,92,8,92],null,[50,0,100,50,50,100,0,50],[50,4,100,96,0,96],
  [18,0,50,32,82,0,100,18,68,50,100,82,82,100,50,68,18,100,0,82,32,50,0,18],[0,30,100,30,100,70,0,70],[0,4,100,4,50,96],null];
 const pairs=list=>list.flatMap((v,i)=>i%2?[]:[[v,list[i+1]]]);
 const DISC='M50 0A50 50 0 1 1 50 100A50 50 0 1 1 50 0Z',HOLE='M50 24A26 26 0 1 0 50 76A26 26 0 1 0 50 24Z';
 const PATHS=POINTS.map((p,i)=>p?'M'+pairs(p).map(v=>v.join(' ')).join('L')+'Z':i===1?DISC:DISC+HOLE);
 // Le même contour pour un fichier exporté, qui ne connaît ni cercle ni masque.
 const around=(r,turn)=>Array.from({length:25},(_,k)=>[50+r*Math.sin(turn*k*Math.PI/12),50-r*Math.cos(k*Math.PI/12)].map(v=>Math.round(v*10)/10));
 const outline=i=>POINTS[i]?pairs(POINTS[i]):i===1?around(50,1):[...around(50,1),...around(26,-1)];
 const fold=s=>String(s??'').trim().normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/[ _-]+/g,' ');
 // Un état garde sa teinte et sa forme sur tous les écrans, quel que soit son rang.
 const STATES=[[/^(ok|joignable)$/,1],[/^hors ligne$/,2],[/^(a mettre a jour|mise a jour|to upgrade|warning|avertissement)$/,3],
  [/^(erreur|errors?|failed|failure|critical|ko|echec|install error|upgrade error)$/,4]];
 function slot(metric,label,index){
  if(['status','audit','reach'].includes(metric))return STATES.find(([pattern])=>pattern.test(fold(label)))?.[1]??7;
  // « Autres » réunit des catégories : la teinte neutre, tant qu’elle est libre.
  return /^Autres \(/.test(label)&&index<7?7:index
 }
 // Au-delà de huit catégories, la même teinte revient avec une autre forme.
 const hue=n=>n%8,shape=n=>(n+3*Math.floor(n/8))%8;
 const color=(n,standard)=>'var(--wx-d'+(hue(n)+1)+','+(standard||'var(--wx-'+(hue(n)+1)+')')+')';
 function dress(node,n,standard){
  node.dataset.mark=shape(n)+1;node.style.setProperty('--tone',color(n,standard));return node
 }
 // Repère placé près d’un libellé. La palette standard ne le montre pas.
 function mark(n,standard){const e=dress(el('em','wx-mark'),n,standard);e.setAttribute('aria-hidden','true');return e}
 // Même forme au milieu d’un secteur assez large pour la porter.
 function stamp(n,cx,cy,size){
  const g=document.createElementNS(svgNS,'path');
  g.setAttribute('d',PATHS[shape(n)]);g.setAttribute('fill-rule','evenodd');g.setAttribute('class','wx-stamp');
  g.setAttribute('transform','translate('+(cx-size/2)+' '+(cy-size/2)+') scale('+size/100+')');return g
 }
 let wanted='standard',off=false;
 const distinct=()=>!off&&wanted==='distinct';

 const card=el('section','card'),about=el('div','fill'),bar=el('div','segment'),sample=el('div','wx-palette-sample'),buttons=[];
 icons.shapes='M12 3L17 11H7ZM4 14H11V21H4ZM21 17.5A3.5 3.5 0 1 1 14 17.5A3.5 3.5 0 1 1 21 17.5Z';
 card.id='wxPalette';bar.setAttribute('role','group');bar.setAttribute('aria-label','Couleurs des graphiques');
 about.append(el('h2','','Couleurs des graphiques'),
  el('small','','Pour le Tableau de bord, la Supervision et les présentations. La palette accessible ajoute une forme à chaque couleur. Les valeurs ne changent pas.'));
 for(const [key,label] of Object.entries(NAMES)){
  const b=button(label,'','',()=>choose(key));b.dataset.palette=key;buttons.push(b);bar.append(b)
 }
 for(const [metric,label] of [['status','OK'],['status','À mettre à jour'],['status','Erreur'],['reach','Hors ligne'],['status','Inconnu']]){
  const n=slot(metric,label,0),item=el('span');item.append(dress(el('i'),n),label);sample.append(item)
 }
 sample.setAttribute('aria-label','Aperçu des états');
 card.append(icon('shapes'),about,bar,sample);
 queueMicrotask(()=>$('Reglages').prepend(card));
 function draw(){
  const on=distinct();
  if(on)html.dataset.palette='distinct';else delete html.dataset.palette;
  for(const b of buttons)b.setAttribute('aria-pressed',String(b.dataset.palette===wanted))
 }
 function choose(key){
  if(!Object.hasOwn(NAMES,key)||off)return false;
  if(key!==wanted){wanted=key;draw();window.wxSaveStyle({palette:key})}
  return true
 }
 window.addEventListener('wxPrefs',({detail})=>{
  if(Object.hasOwn(detail||{},'palette'))wanted=detail.palette==='distinct'?'distinct':'standard';
  // Les fonctions coupées arrivent dans le même message, avant que Fonctionnalités ne les applique.
  if(Array.isArray(detail?.disabled))off=detail.disabled.includes('chartPalette');
  draw()
 });
 window.addEventListener('wxFeaturesChanged',()=>{off=window.wxFeatures?.can('chartPalette')===false;draw()});
 draw();
 window.wxPalette=Object.freeze({slot,color,dress,mark,stamp,distinct,choose,
  // Un export est toujours sur fond blanc. Vingt catégories au plus, et « Autres ».
  hex:n=>HUES.light[hue(n)],hues:theme=>HUES[theme].slice(),
  drawn:()=>Array.from({length:21},(_,n)=>({color:HUES.light[hue(n)],points:outline(shape(n))}))});

 const on=':root[data-palette=distinct]',vars=list=>list.map((c,i)=>'--wx-d'+(i+1)+':'+c).join(';');
 const cut=POINTS.map((p,i)=>p&&'[data-mark="'+(i+1)+'"]{clip-path:polygon('+pairs(p).map(([x,y])=>x+'% '+y+'%').join(',')+')}');
 const where=on+' :is(.wx-mark,[data-mark]:not(.wx-mark))';
 document.head.append(el('style','',`
 ${on}{${vars(HUES.light)};${HUES.light.map((_,i)=>'--wx-'+(i+1)+':var(--wx-d'+(i+1)+')').join(';')}}
 ${on}[data-theme=dark]{${vars(HUES.dark)}}
 .wx-mark,.wx-stamp{display:none}
 ${on} .wx-mark{display:inline-block;vertical-align:-1px;margin-right:6px;flex:none}
 ${where}{width:11px;height:11px;min-width:11px;aspect-ratio:1;border-radius:0;background:var(--tone);forced-color-adjust:none}
 ${cut.filter(Boolean).map(rule=>where+rule).join('\n ')}
 ${where}:is([data-mark="2"],[data-mark="8"]){border-radius:50%}
 ${where}[data-mark="8"]{mask:radial-gradient(closest-side,transparent 48%,#000 54%)}
 ${on} .pa-chart .pa-columns{height:192px}
 ${on} .pa-col .wx-mark,${on} .sv-chart[data-type=column] .wx-mark{display:block;margin:0 auto 3px}
 ${on} .sv-chart[data-type=ring] .sv-entry{grid-template-columns:11px minmax(0,1fr) auto;column-gap:9px}
 ${on} .wx-stamp{display:inline;fill:var(--surface);stroke:none;pointer-events:none}
 @media(forced-colors:active){${where}{background:CanvasText!important}}
 #wxPalette{display:grid;grid-template-columns:auto minmax(0,1fr) auto;align-items:start;gap:10px;padding:13px 17px}
 #wxPalette>svg{width:18px;height:18px;color:var(--wx-accent)}
 #wxPalette h2{font-size:15px;margin-bottom:4px}
 #wxPalette .segment{display:flex;flex-wrap:nowrap;max-width:100%}
 .wx-palette-sample{grid-column:2/-1;display:flex;flex-wrap:wrap;gap:6px 18px;font-size:12.5px}
 .wx-palette-sample span{display:inline-flex;align-items:center;gap:7px}
 .wx-palette-sample i{width:9px;height:9px;border-radius:50%;background:var(--tone);print-color-adjust:exact}
 @media(max-width:760px){#wxPalette{grid-template-columns:auto minmax(0,1fr)}#wxPalette .segment{grid-column:2}}
 `))
})();
