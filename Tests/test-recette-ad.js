'use strict';
// Les onze scénarios AD de docs/ANNUAIRE.md, joués au clic dans la vraie page,
// puis chaque geste du clic droit, la lecture seule, le masquage de l’écran sur une
// écriture préparée, le chemin d’un compte verrouillé jusqu’au poste en cause et la
// recherche de Ctrl + K.
// Le contrôleur Rust livré répond depuis un processus d’essai. Seuls l’annuaire
// et Windows sont fictifs. L’état final se relit toujours hors de la console.
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),assert=require('node:assert/strict');
const {fenetre,jouer}=require('./pilote-natif.js');
const BASE='OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local';
const compte=(nom,unite='Accueil')=>'CN='+nom+',OU='+unite+',OU=Utilisateurs,'+BASE;
const groupe=(nom,unite='Applications')=>'CN='+nom+',OU='+unite+',OU=Groupes,'+BASE;

// Les gestes propres à l’annuaire, ajoutés à ceux de toute recette.
async function annuaire(browser,commun){
 const s=await fenetre(browser,{...commun,racine:'#Annuaire',pret:s=>s.app.locator('[data-op=find]').first().waitFor()});
 const {page,app}=s,{montrer,bloc,lire,deplier}=s;
 const onglets=async trouve=>{for(const onglet of await app.locator('.ad-tabs>button').all()){await onglet.click();if(await trouve())return}};
 return Object.assign(s,{
  // Un volet fermé de la fiche s’ouvre par son onglet, comme à la main.
  async volet(cible){
   const nom=await cible.evaluate(n=>n.closest('.ad-pane[hidden]')?.getAttribute('aria-labelledby')||'');
   if(nom)await page.locator('#'+nom).click()
  },
  onglet:nom=>app.getByRole('tab',{name:nom,exact:true}).click(),
  // Nom de la ligne qui a le focus dans la liste.
  ligne:()=>page.evaluate(()=>document.activeElement.closest('tr')?.querySelector('[data-op=peek]')?.textContent.trim()),
  async montrer(cible){
   const bouton=typeof cible==='string'?s.bouton(cible).first():cible;
   if(typeof cible==='string'&&!await bouton.count())await onglets(()=>bouton.count());
   await s.volet(bouton);return montrer(bouton)
  },
  async bloc(titre,longueur){
   const la=async()=>s.net(await app.innerText()).toLowerCase().includes(titre.toLowerCase());
   if(!await la())await onglets(la);
   return bloc(titre,longueur)
  },
  async lire(cible){const n=typeof cible==='string'?app.locator(cible).first():cible;await s.volet(n);return lire(n)},
  async deplier(titre){await s.volet(app.locator('summary').filter({hasText:titre}).first());return deplier(titre)},
  constat:(dn,attribut)=>s.banc({op:'constat',dn,attribut}),
  photo:()=>s.banc({op:'photo'}),
  // Une fenêtre neuve sur le même annuaire, avec ces postes connus de WAPT.
  async parc(postes){
   const stamp='31/12/2026 08:00:00';
   await page.addInitScript(p=>{window.parcFictif=p},{revision:1,stamp,hosts:postes});
   // La page démarre sans relevé, comme le moteur. La session fictive s’ouvre ensuite.
   await s.banc({op:'rouvrir'});await s.ouvrir();await s.banc({op:'parc',postes,revision:1});
   await page.evaluate(()=>{show('Postes');wxSource.hosts(()=>{})});await page.locator('#apiSubmit').click();
   await page.waitForFunction(n=>wxSource.current()?.hosts.length===n&&!wxBusy(),postes.length);
   await page.evaluate(()=>show('Annuaire'));await page.waitForFunction(()=>!wxBusy());await app.locator('[data-op=find]').first().waitFor()
  },
  async unite(...chemin){
   if(await s.bouton('Charger les sous-unités').count())await s.clic('Charger les sous-unités');
   for(const nom of chemin.slice(0,-1)){
    const fleche=s.bouton('Déplier '+nom);
    if(await fleche.count())await s.clic(fleche.first())
   }
   const dernier=chemin.at(-1);
   await s.clic(app.locator('button[data-op=branch][title^="OU='+dernier.replaceAll(',','\\\\,')+',"]').last())
  },
  async fiche(chemin,nom){
   await s.unite(...chemin);
   await s.clic('Afficher le contenu');
   await s.clic(nom);
   await s.clic(s.op('detail'))
  },
  // Un profil du carnet, saisi dans la fenêtre de connexion.
  async connecter(user){
   await page.locator('#accessLogin').click();
   const fenetre=page.locator('#accessDialog');
   await fenetre.locator('#accessUser').fill(user);
   await fenetre.locator('#accessPassword').fill('valeur-fictive');
   await s.apres(()=>fenetre.locator('#accessSubmit').click());
   await fenetre.waitFor({state:'hidden'})
  },
  // Revenir à la session Windows depuis le bandeau du compte.
  async session(){
   await page.locator('#accessSelect').selectOption('');
   await s.apres(()=>page.locator('#accessUse').click());
   await page.waitForFunction(()=>!wxBusy())
  }
 })
}

// Clés modifiées entre deux photographies de l’annuaire, sans les compteurs.
function ecarts(avant,apres){
 const out=[];
 for(const dn of new Set([...Object.keys(avant),...Object.keys(apres)])){
  if(!avant[dn]||!apres[dn]){out.push((apres[dn]?'+ ':'- ')+dn);continue}
  for(const cle of new Set([...Object.keys(avant[dn]),...Object.keys(apres[dn])]))
   if(!['usn','whenChanged'].includes(cle)&&JSON.stringify(avant[dn][cle])!==JSON.stringify(apres[dn][cle]))out.push(dn.split(',')[0]+' '+cle)
 }
 return out
}

