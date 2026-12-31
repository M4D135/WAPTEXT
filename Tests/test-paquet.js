'use strict';
// Dépôt privé : fiche d’un paquet, contrôle, retour à la version d’avant et atelier.
// 2 844 postes fictifs, trois versions, onze sites. Aucun accès réseau.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),NAME='demo-lecteur',COUNT=2844,SITES=11;
const HOSTS=Array.from({length:COUNT},(_,i)=>({name:'PC-LAB-'+String(i+1).padStart(4,'0'),fqdn:'pc-lab-'+(i+1)+'.wxdemo.local',uuid:uuid(i+1),site:'Site '+String(i%SITES+1).padStart(2,'0'),status:'OK',reachable:'OK',version:'2.6.1',audit:'OK',model:'Portable',os:'Windows 11',relationUsers:[]}));
// Trois versions : 1 500 à jour, 1 000 sur la 2.0, 300 sur la 1.0 dont 20 en erreur, 4 sans version. 40 postes sans le paquet.
const row=(i,version,state)=>({uuid:uuid(i+1),name:HOSTS[i].name,version,status:state==='error'?'ERROR':'OK',state});
const ROWS=HOSTS.slice(0,2804).map((_,i)=>i<1500?row(i,'3.0','current'):i<2500?row(i,'2.0','late'):i<2780?row(i,'1.0','late'):i<2800?row(i,'1.0','error'):row(i,'','unknown'));
const v=(version,hosts,more={})=>({version,architecture:'x64',locale:'',maturity:'PROD',signer:'Signataire fictif',fingerprint:'ab'.repeat(32),depends:[],conflicts:[],level:'ready',reasons:[],hosts,...more});
const blocked={level:'blocked',reasons:[{key:'missing',level:'blocked',text:'Dépendance absente du dépôt : demo-socle.'}]};
const CARD={name:NAME,known:true,newest:'3.0',other:null,whole:true,level:'check',warning:'',versions:[v('3.0',1500,{level:'check',reasons:[{key:'maturity',level:'check',text:'Maturité DEV.'}]}),v('2.0',1000),v('1.0',300)],stray:[],rows:ROWS,
 depends:[{name:'demo-socle',needs:'demo-socle (>=2)',state:'missing',version:''}],dependents:[{name:'demo-suite',needs:NAME}],update:['1 300 postes la recevront à leur prochaine mise à niveau.'],removal:['Les postes gardent la version installée.'],
 back:[{uuid:uuid(1),name:HOSTS[0].name,before:'2.0',at:1798700000,now:'3.0',step:'remove',why:'Désinstaller d’abord la version 3.0.',sent:'',sentAt:null,outcome:''},{uuid:uuid(2),name:HOSTS[1].name,before:'2.0',at:1798700000,now:'3.0',step:'refused',why:'demo-suite en dépend sur ce poste.',sent:'',sentAt:null,outcome:''}],backIssue:''};
const REPO={packages:[{name:NAME,level:'check',versions:CARD.versions},{name:'demo-casse',level:'blocked',versions:[v('1.0',0,blocked)]},{name:'demo-suite',level:'ready',versions:[v('5.0',12)]}],dependents:[],counts:{ready:1,check:1,blocked:1},allVersions:true,
 signers:[{signer:'Signataire fictif',fingerprint:'ab'.repeat(32),packages:4,approved:true},{signer:'Autre',fingerprint:'cd'.repeat(32),packages:1,approved:false}],gone:[{name:'demo-ancien',hosts:7}],warning:''};
const PLAN={token:'jeton-1',question:'Désinstaller demo-lecteur sur 1 poste ?',count:1,targets:[HOSTS[0].name],rollback:true,expires:120,effects:['demo-lecteur est désinstallé de PC-LAB-0001.'],untouched:['Aucun autre paquet.'],lines:[{uuid:uuid(1),name:HOSTS[0].name,now:'3.0',before:'2.0',again:false}]};

const table=(t,label)=>t.page.getByRole('grid',{name:label,exact:true});
const lines=(t,label)=>table(t,label).locator('tbody tr:not([aria-hidden])').evaluateAll(l=>l.map(r=>[...r.cells].map(c=>c.innerText.replace(/\s+/g,' ').trim())));
const seen=t=>t.page.evaluate(()=>document.body.dataset.page);

