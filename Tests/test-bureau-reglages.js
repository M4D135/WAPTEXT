'use strict';
// Parc fictif, même pont que les parcours d’inventaire et de l’annuaire.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME});
 try{
  const t=await start(b,{count:100,page:'Postes',viewport:{width:1920,height:1080}});
  const p=t.page;
  try{
   const pick=s=>p.locator('#deskPopup').getByRole('button',{name:s,exact:true}).click();
   const menu=async()=>{await p.keyboard.press('Escape');await t.click('[data-family=Affichage]');await pick('Personnaliser le bureau')};
   const appui=async(q,k)=>{await p.locator(q).focus();await p.keyboard.press(k)};
   const panes=()=>p.locator('.dk-cell').evaluateAll(ns=>ns.map(n=>n.dataset.pane));
   const effets=()=>p.evaluate(()=>natif.calls.map(q=>q.action).filter(s=>!['SaveStyle','Taskbar','LastView'].includes(s)));
   await p.waitForFunction(()=>document.querySelector('#machineTable tr.cx-host'));
   await p.evaluate(()=>wxFiche.open(wxSource.current().hosts[6],'Résumé'));
   await p.locator('#fcTabResume').waitFor();
   await p.evaluate(()=>show('Depot'));await p.evaluate(()=>show('Postes'));
   await menu();await pick('Rétablir le bureau Trio');
   assert.deepEqual(await panes(),['Postes','Accueil','Depot']);
   const avant=await effets();
   await appui('#deskStage [data-grip=x]','ArrowRight');
   await appui('#deskStage [data-grip=y]','ArrowUp');
   await appui('#deskRail','ArrowRight');
   await appui('#deskBranch','ArrowDown');
   await appui('#deskStage [data-tab-key=Depot]','Alt+ArrowLeft');
   assert.deepEqual(await panes(),['Postes','Depot','Accueil']);
   await menu();await pick('Agrandir les lignes · 31 px');await pick('Enregistrer 2');
   await p.waitForFunction(()=>natif.calls.some(q=>q.style?.desk));
   const slots=await p.evaluate(()=>natif.calls.find(q=>q.style?.desk).style.desk);
   const v=slots[1];assert.deepEqual([v.width,v.row,v.x,v.y],[226,32,525,475]);
   assert(v.tree>=84&&v.tree<=700);assert.deepEqual(v.panes,await panes());
   assert.equal(slots[0],null);assert.equal(slots[2],null);
   assert.deepEqual(Object.keys(v).sort(),['order','panes','pins','plan','quick','row','tree','width','x','y']);
   await menu();await pick('Rétablir le bureau Trio');assert.deepEqual(await panes(),['Postes','Accueil','Depot']);
   await menu();await pick('Charger 2');assert.deepEqual(await panes(),v.panes);
   await p.waitForFunction(()=>Math.abs(document.querySelector('#main').getBoundingClientRect().left-226)<1);
   const position=await p.locator('#deskStage [data-grip=x]').boundingBox();
   await p.mouse.move(position.x+3,position.y+12);await p.mouse.down();await p.mouse.move(900,600,{steps:5});await p.mouse.up();
   assert(Math.abs((await p.locator('#deskStage [data-grip=x]').boundingBox()).x-897)<2);
   await p.keyboard.press('Alt+R');assert.deepEqual(await panes(),[]);
   await p.keyboard.press('Alt+Z');assert.deepEqual(await panes(),v.panes);
   assert.deepEqual(await effets(),avant);
   await p.evaluate(()=>window.dispatchEvent(new CustomEvent('wxMask')));
   assert.deepEqual(await panes(),[]);
   console.log('Trio, raccourcis, réglages, dépôt, rappel et masquage vérifiés');
  }finally{await t.end()}
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
