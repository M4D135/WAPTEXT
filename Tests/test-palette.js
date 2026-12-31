'use strict';
// Palette accessible : écarts calculés, formes et libellés à l’écran et dans un fichier, retour en un clic.
// Le parc est fictif. Les deux palettes doivent montrer les mêmes valeurs.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const OK=1,LOST=2,UPGRADE=3,ERROR=4,OTHER=7;
const saves=t=>t.calls('SaveStyle').then(list=>list.map(q=>q.style));
const wait=(t,on)=>t.page.waitForFunction(on=>document.documentElement.dataset.palette===on,on);

// Daltonisme simulé par les matrices de Machado, Oliveira et Fernandes (2009), écart mesuré dans OKLab.
const SIGHT={normale:[[1,0,0],[0,1,0],[0,0,1]],
 protanopie:[[.152286,1.052583,-.204868],[.114503,.786281,.099216],[-.003882,-.048116,1.051998]],
 deutéranopie:[[.367322,.860646,-.227968],[.280085,.672501,.047413],[-.01182,.04294,.968881]]};
const linear=hex=>[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)/255).map(c=>c<=.04045?c/12.92:((c+.055)/1.055)**2.4);
const by=(m,v)=>m.map(row=>row.reduce((s,x,i)=>s+x*v[i],0));
const lab=v=>by([[.2104542553,.793617785,-.0040720468],[1.9779984951,-2.428592205,.4505937099],[.0259040371,.7827717662,-.808675766]],
 by([[.4122214708,.5363325363,.0514459929],[.2119034982,.6806995451,.1073969566],[.0883024619,.2817188376,.6299787005]],v).map(Math.cbrt));
const gap=(a,b,sight)=>{const [x,y]=[a,b].map(c=>lab(by(SIGHT[sight],linear(c)).map(n=>Math.min(1,Math.max(0,n)))));return 100*Math.hypot(...x.map((n,i)=>n-y[i]))};
const light=c=>by([[.2126,.7152,.0722]],linear(c))[0],contrast=(a,b)=>{const [x,y]=[light(a),light(b)].sort((p,q)=>q-p);return (x+.05)/(y+.05)};
const hex=rgb=>'#'+rgb.match(/\d+(\.\d+)?/g).slice(0,3).map(n=>Math.round(+n).toString(16).padStart(2,'0')).join('');

// Repères visibles d’une carte de graphique : forme, teinte, libellé, valeur.
const legend=(t,at)=>t.page.$$eval(at,rows=>rows.map(row=>{
 const m=[...row.querySelectorAll('[data-mark]')].filter(n=>getComputedStyle(n).display!=='none');
 return {n:m.length,mark:+m[0]?.dataset.mark||0,color:m[0]?getComputedStyle(m[0]).backgroundColor:'',cut:m[0]?getComputedStyle(m[0]).clipPath:'none',
  text:row.textContent.replace(/\s+/g,' ').trim()}}));
const texts=list=>list.map(e=>e.text);
const stamps=(t,at)=>t.page.$$eval(at,list=>list.filter(n=>getComputedStyle(n).display!=='none').length);

