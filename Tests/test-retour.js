'use strict';
// Sélection d’avant une actualisation. Le bandeau dit ce que le nouveau relevé retrouve,
// et seul un clic recoche les postes dont l’identité ne fait aucun doute.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const pret=t=>t.page.waitForFunction(()=>!locked()&&!wxBusy());
const cases=t=>t.page.evaluate(()=>[...document.querySelectorAll('#machineTable tbody tr.cx-host')].filter(r=>r.querySelector('input').checked).map(r=>r.querySelector('button').textContent));
const cocher=async(t,...rangs)=>{for(const n of rangs)await t.page.getByRole('checkbox',{name:'Sélectionner PC-LAB-'+String(n).padStart(4,'0')}).click()};
const nom=n=>'PC-LAB-'+String(n).padStart(4,'0');
const texte=t=>t.text('#wxRetour .fill');
const boutons=t=>t.page.locator('#wxRetour .actions button:visible').allTextContents();
const presser=(t,nom)=>t.page.locator('#wxRetour').getByRole('button',{name:nom,exact:true}).click();
const present=t=>t.page.locator('#wxRetour').isVisible();
// Le parc suivant : chaque règle reçoit les fiches et les corrige.
const parc=(t,regle)=>t.page.evaluate(regle=>{
 const neuf=natif.neuf||=natif.park,change=new Function('hosts','const by=n=>hosts.find(h=>h.name===\'PC-LAB-\'+String(n).padStart(4,\'0\'));'+regle+';return hosts');
 natif.park=()=>{const p=neuf();return {...p,hosts:change(p.hosts)}}
},regle);
async function relire(t){
 await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:40,stamp:'x'});await t.apply();await pret(t)
}
// Avant : le poste 5 n’a pas d’identifiant. Après : 20 prend celui de 3, 6 change de nom,
// l’agent de 7 est réinstallé et 4 a disparu.
const AVANT='by(5).uuid=\'\'';
const APRES='by(5).uuid=\'\';by(20).uuid=by(3).uuid;by(7).uuid=\'70000000-0000-4000-8000-000000000007\';by(6).fqdn=\'\';by(6).name=\'PC-NEUF\';hosts=hosts.filter(h=>h!==by(4))';
async function ouvrir(browser,options={}){
 const t=await start(browser,options);await parc(t,AVANT);await go(t.page,'Postes');await relire(t);return t
}

