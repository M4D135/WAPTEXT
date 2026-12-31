'use strict';
// Registre des gestes, menu contextuel et ouverture de Postes sur une recherche.
// Page assemblée, natif simulé, parc fictif. Aucune demande ne doit partir d’un menu.
const path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');

// Le registre seul, sans page.
{
 const script=path.join(__dirname,'../Rust/interface/gestes.js');
 const off=new Set();global.window={wxFeatures:{can:key=>!off.has(key)}};
 delete require.cache[script];require(script);
 const G=window.wxGestes,run=()=>{};
 G.add('host','a',{title:'Un',group:'Premier',feature:['x','y'],run});
 G.add('host','b',{title:'Deux',group:'Second',run,shown:h=>h.on});
 G.add('host','c',{title:'Trois',group:'Premier',danger:true,run});
 // Ajouté après coup, il rejoint son groupe et passe avant un geste qui modifie.
 G.add('host','d',{title:'Quatre',group:'Premier',run,reason:h=>h.on?'':'Poste hors ligne.'});
 G.add('account','a',{title:'Compte',group:n=>'Compte '+n,run});
 const ids=target=>G.of('host',target).map(g=>g.id).join('');
 assert.equal(ids({on:true}),'adcb');assert.equal(ids({on:false}),'adc');
 assert.equal(G.of('host',{on:false}).find(g=>g.id==='d').reason,'Poste hors ligne.');
 off.add('y');assert.equal(ids({on:true}),'dcb','Une seule fonction coupée retire le geste, les groupes gardent leur place');
 assert.deepEqual(G.all().map(g=>g.on+g.id),['hostb','hostc','hostd','accounta']);
 assert.equal(G.of('account','A').at(0).group,'Compte A');
 assert.deepEqual(G.of('ou',{}),[]);
 for(const [on,id,o] of [['host','a',{title:'Encore',run}],['disque','a',{title:'Inconnu',run}],['host','',{title:'Vide',run}],['host','e',{title:' ',run}],['host','e',{title:'Sans suite'}],
  ['host','e',{title:'Mot vide',run,words:['']}],['host','e',{title:'Clé vide',run,feature:['']}],['host','e',{title:'Groupe',run,group:3}]])
  assert.throws(()=>G.add(on,id,o),/Geste refusé/,on+id+o.title);
 delete global.window
}

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined});
 try{
  const t=await start(browser),{page}=t;
  await page.evaluate(()=>show('Postes'));
  const row=page.locator('#machineTable tbody tr').first(),menu=page.locator('#wxMenu');
  const sent=()=>page.evaluate(()=>natif.calls.length),before=await sent();
  await row.click({button:'right'});await t.shot('Menu-poste');
  // Le menu et le registre donnent la même liste, dans le même ordre, sans les gestes gardés pour la Boîte à outils.
  const listed=await page.evaluate(()=>[...document.querySelectorAll('#wxMenu button')].map(b=>b.dataset.command));
  assert.deepEqual(listed,await page.evaluate(()=>wxGestes.menu('host',wxSource.current().hosts[0]).map(g=>g.id)));
  assert.deepEqual([...listed].sort(),await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).filter(g=>g.menu).map(g=>g.id).sort()),'Aucun geste perdu en les rangeant');
  assert.deepEqual(await page.locator('#wxMenu .cx-group').allTextContents(),['Lecture','Modification','Danger']);
  await page.keyboard.press('Escape');assert(await menu.isHidden());
  // Une fonction coupée disparaît du menu et des autres entrées.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Ping','repair']}})));
  await row.click({button:'right'});
  assert.equal(await page.locator('#wxMenu [data-command=Ping],#wxMenu [data-command=repair]').count(),0);
  await page.keyboard.press('Escape');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));
  // Une cible sans geste le dit. Un geste impossible reste visible avec sa raison.
  await page.evaluate(()=>{
   const n=document.createElement('div');n.id='essai';n.textContent='Unité fictive';n.style.cssText='position:fixed;left:400px;top:300px;z-index:9';document.body.append(n);
   wxActions.attach(n,'ou',{code:'Est'},{name:'Est'})
  });
  await page.locator('#essai').click({button:'right'});
  assert.equal((await menu.textContent()).trim(),'EstAucune action');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'wxMenu');
  for(const key of ['ArrowDown','End'])await page.keyboard.press(key);
  await page.keyboard.press('Escape');assert.equal(await page.evaluate(()=>document.activeElement.id),'essai');
  await page.evaluate(()=>{window.ran=[];
   wxGestes.add('ou','libre',{title:'Ouvrir <b>',run:o=>ran.push(o.code)});wxGestes.add('ou','pris',{title:'Ranger',reason:()=>'Choisissez une unité.',run:()=>ran.push('non')})});
  await page.keyboard.press('Shift+F10');
  assert.deepEqual(await page.locator('#wxMenu button').evaluateAll(l=>l.map(b=>[b.textContent,b.disabled,b.title])),[['Ouvrir <b>',false,'Ouvrir <b>'],['Ranger',true,'Choisissez une unité.']]);
  await page.keyboard.press('ArrowDown');await page.keyboard.press('Enter');
  assert.deepEqual(await page.evaluate(()=>ran),['Est']);assert(await menu.isHidden());
  // Menu coupé dans les réglages : rien ne s’ouvre, sur aucune cible.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['context']}})));
  await page.locator('#essai').click({button:'right'});assert(await menu.isHidden());
  await page.evaluate(()=>{dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}}));document.getElementById('essai').remove()});
  assert.equal(await sent(),before,'Ouvrir un menu n’envoie rien');

  // Ouvrir Postes sur une recherche : même filtre qu’à la main, rien de coché.
  await page.locator('#machineTable tbody input[type=checkbox]').first().check();
  await page.evaluate(()=>show('Parc'));
  assert.equal(await page.evaluate(()=>wxPostes.open('  site:centre -statut:ok ')),true);
  assert(await page.isVisible('#Postes'));
  assert.equal(await page.inputValue('#machineQuery'),'site:centre -statut:ok');
  const opened=await page.getAttribute('#machineCount','data-count');
  await page.fill('#machineQuery','');await page.fill('#machineQuery','site:centre -statut:ok');
  assert.equal(await page.getAttribute('#machineCount','data-count'),opened);assert(Number(opened)>0&&Number(opened)<40);
  assert.equal(await page.evaluate(()=>wxPostes.checked()),0);
  assert.equal(await page.evaluate(()=>wxPostes.open('"ouvert')),true);
  assert.match(await page.textContent('#Postes'),/Fermez les guillemets/);
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Postes']}})));
  assert.equal(await page.evaluate(()=>wxPostes.open('x')),'denied');
  await t.end();
  console.log('Registre unique des gestes, menu du poste, cible sans geste, geste impossible expliqué, clavier, réglages et ouverture de Postes sur une recherche OK.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