const suites={
 // Un essai ne regarde pas les couleurs, il les mesure. Trois états d’un même anneau se séparent deux à deux.
 async calcul(browser){
  const t=await start(browser),{page}=t;
  for(const theme of ['light','dark']){
   const hues=await page.evaluate(v=>wxPalette.hues(v),theme);
   const paper=await page.evaluate(v=>{document.documentElement.dataset.theme=v;return getComputedStyle(document.querySelector('.db-metric')?document.querySelector('#dashboard .card'):document.body).getPropertyValue('--surface').trim()},theme);
   assert.equal(new Set(hues).size,8);
   for(const c of hues)assert(contrast(c,paper.length===4?paper.replace(/[^#]/g,'$&$&'):paper)>=3,theme+' · '+c+' sur '+paper);
   for(const sight of ['protanopie','deutéranopie']){
    for(let i=1;i<7;i++)assert(gap(hues[i-1],hues[i],sight)>=8,[theme,sight,i,gap(hues[i-1],hues[i],sight).toFixed(1)].join(' '));
    for(const states of [[OK,UPGRADE,ERROR,OTHER],[OK,LOST,OTHER]])for(const a of states)for(const b of states)
     if(a<b)assert(gap(hues[a],hues[b],sight)>=8,[theme,sight,a,b,gap(hues[a],hues[b],sight).toFixed(1)].join(' '))
   }
   for(let i=1;i<7;i++)assert(gap(hues[i-1],hues[i],'normale')>=15,theme+' '+i)
  }
  // Teinte et forme ensemble ne se répètent jamais, même avec vingt catégories et « Autres ».
  const drawn=await page.evaluate(()=>wxPalette.drawn().map(v=>JSON.stringify(v)));
  assert.equal(drawn.length,21);assert.equal(new Set(drawn).size,21);
  assert.equal(new Set(drawn.slice(0,8).map(v=>JSON.stringify(JSON.parse(v).points))).size,8);
  assert(drawn.every(v=>JSON.parse(v).points.flat().every(n=>n>=0&&n<=100)));
  // Un état garde sa place quel que soit son rang, et l’inconnu ne ressemble à aucun autre.
  const slot=(metric,label)=>page.evaluate(([m,l])=>[0,3,6].map(i=>wxPalette.slot(m,l,i)),[metric,label]);
  for(const [metric,label,n] of [['status','OK',OK],['reach','Joignable',OK],['reach','Hors ligne',LOST],['status','À mettre à jour',UPGRADE],['audit','WARNING',UPGRADE],
   ['status','Erreur',ERROR],['audit','CRITICAL',ERROR],['status','Inconnu',OTHER],['reach','Non renseignée',OTHER],['status','Avis à revoir',OTHER]])assert.deepEqual(await slot(metric,label),[n,n,n],label);
  assert.deepEqual(await slot('site','Centre'),[0,3,6]);assert.deepEqual(await slot('site','Autres (4)'),[OTHER,OTHER,OTHER]);
  await t.end()
 },

 // Mêmes libellés et mêmes valeurs dans les deux palettes. Les formes n’existent que dans la seconde.
 async ecrans(browser){
  const t=await start(browser,{count:90}),{page}=t,at=id=>'#dashboard [data-widget='+id+'] :is(.pa-row,.pa-col)';
  // Un état par famille, pour lire quatre catégories dans le même anneau.
  await page.evaluate(()=>{const {park}=natif;natif.park=()=>{const p=park();p.hosts.forEach((h,i)=>{h.status=['OK','OK','OK','TO-UPGRADE','ERROR',''][i%6];h.reachable=['OK','OK','DISCONNECTED',''][i%4]});return p};wxSource.hosts(()=>{},true)});
  await t.answer('hosts',{ready:true,count:90,stamp:'12/10/2026 08:00:00'});await t.apply();
  const plain={};
  for(const id of ['status','age','site'])plain[id]=await legend(t,at(id));
  assert.deepEqual(plain.status.map(e=>e.text.replace(/\d+$/,'')),['OK','À mettre à jour','Erreur','Inconnu']);
  assert.equal(await stamps(t,'#dashboard .wx-stamp'),0);assert(plain.site.every(e=>!e.n));assert(plain.status.every(e=>e.cut==='none'));
  await page.evaluate(()=>show('Supervision'));const ring='.sv-chart[data-type=ring] .sv-entry',before=await legend(t,ring);
  assert.equal(await stamps(t,'.sv-stamp'),0);
  await page.evaluate(()=>wxPalette.choose('distinct'));await wait(t,'distinct');
  const hues=await page.evaluate(()=>wxPalette.hues(document.documentElement.dataset.theme==='dark'?'dark':'light'));
  const after=await legend(t,ring);assert.deepEqual(texts(after),texts(before));
  assert.deepEqual(after.slice(0,4).map(e=>e.mark),[2,4,5,8]);assert.deepEqual(after.slice(4,7).map(e=>e.mark),[2,3,8]);
  for(const e of after){assert.equal(e.n,1);assert.equal(hex(e.color),hues[e.mark-1]);assert.equal(e.cut==='none',[2,8].includes(e.mark))}
  const paint=await page.$eval('.sv-ring',n=>getComputedStyle(n).backgroundImage);
  for(const i of [OK,UPGRADE,ERROR,OTHER])assert(paint.replace(/rgb\(([^)]*)\)/g,m=>hex(m)).includes(hues[i]),paint);
  assert.equal(await stamps(t,'.sv-card:has([data-type=ring]) .sv-stamp'),7);
  await page.evaluate(()=>show('Parc'));
  for(const id of ['status','age','site']){
   const now=await legend(t,at(id));
   assert.deepEqual(texts(now),texts(plain[id]),id);
   assert.equal(new Set(now.map(e=>e.mark)).size,now.length,id);
   for(const e of now){assert.equal(e.n,1);assert.equal(hex(e.color),hues[e.mark-1])}
  }
  assert.equal(await stamps(t,'#dashboard [data-widget=status] .wx-stamp'),4);
  // La forme et son trait ont la même teinte. La barre aussi.
  const arcs=await page.$$eval('#dashboard [data-widget=status] circle[pathLength]',list=>list.map(n=>getComputedStyle(n).stroke));
  assert.deepEqual(arcs.map(hex),[OK,UPGRADE,ERROR,OTHER].map(i=>hues[i]));
  // Rien ne déborde : la forme ajoutée ne coupe ni un libellé ni une colonne.
  assert.deepEqual(await page.$$eval('#dashboard .pa-columns,#dashboard .pa-col,#dashboard .pa-legend',list=>list.filter(n=>n.scrollHeight>n.clientHeight+1).map(n=>n.className)),[]);
  // Un camembert de requête suit la même règle, avec dix catégories et « Autres ».
  const pie=await page.evaluate(()=>{const at=document.createElement('div');at.id='pie';document.querySelector('#dashboard').append(at);
   const rows=[...'ABCDEFGHIJKL'].flatMap((m,i)=>Array.from({length:14-i},()=>[m]));
   wxChart.render(at,['Modèle'],rows,{type:'pie',group:'Modèle',metric:'count',value:'',period:'value',limit:10});return at.querySelectorAll('.wc-item').length});
  const wedges=await legend(t,'#pie .wc-item');assert.equal(pie,11);assert.equal(new Set(wedges.map(e=>e.mark+e.color)).size,11);
  // Imprimé ou en contraste forcé, il reste la forme et le libellé.
  await page.emulateMedia({forcedColors:'active'});
  assert.equal(new Set((await legend(t,at('status'))).map(e=>e.mark)).size,4);await page.emulateMedia({forcedColors:'none'});
  await t.end()
 },

 // Réglages : un clic pour changer, un clic pour revenir. Un refus rend l’ancien choix.
 async reglages(browser){
  const t=await start(browser),{page}=t;
  await page.evaluate(()=>show('Reglages'));await t.answer('open',{module:'Reglages',html:'<p>Réglages fictifs</p>',revision:2});
  const pressed=()=>page.$$eval('#wxPalette button',l=>l.map(n=>[n.textContent,n.getAttribute('aria-pressed')]));
  assert.deepEqual(await pressed(),[['Palette standard','true'],['Palette accessible','false']]);
  await t.click('#wxPalette [data-palette=distinct]');await wait(t,'distinct');
  assert.deepEqual(await pressed(),[['Palette standard','false'],['Palette accessible','true']]);
  assert.deepEqual(await saves(t),[{palette:'distinct'}]);
  // Le même bouton une seconde fois n’écrit rien.
  await t.click('#wxPalette [data-palette=distinct]');assert.equal((await saves(t)).length,1);
  await t.click('#wxPalette [data-palette=standard]');await wait(t,undefined);
  assert.deepEqual((await saves(t)).at(-1),{palette:'standard'});assert.deepEqual(await pressed(),[['Palette standard','true'],['Palette accessible','false']]);
  // Support en lecture seule : l’écran revient à ce qui est enregistré, et le dit.
  await page.evaluate(()=>{const bridge=window.chrome.webview,{postMessage}=bridge;
   bridge.postMessage=m=>m.action==='SaveStyle'?setTimeout(()=>natif.emit({action:'SaveStyle',ok:false,error:'Le fichier est en lecture seule.'}),4):postMessage.call(bridge,m)});
  await t.click('#wxPalette [data-palette=distinct]');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('lecture seule'));
  await wait(t,undefined);assert.equal((await pressed())[0][1],'true');
  // Fonction coupée : la carte disparaît et la palette standard revient, sans perdre le choix.
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{palette:'distinct',disabled:['chartPalette']}})));
  await wait(t,undefined);assert.equal(await page.isVisible('#wxPalette'),false);assert.equal(await page.evaluate(()=>wxPalette.choose('distinct')),false);
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));await wait(t,'distinct');
  // Une valeur inconnue ne laisse pas l’écran sans couleur.
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{palette:'sepia'}})));await wait(t,undefined);
  await t.end()
 },

 // Le fichier reçoit les teintes et les formes de l’écran. En palette standard, il ne reçoit rien de plus qu’avant.
 async fichier(browser){
  const t=await start(browser),{page}=t;await page.evaluate(()=>show('Supervision'));
  const report=async()=>{
   await t.click('#sv-present');await page.locator('#wxPresentation button',{hasText:'Exporter'}).first().click();
   await t.waiting('ExportPresentation');
   const q=await page.evaluate(()=>natif.waiting.find(q=>q.action==='ExportPresentation').report);
   await t.answer('ExportPresentation',{path:'C:\\\\Demo\\\\revue.html',bytes:1200});
   await page.waitForFunction(()=>document.querySelector('#wxPresentation .pr-state')?.textContent.includes('Fichier vérifié'));
   await page.evaluate(()=>wxPresentation.close());return q
  };
  const standard=await report();
  assert.equal(standard.palette,undefined);assert(standard.widgets.every(w=>w.marks===undefined&&w.metric===undefined&&w.slot===undefined));
  await page.evaluate(()=>wxPalette.choose('distinct'));await wait(t,'distinct');
  const accessible=await report(),hues=await page.evaluate(()=>wxPalette.hues('light'));
  assert.deepEqual(accessible.palette.map(v=>v.color).slice(0,8),hues);
  const rings=accessible.widgets.filter(w=>w.type==='ring');assert(rings.length>=1);
  for(const w of rings){assert.equal(w.marks.length,Math.min(w.rows.length,w.limit+1));assert(w.marks.every(n=>n>=0&&n<21))}
  assert.deepEqual(rings[0].rows.map(r=>[r.label,rings[0].marks[rings[0].rows.indexOf(r)]]),[['OK',OK],['À mettre à jour',UPGRADE]]);
  // Hors couleur, les deux fichiers décrivent les mêmes chiffres.
  const same=({palette,...r})=>({...r,widgets:r.widgets.map(({color,marks,...w})=>w)});
  assert.deepEqual(same(accessible),same(standard));
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv.slice(2);
 try{for(const [name,run] of Object.entries(suites))if(!only.length||only.includes(name)){await run(browser);console.log('OK '+name)}}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
