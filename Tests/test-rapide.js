'use strict';
// Ctrl + K sur la page assemblée, natif simulé, parc et annuaire fictifs. Verbes, comptes, groupes, paquets,
// sites, réglages, gestes par Tab, boîte vide, oubli. Rien d’autre qu’une lecture demandée ne part d’ici.
const assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const id=n=>'11111111-0000-4000-8000-'+String(n).padStart(12,'0');
const user=(n,name,login,o={})=>({id:id(n),kind:'user',name,display:name,account:'LABO\\'+login,login,title:'',department:'Accueil',mail:'',phones:[],enabled:true,locked:false,unit:'Accueil',...o});
const group=(n,name)=>({id:id(n),kind:'group',name,display:'',account:'',login:name,title:'',department:'',mail:'',phones:[],enabled:null,locked:null,unit:'Groupes'});
const found=(kind,rows,o={})=>({op:'find',kind,near:false,total:rows.length,warning:'',rows,...o});
const locked=user(1,'Camille Exemple','camille.exemple',{locked:true}),free=user(2,'Camille Essai','camille.essai');

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined});
 const open=async(o={})=>{
  const t=await start(browser,{viewport:{width:1366,height:768},...o}),{page}=t;
  t.palette=async()=>{await page.waitForFunction(()=>!locked());await page.keyboard.press('Control+k');assert(await page.isVisible('#searchBox'))};
  t.type=text=>page.fill('#quickInput',text);
  // [titre de la partie, [libellés]] tels qu’ils sont lus à l’écran.
  t.parts=()=>page.evaluate(()=>{const out=[];for(const n of document.querySelectorAll('#quickRows>*')){if(n.tagName==='H3')out.push([n.textContent,[]]);else if(n.tagName==='BUTTON')out.at(-1)[1].push(n.querySelector('span').textContent)}return out});
  t.part=async title=>(await t.parts()).find(p=>p[0]===title)?.[1];
  t.said=()=>page.locator('#quickRows .qk-said').allTextContents();
  t.row=name=>page.locator('#quickRows button').filter({hasText:name}).first();
  // Fermée, la boîte ne garde rien de ce qu’elle montrait.
  t.closed=()=>page.waitForFunction(()=>!document.getElementById('searchBox').open&&!document.getElementById('quickRows').childElementCount&&!document.getElementById('quickInput').value);
  // Tout ce qui est parti vers Rust depuis le démarrage, sans les réponses automatiques du début.
  t.sent=async()=>(await page.evaluate(()=>natif.calls.map(q=>[q.action,q.op||q.form?.op||'',q.text||q.form?.key||q.id||'']))).slice(3);
  await page.evaluate(()=>{natif.calls.splice(3)});
  return t
 };
 try{
  let t=await open(),{page}=t;
  // Boîte vide au premier usage : les outils, sans vue, poste ni recherche inventés.
  await t.palette();assert.deepEqual((await t.parts()).map(p=>p[0]),['Outils']);
  // Un verbe puis un nom : le geste d’abord, puis le poste. Entrée ouvre l’écran avec sa cible.
  // Le contrôle rapide lit aussi le ping : il vient après, jamais avant.
  const pings=['Ping continu · PC-LAB-0003','Contrôle rapide · PC-LAB-0003'];
  await t.type('ping pc-lab-0003');assert.deepEqual((await t.parts())[0],['Gestes',pings]);
  for(const [text,list] of [['PC-LAB-0003 ping',pings],['Pinguer pc-lab-0003',pings.slice(0,1)]]){await t.type(text);assert.deepEqual((await t.parts())[0][1],list,text)}
  await t.shot('Rapide-verbe');
  await page.keyboard.press('Enter');await t.closed();
  assert.equal(await t.on(),'Ping');assert.equal(await page.inputValue('#target'),'pc-lab-0003.wxdemo.local');
  assert.deepEqual(await t.sent(),[],'Le geste ouvre l’écran, il ne lance rien');
  // Un nom partagé par plusieurs postes propose chacun. Aucun n’est choisi.
  await t.palette();await t.type('logiciels pc-lab-000');assert.equal((await t.part('Gestes')).length,6);

  // Comptes : l’annuaire n’est lu qu’à la demande, et la palette reste ouverte.
  await t.type('déverrouiller camille');assert.deepEqual(await t.sent(),[]);
  assert.deepEqual(await t.part('Chercher plus loin'),['Déverrouiller · Chercher « camille » dans l’annuaire']);
  await page.keyboard.press('Enter');assert(await page.isVisible('#searchBox'));
  assert.deepEqual(await t.sent(),[['DirectoryAccount','find','camille']]);assert.match((await t.said()).join(),/Lecture de l’annuaire/);
  await t.answer('find',found('user',[free,locked]));
  assert.deepEqual(await t.part('Gestes'),['Déverrouiller… · Camille Essai','Déverrouiller… · Camille Exemple']);
  // Un geste impossible se voit et dit pourquoi. Entrée passe au premier possible.
  assert(await t.row('Camille Essai').isDisabled());assert.equal(await t.row('Camille Essai').getAttribute('data-why'),'Ce compte n’est pas verrouillé.');
  await t.shot('Rapide-comptes');
  await page.keyboard.press('Enter');await t.closed();
  assert.deepEqual((await t.sent()).slice(1),[['Studio','openObject','user:'+id(1)]],'Le compte se relit avant toute demande');
  await t.answer('openObject',{module:'Annuaire',html:'<p>Fiche</p>',revision:1});assert.deepEqual((await t.sent()).slice(2),[['Studio','accountUnlock','']]);
  const confirm=await page.evaluate(()=>{const q=natif.waiting.find(q=>q.form?.op==='accountUnlock');natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'Studio',token:'jeton-fictif',question:'Déverrouiller Camille Exemple ?',label:'Déverrouiller'}});return q.form.id});
  assert.equal(confirm,id(1));assert(await page.isVisible('#confirmDialog'),'La confirmation reste obligatoire');
  await page.click('#cancelConfirm');await t.answer('accountUnlock',{},{ok:false,error:'Action annulée.',decision:'cancelled'});

  // Une saisie simple cherche partout. Une seule demande lit les comptes, puis les groupes.
  await t.palette();await t.type('accueil');
  assert.deepEqual(await t.part('Chercher plus loin'),['Chercher « accueil » dans l’annuaire','Chercher « accueil » dans le dépôt']);
  await t.row('dans l’annuaire').click();await t.answer('find',found('user',[locked]));
  await t.answer('find',found('group',[group(7,'GG Accueil')],{near:true}));
  assert.deepEqual((await t.sent()).slice(-2).map(x=>x[1]),['find','find']);
  assert.deepEqual([await t.part('Comptes'),await t.part('Groupes')],[['Camille Exemple'],['GG Accueil']]);
  assert.match(await t.row('GG Accueil').innerText(),/Nom proche/);assert.match(await t.row('Camille Exemple').innerText(),/camille\.exemple · Accueil · Verrouillé/);
  // Une réponse arrivée après une autre saisie est écartée.
  await t.type('camille');await t.row('dans l’annuaire').click();await t.waiting('find');await t.type('camill');
  const asked=(await t.calls('find')).length;await t.answer('find',found('user',[locked]));
  assert.equal(await t.part('Comptes'),undefined);assert.equal((await t.calls('find')).length,asked,'La suite d’une lecture abandonnée ne part pas');
  // Un refus se dit, sans se faire passer pour une absence.
  await t.type('groupes ad accueil');assert.deepEqual(await t.part('Chercher plus loin'),['Chercher « accueil » dans l’annuaire']);
  await page.keyboard.press('Enter');assert.equal((await t.calls('find')).at(-1).kind,'group');
  await t.answer('find',{},{ok:false,error:'Compte Windows refusé par l’annuaire. Vérifiez la session et les droits de lecture.'});
  assert.match((await t.said()).join(),/refus|droit/i);assert.doesNotMatch((await t.said()).join(),/Aucun résultat/);

  // Tab : tous les gestes du résultat, dans l’ordre du menu contextuel. Échap y revient.
  await t.type('pc-lab-0009');await page.keyboard.press('Tab');
  const listed=await page.locator('#quickRows button').evaluateAll(l=>l.map(b=>b.querySelector('span').textContent));
  assert.deepEqual(listed.slice(0,-1),await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[8]).map(g=>g.title)));
  assert.equal(listed.at(-1),'Revenir aux résultats');assert.match(await t.text('#quickCount'),/^\d+ gestes$/);
  assert.equal(await page.evaluate(()=>document.activeElement.textContent),listed[0]);await t.shot('Rapide-gestes');
  await page.keyboard.press('Escape');assert(await page.isVisible('#searchBox'));assert.equal(await page.evaluate(()=>document.activeElement.id),'quickInput');
  assert.deepEqual(await t.part('Postes'),['PC-LAB-0009']);
  await t.row('PC-LAB-0009').click({button:'right'});await t.row('Laps').count();assert.match(await t.text('#quickCount'),/gestes$/);
  await page.keyboard.press('Escape');await page.click('#closeSearch');await t.closed();

  // Paquets, sites et réglages.
  await t.palette();await t.type('paquets exemple');await page.keyboard.press('Enter');assert.deepEqual((await t.sent()).at(-1).slice(0,2),['Api','catalog']);
  await t.answer('catalog',{packages:[{name:'exemple-lecteur',version:'2.0-1',description:'Essai'},{name:'exemple-bureau',version:'1.0-1'},{name:'exemple-bureau',version:'1.1-1'},{name:'autre',version:'1'}]});
  assert.deepEqual(await t.part('Paquets'),['exemple-bureau','exemple-lecteur']);assert.match(await t.row('exemple-bureau').innerText(),/2 versions/);
  await page.keyboard.press('Tab');assert.deepEqual(await t.part('exemple-bureau'),['Fiche du paquet','Installations','Versions dans le dépôt','Préparer une installation…']);assert.equal((await t.parts()).at(-1)[1].at(-1),'Revenir aux résultats');
  await t.row('Versions dans le dépôt').click();await t.closed();assert.equal(await t.on(),'Depot');assert.equal(await page.inputValue('#dpSearch'),'exemple-bureau');
  await t.palette();await t.type('sites');assert.deepEqual(await t.part('Sites'),['Centre','Est','Nord']);
  await t.type('centre');await t.row('Centre').click();await t.closed();
  assert.equal(await t.on(),'Postes');assert.equal(await page.inputValue('#machineQuery'),'site:"Centre"');assert.equal(await page.getAttribute('#machineCount','data-count'),'14');
  await t.palette();await t.type('menu contextuel');assert.deepEqual(await t.part('Réglages'),['Menu contextuel (clic droit)']);
  await page.keyboard.press('Enter');await t.closed();assert.equal(await t.on(),'Reglages');
  if(await page.evaluate(()=>natif.waiting.some(q=>q.module==='Reglages')))await t.answer('open',{module:'Reglages',html:'<p>Réglages fictifs</p>',revision:1});
  await page.waitForFunction(()=>document.activeElement.dataset.feature==='context');

  // Boîte vide : les postes vus et les huit dernières recherches, sans doublon, la plus récente devant.
  for(const i of [4,5,6])await page.evaluate(i=>wxSource.open(wxSource.current().hosts[i]),i);
  for(const text of ['pc-lab-0011','pc-lab-0012','pc-lab-0013','pc-lab-0014','pc-lab-0011']){await t.palette();await t.type(text);await page.keyboard.press('Enter')}
  await t.palette();
  assert.deepEqual((await t.part('Postes ouverts')),['PC-LAB-0011','PC-LAB-0014','PC-LAB-0013','PC-LAB-0012','PC-LAB-0007','PC-LAB-0006']);
  const recent=await t.part('Recherches récentes');assert.equal(recent.length,8);assert.deepEqual(recent.slice(0,5),['pc-lab-0011','pc-lab-0014','pc-lab-0013','pc-lab-0012','menu contextuel']);
  await t.shot('Rapide-vide');
  await page.locator('#quickRows h3',{hasText:'Recherches récentes'}).locator('xpath=following-sibling::button[2]').click();
  assert.equal(await page.inputValue('#quickInput'),'pc-lab-0014');assert.deepEqual(await t.part('Postes'),['PC-LAB-0014'],'Une recherche rappelée se relance, elle n’ouvre rien');
  // Un verbe seul vise les postes déjà ouverts, ou demande un nom.
  await t.type('ping');assert.deepEqual(await t.part('Gestes sur les postes ouverts'),['Ping continu','Contrôle rapide'].flatMap(g=>['PC-LAB-0011','PC-LAB-0014','PC-LAB-0013'].map(n=>g+' · '+n)));
  await t.type('déverrouiller');assert.match((await t.said()).join(),/^Déverrouiller · tapez un nom à la suite\.$/);
  await t.type('zorglub');assert.deepEqual(await t.part('Chercher plus loin'),['Chercher « zorglub » dans l’annuaire'],'Le dépôt déjà lu ne se relit pas');
  // Une recherche faite dans l’annuaire se retient, même si rien n’a été ouvert ensuite.
  await page.keyboard.press('Enter');for(const kind of ['user','group'])await t.answer('find',found(kind,[]));
  await page.click('#closeSearch');await t.closed();await t.palette();assert.equal((await t.part('Recherches récentes'))[0],'zorglub');
  await page.keyboard.press('Escape');

  // Le rideau et la déconnexion effacent tout, y compris la réponse de l’annuaire et le dépôt.
  const empty=async()=>{await t.palette();assert.deepEqual((await t.parts()).map(p=>p[0]).filter(x=>x!=='Vues récentes'),['Outils']);await page.keyboard.press('Escape')};
  await page.evaluate(()=>show('Parc'));
  await t.palette();await t.type('centre');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxMask')));await t.closed();await empty();
  await page.evaluate(()=>wxSource.open(wxSource.current().hosts[1]));await t.palette();assert.deepEqual(await t.part('Postes ouverts'),['PC-LAB-0002']);await page.keyboard.press('Escape');
  await page.evaluate(()=>{wxSource.expire();show('Parc')});await empty();
  await t.palette();await t.type('pc-lab-0002');assert.match((await t.said()).join(),/Le parc n’est pas chargé/);assert.equal(await t.part('Postes'),undefined);
  assert.deepEqual(await t.part('Chercher plus loin'),['Chercher « pc-lab-0002 » dans l’annuaire','Charger le parc']);await t.end();

  // Fonctions coupées : ni lecture, ni verbe, ni mémoire. Une vue coupée ne revient pas par un geste.
  t=await open({style:{disabled:['quickAccounts','quickRecent','Ping']}});({page}=t);
  await page.evaluate(()=>{wxSource.open(wxSource.current().hosts[0]);show('Parc')});await t.palette();assert.equal(await t.part('Postes ouverts'),undefined);
  await t.type('camille');assert.deepEqual(await t.part('Chercher plus loin'),['Chercher « camille » dans le dépôt']);
  await t.type('ping pc-lab-0003');assert.deepEqual(await t.part('Gestes'),pings.slice(1),'Le ping coupé ne revient pas');await t.type('pc-lab-0003');await page.keyboard.press('Tab');
  assert(!(await page.locator('#quickRows button span').allTextContents()).includes('Ping continu'));await t.end();
  t=await open({style:{disabled:['quickVerbs']}});({page}=t);
  await t.palette();await t.type('ping pc-lab-0003');assert.equal(await t.part('Gestes'),undefined);
  await t.type('pc-lab-0003');await page.keyboard.press('Tab');assert.deepEqual(await t.part('Postes'),['PC-LAB-0003']);await t.end();

  // Petite fenêtre sombre et grand parc : une frappe reste immédiate.
  t=await open({viewport:{width:900,height:600},theme:'dark',style:{theme:'dark'},count:5000});({page}=t);
  await t.palette();await t.type('ping pc-lab-0');await t.shot('Rapide-petite');
  assert.equal((await t.part('Gestes')).length,12,'Six postes par geste');assert.equal(await t.text('#quickCount'),'12 résultats · Affinez la recherche');await t.type('pc-lab');assert.equal((await t.part('Postes')).length,40);assert.match(await t.text('#quickCount'),/Affinez la recherche/);
  const cost=await page.evaluate(()=>{const n=document.getElementById('quickInput'),from=performance.now();for(let i=0;i<10;i++){n.value='pc-lab-'+i;n.dispatchEvent(new Event('input'))}return (performance.now()-from)/10});
  assert(cost<250,'une frappe coûte '+cost.toFixed(0)+' ms');
  assert.equal(await page.evaluate(()=>{const n=document.getElementById('searchBox');return n.scrollWidth<=n.clientWidth}),true);await t.end();
  console.log('Ctrl + K OK · verbes, comptes, groupes, paquets, sites, réglages, Tab, boîte vide, oubli et fonctions coupées ('+cost.toFixed(0)+' ms par frappe sur 5 000 postes)')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
