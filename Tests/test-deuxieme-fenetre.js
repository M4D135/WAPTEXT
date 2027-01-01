'use strict';
// La fenêtre secondaire est native. Cet essai ne l’ouvre jamais. Il vérifie
// les demandes de la page principale sur le pont de test, sans serveur.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 try{
  const open=(enabled=[],disabled=[])=>start(browser,{count:40,page:'Postes',style:{enabled,disabled,readOnly:true}});
  let t=await open();
  assert(await t.page.isHidden('#wxDetach'));
  assert.equal(await t.page.evaluate(()=>send('Detacher',{kind:'tableau',revision:1})),false);
  assert.equal((await t.calls('Detacher')).length,0);await t.end();

  t=await open(['secondWindow']);
  const {page}=t,table=page.locator('#machineTable tbody input[type=checkbox]').first();
  await table.check();
  const etat=()=>page.evaluate(()=>({rev:wxSource.current().revision,choix:wxPostes.selected().map(h=>h.uuid)}));
  const avant=await etat(),avantApi=(await t.calls('Api')).length;
  await page.getByRole('button',{name:'Détacher tout le parc'}).click();
  await t.answer('Detacher',{message:'Lecture seule.'});
  assert.equal((await t.calls('Detacher')).at(-1).kind,'tableau');
  assert.equal((await t.calls('Api')).length,avantApi);
  assert.deepEqual(await etat(),avant);
  await page.evaluate(()=>wxSource.open(wxSource.current().hosts[0]));
  await page.getByRole('button',{name:'Détacher la fiche'}).click();
  await t.answer('Detacher',{message:'Lecture seule.'});
  const q=(await t.calls('Detacher')).at(-1);
  assert.equal(q.kind,'fiche');assert.equal(q.revision,1);
  assert.equal(q.uuid,await page.evaluate(()=>wxSource.current().hosts[0].uuid));
  for(const key of ['hosts','html','password','user','token','approved','generation'])assert(!Object.hasOwn(q,key));
  assert.deepEqual(await etat(),avant);
  await page.evaluate(()=>show('Operations'));
  await t.answer('Studio',{module:'Operations',html:'<section class="op-journal">Journal des interventions</section>'});
  await page.getByRole('button',{name:'Détacher le journal'}).click();
  await t.answer('Detacher',{message:'Lecture seule.'});
  assert.equal((await t.calls('Detacher')).at(-1).kind,'journal');
  assert.equal((await t.calls('Decision')).length,0);
  assert.equal(await page.evaluate(()=>send('Detacher',{kind:'Restart'})),false);
  await page.evaluate(()=>natif.emit({action:'ErreurSeconde'}));
  assert.match(await t.status(),/La deuxième fenêtre ne peut pas/);
  await t.end();

  t=await open(['secondWindow'],['operationJournal','Accueil']);
  assert.equal(await t.page.evaluate(()=>send('Detacher',{kind:'journal'})),false);
  assert.equal(await t.page.evaluate(()=>send('Detacher',{kind:'fiche',revision:1})),false);
  await t.page.evaluate(()=>wxGarde.mask());
  assert.deepEqual(await t.calls('Mask'),[{action:'Mask'}]);
  assert(await t.page.evaluate(()=>wxGarde.masked()&&document.querySelector('#wxMask').open));
  assert.equal(await t.page.evaluate(()=>send('Detacher',{kind:'tableau',revision:1})),false);
  assert.equal((await t.calls('Detacher')).length,0);await t.end();
  console.log('Deuxième fenêtre · interrupteurs, trois vues en lecture seule, sélection, masquage et refus.')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1});
