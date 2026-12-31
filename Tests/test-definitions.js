'use strict';
// Chaque définition du Tableau de bord est confrontée au nombre affiché. Le parc est construit à
// partir de faits connus (« joignable », « en erreur », « contact absent »), puis traduit en codes
// WAPT. Les règles d’ici lisent les faits, la page lit les codes. Tout est fictif.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures');
const plain=s=>s.replace(/\s+/g,' ').trim(),digits=s=>Number(s.replace(/\D/g,''));
const JOUR=864e5,SEUIL=30;

// Un fait, plusieurs écritures possibles côté serveur.
const FAITS={
 connexion:{oui:['OK',true,1,'connected','oui'],non:['DISCONNECTED',false,0,'unreachable','non'],inconnue:['',null,'?']},
 etat:{ok:['OK'],erreur:['ERROR','failed','install-error'],maj:['TO-UPGRADE','upgrade needed'],autre:['RUNNING'],absent:['']},
 audit:{ok:['OK'],erreur:['ERROR','failure'],alerte:['WARNING'],absent:['']},
 // En jours. Les valeurs entourent le seuil et le lendemain.
 contact:{recent:.2,semaine:3,avant:29.9,apres:30.1,ancien:200,bientot:-.5,futur:-3,absent:null,illisible:'hier'}
};
function parc(){
 const pris=(o,i)=>{const k=Object.keys(o);return k[i%k.length]},un=(l,i)=>l[i%l.length],versions=['2.6.1','2.6.1','2.6.0','2.5.5','2.4.0','2.3.0','2.2.0',''],sites=['Centre','Centre','Nord','Est','Sud','Ouest','Annexe A','Annexe B',''];
 return Array.from({length:900},(_,i)=>{
  const vrai={connexion:pris(FAITS.connexion,i),etat:pris(FAITS.etat,Math.floor(i/3)),audit:pris(FAITS.audit,i*7+Math.floor(i/11)),contact:pris(FAITS.contact,i*5+Math.floor(i/9)),
   inventaire:i%13>0,ecart:un(['','','','','Écart nom / OU','À identifier','Nom incohérent'],i*3)};
  const c=FAITS.contact[vrai.contact],nom=i%97?'PC-LAB-'+String(i+1).padStart(4,'0'):'';
  return {vrai,name:nom,fqdn:nom?nom.toLowerCase()+'.wxdemo.local':'',uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
   site:un(['LABO','LABO-2'],i),businessSite:un(sites,i),siteOrigin:un(['Nom du poste','Nom et OU','Site AD seul'],i),siteIssue:vrai.ecart,serviceCode:un(['7B2','990',''],i),nameSite:un(sites,i+1),ouSite:un(sites,i),
   status:un(FAITS.etat[vrai.etat],i),reachable:un(FAITS.connexion[vrai.connexion],Math.floor(i/3)),audit:un(FAITS.audit[vrai.audit],i),version:un(versions,i*5+Math.floor(i/8)),
   contact:typeof c==='number'?new Date(Date.now()-c*864e5).toISOString():c||'',inventory:vrai.inventaire?new Date().toISOString():'',user:'LABO\\demo'+i,ip:'192.0.2.'+(i%250+1),os:un(['Windows 11','Windows 10'],i),
   model:un(['Portable','Fixe'],i),ou:'OU=Postes,DC=wxdemo,DC=local',relationUsers:[]}
 })
}
// Ce que dit chaque texte, réécrit à partir des faits.
const date=h=>typeof FAITS.contact[h.vrai.contact]==='number'?FAITS.contact[h.vrai.contact]:null,ancien=h=>date(h)!==null&&date(h)>SEUIL,incident=h=>h.vrai.etat==='erreur'||h.vrai.audit==='erreur';
const REGLES={
 total:()=>true,online:h=>h.vrai.connexion==='oui',offline:h=>h.vrai.connexion==='non',unknown:h=>h.vrai.connexion==='inconnue',
 error:h=>h.vrai.etat==='erreur',upgrade:h=>h.vrai.etat==='maj',stale:ancien,
 anomaly:h=>h.vrai.etat==='erreur'||h.vrai.etat==='maj'||ancien(h)||date(h)===null||date(h)<-1
};
const PRIORITES={
 'Incidents joignables':h=>incident(h)&&h.vrai.connexion==='oui','Incidents à recontacter':h=>incident(h)&&h.vrai.connexion!=='oui','Mises à jour en attente':h=>h.vrai.etat==='maj'&&h.vrai.connexion==='oui',
 'Contact à vérifier':h=>date(h)===null||ancien(h),'Inventaire incomplet':h=>!h.vrai.inventaire||!h.version,'Audits à vérifier':h=>h.vrai.audit==='erreur','Sites à vérifier':h=>!!h.vrai.ecart
};
const tranche=h=>{const d=date(h);return d===null?'Sans date':d<0?'Date future':d<=1?'24 h':d<=7?'1 à 7 j':d<=30?'8 à 30 j':d<=90?'31 à 90 j':'> 90 j'},ou=v=>v||'Non renseigné';
const GRAPHIQUES={
 status:h=>({ok:'OK',erreur:'Erreur',maj:'À mettre à jour',autre:'RUNNING',absent:'Inconnu'})[h.vrai.etat],reach:h=>({oui:'Joignable',non:'Hors ligne',inconnue:'Non renseignée'})[h.vrai.connexion],age:tranche,
 site:h=>ou(h.businessSite),rawSite:h=>ou(h.site),siteOrigin:h=>ou(h.siteOrigin),siteIssue:h=>h.vrai.ecart||'Sans écart signalé',serviceCode:h=>ou(h.serviceCode),agent:h=>ou(h.version),
 audit:h=>ou(h.audit),os:h=>ou(h.os),model:h=>ou(h.model),ou:h=>ou(h.ou)
};
const COLONNES={name:'Poste',site:'Site métier',status:'État WAPT',version:'Agent',reachable:'Connexion',contact:'Dernier contact',user:'Utilisateur',ip:'Adresse IP',os:'Système',audit:'Audit',ou:'Unité d’organisation',model:'Modèle',
 inventory:'Inventaire',fqdn:'FQDN',uuid:'UUID',adsite:'Site AD brut',siteName:'Lieu',siteTown:'Ville',serviceCode:'Service',ouSite:'Site OU',siteOrigin:'Origine du site',siteIssue:'Écart de site',nameSite:'Code du nom',
 memory:'Mémoire',disk:'Disque libre',boot:'Dernier démarrage',pending:'Redémarrage Windows Update',build:'Version complète de Windows',support:'Fin de support',age:'Âge estimé',serial:'N° de série',cpu:'Processeur'};