const suites={
 // Ni l’actualisation ni l’affichage du bandeau ne cochent un poste.
 async bandeau(browser){
  const t=await ouvrir(browser),{page}=t;
  assert.equal(await present(t),false);
  await cocher(t,1,2,3,4,5,6,7);await parc(t,APRES);await relire(t);
  assert.equal(await texte(t),'7 postes cochés avant l’actualisation : 2 retrouvés, 1 en double, 2 à vérifier, 1 sans identifiant sûr, 1 absent.');
  assert.deepEqual(await cases(t),[]);assert.equal(await page.evaluate(()=>wxPostes.checked()),0);
  assert.deepEqual(await boutons(t),['Recocher les 2','Voir les 5 autres','Ignorer']);
  await presser(t,'Voir les 5 autres');
  assert.deepEqual(await page.locator('#wxRetourList li').evaluateAll(l=>l.map(r=>[...r.children].map(c=>c.textContent).join(' | '))),[
   'PC-LAB-0003 | Nord | Son identifiant WAPT désigne plusieurs fiches : PC-LAB-0003, PC-LAB-0020.',
   'PC-LAB-0004 | Centre | Absent du nouveau relevé.',
   'PC-LAB-0005 | Est | Sa fiche n’a pas de nom ou d’identifiant WAPT valide.',
   'PC-LAB-0006 | Nord | Même identifiant WAPT, autre nom : PC-NEUF.',
   'PC-LAB-0007 | Centre | Même nom, autre identifiant WAPT.']);
  await t.shot('retour-liste');
  await presser(t,'Copier la liste');
  const [copie]=await t.calls('Copy');assert.equal(copie.text.split('\r\n').length,5);assert.match(copie.text,/^PC-LAB-0003\tNord\tSon identifiant/m);
  await presser(t,'Recocher les 2');
  assert.deepEqual(await cases(t),[nom(1),nom(2)]);assert.equal(await t.status(),'2 postes recochés.');
  assert.equal(await texte(t),'2 postes recochés. Restent 1 en double, 2 à vérifier, 1 sans identifiant sûr, 1 absent.');
  assert.deepEqual(await boutons(t),['Masquer les 5 autres','Fermer']);
  // Ce geste s’annule comme toute case cochée.
  await t.click('#machineBatches');await t.click('#machineUndo');assert.deepEqual(await cases(t),[]);
  await presser(t,'Fermer');assert.equal(await present(t),false);
  assert.equal(await page.evaluate(()=>document.activeElement.id),'title');
  await t.end()
 },

 // Ignorer repart d’une sélection vide. Sans réponse, la question suit le relevé suivant.
 async reponse(browser){
  const t=await ouvrir(browser),{page}=t;
  await cocher(t,1,2);await relire(t);await presser(t,'Ignorer');
  assert.equal(await present(t),false);assert.equal(await page.evaluate(()=>wxPostes.checked()),0);
  await relire(t);assert.equal(await present(t),false);
  await cocher(t,1,4);await parc(t,APRES);await relire(t);
  assert.equal(await texte(t),'2 postes cochés avant l’actualisation : 1 retrouvé, 1 absent.');
  assert.deepEqual(await boutons(t),['Recocher ce poste','Voir l’autre','Ignorer']);
  await parc(t,AVANT);await relire(t);
  assert.equal(await texte(t),'2 postes cochés avant l’actualisation : 2 retrouvés.');
  assert.deepEqual(await boutons(t),['Recocher les 2','Ignorer']);
  // Une autre case cochée depuis reste cochée. Tout retrouvé : le bandeau n’a plus rien à dire.
  await cocher(t,7);await presser(t,'Recocher les 2');
  assert.deepEqual(await cases(t),[nom(1),nom(4),nom(7)]);assert.equal(await present(t),false);
  // Une nouvelle sélection remplace la question précédente.
  await relire(t);assert.match(await texte(t),/^3 postes cochés/);
  await cocher(t,9);await relire(t);assert.equal(await texte(t),'1 poste coché avant l’actualisation : 1 retrouvé.');
  await parc(t,'hosts=hosts.slice(20)');await relire(t);
  assert.equal(await texte(t),'1 poste coché avant l’actualisation : aucun retrouvé, 1 absent.');
  assert.deepEqual(await boutons(t),['Voir le poste','Ignorer']);
  await t.end()
 },

 // Un relevé prêt attend toujours le technicien quand des postes sont cochés.
 async afficher(browser){
  const t=await ouvrir(browser),{page}=t;
  await cocher(t,1,2);
  await page.evaluate(()=>{wxSource.hosts(()=>{},true,true)});await t.answer('hosts',{ready:true,count:40,stamp:'x'});
  await page.waitForFunction(()=>wxSource.staged()?.reason);
  assert.equal((await t.calls('apply')).length,1);assert.deepEqual(await cases(t),[nom(1),nom(2)]);assert.equal(await present(t),false);
  await page.evaluate(()=>{wxSource.reveal()});await t.apply();await pret(t);
  assert.equal(await texte(t),'2 postes cochés avant l’actualisation : 2 retrouvés.');assert.deepEqual(await cases(t),[]);
  await t.end()
 },

 // Le groupe reste fermé jusqu’au clic. Ses postes perdus se lisent, les cases remises restent.
 async groupe(browser){
  const t=await ouvrir(browser),{page}=t;
  const ouvert=()=>t.text('#machineCount');
  await page.evaluate(()=>{const {hosts}=wxSource.current();wxPostes.focus(hosts.slice(0,6),'Erreurs · Centre')});
  await cocher(t,1,2);await parc(t,APRES);await relire(t);
  assert.match(await page.locator('#Postes').innerText(),/Groupe fermé après l’actualisation/);
  assert.equal(await ouvert(),'0 postes');assert.deepEqual(await cases(t),[]);
  assert.equal(await texte(t),'2 postes cochés avant l’actualisation : 2 retrouvés. Groupe « Erreurs · Centre » : 3 postes sur 6 non retrouvés (1 en double, 1 sans identifiant sûr, 1 absent).');
  await t.shot('retour-groupe');
  await presser(t,'Recocher les 2');assert.equal(await ouvert(),'0 postes');
  assert.equal(await texte(t),'2 postes recochés. Groupe « Erreurs · Centre » : 3 postes sur 6 non retrouvés (1 en double, 1 sans identifiant sûr, 1 absent).');
  await page.getByRole('button',{name:'Rouvrir le groupe'}).click();
  assert.deepEqual(await cases(t),[nom(1),nom(2)]);assert.equal(await ouvert(),'3 postes');
  assert.equal(await t.status(),'Groupe rouvert avec les mêmes postes et leurs valeurs actuelles. 3 sur 6 retrouvés.');
  // Sans case cochée, seuls les postes perdus du groupe se signalent.
  await t.click('#machineClear');await parc(t,APRES+';hosts=hosts.filter(h=>h!==by(1))');await relire(t);
  assert.equal(await texte(t),'Groupe « Erreurs · Centre » : 1 poste sur 3 non retrouvé (1 absent).');
  assert.deepEqual(await boutons(t),['Voir le poste','Fermer']);
  await t.click('#machineAllHosts');await presser(t,'Fermer');
  await relire(t);assert.equal(await present(t),false);
  // Recocher puis revenir au parc complet garde aussi les cases.
  await page.evaluate(()=>{const {hosts}=wxSource.current();wxPostes.focus(hosts.slice(0,2),'Essai')});
  await page.locator('#machineTable tbody input').first().click();await relire(t);
  await presser(t,'Recocher ce poste');await t.click('#machineAllHosts');
  assert.equal((await cases(t)).length,1);
  await t.end()
 },

 // Une reconnexion au même compte pose la question. Un autre compte ne voit rien.
 async compte(browser){
  const t=await ouvrir(browser),{page}=t;
  const coupee=()=>page.evaluate(()=>dispatchEvent(new CustomEvent('wxStale',{detail:{stamp:natif.stamp(),reason:'Session WAPT expirée.',open:false,cause:'session'}})));
  const entrer=async()=>{await t.click('#apiOpen');await t.click('#apiSaved');await page.waitForFunction(()=>wxSource.current()&&!wxCoupure.stale()&&!locked())};
  await cocher(t,1,2);await t.click('#machineRefresh');
  await t.answer('hosts',undefined,{ok:false,closed:true,data:undefined,error:'Session WAPT expirée.',stale:{stamp:'12/10/2026 08:00:00',reason:'Session WAPT expirée.',open:false,cause:'session'}});await pret(t);
  assert.deepEqual(await cases(t),[nom(1),nom(2)]);assert.equal(await present(t),false);
  await entrer();assert.equal(await texte(t),'2 postes cochés avant l’actualisation : 2 retrouvés.');
  await presser(t,'Recocher les 2');await coupee();
  await page.evaluate(()=>{const park=natif.park;natif.park=()=>({...park(),user:'renfort'})});
  await entrer();assert.equal(await present(t),false);assert.deepEqual(await cases(t),[]);
  // Une déconnexion oublie tout.
  await cocher(t,1);await page.evaluate(()=>send('ApiLogout',{forget:false}));await page.waitForFunction(()=>!wxSource.current()&&!locked());
  await entrer();assert.equal(await present(t),false);
  await t.end();
  const c=await ouvrir(browser,{style:{disabled:['recheck']}});
  await cocher(c,1,2);await relire(c);
  assert.equal(await present(c),false);assert.deepEqual(await cases(c),[]);
  await c.end()
 },

 // Lots montre la même sélection, donc la même question. Rien ne déborde sur un petit écran.
 async petit(browser){
  for(const theme of ['light','dark']){
   const t=await ouvrir(browser,{theme,viewport:{width:900,height:600}}),{page}=t;
   const tient=()=>page.locator('#wxRetour').evaluate(n=>{const r=n.getBoundingClientRect();return r.width>0&&r.left>=0&&r.right<=innerWidth&&n.scrollWidth<=n.clientWidth+1});
   await cocher(t,1,2,3,4);await parc(t,APRES);await relire(t);
   assert.equal(await tient(),true);await t.shot('retour-petit-'+theme);
   await go(page,'Lots');assert.equal(await tient(),true);await presser(t,'Voir les 2 autres');await t.shot('retour-petit-lots-'+theme);
   await presser(t,'Recocher les 2');assert.equal(await t.text('#openLotsCount'),'2');
   await go(page,'Postes');assert.equal(await tient(),true);assert.deepEqual(await cases(t),[nom(1),nom(2)]);
   await t.end()
  }
 }
};
(async()=>{
 const wanted=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  for(const [name,run] of Object.entries(suites)){
   if(wanted.length&&!wanted.includes(name))continue;
   try{await run(browser)}catch(e){e.message=name+' · '+e.message;throw e}
   console.log('ok '+name)
  }
 }finally{await browser.close()}
 console.log('Sélection retrouvée après une actualisation : sur demande, sans doublon ni absent.')
})().catch(e=>{console.error(e);process.exitCode=1});
