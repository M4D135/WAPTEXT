'use strict';
// Vraies fenêtres Chromium, pont du contrôleur simulé. Le test Windows est distinct.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME});
 try{
  for(const enabled of [[],['secondWindow']]){
   const t=await start(b,{count:100,page:'Postes',style:{enabled,readOnly:true}});
   const p=t.page;await p.waitForSelector('#machineTable tr.cx-host');
   await p.locator('#deskTabs [data-tab-key="Postes"]').click({button:'right'});
   const detach=p.getByRole('button',{name:'Détacher cet onglet',exact:true});
   if(!enabled.length){assert.equal(await detach.count(),0);await t.end();continue}
   assert.equal(await detach.count(),1);
   await p.keyboard.press('Escape');
   const choix=()=>p.evaluate(()=>wxPostes.screen.checked().map(r=>r.uuid));
   await p.locator('#machineTable tbody input[type=checkbox]').first().check();
   const avant=await choix(),api=(await t.calls('Api')).length;
   assert.equal(avant.length,1);
   await p.evaluate(()=>{window.origineTest=$('Postes')});
   const ouvrir=async()=>{
    const [w]=await Promise.all([p.waitForEvent('popup'),p.keyboard.press('Alt+Shift+d')]);
    w.setDefaultTimeout(5000);
    await w.locator('.dk-floating').waitFor();
    assert.equal(w.url(),'about:blank');
    await w.waitForFunction(()=>document.activeElement===document.querySelector('.dk-floating button'));
    w.on('pageerror',err=>t.faults.push(err.message));
    return w
   };
   await p.locator('#deskTabs [data-tab-key="Postes"]').focus();
   let w=await ouvrir();
   assert.equal(await p.locator('#Postes').count(),0);
   assert.equal(await w.locator('#Postes').count(),1);
   assert(await p.evaluate(()=>window.origineTest===$('Postes')));
   assert.deepEqual(await choix(),avant);
   await w.locator('#machineTable tbody input[type=checkbox]').nth(2).check();
   assert.equal((await choix()).length,2);
   await w.locator('#machineQuery').fill('PC-LAB-0007');
   await p.waitForFunction(()=>wxPostes.screen.view().length===1);
   await w.getByRole('button',{name:'Rattacher',exact:true}).click();
   await p.waitForSelector('#Postes');
   assert.equal(await p.inputValue('#machineQuery'),'PC-LAB-0007');
   const titreActif=()=>p.waitForFunction(()=>document.activeElement===document.querySelector('#deskTabs [data-tab-key="Postes"]'));
   await titreActif();
   assert.equal((await choix()).length,2);
   assert(await p.evaluate(()=>window.origineTest===document.getElementById('Postes')));
   await p.locator('#deskTabs [data-tab-key="Postes"]').focus();
   w=await ouvrir();await w.close();
   await p.waitForSelector('#Postes');
   await titreActif();
   assert.equal((await choix()).length,2);
   assert.equal((await t.calls('Api')).length,api);
   // Un retour d’arrière-plan ne doit pas voler le focus d’un autre contrôle.
   w=await ouvrir();
   await p.locator('#deskArrange').focus();
   await w.close();
   await p.waitForSelector('#Postes');
   assert(await p.locator('#deskArrange').evaluate(n=>document.activeElement===n));
   await p.locator('#deskTabs [data-tab-key="Postes"]').focus();
   w=await ouvrir();
   await p.evaluate(()=>wxGarde.mask());
   await p.waitForFunction(()=>wxDocuments.size===0&&document.querySelector('#wxMask').open);
   assert(!await p.evaluate(()=>document.activeElement.closest('#deskTabs')));
   assert.deepEqual(await t.calls('Mask'),[{action:'Mask'}]);
   assert.equal((await t.calls('Decision')).length,0);
   assert.deepEqual(t.faults,[]);await t.end()
  }
  console.log('Onglets · fenêtre, sélection, filtre, retour, fermeture, masquage et refus OK')
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