async function ouvrir(browser,charts=['status','agent','site'],change=l=>l){
 const hosts=change(parc()),t=await start(browser,{connect:false,style:{pane:'charts',charts:charts.map(id=>({id,type:'bar'}))}}),{page}=t;
 await page.evaluate(hosts=>{
  const {park}=natif,now=Date.now();
  natif.park=()=>({...park(),hosts,insights:{initial:false,history:[0,1,2].map(i=>({time:now-(2-i)*6e5,total:900,online:300,offline:300,error:170+i,upgrade:180,audit:225})),
   changes:[{kind:'change',name:hosts[3].name,id:hosts[3].uuid,fields:[{label:'État WAPT',before:'OK',after:'Erreur'}]}]}})
 },hosts.map(({vrai,...h})=>h));
 await page.click('#dash-refresh');await page.fill('#apiUser','technicien');await page.fill('#apiPass','essai');await page.click('#apiSubmit');
 await page.waitForFunction(()=>wxSource.current()&&!locked());
 t.hosts=hosts;
 // Ouvre une définition au clavier et rend ses lignes. Le focus revient au bouton.
 t.lire=async titre=>{
  const b=page.getByRole('button',{name:'D’où vient ce chiffre ? '+titre,exact:true}).first();await b.focus();await page.keyboard.press('Enter');
  const dit=await page.evaluate(()=>[...document.querySelectorAll('#wxBulle .bu-list>*')].map(n=>[n.className==='df-name'?'nom':n.tagName,n.textContent.replace(/\s+/g,' ')]));
  assert.equal(plain(await page.textContent('#wxBulle h2')),plain(titre));await page.keyboard.press('Escape');
  assert(await b.evaluate(n=>n===document.activeElement),'Focus perdu · '+titre);
  const out=[];for(const [tag,text] of dit)if(tag==='nom')out.push({nom:text});else{if(!out.length)out.push({nom:titre});if(tag==='DT')out.at(-1).cle=text;else out.at(-1)[out.at(-1).cle]=text}
  return out
 };
 return t
}
const compte=(hosts,f)=>hosts.filter(f).length;
const phrase=s=>{assert.match(s,/^\p{Lu}.{12,}\.$/u,s);assert(!/['—]/.test(s),'Signe à éviter · '+s)};

const scenarios={
 // Les cartes, les compteurs et les priorités : le texte, la règle et le nombre disent la même chose.
 async chiffres(browser){
  const t=await ouvrir(browser),{page,hosts}=t;
  for(const [id,scope,titre] of [['total','all','Total'],['online','online','Joignables'],['offline','offline','Hors ligne'],['error','error','En erreur'],['upgrade','upgrade','À mettre à jour'],['stale','stale','Contact ancien']]){
   const n=compte(hosts,REGLES[id]);assert(n>0&&(id==='total'||n<900),'Parc sans contraste · '+id);
   assert.equal(Number(await page.getAttribute('[data-scope='+scope+'] strong','data-count')),n,titre);
   const [dit]=await t.lire(titre);phrase(dit['Compté']);phrase(dit.Exclu);
   assert.equal(dit['Compté'],plain(await page.evaluate(id=>wxDefinitions.compte(id),id)));assert.equal(dit.Filtres,'Sans effet. Ce chiffre porte sur tout le parc, soit 900 postes.');
   assert.equal(dit.Clic,'Ouvre ces postes dans Postes. Aucun n’est coché.');assert.match(dit.Source,/^Relevé WAPT, dernière lecture à \d\d:\d\d\.$/);
   assert((await page.getAttribute('[data-scope='+scope+']','title')).replace(/\s+/g,' ').startsWith(dit['Compté']),'La carte et l’encadré partagent le même texte')
  }
  // Le clic tient la promesse de l’encadré.
  await page.click('[data-scope=offline]');assert.equal(await t.on(),'Postes');assert.equal(Number(await page.getAttribute('#machineCount','data-count')),compte(hosts,REGLES.offline));
  assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);await page.click('nav [data-go=Parc]');
  for(const id of ['unknown','anomaly'])assert.equal(digits(await t.text('[data-quick='+id+'] b')),compte(hosts,REGLES[id]),id);
  const versions=new Set(hosts.map(h=>h.version).filter(Boolean));assert.equal(await t.text('.db-versions summary strong'),'Agents WAPT · '+versions.size+' versions');
  assert.equal(await page.locator('.db-version-keys button').count(),5);const compteurs=await t.lire('Compteurs du parc');
  assert.deepEqual(compteurs.map(e=>e.nom),['Agents WAPT','Connexion non renseignée','Anomalies','Pour tous']);for(const e of compteurs.slice(0,3)){phrase(e['Compté']);phrase(e.Exclu)}
  await page.click('#pa-priority');const dites=await t.lire('Points à traiter');assert.equal(dites.length,8);
  for(const [nom,regle] of Object.entries(PRIORITES)){
   const ligne=page.locator('.pa-task').filter({hasText:nom});assert.equal(digits(await ligne.locator('strong').innerText()),compte(hosts,regle),nom);
   const texte=dites.find(e=>e.nom===nom)['Compté'];phrase(texte);assert.equal(plain(await ligne.locator('small').first().innerText()),texte)
  }
  await t.end()
 },

 // Les treize répartitions, ligne par ligne, puis sous un filtre et avec un groupe coché.
 async graphiques(browser){
  const t=await ouvrir(browser,[...Object.keys(GRAPHIQUES),'history']),{page,hosts}=t;
  const carte=id=>page.$$eval('[data-widget="'+id+'"] .pa-row',l=>l.map(n=>[n.querySelector('.pa-name').lastChild.textContent.trim(),Number(n.querySelector('strong').textContent.replace(/\D/g,''))]));
  const attendu=(id,list)=>{
   const m=new Map();for(const h of list){const k=GRAPHIQUES[id](h);m.set(k,(m.get(k)||0)+1)}
   const l=[...m].sort((a,b)=>b[1]-a[1]||a[0].localeCompare(b[0],'fr',{numeric:true}));
   return id==='age'||l.length<=6?l:[...l.slice(0,5),['Autres ('+(l.length-5)+')',l.slice(5).reduce((n,e)=>n+e[1],0)]]
  };
  const egal=async(id,list)=>{const tri=l=>l.map(e=>e.join(' = ')).sort();assert.deepEqual(tri(await carte(id)),tri(attendu(id,list)),id)};
  for(const id of Object.keys(GRAPHIQUES)){
   await egal(id,hosts);const [dit]=await t.lire(await page.textContent('[data-widget="'+id+'"] h3'));phrase(dit['Compté']);if(dit.Exclu)phrase(dit.Exclu);
   assert.equal(dit.Filtres,'Aucun. 900 postes.');assert.match(dit.Clic,/La case les garde comme filtre\.$/)
  }
  await page.selectOption('#dash-site','Centre');await page.fill('#dash-query','PC-LAB');
  const reste=hosts.filter(h=>h.businessSite==='Centre'&&h.name);for(const id of ['status','reach','audit'])await egal(id,reste);
  assert.equal((await t.lire('Connexion'))[0].Filtres,'Recherche : « PC-LAB » · Site métier : Centre. '+reste.length+' postes sur 900.');
  await page.locator('[data-widget=reach] input').first().check();const ouvert=await t.lire('Connexion');
  assert.match(ouvert[0].Filtres,/Le groupe coché ne réduit pas les graphiques\.$/);
  // La courbe dit aussi ce que mesure l’indicateur choisi.
  await page.click('#dash-group-all');await page.locator('[data-widget=history] select').selectOption('audit');const courbe=await t.lire('Évolution de la session');
  assert.deepEqual(courbe.map(e=>e.nom),['Courbe','Audits en erreur','Pour tous']);assert.match(courbe[1]['Compté'],/résultat des audits est une erreur/);assert.match(courbe[2].Filtres,/^Sans effet/);
  assert.match((await t.lire('Changements du parc'))[0]['Compté'],/nom, état WAPT, agent, connexion, audit, système, site AD, unité et modèle\.$/);
  await t.end()
 },

 // Un champ absent de tout le relevé est inconnu, pas nul. La définition le dit. Le seuil suit « Jours ».
 async limites(browser){
  const t=await ouvrir(browser,['status'],l=>l.map(h=>({...h,reachable:''}))),{page}=t;
  assert.equal(await t.text('[data-scope=online] strong'),'–');assert.equal((await t.lire('Joignables'))[0].Valeur,'Donnée absente du relevé WAPT.');
  assert.equal((await t.lire('En erreur'))[0].Valeur,undefined);
  await page.fill('#dash-days','90');await page.press('#dash-days','Enter');
  assert.match((await t.lire('Contact ancien'))[0]['Compté'],/plus de 90 jours\./);assert.match(await page.getAttribute('[data-scope=stale]','title'),/plus de 90 jours\./);
  await page.fill('#dash-days','1');await page.press('#dash-days','Enter');assert.match((await t.lire('Contact ancien'))[0]['Compté'],/plus de 1 jour\./);assert.match(await t.text('#dashLine'),/au-delà de 1 jour$/);
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['definitions']}})));
  assert.equal(await page.locator('.df-ask').filter({visible:true}).count(),0);assert(await page.isVisible('[data-scope=online]'));
  await t.end()
 },

 // Les 32 colonnes de Postes. Site métier, Code du nom et Origine du site ne se confondent pas.
 async colonnes(browser){
  const t=await ouvrir(browser),{page}=t,dites=await page.evaluate(l=>Object.fromEntries(l.map(k=>[k,wxDefinitions.colonne(k)])),Object.keys(COLONNES));
  assert.equal(Object.keys(dites).length,32);
  for(const texte of Object.values(dites)){phrase(texte);assert(texte.length<=150,texte)}
  assert.equal(new Set(Object.values(dites)).size,32,'Deux colonnes portent la même définition');
  assert.match(dites.site,/^Lieu retenu/);assert.match(dites.nameSite,/^Code de site lu dans le nom du poste\./);assert.match(dites.siteOrigin,/^Ce qui a décidé du site métier/);assert.match(dites.adsite,/sans correction/);
  assert.equal(await page.evaluate(()=>wxDefinitions.colonne('inconnue')),'');
  // Aucune colonne affichée n’est restée sans définition.
  await page.click('nav [data-go=Postes]');await page.waitForSelector('#machines th');
  const titres=await page.$$eval('#machines thead th',l=>l.map(n=>n.textContent.replace(/[▲▼↑↓]/g,'').trim()).filter(Boolean));assert(titres.length>=8);
  for(const titre of titres)assert(Object.values(COLONNES).includes(titre),'Colonne sans définition · '+titre);
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const only=process.argv.slice(2);
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name)){await run(browser);console.log(name+' OK.')}}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