async function fiche(browser,theme,viewport){
 const t=await start(browser,{hosts:HOSTS,theme,viewport}),{page}=t,shot=n=>t.shot(n+'-'+theme+'-'+viewport.width);
 await page.evaluate(()=>show('Depot'));
 // Le contrôle porte sur les postes du relevé et dit chaque cause.
 await t.click('#dpCheck');await t.waiting('depot');
 assert.equal((await t.calls('depot')).at(-1).arg.length,COUNT);
 await t.answer('depot',REPO);
 assert.match(await t.text('#dpFilters'),/Tous · 3 Prêt · 1 À vérifier · 1 Bloqué · 1/);
 assert.match(await t.text('#dpViews'),/Absents du dépôt · 1 Jamais installées · 1 Signataires · 2/);
 await shot('depot-controle');
 await page.locator('#dpFilters button',{hasText:'Bloqué'}).click();
 let l=await lines(t,'Paquets du dépôt');assert.equal(l.length,1);assert(l[0].includes('Dépendance absente du dépôt : demo-socle.'));
 await page.locator('#dpViews button',{hasText:'Absents'}).click();assert.equal((await lines(t,'Paquets installés, absents du dépôt'))[0][0],'demo-ancien');
 await page.locator('#dpViews button',{hasText:'Jamais'}).click();assert.equal((await lines(t,'Versions jamais installées'))[0][0],'demo-casse');
 await page.locator('#dpViews button',{hasText:'Signataires'}).click();
 l=await lines(t,'Signataires des paquets');assert.deepEqual(l.map(r=>r[1]),['Approuvé','Non approuvé']);assert.equal(l[1][3],'cd'.repeat(32));
 await page.locator('#dpFilters button',{hasText:'Tous'}).click();

 // Un clic sur la ligne ouvre la fiche.
 await table(t,'Paquets du dépôt').locator('tbody tr',{hasText:NAME}).click();
 assert.equal((await t.calls('packageCard')).at(-1).arg,NAME);await t.answer('packageCard',CARD);
 assert.equal(await t.text('#dpCard h2'),NAME);
 assert.equal((await t.text('#dpCounts')).replace(/\s/g,' '),'À jour · 1 500 En retard · 1 280 En erreur · 20 Plus récente · 0 Inconnu · 4');
 assert.deepEqual((await lines(t,'Versions du paquet')).map(r=>[r[0],r[4].replace(/\s/g,'')]),[['3.0','1500'],['2.0','1000'],['1.0','300']]);
 const sites=await lines(t,'Postes par site'),sum=i=>sites.reduce((n,r)=>n+Number(r[i].replace(/\s/g,'')),0);
 assert.equal(sites.length,SITES);assert.deepEqual([1,2,3,4,5,6].map(sum),[1280,20,1500,0,4,2804]);
 const text=await t.text('#dpCard');
 for(const w of ['demo-socle','absent du dépôt','demo-suite','1 300 postes la recevront','Les postes gardent la version installée'])assert(text.includes(w),w);
 await shot('depot-fiche');
 // Un groupe s’ouvre dans Postes sans rien cocher.
 for(const [open,count] of [[()=>page.locator('#dpCounts button',{hasText:'En erreur'}).click(),20],[()=>table(t,'Versions du paquet').locator('tbody tr').nth(1).getByRole('button',{name:'Postes',exact:true}).click(),1000],
  [()=>table(t,'Postes par site').locator('tbody tr').first().getByRole('button',{name:'Voir les retardataires'}).click(),Number(sites[0][1])]]){
  await page.evaluate(()=>show('Depot'));await open();assert.equal(await seen(t),'Postes');
  assert.equal(await page.evaluate(()=>(window.wxGetSelection?.()||[]).length),0);
  assert.match((await page.locator('#Postes').innerText()).replace(/\s/g,''),new RegExp(String(count)+'(postes?|sur|/)'))
 }
 // Une liste incomplète ne donne jamais zéro.
 await page.evaluate(()=>show('Depot'));await t.click('#dpCardRead');await t.answer('packageCard',{...CARD,whole:false,rows:[],versions:CARD.versions.map(x=>({...x,hosts:null})),warning:'Les postes n’ont pas été lus.'});
 assert.match(await t.text('#dpCounts'),/À jour · –/);assert((await lines(t,'Versions du paquet')).every(r=>r[4]==='–'));
 await t.end()
}