const scenarios={
 async index(s){
  const postes='OU=Postes,'+BASE,dossier=fs.mkdtempSync(path.join(os.tmpdir(),'waptext-recette-'));
  const releve=(op,cle='survey')=>s.app.locator('[data-op='+op+'][data-key='+cle+']');
  const recenser=async()=>{
   await s.unite('Postes');
   await s.clic(s.op('deskScopeCensus'));await s.clic(s.op('deskCensusStart'));
   for(let n=0;n<12&&!await s.op('deskCensusSave').count();n++)await s.clic(s.op('deskCensusResume'));
   await s.clic(s.op('deskCensusSave'));await s.clic(s.op('deskCensusSaveApply'))
  };
  const exporter=async(cle,nom)=>{
   const fichier=path.join(dossier,nom);
   await s.clic(releve('deskCensusExport',cle));await s.banc({op:'fichier',chemin:fichier});await s.clic(s.op('deskCensusExportSave'));
   assert.match(await s.lire('.export-receipt'),/Fichier enregistré et vérifié/);
   return JSON.parse(fs.readFileSync(fichier,'utf8'))
  };
  const comparer=async()=>{
   await s.banc({op:'fichier',chemin:path.join(dossier,'second-compte.json')});
   await s.clic(releve('deskCensusOpen'))
  };
  try{
   await recenser();
   // Un second compte relève la même branche après la modification d’un poste.
   await s.banc({op:'poser',dn:'CN=P990001AA123001,OU=990_AA,OU=SITES,OU=WINDOWS 11,'+postes,attribut:'description',valeurs:['Guichet fictif']});
   await s.banc({op:'avancer',minutes:10});
   await s.connecter('WXDEMO\\tech.delegue');
   await recenser();
   const recu=await exporter('survey','second-compte.json');
   assert.equal(recu.units.length,8);
   assert.doesNotMatch(JSON.stringify(recu),/P990001|990_AA|Guichet|wxdemo/);
   await s.session();
   await s.clic('Espace local');await s.clic('Hors connexion');
   await comparer();
   const apercu=await s.lire('.ad-desk');
   assert.match(apercu,/Fusionner le relevé privé de 8 unités.*1 unités à relire avec votre compte/);
   assert.match(apercu,/OU=990_AA/);assert.doesNotMatch(apercu,/OU=990_BB/);
   await s.vue('index-fusion');
   await s.clic(s.op('deskCensusPlanApply'));
   await s.clic(releve('deskCensusPlan'));await s.clic(s.op('deskCensusPlanApply'));
   await s.clic(s.op('deskCensusNext'));await s.clic(s.op('deskCensusSyncApply'));
   await s.clic('Écarts');
   const audit=await s.lire('.ad-desk');
   assert.match(audit,/0 nouveaux · 0 absents · 1 modifiés/);assert.match(audit,/P990001AA123001 Modifié /);
   // La structure change ensuite. L’avertissement se voit sans rien déplier.
   await s.banc({op:'creer',dn:'OU=SITES,OU=WINDOWS 11,'+postes,nom:'990_CC'});
   await s.clic('Explorateur AD');
   await recenser();
   assert.match(await s.lire('.ad-desk'),/Relevé précédent incompatible.*Préparer le relevé local seul/);
   assert.equal(await releve('deskCensusExport').count(),0);
   await s.vue('index-incompatible');
   assert.equal((await exporter('localSurvey','local.json')).units.length,9);
   await comparer();
   assert.match(await s.statut(),/Relevé de synchronisation invalide/);
   assert.deepEqual(await s.ecritures(),[]);
  }finally{fs.rmSync(dossier,{recursive:true,force:true})}
 },

 async sauvegardes(s){
  const natures=async()=>(await s.banc({op:'copies'})).map(c=>c.split(' ')[0]).sort();
  await s.unite('Postes');
  await s.clic(s.op('deskBase'));
  await s.clic('Espace local');await s.clic('Entretien');
  const reglage=s.app.locator('form',{has:s.page.locator('[data-op=deskBackupSettings]')});
  await reglage.locator('[name=backupEnabled]').selectOption('true');
  await reglage.locator('[name=backupMax]').fill('1');
  await reglage.locator('[name=backupHours]').fill('1');
  await s.clic(s.op('deskBackupSettings'));
  assert.match(await s.lire('.ad-desk .ws-alert'),/Cadence de 1 h.*Conserver 1 sauvegardes au lieu de 30/);
  await s.clic(s.op('deskBackupSettingsApply'));
  // Une copie manuelle, puis sa restauration, qui protège l’état remplacé.
  await s.clic(s.op('deskBackupCreate'));await s.clic(s.op('deskBackupCreateApply'));
  await s.clic(s.op('deskBackupRestore'));await s.clic(s.op('deskBackupRestoreApply'));
  assert.deepEqual(await natures(),['manual','safety']);
  // Une fiche reste ouverte pendant toute l’échéance.
  await s.clic('Explorateur AD');
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  await s.banc({op:'patienter',minutes:58});
  assert.deepEqual(await natures(),['manual','safety']);
  await s.banc({op:'patienter',minutes:4});
  assert.deepEqual(await natures(),['auto','safety']);
  await s.clic('Actualiser la fiche');
  // Fermeture, cinq heures sans contrôle, puis réouverture. Une seule copie
  // rattrape le retard, sans passer par la vue Entretien.
  const avant=await s.banc({op:'copies'});
  await s.banc({op:'avancer',minutes:300});
  assert.deepEqual(await s.banc({op:'copies'}),avant);
  await s.banc({op:'rouvrir'});await s.ouvrir();
  await s.banc({op:'patienter',minutes:1});
  const apres=await s.banc({op:'copies'});
  assert.deepEqual(await natures(),['auto','safety']);
  assert.deepEqual(apres.filter(c=>c.startsWith('safety')),avant.filter(c=>c.startsWith('safety')));
  assert.notDeepEqual(apres,avant);
  await s.clic('Espace local');await s.clic('Entretien');
  assert.match(await s.bloc('Actualiser la liste'),/2 sauvegarde\(s\) vérifiée\(s\) · 0 illisible\(s\)/);
  await s.vue('sauvegardes');
 },

 async attributs(s){
  const jetable='CN=Jetable Actif,OU=Unité pleine,OU=Essais,'+BASE,ouvrir=()=>s.fiche(['Essais','Unité pleine'],'Jetable Actif');
  await s.banc({op:'poser',dn:jetable,attribut:'employeeID',valeurs:['DEMO-001']});
  const lecture=s.app.locator('.ad-field-read'),valeur=s.app.locator('.ad-directoryEdit [name=value]').first();
  const relire=async champ=>{
   await s.deplier('Relire un champ technique');
   await lecture.locator('select').selectOption(champ);
   await s.clic('Relire la valeur');
   return s.lire('.ad-read-result')
  };
  const preparer=async texte=>{await valeur.fill(texte);await s.clic(s.op('prepareDirectoryEdit'))};
  await ouvrir();
  const avant=await s.photo();
  assert.match(await relire('employeeID'),/1 à 16 unités UTF-16 · limite du schéma.*Valeur présente.*DEMO-001/i);
  await s.bouton('Corriger ce champ').click();

  // Un texte collé trop long n’est ni coupé ni envoyé.
  await s.coller(valeur,'DEMO-000000000017');
  assert.equal(await valeur.inputValue(),'');
  assert.match(await s.statut(),/17 caractères avec cet ajout, 16 au maximum. Rien n’a été inséré/);
  await s.vue('attributs-collage');
  // La limite publiée par le schéma prime sur celle du formulaire.
  const borne=max=>s.banc({op:'poser',dn:'CN=employeeID,CN=Schema,CN=Configuration,DC=wxdemo,DC=local',attribut:'rangeUpper',valeurs:[max]});
  await borne('8');
  await preparer('DEMO-0002');
  assert.match(await s.statut(),/de 1 à 8 unités UTF-16/);
  await borne('16');
  // Une extension absente du schéma n’est ni lue ni proposée.
  assert.match(await relire('extensionAttribute15'),/Champ absent du schéma de cet annuaire/);
  assert.equal(await s.bouton('Corriger ce champ').count(),0);
  assert.deepEqual(ecarts(avant,await s.photo()),[]);

  // Un changement arrivé entre l’aperçu et l’envoi reste intact.
  await relire('employeeID');await s.bouton('Corriger ce champ').click();await preparer('DEMO-002');
  assert.match(await s.lire('.ad-edit-plan'),/Avant Après employeeID DEMO-001 DEMO-002/);
  await s.banc({op:'poser',dn:jetable,attribut:'employeeID',valeurs:['AUTRE-01']});
  assert.match(await s.question(s.op('directoryEdit')),/Avant Après employeeID DEMO-001 DEMO-002 Compte utilisé · tech\.session · session Windows/);
  assert.match(await s.accepter(),/Objet, valeur ou contrôleur modifié/);
  assert.deepEqual(await s.constat(jetable,'employeeID'),['AUTRE-01']);
  assert.deepEqual(await s.ecritures(),[]);

  // Une fiche fraîche montre la valeur de l’autre opérateur, puis l’écriture passe.
  await ouvrir();
  assert.match(await relire('employeeID'),/AUTRE-01/);
  await s.bouton('Corriger ce champ').click();await preparer('DEMO-003');
  await s.question(s.op('directoryEdit'));
  assert.match(await s.accepter(),/Modification vérifiée sur le contrôleur d’écriture/);
  assert.deepEqual(await s.constat(jetable,'employeeID'),['DEMO-003']);
  assert.deepEqual(ecarts(avant,await s.photo()),['CN=Jetable Actif employeeID']);
  assert.equal((await s.ecritures()).length,1);

  // Contrôleurs injoignables : la commande échoue et la valeur relue disparaît.
  assert.match(await relire('employeeID'),/DEMO-003/);
  for(const n of [1,2,3])await s.banc({op:'joignable',controleur:'srv-demo'+n+'.wxdemo.local',present:false});
  await s.clic('Actualiser la fiche');
  assert.match(await s.statut(),/inaccessible/);
  assert.equal(await s.app.locator('.ad-read-result').count(),0);
 },

 async options(s){
  const cible=compte('Dominique Essai'),plan=s.app.locator('details.ad-accountHarden');
  const choisir=async(...noms)=>{
   await s.deplier('Options de sécurité du compte');
   for(const nom of noms)await plan.getByLabel(nom).check();
   await s.clic(s.op('prepareAccountHarden'))
  };
  const trois=['Interdire la délégation du compte','Exiger un mot de passe','Exiger la préauthentification Kerberos'];
  await s.fiche(['Utilisateurs','Accueil'],'Dominique Essai');
  const avant=await s.photo();
  await choisir(...trois);
  const apercu=await s.lire('.ad-edit-plan');
  assert.match(apercu,/non délégable · Non → Oui.*facultatif · Oui → Non.*Kerberos facultative · Oui → Non/);
  assert.match(apercu,/Indicateurs avant · 4260384 Indicateurs après · 1114624/);
  await s.vue('options');
  // Deux abandons : dans la question native, puis depuis l’aperçu.
  await s.question(s.op('accountHarden'));
  assert.match(await s.refuser(),/Opération annulée/);
  await s.clic(s.op('cancelEditPlan'));
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  // Accord : trois indicateurs changent, le mot de passe sans échéance reste.
  await choisir(...trois);
  assert.match(await s.question(s.op('accountHarden')),/Compte sensible, non délégable Non Oui Mot de passe facultatif Oui Non/);
  assert.match(await s.accepter(),/Modification vérifiée sur le contrôleur d’écriture/);
  assert.deepEqual(await s.constat(cible,'userAccountControl'),['1114624']);
  assert.deepEqual(ecarts(avant,await s.photo()),['CN=Dominique Essai userAccountControl']);
  assert.equal((await s.ecritures()).length,1);
  // La délégation retirée après l’aperçu arrête l’envoi.
  const camille=compte('Camille Exemple');
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  await choisir(trois[0]);
  await s.banc({op:'retirerDelegation',dn:camille});
  await s.question(s.op('accountHarden'));
  assert.match(await s.accepter(),/Délégation non confirmée/);
  assert.deepEqual(await s.constat(camille,'userAccountControl'),['512']);
  // Une réponse perdue reste incertaine, sans second envoi.
  await s.fiche(['Utilisateurs','Technique'],'Sacha Démo');
  await choisir(trois[0]);
  await s.banc({op:'reponsePerdue'});
  await s.question(s.op('accountHarden'));
  assert.match(await s.accepter(),/Réponse interrompue ou inconnue. Vérifiez dans l’annuaire/);
  assert.equal((await s.ecritures()).length,1);
  // Le journal daté reprend ces quatre issues, sans nommer ni compte ni contrôleur.
  await s.apres(()=>s.page.evaluate(()=>show('Operations')));
  const journal=s.page.locator('.op-journal'),lignes=()=>journal.locator('tbody tr').evaluateAll(l=>l.map(r=>[...r.cells].slice(1).map(c=>c.textContent).join(' · ')));
  const geste='Annuaire · Renforcement des options du compte AD · – · ';
  assert.deepEqual(await lignes(),[geste+'Confirmée · Non confirmé · Réponse perdue ou incomplète',geste+'Confirmée · Échec · Droit non confirmé',
   geste+'Confirmée · Vérifié · –',geste+'Annulée · – · Annulée par l’utilisateur']);
  assert.doesNotMatch(await journal.innerText(),/Camille|Dominique|Sacha|srv-|wxdemo/i);
  await s.vue('journal');
  await s.apres(()=>journal.getByRole('button',{name:'WAPT · 0',exact:true}).click());
  assert.deepEqual(await lignes(),[]);
  await s.apres(()=>journal.getByRole('button',{name:'Effacer le journal',exact:true}).click());
  await s.apres(()=>journal.getByRole('button',{name:'Annuler',exact:true}).click());
  await s.apres(()=>journal.getByRole('button',{name:'Toutes · 4',exact:true}).click());
  await s.apres(()=>journal.getByRole('button',{name:'Effacer le journal',exact:true}).click());
  assert.match(await journal.locator('.ws-alert').innerText(),/Effacer définitivement 4 lignes/);
  await s.apres(()=>journal.getByRole('button',{name:'Effacer',exact:true}).click());
  assert.deepEqual(await lignes(),[]);assert.deepEqual(await s.ecritures(),[]);
 },

 async appartenances(s){
  // De l’utilisateur vers son groupe principal, qui n’est pas un lien direct.
  await s.fiche(['Utilisateurs','Technique'],'Alex Principal');
  assert.match(await s.bloc('Groupes directs · 0'),/^Groupes directs · 0 Liste complète Lire les groupes imbriqués/);
  await s.clic('Lire les groupes imbriqués');
  const groupes=await s.bloc('Groupes imbriqués · 0');
  assert.match(groupes,/Groupe principal · GG Équipe Groupes › Applications/);assert.doesNotMatch(groupes,/Lecture partielle/);
  // Retour depuis ce groupe. Les deux listes restent séparées.
  await s.fiche(['Groupes','Applications'],'GG Équipe');
  await s.clic('Lire les membres par groupe principal');
  const principaux=await s.bloc('Membres par groupe principal · 1',900);
  assert.match(principaux,/Alex Principal Utilisateurs › Technique/);assert.doesNotMatch(principaux,/Sacha/);
  assert.match(await s.bloc('Membres directs · 1',200),/^Membres directs · 1 Liste complète Nom, unité et chemin Annuaire Retrait Sacha Démo Utilisateurs › Technique /);
  // Sur un petit écran, un nom ou une commande ne se coupe jamais au milieu d’un mot.
  await s.page.setViewportSize({width:1366,height:768});
  assert(await s.app.locator('.ad-pane-liens .ws-grid td').evaluateAll(l=>l.length>0&&l.every(n=>n.scrollWidth<=n.clientWidth+1&&n.getBoundingClientRect().height<90)),'liens directs écrasés');
  await s.vue('appartenances');
  // Une unité hors de la branche rend la liste partielle.
  await s.clic('GG Accueil');await s.clic(s.op('detail'));
  assert.match(await s.bloc('Groupes directs · 1',160),/Liste partielle ou indisponible dans ce périmètre/);
  await s.clic('Lire les groupes imbriqués');
  const partiel=await s.bloc('Groupes imbriqués ·');
  assert.match(partiel,/Lecture partielle/);assert.doesNotMatch(partiel,/GG Voisin/);
  // Une liste illisible ne se présente jamais comme vide.
  await s.banc({op:'masquer',dn:groupe('GG Vide'),attribut:'member'});
  await s.clic('GG Vide');await s.clic(s.op('detail'));
  assert.match(await s.bloc('Membres directs · –',180),/Liste non accessible au compte actif. Des liens peuvent exister/);
  await s.vue('appartenances-masquees');
  assert.deepEqual(await s.ecritures(),[]);
 },

 async privileges(s){
  await s.fiche(['Utilisateurs','Technique'],'Morgan Relais');
  await s.clic('Lire les groupes imbriqués');
  await s.deplier('Groupes à privilèges reconnus par SID');await s.deplier('Groupes à vérifier par protection ou par nom');
  const page=await s.bloc('Groupes imbriqués · 3',1500),chemin=nom=>'CN='+nom+',OU=Archives,OU=Groupes,'+BASE+' · Indirect · ';
  assert(page.includes('reconnus par SID · 1 '+chemin('Pilotage du domaine')+'Groupe à privilèges reconnu par SID'));
  assert(page.includes(chemin('GG Ancien pilotage')+'Protection actuelle ou passée (adminCount = 1)'));
  assert(page.includes(chemin('Admins du domaine')+'Nom usuel à vérifier'));
  assert.match(page,/Les chemins lus ne prouvent aucun droit effectif/);
  await s.vue('privileges');
 },

 async creation(s){
  const nom='Accueil, étage 2',form=s.app.locator('.ad-ouCreate form');
  const preparer=async parent=>{
   await s.unite(parent);
   await s.deplier('Créer une sous-unité');await s.deplier('Adresse et bureau');
   for(const [cle,texte] of [['name',nom],['description','Unité fictive'],['street','1 rue Fictive'],['city','Exempleville']])await form.locator('[name='+cle+']').fill(texte);
   await form.locator('[name=requireParentDenial]').check();
   await s.clic(s.op('prepareOuCreate'))
  };
  const avant=await s.photo();
  // Sans refus explicite sur le parent, rien n’est créé.
  await preparer('Utilisateurs');
  assert.match(await s.statut(),/Création bloquée. Refus explicite de supprimer les enfants absent ou invérifiable/);
  assert.deepEqual(ecarts(avant,await s.photo()),[]);
  await preparer('Groupes');
  assert.match(await s.question(s.op('ouCreate')),/Créer l’unité « Accueil, étage 2 »[\s\S]*Unité Absente Accueil, étage 2 OU=Accueil\\, étage 2,OU=Groupes.*Description – Unité fictive/);
  await s.vue('creation');
  assert.match(await s.accepter(),/Unité créée/);
  const dn='OU=Accueil\\, étage 2,OU=Groupes,'+BASE;
  assert.deepEqual(ecarts(avant,await s.photo()),['+ '+dn]);
  for(const [cle,texte] of [['street','1 rue Fictive'],['l','Exempleville'],['description','Unité fictive']])assert.deepEqual(await s.constat(dn,cle),[texte]);
  assert.equal((await s.ecritures()).length,1);
  // La nouvelle unité s’ouvre depuis l’arbre avec son vrai chemin.
  await s.unite(nom);
  assert.match(await s.app.innerText(),/Rechercher dans Accueil, étage 2/);
 },

 async deplacement(s){
  const depart=groupe('GG Mobile'),arrivee=groupe('GG Mobile','Archives'),form=s.app.locator('.ad-groupMove form');
  const guid=await s.banc({op:'guid',dn:depart}),membres=await s.constat(depart,'member');
  const preparer=async()=>{
   await s.fiche(['Groupes','Applications'],'GG Mobile');
   await s.deplier('Déplacer le groupe');
   await form.locator('[name=destination]').selectOption({label:'OU=Archives,OU=Groupes,'+BASE});
   await s.clic(s.op('prepareGroupMove'));
   return s.lire('.ad-edit-plan')
  };
  assert.match(await preparer(),/avec 2 membre\(s\)/);
  // Un membre ajouté après l’aperçu provoque un refus, sans déplacement.
  await s.banc({op:'membre',dn:depart,objet:compte('Dominique Essai'),present:true});
  assert.match(await s.question(s.op('groupMove')),/Unité Applications OU=Applications,OU=Groupes,.*? Archives OU=Archives,OU=Groupes,/);
  assert.match(await s.accepter(),/Catégorie, protection ou membres modifiés. Relisez le groupe/);
  assert.equal(await s.banc({op:'guid',dn:arrivee}),null);assert.deepEqual(await s.ecritures(),[]);
  // Une fiche fraîche reprend le nouveau membre.
  assert.match(await preparer(),/avec 3 membre\(s\)/);
  await s.question(s.op('groupMove'));
  assert.match(await s.accepter(),/Modification vérifiée sur le contrôleur d’écriture/);
  assert.equal(await s.banc({op:'guid',dn:arrivee}),guid);assert.equal(await s.banc({op:'guid',dn:depart}),null);
  assert.deepEqual((await s.constat(arrivee,'member')).sort(),[...membres,compte('Dominique Essai')].sort());
  assert.match(await s.lire('.ad-results'),/GG Mobile.*OU=Archives,OU=Groupes/);
  assert.equal((await s.ecritures()).length,1);
  await s.vue('deplacement');
 },

 async retrait(s){
  const cible='CN=Jetable Inactif,OU=Essais,'+BASE,avant=await s.photo();
  const suppression=s.app.locator('.ad-leafDelete'),examen=()=>s.lire(s.app.locator('.ad-retire').last());
  // Une unité non vide et un compte actif n’ont aucune commande de suppression.
  await s.unite('Essais','Unité pleine');
  await s.clic(s.op('adRetireUnit'));
  assert.match(await examen(),/Retrait bloqué/);assert.equal(await suppression.count(),0);
  await s.fiche(['Essais','Unité pleine'],'Jetable Actif');
  await s.clic(s.op('adRetireAccount'));
  assert.match(await examen(),/La suppression est réservée aux comptes désactivés sans groupe direct/);
  assert.equal(await suppression.count(),0);
  const preparer=async()=>{
   await s.fiche(['Essais'],'Jetable Inactif');
   await s.clic(s.op('adRetireAccount'));
   const bouton=await s.montrer(s.op('adRetireLeaf'));
   for(const nom of ['approved','backup'])await suppression.locator('[name='+nom+']').check();
   await suppression.locator('[name=confirm]').fill('SUPPRIMER');
   await s.apres(()=>bouton.click());
   return s.question(s.op('leafDelete'))
  };
  // Une confirmation restée ouverte trop longtemps ne supprime rien.
  assert.match(await preparer(),/Supprimer définitivement le compte utilisateur « Jetable Inactif »/);
  await s.vue('retrait');
  await s.banc({op:'patienter',minutes:3});
  assert.match(await s.accepter(),/Confirmation expirée\. Relancez la demande\./);
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  // Une seule fiche disparaît. Le parent et les voisins restent identiques.
  await preparer();
  assert.match(await s.accepter(),/Suppression vérifiée sur le contrôleur/);
  assert.deepEqual(ecarts(avant,await s.photo()),['- '+cible]);
  assert.equal((await s.ecritures()).length,1);
 },

 async droits(s){
  const aide=s.app.locator('.ad-rights');
  await s.deplier('Quelles autorisations pour chaque opération');
  await aide.locator('#ad-rightsSearch').fill('Renforcer');
  assert.match(await s.lire(aide),/1 sur 63/);
  await aide.locator('#ad-rightsCopy').click();
  await s.page.waitForFunction(()=>window.copie);
  const lignes=(await s.page.evaluate(()=>copie)).trim().split('\r\n');
  assert.equal(lignes.length,2);assert.match(lignes[1],/^Renforcer les options de sécurité\tAnnuaire\tModification\t/);
  // La même fiche, lue par un profil délégué puis par un profil restreint.
  const titre='Droits sur les champs de la fiche',avant=await s.photo();
  await s.connecter('WXDEMO\\tech.delegue');
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  assert.match(await s.bloc(titre,80),/23 sur 23 signalés modifiables/);
  await s.connecter('WXDEMO\\tech.restreint');
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  const restreint=await s.bloc(titre,500);
  assert.match(restreint,/inconnus. La liste des attributs modifiables est absente ou incomplète/);
  assert.match(restreint,/Réactivation \(userAccountControl\) · écriture inconnue/);
  assert.doesNotMatch(restreint,/signalés modifiables/);
  await s.vue('droits-restreint');
  assert.deepEqual(ecarts(avant,await s.photo()),[]);
 },

 async controleurs(s){
  const live=s.app.locator('.ad-health-live'),etats=await s.banc({op:'controleurs'});
  const relever=()=>s.clic('Lire l’état des contrôleurs');
  const choisir=async(...noms)=>{
   await s.deplier('Services et réplication entrante');
   for(const nom of noms)await live.getByRole('checkbox',{name:nom+'.wxdemo.local'}).check();
   await live.locator('[name=confirmed]').check();
   await s.clic('Contrôler la sélection')
  };
  await s.deplier('État des contrôleurs');
  await relever();await choisir('srv-demo2','srv-demo3');
  // Une ligne par contrôleur, le détail replié. Un clic l’ouvre.
  assert(!await s.app.getByText('NTDS',{exact:true}).first().isVisible());
  await s.vue('controleurs');
  const ouvrirTous=async()=>{for(const fermes=s.app.locator('.ad-dc:not([open])>summary');await fermes.count();)await fermes.first().click()};
  await ouvrirTous();
  const page=(await s.lire('.ad-health')).toLowerCase();
  for(const source of etats.slice(1)){
   const vue=page.slice(page.lastIndexOf(source.nom+' ntds'));
   assert.equal(source.services.length,6);
   for(const [nom,etat] of source.services)assert(vue.includes((nom+' '+etat).toLowerCase()),source.nom+' '+nom);
   for(const lien of source.voisins||[])assert(vue.includes([lien.partner,lien.success,lien.attempt,lien.failures,lien.code].join(' ').toLowerCase()));
   if(!source.voisins)assert.match(vue,/réplication inconnue. vérifiez les droits et l’accès au contrôleur/)
  }
  // Deux relevés de suite en échec : le filtre ne garde que ce contrôleur, au clavier comme à la souris.
  await choisir('srv-demo2','srv-demo3');
  const noms=()=>s.app.locator('.ad-dc>summary>strong').evaluateAll(l=>l.filter(n=>n.offsetParent).map(n=>n.textContent.split('.')[0]));
  const filtre=s.app.getByRole('checkbox',{name:/Échecs répétés seulement · 1 contrôleur/});
  assert.deepEqual(await noms(),['srv-demo1','srv-demo2','srv-demo3']);
  await filtre.press('Space');assert.deepEqual(await noms(),['srv-demo2']);await s.app.locator('.ad-dc-failing>summary').press('Enter');
  assert.match(await s.lire('.ad-dc[open]'),/srv-demo1.wxdemo.local en échec sur 2 relevés de suite/);await s.vue('controleurs-echecs');
  await filtre.click();assert.equal((await noms()).length,3);
  // Une source devenue injoignable perd son état. L’autre garde le sien.
  await s.banc({op:'joignable',controleur:'srv-demo2.wxdemo.local',present:false});
  await choisir('srv-demo2','srv-demo3');
  // Le relevé précédent reste comparable, jamais affiché comme l’état présent.
  assert.match(await s.lire('.ad-dc:has(strong:text-is("srv-demo2.wxdemo.local"))'),/1 changement/);
  await s.app.locator('.ad-dcs').scrollIntoViewIfNeeded();await s.vue('controleurs-lignes');await ouvrirTous();await s.deplier('Horloges et indicateurs');
  const suite=await s.lire('.ad-health');
  assert.match(suite,/srv-demo2.wxdemo.local Lecture indisponible · état inconnu/i);assert.match(suite,/Sans réponse maintenant, lu au relevé du/);
  assert.doesNotMatch(suite,/srv-demo2.wxdemo.local NTDS/i);assert.match(suite,/srv-demo3.wxdemo.local NTDS/i);
  await s.vue('controleurs-muet');
  await s.banc({op:'joignable',controleur:'srv-demo2.wxdemo.local',present:true});
  // Une sélection vieille de plus de deux minutes n’est plus acceptée.
  await relever();await s.banc({op:'patienter',minutes:3});await choisir('srv-demo1');
  assert.match(await s.statut(),/Sélectionnez de nouveau l’élément/);
  assert.doesNotMatch(await s.lire('.ad-health'),/srv-demo1.wxdemo.local NTDS/i);
  assert.deepEqual(await s.banc({op:'controleurs'}),etats);
  assert.deepEqual(await s.ecritures(),[]);
 },

 // Le refus vient de Rust, même pour un message envoyé sans passer par la page.
 // Trois volets côte à côte, une fiche en onglets, un chemin copié et un homonyme refusé.
 async volets(s){
  const {page,app}=s,zone=nom=>app.locator('.ad-zone-'+nom),boite=async nom=>zone(nom).boundingBox();
  await s.unite('Utilisateurs','Technique');await s.clic('Afficher le contenu');
  const liste=()=>app.locator('.ad-results tbody tr');
  assert(await liste().count()>1);
  // Les lignes trouvées se voient sans défiler, même sur un petit écran.
  const lignes=()=>page.evaluate(()=>{const m=document.querySelector('main').getBoundingClientRect(),t=document.querySelector('#Annuaire .ad-results tbody tr').getBoundingClientRect();return t.top>=m.top&&t.bottom<=m.bottom});
  await page.setViewportSize({width:1366,height:768});await s.clic('Afficher le contenu');
  await page.waitForFunction(()=>!wxBusy());assert(await lignes(),'résultats hors de vue');await s.vue('volets-resultats');
  await s.clic('Sacha Démo');
  // La liste se resserre à côté de la fiche. La ligne ouverte reste à l’écran.
  assert(await page.evaluate(()=>{const m=document.querySelector('main').getBoundingClientRect(),t=document.querySelector('#Annuaire .ad-results [aria-current=true]').closest('tr').getBoundingClientRect();return t.top>=m.top-1&&t.bottom<=m.bottom+1}),'ligne ouverte hors de l’écran');
  // Un aperçu n’a pas encore d’onglet.
  assert.equal(await app.getByRole('tab').count(),0);
  await s.clic(s.op('detail'));
  for(const [largeur,hauteur] of [[1366,768],[1920,1080],[1200,700]]){
   await page.setViewportSize({width:largeur,height:hauteur});
   const [a,l,f]=[await boite('tree'),await boite('list'),await boite('card')];
   assert(a.x+a.width<=l.x&&l.x+l.width<=f.x&&f.x+f.width<=largeur,'volets côte à côte à '+largeur);
   assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true)
  }
  await page.setViewportSize({width:1366,height:768});await s.vue('volets');
  // Une seule partie visible, le nom d’abord et le chemin replié.
  assert.deepEqual(await app.getByRole('tab').allTextContents(),['État','Actions','Groupes et membres','Détails']);
  assert.equal(await app.locator('.ad-pane:visible').count(),1);
  assert.equal(await app.locator('.ad-card h2').first().innerText(),'Sacha Démo');
  const chemin=app.locator('.ad-card>.ad-dn');
  assert.equal(await chemin.locator('code').isVisible(),false);
  await chemin.locator('summary').click();await chemin.getByRole('button',{name:'Copier le chemin'}).click();
  await page.waitForFunction(()=>!wxBusy());
  // Flèches entre les onglets, un seul dans l’ordre de tabulation.
  await app.getByRole('tab',{name:'État'}).focus();
  for(const [touche,nom] of [['ArrowRight','Actions'],['End','Détails'],['ArrowRight','État'],['ArrowLeft','Détails'],['Home','État']]){
   await page.keyboard.press(touche);
   assert.equal(await app.locator('.ad-tabs>[aria-selected=true]').innerText(),nom);
   assert.equal(await page.evaluate(()=>document.activeElement.textContent),nom);
   assert.equal(await app.locator('.ad-tabs>[tabindex="0"]').count(),1)
  }
  // Ajout et retrait partent du même panneau. Deux groupes du même nom sont refusés sans aperçu.
  await s.banc({op:'ajouter',dn:'OU=Archives,OU=Groupes,'+BASE,nom:'GG Vide',classe:'group',compte:'GG Vide 2'});
  const avant=await s.photo();
  await s.onglet('Groupes et membres');
  const panneau=app.locator('.ad-membership');
  await s.deplier('Gérer les groupes directs');
  await panneau.locator('[name=lookup]').fill('GG Vide');
  await s.apres(()=>panneau.locator('[data-op=groupLookup]').click());
  assert.match(await s.statut(),/Aucun résultat unique/);
  assert.equal(await panneau.locator('[data-op=groupAdd]:visible:enabled').count(),0);
  assert.deepEqual(ecarts(avant,await s.photo()),[]);
  await s.vue('volets-homonyme');
  // F6 fait le tour des volets, dans les deux sens.
  const ici=()=>page.evaluate(()=>document.activeElement.className.match(/ad-zone-(\w+)/)?.[1]);
  await zone('card').focus();
  for(const [touche,nom] of [['F6','tree'],['F6','list'],['F6','card'],['Shift+F6','list']]){await page.keyboard.press(touche);assert.equal(await ici(),nom)}
  // Fermer la fiche rend la ligne quittée.
  await s.clic('Fermer la fiche');
  assert.equal(await s.ligne(),'Sacha Démo');
  assert.equal(await zone('card').count(),0);
  // Petite fenêtre : la fiche passe devant, avec un retour vers la même ligne.
  await page.setViewportSize({width:900,height:600});
  await s.clic('Sacha Démo');await s.clic(s.op('detail'));
  assert.deepEqual([await zone('tree').isVisible(),await zone('list').isVisible(),await zone('card').isVisible()],[false,false,true]);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await s.vue('volets-900');
  await s.clic('Fermer la fiche');
  assert(await zone('list').isVisible());
  assert.equal(await s.ligne(),'Sacha Démo');
  assert.deepEqual(await s.ecritures(),[])
 },

 // Les repères de l’annuaire : bannière, portée, en-têtes, âge, états de lecture, compteurs, droits.
 async retouches(s){
  const {page,app}=s,banniere=()=>s.lire('.ad-banner'),portee=()=>s.lire('.ad-scope');
  const prefs=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  // (a) Lecture ou modification, et l’unité concernée.
  assert.match(await banniere(),/^Lecture et modification · DEMO 00$/i);
  await s.unite('Utilisateurs','Accueil');assert.match(await banniere(),/· Accueil$/i);
  // (d) La portée est écrite avant le champ de recherche, et suit les choix.
  assert(await app.locator('.ad-query').evaluate(n=>!!(n.querySelector('.ad-scope').compareDocumentPosition(n.elements.namedItem('query'))&4)));
  await app.locator('.ad-query [name=kind]').selectOption('user');await app.locator('.ad-query [name=recursive]').uncheck();
  assert.match(await portee(),/utilisateurs · unité seule/);
  await app.locator('.ad-query [name=recursive]').check();assert.match(await portee(),/unité et sous-unités/);
  // (f) L’unité parente et ce qui en a été lu sont dits dans la création, puis dans l’aperçu.
  await s.deplier('Créer une sous-unité');
  const creation=app.locator('.ad-ouCreate');
  assert.match(await s.lire(creation),/Unité parente OU=Accueil,OU=Utilisateurs,OU=990001-DEMO Exempleville.*(Sous-unités non lues|Sous-unités lues le)/);
  // (i) Le compteur suit la saisie et annonce la limite.
  const nom=creation.locator('[name=name]'),compte_=creation.locator('.ad-count').first();
  await nom.fill('Unité neuve');assert.equal(await compte_.innerText(),'11 / '+await nom.getAttribute('maxlength')+' caractères');
  await nom.fill('U'.repeat(+await nom.getAttribute('maxlength')));assert.match(await compte_.innerText(),/limite atteinte$/);
  await nom.evaluate(n=>{n.value='U'.repeat(n.maxLength+3);n.dispatchEvent(new Event('input',{bubbles:true}))});
  assert.match(await compte_.innerText(),/au maximum\. Raccourcissez la valeur\.$/);
  const verifier=creation.locator('[data-op=prepareOuCreate]');
  assert(await verifier.isDisabled());assert.match(await verifier.evaluate(b=>wxMessages.reason(b)),/dépasse sa limite/);
  // Une description correcte ne rouvre pas le bouton tant que le nom est trop long.
  await creation.locator('[name=description]').fill('Essai');assert(await verifier.isDisabled());
  await creation.locator('[name=description]').fill('');
  await nom.fill('Unité neuve');assert(await verifier.isEnabled());
  await s.apres(()=>verifier.click());
  assert.match(await s.lire('.ad-edit-plan'),/Unité parente OU=Accueil,OU=Utilisateurs/);
  await s.vue('retouches-creation');await s.clic('Annuler');
  // Le filtre LDAP se compte en octets : une lettre accentuée en prend deux.
  const ldap=app.locator('.ad-ldap');await s.deplier(/filtre LDAP/i);
  await ldap.locator('textarea').fill('(cn='+'é'.repeat(520)+')');
  assert(await ldap.locator('[data-op=ldapSearch]').isDisabled());assert.match(await s.lire(ldap.locator('.ad-count')),/1045 octets pour 1024/);
  await ldap.locator('textarea').fill('(cn=Camille*)');assert(await ldap.locator('[data-op=ldapSearch]').isEnabled());assert.match(await portee(),/filtre LDAP prêt/);
  await ldap.locator('textarea').fill('');
  // (e) Les droits se filtrent par profil.
  await s.deplier('Quelles autorisations pour chaque opération');
  const droits=app.locator('.ad-rights'),profils=()=>droits.locator('tbody tr:visible').evaluateAll(l=>l.map(r=>r.cells[3].textContent));
  const tous=await profils(),choix=[...new Set(tous)];assert(choix.length>2);
  await droits.locator('.tw-funnel[aria-label="Filtrer Profil"]').click();
  const valeurs=page.locator('#wxTableFilter .tw-values label');assert.equal(await valeurs.count(),choix.length);
  await valeurs.filter({hasText:choix[0]}).first().click();await page.locator('#wxTableFilter button[type=submit]').click();
  assert.deepEqual(await profils(),tous.filter(t=>t===choix[0]));
  await s.vue('retouches-droits');await droits.locator(':scope>summary').click();
  // (b) (g) (h) Une longue liste : l’en-tête, la sélection et l’état de lecture restent en vue.
  for(let i=0;i<60;i++)await s.banc({op:'ajouter',dn:'OU=Accueil,OU=Utilisateurs,'+BASE,nom:'Essai '+String(i).padStart(3,'0'),classe:'user',compte:'essai'+i});
  await s.clic('Afficher le contenu');
  assert.match(await s.lire('.ad-zone-list'),/Lecture complète/);
  const table=app.locator('.ad-results .tw-holder'),tete=table.locator('thead th').nth(1);
  await table.evaluate(n=>{n.scrollIntoView({block:'start'});n.scrollTop=n.scrollHeight});
  const cadre=await table.boundingBox(),entete=await tete.boundingBox();
  assert(entete.y>=cadre.y-1&&entete.y<cadre.y+40,'en-tête hors de vue');
  const barre=await app.locator('.ad-zone-list .ad-selection.actions').boundingBox();
  assert(barre.y>=0&&barre.y+barre.height<=page.viewportSize().height,'barre de sélection hors de vue');
  // Ni l’en-tête ni une ligne ne passe devant la barre, et elle ne cache pas l’en-tête.
  const devant=l=>l.evaluate(n=>{const r=n.getBoundingClientRect();return [.2,.5,.8].every(y=>n.contains(document.elementFromPoint(r.left+14,r.top+r.height*y)))});
  assert(await devant(app.locator('.ad-zone-list .ad-selection.actions')),'barre de sélection recouverte');
  assert(await devant(tete),'en-tête recouvert');
  const recus=await page.evaluate(()=>window.recus);
  assert.match(await s.lire('.ad-zone-list'),/à l’instant|il y a/);assert.equal(await page.evaluate(()=>window.recus),recus);
  await s.vue('retouches-liste');
  // Retour à la même ligne, au même défilement.
  const cible=table.locator('button[data-op=peek]').last(),texte=await cible.innerText();
  await cible.scrollIntoViewIfNeeded();const haut=await table.evaluate(n=>n.scrollTop);await s.apres(()=>cible.click());
  await s.clic(s.op('detail'));await s.clic('Fermer la fiche');
  assert.equal(await s.ligne(),texte);
  assert(Math.abs(await table.evaluate(n=>n.scrollTop)-haut)<8,'ligne perdue');
  // (c) L’âge du mot de passe, la prochaine échéance et la complétude de la fiche.
  await s.clic('Camille Exemple');await s.clic(s.op('detail'));
  assert.match(await s.lire('.ad-pane-etat'),/Âge du mot de passe \d+ jours? Prochaine échéance .+ Lecture de la fiche Complète/i);
  // (a) La consultation seule et les fonctions coupées changent la bannière.
  await page.evaluate(()=>{document.getElementById('wxFeatures').open=true});await page.waitForFunction(()=>document.querySelector('[data-feature]'));
  const ecrire=await page.evaluate(()=>[...document.querySelectorAll('[data-feature]')].map(n=>n.dataset.feature));
  await prefs(ecrire);assert.match(await banniere(),/^Lecture seule ·/i);await prefs([]);assert.match(await banniere(),/^Lecture et modification/i);
  await page.evaluate(()=>{document.getElementById('wxFeatures').open=false});
  // (g) Une liste masquée le dit. Une fiche presque illisible propose un autre compte.
  for(const attribut of ['userAccountControl','pwdLastSet','accountExpires','memberOf','msDS-User-Account-Control-Computed','msDS-UserPasswordExpiryTimeComputed'])await s.banc({op:'masquer',dn:compte('Camille Exemple'),attribut});
  await s.connecter('WXDEMO\\tech.delegue');
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  assert.match(await s.lire('.ad-blind'),/Fiche peu lisible avec ce compte/);
  await s.onglet('Groupes et membres');assert.match(await s.lire('.ad-pane-liens'),/Liste masquée/);await s.vue('retouches-illisible');
  await app.getByRole('button',{name:'Relire avec un autre compte'}).click();
  await page.locator('#accessDialog').waitFor();
  await page.locator('#accessUser').fill('WXDEMO\\tech.restreint');await page.locator('#accessPassword').fill('valeur-fictive');
  await page.locator('#accessSubmit').click();await page.locator('#accessDialog').waitFor({state:'hidden'});
  await page.waitForFunction(()=>document.querySelector('#Annuaire .ad-card h2')?.textContent==='Camille Exemple'&&!wxBusy());
  assert.deepEqual(await s.ecritures(),[])
 },

 // Cinq mille comptes : la liste défile d’un bout à l’autre, et la fiche rend la ligne quittée.
 async cinqMille(s){
  const {page,app}=s,duree={};
  await s.banc({op:'peupler',dn:'OU=Essais,'+BASE,nombre:5000});
  await s.unite('Essais');await app.locator('.ad-query [name=kind]').selectOption('user');
  const chrono=async(nom,run)=>{const t=Date.now();await run();duree[nom]=Date.now()-t};
  // Programme d’essai non optimisé, machine partagée : seule cette lecture a plus de temps.
  await chrono('liste',()=>s.apres(()=>s.op('list').click(),90000));
  const total=+(await s.lire('.ad-zone-list')).match(/(\d+) sur \1 objets/)[1];assert(total>=5000);
  // Toutes les lignes sont là. Seules celles à l’écran sont dessinées.
  const liste=app.locator('.ad-results .tw-holder');
  assert.equal(await app.locator('#ad-resultatsTable').getAttribute('aria-rowcount'),String(total+1));
  assert(await app.locator('.ad-results tbody tr').count()<120);
  await liste.evaluate(n=>{n.scrollTop=n.scrollHeight/2});await page.waitForFunction(()=>+document.querySelector('.ad-results tbody tr[data-index]').dataset.index>2000);
  const ligne=app.locator('.ad-results button[data-op=peek]').nth(12),nom=await ligne.innerText(),haut=await liste.evaluate(n=>n.scrollTop);
  await chrono('apercu',()=>s.apres(()=>ligne.click()));await chrono('fiche',()=>s.clic(s.op('detail')));
  assert.equal(await app.locator('.ad-results [aria-current=true]').innerText(),nom);
  assert(await liste.evaluate(n=>{const a=n.getBoundingClientRect(),b=n.querySelector('[aria-current=true]').getBoundingClientRect();return b.top>=a.top&&b.bottom<=a.bottom+1}),'ligne ouverte hors de vue');
  await s.vue('cinq-mille');
  await chrono('retour',()=>s.clic('Fermer la fiche'));
  assert.equal(await s.ligne(),nom);
  assert(Math.abs(await liste.evaluate(n=>n.scrollTop)-haut)<400,'liste repartie ailleurs');
  console.log('cinqMille · '+Object.entries(duree).map(([k,v])=>k+' '+v+' ms').join(', '));
  assert.deepEqual(await s.ecritures(),[])
 },

 // D’un responsable à l’autre, sans recopie, avec un homonyme rangé ailleurs.
 async equipe(s){
  const {page,app}=s,titre=()=>app.locator('.ad-card h2').first().innerText(),bloc=()=>s.lire('.ad-team');
  await s.banc({op:'poser',dn:compte('Sacha Démo','Technique'),attribut:'manager',valeurs:[compte('Morgan Relais','Technique')]});
  await s.banc({op:'ajouter',dn:'OU=Accueil,OU=Utilisateurs,'+BASE,nom:'Sacha Démo',classe:'user',compte:'sacha.demo2'});
  await s.banc({op:'poser',dn:compte('Dominique Essai'),attribut:'manager',valeurs:[compte('Sacha Démo')]});
  const avant=await s.photo(),voir=async()=>{await s.onglet('Détails');await app.locator('.ad-team select').selectOption('all');await s.clic(s.app.locator('.ad-team [data-key=read]'))};
  await s.fiche(['Utilisateurs','Technique'],'Morgan Relais');await voir();
  assert.match(await bloc(),/1 comptes? directs? .*Sacha Démo/);assert.doesNotMatch(await bloc(),/Camille|Dominique/);
  await s.vue('equipe');
  // Le responsable se lit par son nom et son unité, sans chemin.
  await s.clic('Sacha Démo');await s.clic(s.op('detail'));
  assert.match(await s.lire('.ad-pane-details'),/Responsable Morgan Relais Utilisateurs › Technique/i);assert.doesNotMatch(await s.lire('.ad-pane-details dl'),/CN=/);
  await s.fiche(['Utilisateurs','Technique'],'Morgan Relais');await voir();
  await s.clic(app.locator('.ad-team [data-key="open/0"]').first());assert.equal(await titre(),'Sacha Démo');
  await voir();assert.match(await bloc(),/Camille Exemple/);assert.doesNotMatch(await bloc(),/Dominique/);
  await s.clic(app.locator('.ad-team [data-key="open/0"]').first());assert.equal(await titre(),'Camille Exemple');
  await s.clic('Revenir à Sacha Démo');assert.equal(await titre(),'Sacha Démo');
  await s.clic('Revenir à Morgan Relais');assert.equal(await titre(),'Morgan Relais');
  await s.clic('Revenir à la liste');assert.equal(await app.locator('.ad-card').count(),0);
  assert.equal(await s.ligne(),'Morgan Relais');
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[])
 },

 // Ce que l’annuaire montre d’un groupe, et ce qui n’a pas été regardé.
 async usages(s){
  const {app}=s,bloc=()=>s.lire('.ad-group-use');
  await s.banc({op:'poser',dn:'OU=Essais,'+BASE,attribut:'managedBy',valeurs:[groupe('GG Accueil')]});
  await s.fiche(['Groupes','Applications'],'GG Accueil');
  await s.deplier('À quoi sert ce groupe');
  assert.match(await bloc(),/Groupes parents · 1.*GG Métier.*Partages de fichiers et droits sur les dossiers · non examiné/);
  await app.locator('.ad-group-use select').selectOption('all');await s.clic(app.locator('.ad-group-use [data-key=read]'));
  assert.match(await bloc(),/1 objets? dont ce groupe est le gestionnaire.*Essais/);
  assert.match(await bloc(),/Une liste vide ne prouve pas/);assert.doesNotMatch(await app.innerText(),/inutilisé/i);
  await s.vue('usages');
  await s.clic(app.locator('.ad-group-use [data-key="open/0"]').first());
  assert.match(await s.lire('.ad-query'),/Rechercher dans Essais/);
  await s.clic('Revenir à GG Accueil');assert.match(await bloc(),/Essais/);
  // Couper la fonction ferme la rubrique et refuse la demande.
  // Elle relit des droits : couper leur lecture la coupe aussi.
  for(const cle of ['adGroupUse','adDelegation','privileges']){
   await s.page.evaluate(cle=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[cle]}})),cle);
   assert(await app.locator('.ad-group-use').isHidden(),cle);
   assert.equal(await s.page.evaluate(()=>send('Studio',{module:'Annuaire',form:{op:'adGroupUse',key:'read',extent:'all'}})),false,cle)
  }
  assert.deepEqual(await s.ecritures(),[])
 },

 // Liens d’une unité, origine ouverte dans l’arbre, puis comparaison qui relit les deux.
 async strategies(s){
  await s.banc({op:'strategies'});
  await s.unite('Postes','WINDOWS 11','SITES','990_AA');
  await s.deplier('Stratégies de l’unité');await s.clic('Lire les liens');
  const vue=s.app.locator('.ad-unit-policy');
  assert.match(await s.lire(vue),/1 Demo Énergie Imposé par Postes Postes 2 Demo Impression Lien direct/);
  await s.vue('strategies');
  await vue.locator('[name=other]').selectOption({label:'Utilisateurs'});await s.clic('Comparer les liens');
  assert.match(await s.lire(vue),/2 écarts · 0 stratégie commune .*Demo Énergie Imposé par Postes Unité · Postes Absente Demo Impression Lien direct/i);
  await s.vue('strategies-ecarts');
  await vue.getByRole('button',{name:'Postes',exact:true}).click();await s.app.page().waitForFunction(()=>!wxBusy());
  assert.equal(await s.app.locator('.ad-unit[aria-selected=true] .ad-name').innerText(),'Postes');
  assert.deepEqual(await s.ecritures(),[])
 },

 // Corbeille éteinte, puis lue. Un objet revient à la fois, avec son identité et ses groupes.
 async corbeille(s){
  const {app,page}=s,cible='CN=Jetable Inactif,OU=Essais,'+BASE,id=await s.banc({op:'guid',dn:cible});
  const lire=async()=>{await s.clic('Corbeille');await s.clic('Lire la corbeille');return s.lire('.ad-recycle')};
  const ligne=nom=>app.locator('#ad-corbeilleTable tbody tr').filter({hasText:new RegExp('^'+nom)}),restaurer=nom=>ligne(nom).locator('[data-op=prepareRecycleRestore]');
  assert.match(await lire(),/L’annuaire n’indique pas de corbeille activée/);
  await s.banc({op:'corbeille'});
  await s.clic('Explorateur AD');await s.unite('Essais');
  const vue=await lire();
  assert.match(vue,/Jetable Inactif Restaurer… Utilisateur Désactivé jetable\.inactif Essais/);
  assert.match(vue,/Unité pleine · Unité supprimée, était dans Essais/);
  // Le résultat arrive sous les yeux, et la barre du bas dit combien d’objets sont affichés.
  assert.match(await s.statut(),/^5 objets supprimés affichés/);
  assert(await app.locator('#ad-corbeilleTable tbody tr').first().evaluate(n=>{const b=n.getBoundingClientRect();return b.top>=0&&b.bottom<=document.getElementById('main').getBoundingClientRect().bottom}),'liste hors de l’écran');
  assert.equal(await page.evaluate(()=>!!document.activeElement.closest('.ad-recycle')),true);
  await s.vue('corbeille');
  // Restauration coupée ou lecture seule : la liste se lit et se trie encore, sans commande utilisable.
  const destination=app.locator('.ad-recycle [name=destination]'),tri=app.locator('#ad-corbeilleTable th').first(),lecture=page.locator('#wxReadOnlyBar');
  const couper=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  const visibles=async()=>[await ligne('Jetable Actif').isVisible(),await restaurer('Jetable Actif').isVisible(),await destination.isVisible()];
  await couper(['recycleRestore']);assert.deepEqual(await visibles(),[true,false,false]);
  await couper([]);assert.deepEqual(await visibles(),[true,true,true]);
  await page.locator('#wxReadOnly').click();await lecture.waitFor();await page.waitForFunction(()=>!wxBusy());
  await tri.locator('.tw-sort').click();assert.equal(await tri.getAttribute('aria-sort'),'ascending');
  await restaurer('Jetable Actif').and(app.locator('[aria-disabled=true]')).waitFor();await restaurer('Jetable Actif').click({force:true});
  assert.equal(await s.statut(),'Lecture seule activée. Rien n’a été envoyé.');assert.equal(await app.locator('.ad-edit-plan').count(),0);
  await lecture.getByRole('button',{name:'Désactiver'}).click();await dialogue(s,'Désactiver la lecture seule');
  // Une unité perdue demande une autre destination.
  const avant=await s.photo();
  await s.clic(restaurer('Jetable Actif'));
  assert.match(await s.statut(),/Choisissez une autre destination/);assert.equal(await app.locator('.ad-edit-plan').count(),0);
  // Au clavier, Entrée sur la ligne envoie aussi la destination choisie.
  await destination.selectOption({label:'Essais'});
  await ligne('Jetable Actif').focus();await s.apres(()=>page.keyboard.press('Enter'));
  assert.match(await s.lire('.ad-edit-plan'),/Jetable Actif.*Essais/);await s.clic('Annuler');
  await s.clic(restaurer('Jetable Inactif'));
  await s.vue('corbeille-apercu');
  assert.match(await s.question(s.op('recycleRestore')),/Restaurer le compte utilisateur « Jetable Inactif ».*revient désactivé/);
  await s.vue('corbeille-confirmation');
  await s.refuser();assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  await s.clic(restaurer('Jetable Inactif'));
  await s.question(s.op('recycleRestore'));
  assert.match(await s.accepter(),/Restauration vérifiée sur le contrôleur/);
  assert.equal(await s.banc({op:'guid',dn:cible}),id);assert.equal((await s.constat(cible,'memberOf')).length,2);
  assert.equal((await s.ecritures()).length,1);
  assert.equal(await restaurer('Jetable Inactif').count(),0);
  await s.vue('corbeille-restaure');
  await s.clic('Ouvrir la fiche de Jetable Inactif');assert.match(await s.lire('.ad-card'),/jetable\.inactif/)
 },

 // LAPS et BitLocker : une copie par lecture, un compte à rebours, aucun secret dans la page.
 async secrets(s){
  const {page}=s,nom='P990001AA123001',voisin='P990001AA123002';
  await s.parc([releve(1,nom),releve(2,voisin)]);await s.banc({op:'secrets'});
  const viser=async(n,ecran)=>{await page.evaluate(([n,e])=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.name===n));show(e)},[n,ecran]);await page.waitForFunction(()=>!wxBusy())};
  const laps=page.locator('#Laps'),texte=async n=>s.net(await n.innerText());
  await viser(nom,'Laps');await s.apres(()=>page.locator('[data-job=Laps]').click());
  assert.match(await texte(laps),/admin-fictif/);assert.match(await texte(page.locator('#lapsTime')),/^Copie possible jusqu’à \d\d:\d\d:\d\d · \d+ s$/);
  assert(await page.locator('#lapsLegacy').isHidden());
  await s.apres(()=>page.locator('#copyLaps').click());
  assert.match(await texte(page.locator('#lapsTime')),/^Copié\. Presse-papiers vidé à/);assert(await page.locator('#copyLaps').isDisabled());
  assert.match(await texte(page.locator('#lapsReceipts')),/Copie .*Consultation /);
  await s.vue('laps');
  // Rust a oublié le mot de passe : le refus éteint le bouton et arrête le décompte.
  await s.apres(()=>page.locator('[data-job=Laps]').click());await s.apres(()=>page.evaluate(()=>send('ResetLaps')));
  await s.apres(()=>page.locator('#copyLaps').click());
  assert(await page.locator('#copyLaps').isDisabled());assert.equal(await texte(page.locator('#lapsTime')),'Copie non faite. Consultez de nouveau.');
  await viser(voisin,'Laps');await s.apres(()=>page.locator('[data-job=Laps]').click());
  assert.match(await texte(page.locator('#lapsLegacy')),/Ancien format, lecture seule/i);assert(await page.locator('#copyLaps').isDisabled());
  await s.vue('laps-ancien');
  await viser(nom,'Toolbox');await page.locator('#at-poste-tab').click();await page.locator('[data-panneau=bitlocker]').click();
  const outil=page.locator('#Toolbox');
  await s.apres(()=>outil.getByRole('button',{name:'Lire les clés connues'}).click());
  await s.apres(()=>outil.locator('[data-bitlocker=prepare]').last().click());
  assert.match(await texte(page.locator('#blState')),/^Clé prête, masquée\. Copie possible jusqu’à/);
  await s.vue('bitlocker');
  // Relire la liste ne retire pas une clé déjà prête.
  await s.apres(()=>outil.getByRole('button',{name:'Lire les clés connues'}).click());
  await s.apres(()=>outil.locator('[data-bitlocker=copy]').click());
  assert.match(await texte(page.locator('#blState')),/^Clé copiée\. Presse-papiers vidé à/);assert.equal(await outil.locator('[data-bitlocker=copy]').count(),0);
  assert.doesNotMatch(await page.content(),/Fictif-Opale|000011-000022/);
  await page.evaluate(()=>show('Annuaire'));assert.deepEqual(await s.ecritures(),[])
 },

 // Chaque geste du clic droit est joué ici. Il lit, prépare un aperçu ou montre un bouton. Aucun n’écrit.
 async menus(s){
  const {page,app}=s,menu=page.locator('#wxMenu'),camille=compte('Camille Exemple');
  await s.banc({op:'poser',dn:camille,attribut:'lockoutTime',valeurs:['133000000000000000']});
  const avant=await s.photo(),ici='Entreprise Test › 990001-DEMO Exempleville › ';
  const ouvrir=async cible=>{
   await s.volet(cible);await cible.click({button:'right'});await menu.waitFor();
   return {tete:await s.lire(menu.locator('.cx-head')),gestes:await menu.locator('button:enabled:not([data-recent])').allInnerTexts()}
  };
  const geste=async(cible,nom)=>{
   await ouvrir(cible);await menu.locator('button:not([data-recent])').getByText(nom,{exact:true}).click();
   await page.waitForFunction(()=>!wxBusy());
   // Ce que le technicien a sous les yeux : un aperçu, un élément encadré ou un volet lu.
   assert(await app.locator('.mn-shown').count()<2,'Un seul élément encadré');
   return app.evaluate(n=>{
    const at=document.activeElement,texte=n.contains(at)?at.textContent.replace(/\s+/g,' ').trim():'';
    return (n.querySelector('.ad-edit-plan,.ad-group-plan')?'Aperçu':n.querySelector('.mn-shown')?'Encadré':'Lu')+' · '+texte
   })
  };
  const ligne=nom=>app.locator('.ad-results tr',{hasText:nom}).first(),lien=nom=>app.locator('.ad-card tr[data-object*="'+nom+'"]').first();
  const unite=nom=>app.locator('.ad-item[data-object]',{hasText:nom}).first();
  const contenu=async(...chemin)=>{await s.unite(...chemin);await geste(unite(chemin.at(-1)),'Afficher le contenu')};
  const fiche=async(chemin,nom,lire)=>{await contenu(...chemin);await geste(ligne(nom),lire)};
  const jouer=async(cible,ramener,tete,attendus)=>{
   await ramener();
   const lu=await ouvrir(cible);await page.keyboard.press('Escape');
   assert.equal(lu.tete,tete);
   assert.deepEqual(lu.gestes.filter(g=>!g.startsWith('Copier')),attendus.map(([nom])=>nom));
   for(const [nom,attendu,statut] of attendus){
    if(!await cible.count())await ramener();
    const vu=await geste(cible,nom);
    assert(attendu.test?attendu.test(vu):vu.startsWith(attendu),nom+' · '+vu.slice(0,120));
    if(vu.startsWith('Encadré'))assert.equal(await s.statut(),nom.slice(0,-1)+' · '+(statut||'Vérifiez la fiche, puis utilisez l’élément encadré. Rien n’est envoyé.'));
    else if(statut)assert.equal(await s.statut(),nom.slice(0,-1)+' · '+statut);
    assert.deepEqual(await s.ecritures(),[],nom);
    if(process.env.WX_SCREENS)await s.vue('menus-'+tete.split(' ')[0]+'-'+nom.normalize('NFD').replace(/[^A-Za-z]+/g,''))
   }
  };
  const creations=[['Créer une sous-unité…','Encadré · Créer une sous-unité'],['Créer un compte…','Encadré · Créer un compte dans cette unité'],['Créer un groupe…','Encadré · Créer un groupe dans cette unité']];
  const lectures=bilan=>[['Afficher le contenu',bilan?'Lu · '+bilan:/^Lu · \d+ lignes?/],['Charger les sous-unités','Lu · ']];
  await jouer(unite('DEMO 00'),()=>s.clic('Charger les sous-unités'),'DEMO 00 Racine de l’annuaire',[...lectures('0 sur 0 objets · DEMO 00'),...creations]);
  await jouer(unite('Accueil'),()=>s.unite('Utilisateurs','Accueil'),'Accueil Unité d’organisation '+ici+'Utilisateurs',
   [...lectures(),['Stratégies liées','Lu · Stratégies de l’unité'],['Garder en favori','Lu · '],...creations,['Examiner avant retrait…','Lu · Étudier le retrait de cette unité']]);
  await jouer(ligne('Camille Exemple'),()=>contenu('Utilisateurs','Accueil'),'Camille Exemple Utilisateur · camille.exemple · verrouillé '+ici+'Utilisateurs › Accueil',[
   ['Lire la fiche et les groupes','Lu · Utilisateur · Détail'],['Groupes imbriqués','Lu · Lire les groupes imbriqués'],['Voir l’équipe','Lu · '],
   ['Dernière connexion par contrôleur','Lu · Vérifier la dernière connexion'],['Diagnostic des verrouillages','Lu · Période des verrouillages'],['Incident de sécurité','Lu · Incident de sécurité'],['Qui l’a modifié','Lu · Période des modifications'],
   ['Déverrouiller…','Encadré · Déverrouiller le compte utilisateur'],['Réinitialiser le mot de passe…','Encadré · Changer le mot de passe…'],
   ['Exiger un nouveau mot de passe…','Aperçu · Annuler'],['Modifier l’échéance…','Encadré · Modifier l’expiration du compte'],
   ['Ajouter à un groupe…','Encadré · Gérer les groupes directs'],['Corriger la fiche…','Encadré · Corriger la fiche'],['Déplacer…','Encadré · Déplacer l’utilisateur'],
   ['Désactiver…','Aperçu · Annuler'],['Options de sécurité…','Encadré · Options de sécurité du compte'],['Aligner ses groupes…','Lu · Aligner'],['Préparer un départ…','Lu · Départ en cours · Camille Exemple'],['Examiner avant retrait…','Lu · Étudier le retrait de ce compte']]);
  // Un mot de passe sans expiration ajoute un geste. Le motif du refus, puis l’aperçu, viennent de la fiche.
  const dominique=ligne('Dominique Essai'),retablir='Rétablir l’expiration du mot de passe…';
  await contenu('Utilisateurs','Accueil');assert.match(await geste(dominique,retablir),/^Encadré · /);
  assert.equal(await s.statut(),'Rétablir l’expiration du mot de passe · Indisponible. D’autres options du compte empêchent ce retrait. Traitez-les d’abord.');
  const groupes=()=>contenu('Groupes','Applications'),debut=[['Lire la fiche et les membres','Lu · Groupe · Détail'],['Membres imbriqués','Lu · Lire les groupes imbriqués'],['À quoi sert ce groupe','Lu · '],['Qui l’a modifié','Lu · Période des modifications'],
   ['Ajouter un membre…','Encadré · Gérer les membres directs'],['Corriger la fiche…','Encadré · Corriger la fiche']];
  await jouer(ligne('GG Vide'),groupes,'GG Vide Groupe '+ici+'Groupes › Applications',[...debut,['Déplacer…','Encadré · Déplacer le groupe'],['Supprimer le groupe vide…','Aperçu · Annuler']]);
  // Un geste impossible dit pourquoi, avec la règle appliquée par la fiche.
  await jouer(ligne('GG Accueil'),groupes,'GG Accueil Groupe '+ici+'Groupes › Applications',[...debut,
   ['Déplacer…','Lu · ','Réservé aux groupes sans appartenance, sans compte principal et sans protection.'],
   ['Supprimer le groupe vide…','Encadré · Vérifier avant suppression','Le groupe a des membres ou appartient à un autre groupe.']]);
  const trouver=genre=>['Rechercher dans l’annuaire','Lu · '+genre+' · Aperçu'],accueil=['Utilisateurs','Accueil'],applications=['Groupes','Applications'];
  const deCamille=()=>fiche(accueil,'Camille Exemple','Lire la fiche et les groupes');
  await jouer(lien('GG Accueil'),deCamille,'GG Accueil Groupe '+ici+'Groupes › Applications',[trouver('Groupe'),['Retirer le compte de ce groupe…','Lu · Gérer les ']]);
  await jouer(lien('Camille Exemple'),()=>fiche(applications,'GG Accueil','Lire la fiche et les membres'),'Camille Exemple Membre du groupe '+ici+'Utilisateurs › Accueil',[trouver('Utilisateur'),['Retirer ce membre du groupe…','Lu · Gérer les ']]);
  await jouer(lien('Alex Principal'),async()=>{await fiche(applications,'GG Équipe','Lire la fiche et les membres');await s.clic('Lire les membres par groupe principal')},
   'Alex Principal Utilisateur '+ici+'Utilisateurs › Technique',[trouver('Utilisateur')]);
  // Le responsable et chaque étape d’un lien imbriqué se retrouvent aussi, avec leur chemin exact.
  const trouve=async nom=>assert.match(await s.lire(app.locator('.card:has(.ad-results)').last()),new RegExp('Relation · CN='+nom+','));
  await jouer(app.locator('.ad-card div[data-object*="findManager"]'),deCamille,'Sacha Démo Compte '+ici+'Utilisateurs › Technique',[trouver('Utilisateur')]);await trouve('Sacha Démo');
  const imbrique=nom=>app.locator('.ad-card summary[data-object*="'+nom+'"]');
  await jouer(imbrique('GG Métier'),()=>fiche(accueil,'Camille Exemple','Groupes imbriqués'),'GG Métier Groupe '+ici+'Groupes › Applications',[trouver('Groupe')]);await trouve('GG Métier');
  await jouer(imbrique('Camille Exemple'),()=>fiche(applications,'GG Métier','Membres imbriqués'),'Camille Exemple Membre indirect '+ici+'Utilisateurs › Accueil',[trouver('Utilisateur')]);await trouve('Camille Exemple');
  // L’élément encadré garde sa propre question. La refuser ne change rien.
  await contenu('Utilisateurs','Accueil');await geste(ligne('Camille Exemple'),'Déverrouiller…');
  assert.match(await s.question(app.locator('.mn-shown')),/Camille Exemple/);assert.match(await s.refuser(),/Opération annulée/);
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  await s.banc({op:'poser',dn:compte('Dominique Essai'),attribut:'userAccountControl',valeurs:['66048']});
  await contenu('Utilisateurs','Accueil');assert.match(await geste(dominique,retablir),/^Aperçu · Annuler/);assert.deepEqual(await s.ecritures(),[])
 },

 async lectureSeule(s){
  const {page}=s,cible=compte('Dominique Essai'),plan=s.app.locator('details.ad-accountHarden');
  const interrupteur=page.locator('#wxReadOnly'),bandeau=page.locator('#wxReadOnlyBar');
  const direct=message=>page.evaluate(message=>new Promise(fini=>{
   chrome.webview.addEventListener('message',({data})=>{if(data.action===message.action)fini([data.ok,data.error])});
   chrome.webview.postMessage(message)
  }),message);
  const preparer=async()=>{
   await s.fiche(['Utilisateurs','Accueil'],'Dominique Essai');
   await s.deplier('Options de sécurité du compte');
   await plan.getByLabel('Interdire la délégation du compte').check();await s.clic(s.op('prepareAccountHarden'));
   assert.equal(await s.app.locator('.ad-edit-plan').count(),1)
  };
  await preparer();
  const avant=await s.photo();
  await interrupteur.click();await bandeau.waitFor();
  // L’aperçu prêt à envoyer disparaît de l’écran ouvert. La fiche reste.
  await page.waitForFunction(()=>!wxBusy()&&!document.querySelector('.ad-edit-plan'));
  assert.match(await s.app.innerText(),/Dominique Essai/);
  assert.match(await s.lire(bandeau),/Lecture seule activée.*Choix valable jusqu’à la fermeture de cette fenêtre/);
  await s.vue('lecture-seule');
  await s.deplier('Options de sécurité du compte');
  // Une réponse en retard, comme celle de la vue enregistrée, n’est pas une demande partie de ce clic.
  const verifier=await s.montrer(s.op('prepareAccountHarden')),demandes=()=>page.evaluate(()=>partis.filter(a=>a==='Studio').length);
  assert.equal(await verifier.getAttribute('aria-disabled'),'true');
  const nombre=await demandes();assert(nombre>0);await verifier.click({force:true});
  assert.equal(await s.statut(),'Lecture seule activée. Rien n’a été envoyé.');assert.equal(await demandes(),nombre);
  const annuaire=form=>({action:'Studio',module:'Annuaire',form,revision:0,selected:[]});
  for(const message of [annuaire({op:'accountHarden'}),annuaire({op:'prepareAccountHarden',hardenDelegate:'1'}),annuaire({op:'directoryEdit'}),annuaire({op:'accountDisable'}),
   annuaire({op:'ouCreate'}),annuaire({op:'groupMove'}),annuaire({op:'leafDelete'}),annuaire({op:'operation-inconnue'}),{action:'Studio',module:'Entreprise',form:{op:'confirm'}},
   {action:'Restart',target:'P990001AA123001'},{action:'RestartService',target:'P990001AA123001'},{action:'Move'},{action:'Rename'},{action:'Share',target:'P990001AA123001'},
   {action:'Admin',op:'Deploy'},{action:'Admin',op:'DeployConfirm'},{action:'Admin',op:'PermissionsApply'},{action:'Admin',op:'ImagingConfirm'},{action:'Admin',op:'SetupTLS'},
   {action:'SignWapt'},{action:'ApplyMenu'},{action:'SaveAccount'}])
   assert.deepEqual(await direct(message),[false,'Lecture seule activée. Rien n’a été envoyé.'],JSON.stringify(message));
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  // Les lectures ciblées et les autres fiches restent accessibles.
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  await s.deplier('Relire un champ technique');await s.app.locator('.ad-field-read select').selectOption('employeeID');
  await s.clic('Relire la valeur');assert.match(await s.lire('.ad-read-result'),/employeeID/i);
  await s.clic('Lire les groupes imbriqués');assert.match(await s.bloc('Groupes imbriqués ·'),/Groupe principal/);
  // Un clic et une confirmation rendent la main. L’ancien aperçu n’est pas revenu.
  await bandeau.getByRole('button',{name:'Désactiver'}).click();await dialogue(s,'Désactiver la lecture seule');
  assert.equal(await bandeau.count(),0);
  assert.match((await direct(annuaire({op:'accountHarden'})))[1],/Préparez|Relisez|aperçu/i);assert.deepEqual(await s.ecritures(),[]);
  await preparer();await s.question(s.op('accountHarden'));
  assert.match(await s.accepter(),/Modification vérifiée sur le contrôleur d’écriture/);
  assert.deepEqual(ecarts(avant,await s.photo()),['CN=Dominique Essai userAccountControl']);assert.equal((await s.ecritures()).length,1);
  assert.notDeepEqual(await s.constat(cible,'userAccountControl'),[])
 },

 // Masquer annule la question dans Rust. Reprendre demande un nouvel aperçu.
 async masque(s){
  const {page}=s,plan=s.app.locator('details.ad-accountHarden'),rideau=page.locator('#wxMask');
  const masquer=async()=>{await page.keyboard.press('Control+Shift+M');await rideau.waitFor();await page.waitForTimeout(550)};
  const reprendre=async()=>{await page.keyboard.press('Enter');await rideau.waitFor({state:'hidden'});await page.waitForFunction(()=>!wxBusy())};
  const preparer=async()=>{
   await s.deplier('Options de sécurité du compte');
   await plan.getByLabel('Interdire la délégation du compte').check();await s.clic(s.op('prepareAccountHarden'))
  };
  await s.fiche(['Utilisateurs','Accueil'],'Dominique Essai');
  const avant=await s.photo();
  // Une valeur relue part, la fiche et ses lectures restent.
  await s.deplier('Relire un champ technique');await s.app.locator('.ad-field-read select').selectOption('employeeID');await s.clic('Relire la valeur');
  assert.equal(await s.app.locator('.ad-read-result').count(),1);
  await masquer();assert.equal(await s.app.locator('.ad-read-result').count(),0);await reprendre();
  assert.match(await s.app.innerText(),/Dominique Essai/);
  // Question ouverte, case cochée : rien ne part et l’aperçu est à refaire.
  await preparer();await s.question(s.op('accountHarden'));await page.locator('#confirmReviewed').check();
  await masquer();assert.equal(await page.evaluate(()=>document.querySelector('#confirmDialog').open),false);
  await page.waitForFunction(()=>!wxBusy()&&!document.querySelector('.ad-edit-plan'));
  await reprendre();assert.match(await s.statut(),/Le masquage a annulé la demande en attente/);
  assert.equal(await s.op('accountHarden').count(),0);assert.match(await s.app.innerText(),/Dominique Essai/);
  // Question demandée juste avant le masquage. Personne ne la lit, elle se ferme.
  await preparer();await (await s.montrer(s.op('accountHarden'))).click();await masquer();
  await page.waitForFunction(()=>!wxBusy()&&!document.querySelector('.ad-edit-plan'));
  assert.equal(await page.evaluate(()=>document.querySelector('#confirmDialog').open),false);
  await reprendre();assert.match(await s.statut(),/Le masquage a annulé la demande en attente/);
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  // Un envoi accepté juste avant le masquage aboutit une seule fois.
  await preparer();await s.question(s.op('accountHarden'));await page.locator('#confirmReviewed').check();
  await page.locator('#confirmGroupInput').fill(await page.locator('#confirmGroupId').textContent());
  await page.locator('#approve').click();await masquer();await page.waitForFunction(()=>!wxBusy());await reprendre();
  assert.match(await s.statut(),/Modification vérifiée sur le contrôleur d’écriture/);
  assert.deepEqual(ecarts(avant,await s.photo()),['CN=Dominique Essai userAccountControl']);assert.equal((await s.ecritures()).length,1);
 },

 // Du compte verrouillé au poste en cause, puis le déverrouillage depuis le diagnostic.
 async verrouillage(s){
  const {page}=s,cible=compte('Camille Exemple'),nom='P990001AA123001',session='WXDEMO\\camille.exemple';
  await s.banc({op:'verrouiller',dn:cible,evenements:[[2,nom],[3],[4],[90,nom]]});
  const constat=async()=>{
   await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');await s.clic('Lire les verrouillages récents');
   return s.lire('.ad-origin')
  };
  await s.parc([releve(1,nom,'wxdemo.local',session),releve(2,'P990001AA123002')]);
  let lu=await constat();
  assert.match(lu,/Verrouillages sur 24 h 2 /i);assert.match(lu,/5 min avant 2 /i);
  assert.match(lu,/Dernier poste appelant P990001AA123001\.wxdemo\.local/i);assert.match(lu,/Relevée par WAPT sur ce poste/);
  await s.vue('verrouillage');
  // Le poste s’ouvre dans WAPT, puis la fiche AD se retrouve telle quelle.
  await s.app.locator('.ad-origin button[data-host]').click();
  await page.waitForFunction(()=>document.body.dataset.page==='Accueil'&&!wxBusy());
  assert.match(await page.locator('#target').inputValue(),/^P990001AA123001/);
  await page.evaluate(()=>show('Annuaire'));await page.waitForFunction(()=>!wxBusy());
  assert.equal(await s.lire('.ad-origin'),lu);
  await s.question('Déverrouiller le compte utilisateur');await s.refuser();
  assert.deepEqual(await s.ecritures(),[]);
  // Deux postes répondent à ce nom : il se dit, rien ne s’ouvre.
  await s.parc([releve(1,nom),releve(2,nom,'autre.local')]);
  lu=await constat();
  assert.match(lu,/2 postes répondent à ce nom dans le relevé/);assert.equal(await s.app.locator('.ad-origin button').count(),0);
  await s.vue('verrouillage-homonyme');
  assert.match(await s.question('Déverrouiller le compte utilisateur'),/camille\.exemple/);await s.accepter();
  assert.deepEqual(await s.constat(cible,'lockoutTime'),['0']);assert.equal((await s.ecritures()).length,1);
  // Le lien de la fiche porte son identifiant unique. Ouvert depuis un autre écran, il la retrouve.
  await page.evaluate(()=>{window.copie=''});await s.clic('Copier le lien');await page.waitForFunction(()=>window.copie);
  const lien=await page.evaluate(()=>copie),libre=()=>page.waitForFunction(()=>!wxBusy());
  assert.equal(lien,'waptext-cli.exe open fiche compte '+await s.banc({op:'guid',dn:cible}));
  const ouvrir=async texte=>{await page.evaluate(()=>show('Postes'));await libre();await page.evaluate(t=>wxLiens.open(t),texte);await page.waitForFunction(()=>document.body.dataset.page==='Annuaire'&&!wxBusy())};
  await s.fiche(['Utilisateurs','Accueil'],'Dominique Essai');await ouvrir(lien);
  assert.match(await s.app.innerText(),/camille\.exemple/);assert.equal(await s.app.getByRole('button',{name:'Copier le lien'}).count(),1);
  await ouvrir(lien.replace(/[^ ]+$/,'11111111-2222-3333-4444-555555555555'));assert.match(await s.statut(),/Identité absente/);
 },

 // Ctrl + K : un verbe, la personne lue dans l’annuaire, puis la confirmation habituelle.
 async recherche(s){
  const {page}=s,cible=compte('Camille Exemple'),boite=page.locator('#searchBox'),rang=texte=>page.locator('#quickRows button',{hasText:texte});
  await s.banc({op:'verrouiller',dn:cible,evenements:[[2,'P990001AA123002'],[3]]});
  const chercher=async texte=>{
   await page.keyboard.press('Control+k');await page.locator('#quickInput').fill(texte);await rang('dans l’annuaire').first().click();
   await page.waitForFunction(()=>!wxBusy()&&!/Lecture de l’annuaire/.test(document.getElementById('quickRows').textContent))
  };
  // Deux comptes portent ce mot, puis une faute de frappe : la liste, jamais un choix.
  await chercher('jetable');assert.equal(await rang('jetable.').count(),2);assert(await boite.isVisible());assert.equal(await rang('Désactivé').count(),1);
  await page.locator('#closeSearch').click();
  await chercher('camile exemple');assert.match(await rang('Camille Exemple').first().innerText(),/Nom proche/);await page.locator('#closeSearch').click();
  // Rien trouvé : la boîte le dit, elle ne s’ouvre pas ailleurs.
  await chercher('introuvable zz');assert.equal(await rang('introuvable').count(),0);assert(await boite.isVisible());await page.locator('#closeSearch').click();
  // Un compte désactivé se réactive avec sa confirmation. L’annuler n’écrit rien.
  const demander=async(verbe,nom)=>{await chercher(verbe);return s.question(rang(nom))};
  assert.match(await demander('réactiver jetable','Jetable Inactif'),/jetable\.inactif/);await s.refuser();assert.deepEqual(await s.ecritures(),[]);
  await demander('réactiver jetable','Jetable Inactif');assert.match(await s.accepter(),/Compte réactivé/);assert.equal((await s.ecritures()).length,1);
  assert.match(await demander('déverrouiller camille.exemple','Camille Exemple'),/camille\.exemple/);await s.vue('recherche');await s.accepter();
  assert.deepEqual(await s.constat(cible,'lockoutTime'),['0']);assert.equal((await s.ecritures()).length,1)
 },

 // Revue des comptes : incident sur une fiche, hygiène de la branche, puis écarts entre deux copies.
 async revue(s){
  const camille=compte('Camille Exemple'),dominique=compte('Dominique Essai'),morgan=compte('Morgan Relais','Technique'),pilotage=groupe('Pilotage du domaine','Archives');
  const {page}=s,incident=s.app.locator('details.ad-incident');
  // Aux deux tailles et dans les deux thèmes, rien ne déborde de l’écran.
  const cadre=async(nom,cible)=>{
   if(cible)await s.volet(s.app.locator(cible).first());
   for(const [theme,width,height] of [['light',1366,768],['dark',900,600],['dark',1366,768],['light',900,600]]){
    await page.setViewportSize({width,height});await page.evaluate(t=>document.documentElement.dataset.theme=t,theme);
    if(cible)await s.app.locator(cible).first().evaluate(n=>n.scrollIntoView({block:'start'}));
    assert(await s.app.evaluate(n=>n.scrollWidth<=n.clientWidth+1),nom+' déborde à '+width);
    if(process.env.WX_SCREENS){await page.waitForTimeout(400);await s.vue(nom+'-'+theme+'-'+width)}
   }
   await page.setViewportSize({width:1366,height:900});await page.evaluate(()=>document.documentElement.dataset.theme='light')
  };
  await s.banc({op:'membre',dn:pilotage,objet:camille,present:true});
  await s.banc({op:'verrouiller',dn:camille,evenements:[[5,'P990001AA123001']]});
  await s.banc({op:'auditer',dn:camille,gestes:[[4738,30],[4724,20],[4725,15],[4722,10]]});await s.ecritures();
  const pret=await s.photo();
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  await s.deplier('Incident de sécurité');
  const lire=()=>s.lire('details.ad-incident');
  assert.match(await lire(),/Actif · Verrouillé.*Verrouillages récents Non lu.*reconnus par SID Non lu.*Propriétaire et autorisations Non lu.*Modifications récentes Non lu/i);
  // Chaque geste lit une source, au clavier comme à la souris. Le volet reste ouvert, le clavier reste sur le bouton.
  const foyer=()=>page.evaluate(()=>{const a=document.activeElement;return (a.closest('.ad-incident,.ad-hygiene,.ad-desk')?.classList.item(0)||a.tagName)+' '+(a.dataset.op||'')});
  const auClavier=async cible=>{await cible.focus();await s.apres(()=>page.keyboard.press('Enter'));await page.waitForFunction(()=>document.activeElement!==document.body)};
  for(const op of ['adDelegation','lastLogons','lockouts','nestedGroups','adChanges']){
   await auClavier(incident.locator('[data-op='+op+']'));
   assert(await incident.evaluate(n=>n.open),op);assert.equal(await foyer(),'ad-incident '+op)
  }
  let lu=await lire();
  assert.match(lu,/Aucune date · 3 contrôleurs lus sur 3.*date répliquée/);
  assert.match(lu,/1 verrouillage sur 24 h.*Postes nommés · P990001AA123001/);
  assert.match(lu,/Partiel · Pilotage du domaine \(Direct\)/);
  assert.match(lu,/4 modifications sur 7 jours · 1 contrôleur lu sur 3/);
  // Une source lue avant les autres ne redevient pas « Non lu ».
  assert.match(lu,/Propriétaire et autorisations Lu à .*Le détail n’est pas conservé/i);
  assert.match(await s.lire('.ad-changes'),/Mot de passe réinitialisé/);
  await cadre('incident','details.ad-incident');await cadre('modifications','.ad-changes');
  // Un groupe reconnu par SID ferme les gestes. Le compte reste hors de ce circuit.
  assert.match(lu,/Membre de Pilotage du domaine, un groupe à privilèges reconnu par SID/);
  assert.equal(await incident.locator('[data-op=prepareAccountDisable],.ad-show-options').count(),0);
  assert.deepEqual(await s.ecritures(),[]);assert.deepEqual(ecarts(pret,await s.photo()),[]);
  // Les gestes d’un compte ordinaire mènent à leur aperçu, jamais à un envoi.
  await s.fiche(['Utilisateurs','Accueil'],'Dominique Essai');await s.deplier('Incident de sécurité');
  assert.match(await lire(),/Mot de passe facultatif Préauthentification Kerberos facultative/);
  // Chaque renvoi montre le volet de la fiche où le geste se prépare.
  await incident.locator('.ad-show-groups').click();assert(await s.app.locator('[data-op=manageRelation]').first().isVisible());
  await s.montrer(incident.locator('.ad-show-options'));await incident.locator('.ad-show-options').click();
  const durcir=s.app.locator('details.ad-accountHarden');assert(await durcir.isVisible()&&await durcir.evaluate(n=>n.open));
  await s.clic(incident.locator('[data-op=prepareAccountDisable]'));
  assert.match(await s.lire('.ad-edit-plan'),/Dominique Essai/);
  assert.match(await lire(),/Un aperçu est en attente/);
  await cadre('incident-gestes','.ad-incident-steps');
  await s.clic(s.op('cancelEditPlan'));
  assert.deepEqual(await s.ecritures(),[]);assert.deepEqual(ecarts(pret,await s.photo()),[]);

  // Sans aucune copie, la source le dit et l’écran reste utilisable.
  await s.clic('Hygiène');await s.clic('Copie locale');assert.match(await s.lire('.ad-hygiene'),/Aucune copie locale/);
  await s.clic('Résultats lus');assert.match(await s.lire('.ad-hygiene'),/Résultats lus le .*Lecture limitée par/);
  await s.clic('Explorateur AD');

  // Première copie, puis hygiène sur les résultats lus et sur la copie.
  const copier=async()=>{await s.unite('Utilisateurs');await s.clic(s.op('deskScopeCensus'));await s.clic(s.op('deskCensusStart'));
   for(let n=0;n<12&&!await s.op('deskCensusSave').count();n++)await s.clic(s.op('deskCensusResume'));
   await s.clic(s.op('deskCensusSave'));await s.clic(s.op('deskCensusSaveApply'))};
  await copier();
  await s.clic('Hygiène');
  await s.clic('Copie locale');
  const vue=nom=>s.app.locator('.ad-hygiene [data-op=adHygiene][data-key="'+nom+'"]').first();
  assert.match(await s.lire('.ad-hygiene'),/Copie locale du/);
  await s.clic(vue('never'));assert.match(await s.lire('#ad-hygieneTable'),/Dominique Essai/);
  await s.clic(vue('empty'));await cadre('hygiene-unites','.ad-hygiene');
  await s.clic(vue('inactive'));
  await s.app.locator('.ad-hygiene [name=days]').selectOption('30');await s.clic('Appliquer');
  assert.equal(await s.app.locator('.ad-hygiene [name=days]').inputValue(),'30');
  // La sonde se prépare dans l’Espace local, sans lecture.
  await s.clic(s.app.locator('.ad-hygiene [data-op=adHygieneProbe]'));
  assert.match(await s.lire('.ad-desk'),/Comptes inactifs/);
  await s.clic(s.op('deskCancel'));

  // Lecture de revue, à la demande.
  await s.banc({op:'poser',dn:dominique,attribut:'servicePrincipalName',valeurs:['HTTP/relais.wxdemo.local']});await s.ecritures();
  await s.clic('Hygiène');
  await s.clic(s.op('adAccountReview'));
  await s.clic(vue('privileged'));
  lu=await s.lire('#ad-hygieneTable');
  assert.match(lu,/Camille Exemple.*Groupe à privilèges reconnu par SID · Pilotage du domaine/);
  assert.match(lu,/Morgan Relais.*Nom usuel à vérifier · Admins du domaine, par GG Relais/);
  await cadre('hygiene-privileges','.ad-hygiene');
  await auClavier(vue('service'));assert.equal(await foyer(),'ad-hygiene adHygiene');assert.match(await s.lire('#ad-hygieneTable'),/Dominique Essai Probable · nom principal de service enregistré/);
  await cadre('hygiene-service','#ad-hygieneTable');
  // Ouvrir une ligne montre la fiche, même depuis le bas d’une petite fenêtre.
  await page.setViewportSize({width:900,height:600});
  await auClavier(s.app.locator('#ad-hygieneTable tbody tr').filter({hasText:'Dominique Essai'}));
  const place=await s.app.locator('.ad-card h2').evaluate(n=>[n===document.activeElement,n.getBoundingClientRect().top]);
  assert(place[0]&&place[1]>=0&&place[1]<200,String(place));
  await page.setViewportSize({width:1366,height:900});
  await s.deplier('Incident de sécurité');
  // Un compte de service reste hors de ce circuit.
  assert.match(await lire(),/Compte de service, un nom principal de service y est enregistré/);
  assert.equal(await incident.locator('[data-op=prepareAccountDisable],[data-op=manageRelation]').count(),0);

  // Seconde copie après un déplacement de valeur, puis comparaison par GUID.
  await s.banc({op:'poser',dn:morgan,attribut:'userAccountControl',valeurs:['514']});await s.ecritures();
  await copier();await s.clic('Écarts');
  const choisir=async(nom,valeur)=>{await s.app.locator('.ad-desk [name='+nom+']').first().selectOption(valeur);await s.clic('Comparer')};
  await choisir('what','enabled');
  lu=await s.lire('.ad-desk');
  assert.match(lu,/Désactivés 0 1 \+1/);assert.doesNotMatch(lu,/critères de recherche .* inconnus/);assert.match(lu,/Morgan Relais Modifié Activation · Oui → Non/);assert.doesNotMatch(lu,/Camille Exemple Modifié/);
  await cadre('ecarts','.ad-audit-totals');
  await s.deplier('Comparer deux unités');
  const unites=s.app.locator('form',{has:s.page.locator('[name=left]')});
  await unites.locator('[name=left]').selectOption({label:'Utilisateurs › Accueil'}).catch(async()=>{throw Error((await unites.locator('option').allInnerTexts()).join('|'))});
  await unites.locator('[name=right]').selectOption({label:'Utilisateurs › Technique'});
  await s.clic('Comparer les unités');
  assert.match(await s.lire('.ad-desk'),/2 dans la première unité seulement · 3 dans la seconde seulement/);
  await cadre('ecarts-unites','.ad-audit-totals');
  // Un écart s’ouvre sur la fiche relue.
  await s.clic(s.app.locator('.ad-desk [data-op=openObject]').first());
  assert(await s.app.locator('.ad-card').count()>0);
  assert.deepEqual(await s.ecritures(),[])
 },

 // Écarts entre le parc et l’annuaire : lecture, familles, préparation sur la fiche relue. Rien ne s’écrit.
 async ecarts(s){
  const {page,app}=s,nom='P990001AA123001',libre=()=>page.waitForFunction(()=>!wxBusy());
  await s.banc({op:'poser',dn:'CN='+nom+',OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes,'+BASE,attribut:'userAccountControl',valeurs:['4098']});
  const vieux={contact:'2025-01-10T08:00:00',inventory:'2025-01-10T08:00:00',reachable:'DISCONNECTED'};
  await s.parc([{...releve(1,nom),os:'Windows 10 Pro'},{...releve(2,'P990001AA123002','autre.local'),os:'Windows 11 Pro'},
   {...releve(3,'P990001ZZ999001'),...vieux,ou:'OU=Postes,'+BASE},{...releve(4,'P990001ZZ999002'),...vieux,ou:'OU=Ailleurs,DC=wxdemo,DC=local'}]);
  const avant=await s.photo();await s.ecritures();
  const onglet='Écarts WAPT / annuaire',tuile=k=>app.locator('.eg-tiles [data-kind='+k+']'),nombre=async k=>Number(await tuile(k).getAttribute('data-count')),lignes=async()=>(await app.locator('#adGapsTable tbody tr').allInnerTexts()).map(t=>t.replace(/\s+/g,' '));
  await s.clic(onglet);assert.match(await s.lire('.ad-gaps'),/Lisez les ordinateurs de l’annuaire/);
  await s.clic('Lire tous les ordinateurs');
  assert.deepEqual(Object.fromEntries(await Promise.all(['disabledActive','names','system','adOnly','waptOnly','ghosts','outside','ambiguous'].map(async k=>[k,await nombre(k)]))),
   {disabledActive:1,names:1,system:1,adOnly:1,waptOnly:1,ghosts:1,outside:1,ambiguous:0});
  assert.match(await s.lire('.ad-gaps-view .note'),/Seule la branche 990001-DEMO Exempleville a été lue\./);
  assert.match((await lignes()).join(),/P990001AA123001 Joignable Désactivé/);await s.vue('ecarts');
  await tuile('system').click();assert.match((await lignes()).join(),/Windows 10 Pro Windows 11 Professionnel/);
  await tuile('names').click();assert.match((await lignes()).join(),/P990001AA123002\.autre\.local P990001AA123002\.wxdemo\.local/i);
  await tuile('ghosts').click();assert.match((await lignes()).join(),/P990001ZZ999001 .*Absent de la branche où l’agent le situe et sans contact depuis 90 jours/);
  // La correction s’arrête à l’aperçu d’une fiche relue à l’instant.
  await tuile('adOnly').click();await app.getByRole('button',{name:/Préparer la désactivation · P990001BB123001/}).click();
  await app.locator('.ad-edit-plan').waitFor();await libre();
  assert.match(await app.innerText(),/P990001BB123001/);await s.vue('ecarts-preparation');
  await s.clic(onglet);await tuile('disabledActive').click();await app.getByRole('button',{name:'Voir la réactivation · '+nom}).click();
  await page.waitForFunction(()=>document.activeElement?.dataset.op==='accountEnable');await libre();
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  // En lecture seule, la fiche se relit mais rien ne se prépare.
  await page.locator('#wxReadOnly').click();await page.locator('#wxReadOnlyBar').waitFor();await libre();
  await s.clic(onglet);await tuile('adOnly').click();await app.getByRole('button',{name:/Préparer la désactivation · P990001BB123001/}).click();
  await page.waitForFunction(()=>/n’est pas possible ici|Lecture seule/.test(document.getElementById('status').textContent));await libre();
  assert.equal(await app.locator('.ad-edit-plan').count(),0);
  await page.locator('#wxReadOnlyBar').getByRole('button',{name:'Désactiver'}).click();await dialogue(s,'Désactiver la lecture seule');await libre();
  // Compte désactivé après la lecture : la ligne est ancienne, la fiche relue décide et rien n’est préparé.
  const seul='P990001BB123001',dn=Object.keys(avant).find(k=>k.startsWith('CN='+seul+','));
  await s.banc({op:'poser',dn,attribut:'userAccountControl',valeurs:['4098']});const change=await s.photo();
  await s.clic(onglet);await tuile('adOnly').click();await app.getByRole('button',{name:'Préparer la désactivation · '+seul}).click();
  await page.waitForFunction(()=>/n’est pas possible ici/.test(document.getElementById('status').textContent));await libre();
  assert.equal(await app.locator('.ad-edit-plan').count(),0);
  // Relu désactivé, il propose l’étude du retrait, qui reste un diagnostic.
  await s.clic(onglet);await s.clic('Lire tous les ordinateurs');await tuile('adOnly').click();
  await app.getByRole('button',{name:'Étudier le retrait · '+seul}).click();
  await app.locator('.ad-retire[open] h4').first().waitFor();await libre();assert.match(await s.lire('.ad-retire'),/Constats/);
  // Le diagnostic arrive sous les yeux et au clavier, pas plus haut ou plus bas dans la page.
  assert.equal(await page.evaluate(()=>document.activeElement.closest('.ad-retire')?.open),true);
  assert(await page.evaluate(()=>{const b=document.querySelector('.ad-retire[open] h4').getBoundingClientRect();return b.top>=0&&b.bottom<=innerHeight}),'Diagnostic hors de l’écran');await s.vue('ecarts-retrait');
  assert.deepEqual(ecarts(change,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[]);
  // Un poste s’ouvre dans Postes sans se cocher, puis la vérification part des postes cochés.
  await s.clic(onglet);await tuile('ghosts').click();await app.getByRole('button',{name:'Postes · P990001ZZ999001'}).click();
  assert.equal(await page.evaluate(()=>document.body.dataset.page),'Postes');assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);
  assert(await page.locator('#machineDirectory').isDisabled());await page.locator('#machineAllHosts').click();
  for(const n of [nom,'P990001ZZ999001'])await page.getByRole('checkbox',{name:'Sélectionner '+n}).check();
  await s.apres(()=>page.locator('#machineDirectory').click());
  assert.equal(await nombre('pairs'),1);assert.equal(await nombre('ghosts'),1);assert.equal(await tuile('adOnly').count(),0);
  assert.match(await s.lire('.ad-gaps-view'),/2 postes cochés sur 4/);await s.vue('ecarts-selection');
  assert.deepEqual(ecarts(change,await s.photo()),[]);assert.deepEqual(await s.ecritures(),[])
 },

 // Défaire depuis le reçu, puis renommer et ranger un poste avec deux confirmations.
 async inverse(s){
  const {page}=s,cible=compte('Dominique Essai'),lire=async q=>(await page.locator(q).innerText()).replace(/\s+/g,' ');
  const recus=async()=>{await page.evaluate(()=>show('Annuaire'));await s.clic(s.op('records'))};
  await s.fiche(['Utilisateurs','Accueil'],'Dominique Essai');
  const avant=await s.photo();
  await s.clic(s.op('prepareAccountDisable'));await s.question(s.op('accountDisable'));await s.accepter();
  assert.deepEqual(ecarts(avant,await s.photo()),['CN=Dominique Essai userAccountControl']);await s.ecritures();
  await recus();await s.op('undoRecord').scrollIntoViewIfNeeded();await s.vue('recus');await s.clic('Préparer l’action inverse');assert(await s.app.locator('.ad-undo').evaluate(n=>n.getBoundingClientRect().top<innerHeight&&n.getBoundingClientRect().top>=0),'l’aperçu inverse est à l’écran');
  assert.match(await s.lire('.ad-undo'),/Activer|Réactiver/);await s.vue('inverse');
  assert.deepEqual(await s.ecritures(),[]);
  assert.match(await s.question(s.op('accountEnable')),/Dominique Essai/);await s.accepter();
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.equal((await s.ecritures()).length,1);
  // Un lien de groupe : le geste à confirmer suit le bandeau, à l’écran, sans chercher plus bas dans la fiche.
  await s.fiche(['Utilisateurs','Accueil'],'Camille Exemple');
  await s.clic(s.app.locator('[data-op=manageRelation]').nth(1));await s.question(s.op('groupRemove'));await s.accepter();
  assert.equal((await s.ecritures()).length,1);
  await page.setViewportSize({width:900,height:600});
  await recus();await s.op('undoRecord').focus();await s.apres(()=>page.keyboard.press('Enter'));await s.vue('inverse-groupe');
  assert.equal(await page.evaluate(()=>document.activeElement.className),'card tint ad-undo');
  assert(await s.op('groupAdd').evaluate(n=>{const r=n.getBoundingClientRect();return r.top>=0&&r.bottom<innerHeight-70&&!!n.closest('.ad-undo')}),'le geste inverse est à l’écran');
  assert.doesNotMatch(await s.lire('.ad-undo'),/UTC/);
  await page.keyboard.press('Tab');assert.equal(await page.evaluate(()=>document.activeElement.dataset.op),'groupAdd');
  assert.match(await s.question(s.op('groupAdd')),/Camille Exemple/);await s.accepter();
  assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.equal((await s.ecritures()).length,1);
  await page.setViewportSize({width:1366,height:900});
  // Le premier reçu ne correspond plus à la fiche.
  await recus();
  await s.clic(s.app.locator('[data-op=undoRecord]').nth(3));
  assert.match(await s.statut(),/La fiche a changé depuis\. L’inverse n’est plus sûr/);
  assert.deepEqual(await s.ecritures(),[]);

  // Le poste passe de AA à BB. Le nom d’abord, relu, puis l’unité.
  const ou=code=>',OU=990_'+code+',OU=SITES,OU=WINDOWS 11,OU=Postes,'+BASE,neuf='S990001BB123001';
  await s.connecter('WXDEMO\\tech.delegue');
  await page.locator('#target').fill('P990001AA123001');await page.evaluate(()=>show('Renommer'));
  await s.apres(()=>page.locator('#Renommer [data-job=Names]').click());
  await page.locator('#peTypes [data-code=S]').click();
  await page.locator('#peSites button').filter({hasText:'BB'}).click();await page.locator('#service').fill('123');
  await page.locator('#moveOnRename').check();
  await s.apres(()=>page.locator('#findName').click());await page.waitForFunction(()=>!wxBusy());
  assert.match(await lire('#peChanges'),/Type P · Portable S · Fixe .*Site AA BB .*Unité OU=990_AA.* OU=990_BB.*Destination · Lu/);
  assert(await page.locator('#peMove').isDisabled());await s.vue('parcours-nom');
  assert.match(await s.question(page.locator('#rename')),new RegExp(neuf));await s.accepter();
  await page.waitForFunction(()=>!wxBusy()&&!document.getElementById('peMove').disabled);
  assert.equal((await s.ecritures()).length,1);
  assert.deepEqual(await s.constat('CN='+neuf+ou('AA'),'sAMAccountName'),[neuf+'$']);await s.vue('parcours-unite');
  assert.match(await s.question(page.locator('#peMove')),/990_BB/);await s.accepter();
  assert.equal((await s.ecritures()).length,1);
  assert.deepEqual(await s.constat('CN='+neuf+ou('BB'),'sAMAccountName'),[neuf+'$']);
  assert.match(await lire('#peUnit'),/déplacé/);
  // Le reçu du rangement ramène à l’écran ordinaire, avec l’unité d’origine déjà vérifiée.
  await recus();await s.clic(s.app.locator('[data-op=undoRecord]').first());
  await page.waitForFunction(()=>document.body.dataset.page==='Ou'&&!wxBusy()&&!document.getElementById('move').disabled);
  assert.match(await lire('#newOU'),/OU=990_AA/);assert.equal(await page.locator('#ouSite').inputValue(),'AA');await s.vue('inverse-unite');
  await s.question(page.locator('#move'));await s.accepter();
  assert.equal((await s.ecritures()).length,1);
  assert.deepEqual(await s.constat('CN='+neuf+ou('AA'),'sAMAccountName'),[neuf+'$'])
 }
};
// Lot de noms corrigé au clavier, puis généré quand il ne reste aucun conflit.
// Arrivée d’une personne : homonyme vu, modèle montré, compte désactivé, groupes un par un, compte rendu.
// Une zone de l’annuaire en grand et clair, puis en petit et sombre. Seulement avec WX_SCREENS.
const captures=(s,zone,nom)=>async titre=>{
  if(!process.env.WX_SCREENS)return;
  const taille=s.page.viewportSize();
  for(const [theme,width,height] of [['light',1366,768],['dark',900,600]]){
   await s.page.setViewportSize({width,height});
   await s.page.evaluate(t=>{document.documentElement.dataset.theme=t},theme);
   await s.app.locator(zone).evaluate(n=>n.scrollIntoView({block:'start'}));
   await s.page.waitForTimeout(400);await s.vue(nom+'-'+titre+'-'+width)
  }
  await s.page.evaluate(()=>{document.documentElement.dataset.theme='light'});await s.page.setViewportSize(taille)
};
scenarios.arrivee=async s=>{
 const nom='Zoé Arrivante',dn='CN='+nom+',OU=Accueil,OU=Utilisateurs,'+BASE,form=s.app.locator('.ad-account-create form'),vues=captures(s,'.ad-arrival','arrivee');
 await s.banc({op:'ajouter',dn:'OU=Technique,OU=Utilisateurs,'+BASE,nom,classe:'user',compte:'zoe.a'});
 const avant=await s.photo();
 await s.unite('Utilisateurs','Accueil');await s.deplier('Créer un compte dans cette unité');
 // Un champ obligatoire vide garde la main sur le formulaire.
 await s.app.locator('[data-op=prepareAccountCreate]').click();
 assert.equal(await form.locator('[name=given]').evaluate(n=>n.matches(':invalid')&&n===document.activeElement),true);
 for(const [cle,texte] of [['given','Zoé'],['surname','Arrivante'],['account','zoe.arrivante'],['model','camille.exemple']])await form.locator('[name='+cle+']').fill(texte);
 await s.clic(s.op('prepareAccountCreate'));
 let page=await s.lire('.ad-arrival');
 assert.match(page,/Une personne porte déjà ce nom[\s\S]*zoe\.a/);
 assert.match(page,/Bureau – Vide ou non lisible/);
 // L’aperçu prend la main, et le clavier suffit pour corriger.
 await s.page.waitForFunction(()=>document.activeElement?.dataset.op==='arrivalCancel');
 await vues('apercu');
 await s.page.keyboard.press('Enter');
 await form.locator('[name=surname]').waitFor();
 assert.equal(await form.locator('[name=surname]').inputValue(),'Arrivante');
 await s.clic(s.op('prepareAccountCreate'));
 await s.clic(s.app.locator('[data-op=arrivalField][aria-label="Ne pas copier : Service"]'));
 assert.match(await s.lire('.ad-arrival'),/Service Accueil Non copiée/);
 await s.page.waitForFunction(()=>document.activeElement?.getAttribute('aria-label')==='Copier : Service');
 assert.deepEqual(ecarts(avant,await s.photo()),[]);
 const question=await s.question(s.op('accountCreate'));
 assert.match(question,/Créer le compte désactivé « Zoé Arrivante » \(zoe\.arrivante\)[\s\S]*Une personne porte déjà ce nom/);
 assert.match(question,/État – Désactivé, sans mot de passe ni groupe/);
 assert.doesNotMatch(question,/Service/);
 assert.match(await s.accepter(),/Création vérifiée. Le compte est désactivé/);
 assert.deepEqual(ecarts(avant,await s.photo()),['+ '+dn]);
 assert.deepEqual(await s.constat(dn,'userAccountControl'),['514']);
 assert.match(await s.lire('.ad-arrival'),/Mot de passe · À définir. Saisir le mot de passe/);
 await vues('suite');
 assert.match(await s.question(s.app.locator('.ad-arrival [data-op=passwordReset]')),/Le compte est désactivé et le restera/);
 await s.page.locator('#cancelConfirm').click();
 await s.page.locator('#confirmDialog').waitFor({state:'hidden'});
 await s.clic(s.op('arrivalGroups'));
 for(let i=0;i<2;i++){
  await s.clic(s.op('adLinkReview'));
  const ajout=s.app.locator('[data-op=groupAdd]');
  if(!await ajout.count()){assert.match(await s.statut(),/appartient lui-même/);await s.clic(s.op('adLinkSkip'));continue}
  assert.match(await s.question(ajout),/Le compte est désactivé et le restera/);
  await s.accepter()
 }
 await s.clic(s.op('adLinkClose'));
 page=await s.lire('.ad-arrival');
 assert.match(page,/GG Mobile · Vérifié/);assert.match(page,/GG Accueil · Ignoré/);assert.match(page,/Reprendre un par un/);
 assert.deepEqual(await s.constat(dn,'memberOf'),[groupe('GG Mobile')]);
 await vues('groupes');
 await s.clic(s.op('arrivalClose'));
 assert.equal(await s.app.locator('.ad-arrival').count(),0);
 // Une création puis un seul lien. Rien d’autre n’est parti.
 assert.equal((await s.ecritures()).length,2)
};
scenarios.depart=async s=>{
 const {page,app}=s,dn=compte('Sacha Démo','Technique'),zone='.ad-departure',vues=captures(s,zone,'depart');
 const lien=()=>s.constat(dn,'memberOf'),etat=()=>s.constat(dn,'userAccountControl');
 await s.parc([releve(1,'P990001AA123001','wxdemo.local','WXDEMO\\sacha.demo'),releve(2,'P990001AA123002','wxdemo.local','camille.exemple')]);
 await s.fiche(['Utilisateurs','Technique'],'Sacha Démo');
 const avant=await s.photo();
 // Le diagnostic s’ouvre depuis la fiche, puis prend la main.
 await s.clic(s.op('departureRead'));
 await page.waitForFunction(()=>document.activeElement?.closest('.ad-departure')&&document.activeElement.tagName==='H2');
 let texte=await s.lire(zone);
 assert.match(texte,/Départ en cours · Sacha Démo[\s\S]*Ce qui manque au diagnostic[\s\S]*Groupe principal hors du périmètre/);
 for(const attendu of [/Groupes directs · 2/,/Postes observés · 1/,/Comptes dont elle est responsable · 1/,/Postes déclarés · 0/,/Disponible une fois le compte désactivé/])assert.match(texte,attendu);
 await vues('diagnostic');
 // Sans la case cochée, rien ne se prépare.
 const verifier=app.locator('[data-op=departureDisable]');
 await verifier.click();
 assert.equal(await app.locator(zone+' [name=checked]').evaluate(n=>n.matches(':invalid')&&n===document.activeElement),true);
 // Une liste se déplie et la suite se prépare au clavier seul.
 await app.locator(zone+' summary').filter({hasText:'Groupes directs'}).focus();await page.keyboard.press('Enter');
 assert.match(await s.lire(zone),/GG Mobile · À retirer/);
 await app.locator(zone+' [name=checked]').focus();await page.keyboard.press('Space');await page.keyboard.press('Tab');
 assert.equal(await page.evaluate(()=>document.activeElement.dataset.op),'departureDisable');
 await s.apres(()=>page.keyboard.press('Enter'));
 await page.waitForFunction(()=>document.activeElement?.dataset.op==='cancelEditPlan');
 assert.deepEqual(ecarts(avant,await s.photo()),[]);
 await vues('apercu');
 assert.match(await s.question(s.op('accountDisable')),/Sacha Démo[\s\S]*Actif Désactivé/);
 await s.accepter();
 assert.deepEqual(await etat(),['514']);assert.equal((await lien()).length,2);
 texte=await s.lire(zone);
 assert.match(texte,/Désactivation · Compte désactivé et relu le[\s\S]*2 à retirer, un par un/);
 await vues('groupes');
 await app.locator(zone+' [name=checked]').check();
 await s.clic(s.op('departureGroups'));
 assert.equal((await lien()).length,2);
 await s.clic(s.op('adLinkReview'));
 assert.match(await s.question(s.op('groupRemove')),/Retirer l’utilisateur « Sacha Démo »[\s\S]*Le compte est désactivé et le restera/);
 await s.accepter();
 assert.equal((await lien()).length,1);
 await s.clic(s.op('adLinkReview'));await s.clic(s.op('adLinkSkip'));await s.clic(s.op('adLinkClose'));
 texte=await s.lire(zone);
 assert.match(texte,/1 refusé ou ignoré\./);assert.match(texte,/Reprendre un par un/);assert.match(texte,/· Retiré et vérifié/);
 await vues('resultat');
 // Un nouveau diagnostic garde ce qui est déjà fait.
 await s.clic(app.locator(zone+' [data-op=departureRead]'));
 assert.match(await s.lire(zone),/Compte désactivé et relu le/);
 // En lecture seule, le diagnostic se relit et le reste ne part pas.
 await page.locator('#wxReadOnly').click();await page.locator('#wxReadOnlyBar').waitFor();await page.waitForFunction(()=>!wxBusy());
 const reprise=app.locator(zone+' [data-op=departureGroups]');
 assert.equal(await reprise.isDisabled(),true);
 await s.clic(app.locator(zone+' [data-op=departureRead]'));
 assert.match(await s.lire(zone),/GG [^·]+ · Ignoré/);assert.equal((await lien()).length,1);
 await page.locator('#wxReadOnlyBar').getByRole('button',{name:'Désactiver'}).click();await dialogue(s,'Désactiver la lecture seule');await page.waitForFunction(()=>!wxBusy());
 // Les postes restent à un clic, et le suivi revient avec la recherche.
 await s.clic(app.locator(zone+' [data-op=observed]'));
 assert.match(await app.innerText(),/P990001AA123001/);assert.equal(await app.locator(zone).count(),0);
 await s.clic(s.op('search'));
 await s.clic(s.op('departureClose'));
 assert.equal(await app.locator(zone).count(),0);
 // Un compte et un lien : rien d’autre n’a bougé, et la fiche existe toujours.
 assert.deepEqual(ecarts(avant,await s.photo()).filter(e=>/^[+-] /.test(e)),[]);
 assert.equal((await s.ecritures()).length,2)
};
scenarios.aligner=async s=>{
 const {page,app}=s,dn=compte('Sacha Démo','Technique'),zone='.ad-align',vues=captures(s,zone,'aligner');
 await s.banc({op:'membre',dn:groupe('GG Vide'),objet:compte('Camille Exemple'),present:true});
 await s.fiche(['Utilisateurs','Technique'],'Sacha Démo');
 const avant=await s.photo();
 await s.clic(s.op('alignOpen'));
 await page.waitForFunction(()=>document.activeElement?.closest('.ad-align')&&document.activeElement.tagName==='H2');
 assert.equal(await app.locator('.ad-align-model').count(),0);
 // Le compte de référence se saisit et se lance au clavier.
 await app.locator(zone+' [name=account]').fill('camille.exemple');
 await s.apres(()=>page.keyboard.press('Enter'));
 let texte=await s.lire(zone);
 assert.match(texte,/Comparé à Camille Exemple[\s\S]*Chez la référence seulement · 2[\s\S]*Chez ce compte seulement · 1/i);
 assert.equal(await app.locator(zone+' input:checked').count(),0);
 await vues('ecarts');
 for(const nom of ['GG Vide','GG Équipe']){await app.locator(zone+' li').filter({hasText:nom}).locator('input').focus();await page.keyboard.press('Space')}
 await s.clic(s.op('alignPrepare'));
 assert.deepEqual(ecarts(avant,await s.photo()),[]);
 await s.clic(s.op('adLinkReview'));
 assert.match(await s.question(s.op('groupAdd')),/GG Vide/);await s.accepter();
 await s.clic(s.op('adLinkReview'));await s.clic(s.op('adLinkSkip'));await s.clic(s.op('adLinkClose'));
 texte=await s.lire(zone);
 assert.match(texte,/GG Vide\s*Vérifié/);assert.match(texte,/GG Équipe\s*Ignoré/);
 assert.equal((await s.constat(dn,'memberOf')).length,3);
 // Le modèle de l’unité apparaît une fois gardé.
 await s.clic(s.op('alignModelKeep'));
 assert.match(await s.lire('.ad-align-choice'),/Modèle de l’unité « Utilisateurs › Technique »\s*Camille Exemple/);
 await vues('modele');
 // En lecture seule, comparer reste possible et préparer non.
 await page.locator('#wxReadOnly').click();await page.locator('#wxReadOnlyBar').waitFor();await page.waitForFunction(()=>!wxBusy());
 assert.equal(await app.locator(zone+' [data-op=alignPrepare]').isDisabled(),true);
 await s.clic(app.locator(zone+' [data-op=alignRead][data-key=again]'));
 await page.locator('#wxReadOnlyBar').getByRole('button',{name:'Désactiver'}).click();await dialogue(s,'Désactiver la lecture seule');await page.waitForFunction(()=>!wxBusy());
 await s.clic(s.op('alignClose'));assert.equal(await app.locator(zone).count(),0);
 assert.equal((await s.constat(dn,'memberOf')).length,3);assert.equal((await s.ecritures()).length,1)
};
scenarios.liste=async s=>{
 const {page,app}=s,vues=captures(s,'.ad-listed','liste'),form='.ad-paste-form';
 const avant=await s.photo();
 await app.locator('.ad-paste>summary').focus();await page.keyboard.press('Enter');
 // Un fichier remplit la zone. Rien ne se cherche avant le bouton.
 const noms='Compte\r\ncamille.exemple\r\nWXDEMO\\sacha.demo\r\nExemple, Camille\r\npersonne.inconnue\r\nGG Vide\r\n***\r\n';
 await app.locator(form+' input[type=file]').setInputFiles({name:'liste.txt',mimeType:'text/plain',buffer:Buffer.from(noms)});
 await page.waitForFunction(()=>document.querySelector('.ad-paste-form textarea').value.includes('sacha'));
 await app.locator(form+' [name=expected]').selectOption('user');
 await s.clic(s.op('adListRead'));
 const texte=await s.lire('.ad-listed');
 assert.match(texte,/Liste collée · 2 sélectionnés · 1 absent · 1 en double · 1 d’un autre type · 1 hors recherche/);
 assert.match(await app.innerText(),/2 \/ 100 sélectionnés/);
 for(const mot of ['Absent','En double, même objet que la ligne 2','Type inattendu','Non reconnu'])assert.ok((await app.locator('.ad-listed').innerText()).includes(mot),mot);
 await vues('resultat');
 // La sélection se garde, se retire de l’écran, puis revient après relecture des GUID.
 await app.locator('.ad-paste>summary').click();
 await app.locator('.ad-paste-save [name=name]').fill('Revue du mois');
 await s.clic(s.op('adListSave'));
 await s.clic(s.op('adUnpick'));
 if(!await app.locator('.ad-paste').evaluate(n=>n.open))await app.locator('.ad-paste>summary').click();
 await s.clic(s.op('adListRecall'));
 assert.match(await s.lire('.ad-listed'),/Sélection « Revue du mois » · 2 sélectionnés/);
 assert.match(await app.innerText(),/2 \/ 100 sélectionnés/);
 if(!await app.locator('.ad-paste').evaluate(n=>n.open))await app.locator('.ad-paste>summary').click();
 await captures(s,'.ad-paste','liste')('gardees');
 await s.clic(s.op('adListClose'));
 assert.deepEqual(ecarts(avant,await s.photo()),[]);assert.equal((await s.ecritures()).length,0)
};
scenarios.lot=async s=>{
 const {page}=s,vue=page.locator('#Interventions'),poste=(n,nom,plus)=>({...releve(n,nom),ou:'OU=990_AA',...plus});
 await s.parc([poste(1,'P990001AA123001'),poste(2,'P990001AA123002'),poste(3,'P990001AA123003'),poste(9,'P990001AA123003',{contact:'2026-06-01T07:00:00'}),poste(5,'S990001BB851001',{contact:'',ou:''})]);
 await page.evaluate(()=>show('Interventions'));await page.waitForFunction(()=>!wxBusy());
 await vue.locator('[name=names]').fill('P990001AA123001\nP990001AA123002;S990001BB851001\nP990001AA123003\nABSENT\nP990001AA123001');
 await vue.locator('[name=site]').fill('BB');await vue.locator('[name=service]').fill('851');
 const entree=()=>s.apres(()=>page.keyboard.press('Enter')),ici=()=>page.evaluate(()=>{const n=document.activeElement;return [n.dataset.op||n.tagName,n.closest('tr')?.cells[0].textContent||''].join(' ').trim()});
 const ligne=n=>vue.locator('tbody tr:not(.pe-holders)').nth(n),texte=async q=>(await vue.locator(q).innerText()).replace(/\s+/g,' ');
 await vue.locator('[data-op=preview]').focus();await entree();
 assert.match(await texte('.pe-summary'),/^5 postes 5 conflits/);assert.equal(await ici(),'dropConflicts');
 // Une ligne répétée se retire. Un autre nom n’y changerait rien : il n’est pas proposé.
 assert.equal(await ligne(0).locator('summary').count(),0);
 assert.match(await vue.locator('.pe-holders').nth(1).innerText(),/P990001AA123002 · Dernier contact 31\/12\/2026[\s\S]*S990001BB851001 · Dernier contact – · –/);
 await ligne(1).locator('summary').focus();await page.keyboard.press('Enter');
 await ligne(1).locator('[name=target]').fill('s990001bb851044');await entree();
 assert.match(await ligne(1).innerText(),/S990001BB851044[\s\S]*Prêt/);assert.equal(await ici(),'SUMMARY 2');
 await ligne(3).locator('[data-op=drop]').focus();await entree();assert.equal(await ici(),'drop 5');
 await vue.locator('[data-op=dropConflicts]').focus();await entree();
 assert.match(await texte('.pe-summary'),/^2 postes 0 conflit /);assert.equal(await ici(),'appendPreview');
 await entree();assert.match(await vue.innerText(),/P990001BB851001[\s\S]*S990001BB851044/);
 assert.deepEqual(await s.ecritures(),[])
};
// Un poste du relevé WAPT fictif, avec la session que WAPT y a vue.
const releve=(numero,nom,domaine='wxdemo.local',session='')=>({name:nom,fqdn:nom+'.'+domaine,uuid:'00000000-0000-4000-8000-'+String(numero).padStart(12,'0'),
 site:'990_AA',status:'OK',reachable:'OK',version:'2.6.1',contact:'2026-12-31T07:50:00',inventory:'2026-12-31T06:00:00',user:session,
 relationUsers:session?[{source:'connected',account:session,login:session.split('\\').pop(),stamp:'2026-12-31'}]:[]});
// Une question simple de la page, sans lecture à cocher ni nom à recopier.
async function dialogue(s,titre){
 const n=s.page.locator('#confirmDialog');await n.waitFor();assert((await n.innerText()).includes(titre));
 await s.apres(()=>n.locator('#approve').click())
}

jouer('Recette AD',scenarios,annuaire).catch(error=>{console.error(error);process.exit(1)});
