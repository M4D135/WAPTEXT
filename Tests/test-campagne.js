'use strict';
// Parc, catalogue et pont simulés. Aucune requête au serveur ni à un agent.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
function mock(){
 const listeners=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(key,fn){if(key==='message')listeners.push(fn)},
  postMessage({action}){
   // Le Suivi, ouvert après chaque envoi, lit le journal de la session.
   if(!['Init','Studio'].includes(action))throw new Error('Action inattendue '+action);
   const data=action==='Init'?{page:'Postes',accounts:[],active:'',target:''}:{module:'Operations',revision:87,html:'<p>Journal fictif</p>'};
   setTimeout(()=>listeners.forEach(f=>f({data:{action,ok:true,data}})),10)
  }
 }
}
function fixture(){
 const revision=87,hosts=Array.from({length:5},(_,i)=>({name:'PC-'+i,uuid:'id-'+i,
  fqdn:'pc-'+i+'.example.invalid',businessSite:i<3?'AA':'AB',reachable:i!==4,status:'OK'}));
 const packages=['outil-a','outil-b'].map(name=>({name,version:'1-1',architecture:'all'}));
 const snapshot={revision,hosts};
 window.wxSource={...window.wxSource,current:()=>snapshot,catalog:fn=>fn({packages})};
 window.dispatchEvent(new CustomEvent('wxData',{detail:snapshot}));
 window.wxPostes.useBatch([0,1,2,3,4],revision);window.show('Lots');
 const stage=(states,canPrepare=false)=>({id:'sim',verified:0,wave:0,package:0,states,canRead:true,canPrepare});
 window.calls=[];let sent=false;
 wxAdmin.call=(op,params,done)=>{
  calls.push([op,params]);
  switch(op){
  case 'Capabilities':return done({available:true,actions:['install']});
  case 'CampaignPreview':return done({revision,requests:8,excluded:[],offline:[4],
   waves:[{title:'Pilote',indices:[0,1,2]},{title:'Vague 1',indices:[3]}],
   packages:params.packages.map(name=>({name,variants:[{version:'1-1',depends:'<img src=x>'}]})),
   step:stage(['planned','planned','planned'])});
  case 'CampaignClose':return done({});
  case 'CampaignRead':return done(sent?stage(['verified','unknown','skipped']):stage(['verified','ready','ready'],true));
  case 'CampaignPrepare':return done({op:'install',package:'outil-b',count:2,targets:hosts.slice(1,3),question:'Confirmer les deux postes ?',token:'sim'});
  case 'Deploy':{
   const targets=hosts.filter(h=>params.uuids.includes(h.uuid)),count=targets.length;
   return done({op:params.operation,package:params.package,count,targets,question:'Envoyer à '+count+' postes ?',token:'direct'})
  }
  case 'DeployConfirm':
   // Lot direct arrêté au troisième poste.
   if(params.token==='direct')return done({op:'install',package:'autre',sent:2,failed:1,unknown:0,skipped:2,
    message:'Arrêt à la première anomalie.',
    rows:hosts.map((h,i)=>({...h,status:i<2?'sent':i===2?'failed':'skipped'}))});
   sent=true;return done({op:'install',package:'outil-b',sent:0,failed:0,unknown:1,skipped:1,
    rows:[{...hosts[1],status:'unknown'},{...hosts[2],status:'skipped'}],step:stage(['verified','unknown','skipped'])});
  default:throw new Error('Demande imprévue '+op)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8')
  .replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1280,height:850}}),errors=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
  await page.setContent(html);
  await page.waitForFunction(()=>window.wxPostes&&!window.wxBusy?.()&&document.querySelector('#machines[data-ready]'));
  await page.evaluate(fixture);
  const el=id=>page.locator('#'+id),click=id=>el(id).click(),calls=()=>page.evaluate(()=>calls);
  // Motif donné par la page qui refuse une actualisation automatique.
  const refusal=()=>page.evaluate(()=>{
   const demand=new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{}});
   return window.dispatchEvent(demand)?'':demand.detail.reason
  });
  assert.ok(await el('lotsCart').locator('#cart').isVisible());
  await click('cart-more');await click('deploy-check');
  await el('deploiement').getByRole('button',{name:'Charger le catalogue'}).click();
  for(const name of ['outil-a','outil-b','outil-b']){
   await el('deploy-package').fill(name);await click('cart-add')
  }
  assert.equal(await el('cart-list').locator('strong').count(),2);
  await el('cart-list').getByRole('button',{name:'Monter outil-b'}).click();
  await click('cart-return');await el('wavePilot').fill('3');await click('cart-simulate');
  assert.ok(await el('wavePilot').isDisabled());
  assert.equal(await el('wavePilot').evaluate(b=>window.wxMessages.reason(b)),'Fermez d’abord la simulation en cours.');
  assert.equal(await el('cart').count(),1);
  const before=await calls();
  await page.evaluate(()=>window.show('Postes'));
  assert.equal(await el('lotsCart').locator('#cart').count(),0);
  assert.equal(await el('deploiement').locator('#cart').count(),1);
  await page.evaluate(()=>window.show('Lots'));
  assert.ok(await el('lotsCart').locator('#cart').isVisible());
  assert.deepEqual(await el('cart-list').locator('strong').allTextContents(),['1 · outil-b','2 · outil-a']);
  assert.ok(await el('wavePilot').isDisabled());
  assert.deepEqual(await calls(),before);
  const [op,preview]=(await calls()).at(-1);
  assert.equal(op,'CampaignPreview');
  assert.deepEqual(preview,{indices:[0,1,2,3,4],revision:87,packages:['outil-b','outil-a'],pilot:3,size:50,mode:'sites',online:true});
  assert.equal(await el('cart').locator('img').count(),0);
  assert.ok(await el('cart-prepare').isHidden());
  for(const width of [1280,745,520]){
   await page.setViewportSize({width,height:820});
   assert(await el('cart').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement du panier à '+width)
  }
  await click('cart-read');assert.ok(await el('cart-prepare').isEnabled());
  await page.evaluate(()=>wxPostes.useBatch([1],87));assert.ok(await el('cart-prepare').isDisabled());
  const reverse=async(column='Poste')=>{
   await page.evaluate(()=>window.show('Postes'));
   await page.getByRole('button',{name:'Trier par '+column,exact:true}).click();
   await page.evaluate(()=>window.show('Lots'))
  };
  await reverse();await click('cart-restore');
  assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo().indices),[1]);
  assert.ok(await el('cart-prepare').isDisabled());
  await reverse();await click('cart-restore');await click('cart-prepare');
  assert.equal((await calls()).at(-1)[0],'CampaignPrepare');
  assert.ok(await el('deploiement').locator('#cart').isVisible());
  assert.ok(await el('deploy-send').isDisabled());await page.keyboard.press('Escape');
  await click('cart-prepare');await el('deploy-number').fill('2');await click('deploy-send');
  assert.deepEqual((await calls()).at(-1),['DeployConfirm',{token:'sim',answer:'Confirmer les deux postes ?'}]);
  // L’étape envoyée ouvre le Suivi. Un bouton ramène à la campagne, restée ouverte.
  await page.waitForFunction(()=>document.body.dataset.page==='Operations'&&!locked());
  await click('deploy-back');assert.ok(await el('deploiement').locator('#cart').isVisible());assert.ok(await el('cart-read').isEnabled());
  // La campagne est engagée. Les mêmes fiches restent visibles dans un nouvel ordre.
  await reverse('Site métier');
  await page.evaluate(()=>{
   const detail=wxSource.current();detail.hosts[0].businessSite='ZZ';
   window.dispatchEvent(new CustomEvent('wxSiteCodesChanged',{detail:new Set([0])}));
   window.dispatchEvent(new CustomEvent('wxSitesChanged',{detail}))
  });
  assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo().indices),[1,2,3,4,0]);
  assert.match(await el('cart-result').innerText(),/changé de site/);
  assert.ok(await el('cart-read').isEnabled());
  await reverse('Site métier');assert.ok(await el('cart-read').isDisabled());
  await reverse('Site métier');assert.ok(await el('cart-read').isEnabled());
  await page.evaluate(()=>wxPostes.useBatch([2],87));assert.ok(await el('cart-read').isDisabled());
  await click('cart-restore');assert.ok(await el('cart-read').isEnabled());
  const filterSite=async code=>{
   await page.evaluate(()=>window.show('Postes'));await el('machineSite').selectOption(code);
   await page.evaluate(()=>window.show('Lots'))
  };
  await filterSite('ZZ');assert.ok(await el('cart-read').isDisabled());
  await click('cart-restore');assert.ok(await el('cart-read').isDisabled());
  await filterSite('');assert.ok(await el('cart-read').isEnabled());
  await click('cart-read');assert.ok(await el('cart-prepare').isHidden());
  assert.deepEqual((await calls()).at(-1)[1].indices,preview.indices);
  assert.match(await el('cart-step').innerText(),/Issue inconnue/);
  assert.deepEqual((await calls()).map(([op])=>op),['Capabilities','CampaignPreview','CampaignRead','CampaignPrepare','CampaignPrepare','DeployConfirm','CampaignRead']);
  await page.evaluate(()=>window.show('deploiement'));
  assert.ok(await el('deploy-prepare').isDisabled());
  await el('deploy-package').fill('autre');assert.ok(await el('deploy-prepare').isEnabled());
  await el('deploy-package').fill('OUTIL-B');assert.ok(await el('deploy-prepare').isDisabled());
  assert.match(await refusal(),/campagne/);
  await click('cart-close');assert.ok(await el('wavePilot').isEnabled());
  assert.deepEqual((await calls()).at(-1),['CampaignClose',{id:'sim'}]);
  assert.match(await refusal(),/postes sont cochés/);
  // Après un lot direct arrêté, la reprise n’oublie pas les postes déjà servis.
  await page.evaluate(()=>{wxPostes.useBatch([0,1,2,3,4],87);window.show('deploiement')});
  await el('deploy-package').fill('autre');await click('deploy-prepare');
  assert.doesNotMatch(await el('deploy-confirm').innerText(),/déjà accepté/);
  await el('deploy-number').fill('5');await click('deploy-send');
  await page.waitForFunction(()=>document.body.dataset.page==='Operations'&&!locked());
  assert.match(await el('Operations').innerText(),/Arrêt à la première anomalie/);assert.ok(await el('deploy-back').isHidden(),'aucune campagne ouverte');
  await page.evaluate(()=>window.show('deploiement'));await click('deploy-prepare');
  assert.match(await el('deploy-confirm').innerText(),/2 postes ont déjà accepté cette demande/);
  await click('deploy-rest');assert.ok(await el('deploy-confirm').isHidden());
  await click('deploy-prepare');
  assert.deepEqual((await calls()).at(-1)[1].uuids.sort(),['id-2','id-3','id-4']);
  assert.doesNotMatch(await el('deploy-confirm').innerText(),/déjà accepté/);
  await page.keyboard.press('Escape');
  // Un autre paquet est une autre demande, même pour un poste déjà servi.
  await page.evaluate(()=>wxPostes.useBatch([0],87));
  await el('deploy-package').fill('troisieme');await click('deploy-prepare');
  assert.doesNotMatch(await el('deploy-confirm').innerText(),/déjà accepté/);await page.keyboard.press('Escape');
  await el('deploy-package').fill('autre');await click('deploy-prepare');
  assert.match(await el('deploy-confirm').innerText(),/Un poste a déjà accepté/);
  assert.equal(await el('deploy-rest').count(),0);await page.keyboard.press('Escape');
  // Un modèle relit le catalogue : un paquet retiré du dépôt se voit, et rien n’est demandé au serveur.
  await page.evaluate(()=>{
   window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{campaignModels:[{name:'Ancien',packages:['outil-a','outil-z'],pilot:2,size:9,mode:'order',online:false}]}}));
   window.show('Lots')
  });
  const avant=(await calls()).length;await click('cgUse');
  assert.match(await el('cgSaid').innerText(),/Absents du catalogue : outil-z\./);
  assert.match(await el('cart-list').innerText(),/outil-z\s+Absent du catalogue/);assert.equal(await el('waveSize').inputValue(),'9');
  assert.equal((await calls()).length,avant);
  // Catalogue illisible : la présence reste à vérifier, ce n’est pas un dépôt vide.
  await page.evaluate(()=>{wxSource.catalog=()=>window.dispatchEvent(new CustomEvent('wxQuery',{detail:{op:'catalog',status:'error',error:'Panne fictive'}}))});
  await click('cgUse');assert.match(await el('cgSaid').innerText(),/n’a pas pu être relu/);
  assert.doesNotMatch(await el('cart-list').innerText(),/Absent du catalogue/);
  // Enregistrement refusé : l’ancienne liste revient, l’écran ne garde pas l’annonce précédente.
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{campaignModels:[]}})));
  assert.equal(await el('cgSaid').textContent(),'');
  await page.evaluate(()=>window.show('deploiement'));
  await page.evaluate(()=>window.dispatchEvent(new Event('wxLogout')));
  assert.ok(await el('cart').isHidden());assert.equal(await el('cart-result').textContent(),'');
  assert.deepEqual(errors,[]);
  console.log('Campagne simulée, panier ordonné, périmètre, confirmation unique, état inconnu sans reprise, trois largeurs.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