async function retour(browser){
 const t=await start(browser,{hosts:HOSTS}),{page}=t,sent=()=>t.calls('DeployConfirm').then(l=>l.length);
 await page.evaluate(n=>window.wxDepot.open(n),NAME);await t.answer('packageCard',CARD);
 const rows=table(t,'Retour à la version d’avant').locator('tbody tr:not([aria-hidden])');
 assert(await rows.nth(1).locator('input').isDisabled());assert(await page.isDisabled('#dpBackRemove'));
 await rows.nth(0).locator('input').check();assert(await page.isDisabled('#dpBackInstall'));
 await t.click('#dpBackRemove');
 const q=(await t.calls('Deploy')).at(-1);assert.deepEqual([q.operation,q.package,q.uuids,q.rollback],['remove',NAME,[uuid(1)],true]);
 await t.answer('Deploy',PLAN);
 // La confirmation nomme la cible et l’effet. Annuler n’envoie rien.
 const ask=await t.text('#dpAsk');for(const w of ['PC-LAB-0001','3.0','Désinstallé','2.0','est désinstallé de'])assert(ask.includes(w),w);
 assert(await page.isDisabled('#dpAskGo'));await t.shot('depot-retour');
 await page.locator('#dpAsk').getByRole('button',{name:'Annuler'}).click();assert.equal(await sent(),0);
 await t.click('#dpBackRemove');await t.answer('Deploy',PLAN);await page.fill('#dpAskCount','2');assert(await page.isDisabled('#dpAskGo'));
 await page.fill('#dpAskCount','1');await t.click('#dpAskGo');await t.waiting('DeployConfirm');
 assert.deepEqual((({token,answer})=>[token,answer])((await t.calls('DeployConfirm'))[0]),['jeton-1',PLAN.question]);
 // Issue incertaine : la page le dit et ne renvoie rien.
 await t.answer('DeployConfirm',{},{ok:false,error:'Réponse perdue.'});
 assert.match(await t.text('#dpBackNote'),/Réponse perdue/);assert.equal(await sent(),1);
 for(const [outcome,label] of [['removed','Retiré et vérifié'],['present','Toujours présent'],['unknown','Inconnu']]){
  await t.click('#dpCardRead');await t.answer('packageCard',{...CARD,back:[{...CARD.back[0],outcome}]});assert((await lines(t,'Retour à la version d’avant'))[0].includes(label),label)
 }
 // La fonction coupée retire la partie entière.
 await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['rollback']}})));
 assert.equal(await page.locator('#dpBackPart').count(),0);assert(await page.isVisible('#dpCounts'));
 await t.end()
}

async function atelier(browser){
 const t=await start(browser,{hosts:HOSTS.slice(0,20)}),{page}=t;
 assert.equal(await page.locator('#native').count(),0);assert.equal(await t.text('#viewServer'),'Parc');
 await page.evaluate(()=>show('Parc'));await t.click('#serverState');assert.equal(await seen(t),'Serveur');
 await page.evaluate(()=>show('Depot'));
 const active=()=>page.locator('#dpAuthor .dp-step:visible').evaluateAll(l=>l.map(n=>n.dataset.panel));
 assert.deepEqual(await active(),['source']);assert.equal(await page.locator('#dpAuthor .dp-steps button:visible').count(),4);
 for(const [state,label] of [['newer','Supérieure'],['same','Égale'],['older','Inférieure'],['first','Première version'],['unknown','Non comparable'],['unread','Non comparée']]){
  await page.locator('[data-step=source]').click();await page.locator('[data-package-action=inspect]').click();
  await t.answer('Inspect',{text:'x',package:NAME,version:'3.1',signed:state!=='same',compare:{state,text:'Publiée : 3.0.'}});
  assert.match(await t.text('#dpArchive'),new RegExp(NAME+' 3\\.1 '+label));assert.equal(await page.evaluate(()=>document.activeElement.dataset.step),state==='same'?'sign':'publish');assert.deepEqual(await active(),[state==='same'?'sign':'publish'])
 }
 await t.shot('depot-atelier');
 // Suivre demande un accord, puis le bouton arrête.
 await t.click('#depotRefresh');await t.answer('catalog',{packages:[{name:NAME,version:'3.0'},{name:NAME,version:'2.0'}]});
 await table(t,'Paquets du dépôt').locator('tbody tr').first().click();await t.answer('packageCard',CARD);
 const first=()=>table(t,'Versions du paquet').locator('tbody tr:not([aria-hidden])').first();
 await first().getByRole('button',{name:'Suivre cette version'}).click();await page.locator('#dpAsk').getByRole('button',{name:'Annuler'}).click();
 assert.equal(await seen(t),'Depot');assert.equal(await page.inputValue('#at-wapt-package'),'');
 await first().getByRole('button',{name:'Suivre cette version'}).click();await t.click('#dpAskGo');
 assert.equal(await page.inputValue('#at-wapt-version'),'3.0');assert(await page.isVisible('#at-suivi'));
 await page.evaluate(()=>show('Depot'));await first().getByRole('button',{name:'Arrêter le suivi'}).click();
 assert.equal(await page.inputValue('#at-wapt-package'),'');assert.equal(await first().getByRole('button',{name:'Suivre cette version'}).count(),1);
 await t.end()
}

