'use strict';
// Test du module isolé avec relevé fictif, rendu et échanges de fichiers simulés.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
(async()=>{
 const dir=process.env.WX_INTERFACE||path.join(__dirname,'../Rust/interface');
 const moduleSource=fs.readFileSync(process.env.WX_PRESENTATION||path.join(dir,'presentation.js'),'utf8');
 const style=fs.readFileSync(path.join(dir,'index.html'),'utf8').match(/<style>([\s\S]*?)<\/style>/)[1];
 assert(!/<\/script>/i.test(moduleSource));
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}});
  const failures=[];page.on('pageerror',e=>failures.push(e.message));page.on('request',req=>failures.push(req.url()));
  await page.route('**/*',route=>route.abort());page.setDefaultTimeout(4000);
  await page.setContent('<!DOCTYPE html><html lang="fr"><head><style>'+style+'</style></head><body><button id="accountBtn">Retour</button></body></html>');
  await page.addScriptTag({path:path.join(dir,'theme.js')});
  await page.addScriptTag({content:moduleSource});
  await page.evaluate(()=>{
   window.widgets=['number','bar','ring','column','line','table'].map((type,i)=>({
    id:'w'+i,title:['Connexions','État des postes','Agents','Versions','Tendance','Packages'][i],
    section:i<3?'Inventaire':'Mises à jour',type,value:i?i*4:null,color:'#1467df',rows:[{label:'Exemple',value:8}]
   }));
   window.wxSupervision={render(w){
    const c=document.createElement('span');c.style.fontSize='10cqh';c.textContent=w.value??'Indisponible';return c
   }};
   window.saves=[];window.outputs=[];window.exits=0;
   window.start=(slides={})=>wxPresentation.open({
    title:'Bilan fictif',source:'Démonstration',date:'31/08/2026',context:'Réserves <img src=x onerror=alert(1)>',
    widgets,...slides,
    onSave:async s=>{if(window.refuse)throw Error('Tableau modifié');saves.push(s)},
    onExport:async(f,s)=>{outputs.push({f,s});return 'Copie '+f},
    onClose:()=>exits++
   });
   start()
  });
  const locate=selector=>page.locator('#wxPresentation '+selector);
  const click=name=>page.getByRole('button',{name,exact:true}).click();
  const key=name=>page.keyboard.press(name);
  const tile=locate('.pr-area .pr-tile').first();
  const inspect=label=>page.getByLabel(label+' en pourcentage',{exact:true});
  const pages=locate('.pr-mini');
  const message=()=>locate('.pr-state').innerText();
  const slide=locate('.pr-slide').first();
  const fit=async()=>{
   const r=await slide.boundingBox();assert(r.width>100&&r.height>0&&Math.abs(r.width/r.height-16/9)<.01);
   assert(await page.evaluate(()=>document.querySelector('#wxPresentation').scrollWidth<=innerWidth))
  };
  assert.equal(await pages.count(),2);await fit();
  assert.equal(await page.locator('#wxPresentation img').count(),0);
  assert.equal(await page.locator('#wxPresentation:modal').count(),1);
  assert.equal(await page.evaluate(()=>wxPresentation.compose(widgets).map(s=>s.title).join('/')),'Inventaire/Mises à jour');
  assert(await page.evaluate(()=>{
   for(let n=1;n<80;n++){
    const data=Array.from({length:n},(_,i)=>({...widgets[i%6],id:String(i)}));
    const slides=wxPresentation.compose(data);
    if(slides.flatMap(s=>s.items).length!==n)return false;
    for(const s of slides)for(const p of s.items){
     if(p.w<5||p.h<5||p.x+p.w>100.0001||p.y+p.h>100.0001)return false;
     if(Object.keys(p).sort().join()!=='h,id,w,x,y')return false
    }
   }
   return true
  }));
  await click('Source et limites');assert.match(await locate('.pr-details').innerText(),/Réserves <img/);await key('Escape');
  await page.getByRole('button',{name:'Ajouter Versions',exact:true}).dragTo(locate('.pr-area'));
  assert.equal(await locate('.pr-tile').count(),4);await click('Annuler');assert.equal(await locate('.pr-tile').count(),3);
  await click('Ajouter une diapo');
  const title=page.getByLabel('Titre de la diapo',{exact:true});
  await title.fill('Mesure du jour');await title.press('Enter');
  await click('Présenter');assert.match(await message(),/vide/);assert.equal(await page.evaluate(()=>saves.length),0);
  await click('Ajouter Versions');await click('Sélectionner Versions');
  assert.equal(await locate('.pr-tile').count(),1);
  await click('Ajouter Tendance');await click('Répartir les widgets');
  await click('Sélectionner Versions');
  await key('ArrowRight');assert.equal(await inspect('Gauche').inputValue(),'0.1');
  await key('Shift+ArrowRight');assert.equal(await inspect('Gauche').inputValue(),'1.1');
  await key('Control+ArrowLeft');assert.equal(await inspect('Largeur').inputValue(),'49.1');
  await inspect('Hauteur').fill('40');await key('Tab');
  const drag=async(el,dx,dy)=>{
   const r=await el.boundingBox();await page.mouse.move(r.x+r.width/2,r.y+r.height/2);await page.mouse.down();
   await page.mouse.move(r.x+r.width/2+dx,r.y+r.height/2+dy,{steps:9});await page.mouse.up()
  };
  await drag(tile,36,32);
  assert(+await inspect('Haut').inputValue()>0);
  assert.equal(await locate('.pr-grip:visible').count(),8);
  await drag(locate('[data-edge=se]'),-44,-27);
  assert(+await inspect('Hauteur').inputValue()<40);
  await click('Annuler');assert.equal(await inspect('Hauteur').inputValue(),'40');
  await click('Rétablir');assert(+await inspect('Hauteur').inputValue()<40);
  await inspect('Largeur').fill('0');await key('Tab');assert.equal(await inspect('Largeur').inputValue(),'5');
  await click('Premier plan');assert.equal(await locate('.pr-tile').last().getAttribute('aria-label'),'Versions');
  await click('Arrière-plan');assert.equal(await tile.getAttribute('aria-label'),'Versions');
  await click('Retirer le widget');assert.equal(await locate('.pr-tile').count(),1);
  await click('Annuler');await click('Dupliquer la diapo');assert.equal(await pages.count(),4);
  await click('Monter la diapo');await click('Descendre la diapo');await click('Supprimer la diapo');
  assert.equal(await pages.count(),3);
  // Un refus d’écriture reste signalé sans empêcher la projection.
  await page.evaluate(()=>window.refuse=true);await click('Présenter');
  assert.equal(await page.locator('#wxPresentation').getAttribute('aria-label'),'Projection','Projection bloquée par un refus d’écriture');
  await key('Escape');assert.equal(await message(),'Modifications à enregistrer');
  await page.evaluate(()=>window.refuse=false);await click('Enregistrer');assert.equal(await page.evaluate(()=>saves.length),1);
  assert(await page.evaluate(()=>saves[0][1].title==='Mesure du jour'&&!JSON.stringify(saves).includes('Réserves')));
  for(const f of ['html','pdf','xlsx','csv','pptx']){
   await page.getByLabel('Format d’export',{exact:true}).selectOption(f);await click('Exporter');assert.equal(await message(),'Copie '+f)
  }
  assert(await page.evaluate(()=>outputs.every(e=>JSON.stringify(e.s)===JSON.stringify(saves[0]))));
  assert(await page.evaluate(()=>saves[0].every(s=>s.items.every(p=>[p.x,p.y,p.w,p.h].every(v=>Number.isInteger(10*v))))));
  await click('Composer automatiquement');assert.equal(await pages.count(),2);
  await title.fill('  ');await title.press('Enter');
  await click('Exporter');assert.equal(await page.evaluate(()=>outputs.at(-1).s[0].title),'Diapo 1');
  await page.emulateMedia({colorScheme:'dark'});
  await page.waitForSelector('html[data-theme="dark"]:not(.wx-switching)');
  const paper=await slide.evaluate(s=>getComputedStyle(s).backgroundColor);
  assert.equal(paper,await page.evaluate(()=>getComputedStyle(document.getElementById('wxPresentation')).backgroundColor));
  await click('Présenter');assert.equal(await page.evaluate(()=>saves.length),2);
  assert.equal(await page.evaluate(()=>saves[1][0].title),'Diapo 1');
  assert.equal(await locate('.pr-read .pr-slide').evaluate(s=>getComputedStyle(s).backgroundColor),paper);
  assert.equal(await locate('.pr-read .pr-grip').count(),0);
  await key('ArrowRight');assert.match(await locate('.pr-read .pr-head').innerText(),/Mises à jour/);
  await key('Home');assert.match(await locate('.pr-read .pr-head').innerText(),/Diapo 1/);
  await click('Suivant');await click('Précédent');
  await key('Escape');await locate('.pr-work').waitFor();
  await click('Retour à la supervision');assert.equal(await page.evaluate(()=>exits),1);
  await page.evaluate(()=>start({slides:[{title:'Absent',items:[{id:'retiré',x:0,y:0,w:50,h:30}]}]}));
  await click('Présenter');assert.match(await message(),/indisponibles/);await click('Composer automatiquement');
  await key('Escape');await click('Continuer à modifier');
  for(const width of [1440,1024,840,480,360]){
   await page.setViewportSize({width,height:720});await fit()
  }
  await click('Widgets');await click('Ajouter Versions');await click('Diapos');await click('Ajouter une diapo');
  await page.evaluate(()=>wxPresentation.close());assert.equal(await page.locator('#wxPresentation').count(),0);
  assert.equal(await page.evaluate(()=>exits),1);assert.deepEqual(failures,[]);
  console.log('Présentation validée hors ligne. Composition, géométrie, historique, sauvegarde, 5 formats simulés, projection et fermeture.')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1});
