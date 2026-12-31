'use strict';
// Une même machine sous deux noms : série, carte réseau et adresse au même moment. Le parc est fictif.
// Une valeur absente ou générique ne doit jamais créer de doublon, et rien ne se coche.
const {chromium}=require('playwright'),assert=require('node:assert/strict');
const {start}=require('./natif-lectures'),goToPage=require('./navigation');
const MINUTE=60000,HOUR=60*MINUTE;

function park(now){
 const at=ago=>new Date(now-ago).toISOString();
 const h=(n,extra={})=>({name:'PC-'+n,fqdn:'pc-'+n.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-'+String(n.length+n.charCodeAt(0)*1000+n.charCodeAt(1)).padStart(12,'0'),site:'Centre',status:'OK',
  version:'2.6.1',reachable:'OK',os:'Windows 11 Pro',inventory:at(HOUR),contact:at(HOUR),...extra});
 const both='00000000-0000-4000-8000-00000000abcd';
 return [
  h('A1',{contact:at(10*MINUTE)}),h('A2',{contact:at(40*24*HOUR),inventory:at(41*24*HOUR),reachable:'DISCONNECTED'}),
  // Identité partagée : la série de l’une ne doit pas être prêtée à l’autre.
  h('B1',{uuid:both}),h('B2',{uuid:both.toUpperCase()}),
  h('C1',{mac_addresses:'00:00:5e:00:53:01, 00:00:00:00:00:00'}),h('C2',{mac_addresses:'00-00-5E-00-53-01'}),
  h('D1',{mac_addresses:'00:00:00:00:00:00'}),h('D2',{mac_addresses:'00:00:00:00:00:00'}),
  h('E1',{ip:'192.0.2.10',contact:at(20*MINUTE)}),h('E2',{ip:'192.0.2.10',contact:at(50*MINUTE)}),
  // Même adresse la veille : le bail a changé de main.
  h('F1',{ip:'192.0.2.11',contact:at(20*MINUTE)}),h('F2',{ip:'192.0.2.11',contact:at(26*HOUR),inventory:at(27*HOUR)}),
  h('G1',{ip:'169.254.10.10'}),h('G2',{ip:'169.254.10.10'}),h('H1'),h('H2'),
  ...['J1','J2','J3','J4','J5'].map(n=>h(n))
 ]
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const hosts=park(Date.now()),t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:768}}),{page}=t;
  const tile=key=>page.locator('#qualityGrid [data-check='+key+']'),count=key=>tile(key).getAttribute('data-count');
  const nothing=async()=>{
   assert.equal(await page.evaluate(()=>wxPostes.selected().length),0,'Rien ne se coche');
   assert.equal((await page.evaluate(()=>natif.calls.map(q=>q.action))).filter(a=>!['Init','Api','SaveStyle','LastView'].includes(a)).length,0,'Rien n’est envoyé')
  };
  const quality=async()=>{await goToPage(page,'Serveur');if(!await page.isVisible('#qualityBody'))await t.click('#qualityDesk summary')};
  // Le module du relevé étendu, s’il est chargé, laisse la place à celui de l’essai.
  await page.evaluate(()=>{window.wxEtendu=null;dispatchEvent(new Event('wxExtended'))});
  await quality();

  // Sans relevé étendu : inconnu, pas nul, et aucun bouton qui ne mènerait à rien.
  assert.equal(await tile('serial').locator('strong').innerText(),'–');assert.equal(await count('serial'),'');
  assert.match(await tile('serial').innerText(),/relevé étendu du parc, qui n’a pas été lu/);
  assert.equal(await page.locator('#qualityExtended').count(),0);
  assert.equal(await count('mac'),'2');assert.equal(await count('ip'),'2');
  const total=Number(await page.getAttribute('#qualityStatus','data-count'));
  await t.shot('Doublons-sans-releve');

  // Le relevé étendu se propose, puis ajoute ses paires. L’identité partagée reste à part.
  await page.evaluate(()=>{window.asked=0;window.wxEtendu={ask(){asked++},data:()=>null};dispatchEvent(new Event('wxExtended'))});
  await t.click('#qualityExtended');assert.equal(await page.evaluate(()=>asked),1);
  await page.evaluate(()=>{
   const id=n=>wxSource.current().hosts.find(h=>h.name===n).uuid.toLowerCase();
   const wide=new Map([[id('PC-A1'),{serial:'SN-FICTIF-001'}],[id('PC-A2'),{serial:'sn-fictif-001'}],[id('PC-B1'),{serial:'SN-FICTIF-001'}],[id('PC-H1'),{serial:''}],[id('PC-H2'),{serial:''}],
    ...['J1','J2','J3','J4','J5'].map(n=>[id('PC-'+n),{serial:'SN-FICTIF-LOT'}])]);
   window.wxEtendu={at:new Date().toISOString(),ask(){},data:uuid=>wide.get(uuid)||null};dispatchEvent(new Event('wxExtended'))
  });
  assert.equal(await count('serial'),'7');
  assert.match(await tile('serial').innerText(),/7 numéros lus sur 21 fiches/);
  assert.match(await tile('serial').locator('small').innerText(),/2 groupes/);
  // Une fiche déjà signalée ailleurs ne compte pas deux fois.
  const counted=await page.evaluate(()=>{const s=wxPostes.screen.rows(),t=wxAnalyses.twins(s,{get:id=>wxEtendu.data(id)}),u=wxUuid.audit(wxSource.current());
   return new Set([...t.serial,...t.mac,...t.ip].flatMap(g=>g.rows.map(r=>r.host)).concat(wxSource.current().hosts.filter(h=>u.reasons.has(h)))).size});
  assert.equal(Number(await page.getAttribute('#qualityStatus','data-count')),counted);assert.equal(counted,total+7);

  await t.click('#qualityPairs-serial');
  const pairs=page.locator('#qualityPairs');
  assert(await pairs.isVisible());assert.equal(await page.evaluate(()=>document.activeElement.id),'qualityPairsTitle');
  const first=(await pairs.locator('tbody tr').allInnerTexts()).map(x=>x.replace(/\s+/g,' '));
  assert.match(first.join('\n'),/Numéro de série SN-FICTIF-001 · 2/);
  assert.match(first.join('\n'),/PC-A1 pc-a1\.wxdemo\.local .*il y a 10 min.*PC-A2 pc-a2\.wxdemo\.local .*Hors ligne/s);
  await t.shot('Doublons-groupes');
  await page.emulateMedia({colorScheme:'dark'});await page.setViewportSize({width:900,height:600});
  await page.locator('#qualityPairs').scrollIntoViewIfNeeded();await t.shot('Doublons-groupes-sombre-900');
  assert(await page.evaluate(()=>{const m=document.getElementById('main');return m.scrollWidth<=m.clientWidth+1}),'Pas de défilement horizontal à 900 px');
  await page.emulateMedia({colorScheme:'light'});await page.setViewportSize({width:1366,height:768});
  await pairs.getByRole('button',{name:'Fermer'}).click();assert(await pairs.isHidden());
  assert.equal(await page.evaluate(()=>document.activeElement.id),'qualityPairs-serial');

  // Côte à côte dans Postes, sans cocher.
  await t.click('#qualityPairs-serial');
  await pairs.getByRole('button',{name:/Ouvrir côte à côte · PC-A1, PC-A2/}).first().click();
  assert.equal(await t.on(),'Postes');
  assert(await page.locator('#machineComparison[open], dialog[open]:has(#machineCompareTable)').count());
  assert.match(await t.text('#machineCompareSummary'),/^2 postes · /);
  assert.match(await t.text('#machineCompareTable'),/PC-A1.*PC-A2/);
  await t.shot('Doublons-cote-a-cote');await t.click('#machineCompareClose');
  assert.equal(await page.getAttribute('#machineCount','data-count'),'2');await nothing();
  // Un lot de cinq ne tient pas côte à côte : la liste seule.
  await quality();await t.click('#qualityPairs-serial');
  await pairs.getByRole('button',{name:/Voir la liste · PC-J1/}).first().click();
  assert.equal(await page.locator('dialog[open]').count(),0);assert.equal(await page.getAttribute('#machineCount','data-count'),'5');await nothing();

  // Adresses masquées dans Postes : la valeur commune se tait aussi.
  await t.click('#machineAllHosts');await t.click('#machineMask');await quality();await t.click('#qualityPairs-ip');
  assert.match(await pairs.innerText(),/Adresse IP masquée 1/);assert.doesNotMatch(await pairs.innerText(),/192\.0\.2/);
  await goToPage(page,'Postes');await t.click('#machineMask');
  // Masquer pendant que les groupes sont ouverts : l’adresse ne reste pas affichée derrière.
  await quality();if(await pairs.isHidden())await t.click('#qualityPairs-ip');assert.match(await pairs.innerText(),/192\.0\.2\.10/);
  await goToPage(page,'Postes');await t.click('#machineMask');await quality();assert.doesNotMatch(await page.locator('#qualityDesk').innerText(),/192\.0\.2/);
  await goToPage(page,'Postes');await t.click('#machineMask');await quality();
  // Comparaison coupée : le bouton annonce la liste, la seule chose qu’il ouvre.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['compare']}})));
  await t.click('#qualityPairs-mac');assert.equal(await pairs.getByRole('button',{name:/côte à côte/i}).count(),0);assert.equal(await pairs.getByRole('button',{name:/Voir la liste/}).count(),2);
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));

  // Coupée dans les réglages, la recherche ne compte plus et ne s’affiche plus.
  await quality();
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['fleetTwins']}})));
  assert.equal(await page.locator('#qualityGrid .ql-twin').count(),0);assert(await pairs.isHidden());
  assert.equal(Number(await page.getAttribute('#qualityStatus','data-count')),2,'Reste l’identité partagée');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));
  assert.equal(await count('mac'),'2');await nothing();
  await t.end();

  // Un relevé sans aucune adresse : inconnu, pas « aucun doublon ».
  const bare=await start(browser,{hosts:hosts.map(({ip,mac_addresses,...h})=>h),page:'Postes',viewport:{width:1366,height:768}});
  await goToPage(bare.page,'Serveur');if(!await bare.page.isVisible('#qualityBody'))await bare.click('#qualityDesk summary');
  for(const key of ['mac','ip']){
   const n=bare.page.locator('#qualityGrid [data-check='+key+']');
   assert.equal(await n.getAttribute('data-count'),'',key);assert.equal(await n.locator('strong').innerText(),'–');assert.match(await n.innerText(),/Le relevé ne donne aucune adresse/)
  }
  await bare.end();
  console.log('Doublons du parc · série, carte réseau et adresse au même moment, valeurs absentes ou génériques écartées, comparaison côte à côte sans cocher, relevé étendu proposé.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
