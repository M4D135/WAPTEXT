'use strict';
// Panneaux d’un poste : contrôle rapide, protection, profils, plantages, aide à distance. Tout est fictif.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const A='pc-lab-0001.wxdemo.local',B='pc-lab-0002.wxdemo.local',NOW=Date.parse('2026-10-12T08:00:00');
const TITLES={ping:'Réponse au ping',service:'Service WAPT',disks:'Disques',memory:'Mémoire',clock:'Horloge',boot:'Dernier démarrage'};
const TEXTS={ping:'192.0.2.10 · 3 ms',service:'Démarré · Automatique',disks:'C: 120,4 Gio libres sur 237,9',memory:'9,1 Gio libres sur 15,8 (57 %)',clock:'2 s de retard sur ce PC',boot:'10/10/2026 07:41 · il y a 2 jours'};
const check=(over={},at=NOW)=>({maker:'Exemple',model:'Portable 14',rows:Object.keys(TITLES).map((key,i)=>({key,title:TITLES[key],state:'ok',text:TEXTS[key],at:at+i*1000,
 values:{disks:{'C:':120.4},memory:{libre:9.1},boot:{'démarrage':1791603660}}[key]||{},...over[key]}))});
const LOST={state:'unknown',text:'Accès WMI refusé',values:{}};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true}),{page}=t;
  const settle=()=>page.clock.runFor(150),card=id=>t.text('#pn-'+id),rows=id=>page.locator('#pn-'+id+' tbody tr').evaluateAll(n=>n.map(r=>[...r.children].map(c=>c.innerText.replace(/\s+/g,' ').trim())));
  const open=(id,name)=>page.evaluate(([id,name])=>wxPanneau.open(id,wxSource.current().hosts.find(h=>h.fqdn===name)),[id,name]);
  const grid=()=>page.locator('.pn-grid button:not([hidden])').allInnerTexts();
  const last=name=>t.calls(name).then(c=>c.at(-1));

  // Le registre porte chaque geste. Deux seulement entrent dans le menu court.
  const gestures=await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).filter(g=>wxPanneau.panels().includes(g.id)).map(g=>[g.id,g.menu]));
  assert.deepEqual(gestures.filter(g=>g[1]).map(g=>g[0]),['quickCheck','remoteDesktop']);

  // Contrôle rapide : six lignes datées, dans un ordre fixe. Un refus reste inconnu.
  await open('quickCheck',A);await settle();
  assert.deepEqual(await last('QuickCheck').then(q=>[q.target,Object.keys(q).sort().join()]),[A,'action,rid,target']);
  await t.answer('QuickCheck',check({clock:LOST,service:{state:'bad',text:'Arrêté · Automatique'}}));await settle();
  let lines=await rows('quickCheck');
  assert.deepEqual(lines.map(r=>r[0]),Object.values(TITLES));
  assert.deepEqual(lines.map(r=>r[1]),['Bon','En défaut','Bon','Bon','Inconnu','Bon']);
  assert.match(lines[0][2],/^192\.0\.2\.10 · 3 ms 0?8:00$/);assert.match(lines[4][2],/Accès WMI refusé/);
  assert.match(await card('quickCheck'),/En défaut : Service WAPT/);assert.match(await t.status(),/En défaut : Service WAPT/);
  await t.shot('controle-1');

  // Refaire garde la lecture précédente à côté et marque ce qui a changé.
  await t.click('[data-lire=quickCheck]');
  await t.answer('QuickCheck',check({disks:{text:'C: 100 Gio libres sur 237,9',values:{'C:':100}}},NOW+60000));await settle();
  lines=await rows('quickCheck');
  assert.deepEqual(await page.locator('#pn-quickCheck thead th').allInnerTexts(),['Contrôle','État','Résultat','Lecture précédente','Changement']);
  assert.deepEqual(lines.map(r=>r[4]),['–','en défaut → bon','C: −20,4 Gio','–','Lue cette fois','–']);
  assert.match(await card('quickCheck'),/1 amélioration · 1 valeur changée · 1 ligne lue une seule fois/);
  assert.match(await card('quickCheck'),/Les six lectures sont bonnes/);

  // Une marque se pose et s’enlève. Le texte copié la reprend, sans adresse sauf demande.
  await t.click('#qc-ok');assert.equal(await page.getAttribute('#qc-ok','aria-pressed'),'true');
  await t.click('#qc-todo');assert.deepEqual([await page.getAttribute('#qc-ok','aria-pressed'),await page.getAttribute('#qc-todo','aria-pressed')],['false','true']);
  await t.click('#qc-copy');await settle();
  let text=(await last('Copy')).text;
  assert.match(text,/^Contrôle rapide de PC-LAB-0001 · À revoir\n/);assert.match(text,/Réponse au ping : 3 ms \(bon\)/);assert(!text.includes('192.0.2.10'));
  await page.check('#qc-address');await t.click('#qc-copy');await settle();assert((await last('Copy')).text.includes('192.0.2.10'));
  await t.shot('controle-2');

  // Un autre poste du même modèle, déjà lu et sain, sert de référence.
  await open('quickCheck',B);await settle();
  assert.equal(await page.locator('#pn-quickCheck tbody tr').count(),0);
  await t.answer('QuickCheck',check({memory:{state:'warn',text:'0,9 Gio libres sur 7,8 (11 %)',values:{libre:.9}}}));await settle();
  assert.equal(await page.locator('#pn-quickCheck thead th').last().innerText(),'Même modèle · PC-LAB-0001');
  assert.match((await rows('quickCheck'))[3].at(-1),/9,1 Gio libres/);
  await t.shot('controle-3');
  // Une lecture refusée en entier garde l’ancienne et le dit.
  await t.click('[data-lire=quickCheck]');await t.answer('QuickCheck',{},{ok:false,error:'Le poste ne répond pas.'});await settle();
  assert.match(await card('quickCheck'),/Le poste ne répond pas\. La lecture précédente reste affichée\./);
  await t.end()
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
