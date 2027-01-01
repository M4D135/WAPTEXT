'use strict';
// Le natif reste responsable du fichier, des écrans et de la liste de fenêtres autorisées.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME});
 try{
  const bureau={order:['Requetes','Depot','Postes','Accueil','Compte'],pins:['Requetes','Postes'],panes:[],plan:'full',x:445,y:595,width:267,tree:0,row:34,quick:false};
  for(const enabled of [['secondWindow'],[]]){
   const t=await start(b,{count:10,page:'Postes',style:{enabled,readOnly:true},init:{windowLayout:true},
    disposition:{active:true,bureau,onglets:['Depot','Compte','Requetes','faux']}});
   const p=t.page;
   await p.waitForFunction(()=>natif.dispositions?.includes('fin'));
   const noms=await p.evaluate(()=>[...wxDocuments.keys()]);
   assert.deepEqual(noms,enabled.length?['Depot','Compte','Requetes']:[]);
   assert.equal(await t.on(),'Postes');
   assert.equal(await p.locator('#deskTabs [data-tab-id]').first().getAttribute('data-tab-id'),'Requetes');
   if(enabled.length){
    assert(await p.evaluate(()=>$('Compte').hidden&&$('Compte').inert));
    assert.deepEqual(await p.evaluate(()=>natif.activations||[]),[]);
    assert.equal((await t.calls('Studio')).length,0);
   }
   await p.locator('#machineQuery').fill('Jamais mémorisé');
   await p.locator('#deskArrange').focus();await p.keyboard.press('Alt+p');
   await p.locator('#deskPopup button').filter({hasText:'Enregistrer les fenêtres maintenant'}).click();
   const envoi=await p.evaluate(()=>natif.dispositions.find(s=>s.startsWith('manuel:')));
   assert.deepEqual(JSON.parse(envoi.slice(7)),bureau);
   assert(!(await p.evaluate(()=>JSON.stringify(natif.dispositions))).includes('mémorisé'));
   await p.locator('#deskArrange').focus();await p.keyboard.press('Alt+p');
   await p.locator('#deskPopup button').filter({hasText:'Oublier et désactiver la reprise'}).click();
   await p.waitForFunction(()=>natif.dispositions.at(-1)==='oublier');
   await p.keyboard.press('Alt+r');
   await p.waitForFunction(()=>!wxDocuments.size);
   assert.equal((await t.calls('Decision')).length,0);
   await t.end()
  }
  console.log('Reprise des onglets, réglages, effacement et refus OK')
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
