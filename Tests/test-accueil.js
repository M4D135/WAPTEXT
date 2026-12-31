'use strict';
// Accueil du Tableau de bord sur 2 844 postes fictifs : étapes avant la connexion, première
// lecture, filtres, groupe coché, cartes, courbe, évolutions, priorités et présentation.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures');
const plain=s=>s.replace(/\s+/g,' ').trim(),digits=s=>Number(s.replace(/\D/g,'')),nombre=n=>plain(n.toLocaleString('fr-FR'));

// Le parc se calcule dans la page. L’essai le recompte de son côté.
function parc(){
 const jour=864e5,now=Date.now(),sites=['Centre','Centre','Centre','Nord','Nord','Est','Sud','Ouest','Annexe A','Annexe B','Atelier',''];
 const versions=['2.6.1.17765','2.6.1.17765','2.6.1.17694','2.5.5.15697','2.7.2.18012','2.4.0.14143','2.3.0.13470','2.2.0.12000'];
 const hosts=Array.from({length:2844},(_,i)=>{
  const name='PC-LAB-'+String(i+1).padStart(4,'0'),contact=i%41===0?'':new Date(now-[.2,3,20,45,200][i%5]*jour).toISOString();
  return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),site:sites[i%12],user:'LABO\\demo'+(i+1),ip:'192.0.2.'+(i%250+1),
   status:i%17===0||i%36===5?'ERROR':i%7===0?'TO-UPGRADE':i%97===0?'':'OK',version:versions[i*5%8],reachable:i%3===0?'DISCONNECTED':i%11===0?'':'OK',audit:i%50===0?'ERROR':'OK',
   model:'Portable',os:'Windows 11',ou:'OU=Postes,DC=wxdemo,DC=local',relationUsers:[],contact,inventory:contact}
 });
 const n=f=>hosts.filter(f).length,point=(i,more={})=>({time:now-(7-i)*9e5,total:2844,online:n(h=>h.reachable==='OK')-i,offline:900+i,error:n(h=>h.status==='ERROR')+7-i,upgrade:n(h=>h.status==='TO-UPGRADE'),audit:57,...more});
 const change=(h,label,before,after)=>({kind:'change',name:h.name,id:h.uuid,fields:[{label,before,after}]});
 const upgraded=hosts.filter(h=>h.status==='TO-UPGRADE').slice(0,40).map(h=>change(h,'État WAPT','OK','À mettre à jour'));
 const changes=[...upgraded,change(hosts[3],'Agent','2.5.5.15697',hosts[3].version),{kind:'new',name:hosts[1].name,id:hosts[1].uuid,fields:[]},
  {kind:'missing',name:'PC-LAB-9001',id:'ffffffff-0000-4000-8000-000000000001',site:'Nord',fields:[]}];
 return {hosts,insights:{initial:false,history:Array.from({length:8},(_,i)=>point(i,i===5?{partial:true,total:1900,error:3}:{})),changes}}
}
async function ouvrir(browser,options={}){
 const t=await start(browser,{style:{pane:'charts',charts:['status','agent','site','history'].map(id=>({id,type:id==='status'?'ring':id==='history'?'line':'bar'}))},...options}),{page}=t;
 await page.evaluate(code=>{const {park}=natif,fixe=(0,eval)('('+code+')')();natif.park=()=>({...park(),...fixe})},parc.toString());
 t.relire=async()=>{
  await page.evaluate(()=>{wxSource.hosts(()=>{},true)});await t.answer('hosts',{ready:true,count:2844,stamp:'31/12/2026 08:00:00'});
  await t.waiting('apply');await page.evaluate(()=>{const q=natif.take('apply');natif.revision++;natif.reply(q,natif.park())});await page.waitForFunction(()=>!locked()&&!wxReads.list().length)
 };
 t.pill=async()=>plain(await page.textContent('#dash-filters span'));
 t.count=async()=>Number(await page.getAttribute('#dashboard .db-count','data-count'));
 t.button=(name,at='#dashboard')=>page.locator(at).getByRole('button',{name,exact:true});
 t.features=disabled=>page.evaluate(disabled=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
 t.compte=code=>page.evaluate(code=>natif.park().hosts.filter((0,eval)(code)).length,code);
 // Un relevé différent, avec les mêmes postes : « change » reçoit le parc et le modifie.
 t.autre=async change=>{await page.evaluate(code=>{const {park}=natif;natif.park=()=>{const p=structuredClone(park());(0,eval)('('+code+')')(p);return p}},change.toString());await t.relire()};
 if(options.connect!==false)await t.relire();
 return t
}
const scenarios={
 // Fait, à faire ou bloqué, avec la cause. Le bouton suit l’état.
 async etapes(browser){
  const seul=await ouvrir(browser,{connect:false}),etapes=t=>t.page.$$eval('#dashSteps li',l=>l.map(n=>[n.dataset.state,n.querySelector('b').textContent,n.querySelector('em').textContent]));
  assert.deepEqual(await etapes(seul),[['done','Serveur trouvé','Fait'],['done','Mode de connexion','Fait'],['next','Connexion','À faire']]);
  assert.equal(await seul.text('#dash-refresh'),'Se connecter');assert.match(await seul.text('#dashSteps'),/Un compte WAPT et son mot de passe/);await seul.end();
  const t=await ouvrir(browser,{connect:false,init:{connection:{server:'https://wapt.exemple.invalid',windowsUser:'LABO\\technicien',source:'Console WAPT'}}}),{page}=t,bouton=()=>t.text('#dash-refresh'),cause=()=>page.textContent('#dashSteps [data-state=fix] small');
  assert.equal(await bouton(),'Charger le parc','La session Windows suffit');assert.match(await t.text('#dashSteps'),/sans mot de passe/);
  assert.equal(await page.locator('#dashboard .wx-vide #dash-refresh').count(),1);assert.equal(await page.locator('#dash-refresh').count(),1);
  await page.evaluate(()=>natif.emit({action:'Api',op:'probe',ok:false,data:null,error:'Le serveur ne répond pas.'}));
  assert.deepEqual((await etapes(t)).map(e=>e[2]),['Bloqué','À faire','À faire']);assert.match(await cause(),/Le serveur ne répond pas/);assert.equal(await bouton(),'Se connecter');
  // Un refus garde son explication une fois la fenêtre fermée.
  await page.evaluate(()=>{const {reply}=natif;natif.reply=(q,d,x)=>q.op==='connect'?reply(q,null,{ok:false,error:'Session Windows refusée.',cause:'kerberos',op:'connect'}):reply(q,d,x)});
  await page.click('#dash-refresh');await page.waitForFunction(()=>!locked()&&document.querySelector('#apiSubmit').checkVisibility());
  await page.click('#apiSubmit');await page.waitForFunction(()=>document.querySelector('#cnStep2').dataset.state==='fix');
  await page.keyboard.press('Escape');await page.waitForFunction(()=>!document.querySelector('dialog[open]'));
  assert.deepEqual((await etapes(t)).map(e=>e[2]),['Fait','Bloqué','À faire']);assert.match(await cause(),/La session Windows n’a pas été acceptée/);assert.equal(await bouton(),'Se connecter');
  await t.features(['steps']);assert(await page.isHidden('#dashSteps'));await t.features([]);assert(await page.isVisible('#dashSteps'));
  await t.end()
 },

 // Première lecture : les titres sont en place, aucune valeur n’est inventée. Le compteur vient du moteur.
 async lecture(browser){
  const t=await ouvrir(browser,{connect:false}),{page}=t;
  await page.evaluate(()=>{const {reply}=natif;natif.tenue=[];natif.reply=(q,d,x)=>q.op==='connect'?natif.tenue.push(q):reply(q,d,x);natif.rendre=()=>reply(natif.tenue.shift(),natif.park())});
  await page.click('#dash-refresh');await page.fill('#apiUser','technicien');await page.fill('#apiPass','essai');await page.click('#apiSubmit');
  await page.waitForFunction(()=>natif.tenue.length);
  const grille=()=>page.$eval('#dashboard .db-grid',n=>[n.getAttribute('aria-busy'),n.inert,n.checkVisibility()]);
  assert.deepEqual(await grille(),['true',true,true]);assert.equal(await t.text('#dashLive'),'Lecture du parc…');
  await page.evaluate(()=>natif.emit({action:'Progress',ok:true,rid:natif.tenue[0].rid,data:{status:'Lecture des postes · 1 284 lignes reçues',canStop:true,lines:1284}}));
  assert.equal(await t.text('#dashLive'),'1 284 lignes reçues');
  assert.deepEqual(await page.$$eval('#dashboard .pa-panel .card h3',l=>l.map(n=>n.textContent)),['État WAPT','Versions de l’agent','Sites métier','Évolution de la session']);
  assert.equal(await page.locator('#dashboard .pa-panel strong').count(),0);assert(await page.isHidden('#dashSteps'));
  assert.deepEqual(await page.$$eval('#dashboard .db-metric strong',l=>l.map(n=>n.textContent)),Array(6).fill(''));
  assert(await page.isDisabled('#dash-refresh'));assert.match(await page.getAttribute('#dash-refresh','data-why'),/^La lecture du parc est en cours\./);
  await page.evaluate(()=>natif.rendre());await page.waitForFunction(()=>wxSource.current()&&!locked());
  assert.deepEqual(await grille(),['false',false,true]);assert.equal(digits(await t.text('[data-scope=all] strong')),2844);
  assert.equal(await t.text('#dash-refresh'),'Actualiser');assert(await page.isHidden('#dashLive'));assert(await page.isEnabled('#dash-refresh'));
  // Une relecture garde les chiffres affichés.
  await page.focus('#dash-refresh');await page.keyboard.press('Enter');await t.waiting('hosts');
  assert(await page.isDisabled('#dash-refresh'));await t.progress('hosts',{status:'',canStop:true,lines:1});
  assert.equal(await t.text('#dashLive'),'1 ligne reçue');assert.equal(digits(await t.text('[data-scope=all] strong')),2844);
  await t.answer('hosts',{ready:true,count:2844,stamp:'31/12/2026 08:00:00'});await t.waiting('apply');await page.evaluate(()=>{const q=natif.take('apply');natif.revision++;natif.reply(q,natif.park())});
  await page.waitForFunction(()=>!document.querySelector('#dash-refresh').disabled);assert(await page.isHidden('#dashLive'));
  await t.end()
 },

 // La pastille dit ce qui filtre et combien il reste. Plus de deux critères : l’effacement les montre d’abord.
 async filtres(browser){
  const t=await ouvrir(browser),{page}=t,liste=()=>page.$$eval('#wxBulle .db-active',l=>l.map(n=>[n.children[0].textContent,n.children[1].textContent]));
  const bulle=name=>page.locator('#wxBulle').getByRole('button',{name,exact:true}),centre=await t.compte("h=>h.site==='Centre'"),deux=await t.compte("h=>h.site==='Centre'&&h.status==='ERROR'");
  assert.equal(await t.pill(),'Filtre inactif');assert(await page.isHidden('#dash-filters b'));assert(await page.isDisabled('#dash-clear'));
  await page.click('#dash-filters');assert.match(await t.text('#wxBulle'),/Aucun filtre/);await page.keyboard.press('Escape');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'dash-filters');
  await page.selectOption('#dash-site','Centre');
  assert.equal(await t.pill(),'Filtre actif : Centre · '+nombre(centre)+' postes');assert.equal(await t.text('#dash-filters b'),'1');assert.equal(await t.count(),centre);
  // Les états se choisissent par leur nom, pas par leur code.
  assert.deepEqual((await page.$$eval('#dash-status option',l=>l.map(o=>o.textContent))).sort(),['Erreur','Inconnu','OK','Tous','À mettre à jour'].sort());
  await page.selectOption('#dash-status','ERROR');assert.equal(await t.count(),deux);
  assert.equal(await t.pill(),'Filtres actifs : Centre, Erreur · '+nombre(deux)+' postes');
  await page.click('#dash-clear');assert.equal(await t.count(),2844,'Deux critères s’effacent sans détour');assert.equal(await t.pill(),'Filtre inactif');
  await page.selectOption('#dash-site','Centre');await page.selectOption('#dash-status','ERROR');await page.fill('#dash-query','PC-LAB-00');
  const trois=await t.compte("h=>h.site==='Centre'&&h.status==='ERROR'&&h.name.includes('PC-LAB-00')");
  assert.equal(await t.count(),trois);assert.equal(await t.pill(),'Filtres actifs : « PC-LAB-00 », Centre et un autre · '+trois+' postes');assert.equal(await t.text('#dash-filters b'),'3');
  await page.click('#dash-clear');assert.equal(await t.text('#wxBulle h2'),'Effacer ces filtres ?');
  assert.deepEqual(await liste(),[['Recherche','« PC-LAB-00 »'],['Site métier','Centre'],['État WAPT','Erreur']]);
  await bulle('Garder').click();assert.equal(await t.count(),trois,'Garder ne change rien');
  await page.click('#dash-clear');await bulle('Retirer le filtre Recherche · « PC-LAB-00 »').click();
  assert.equal(await t.count(),deux);assert.equal((await liste()).length,2);assert.equal(await page.evaluate(()=>document.activeElement.id),'wxBulle');
  await bulle('Tout effacer').click();assert.equal(await t.count(),2844);assert(await page.isHidden('#wxBulle'));assert.equal(await page.evaluate(()=>document.activeElement.id),'dash-filters');
  await t.end()
 },

 // Le groupe coché reste annoncé en haut de l’écran. Chaque morceau se retire, le tout aussi.
 async groupe(browser){
  const t=await ouvrir(browser),{page}=t,cocher=(id,nom)=>page.locator('[data-widget='+id+'] .pa-option').filter({hasText:nom}).locator('input').check();
  const union=await t.compte("h=>h.status==='ERROR'||h.site==='Nord'"),commun=await t.compte("h=>h.status==='ERROR'&&h.site==='Nord'"),erreurs=await t.compte("h=>h.status==='ERROR'");
  assert(await page.isHidden('#dash-groups'));await cocher('status','Erreur');
  assert.match(await t.text('#dash-groups strong'),new RegExp('^Groupe filtrant · '+nombre(erreurs)+' postes$'));assert(await page.isHidden('#dash-groups .db-combine'));
  await cocher('site','Nord');assert.equal(await t.count(),union);assert.equal(await t.pill(),'Filtre actif : 2 groupes cochés · '+nombre(union)+' postes');
  await t.button('Tous','#dash-groups').click();assert.equal(await t.count(),commun);assert.equal(await t.text('#dash-groups strong'),'2 groupes filtrants · '+commun+' postes');
  // Le bandeau ne quitte pas l’écran quand la page défile, et ne cache pas l’en-tête.
  await page.evaluate(()=>{const m=document.querySelector('main');m.scrollTop=m.scrollHeight});
  const [haut,bas,cadre]=await page.evaluate(()=>{const r=document.querySelector('#dash-groups').getBoundingClientRect();return [r.top,r.bottom,document.querySelector('main').getBoundingClientRect().top]});
  assert(haut>=cadre-1&&bas<cadre+90,'Bandeau hors de vue · '+haut);
  // Dans une petite fenêtre, le nom du filtre se raccourcit. Le nombre de postes reste entier.
  const coupes=()=>page.evaluate(()=>{
   const pill=document.querySelector('#dash-filters'),walk=document.createTreeWalker(pill,4),nodes=[];while(walk.nextNode())nodes.push(walk.currentNode);
   const n=nodes.find(n=>/postes?$/.test(n.data)),r=document.createRange();r.setStart(n,n.data.lastIndexOf('·'));r.setEnd(n,n.data.length);
   return Math.round(r.getBoundingClientRect().right-pill.querySelector('b').getBoundingClientRect().left)});
  await t.button('Au moins un','#dash-groups').click();await cocher('status','À mettre à jour');await page.fill('#dash-query','');
  for(const [width,height] of [[1366,768],[900,600]]){await page.setViewportSize({width,height});assert(await coupes()<=0,width+' · nombre de postes coupé dans la pastille')}
  await page.setViewportSize({width:1366,height:900});await t.button('État WAPT · À mettre à jour','#dash-groups').click();await t.button('Tous','#dash-groups').click();
  await t.button('Sites métier · Nord','#dash-groups').click();assert.equal(await t.count(),erreurs);assert(!await page.locator('[data-widget=site] input:checked').count());
  await t.button('Revenir au parc complet','#dash-groups').click();assert.equal(await t.count(),2844);assert(await page.isHidden('#dash-groups'));assert.equal(await page.locator('[data-category]:checked').count(),0);
  // Les critères d’avant le groupe se retrouvent.
  await page.selectOption('#dash-site','Centre');await cocher('status','Erreur');assert(await page.isVisible('#dash-group-resume'));assert.equal(await page.inputValue('#dash-site'),'');
  await page.click('#dash-group-resume');assert.equal(await page.inputValue('#dash-site'),'Centre');assert(await page.isHidden('#dash-groups'));
  // Un nouveau relevé ferme le groupe. Il ne vise plus les mêmes postes.
  await page.click('#dash-clear');await cocher('status','Erreur');await t.relire();assert.equal(await t.count(),0);assert.equal(await t.text('#dash-groups strong'),'Groupe fermé par le nouveau relevé');
  await t.end()
 },

 // Les nombres sous le bandeau ouvrent les changements qu’ils comptent.
 async mouvements(browser){
  const t=await ouvrir(browser),{page}=t,total=await page.evaluate(()=>natif.park().insights.changes.length);
  assert.equal(await t.text('#delta'),'Depuis la dernière lecture 41 postes modifiés 1 poste apparu 1 poste sorti du périmètre');
  for(const kind of ['change','new','missing']){
   const n=digits(await t.text('[data-moved='+kind+']'));await page.click('[data-moved='+kind+']');
   assert.equal(await page.inputValue('#pa-kind'),kind);assert.equal(await t.text('.pa-panel .pa-top strong'),n+(n>1?' changements':' changement')+' sur '+total)
  }
  // Une ligne par transition et par site. Les sommes retombent sur les changements.
  await page.click('[data-moved=change]');
  const lignes=await page.$$eval('.pa-move',l=>l.map(n=>[n.querySelector('summary>span').textContent,n.querySelector('small').textContent,n.querySelector('summary>span:last-child').textContent]));
  const attendu=await page.evaluate(()=>{const {hosts}=natif.park(),m={};for(const h of hosts.filter(h=>h.status==='TO-UPGRADE').slice(0,40))m[h.site||'Non renseigné']=(m[h.site||'Non renseigné']||0)+1;return m});
  const vus=Object.fromEntries(lignes.filter(l=>l[0].startsWith('État WAPT · OK → À mettre à jour')).map(l=>[l[1],l[2]==='Cas unique'?1:digits(l[2])]));
  assert.deepEqual(vus,attendu);assert.deepEqual(lignes.at(-1).slice(1),[await page.evaluate(()=>natif.park().hosts[3].site),'Cas unique']);assert.match(lignes.at(-1)[0],/^Agent · 2\.5\.5\.15697 → .* · PC-LAB-0004$/);
  // « Ouvrir ces postes » mène exactement à ceux de la ligne.
  const ligne=page.locator('.pa-move').first(),n=digits(lignes[0][2]);await ligne.locator('summary').click();await ligne.getByRole('button',{name:'Ouvrir ces '+n+' postes'}).click();
  assert.equal(await t.on(),'Postes');assert.equal(Number(await page.getAttribute('#machineCount','data-count')),n);
  await page.click('nav [data-go=Parc]');
  // Le poste sorti n’a plus de fiche : son nom et son site restent lisibles, rien ne s’ouvre.
  await page.click('[data-moved=missing]');assert.match(await t.text('.pa-move summary'),/^Sorties du périmètre · PC-LAB-9001 Nord Cas unique$/);
  await page.locator('.pa-move summary').click();await page.waitForSelector('.pa-who span');assert.equal(await page.locator('.pa-who button').count(),0);
  await t.features(['moves']);assert(await page.isHidden('#delta'));await t.features([]);
  // Une lecture incomplète ne prouve ni apparition ni sortie. « Aucun changement » serait faux.
  await t.autre(p=>{Object.assign(p.insights,{incomplete:'partial',changes:[]})});const manque='Lecture incomplète : des postes apparus ou sortis peuvent manquer.';
  assert.equal(await t.text('#delta'),'Depuis la dernière lecture : aucun changement parmi les postes lus les deux fois. '+manque);
  assert.match(await t.text('.pa-panel'),new RegExp('identifiants comparables\\. '+manque));
  await t.autre(p=>{p.insights.changes=[{kind:'new',name:p.hosts[1].name,id:p.hosts[1].uuid,fields:[]}]});
  assert.equal(await t.text('#delta'),'Depuis la dernière lecture 1 poste apparu '+manque);assert.match(await t.text('.pa-panel'),new RegExp(manque));
  // Une seule fiche sans nom ni UUID a le même effet. La cause annoncée n’est pas la lecture.
  await t.autre(p=>{Object.assign(p.insights,{incomplete:'nameless',changes:[]})});
  assert.equal(await t.text('#delta'),'Depuis la dernière lecture : aucun changement parmi les postes lus les deux fois. Une fiche n’a ni nom ni UUID sûr : des postes apparus ou sortis peuvent manquer.');
  await t.autre(p=>{delete p.insights.incomplete;p.insights.changes=[]});assert.equal(await t.text('#delta'),'Depuis la dernière lecture : aucun changement');
  await t.end()
 },

 // Ordre des sites, cases d’une carte et agents d’un seul site.
 async cartes(browser){
  const t=await ouvrir(browser),{page}=t,site=page.locator('[data-widget=site]'),noms=()=>site.locator('.pa-name').evaluateAll(l=>l.map(n=>n.firstChild.nextSibling.textContent));
  const parSite=await page.evaluate(()=>{const m={};for(const h of natif.park().hosts){const s=m[h.site||'Non renseigné']||={n:0,e:0};s.n++;s.e+=h.status==='ERROR'}return Object.entries(m).map(([nom,v])=>({nom,...v}))});
  const ordre=f=>parSite.slice().sort((a,b)=>f(a,b)||a.nom.localeCompare(b.nom,'fr',{numeric:true})).slice(0,5).map(v=>v.nom).concat('Autres ('+(parSite.length-5)+')');
  assert.deepEqual(await noms(),ordre((a,b)=>b.n-a.n));
  await site.getByLabel('Trier les sites').selectOption('name');assert.deepEqual(await noms(),ordre(()=>0));
  await site.getByLabel('Trier les sites').selectOption('error');assert.deepEqual(await noms(),ordre((a,b)=>b.e-a.e||b.n-a.n));
  const premier=parSite.slice().sort((a,b)=>b.e-a.e)[0];assert.match(await site.locator('.pa-row').first().innerText(),new RegExp(premier.nom+' · '+premier.e+' en erreur'));
  assert.equal(plain(await site.locator('.pa-key>span').innerText()),'Sur 2 844 postes · Case : filtrer · Nom : ouvrir');
  // Tout cocher puis tout décocher, sans perdre le clavier.
  await site.locator('[data-every=true]').focus();await page.keyboard.press('Enter');
  assert.equal(await site.locator('input:checked').count(),6);assert.equal(await t.count(),2844);assert.equal(await page.evaluate(()=>document.activeElement.dataset.every),'false');
  await page.keyboard.press('Enter');assert.equal(await site.locator('input:checked').count(),0);assert(await page.isHidden('#dash-groups'));
  // Les agents d’un site : le titre le dit, l’ouverture le garde, le filtre du parc ne bouge pas.
  const agent=page.locator('[data-widget=agent]');await agent.getByLabel('Site · Versions de l’agent').selectOption('Nord');
  assert.equal(await agent.locator('h3').textContent(),'Versions de l’agent · Nord');assert.equal(await t.count(),2844);assert.equal(await t.pill(),'Filtre inactif');
  const nord=await t.compte("h=>h.site==='Nord'");assert.match(plain(await agent.locator('.pa-key').innerText()),new RegExp('^Sur '+nombre(nord)+' postes'));
  const version=await agent.locator('.pa-name').first().innerText(),n=await page.evaluate(v=>natif.park().hosts.filter(h=>h.site==='Nord'&&h.version===v).length,version.trim());
  await agent.locator('.pa-row').first().click();assert.equal(Number(await page.getAttribute('#machineCount','data-count')),n);assert.match(await page.inputValue('#machineQuery'),/site:Nord/);
  await page.click('nav [data-go=Parc]');await t.features(['chartPicks','chartCheck']);
  assert.equal(await page.locator('[data-pick],[data-every]').filter({visible:true}).count(),0);assert.equal(await agent.locator('h3').textContent(),'Versions de l’agent','Le réglage coupé ne filtre plus en silence');
  // Une carte à zéro et une carte sans donnée répondent au clic, chacune avec sa raison.
  await t.autre(p=>{for(const h of p.hosts){h.reachable='';if(h.status==='ERROR')h.status='OK'}});
  for(const [id,vu,dit] of [['error','0','En erreur · aucun poste à ouvrir.'],['online','–','Joignables · Donnée absente du relevé WAPT.']]){
   assert.equal(await t.text('[data-scope='+id+'] strong'),vu);await page.click('[data-scope='+id+']');assert.deepEqual([await t.on(),await t.status()],['Parc',dit])
  }
  // Sans état ni version dans tout le relevé, le total des anomalies et le nombre de versions sont inconnus eux aussi.
  assert.match(await t.text('[data-quick=anomaly]'),/^Anomalies \d/);
  await t.autre(p=>{for(const h of p.hosts)h.status=h.version=''});
  assert.deepEqual([await t.text('[data-quick=anomaly]'),await t.text('.db-versions summary strong')],['Anomalies –','Agents WAPT · –']);
  await page.click('[data-quick=anomaly]');assert.deepEqual([await t.on(),await t.status()],['Parc','Anomalies · Donnée absente du relevé WAPT.']);
  await t.end()
 },

 // Six points au plus. Un relevé partiel se voit, se lit et se copie comme tel.
 async courbe(browser){
  const t=await ouvrir(browser),{page}=t,carte=page.locator('[data-widget=history]'),points=carte.locator('.pa-line span'),releves=await page.evaluate(()=>natif.park().insights.history);
  assert.equal(await points.count(),6);assert.deepEqual(await points.locator('b').allTextContents().then(l=>l.map(digits)),releves.slice(-6).map(p=>p.error));
  assert.equal(await carte.locator('[data-partial]').count(),1);assert.match(await points.nth(3).getAttribute('aria-label'),/Partiel : le serveur n’a pas tout envoyé\.$/);assert.match(await points.nth(3).locator('time').textContent(),/partiel$/);
  // La page défile vers le point. L’infobulle reste ouverte.
  await page.evaluate(()=>{document.querySelector('main').scrollTop=0});await points.nth(3).focus();await page.waitForTimeout(150);assert.match(await page.locator('.bu-tip:popover-open').innerText(),/^3 · En erreur\n.*\nPartiel : le serveur n’a pas tout envoyé\.$/);
  assert.match(await t.text('[data-widget=history]'),/−5 entre le premier et le dernier point · six derniers relevés sur 8/);
  await page.click('#pa-copy');const [copie]=await t.calls('Copy'),lignes=copie.text.split('\r\n').map(l=>l.split('\t'));
  assert.equal(lignes.length,9);assert.deepEqual(lignes[0].slice(0,3),['Relevé','Réponse','En erreur']);assert.deepEqual(lignes.slice(1).map(l=>l[1]),releves.map(p=>p.partial?'Partielle':'Complète'));
  assert.deepEqual(lignes.slice(1).map(l=>Number(l[2])),releves.map(p=>p.error));assert(!/PC-LAB|LABO|192\.0\.2/.test(copie.text),'La copie ne porte que des nombres');
  await t.features(['chartCopy']);assert(await page.isHidden('#pa-copy'));
  // La même courbe dans Supervision nomme aussi le relevé partiel, à l’écran et pour le fichier exporté.
  await t.autre(p=>{p.supervision={active:'b1',boards:[{id:'b1',title:'Suivi',slides:[],widgets:['online','error'].map(m=>({id:m,metric:'trend-'+m,title:'Évolution '+m,section:'Suivi',type:'line',size:'wide',filter:'all',limit:12,threshold:null}))}]}});
  await page.click('nav [data-go=Supervision]');const suivi=id=>page.locator('[data-wid='+id+']').innerText().then(plain);
  assert.match(await suivi('error'),/8 relevés de la session · 1 partiel/);assert.equal(await page.locator('[data-wid=error] .sv-entry',{hasText:'partiel'}).count(),1);
  await page.click('nav [data-go=Parc]');
  // Absente du seul dernier relevé, elle garde ses points datés. La valeur d’avant n’est pas celle d’aujourd’hui.
  const lire=()=>carte.locator('.pa-reading').innerText().then(plain);assert.match(await lire(),/^\d+ · En erreur$/);
  await t.autre(p=>{for(const h of p.hosts)h.status='';for(const k of ['error','upgrade'])delete p.insights.history.at(-1)[k]});
  assert.equal(await lire(),'– · En erreur');assert.equal(await points.count(),6);assert.match(await t.text('[data-widget=history]'),/Donnée absente du dernier relevé WAPT\..*six derniers relevés sur 7/);
  await page.click('nav [data-go=Supervision]');assert.match(await suivi('error'),/7 relevés de la session · 1 partiel · absent du dernier/);await page.click('nav [data-go=Parc]');
  // Une mesure absente de tous les relevés n’a pas de courbe. Elle n’est ni nulle, ni « à relire ».
  await t.autre(p=>{for(const h of p.hosts)h.reachable='';for(const v of p.insights.history){delete v.online;delete v.offline}});
  await carte.locator('select').selectOption('online');assert.equal(await points.count(),0);
  assert.match(await t.text('[data-widget=history]'),/Donnée absente du relevé WAPT\./);assert.doesNotMatch(await t.text('[data-widget=history]'),/0 ·|Actualisez/);
  await page.click('nav [data-go=Supervision]');assert.match(await suivi('online'),/Donnée absente du relevé WAPT\./);assert.match(await suivi('error'),/7 relevés/);
  await t.end()
 },

 // Les priorités : d’abord ce qui est joignable, ou d’abord le plus nombreux. Le clavier suffit.
 async priorites(browser){
  const t=await ouvrir(browser),{page}=t;await page.click('#pa-priority');
  const vus=()=>page.$$eval('.pa-task',l=>l.map(n=>({nom:n.querySelector('span').textContent,n:Number(n.querySelector('strong').textContent.replace(/\D/g,'')),joignables:Number(n.querySelector('.pa-reach').textContent.replace(/\D/g,''))})));
  const regles={'Incidents joignables':"h=>(h.status==='ERROR'||h.audit==='ERROR')&&h.reachable==='OK'",'Incidents à recontacter':"h=>(h.status==='ERROR'||h.audit==='ERROR')&&h.reachable!=='OK'",'Mises à jour en attente':"h=>h.status==='TO-UPGRADE'&&h.reachable==='OK'",
   'Contact à vérifier':'h=>!h.contact||Date.now()-Date.parse(h.contact)>30*864e5','Inventaire incomplet':'h=>!h.version||!h.inventory','Audits à vérifier':"h=>h.audit==='ERROR'",'Sites à vérifier':'h=>!!h.siteIssue'};
  const taches=await vus();assert.equal(taches.length,7);
  for(const {nom,n,joignables} of taches){assert.equal(n,await t.compte(regles[nom]),nom);assert.equal(joignables,await t.compte("h=>h.reachable==='OK'&&("+regles[nom]+')(h)'),nom)}
  assert(taches.every((v,i)=>!i||taches[i-1].joignables>=v.joignables));
  // Une ligne qui s’écrit comme une recherche s’ouvre avec elle. Les autres gardent leur nom. On lit
  // le texte transmis : Postes repasse à la liste exacte quand il ne comprend pas encore un critère.
  await page.evaluate(()=>{const {open}=wxPostes;wxPostes.open=q=>{natif.ecrit=q;return open(q)}});
  const ouverte=async nom=>{
   await page.evaluate(()=>{natif.ecrit=null});await page.locator('.pa-task').filter({hasText:nom}).click();
   const vue=await page.evaluate(()=>[natif.ecrit,Number(machineCount.dataset.count),wxPostes.checked(),machineScope.hidden||machineScopeName.textContent]);
   await page.click('nav [data-go=Parc]');assert(vue[3]===true||vue[3]===nom,'Groupe sans nom · '+vue[3]);return vue.slice(0,3)
  };
  const nombreDe=nom=>taches.find(v=>v.nom===nom).n;
  assert.deepEqual(await ouverte('Mises à jour en attente'),['statut:"à mettre à jour" connexion:joignable',nombreDe('Mises à jour en attente'),0]);
  assert.deepEqual(await ouverte('Audits à vérifier'),['audit:erreur',nombreDe('Audits à vérifier'),0]);
  assert.deepEqual(await ouverte('Incidents joignables'),[null,nombreDe('Incidents joignables'),0]);
  await page.selectOption('#dash-site','Nord');const nord=await t.compte("h=>h.site==='Nord'&&h.audit==='ERROR'");
  assert.deepEqual(await ouverte('Audits à vérifier'),['site:Nord audit:erreur',nord,0]);await page.selectOption('#dash-site','');
  await page.selectOption('#pa-rank','count');const autre=await vus();assert(autre.every((v,i)=>!i||autre[i-1].n>=v.n));assert.notDeepEqual(autre,taches);
  await page.click('#pa-charts');
  // Flèches, infobulle puis Entrée : la catégorie s’ouvre dans Postes avec son compte.
  const premier=page.locator('[data-widget=status] .pa-row').first();await premier.focus();await page.keyboard.press('ArrowDown');
  const nom=await page.evaluate(()=>document.activeElement.querySelector('.pa-name').textContent.trim()),n=digits(await page.evaluate(()=>document.activeElement.querySelector('strong').textContent));
  assert.match(await page.locator('.bu-tip:popover-open').innerText(),new RegExp('^'+nom+'\\n.*postes · .* %\\nClic ou Entrée : ouvrir dans Postes$'));
  await page.keyboard.press('End');assert.equal(await page.evaluate(()=>document.activeElement===document.querySelector('[data-widget=status] .pa-option:last-child button')),true);
  await page.keyboard.press('ArrowDown');await page.keyboard.press('ArrowDown');await page.keyboard.press('Enter');
  assert.equal(await t.on(),'Postes');assert.equal(Number(await page.getAttribute('#machineCount','data-count')),n);assert.equal(await page.locator('.bu-tip:popover-open').count(),0);
  // Sans état de connexion dans le relevé, « joignable » est inconnu. Ces lignes ne valent pas zéro.
  await page.click('nav [data-go=Parc]');await t.autre(p=>{for(const h of p.hosts)h.reachable=''});await page.click('#pa-priority');
  const lu=nom=>page.locator('.pa-task').filter({hasText:nom}).evaluate(n=>[n.querySelector('strong').textContent,n.querySelector('.pa-reach').textContent,n.disabled]);
  for(const nom of ['Incidents joignables','Mises à jour en attente'])assert.deepEqual(await lu(nom),['–','Donnée absente du relevé WAPT.',true],nom);
  assert.deepEqual(await lu('Audits à vérifier'),[String(nombreDe('Audits à vérifier')),'Connexion –',false]);
  assert.equal(await page.evaluate(()=>wxMessages.reason([...document.querySelectorAll('.pa-task')].find(n=>/Incidents joignables/.test(n.textContent)))),'Donnée absente du relevé WAPT.');
  await t.end()
 },

 // La Supervision reprend la même ligne et le même bandeau. Présenter ne montre aucun geste d’édition.
 async supervision(browser){
  const t=await ouvrir(browser),{page}=t;
  await page.fill('#dash-query','PC-LAB-00');await page.selectOption('#dash-site','Centre');await page.click('nav [data-go=Supervision]');
  const n=await t.compte("h=>h.site==='Centre'&&h.name.includes('PC-LAB-00')");
  assert.match(await t.text('#Supervision'),new RegExp(n+' sur 2 844 postes · filtre partagé : « PC-LAB-00 », Centre · contact ancien au-delà de 30 jours'));
  // L’effectif en tête ouvre ces postes, avec les filtres partagés écrits dans la recherche.
  await page.evaluate(()=>{const {open}=wxPostes;wxPostes.open=q=>{natif.ecrit=q;return open(q)}});
  await page.locator('.sv-summary button',{hasText:'2 844 postes'}).click();
  assert.deepEqual(await page.evaluate(()=>[natif.ecrit,Number(machineCount.dataset.count),wxPostes.checked()]),['site:Centre PC-LAB-00',n,0]);await page.click('nav [data-go=Supervision]');
  const gestes=()=>page.locator('.sv-card').getByRole('button',{name:/^(Modifier|Retirer)/}).filter({visible:true}).count();
  await page.click('#sv-edit');assert(await gestes()>0);await page.click('#sv-present');await page.waitForSelector('#wxPresentation');
  assert.equal(await gestes(),0,'Un geste d’édition reste sous la présentation');
  // Le nom cherché peut être celui d’une personne. La page présentée et le fichier n’en disent rien.
  assert.doesNotMatch(await page.textContent('#wxPresentation'),/PC-LAB-00/);assert.match(await page.textContent('#wxPresentation'),/une recherche, Centre/);
  await page.locator('#wxPresentation').getByRole('button',{name:'Retour à la supervision'}).click();
  const quitter=page.locator('#wxPresentation').getByRole('button',{name:/sans enregistrer/});if(await quitter.isVisible().catch(()=>false))await quitter.click();
  await page.waitForSelector('#wxPresentation',{state:'detached'});assert(await gestes()>0,'« Personnaliser » revient');assert.equal(await page.getAttribute('#sv-edit','aria-pressed'),'true');
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const only=process.argv.slice(2);
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name)){await run(browser);console.log(name+' OK.')}}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