// Deux fiches ouvertes de suite, liste coupée, clavier et conflits déclarés.
async function relecture(browser){
 const t=await start(browser,{hosts:HOSTS}),{page}=t,faults=[],check=async(name,fn)=>{try{await fn()}catch(e){faults.push(name+' : '+e.message.split('\n').slice(0,4).join(' '))}};
 const other={...CARD,name:'demo-suite',back:[{...CARD.back[0],why:'La version d’avant est en place.',step:'none'}]};
 const open=n=>page.evaluate(n=>window.wxDepot.open(n),n);
 await check('réponse d’une autre fiche',async()=>{
  await open(NAME);await t.click('#dpBack');await open('demo-suite');
  await t.answer('packageCard',{...CARD,warning:'Lecture incomplète de la première fiche.'});
  assert.match(await t.text('#dpCardNote'),/Lecture du dépôt et des postes/);assert.equal(await t.text('#dpCard h2'),'demo-suite');
  await t.answer('packageCard',other);assert.doesNotMatch(await t.text('#dpCardNote'),/première fiche/);assert(await page.isVisible('#dpCounts'))
 });
 await check('message du retour d’un autre paquet',async()=>{
  await open(NAME);await t.answer('packageCard',CARD);
  await table(t,'Retour à la version d’avant').locator('tbody input').first().check();await t.click('#dpBackRemove');await t.answer('Deploy',{message:'Un envoi attend sa relecture.'});
  assert.match(await t.text('#dpBackNote'),/attend sa relecture/);
  await open('demo-suite');await t.answer('packageCard',other);assert(await page.isHidden('#dpBackNote'))
 });
 await check('liste coupée par site',async()=>{
  await open(NAME);await t.answer('packageCard',{...CARD,whole:false,rows:ROWS.slice(1500,1503),warning:'Réponse partielle.'});
  for(const r of await lines(t,'Postes par site'))assert.deepEqual(r.slice(1,6),['1','–','–','–','–']);
  await t.click('#dpCardRead');await t.answer('packageCard',{...CARD,whole:false,rows:[],warning:'Réponse partielle.'});
  assert.doesNotMatch(await t.text('#dpCard'),/Aucun poste n’a ce paquet/)
 });
 await check('conflits déclarés',async()=>{
  await t.click('#dpCardRead');await t.answer('packageCard',{...CARD,versions:[v('3.0',1500,{conflicts:['demo-ancien (<2)']}),v('2.0',1000)]});
  assert.match(await t.text('#dpCard'),/Conflits déclarés\s*demo-ancien \(<2\)/)
 });
 await check('focus gardé quand le parc est relu',async()=>{
  await page.locator('#dpCounts button').first().focus();await page.evaluate(()=>dispatchEvent(new CustomEvent('wxData',{detail:window.wxSource.current()})));
  assert(await page.evaluate(()=>document.querySelector('#dpCard').contains(document.activeElement)))
 });
 await check('focus gardé sur un filtre',async()=>{
  await t.click('#dpBack');await t.click('#dpCheck');await t.answer('depot',{...REPO,packages:[...REPO.packages,{name:'demo-seul',level:'ready',versions:[v('1.0',3,{conflicts:['demo-ancien']})]}]});
  assert.match((await lines(t,'Paquets du dépôt')).find(r=>r[0]==='demo-seul').join(' '),/Conflit déclaré avec demo-ancien/);
  await page.locator('#dpFilters button',{hasText:'Bloqué'}).focus();await page.keyboard.press('Enter');
  assert.match(await page.evaluate(()=>document.activeElement.textContent),/Bloqué/);assert.equal((await lines(t,'Paquets du dépôt')).length,1);
  await page.locator('#dpViews button',{hasText:'Signataires'}).focus();await page.keyboard.press('Enter');assert.match(await page.evaluate(()=>document.activeElement.textContent),/Signataires/)
 });
 assert.deepEqual(faults,[]);await t.end()
}

(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||undefined});
 try{
  for(const theme of ['light','dark'])for(const viewport of [{width:1366,height:768},{width:900,height:600}])await fiche(browser,theme,viewport);
  await retour(browser);await relecture(browser);await atelier(browser);
  console.log('Dépôt OK. Contrôle et fiche sur 2 844 postes et trois versions, ouvertures dans Postes sans coche, retour confirmé, issue incertaine, atelier par étapes, suivi arrêté.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
