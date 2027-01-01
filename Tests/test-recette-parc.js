'use strict';
// Le travail quotidien sur le parc, joué au clic dans la vraie page : connexion,
// lectures, identités douteuses, coupures, envois, droits et réinstallations. Le
// contrôleur Rust livré parle à un serveur WAPT fictif en mémoire. Ce qui est parti,
// et ce qui ne l’est pas, se relit toujours sur ce serveur, jamais seulement à l’écran.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {fenetre,dossier,jouer}=require('./pilote-natif.js');
const allerA=require('./navigation.js');

// Rang d’un poste fictif, son nom et son UUID, comme dans `http/banc/parc.rs`.
const nom=i=>{
 const rang=Math.floor((i-1)/4)+1;
 return 'P990001'+['AA','BB','CC','DD'][(i-1)%4]+['123','210','305','412'][Math.floor((rang-1)/3)%4]+String(rang).padStart(3,'0')
};
const uuid=i=>'00000000-0000-4000-8000-'+String(i).padStart(12,'0');
const LECTURE_SEULE='Lecture seule activée. Rien n’a été envoyé.',PERIME='Relevé périmé. Relisez le parc avant d’agir.';

// Les gestes propres au parc, ajoutés à ceux de toute recette.
async function parc(browser,commun){
 const place=dossier();
 const env={...place.env,WX_PARC:'60',WX_PAGE:'Parc'};
 const s=await fenetre(browser,{...commun,racine:'body',env,contexte:{reducedMotion:'reduce'}});
 const {page,fermer,abandonner}=s,calme=()=>page.waitForFunction(()=>!wxBusy());
 const wapt=(ordre,plus={})=>s.banc({op:'wapt',ordre,...plus});
 return Object.assign(s,{
  wapt,calme,dossier:place.chemin,
  serveur:poste=>wapt('poste',{poste}),
  async vers(id){await allerA(page,id);await calme()},
  // Compte et mot de passe saisis dans la vraie fenêtre de connexion.
  async connexion(compte='pilote',{secret='valeur-fictive',code='',reussie=true}={}){
   const f=page.locator('#apiDialog');
   if(!await f.isVisible())await page.locator('#apiOpen').click();
   await f.waitFor();await calme();
   if(await page.locator('#apiManual').isVisible())await page.locator('#apiManual').click();
   await page.locator('#apiUser').fill(compte);await page.locator('#apiPass').fill(secret);
   if(code)await page.locator('#apiOtp').fill(code);
   await s.apres(()=>page.locator('#apiSubmit').click());
   if(reussie){await f.waitFor({state:'hidden'});await calme()}
  },
  tuile:async cle=>Number((await page.locator('#dashboard .db-metric[data-scope='+cle+'] strong').innerText()).replace(/\D/g,'')),
  lignes:()=>page.locator('#machineTable tbody tr').evaluateAll(l=>l.map(r=>r.cells[1].querySelector('button').textContent)),
  // Retrouver des postes par leur nom, puis cocher tout le résultat.
  async cocher(...rangs){
   await s.vers('Postes');
   if(await page.locator('#machineScope').isVisible())await page.locator('#machineAllHosts').click();
   const vider=page.locator('#machineClear');if(await vider.isVisible())await vider.click();
   await page.locator('#machineQuery').fill(rangs.map(nom).join('|'));
   await page.locator('#machineAll').click();
   assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),String(rangs.length))
  },
  // Préparer un envoi depuis la sélection. La demande reste à confirmer.
  async preparer(action,paquet){
   // Depuis le Suivi, l’action suivante est à un onglet. Depuis Postes, à un bouton.
   const la=await page.evaluate(()=>page);
   if(la==='Operations')await s.vers('deploiement');else if(la!=='deploiement')await page.locator('#machineDeploy').click();
   if(!/wapt-get/.test(await page.locator('#deploiement').innerText()))await s.apres(()=>page.locator('#deploy-check').click());
   await page.locator('[data-deploy-op='+action+']').click();
   if(paquet)await page.locator('#deploy-package').fill(paquet);
   await s.apres(()=>page.locator('#deploy-prepare').click())
  },
  async envoyer(nombre){
   const f=page.locator('#deploy-confirm');
   await f.locator('#deploy-number').fill(String(nombre));
   await s.apres(()=>f.locator('#deploy-send').click())
  },
  // L’envoi d’une étape ouvre le Suivi : un bouton ramène à la campagne.
  async revenir(){await page.waitForFunction(()=>page==='Operations'&&!wxBusy());await page.locator('#deploy-back').click();await calme()},
  // Un panier d’un ou plusieurs paquets sur ces postes, avec un client WAPT vérifié.
  async panier(rangs,paquets,{pilote=1,taille=2}={}){
   await s.cocher(...rangs);await s.vers('Lots');
   await page.locator('#waveMode').selectOption('order');await page.locator('#wavePilot').fill(String(pilote));await page.locator('#waveSize').fill(String(taille));
   await s.verifier(paquets)
  },
  async verifier(paquets=[]){
   await s.vers('deploiement');
   if(!/wapt-get/.test(await page.locator('#deploiement').innerText()))await s.apres(()=>page.locator('#deploy-check').click());
   if(paquets.length){await page.locator('[data-deploy-op=install]').click();await s.apres(()=>page.getByRole('button',{name:'Charger le catalogue'}).click())}
   for(const nom of paquets){await page.locator('#deploy-package').fill(nom);await page.locator('#cart-add').click()}
   await s.vers('Lots')
  },
  simuler:()=>s.apres(()=>page.locator('#cart-simulate').click()),
  async relire(){await s.apres(()=>page.locator('#cart-read').click());await s.calme()},
  // Préparer l’étape, confirmer le nombre, puis constater les postes servis sur le serveur.
  async etape(nombre){
   await s.apres(()=>page.locator('#cart-prepare').click());await s.envoyer(nombre);await s.revenir();
   return (await wapt('journal')).map(j=>j.uuid)
  },
  // Une ligne du contrôle : état, puis verdict et version.
  controle:()=>page.locator('#cart-step tbody tr').evaluateAll(l=>Object.fromEntries(l.map(r=>[r.cells[0].textContent,r.cells[2].textContent+' | '+r.cells[3].innerText.replace(/\s+/g,' ').trim()]))),
  bilan:()=>page.locator('#deploy-outcome .pa-metric').evaluateAll(l=>Object.fromEntries(l.map(n=>[n.querySelector('.caps').textContent,Number(n.querySelector('strong').textContent)]))),
  // Un message envoyé sans passer par les boutons de la page.
  direct:message=>page.evaluate(message=>new Promise(fini=>{
   chrome.webview.addEventListener('message',({data})=>{if(data.action===message.action)fini([data.ok,data.error])});
   chrome.webview.postMessage(message)
  }),message),
  // Le parcours a déjà relevé ses écritures. Le serveur n’a reçu aucune route inconnue.
  async fermer(){
   assert.deepEqual(await wapt('journal'),[],'demande reçue mais non constatée par le parcours');
   assert.deepEqual(await wapt('inconnues'),[]);
   await fermer();place.effacer()
  },
  async abandonner(){await abandonner();place.effacer()}
 })
}

