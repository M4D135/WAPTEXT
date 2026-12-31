'use strict';
process.env.TZ='Europe/Paris';
// Avant l’envoi : motifs, nettoyage, mise de côté, vagues en direct et contrôle réuni.
// Parc et réponses fictifs, aucun accès réseau. Le découpage est comparé à Rust par decoupage.json.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const uuid=i=>'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),flat=s=>s.replace(/\s+/g,' ').trim();
const fresh=new Date().toISOString(),old='2020-01-01T08:00:00';
const host=(i,over={})=>({name:'PC-'+String(i+1).padStart(4,'0'),fqdn:'pc-'+(i+1)+'.wxdemo.local',uuid:uuid(i),site:'Centre',status:'OK',version:'2.6.1',reachable:'OK',audit:'OK',ou:'OU=Est,DC=wxdemo,DC=local',relationUsers:[],inventory:fresh,contact:fresh,...over});
// Neuf postes, cinq sites : Sud n’a qu’un poste hors ligne, Ouest qu’une identité à vérifier.
const fleet=[host(0),host(1,{status:'ERROR'}),host(2,{audit:'ERROR',reachable:'DISCONNECTED'}),host(3,{site:'Est'}),host(4,{site:'Est',inventory:old}),host(5,{site:'Sud',reachable:'DISCONNECTED'}),host(6,{site:'Ouest',uuid:'invalide',uuidIssue:'invalid'}),host(7,{site:'Nord'}),host(8,{site:'Nord',status:'ERROR'})];
const codes={2:'offline',5:'offline',6:'invalid'};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  let t=await start(browser,{hosts:fleet,codes}),{page}=t;
  const text=async q=>flat(await page.locator(q).innerText()),count=async()=>Number(await page.getAttribute('#machineSelected','data-count'));
  const chips=()=>page.locator('#machineCheck .av-chips button').evaluateAll(l=>Object.fromEntries(l.map(b=>[b.dataset.reason,Number(b.querySelector('strong').textContent)])));
  const names=()=>page.evaluate(()=>wxPostes.screen.checked().map(r=>r.name).sort());
  await page.evaluate(()=>show('Postes'));await t.click('#machineAll');await page.evaluate(()=>show('Lots'));
  assert.equal(await count(),9);
  assert.deepEqual(await chips(),{invalid:1,offline:2,status:2,inventory:1,ok:3});
  // Chaque retrait annonce son nombre, et se défait.
  assert.equal(await text('#avErrors'),'Retirer les erreurs (3)');assert.equal(await text('#avIdentity'),'Retirer les identités à vérifier (1)');assert.equal(await text('#avInventory'),'Retirer les inventaires incomplets (1)');
  await t.click('#avErrors');assert.equal(await count(),6);assert.match(await text('#avSaid'),/^3 postes retirés de la sélection/);assert.equal(await page.isDisabled('#avErrors'),true);
  await page.locator('#avSaid button').click();assert.equal(await count(),9);assert.equal(await text('#avErrors'),'Retirer les erreurs (3)');
  // « Annuler » ne défait que ce retrait : une autre modification l’efface.
  await t.click('#avErrors');await page.evaluate(()=>wxPostes.screen.drop([wxPostes.screen.checked()[0]]));assert.equal(await count(),5);
  assert.equal(await text('#avSaid'),'');await t.click('#machineUndo');await t.click('#machineUndo');assert.equal(await count(),9);
  // Au clavier, un motif choisi garde le focus.
  const held=()=>page.evaluate(()=>document.activeElement.dataset.reason||document.activeElement.id);
  await page.locator('#machineCheck [data-reason=ok]').focus();await page.keyboard.press('Enter');assert.equal(await held(),'ok');await page.keyboard.press('Enter');assert.equal(await held(),'ok');
  // Motif par poste et contrôle par site.
  await page.locator('#machineCheck [data-reason=offline]').click();assert.equal(await page.locator('#avReasonsTable tbody tr').count(),2);
  assert.match(await text('#avReasonsTable'),/PC-0003 Centre Hors ligne Audit en erreur/);
  await page.locator('#avPlaces summary').click();await page.locator('#avSitesTable tbody tr').first().waitFor();const sites=await text('#avSitesTable');
  assert.match(sites,/Centre 3 2 2 0 2/);assert.match(sites,/Sud 1 0 0 0 0/);assert.match(sites,/Ouest 1 1 0 1 0/);
  // Un pilote par site, les sites sans candidat sont nommés, rien n’est coché avant l’accord.
  await t.click('#avPropose');assert.match(await text('#avPilot'),/^3 sites avec un pilote, 3 postes PC-0001 \(Centre\), PC-0004 \(Est\), PC-0008 \(Nord\) Sans candidat : Ouest, Sud\.|Sans candidat : Sud, Ouest\./);
  // Un filtre plus récent retire la proposition : elle ne coche jamais un poste sorti de l’écran.
  await page.evaluate(()=>show('Postes'));await page.fill('#machineQuery','site:Est');await page.waitForFunction(()=>wxPostes.screen.view().length===2);await page.evaluate(()=>show('Lots'));assert.equal(await page.locator('#avPilot').isVisible(),false);
  await page.evaluate(()=>show('Postes'));await page.fill('#machineQuery','');await page.waitForFunction(()=>wxPostes.screen.view().length===9);await page.evaluate(()=>show('Lots'));await t.click('#avPropose');
  assert.equal(await count(),9);await t.click('#avPilotTake');assert.equal(await held(),'avPropose');assert.deepEqual(await names(),['PC-0001','PC-0004','PC-0008']);
  await t.click('#machineUndo');assert.equal(await count(),9);

  // Vagues en direct : aucun clic, aucun appel. L’état de chaque part est légendé.
  const wave=()=>text('#wavePreview strong'),sent=(await page.evaluate(()=>natif.calls.length));
  await page.fill('#wavePilot','1');await page.fill('#waveSize','3');
  assert.match(await wave(),/^Pilote de 1 poste · 2 vagues · plus grande vague : 3 postes · dernière vague : 2 postes$/);
  assert.match(await text('.av-legend'),/Pilote.*Vague suivante.*Dernière vague : 2 postes.*Non retenus : 1 identité à vérifier, 2 hors ligne/);
  await page.fill('#waveSize','50');assert.doesNotMatch(await text('.av-legend'),/Vague suivante/,'aucune vague entière à légender');await page.fill('#waveSize','3');
  await page.fill('#wavePilot','0');assert.match(await wave(),/^Sans pilote · 2 vagues · plus grande vague : 3 postes · dernière vague complète$/);
  await page.fill('#waveSize','50');assert.match(await wave(),/^Sans pilote · une seule vague de 6 postes$/);await page.fill('#wavePilot','1');await page.fill('#waveSize','3');
  await page.selectOption('#waveMode','one');assert.match(await wave(),/^Pilote de 1 poste · 1 vague · plus grande vague : 2 postes/);
  assert.match(await text('#wavePreview'),/Aucun poste joignable retenu pour : (Sud, Ouest|Ouest, Sud)\./);
  assert.equal(await page.evaluate(()=>natif.calls.length),sent);
  await page.fill('#waveSize','0');assert.match(await text('#wavePreview'),/vagues de 1 à 1 000 postes/);await page.fill('#waveSize','50');
  // Correctif urgent : pilote de cinq, plan seul, aucun envoi.
  await t.click('#waveUrgent');await t.waiting('Waves');
  const asked=(await page.evaluate(()=>natif.calls.filter(q=>natif.named(q,'Waves')).at(-1)));
  assert.equal(await page.inputValue('#wavePilot'),'5');assert.match(JSON.stringify(asked),/"mode":"sites"/);assert.match(JSON.stringify(asked),/"pilot":5/);
  await t.answer('Waves',{},{ok:false,error:'Arrêt du banc.'});
  assert.equal((await t.calls('Deploy')).length+(await t.calls('Campaign')).length,0);

  // Mise de côté : raison demandée, liste tenue par Rust, rendue en un clic.
  await page.locator('#machineCheck [data-reason=ok]').click();
  await page.getByRole('button',{name:'Mettre de côté… · PC-0001'}).click();
  assert.equal(await page.isDisabled('#avAsideGo'),true);await page.fill('#avAsideWhy','  Poste de la direction ');await t.click('#avAsideGo');
  await t.waiting('SetAside');const q=(await t.calls('SetAside')).at(-1);assert.deepEqual([q.uuids,q.reason],[[uuid(0)],'Poste de la direction']);
  await t.answer('SetAside',{aside:[{uuid:uuid(0).toUpperCase(),name:'PC-0001',reason:'Poste de la direction'}]});
  assert.equal((await chips()).aside,1);assert.match(await text('#avAside'),/PC-0001 · Poste de la direction/);assert.match(await text('.av-legend'),/1 mis de côté/);
  assert.equal(await count(),9,'la mise de côté ne décoche rien');
  await page.locator('#avAside button').click();assert.equal((await t.calls('SetAside')).at(-1).reason,'');
  await t.answer('SetAside',{aside:[]});assert.equal(await page.locator('#avAside').isVisible(),false);

  // Le même geste au clic droit dans Postes, puis son contraire.
  const menu=async()=>{await page.evaluate(()=>show('Postes'));await page.locator('#machineTable tbody tr').first().click({button:'right'})},item=k=>page.locator('#wxMenu [data-command='+k+']:not([data-recent])');
  await menu();await item('setAside').click();await page.fill('#avAsideWhy','Direction');await page.keyboard.press('Enter');
  assert.deepEqual((await t.calls('SetAside')).at(-1).uuids,[uuid(0)]);await t.answer('SetAside',{aside:[{uuid:uuid(0),name:'PC-0001',reason:'Direction'}]});
  await menu();assert.equal(await item('setAside').count(),0);await item('giveBack').click();assert.equal((await t.calls('SetAside')).at(-1).reason,'');await t.answer('SetAside',{aside:[]});

  // Un seul contrôle, trois réponses. Le dépôt n’y figure que pour une installation.
  await page.evaluate(()=>show('deploiement'));
  const points=()=>page.locator('#avant dl>div').evaluateAll(l=>Object.fromEntries(l.map(n=>[n.dataset.check,n.dataset.state])));
  assert.equal(await page.locator('#deploy-check').count(),1);
  const before=await points();assert.equal(before.client,'unknown');assert.equal(before.contact,'warn');assert.equal(before.identity,'warn');
  await page.evaluate(()=>{const s=document.querySelector('#deploy-package');s.value='demo-app';s.dispatchEvent(new Event('input',{bubbles:true}))});
  await t.click('#deploy-check');await t.waiting('Capabilities');assert.deepEqual((await t.calls('Capabilities')).at(-1).packages,['demo-app']);
  await t.answer('Capabilities',{available:false,reason:'wapt-get est introuvable.',certificate:{valid:true},catalog:{packages:[{name:'demo-app',level:'check',notes:['Dépendance absente : demo-base.'],adds:[],variants:[{version:'2.4-1'}]}]}});
  const after=await points();assert.deepEqual([after.repo,after.depends,after.client,after.certificate,after.disk,after.reboot],['ok','warn','warn','ok','unknown','unknown']);
  assert.match(await text('#avant'),/demo-app 2\.4-1/);assert.match(await text('#avant'),/Dépendance absente : demo-base/);assert.match(await text('#avant'),/wapt-get est introuvable/);
  assert.match(await text('#avVerdict'),/à vérifier · 2 inconnus/);
  // Un autre paquet n’hérite pas de cette réponse.
  await page.evaluate(()=>{const s=document.querySelector('#deploy-package');s.value='autre';s.dispatchEvent(new Event('input',{bubbles:true}))});
  assert.equal((await points()).repo,'unknown');
  // Voir les postes d’un point garde les cases.
  await page.locator('#avant [data-check=contact] dd button').click();assert.equal(await t.on(),'Postes');assert.equal(await count(),9);
  assert.equal(await page.locator('#machineTable tbody tr').count(),2);
  // Un relevé neuf retire aussi la proposition de pilote. Un relevé périmé ne vaut plus « Prêt ».
  await page.evaluate(()=>show('Lots'));await t.click('#avPropose');assert.equal(await page.locator('#avPilot').isVisible(),true);
  await page.evaluate(()=>show('Postes'));await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:9,stamp:'31/12/2026 08:00:00'});await t.apply(9);
  await page.evaluate(()=>show('Lots'));assert.equal(await page.locator('#avPilot').isVisible(),false);
  assert.equal(await page.evaluate(()=>wxPostes.screen.checked().every(r=>wxPostes.screen.rows().includes(r))),true);
  await page.evaluate(()=>wxPostes.screen.only(wxPostes.screen.rows().slice(0,1)));await page.evaluate(()=>show('deploiement'));assert.equal((await points()).contact,'ok');
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxStale',{detail:{reason:'Serveur muet.',stamp:'31/12/2026 08:00:00',open:true}})));
  await page.waitForFunction(()=>document.querySelector('#avant [data-check=contact]').dataset.state==='warn');
  // Une fonction coupée disparaît de l’écran.
  const off=keys=>page.evaluate(disabled=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),keys);
  await page.evaluate(()=>show('Lots'));await off(['selectionCheck','wavePreview','preflight','setAside']);
  assert.equal(await page.locator('#machineCheck').isVisible(),false);assert.equal(await page.locator('#wavePreview').innerText(),'');assert.equal(await page.locator('#waveUrgent').isVisible(),false);
  await page.evaluate(()=>show('deploiement'));assert.equal(await page.locator('#avant dl').isVisible(),false);await off([]);
  assert.equal(await page.locator('#avant dl').isVisible(),true);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxLogout')));assert.equal(await page.locator('#machineCheck').isVisible(),false);
  assert.deepEqual(t.faults,[]);await page.context().close();

  // 0, 1, 5 et 1 896 postes, sites déséquilibrés : chaque poste compté une seule fois.
  for(const n of [0,1,5,1896]){
   t=await start(browser,{hosts:Array.from({length:n},(_,i)=>host(i,{site:i<n*.7?'Siège':'S'+i%37})),codes:{}});page=t.page;
   await page.evaluate(()=>show('Postes'));if(n)await page.locator('#machineAll').click();await page.evaluate(()=>show('Lots'));
   if(!n){assert.equal(await page.locator('#wavePreview').innerText(),'');assert.equal(await page.isDisabled('#avPropose'),true);assert.equal(await page.isDisabled('#waveUrgent'),true)}
   else{
    const said=flat(await page.locator('#wavePreview').innerText()),total=await page.locator('.av-strip i').evaluateAll(l=>l.reduce((s,i)=>s+Number(i.style.flexGrow),0));
    assert.equal(total,n);assert.match(said,n===1?/^Pilote de 1 poste · aucune autre vague · 1 poste retenu sur 1/:n===5?/^Pilote de 5 postes · aucune autre vague · 5 postes retenus sur 5/:/^Pilote de 5 postes · 38 vagues · plus grande vague : 50 postes · dernière vague : 41 postes · 1 896 postes retenus/,said)
   }
   for(const width of [1366,900,520]){await page.setViewportSize({width,height:768});assert(await page.locator('#Lots').evaluate(n=>n.scrollWidth<=n.clientWidth+1),n+' postes · débordement '+width)}
   assert.deepEqual(t.faults,[]);await page.context().close()
  }
  console.log('Avant l’envoi OK · motifs, nettoyage défait, pilote par site, vagues de 0 à 1 896 postes, mise de côté, contrôle réuni.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
