'use strict';
// Menu WAPT : comparaison, sauvegardes vérifiées et accord. Réponses fictives, aucun fichier.
const {chromium}=require('playwright'),assert=require('node:assert/strict');
const {start}=require('./natif-lectures');
const cmd=(name,program='WAPTEXT.exe',args='')=>({name,program,arguments:args});
const seen={ini:'C:\\Essai\\waptconsole.ini',target:'C:\\Essai\\waptconsole.ini.menu-<date>.json',revision:'a'.repeat(64),current:3,proposed:3,unread:0,
 added:[cmd('Nouvelle')],removed:[cmd('Ancienne <b>','autre.exe')],changed:[{before:cmd('Outil','vieux.exe'),after:cmd('Outil','WAPTEXT.exe','--outil Parc')}],same:[cmd('Parc')],
 copies:{total:22,rows:[{name:'waptconsole.ini.menu-20261231-142530-1.json',date:'20261231-142530',size:2048,commands:3,usable:true},
  {name:'waptconsole.ini.menu-abc.json',date:'',size:7,reason:'Sauvegarde illisible.'}]}};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  for(const theme of ['light','dark']){
   const t=await start(browser,{theme,style:{theme},viewport:{width:1366,height:768}}),{page}=t;
   await page.evaluate(()=>show('Menu'));
   // Sans comparaison, « Remplacer » la lit d’abord et n’envoie rien.
   await t.click('#applyMenu');await t.answer('PreviewMenu',seen);
   assert.equal(await page.locator('dialog[open]').count(),0);assert.match(await t.status(),/cliquez de nouveau/);
   const box=page.locator('#menuCompared');
   assert.match(await box.innerText(),/Menu actuel · 3 commandes[\s\S]*Menu proposé · 3 commandes[\s\S]*1 ajoutée · 1 retirée · 1 modifiée · 1 identique/);
   assert.match(await box.innerText(),/waptconsole\.ini\.menu-<date>\.json/);
   const rows=await box.locator('tbody tr').allInnerTexts();assert.equal(rows.length,4);
   assert.match(rows.find(r=>/^Retirée/.test(r)),/Ancienne <b>[\s\S]*autre\.exe[\s\S]*–/);assert.match(rows.find(r=>/^Ajoutée/.test(r)),/Nouvelle[\s\S]*–[\s\S]*WAPTEXT/);
   await t.shot('menu-comparaison-'+theme);
   await t.click('#checkMenu');await t.answer('PreviewMenu',seen);
   const copies=await page.locator('#menuCopies tbody tr').allInnerTexts();
   assert.match(copies[0],/31\/12\/2026 14:25:30[\s\S]*2 Kio[\s\S]*3[\s\S]*restaurable/);assert.match(copies[1],/–[\s\S]*non analysé[\s\S]*illisible/);
   assert.match(await page.locator('#menuCopies').innerText(),/2 plus récentes sur 22/);
   await page.locator('#menuCopies').scrollIntoViewIfNeeded();await t.shot('menu-sauvegardes-'+theme);
   // Annuler n’écrit rien. Accepter envoie l’empreinte montrée, une seule fois.
   await t.click('#applyMenu');const ask=page.locator('#confirmDialog[open]');
   assert.match(await ask.innerText(),/Une commande sera retirée : Ancienne <b>/);assert.match(await ask.innerText(),/sauvegarde/);
   await t.click('#cancelConfirm');assert.equal((await t.calls('ApplyMenu')).length,0);
   await t.click('#applyMenu');await page.check('#confirmReviewed');await t.click('#approve');await t.waiting('ApplyMenu');
   const [sent]=await t.calls('ApplyMenu');assert.equal(sent.revision,seen.revision);
   await t.answer('ApplyMenu',null,{ok:false,error:'Le menu a changé depuis la comparaison.'});
   assert.equal((await box.innerText()).trim(),'');assert.equal((await t.calls('ApplyMenu')).length,1);
   // Un menu illisible est dit non analysé, jamais vide.
   await t.click('#compareMenu');await t.answer('PreviewMenu',{ini:seen.ini,target:seen.target,revision:seen.revision,unreadable:'Menu codé inconnu.',proposed:18,copies:{total:0,rows:[]}});
   assert.match(await box.innerText(),/Menu actuel · non analysé/);assert.doesNotMatch(await box.innerText(),/0 commande|identique/);
   assert.match(await page.locator('#menuCopies').innerText(),/Aucune sauvegarde du menu/);
   await t.click('#compareMenu');await t.answer('PreviewMenu',{...seen,unread:2});assert.match(await box.innerText(),/Non analysé : 2 commandes/);
   // Changer de page oublie la comparaison.
   await page.evaluate(()=>{show('Parc');show('Menu')});assert.equal((await box.innerText()).trim(),'');
   await t.click('#compareMenu');await t.answer('PreviewMenu',null,{ok:false,error:'Menu introuvable.'});assert.match(await box.innerText(),/Menu introuvable/);
   await page.setViewportSize({width:900,height:600});assert(await page.evaluate(()=>document.querySelector('main').scrollWidth<=document.querySelector('main').clientWidth+1));
   await t.end()
  }
  const t=await start(browser,{style:{readOnly:true}}),{page}=t;await page.evaluate(()=>show('Menu'));
  await t.click('#compareMenu');await t.answer('PreviewMenu',seen);assert.equal(await page.locator('#menuCompared tbody tr').count(),4);
  assert.equal(await page.getAttribute('#applyMenu','aria-disabled'),'true');await page.locator('#applyMenu').click({force:true});
  assert.equal(await page.locator('dialog[open]').count(),0);assert.equal((await t.calls('ApplyMenu')).length,0);await t.end();
  console.log('Menu WAPT : comparaison, non analysé, sauvegardes, annulation, empreinte et lecture seule OK')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