const changer=async(s,compte)=>{await s.page.locator('#apiOpen').click();await s.apres(()=>s.page.locator('#apiLogout').click());await s.connexion(compte)};
const scenarios={
 async lecture(s){
  const {page}=s,total=await s.wapt('compter');
  // Un mot de passe refusé n’ouvre aucune session et laisse la fenêtre ouverte.
  await s.connexion('pilote',{secret:'autre',reussie:false});
  assert.match(await s.lire('#apiMsg'),/HTTP 401. Vérifiez l’identifiant, le mot de passe/);assert.equal(await s.wapt('sessions'),0);
  await s.connexion();
  assert.equal(await s.wapt('sessions'),1);
  const {OK,ERROR,'TO-UPGRADE':retard}=total.statuts;
  assert.equal(OK+ERROR+retard,total.total);
  for(const [cle,n] of Object.entries({all:total.total,online:total.connectes,offline:total.total-total.connectes,error:ERROR,upgrade:retard}))
   assert.equal(await s.tuile(cle),n,cle);
  await s.vue('parc-tableau');
  // Chaque carte ouvre exactement ses postes, avec leur statut du serveur.
  for(const [cle,statut,n] of [['error','ERROR',ERROR],['upgrade','TO-UPGRADE',retard]]){
   await s.vers('Parc');await page.locator('.db-metric[data-scope='+cle+']').click();
   const noms=await s.lignes();assert.equal(noms.length,n);
   for(const nom of noms)assert.equal((await s.serveur(nom)).statut,statut,nom)
  }
  // Un nouveau relevé arrive en deux temps. Des cases cochées pendant la lecture le font attendre.
  await s.wapt('modifier',{poste:nom(1),champs:{host_status:'ERROR'}});
  await s.vers('Parc');await s.banc({op:'retenir'});await page.locator('#dash-refresh').click();
  await page.locator('#dash-postes').click();await page.locator('#machineQuery').fill(nom(1)+'|'+nom(2));await page.locator('#machineAll').click();
  await s.banc({op:'reprendre'});
  await page.waitForFunction(()=>wxSource.staged()?.reason);
  assert.equal((await page.evaluate(()=>wxSource.staged())).reason,'Des postes sont cochés.');
  await allerA(page,'Parc');assert.equal(await s.tuile('error'),ERROR);
  await s.vue('parc-attente');
  await s.apres(()=>page.evaluate(()=>wxSource.reveal()));
  assert.equal(await s.tuile('error'),ERROR+1)
 },

 async fiche(s){
  const {page}=s,ouvrir=async i=>{await s.vers('Postes');await page.locator('#machineQuery').fill(nom(i));await page.locator('#machineTable tbody tr').first().click();await s.calme()};
  const compter=async()=>Number((await s.lire('#hostAppsCount')).match(/(\d+) sur/)[1]);
  await s.connexion();
  // Le modèle, le compte et le site AD manquent à ce poste : un tiret, jamais un zéro.
  await ouvrir(13);
  const fiche=await s.lire('main');
  assert.match(fiche,/Modèle [—–]/i);assert.match(fiche,/Utilisateur [—–]/i);assert.doesNotMatch(fiche,/Site AD [^—–]/i);
  await ouvrir(5);
  const reel=await s.serveur(nom(5));
  await s.apres(()=>page.locator('#hostPackages').click());
  assert.equal(await compter(),reel.paquets.length);
  for(const p of reel.paquets)assert.match(await s.lire('#pkgRows'),new RegExp(p.nom+' .*?'+p.version.replace('.','\\.')));
  await s.apres(()=>page.locator('#hostSoftware').click());
  assert.match(await s.lire('#pkgRows'),/Archiveur démo/);
  await s.vue('parc-fiche');
  // Une liste refusée se dit refusée. Elle ne s’affiche pas vide.
  await s.wapt('panne',{route:'host_data?field=wsusupdates',genre:'refus',msg:'Lecture non autorisée'});
  await s.apres(()=>page.locator('#hostUpdates').click());
  assert.match(await s.statut(),/refus|autoris|impossible/i);
  assert.doesNotMatch(await s.lire('#hostAppsCount'),/Windows Update/);
  await ouvrir(10);await s.apres(()=>page.locator('#hostUpdates').click());
  assert.match(await s.lire('#hostAppsCount'),/2 sur 2/);
  // La file en direct vient de l’agent. Un poste éteint n’en a pas.
  await page.evaluate(()=>wxTracking.open(wxSource.findHost()));
  const suivi=page.locator('#trackDialog');
  await page.waitForFunction(()=>/Agent interrogé/.test(document.querySelector('#trackStamp').textContent)&&!wxBusy());
  assert.match(await s.lire('#trackStamp'),/En cours · 0 En attente · 0 En erreur · 0/);
  await suivi.getByRole('button',{name:'Fermer'}).first().click();
  await ouvrir(3);
  await page.evaluate(()=>wxTracking.open(wxSource.findHost()));
  await page.waitForFunction(()=>/File en direct inaccessible/.test(document.querySelector('#trackStamp').textContent)&&!wxBusy());
  assert.match(await s.lire('#trackStamp'),/Dernier relevé du serveur/);
  await s.vue('parc-file-muette');
  await suivi.getByRole('button',{name:'Fermer'}).first().click()
 },

 // Un logiciel, une règle, un correctif et une valeur d’audit sur tout le parc, lus par le vrai contrôleur.
 async logiciels(s){
  const {page}=s,volet=k=>page.locator('#Applications [data-tab='+k+']').click();
  for(const i of [10,20])await s.wapt('modifier',{poste:nom(i),champs:{wapt_status:{pending_reboot_reasons:['Windows Update: 1']}}});
  await s.connexion();await s.vers('Applications');
  await page.locator('#lgSoftware').fill('archiveur');await s.apres(()=>page.locator('#lgFind').click());await s.calme();
  // Un poste sur quatre garde l’ancienne version. Le poste 40 n’a pas d’identité sûre.
  assert.match(await s.lire('#lgPrepare'),/Préparer un lot · 14 en retard/);await s.vue('parc-logiciel');
  await page.locator('#lgPrepare').click();assert.equal((await s.lignes()).length,14);
  assert((await s.lignes()).includes(nom(4)));
  await s.vers('Applications');await volet('updates');
  await page.locator('#lgUpdate').fill('5099001');await s.apres(()=>page.locator('#lgUpdateFind').click());await s.calme();
  assert.match(await s.lire('#lgUpdateActions'),/Installé · 43 Manquant · 11 Redémarrage attendu · 2 Inconnu · 6/);await s.vue('parc-correctif');
  await page.locator('#lgUpdateActions [data-state=missing]').click();assert.equal((await s.lignes()).length,11);
  // Un refus se dit, et le résultat d’avant garde son nom.
  await s.vers('Applications');await volet('software');await s.wapt('panne',{route:'normalization_filter',genre:'code',code:403});
  await page.locator('#lgSoftware').fill('lecteur');await s.apres(()=>page.locator('#lgFind').click());await s.calme();
  assert.match(await s.lire('#lgFindNote'),/\(403\).*Toujours affiché : « archiveur »/);
  // Le poste 23 n’a jamais envoyé d’inventaire : ses valeurs restent vides.
  await s.cocher(1,23);await s.vers('Applications');await volet('audit');
  await s.apres(()=>page.locator('#lgAuditRead').click());await s.calme();
  assert.match(await s.lire('#lgAuditNote'),/^2 postes lus/);assert.match(await s.lire('#Applications'),new RegExp(nom(1)));await s.vue('parc-audit')
 },

 async identites(s){
  const {page}=s,douteux=[37,38,39,40];
  await s.connexion();
  await s.vers('Postes');
  await page.locator('#machineQuery').fill(douteux.map(nom).join('|'));
  // Visibles et comptés, chacun avec sa raison.
  assert.equal((await s.lignes()).length,4);
  assert.deepEqual(await page.locator('#machineTable tbody tr').evaluateAll(l=>l.map(r=>r.dataset.uuidIssue).sort()),['invalid','missing','shared','shared']);
  assert.match(await s.lire('#machines .note.warning'),/4 fiches avec UUID à vérifier.*manquant · 1.*partagé · 2.*invalide · 1/);
  await s.vers('Parc');assert.equal(await s.tuile('all'),60);
  await s.cocher(...douteux);
  await s.vue('parc-identites');
  // Aucune demande ne part vers eux, depuis l’écran ou par un message direct.
  await page.locator('#machineDeploy').click();
  await s.apres(()=>page.locator('#deploy-check').click());
  await page.locator('[data-deploy-op=audit]').click();
  await s.apres(()=>page.locator('#deploy-prepare').click());
  assert.match(await s.lire('#deploiement'),/Un UUID WAPT complet est requis pour chaque poste\./);
  assert.equal(await page.locator('#deploy-confirm').isVisible(),false);
  const ids=await page.evaluate(()=>wxSource.current().hosts.filter(h=>h.uuidIssue).map(h=>h.uuid));
  assert.equal(ids.length,4);
  for(const id of ids){
   const [ok,texte]=await s.direct({action:'Admin',op:'Deploy',operation:'audit',package:'',uuids:[id]});
   assert.equal(ok,false,id);assert.ok(texte,id)
  }
  assert.deepEqual(await s.wapt('journal'),[])
 },

 async expiration(s){
  const {page}=s;
  await s.connexion();
  await s.cocher(1,2,4);
  const avant=await s.lignes();
  // La session finit pendant une lecture. Le relevé et les cases restent à l’écran.
  await s.wapt('expirer');
  await s.apres(()=>page.locator('#machineRefresh').click());
  await page.locator('#wxCoupure').waitFor();
  assert.match(await s.lire('#wxCoupure'),/Relevé périmé.*Les modifications attendent une relecture/);
  assert.deepEqual(await s.lignes(),avant);
  assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'3');
  await s.vue('parc-expiration');
  const [ok,refus]=await s.direct({action:'Admin',op:'Deploy',operation:'audit',package:'',uuids:[uuid(1)]});
  assert.equal(ok,false);assert.match(refus,/Relevé périmé|Reconnectez/);
  // Le même compte retrouve son écran. Un clic recoche ses postes.
  await page.locator('#wxCoupure').getByRole('button',{name:'Se reconnecter'}).click();
  await s.connexion();
  assert.equal(await page.locator('#wxCoupure').count(),0);
  assert.equal(await page.evaluate(()=>page),'Postes');
  await page.locator('#wxRetour').getByRole('button',{name:'Recocher les 3'}).click();
  assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'3');
  assert.deepEqual(await s.wapt('journal'),[])
 },

 async perime(s){
  const {page}=s;
  await s.connexion();
  await s.cocher(1,2);
  await s.wapt('panne',{route:'hosts',genre:'code',code:503});
  await s.apres(()=>page.locator('#machineRefresh').click());
  await page.locator('#wxCoupure').waitFor();
  await page.locator('#machineDeploy').click();
  await s.apres(()=>page.locator('#deploy-check').click());
  const bouton=page.locator('#deploy-prepare');await page.locator('[data-deploy-op=audit]').click();
  assert.deepEqual([await bouton.getAttribute('aria-disabled'),await bouton.getAttribute('title')],['true',PERIME]);
  // Le refus vient aussi de Rust, pour un message qui contourne ce bouton.
  assert.deepEqual(await s.direct({action:'Admin',op:'Deploy',operation:'audit',package:'',uuids:[uuid(1)]}),[false,PERIME]);
  assert.deepEqual(await s.wapt('journal'),[]);
  await s.vue('parc-perime');
  await s.apres(()=>page.locator('#wxCoupure').getByRole('button',{name:'Relire'}).click());
  await page.waitForFunction(()=>!wxSource.staged()&&!document.querySelector('#wxCoupure'));
  await s.cocher(1,2);
  await s.preparer('audit');await s.envoyer(2);
  assert.deepEqual((await s.wapt('journal')).map(j=>[j.action,j.uuid]),[1,2].map(i=>['trigger_host_audit',uuid(i)]))
 },

 async lectureSeule(s){
  const {page}=s;
  await s.connexion();
  await s.cocher(1);
  await s.preparer('install','demo-agenda');
  assert.equal(await page.locator('#deploy-confirm').isVisible(),true);
  await page.locator('#deploy-confirm').getByRole('button',{name:'Annuler'}).click();
  await page.locator('#wxReadOnly').click();await page.locator('#wxReadOnlyBar').waitFor();await s.calme();
  const cible={uuids:[uuid(1)]};
  for(const [op,champs] of [['Deploy',{operation:'install',package:'demo-agenda',...cible}],['DeployConfirm',{token:'x',answer:'x'}],['CampaignPrepare',{}],
   ['PermissionsApply',{token:'x',answer:'lecteur'}],['ImagingConfirm',{...cible,token:'x',answer:'x'}]])
   assert.deepEqual(await s.direct({action:'Admin',op,...champs}),[false,LECTURE_SEULE],op);
  await s.vue('parc-lecture-seule');
  // Les lectures continuent. Le serveur n’a reçu aucune demande.
  await s.vers('Postes');await s.apres(()=>page.locator('#machineRefresh').click());
  assert.deepEqual(await s.wapt('journal'),[])
 },

 async installation(s){
  const {page}=s,confirmation=page.locator('#deploy-confirm');
  await s.connexion();
  await s.wapt('echec',{poste:nom(2),paquet:'demo-agenda'});
  await s.cocher(1,2);
  await s.preparer('install','demo-agenda');
  // La question nomme le paquet et les deux postes. Annuler n’envoie rien.
  const question=await confirmation.innerText();
  assert.match(question,/demo-agenda/);for(const i of [1,2])assert.ok(question.includes(nom(i).toLowerCase())||question.includes(nom(i)));
  assert.equal(await confirmation.locator('#deploy-send').isDisabled(),true);
  await s.vue('parc-confirmation');
  await confirmation.getByRole('button',{name:'Annuler'}).click();
  assert.deepEqual(await s.wapt('journal'),[]);
  await s.apres(()=>page.locator('#deploy-prepare').click());
  await s.envoyer(2);
  assert.deepEqual(await s.bilan(),{'Acceptées':2,'Échecs':0,'À vérifier':0,'Non envoyées':0});
  const envois=await s.wapt('journal');
  assert.deepEqual(envois.map(j=>[j.action,j.paquet,j.uuid,j.refus]),[1,2].map(i=>['trigger_install_packages','demo-agenda',uuid(i),false]));
  // Acceptée ne veut pas dire installée. La file le dit, puis change avec l’agent.
  const suivre=async()=>{await page.evaluate(i=>wxTracking.open(wxSource.current().hosts.filter(h=>h.uuid===i).map(h=>({...h,package:'demo-agenda'}))),uuid(1));
   await page.waitForFunction(()=>/Agent interrogé/.test(document.querySelector('#trackStamp').textContent)&&!wxBusy());
   const texte=await s.lire('#trackStamp');await page.locator('#trackClose').click();
   // Une tâche en cours demande un accord avant de quitter son suivi.
   if(/En cours · 1/.test(texte))await page.locator('#approve').click();
   await page.locator('#trackDialog').waitFor({state:'hidden'});return texte};
  assert.match(await suivre(),/En cours · 0 En attente · 1/);
  await s.wapt('taches',{etape:'demarrer'});
  assert.match(await suivre(),/En cours · 1 En attente · 0/);
  assert.equal(await s.wapt('taches',{etape:'finir'}),2);
  assert.match(await suivre(),/En cours · 0 En attente · 0 En erreur · 0 Terminées · 1/);
  // Relire les états lève l’attente du poste réussi et garde celle de l’échec.
  await s.apres(()=>page.locator('#sends-read').click());
  assert.match(await s.lire('#sends-card'),new RegExp('1 poste à vérifier sur 2.*'+nom(2)));
  await s.vue('parc-installation');
  const etat=async i=>(await s.serveur(nom(i))).paquets.find(p=>p.nom==='demo-agenda').etat;
  assert.deepEqual([await etat(1),await etat(2)],['OK','ERROR'])
 },

 // Une version récente posée par erreur : la retirer du dépôt, désinstaller, puis réinstaller la version d’avant.
 async retour(s){
  const {page}=s,ask=page.locator('#dpAsk'),nomPaquet='demo-agenda';
  await s.connexion();
  const poser=async()=>{await s.cocher(1);await s.preparer('install',nomPaquet);await s.envoyer(1);await s.wapt('taches',{etape:'finir'});await s.apres(()=>page.locator('#sends-read').click());await s.calme()};
  const etat=async()=>(await s.serveur(nom(1))).paquets.find(p=>p.nom===nomPaquet)?.version;
  await poser();assert.equal(await etat(),'3.4-1');
  await s.wapt('publier',{nom:nomPaquet,version:'3.6-1',champs:{architecture:'x64'}});
  await poser();assert.equal(await etat(),'3.6-1');
  await s.wapt('journal');
  await s.vers('Depot');await s.apres(()=>page.locator('#dpCheck').click());await s.calme();
  assert.match(await s.lire('#dpFilters'),/Tous · 9 Prêt · 9/);assert.match(await s.lire('#dpViews'),/Signataires · 1/);
  await s.vue('parc-depot-controle');
  // L’envoi vérifié mène à la fiche du paquet, sans rien envoyer.
  await s.vers('Operations');assert.match(await s.lire('#sends-card'),/Installation vérifiée · demo-agenda/);
  await s.apres(()=>page.locator('#sends-card').getByRole('button',{name:'Revenir à la version d’avant…'}).click());await s.calme();
  const ligne=page.locator('#dpBackPart tbody tr:not([aria-hidden])').first(),lire=()=>s.lire(ligne);
  const preparer=async bouton=>{await ligne.locator('input').check();await s.apres(()=>page.locator(bouton).click());await ask.waitFor()};
  const accepter=async()=>{await page.locator('#dpAskCount').fill('1');await s.apres(()=>page.locator('#dpAskGo').click());await s.calme()};
  const relire=async()=>{await s.apres(()=>page.locator('#dpBackRead').click());await s.calme()};
  assert.match(await lire(),/3\.4-1 3\.6-1/);
  // Tant que la 3.6-1 est au dépôt, WAPT la remettrait : aucun pas n’est offert, avec sa cause.
  assert.equal(await ligne.locator('input').isDisabled(),true);assert.match(await lire(),/La version 3\.6-1 est encore au dépôt/);
  await s.wapt('retirer',{nom:nomPaquet,version:'3.6-1'});await relire();
  await preparer('#dpBackRemove');
  const question=await s.lire(ask);for(const mot of [nom(1),'3.6-1','3.4-1','Désinstallé'])assert(question.toLowerCase().includes(mot.toLowerCase()),mot);
  await s.vue('parc-retour');
  await ask.getByRole('button',{name:'Annuler'}).click();assert.deepEqual(await s.wapt('journal'),[]);
  await preparer('#dpBackRemove');await accepter();
  assert.deepEqual((await s.wapt('journal')).map(j=>[j.action,j.paquet,j.uuid]),[['trigger_remove_packages',nomPaquet,uuid(1)]]);
  // Acceptée ne veut pas dire désinstallée.
  await relire();assert.match(await lire(),/Toujours présent/);
  await s.wapt('taches',{etape:'finir'});await relire();
  assert.equal(await etat(),undefined);assert.match(await lire(),/Retiré et vérifié/);
  await preparer('#dpBackInstall');await accepter();
  await s.wapt('taches',{etape:'finir'});await relire();
  assert.equal(await etat(),'3.4-1');assert.match(await lire(),/Version d’avant vérifiée/);
  assert.deepEqual((await s.wapt('journal')).map(j=>[j.action,j.paquet]),[['trigger_install_packages',nomPaquet]]);
  await s.vue('parc-retour-fini')
 },

 async incertain(s){
  const {page}=s;
  await s.connexion();
  await s.cocher(1,2);
  // Le serveur reçoit la première demande et sa réponse se perd.
  await s.wapt('panne',{route:'trigger-action',genre:'perdue'});
  await s.preparer('install','demo-agenda');await s.envoyer(2);
  // La file du poste, lue une fois, montre la tâche : la demande est dite reçue, jamais renvoyée.
  await page.locator('#deploy-outcome').getByText('Reçue par le poste',{exact:true}).first().waitFor();await s.calme();
  assert.deepEqual(await s.bilan(),{'Acceptées':0,'Reçues par le poste':1,'Échecs':0,'À vérifier':0,'Non envoyées':1});
  assert.deepEqual((await s.wapt('journal')).map(j=>j.uuid),[uuid(1)]);
  await s.vue('parc-incertain');
  // La même demande est refusée tant que personne n’a relu l’état du poste.
  await s.preparer('install','demo-agenda');
  assert.match(await s.lire('#deploiement'),/attend une relecture.*Rien n’a été envoyé/);
  assert.equal(await page.locator('#deploy-confirm').isVisible(),false);
  await s.wapt('taches',{etape:'finir'});
  // Le refus porte son propre bouton : pas besoin d’ouvrir le Suivi pour relire.
  await s.apres(()=>page.locator('#deploy-read').click());
  assert.deepEqual(await s.wapt('journal'),[]);
  assert.equal((await s.serveur(nom(1))).paquets.find(p=>p.nom==='demo-agenda').etat,'OK');
  // Vérifié sur le serveur : le second poste peut partir seul.
  await s.cocher(2);
  await s.preparer('install','demo-agenda');await s.envoyer(1);
  assert.deepEqual((await s.wapt('journal')).map(j=>j.uuid),[uuid(2)])
 },

 async refus(s){
  await s.connexion();
  await s.cocher(1,2);
  await s.wapt('signataire',{compte:'lecteur'});
  await s.preparer('install','demo-agenda');await s.envoyer(2);
  assert.deepEqual(await s.bilan(),{'Acceptées':0,'Échecs':1,'À vérifier':0,'Non envoyées':1});
  assert.match(await s.lire('#deploy-outcome'),/Vérifiez la session WAPT, les ACL, les certificats et l’accès à la clé de signature\./);
  await s.vue('parc-refus');
  assert.deepEqual((await s.wapt('journal')).map(j=>j.refus),[true]);
  assert.equal((await s.serveur(nom(1))).file.pending.length,0)
 },

 // Un seul contrôle avant l’envoi. Le dépôt bouge entre la préparation et la confirmation : la demande se ferme, rien ne part.
 async catalogue(s){
  const {page}=s,ecran=page.locator('#deploiement'),question=page.locator('#deploy-confirm');
  await s.connexion();await s.cocher(1,7);await s.preparer('install','demo-bureau');await question.waitFor();
  assert.match(await s.lire(question.locator('#avRepo')),/demo-bureau · version 7\.6-2.*demo-polices 1\.0-1/);
  await s.wapt('publier',{nom:'demo-bureau',version:'7.7-1',champs:{depends:'demo-absent'}});await s.envoyer(2);await s.calme();
  assert.match(await s.lire(ecran),/rien n’a été envoyé\. Le paquet ou ses dépendances ont changé au dépôt/);assert.deepEqual(await s.wapt('journal'),[]);
  assert.equal(await page.locator('#avant [data-check=repo]').getAttribute('data-state'),'unknown');
  // La nouvelle préparation montre la version du jour et la dépendance absente, sans bloquer.
  await s.apres(()=>page.locator('#deploy-prepare').click());await question.waitFor();
  assert.match(await s.lire(question.locator('#avRepo')),/version 7\.7-1.*demo-absent/);
  await page.keyboard.press('Escape');await s.calme();
  assert.match(await s.lire(page.locator('#avant [data-check=depends]')),/À vérifier/i);await s.vue('parc-controle');
  // Un poste mis de côté n’entre plus dans l’envoi, et Rust refuse aussi une demande directe.
  await s.vers('Lots');await page.locator('#avWhy summary').click();await page.getByRole('button',{name:'Mettre de côté… · '+nom(7)}).click();
  await page.locator('#avAsideWhy').fill('Poste de démonstration');await s.apres(()=>page.locator('#avAsideGo').click());await s.calme();
  const refus=await s.direct({action:'Admin',op:'Deploy',operation:'audit',uuids:[uuid(1),uuid(7)]});
  assert.match(JSON.stringify(refus),/est mis de côté pour la session : Poste de démonstration/);
  await s.vers('deploiement');await s.preparer('install','demo-polices');await question.waitFor();await s.envoyer(1);await s.calme();
  assert.deepEqual((await s.wapt('journal')).map(j=>j.uuid),[uuid(1)])
 },
 async campagne(s){
  const {page}=s,panier=page.locator('#cart'),lot=[1,2,7,4];
  const envoyees=async()=>(await s.wapt('journal')).map(j=>j.uuid);
  const relire=()=>s.apres(()=>page.locator('#cart-read').click());
  const bloquee=async()=>/Passage à la suite bloqué/.test(await panier.innerText())&&!await page.locator('#cart-prepare').isVisible();
  const etats=()=>page.locator('#cart-step tbody tr').evaluateAll(l=>Object.fromEntries(l.map(r=>[r.cells[0].textContent,r.cells[2].textContent])));
  const attendus=(...paires)=>Object.fromEntries(paires.map(([i,etat])=>[nom(i),etat]));
  const simuler=async()=>{
   await s.cocher(...lot);await s.vers('Lots');
   await page.locator('#waveMode').selectOption('order');await page.locator('#wavePilot').fill('1');await page.locator('#waveSize').fill('2');
   await page.locator('#cart-more').click();
   await s.apres(()=>page.locator('#deploy-check').click());
   await s.apres(()=>page.getByRole('button',{name:'Charger le catalogue'}).click());
   await page.locator('#deploy-package').fill('demo-polices');await page.locator('#cart-add').click();
   await s.apres(()=>page.locator('#cart-simulate').click());
   assert.match(await panier.innerText(),/4 \/ 4\s+vagues\s+3/i);
   await relire()
  };
  await s.connexion();
  await simuler();
  // Le pilote part seul. La suite attend la version lue sur ce poste.
  assert.deepEqual(await etats(),attendus([1,'Sans preuve de présence']));
  await s.apres(()=>page.locator('#cart-prepare').click());await s.envoyer(1);
  assert.deepEqual(await envoyees(),[uuid(1)]);await s.revenir();
  await relire();
  assert.deepEqual(await etats(),attendus([1,'Acceptée, à vérifier']));assert.equal(await bloquee(),true);
  await s.vue('parc-campagne');
  await s.wapt('taches',{etape:'finir'});await relire();await relire();
  assert.deepEqual(await etats(),attendus([2,'Sans preuve de présence'],[7,'Sans preuve de présence']));
  // Arrêt demandé pendant le premier envoi de la vague : le second poste n’a rien reçu.
  await s.wapt('panne',{route:'trigger-action',genre:'lente',ms:15000});
  await s.apres(()=>page.locator('#cart-prepare').click());
  await page.locator('#deploy-number').fill('2');await page.locator('#deploy-send').click();
  await page.waitForFunction(()=>/Tentative d’envoi/.test(document.querySelector('#deploiement').textContent));
  await s.apres(()=>page.locator('#stop').click());
  assert.deepEqual(await envoyees(),[uuid(2)]);await s.revenir();
  assert.deepEqual(await etats(),attendus([2,'Issue inconnue'],[7,'Non envoyée']));assert.equal(await bloquee(),true);
  await s.vue('parc-campagne-arret');
  // Console fermée puis rouverte. La tâche se retrouve dans la file du poste : la demande est
  // arrivée, l’installation reste à prouver et rien ne repart.
  await s.banc({op:'rouvrir'});await s.ouvrir();await s.connexion();
  await simuler();await relire();
  assert.match(await panier.innerText(),/Une tâche retrouvée dans la file du poste/);
  assert.deepEqual(await etats(),attendus([2,'Acceptée, à vérifier'],[7,'Sans preuve de présence']));assert.equal(await bloquee(),true);
  await s.wapt('taches',{etape:'finir'});await relire();
  assert.deepEqual(await etats(),attendus([2,'Version conforme'],[7,'Sans preuve de présence']));
  // Un échec sur l’agent retient la dernière vague.
  await s.wapt('echec',{poste:nom(7),paquet:'demo-polices'});
  await s.apres(()=>page.locator('#cart-prepare').click());await s.envoyer(1);await s.revenir();
  await s.wapt('taches',{etape:'finir'});await relire();
  assert.deepEqual(await etats(),attendus([2,'Version conforme'],[7,'Échec']));assert.equal(await bloquee(),true);
  assert.deepEqual(await envoyees(),[uuid(7)]);
  assert.equal((await s.serveur(nom(4))).file.pending.length,0)
 },

 // Une campagne gardée avant tout envoi, puis au milieu. Fermer la console n’envoie rien et ne perd rien.
 async reprise(s){
  const {page}=s,bandeau=page.locator('#cart-kept'),lot=[1,2,7,4],rouvrir=async()=>{await s.banc({op:'rouvrir'});await s.ouvrir();await s.connexion();await s.vers('Lots')};
  await s.connexion();assert.equal(await bandeau.isVisible(),false);
  await s.panier(lot,['demo-polices']);await s.simuler();
  await s.apres(()=>page.locator('#cart-keep').click());
  assert.match(await s.lire('#cart'),/Campagne gardée sur ce PC/);assert.equal(await page.locator('#cart-keep').isVisible(),false);
  // Rien en clair sur le disque : ni nom, ni UUID, ni paquet.
  const lus=fs.readdirSync(s.dossier,{recursive:true,withFileTypes:true}).filter(f=>f.isFile()).map(f=>fs.readFileSync(path.join(f.parentPath||f.path,f.name),'latin1')).join('\n');
  for(const mot of [nom(1),uuid(1)])assert.equal(lus.includes(mot),false,mot);
  await rouvrir();
  assert.match(await s.lire(bandeau),/4 postes · demo-polices · pas encore commencée/);
  await s.vue('campagne-gardee');
  assert.deepEqual(await s.wapt('journal'),[]);
  // Reprise : même périmètre, même étape, et toujours une confirmation.
  const reprendre=async()=>{await s.apres(()=>page.locator('#cart-resume').click());await page.waitForFunction(()=>!wxBusy()&&document.querySelector('#cart-step')?.childElementCount);await s.calme()};
  await reprendre();
  assert.match(await s.lire('#cart'),/Campagne reprise, rien n’a changé/);assert.equal(await bandeau.isVisible(),false);
  assert.equal(await page.locator('#waveSize').inputValue(),'2');
  assert.deepEqual(await s.wapt('journal'),[]);
  await s.verifier();await s.relire();
  assert.deepEqual(await s.etape(1),[uuid(1)]);
  await s.wapt('taches',{etape:'finir'});await s.relire();
  assert.match(await s.lire('#cart-step'),/Vague 1 · demo-polices/);
  // Avancement gardé à chaque relecture : la reprise revient à la vague 1, relue dans WAPT.
  await rouvrir();
  assert.match(await s.lire(bandeau),/arrêtée à Vague 1, paquet 1 sur 1, 1 sur 4 versions relues/);
  await reprendre();await page.waitForFunction(()=>/Vague 1 · demo-polices/.test(document.querySelector('#cart-step')?.textContent));await s.calme();
  await s.apres(()=>page.locator('#cart-close').click());
  // Un poste renommé et un poste parti du relevé sortent du lot. La campagne recommence, les reçus restent.
  await s.wapt('modifier',{poste:nom(7),champs:{computer_name:'P990001CC999999',computer_fqdn:'p990001cc999999.exemple.invalid'}});
  await rouvrir();await reprendre();
  const dit=await s.lire('#cart');
  assert.match(dit,/La campagne recommence à la première étape, les reçus sont conservés/);
  assert.match(dit,new RegExp('Un poste est sorti du lot : '+nom(7)+' \\(renommé\\)'));
  assert.match(dit,/3 \/ 3/);
  await s.vue('campagne-changee');
  await s.apres(()=>page.locator('#cart-close').click());
  // Effacer demande un accord et vaut pour la session suivante.
  await page.locator('#cart-forget').click();await s.apres(()=>page.locator('#approve').click());
  assert.equal(await bandeau.isVisible(),false);
  await rouvrir();assert.equal(await bandeau.isVisible(),false);
  assert.deepEqual(await s.wapt('journal'),[])
 },

 // Un échec survenu console fermée se reconnaît, se reprend, et une campagne gardée ne s’écrase pas en silence.
 async fermee(s){
  const {page}=s,bandeau=page.locator('#cart-kept');
  await s.connexion();await s.panier([1,2,7,4],['demo-polices']);await page.locator('#cgLimit').fill('50');
  await s.simuler();await s.apres(()=>page.locator('#cart-keep').click());await s.relire();
  await s.wapt('echec',{poste:nom(1),paquet:'demo-polices'});assert.deepEqual(await s.etape(1),[uuid(1)]);
  // L’agent finit pendant que la console est fermée.
  await s.wapt('taches',{etape:'finir'});await s.banc({op:'rouvrir'});await s.ouvrir();await s.connexion();await s.vers('Lots');
  await s.apres(()=>page.locator('#cart-resume').click());await page.waitForFunction(()=>!wxBusy()&&document.querySelector('#cart-step')?.childElementCount);await s.calme();
  await s.relire();assert.match(await s.lire('#cart-step'),/50 % d’échecs tolérés/);
  assert.match((await s.controle())[nom(1)],/^Échec \| En erreur/);
  assert.equal(await page.getByRole('button',{name:'Reprendre '+nom(1),exact:true}).count(),1);
  await s.apres(()=>page.locator('#cart-close').click());
  // Autre simulation : garder demande d’abord un accord. Annuler laisse la première.
  await page.locator('#waveSize').fill('3');await s.simuler();
  await page.locator('#cart-keep').click();assert.match(await s.lire('#confirmDialog'),/Remplacer la campagne gardée \?.*demo-polices.*ne pourra plus être reprise/);
  await page.locator('#cancelConfirm').click();assert.equal(await page.locator('#cart-keep').isVisible(),true);
  await page.locator('#cart-keep').click();await s.apres(()=>page.locator('#approve').click());
  assert.match(await s.lire('#cart'),/Campagne gardée sur ce PC/);
  // Tout effacer vaut aussi pour la campagne ouverte : elle peut être gardée de nouveau.
  await s.vers('Reglages');await page.locator('#wxKept summary').click();await page.getByRole('button',{name:'Effacer relevés, notes et fichiers gardés'}).click();
  if(await page.locator('#confirmReviewed').isVisible())await page.locator('#confirmReviewed').check();
  await s.apres(()=>page.locator('#approve').click());await s.calme();
  await s.vers('Lots');assert.equal(await page.locator('#cart-keep').isVisible(),true);
  await s.relire();await s.apres(()=>page.locator('#cart-close').click());assert.equal(await bandeau.isVisible(),false)
 },

 // Audit du pilote, décision après un échec, reprise d’un seul poste, puis compte rendu.
 async passage(s){
  const {page}=s,decision=page.locator('#cart-decision'),decider=async id=>{await s.apres(()=>page.locator(id).click());await s.calme()};
  await s.connexion();await s.panier([1,2,7,4],['demo-polices']);
  await page.locator('#cgAudit').check();await s.simuler();await s.relire();
  assert.equal(await page.locator('#cgAudit').isDisabled(),true);
  assert.deepEqual(await s.etape(1),[uuid(1)]);
  await s.wapt('taches',{etape:'finir'});await s.relire();
  // Version conforme, audit pas encore passé : la vague 1 attend.
  assert.match((await s.controle())[nom(1)],/^Version conforme \| En cours Audit/);
  assert.equal(await page.locator('#cart-prepare').isVisible(),false);
  await s.banc({op:'avancer',minutes:2});await s.wapt('audit',{poste:nom(1),paquet:'demo-polices',etat:'ERROR'});await s.relire();
  assert.match((await s.controle())[nom(1)],/En erreur Audit en erreur · version 1\.0-1/);
  assert.match(await s.lire(decision),/Décision à prendre avant de continuer.*1 poste en erreur sur 1/);
  await s.vue('campagne-decision');
  await decider('#cart-stop');assert.match(await s.lire(decision),/Campagne arrêtée par votre décision/);
  // Audit repassé entre-temps : la campagne attend toujours l’accord, sans annoncer de poste en erreur.
  await s.banc({op:'avancer',minutes:2});await s.wapt('audit',{poste:nom(1),paquet:'demo-polices',etat:'OK'});await s.relire();
  assert.match(await s.lire(decision),/Plus aucun poste en erreur à la dernière lecture/);
  await decider('#cart-go');assert.match(await s.lire('#cart-step'),/Vague 1 · demo-polices/);
  // Un échec sur l’agent : une décision, ou la reprise de ce seul poste.
  await s.relire();await s.wapt('echec',{poste:nom(7),paquet:'demo-polices'});
  assert.deepEqual(await s.etape(2),[uuid(2),uuid(7)]);
  await s.wapt('taches',{etape:'finir'});await s.relire();
  let vu=await s.controle();assert.match(vu[nom(2)],/^Version conforme \| Conforme/);assert.match(vu[nom(7)],/^Échec \| En erreur/);
  await page.getByRole('button',{name:'Reprendre '+nom(7),exact:true}).click();
  assert.match(await s.lire('#confirmDialog'),/Rien ne part avant/);
  await s.apres(()=>page.locator('#approve').click());await s.calme();
  assert.deepEqual(await s.wapt('journal'),[]);
  await s.wapt('echec',{poste:nom(7),paquet:'demo-polices'});await s.banc({op:'avancer',minutes:2});
  assert.deepEqual(await s.etape(1),[uuid(7)]);
  await s.wapt('taches',{etape:'finir'});await s.relire();
  // Deuxième échec : la ligne attend une relecture avant toute nouvelle reprise.
  assert.match((await s.controle())[nom(7)],/^Échec/);assert.equal(await page.getByRole('button',{name:'Reprendre '+nom(7),exact:true}).count(),0);
  await s.relire();assert.equal(await page.getByRole('button',{name:'Reprendre '+nom(7),exact:true}).count(),1);
  await decider('#cart-go');await s.relire();
  assert.deepEqual(await s.etape(1),[uuid(4)]);await s.wapt('taches',{etape:'finir'});await s.relire();
  assert.match(await s.lire('#cart-step'),/Campagne terminée. Des postes ont été laissés de côté/);
  // Trois preuves séparées, puis un fichier relu.
  await page.locator('#cart-report').click();
  const fenetre=page.locator('#cgReport'),texte=await s.lire(fenetre);
  assert.equal(await fenetre.evaluate(d=>d.scrollTop),0,'Le compte rendu s’ouvre sur son titre');
  assert.match(texte,/Demandes acceptées 4/);assert.match(texte,/Installations OK relues 3/);assert.match(texte,/Audits OK relus 1 sur 3/);
  assert.match(await s.lire('#cgPreview'),/Échecs et états à examiner : 1 - Cause non relue : 1/);
  // La cause vient du journal du poste, reconnue par Rust. Rien d’autre du journal n’est montré.
  await page.locator('#cgCauses').click();await page.waitForFunction(()=>/cause lue/.test(document.querySelector('#cgNote').textContent));
  assert.match(await s.lire('#cgPreview'),/- Échec général de l’installateur.* : 1/);assert.equal(await page.locator('#cgCauses').isVisible(),false);
  assert.equal((await s.lire('#cgPreview')).includes(nom(7)),false);
  await s.vue('campagne-compte-rendu');
  await page.locator('#cgPeople').check();assert.equal((await s.lire('#cgPreview')).includes(nom(7)),true);await page.locator('#cgPeople').uncheck();
  await page.locator('#cgCopy').click();await page.waitForFunction(()=>window.copie?.includes('Demandes acceptées'));
  assert.equal((await page.evaluate(()=>copie)).includes(nom(7)),false);
  for(const [id,fichier,avis] of [['#cgCsv','bilan.csv',/Fichier relu · .*bilan\.csv.*Fichier privé/],['#cgHtml','bilan.html',/Fichier relu · .*bilan\.html.*sans nom de poste/]]){
   await s.banc({op:'fichier',chemin:path.join(s.dossier,fichier)});await s.apres(()=>page.locator(id).click());
   assert.match(await s.lire('#cgNote'),avis)
  }
  const csv=fs.readFileSync(path.join(s.dossier,'bilan.csv'),'utf8'),html=fs.readFileSync(path.join(s.dossier,'bilan.html'),'utf8');
  assert.equal(csv.trim().split('\n').length,5);assert.match(csv,new RegExp(nom(7)+'.*Échec'));
  for(const i of [1,2,7,4])assert.equal(html.includes(nom(i))||html.includes(uuid(i)),false,'Nom de poste dans la synthèse');
  assert.match(html,/Compte rendu de campagne/);
  await page.locator('#cgClose').click();
  // Le compte rendu survit à la fin de la simulation et au relevé suivant.
  await s.vers('Parc');await s.apres(()=>page.locator('#dash-refresh').click());await s.calme();
  await s.vers('Operations');assert.match(await s.lire('#Operations'),/Campagne · Poursuivre malgré des échecs/);
  await page.locator('#cgCopySummary').click();assert.match(await s.lire('#cgPreview'),/Demandes acceptées : 4/);
  await page.locator('#cgClose').click()
 },

 // Un profil trouve les postes en écart. Un modèle préremplit. Aucun des deux n’envoie.
 async modeles(s){
  const {page}=s;
  await s.connexion();await s.vers('Depot');await s.apres(()=>page.locator('#depotRefresh').click());
  await page.locator('#pfAdd').click();await page.locator('#pfName').fill('Base');
  await page.locator('#pfLines').fill('demo-navigateur 128.0-1\ndemo-absent');await page.locator('#pfSites').selectOption([]);
  await page.locator('#pfSave').click();assert.match(await s.lire('#pfError'),/demo-absent n’est pas dans le dépôt chargé/);
  await page.locator('#pfLines').fill('demo-navigateur 128.0-1');await page.locator('#pfSave').click();await s.calme();
  const comparer=async()=>{await page.locator('#pfCompare').click();await page.waitForFunction(()=>!wxBusy()&&!/^Lecture/.test(document.querySelector('#pfSaid').textContent)&&document.querySelector('#pfSaid').textContent);return s.lire('#pfSaid')};
  // Un poste sur sept a une version de retard : 7, 14, 21, 28, 35, 42, 49 et 56.
  assert.match(await comparer(),/8 postes à mettre en conformité/);
  await s.vue('campagne-profil');
  await page.locator('#pfLot').click();
  assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'8');
  assert.deepEqual((await s.lignes()).sort(),[7,14,21,28,35,42,49,56].map(nom).sort());
  await s.vers('Lots');assert.match(await s.lire('#cart-list'),/1 · demo-navigateur/);
  // Le modèle garde le panier, les vagues et la règle. Il revient après une réouverture.
  await page.locator('#wavePilot').fill('3');await page.locator('#waveSize').fill('4');await page.locator('#cgLimit').fill('10');
  await page.locator('#cgName').fill('Navigateur');await page.locator('#cgSave').click();await s.calme();
  assert.match(await s.lire('#cgSaid'),/enregistré avec vos réglages/);
  await s.banc({op:'rouvrir'});await s.ouvrir();await s.connexion();
  await s.wapt('publier',{nom:'demo-nouveau',version:'1.0-1'});
  await s.cocher(7,14);await s.vers('Lots');
  assert.equal(await page.locator('#wavePilot').inputValue(),'5');
  await s.apres(()=>page.locator('#cgUse').click());await s.calme();
  assert.match(await s.lire('#cgSaid'),/Modèle « Navigateur » chargé. Rien n’est envoyé/);
  assert.deepEqual([await page.locator('#wavePilot').inputValue(),await page.locator('#waveSize').inputValue(),await page.locator('#cgLimit').inputValue()],['3','4','10']);
  await s.vue('campagne-modele');
  // Plage ouverte un seul jour, dans trois jours : rien ne se prépare d’ici là, et l’écran dit quand.
  await page.locator('#cgTimed').check();
  const ouvert=(new Date().getDay()+2)%7+1;
  for(let j=1;j<8;j++)await page.locator('#cgDay'+j).setChecked(j===ouvert);
  await s.simuler();assert.match(await s.lire('#cart'),/2 \/ 2/);
  await s.verifier();await s.relire();
  assert.match(await s.lire('#cart-step'),/Hors plage horaire. Prochaine ouverture : /);
  assert.equal(await page.locator('#cart-prepare').isDisabled(),true);
  assert.equal(await page.locator('#cart-prepare').evaluate(b=>wxMessages.reason(b)),'Hors de la plage horaire choisie.');
  await s.apres(()=>page.locator('#cart-close').click());
  // Supprimer demande un accord.
  await page.locator('#cgDrop').click();await page.locator('#confirmReviewed').check();
  await page.locator('#approve').click();await s.calme();
  assert.match(await s.lire('#cgModel'),/Aucun modèle enregistré/);
  // Une version que le dépôt n’a pas : la campagne installerait la sienne, l’écart se dit au moment du lot.
  await s.vers('Depot');await s.apres(()=>page.locator('#depotRefresh').click());
  await page.locator('#pfEdit').click();await page.locator('#pfLines').fill('demo-navigateur 129.0-1');
  await page.locator('#pfSave').click();await page.locator('#pfSave').click();await s.calme();
  await comparer();await page.locator('#pfLot').click();
  await page.waitForFunction(()=>/au panier. Rien n’est envoyé. demo-navigateur : le dépôt chargé n’a pas la version 129.0-1 ni une plus récente/.test(document.body.innerText))
 },

 async rapports(s){
  const {page}=s;
  await s.connexion();
  // Les titres sont là sans aucun clic, dès l’ouverture de la session.
  await page.waitForFunction(()=>(wxReports.list()||[]).length===5);
  const titres=await page.evaluate(()=>wxReports.list().map(r=>r.name));
  assert.ok(titres.includes('Paquets en erreur'));
  await s.vers('Requetes');
  await page.locator('[data-query-op=report]').click();
  await page.locator('#q-argument').fill('3');await s.apres(()=>page.locator('#q-run').click());
  const erreurs=(await s.wapt('compter')).statuts.ERROR;
  assert.equal(await page.locator('#q-rows tr').count(),erreurs);
  await page.locator('#q-argument').fill('7');await s.apres(()=>page.locator('#q-run').click());
  assert.doesNotMatch(await page.locator('#Requetes').innerText(),/valeur-fictive/);
  await page.locator('#q-argument').fill('99');await s.apres(()=>page.locator('#q-run').click());
  assert.match(await s.lire('#q-error'),/WAPT a refusé la requête.*Le résultat précédent reste affiché/);
  // Le widget donne le même nombre, puis ouvre ces postes et pas d’autres.
  await s.vers('Parc');await page.getByRole('button',{name:'Ajouter un widget'}).click();
  await page.locator('#widgetCatalogue [data-add="3"]').click();await s.calme();
  await s.apres(()=>page.locator('[data-pin-read="3"]').click());
  assert.equal(await page.locator('[data-pin-id="3"] .pw-num :is(strong,button)').innerText(),String(erreurs));
  await page.locator('#pinCheck-3').check();
  await s.vue('parc-rapports');
  await page.locator('#dash-postes').click();
  const noms=await s.lignes();assert.equal(noms.length,erreurs);
  for(const nom of noms)assert.equal((await s.serveur(nom)).statut,'ERROR',nom)
 },

 async depot(s){
  const {page}=s,depot=page.locator('#depotContent');
  for(const version of ['2.6.1','2.7.0']){
   await s.wapt('version',{version});
   await s.connexion();
   await s.vers('Depot');await s.apres(()=>page.locator('#depotRefresh').click());
   assert.match(await depot.innerText(),/demo-archiveur\s+24\.10-1/);
   assert.doesNotMatch(await depot.innerText(),/demo-archiveur\s+23\.1-1/);
   await s.wapt('demandes');
   await page.locator('#dpSearch').fill('demo-bureau');
   await s.apres(()=>depot.getByRole('button',{name:'Fiche',exact:true}).click());await s.calme();
   await s.apres(()=>depot.getByRole('button',{name:'Installations'}).click());await s.calme();
   // Douze postes sur soixante, dont le quarantième, d’identité partagée, reste écarté.
   assert.equal(await page.locator('#q-rows tr').count(),11);
   const lues=(await s.wapt('demandes')).filter(d=>d.includes('hosts_for_package')).map(d=>d.split(' ')[0]);
   // La fiche apprend la bonne méthode. La lecture suivante ne refait pas l’essai refusé.
   assert.deepEqual(lues,version==='2.7.0'?['GET','POST','POST']:['GET','GET']);
   await page.locator('#apiOpen').click();await s.apres(()=>page.locator('#apiLogout').click())
  }
  await s.vue('parc-depot');
  assert.equal(await s.wapt('sessions'),0)
 },

 // Un droit donné à un collègue, d’abord pendant qu’un autre administrateur change le même compte.
 async droits(s){
  const {page}=s,question=page.locator('#perm-confirm');
  const preparer=async()=>{
   await s.apres(()=>page.locator('#perm-load').click());
   await page.locator('#perm-accounts button').filter({hasText:'lecteur'}).click();
   await page.locator('#perm-right-run_report').selectOption('allow');
   await s.apres(()=>page.locator('#perm-preview').click());await question.waitFor();
   assert.match(await s.lire(question),/Modifier les droits de lecteur Exécuter des rapports Non défini → Autorisé/)
  };
  const appliquer=async()=>{
   // Le nom à recopier s’affiche tel qu’il est attendu.
   await question.locator('#perm-answer').fill(await question.locator('.field code').innerText());
   await s.apres(()=>question.locator('#perm-apply').click());await s.calme();return s.lire('#perm-status')
  };
  // Ce compte ne lit aucun rapport avant le changement.
  await s.connexion('lecteur');await s.vers('Requetes');
  assert.deepEqual(await page.evaluate(()=>wxReports.list()||[]),[]);
  await changer(s,'pilote');await s.vers('acl');
  await preparer();await s.vue('parc-droits');
  await s.wapt('droits',{compte:'lecteur',droits:{view:true,wads_view:true}});
  assert.match(await appliquer(),/Les droits ou l’identité ont changé. Rechargez les comptes/);
  assert.deepEqual(await s.wapt('journal'),[]);
  await preparer();
  assert.match(await appliquer(),/Droits de lecteur enregistrés puis vérifiés sur le serveur/);
  const recues=await s.wapt('journal');assert.equal(recues.length,1);
  const {route,corps:[ligne,...autres]}=recues[0];
  assert.deepEqual([route,ligne.username,ligne.acls,autres],['users_acls','lecteur',{view:true,wads_view:true,run_report:true},[]]);
  // Le droit sert dès la connexion suivante de ce compte.
  await changer(s,'lecteur');await page.waitForFunction(()=>wxReports.list()?.length===5)
 },

 // Page Serveur : les droits de la session, puis les contrôles lus sur le serveur fictif. Rien ne s’écrit.
 async serveur(s){
  const {page}=s,ligne=cle=>page.locator('#sv-can [data-can='+cle+']').getAttribute('data-state');
  const carte=cle=>page.locator('#sv-cards [data-card='+cle+']');
  const toutLire=async()=>{await s.apres(()=>page.locator('#sv-all').click());await page.waitForFunction(()=>!document.getElementById('sv-all').disabled)};
  await s.connexion('lecteur');await s.vers('Serveur');
  assert.deepEqual([await ligne('view'),await ligne('act'),await ligne('accounts')],['yes','no','no']);
  await toutLire();
  assert.match(await s.lire('#sv-cards .note'),/WAPT a refusé : Licences déclarées, Connexions refusées, Administrateurs WAPT/);
  assert.equal(await carte('licences').isVisible(),false);
  assert.match(await s.lire(carte('cabs')),/Lecture refusée/);assert.match(await s.lire(carte('sync')),/14/);
  await changer(s,'pilote');await s.vers('Serveur');assert.equal(await ligne('accounts'),'yes');await toutLire();
  assert.match(await s.lire(carte('licences')),/WAPT Enterprise/);assert.match(await s.lire(carte('logons')),/lecteur/);
  assert.match(await s.lire(carte('admins')),/Sans date d’expiration/);assert.doesNotMatch(await s.lire('#sv-cards'),/FICTIF|contact@/);
  assert.deepEqual(await s.wapt('journal'),[]);await s.vue('parc-serveur')
 },

 // Droits relus pendant la session, puis refusés. Ensuite un serveur 2.7 : rôles et comptes se lisent, rien ne s’écrit.
 async roles(s){
  const {page}=s,relire=async()=>{await s.apres(()=>page.locator('#accessWaptRead .rights-read').click());await s.calme();return s.lire('#accessWaptRead')};
  await s.connexion('lecteur');await s.vers('Compte');
  assert.match(await s.lire('#accessWaptRead'),/Droits déclarés à la connexion/);
  await s.wapt('droits',{compte:'lecteur',droits:{view:true,run_report:true}});
  assert.match(await relire(),/Droits déclarés, relus/);assert.match(await s.lire('#accessWaptRights summary'),/2 entrées/);
  await s.wapt('droits',{compte:'lecteur',droits:{register_host:true}});
  assert.match(await relire(),/relus .*Non relu WAPT a refusé/);assert.match(await s.lire('#accessWaptRights summary'),/2 entrées/);
  const lire=async()=>{await s.vers('acl');await s.apres(()=>page.locator('#acl-roles .between button').click());await s.calme();return s.lire('#acl-roles')};
  await changer(s,'pilote');assert.match(await lire(),/arrivent avec WAPT 2\.7/);
  await s.wapt('version',{version:'2.7.0'});
  await changer(s,'technicien');assert.match(await lire(),/ma session : equipe-nord, role-retire\..*WAPT a refusé la liste des rôles/);
  await changer(s,'pilote');const vu=await lire();
  assert.match(vu,/equipe-nord . Reconnu/);assert.match(vu,/renfort-ete . Expiré/);assert.match(vu,/role-retire . Non reconnu/);assert.match(vu,/ne transmet pas par un rôle/);assert.doesNotMatch(vu,/droit_futur/);
  await s.apres(()=>page.locator('#perm-load').click());await s.calme();
  assert.match(await s.lire('#perm-status'),/lecture seule/i);assert.equal(await page.locator('#perm-accounts button').count(),6);
  assert.deepEqual([await page.locator('#perm-detail select').count(),await page.locator('#perm-preview').count()],[0,0]);
  assert.deepEqual(await s.wapt('journal'),[]);await s.vue('parc-roles')
 },
 // Un poste connu de WADS et un poste à y créer. La réponse se perd, l’état se relit, puis l’attente s’annule.
 async reinstallation(s){
  const {page}=s,ecran=page.locator('#wads'),question=page.locator('#imaging-confirm');
  const lire=async()=>{await s.apres(()=>page.locator('#imaging-load').click());return s.lire(ecran)};
  const repondre=async()=>{
   const envoi=question.locator('#imaging-submit');
   await question.locator('#imaging-answer').fill(await question.locator('code').innerText());assert(await envoi.isDisabled());
   await question.locator('#imaging-check').check();await s.apres(()=>envoi.click());await s.calme();return s.lire(ecran)
  };
  await s.connexion();await s.cocher(1,4);await page.locator('#machineWads').click();
  assert.match(await lire(),/2 postes sélectionnés 1 à créer/);
  await page.locator('#imaging-config').selectOption({label:'Windows 11 démo · Win11-demo'});
  // L’image du serveur doit avoir été examinée. Un fichier du même nom suffit, ici une image vide au bon format.
  assert(await page.locator('#imaging-schedule').isDisabled());assert.match(await s.lire(page.locator('#imaging-checks')),/Bloque Non inspectée : Win11-demo.*Présent sur le serveur/);
  const place=dossier(),dir=path.join(place.chemin,'WADS'),iso=Buffer.alloc(40960);iso.write('\x01CD001\x01',32768,'latin1');fs.mkdirSync(dir);fs.writeFileSync(path.join(dir,'Win11-demo.iso'),iso);
  await s.banc({op:'fichier',chemin:dir});await s.apres(()=>page.locator('#wads-inspect').click());await s.calme();place.effacer();
  await page.locator('#imaging-schedule').click();await question.waitFor();
  assert.match(await s.lire(question),/2 poste\(s\) · https:\/\/wapt\.wxdemo\.local · pilote.*WAPTEXT crée la fiche WADS manquante/);
  await s.vue('parc-wads');
  await s.wapt('panne',{route:'save_host_deploy',genre:'perdue'});
  // WADS a tout enregistré, mais la console ne peut pas le savoir. Elle le dit et ne renvoie rien.
  assert.match(await repondre(),/Programmation · 0 \/ 2 vérifiés.*Réponse ou relecture ambiguë.*Actualisez WADS avant toute nouvelle demande/);
  const recues=await s.wapt('journal');assert.equal(recues.length,1);
  assert.deepEqual(recues[0].corps.map(l=>[l.id>0,l.uuid||'',l.waiting_to_deploy]),[[true,'',true],[false,uuid(4),true]]);
  assert.match(await lire(),/2 postes sélectionnés 2 en attente/);
  await page.locator('#imaging-cancel').click();await question.waitFor();
  assert.match(await s.lire(question),/Confirmer l’annulation de l’attente.*L’attente de réinstallation est retirée pour 2 postes/);
  assert.match(await repondre(),/Annulation · 2 \/ 2 vérifiés.*Attente annulée et vérifiée/);
  const annulees=await s.wapt('journal');
  assert.deepEqual(annulees.map(a=>a.corps),[[{id:1,waiting_to_deploy:false},{id:2,waiting_to_deploy:false}]])
 },

 // Relevé étendu : une seule question au serveur, sur un clic, permise en lecture seule. Les listes viennent de sa réponse.
 async etendu(s){
  const {page}=s,bouton=page.locator('#machines .wx-extended button'),etat=page.locator('#machines .wx-extended small');
  await s.wapt('modifier',{poste:nom(1),champs:{wapt_status:{pending_reboot_reasons:['Windows Update: 1','File renames: C:\\Temp\\essai.tmp']}}});
  await s.wapt('modifier',{poste:nom(2),champs:{wapt_status:{pending_reboot_reasons:[]},host_metrics:{physical_memory:4*2**30,last_bootup_time:'1601-01-01T00:00:00'}}});
  await s.connexion();await page.locator('#wxReadOnly').click();await page.locator('#wxReadOnlyBar').waitFor();await s.calme();
  await s.vers('Postes');await s.wapt('demandes');assert.equal(await etat.innerText(),'Non lu');
  await s.apres(()=>bouton.click());await page.waitForFunction(()=>wxEtendu.at);
  const recues=await s.wapt('demandes');assert.equal(recues.length,1,JSON.stringify(recues));assert.match(JSON.stringify(recues[0]),/pending_reboot_reasons/);
  const mesure=i=>page.evaluate(id=>wxEtendu.data(id),uuid(i)),liste=async q=>{await page.locator('#machineQuery').fill(q);return s.lignes()};
  assert.deepEqual((({serial,memory,drives,bios,pending})=>[serial,memory,drives.length,bios,pending])(await mesure(1)),['DEMO-000001',16*2**30,1,'2025-06-18',['Windows Update','Fichiers à remplacer']]);
  assert.deepEqual((({memory,boot,drives,pending})=>[memory,boot,drives,pending])(await mesure(2)),[4*2**30,'',[],[]],'Une date d’usine reste absente');
  // La liste suit les mesures, sans rien ajouter ni oublier.
  const attente=await liste('redemarrage:[windowsupdate]');assert(attente.includes(nom(1))&&!attente.includes(nom(2)));
  assert.deepEqual([...attente].sort(),await page.evaluate(()=>wxSource.current().hosts.filter(h=>wxEtendu.data(h.uuid)?.pending?.includes('Windows Update')).map(h=>h.name).sort()));
  assert.deepEqual(await liste('memoire:[faible]'),[nom(2)]);
  assert((await liste('disque:[plein]')).includes(nom(12)));assert((await liste('memoire:[absent]')).includes(nom(23)),'Jamais inventorié : inconnu, pas faible');
  await s.vue('parc-etendu');
  // Un nouveau relevé du parc efface ces mesures. Rien n’est relu ni envoyé sans clic.
  await page.locator('#machineQuery').fill('');await s.apres(()=>page.locator('#machineRefresh').click());await page.waitForFunction(()=>!wxEtendu.at);
  assert.equal(await etat.innerText(),'Non lu');assert.deepEqual(await s.wapt('journal'),[])
 },

 // Un paquet échoue sur deux postes. Le parc le montre par cause, la solution notée survit à une nouvelle session.
 async echecs(s){
  const {page}=s;
  await s.connexion();
  for(const i of [1,2])await s.wapt('echec',{poste:nom(i),paquet:'demo-agenda'});
  await s.cocher(1,2);await s.preparer('install','demo-agenda');await s.envoyer(2);
  for(const etape of ['demarrer','finir'])await s.wapt('taches',{etape});
  assert.equal((await s.wapt('journal')).length,2);
  // Ce que le serveur sait vraiment : les deux échecs provoqués et ceux que le parc fictif avait déjà.
  const enErreur=[];for(let i=1;i<=60;i++)if((await s.serveur(nom(i))).paquets.some(p=>p.nom==='demo-agenda'&&p.etat==='ERROR'))enErreur.push(nom(i));
  assert(enErreur.includes(nom(1))&&enErreur.includes(nom(2)));
  const lire=async()=>{await page.evaluate(()=>wxEchecs.open());await s.calme();await page.locator('#ecRead').click();await page.waitForFunction(()=>document.querySelector('#ecStop').hidden&&/postes? avec/.test(document.querySelector('#ecNote').textContent)&&!wxBusy())};
  await lire();
  const ligne=page.locator('#ecPane .tw-holder').first().getByRole('row').filter({hasText:'demo-agenda'});
  assert.match((await ligne.innerText()).replace(/\s+/g,' '),new RegExp('^demo-agenda Échec général de l’installateur '+enErreur.length+' \\d\\d/'));
  await s.vue('parc-erreurs');
  await ligne.getByRole('button',{name:'Détail'}).click();assert.match(await s.lire('#ecDetail'),/exit code: 1603/);
  await page.locator('#ecSolution').fill('Libérer l’installateur, puis relancer.');await s.apres(()=>page.locator('#ecSolutionSave').click());
  await s.apres(()=>page.locator('#ecOpen').click());assert.deepEqual((await s.lignes()).sort(),enErreur.sort());
  // Session fermée puis rouverte : la solution revient de ce PC, chiffrée par Windows sur la cible.
  await s.apres(()=>page.evaluate(()=>send('ApiLogout',{forget:false},{closing:true})));await s.connexion();await lire();
  // Les solutions se lisent après le journal de la page : attendre leur arrivée.
  await ligne.filter({hasText:'Libérer l’installateur'}).waitFor();
  // Un serveur qui n’a pas cette lecture a un repli, annoncé.
  await s.wapt('panne',{route:'packages_for_hosts',genre:'code',code:404});await lire();
  assert.match(await s.lire('#ecLimits'),/dernier relevé de chaque agent/);
  assert.deepEqual(await s.wapt('journal'),[],'Rien n’est parti vers les postes')
 },

 // Annuler une tâche de l’agent : coupée au départ, une seule demande signée, puis la file relue.
 async annulation(s){
  const {page}=s;
  await s.connexion();await s.cocher(1);await s.preparer('install','demo-agenda');await s.envoyer(1);await s.wapt('taches',{etape:'demarrer'});await s.wapt('journal');
  const cible={action:'Admin',op:'cancelTask',uuid:uuid(1),revision:await page.evaluate(()=>wxSource.current().revision),task:1};
  const [ok,motif]=await s.direct(cible);assert(!ok&&/désactiv/i.test(motif),motif);
  const suivre=async()=>{await page.evaluate(i=>wxTracking.open(wxSource.current().hosts.filter(h=>h.uuid===i)),uuid(1));await page.waitForFunction(()=>/Agent interrogé/.test(document.querySelector('#trackStamp').textContent)&&!wxBusy())};
  await suivre();assert.equal(await page.locator('.tr-cancel').count(),0);await page.locator('#trackPause').click();await page.locator('#trackClose').click();
  await s.apres(()=>page.evaluate(()=>{wxSaveStyle({enabled:['cancelTask']});dispatchEvent(new CustomEvent('wxPrefs',{detail:{enabled:['cancelTask']}}))}));
  await suivre();if(await page.locator('#trackQueueFold').getAttribute('aria-expanded')==='false')await page.locator('#trackQueueFold').click();
  const bouton=page.locator('#trackTasks .tr-cancel').first();
  // Annuler la confirmation n’envoie rien.
  await bouton.click();await page.locator('#confirmDialog[open]').waitFor();
  assert.match(await s.lire('#confirmText'),/Annuler la tâche n° \d+ de .* Type : Installation\. Paquet : demo-agenda/);await s.vue('parc-annulation');
  await page.locator('#cancelConfirm').click();await s.calme();assert.deepEqual(await s.wapt('journal'),[]);
  await bouton.click();await page.locator('#confirmDialog[open]').waitFor();await page.locator('#confirmReviewed').check();await page.locator('#approve').click();
  await page.waitForFunction(()=>/Annulées · 1/.test(document.querySelector('#trackStamp').textContent)&&!wxBusy());
  const parties=await s.wapt('journal');assert.equal(parties.length,1,JSON.stringify(parties));
  assert.match(await s.lire('#trackStamp'),/En cours · 0/)
 },

 // Widgets de conformité : le paquet et les erreurs viennent du serveur, sur un clic, et se comparent à lui.
 async conformite(s){
  const {page}=s,carte=id=>page.locator('#Supervision [data-wid='+id+']'),valeur=async id=>Number((await carte(id).locator('.sv-number').innerText()).replace(/\D/g,''));
  await s.connexion();await s.vers('Supervision');await s.calme();
  const ajouter=async(metric,champs={})=>{
   if(await page.locator('#sv-edit').getAttribute('aria-pressed')!=='true')await page.locator('#sv-edit').click();
   await page.locator('#Supervision button',{hasText:'Ajouter un widget'}).first().click();const d=page.locator('dialog.sv-modal');
   await d.getByLabel('Indicateur',{exact:true}).selectOption(metric);await d.getByLabel('Représentation').selectOption('number');
   for(const [nom,v] of Object.entries(champs))await d.getByLabel(nom).fill(v);
   await d.locator('button[type=submit]').click();await d.waitFor({state:'detached'});await s.calme();
   const id=await page.locator('#Supervision .sv-card').last().getAttribute('data-wid');await page.locator('#sv-edit').click();return id
  };
  await s.wapt('demandes');const paquet=await ajouter('conf-package',{'Paquet attendu':'demo-socle'}),erreurs=await ajouter('conf-errors');
  assert.match(await carte(paquet).innerText(),/non lues sur ce relevé/);assert.match(await carte(erreurs).innerText(),/Relevé étendu non lu/);
  assert.deepEqual(await s.wapt('demandes'),[],'Ajouter un widget ne lit rien');
  await s.apres(()=>carte(paquet).locator('.sv-read-package').click());await carte(paquet).locator('.sv-number').waitFor();
  const recues=await s.wapt('demandes');assert.equal(recues.length,1,JSON.stringify(recues));assert.match(JSON.stringify(recues[0]),/hosts_for_package/);
  await s.apres(()=>carte(erreurs).getByRole('button',{name:'Lire le relevé étendu'}).click());await page.waitForFunction(()=>wxEtendu.at);await s.calme();
  assert.match(JSON.stringify(await s.wapt('demandes')),/last_update_status/);
  // Un poste en erreur selon WAPT a un paquet en erreur, et l’inverse.
  const attendus=await page.evaluate(()=>wxSource.current().hosts.filter(h=>h.status==='ERROR').length);
  assert(attendus>0);assert.equal(await valeur(erreurs),attendus);
  const n=await valeur(paquet);await s.vue('conformite');await carte(paquet).locator('.sv-frame').click();
  assert.equal(Number(await page.locator('#machineCount').getAttribute('data-count')),n);assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);
  assert.deepEqual(await s.wapt('journal'),[])
 }
};
if(require.main===module)jouer('Recette du parc',scenarios,parc).catch(error=>{console.error(error);process.exit(1)});
module.exports={parc,scenarios,nom,uuid};
