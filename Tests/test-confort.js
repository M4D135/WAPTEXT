'use strict';
// Confort de lecture : densité, taille du texte, contraste. Chaque réglage s’applique tout de suite,
// revient à l’ouverture et se coupe. À 130 % sur un petit écran, aucun écran ne perd ses boutons.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const nativeViews=require('./vues-rust.js');
const FULL={density:'dense',text:130,contrast:'high'};
const look=p=>p.evaluate(()=>({...document.documentElement.dataset}));
const pressed=p=>p.$$eval('#wxComfort [aria-pressed=true]',list=>list.map(b=>b.textContent));
const zooms=t=>t.calls('Zoom').then(list=>list.map(q=>q.text));
const saved=t=>t.calls('SaveStyle').then(list=>list.map(q=>q.style));
const pick=(t,label)=>t.page.locator('#wxComfort').getByRole('button',{name:label,exact:true}).click();
const tick=p=>p.evaluate(()=>new Promise(done=>setTimeout(done,30)));

// Contraste d’un texte ou d’une bordure sur son fond, dégradés compris.
const contrast=()=>{
 const ink=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
 const rgba=c=>{ink.clearRect(0,0,1,1);ink.fillStyle=c;ink.fillRect(0,0,1,1);const d=ink.getImageData(0,0,1,1).data;return [d[0],d[1],d[2],d[3]/255]};
 const over=(a,b)=>[0,1,2].map(i=>a[i]*a[3]+b[i]*(1-a[3])).concat(1);
 const lum=c=>c.slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:Math.pow((x+.055)/1.055,2.4)).reduce((s,x,i)=>s+x*[.2126,.7152,.0722][i],0);
 const ratio=(a,b)=>{const x=lum(a),y=lum(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05)};
 const tint=c=>Math.max(...c.slice(0,3))-Math.min(...c.slice(0,3))>74;
 const ground=n=>{
  const stack=[];
  for(let a=n;a;a=a.parentElement){
   const s=getComputedStyle(a),c=rgba(s.backgroundColor);
   const stops=(s.backgroundImage.match(/rgba?\([^)]*\)|color\([^)]*\)/g)||[]).map(rgba).filter(x=>x[3]>.4);
   if(stops.length)stack.push([0,1,2,3].map(i=>stops.reduce((t,x)=>t+x[i],0)/stops.length));
   if(c[3])stack.push(c);
   if(c[3]>.98||stops.length&&stops.every(x=>x[3]>.98))break
  }
  return stack.reduceRight((b,c)=>over(c,b),[255,255,255,1])
 };
 const seen=(n,why,r)=>why+' '+(n.closest('[id]')?.id||'')+' '+n.tagName+'.'+n.className+' '+r.toFixed(2)+' '+n.textContent.trim().slice(0,20),out=[];
 const walk=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
 while(walk.nextNode()){
  const n=walk.currentNode.parentElement;
  if(!walk.currentNode.data.trim()||!n.checkVisibility({visibilityProperty:true,opacityProperty:true})||n.closest('svg,script,style,.wx-sr,:disabled'))continue;
  const bg=ground(n),fg=over(rgba(getComputedStyle(n).color),bg),r=ratio(fg,bg);
  if(r<(tint(fg)||tint(bg)?4.5:6.3))out.push(seen(n,'texte',r))
 }
 for(const n of document.querySelectorAll('input:not([type=checkbox],[type=radio]),select,textarea')){
  if(!n.checkVisibility({visibilityProperty:true})||n.closest(':disabled')||parseFloat(getComputedStyle(n).borderTopWidth)<1)continue;
  const bg=ground(n.parentElement),r=ratio(over(rgba(getComputedStyle(n).borderTopColor),bg),bg);
  if(r<3)out.push(seen(n,'bord',r))
 }
 // Un choix actif se voit à côté de ses voisins : fond, texte ou bord nettement différent.
 for(const n of document.getAnimations())if(n instanceof CSSTransition)n.finish();
 for(const on of document.querySelectorAll('[aria-pressed=true],[aria-selected=true]')){
  const key=on.hasAttribute('aria-pressed')?'aria-pressed':'aria-selected',usable=n=>!n.disabled&&n.checkVisibility({visibilityProperty:true});
  const off=[...on.parentElement.children].find(n=>n.getAttribute(key)==='false'&&usable(n));
  if(!off||!usable(on))continue;
  const a=getComputedStyle(on),b=getComputedStyle(off),slide=on.parentElement.id==='pageModes'?rgba(getComputedStyle(on.parentElement,'::before').backgroundColor):[0,0,0,0];
  const pairs=[[over(slide,ground(on)),ground(off)],[rgba(a.color),rgba(b.color)],[rgba(a.borderTopColor),rgba(b.borderTopColor)]];
  const gap=Math.max(...pairs.flatMap(([x,y])=>[0,1,2].map(i=>Math.abs(x[i]-y[i]))));
  if(gap<30)out.push(seen(on,'choix',gap))
 }
 return out
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 async function open(id,options){const t=await start(browser,options);t.go=await nativeViews(t);await t.go(id);return t}
 try{
  // Départ : l’affichage d’origine ne demande rien à la fenêtre.
  let t=await open('Reglages',{}),p=t.page;
  assert.deepEqual((({density,contrast})=>({density,contrast}))(await look(p)),{density:'comfort',contrast:'normal'});
  assert.deepEqual(await pressed(p),['Confort','100 %','Normal']);
  assert.equal(await p.locator('#wxComfortReset').isVisible(),false);
  assert.equal(await p.evaluate(()=>$('Reglages').firstElementChild.id),'wxComfort');
  assert.deepEqual([await zooms(t),await saved(t)],[[],[]]);
  // Chaque choix s’applique tout de suite et s’enregistre seul.
  await pick(t,'Très compact');await pick(t,'130 %');await pick(t,'Renforcé');await tick(p);
  assert.deepEqual(await pressed(p),['Très compact','130 %','Renforcé']);
  assert.deepEqual([(await look(p)).density,(await look(p)).contrast],['dense','high']);
  assert.deepEqual(await saved(t),[{density:'dense'},{text:130},{contrast:'high'}]);
  assert.deepEqual(await zooms(t),[130]);
  // Cliquer sur la taille déjà choisie la redonne : Ctrl + molette a pu la changer.
  await pick(t,'130 %');
  assert.deepEqual([await zooms(t),(await saved(t)).length],[[130,130],3]);
  // Un thème enregistré ensuite garde le confort choisi.
  await p.evaluate(()=>wxSaveStyle({theme:'dark'}));await tick(p);
  assert.deepEqual([(await look(p)).density,(await zooms(t)).length],['dense',2]);
  // Retour à l’origine d’un clic. Le curseur reste dans la carte.
  await t.click('#wxComfortReset');await tick(p);
  assert.deepEqual(await pressed(p),['Confort','100 %','Normal']);
  assert.deepEqual((await saved(t)).at(-1),{density:'comfort',text:100,contrast:'normal'});
  assert.equal((await zooms(t)).at(-1),100);
  assert.equal(await p.evaluate(()=>document.activeElement.closest('#wxComfort')!==null),true);
  // Un enregistrement refusé remet l’affichage enregistré, taille comprise.
  await p.evaluate(()=>{const post=chrome.webview.postMessage;chrome.webview.postMessage=q=>{if(q.action!=='SaveStyle')return post(q);setTimeout(()=>natif.emit({action:'SaveStyle',ok:false,error:'Disque en lecture seule.'}),4)}});
  await pick(t,'115 %');await tick(p);
  assert.deepEqual(await pressed(p),['Confort','100 %','Normal']);
  assert.deepEqual((await zooms(t)).slice(-2),[115,100]);
  assert.match(await t.status(),/Affichage non enregistré. Disque en lecture seule./);
  // Une sélection de comptes s’annonce. Vidée avant l’annonce, elle ne laisse pas « Annuaire, » tout seul.
  const heard=list=>p.evaluate(list=>{
   $('wxSay').textContent='';
   for(const text of list){const view=document.createElement('div');view.innerHTML='<div class="ad-selection"><strong role="status">'+text+'</strong></div>';wxClavier.rendered(view)}
   return new Promise(done=>setTimeout(()=>done($('wxSay').textContent),700))
  },list);
  assert.equal(await heard(['2 / 9 sélectionnés']),'Annuaire, 2 sur 9 sélectionnés');
  assert.equal(await heard(['3 / 9 sélectionnés','']),'');
  await t.end();

  // Réouverture : le choix enregistré vaut dès la première image. Une valeur inconnue est ignorée.
  t=await open('Reglages',{style:FULL});
  assert.deepEqual(await pressed(t.page),['Très compact','130 %','Renforcé']);
  assert.deepEqual(await zooms(t),[130]);
  await t.page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{density:'petite',text:400,contrast:7}})));
  assert.deepEqual(await pressed(t.page),['Très compact','130 %','Renforcé']);
  // Couper la fonction rend l’affichage d’origine sans oublier le choix.
  await t.click('#wxFeatures>summary');
  const toggle=async on=>{await t.page.locator('#wxFeatures [data-feature=comfort]').setChecked(on);await t.page.locator('#wxFeatures').getByRole('button',{name:'Appliquer',exact:true}).click();await tick(t.page)};
  await toggle(false);
  assert.deepEqual([(await look(t.page)).density,(await look(t.page)).contrast,(await zooms(t)).at(-1)],['comfort','normal',100]);
  assert.equal(await t.page.locator('#wxComfort').isVisible(),false);
  await toggle(true);
  assert.deepEqual([(await look(t.page)).density,(await zooms(t)).at(-1)],['dense',130]);
  await t.end();
  t=await open('Reglages',{style:{...FULL,disabled:['comfort']}});
  assert.deepEqual([(await look(t.page)).density,(await look(t.page)).contrast,await zooms(t)],['comfort','normal',[]]);
  await t.end();

  // La densité resserre les lignes sans toucher au texte. Les couleurs d’état restent les mêmes.
  const rows=[];
  for(const density of ['comfort','compact','dense']){
   t=await open('Postes',{style:{density,contrast:density==='compact'?'high':'normal'}});
   rows.push(await t.page.evaluate(()=>{
    const row=document.querySelector('#machineTable tbody tr'),tag=row.querySelector('.tag'),s=getComputedStyle(tag);
    return {height:row.getBoundingClientRect().height,font:getComputedStyle(row.cells[2]).fontSize,state:[tag.textContent,s.color,s.backgroundColor].join(),
     small:[...document.querySelectorAll('header button,#main button,#nav button')].filter(b=>b.checkVisibility()&&!b.closest('td,th')&&b.getBoundingClientRect().height<24).map(b=>b.id||b.textContent)}
   }));
   await t.end()
  }
  // Un écart de moins de trois pixels ne se voit pas et dépend du système : une case garde alors sa marge.
  assert(rows[0].height-rows[1].height>=3&&rows[1].height-rows[2].height>=3&&rows[2].height>=20,JSON.stringify(rows));
  for(const key of ['font','state'])assert.equal(new Set(rows.map(r=>r[key])).size,1,key);
  assert.deepEqual(rows.flatMap(r=>r.small),[]);

  // Contraste renforcé, clair et sombre, sur tous les écrans. Sans lui, un choix actif se voit aussi.
  for(const theme of ['light','dark'])for(const level of ['high','normal']){
   t=await open('Parc',{theme,style:{density:'dense',contrast:level,theme}});p=t.page;
   const weak=[];
   for(const id of await p.evaluate(()=>Object.keys(pages))){await t.go(id);weak.push(...(await p.evaluate(contrast)).filter(w=>level==='high'||w.startsWith('choix')).map(w=>theme+' '+id+' '+w))}
   assert.deepEqual(weak,[]);
   if(level==='high')await t.shot('confort-'+theme);
   await t.end()
  }

  // La fenêtre agrandit toute la page. L’écran utile rétrécit d’autant : 1 366 × 768 à 130 %, puis
  // avec Windows à 125 et 150 %. Rien ne déborde et chaque commande de l’en-tête reste atteignable.
  for(const [scale,width,height,folded] of [[1.3,1050,590,false],[1.625,840,472,true],[1.95,700,393,true]]){
   t=await open('Parc',{viewport:{width,height},scale,style:FULL});p=t.page;
   assert.equal(await p.evaluate(()=>document.querySelector('aside').offsetWidth<100),folded,'menu '+width);
   for(const id of await p.evaluate(()=>Object.keys(pages))){
    await t.go(id);
    const lost=await p.evaluate(()=>{
     const out=[],main=$('main');
     for(const n of [document.documentElement,main,document.querySelector('header'),document.querySelector('.page-head')])if(n.scrollWidth>n.clientWidth+1)out.push('déborde '+(n.id||n.tagName));
     for(const b of document.querySelectorAll('header button,header input,.page-head button,footer button,#wxBar button,main button,main input,main select')){
      if(!b.checkVisibility({visibilityProperty:true})||!b.offsetWidth)continue;
      const r=b.getBoundingClientRect();let hidden=r.right>innerWidth+1||r.left<-1;
      // Un tableau défile de côté. Ailleurs, une commande hors du cadre est perdue.
      for(let a=b.parentElement;a&&hidden;a=a.parentElement)if(['auto','scroll'].includes(getComputedStyle(a).overflowX)&&a!==main&&a.scrollWidth>a.clientWidth)hidden=false;
      if(hidden)out.push('hors écran '+(b.id||b.textContent.trim()||b.className))
     }
     for(const a of main.querySelectorAll('.card')){
      const b=a.nextElementSibling;if(!b?.matches('.card')||!a.checkVisibility()||!b.checkVisibility())continue;
      const x=a.getBoundingClientRect(),y=b.getBoundingClientRect();
      if(Math.max(y.top-x.bottom,y.left-x.right)<4)out.push('cartes collées '+b.textContent.trim().slice(0,30))
     }
     return out
    });
    assert.deepEqual(lost,[],id+' '+width+' × '+height)
   }
   await t.go('Reglages');await t.shot('confort-'+width);await t.end()
  }
  console.log('Confort de lecture : choix, refus, réouverture, coupure, densités, contrastes et petits écrans.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
