'use strict';
// Les onze scénarios AD de docs/ANNUAIRE.md, joués au clic dans la vraie page,
// puis chaque geste du clic droit, la lecture seule, le masquage de l’écran sur une
// écriture préparée, le chemin d’un compte verrouillé jusqu’au poste en cause et la
// prise d’appel.
// Le contrôleur Rust livré répond depuis un processus d’essai. Seuls l’annuaire
// et Windows sont fictifs. L’état final se relit toujours hors de la console.
const {spawn,spawnSync}=require('node:child_process');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
const RUST=path.resolve(__dirname,'../Rust');
const BASE='OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local';
const compte=(nom,unite='Accueil')=>'CN='+nom+',OU='+unite+',OU=Utilisateurs,'+BASE;
const groupe=(nom,unite='Applications')=>'CN='+nom+',OU='+unite+',OU=Groupes,'+BASE;

function source(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const read=file=>fs.readFileSync(path.join(process.env.WX_DEV_ROOT||RUST,file),'utf8');
 const manifest=read('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>read('interface/'+m[1]+'.js')).join('\n');
 return read('interface/index.html').replace('/* NAVIGATION */',()=>read('interface/nav.css')).replace('</body>',()=>'<script>'+scripts+'</script></body>');
}

// Le programme d’essai de cargo test. WX_BANC donne son chemin, ou le fichier
// des messages JSON de cargo quand la compilation a eu lieu dans une autre étape.
function programme(){
 const donne=process.env.WX_BANC;let messages;
 // La CI compile dans une autre étape, avec les variables de Visual Studio.
 assert(donne||!process.env.CI,'WX_BANC absent. Transmettre le programme compilé par l’étape Rust.');
 if(donne&&!donne.endsWith('.json'))return donne;
 if(donne)messages=fs.readFileSync(donne,'utf8');
 else{
  const run=spawnSync('cargo',['test','--locked','--lib','--no-run','--message-format=json'],{cwd:RUST,encoding:'utf8',maxBuffer:1<<28,stdio:['ignore','pipe','inherit']});
  assert.equal(run.status,0,'Programme d’essai Rust indisponible. Lancez d’abord cargo test --locked.');
  messages=run.stdout
 }
 return messages.split('\n').filter(Boolean).map(line=>JSON.parse(line)).filter(m=>m.executable&&m.profile?.test&&m.target.kind.includes('lib')).at(-1).executable
}

// Lancé sans cargo, le programme trouve le chargeur WebView2 dans le dossier livré.
const CHEMIN=[path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT'),process.env.PATH].join(path.delimiter);

function pilote(bin){
 const child=spawn(bin,['directory::banc::pilote::piloter','--ignored','--exact','--nocapture'],{env:{...process.env,PATH:CHEMIN}});
 const attentes=[],journal=[];let vue=()=>{},reste='';
 child.stdout.setEncoding('utf8').on('data',texte=>{
  const lignes=(reste+texte).split('\n');reste=lignes.pop();
  for(const ligne of lignes){
   if(ligne.startsWith('@vue '))vue(ligne.slice(5));
   else if(ligne.startsWith('@banc '))attentes.shift().resolve(JSON.parse(ligne.slice(6)))
  }
 });
 child.stderr.setEncoding('utf8').on('data',texte=>journal.push(texte));
 const fini=new Promise(resolve=>child.on('exit',code=>{
  attentes.forEach(a=>a.reject(new Error('Pilote arrêté. '+journal.join(''))));resolve(code)
 }));
 return {
  vers:texte=>child.stdin.write('@vue '+texte+'\n'),
  ecoute:run=>{vue=run},
  ordre:demande=>new Promise((resolve,reject)=>{attentes.push({resolve,reject});child.stdin.write('@banc '+JSON.stringify(demande)+'\n')}),
  async fin(){child.stdin.end();assert.equal(await fini,0,journal.join(''))}
 }
}
const pont=()=>{
 const suivis=[];window.recus=0;window.partis=[];
 window.wxDire=texte=>{const data=JSON.parse(texte);suivis.forEach(run=>run({data}));recus++};
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,run){if(event==='message')suivis.push(run)},
  postMessage(message){
   partis.push(message.action);
   // Aucun serveur WAPT ici. Le relevé fictif donné au pilote se lit aussi dans la page.
   if(message.action==='Api'&&window.parcFictif){
    const base={server:'https://wapt.exemple.invalid',user:'technicien',savedUser:'technicien'},vu='2026-12-31T06:00:00';
    const data=message.op==='probe'?base:message.op==='inventory'?{uuid:message.arg,text:'',tree:{wapt:{errors_count:2,running_tasks_count:0}},contact:vu,inventory:vu,queue:{state:'quiet',ageSeconds:240,message:'',packages:{}}}:{...base,...parcFictif};
    return void setTimeout(()=>wxDire(JSON.stringify({action:'Api',ok:true,rid:message.rid,data})),5)
   }
   // Le presse-papiers du poste qui joue la recette n’est jamais modifié.
   if(message.action!=='Copy')return void wxHote(JSON.stringify(message));
   window.copie=message.text;
   setTimeout(()=>wxDire(JSON.stringify({action:'Copy',ok:true,data:{message:'Copié dans le presse-papier.'}})),5)
  }
 }
};

// La page n’accepte qu’un chemin Windows. Hors Windows, le banc lui en donne la forme.
const forme=texte=>process.platform==='win32'?texte:texte.replace(/("exportReceipt":\{[^}]*"path":")\//,'$1C:/');

async function fenetre(browser,bin,html){
 const hote=pilote(bin),erreurs=[];
 const context=await browser.newContext({viewport:{width:1366,height:900},locale:'fr-FR',permissions:['clipboard-read','clipboard-write']});
 const page=await context.newPage(),app=page.locator('#Annuaire'),dialogue=page.locator('#confirmDialog');
 page.setDefaultTimeout(20000);
 page.on('pageerror',error=>erreurs.push(error.message));
 await page.exposeFunction('wxHote',hote.vers);
 await page.addInitScript(pont);
 hote.ecoute(texte=>page.evaluate(texte=>wxDire(texte),forme(texte)).catch(()=>{}));
 const url='https://waptext.invalid/index.html';
 await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
 const net=texte=>texte.replace(/\s+/g,' ').trim();
 const s={
  page,app,dialogue,
  banc:hote.ordre,
  constat:(dn,attribut)=>hote.ordre({op:'constat',dn,attribut}),
  photo:()=>hote.ordre({op:'photo'}),
  ecritures:()=>hote.ordre({op:'ecritures'}),
  bouton:nom=>app.getByRole('button',{name:nom,exact:true}),
  op:nom=>app.locator('[data-op="'+nom+'"]').first(),
  // Attendre la réponse native complète, comme l’opérateur.
  async apres(run){
   const avant=await page.evaluate(()=>recus);await run();
   await page.waitForFunction(n=>recus>n&&!wxBusy(),avant)
  },
  // Déplier les rubriques fermées autour de la commande, puis cliquer.
  async montrer(cible){
   const bouton=typeof cible==='string'?s.bouton(cible).first():cible;
   for(;;){
    const ferme=await bouton.evaluate(n=>{
     let bloc;
     for(let p=n.parentElement;p;p=p.parentElement)if(p.matches('details:not([open])')&&!n.closest('summary'))bloc=p;
     bloc?.querySelector('summary').setAttribute('data-recette','');return !!bloc
    });
    if(!ferme)return bouton;
    const titre=page.locator('[data-recette]');
    await titre.click();await titre.evaluate(n=>n.removeAttribute('data-recette'))
   }
  },
  async clic(cible){const bouton=await s.montrer(cible);await s.apres(()=>bouton.click())},
  statut:async()=>net(await page.locator('#status').textContent()),
  // Texte visible à partir du dernier titre donné.
  async bloc(titre,longueur=600){
   const texte=net(await app.innerText()),debut=texte.toLowerCase().lastIndexOf(titre.toLowerCase());
   assert(debut>=0,'bloc absent : '+titre);return texte.slice(debut,debut+longueur)
  },
  lire:async cible=>net(await (typeof cible==='string'?app.locator(cible).first():cible).innerText()),
  async deplier(titre){
   const bloc=app.locator('summary').filter({hasText:titre}).first();
   if(!await bloc.evaluate(n=>n.parentElement.open))await bloc.click()
  },
  async ouvrir(){
   await page.goto(url);
   await page.waitForFunction(()=>recus>1&&!wxBusy());
   await app.locator('[data-op=find]').first().waitFor()
  },
  // Une fenêtre neuve sur le même annuaire, avec ces postes connus de WAPT.
  async parc(postes){
   const stamp='31/12/2026 08:00:00';
   await page.addInitScript(p=>{window.parcFictif=p},{revision:1,stamp,hosts:postes});
   // La page démarre sans relevé, comme le moteur. La session fictive s’ouvre ensuite.
   await hote.ordre({op:'rouvrir'});await s.ouvrir();await hote.ordre({op:'parc',postes,revision:1});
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
  // La question native, avec la case de lecture et le nom à recopier.
  async question(cible){
   await (await s.montrer(cible)).click();
   await dialogue.waitFor();
   return net(await dialogue.innerText())
  },
  async accepter(){
   const oui=dialogue.locator('#approve');
   assert(await oui.isDisabled(),'confirmation possible sans lecture');
   await dialogue.locator('#confirmReviewed').check();
   if(await dialogue.locator('#confirmGroupInput').isVisible()){
    assert(await oui.isDisabled(),'confirmation possible sans recopie');
    await dialogue.locator('#confirmGroupInput').fill(await dialogue.locator('#confirmGroupId').textContent())
   }
   await s.apres(()=>oui.click());
   return s.statut()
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
  },
  async coller(champ,texte){
   await page.evaluate(texte=>navigator.clipboard.writeText(texte),texte);
   await champ.focus();await page.keyboard.press('ControlOrMeta+V')
  },
  async refuser(){await s.apres(()=>dialogue.locator('#cancelConfirm').click());return s.statut()},
  async vue(nom){if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Recette-'+nom+'.png')})},
  // Chaque parcours a déjà relevé ses propres écritures. Il n’en reste aucune.
  async fermer(){
   assert.deepEqual(await s.ecritures(),[],'écriture non constatée par le parcours');
   await context.close();await hote.fin();assert.deepEqual(erreurs,[])
  }
 };
 await s.ouvrir();
 return s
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
   assert.match(audit,/0 nouveaux · 0 absents · 1 modifiés/);assert.match(audit,/Modifié · P990001AA123001/);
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
  assert.match(await s.bloc('Groupes directs · 0'),/^Groupes directs · 0 Lire les groupes imbriqués/);
  await s.clic('Lire les groupes imbriqués');
  const groupes=await s.bloc('Groupes imbriqués · 0');
  assert.match(groupes,/Groupe principal · CN=GG Équipe/);assert.doesNotMatch(groupes,/Lecture partielle/);
  // Retour depuis ce groupe. Les deux listes restent séparées.
  await s.fiche(['Groupes','Applications'],'GG Équipe');
  await s.clic('Lire les membres par groupe principal');
  const principaux=await s.bloc('Membres par groupe principal · 1',900);
  assert.match(principaux,/CN=Alex Principal/);assert.doesNotMatch(principaux,/Sacha/);
  assert.match(await s.bloc('Membres directs · 1',200),/CN=Sacha Démo/);
  await s.vue('appartenances');
  // Une unité hors de la branche rend la liste partielle.
  await s.clic('GG Accueil');await s.clic(s.op('detail'));
  assert.match(await s.bloc('Groupes directs · 1',120),/Liste partielle ou indisponible dans ce périmètre/);
  await s.clic('Lire les groupes imbriqués');
  const partiel=await s.bloc('Groupes imbriqués ·');
  assert.match(partiel,/Lecture partielle/);assert.doesNotMatch(partiel,/GG Voisin/);
  // Une liste illisible ne se présente jamais comme vide.
  await s.banc({op:'masquer',dn:groupe('GG Vide'),attribut:'member'});
  await s.clic('GG Vide');await s.clic(s.op('detail'));
  assert.match(await s.bloc('Membres directs · 0',140),/Liste non accessible au compte actif. Des liens peuvent exister/);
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
  await aide.locator('input').fill('Renforcer');
  assert.match(await s.lire(aide),/1 sur 56/);
  await aide.getByRole('button',{name:'Copier le CSV visible'}).click();
  await s.page.waitForFunction(()=>window.copie);
  const lignes=(await s.page.evaluate(()=>copie)).trim().split('\r\n');
  assert.equal(lignes.length,2);assert.match(lignes[1],/^"Renforcer les options de sécurité";"Annuaire";"Modification"/);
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
  await s.vue('controleurs');
  const page=(await s.lire('.ad-health')).toLowerCase();
  for(const source of etats.slice(1)){
   const vue=page.slice(page.lastIndexOf(source.nom+' ntds'));
   assert.equal(source.services.length,6);
   for(const [nom,etat] of source.services)assert(vue.includes((nom+' '+etat).toLowerCase()),source.nom+' '+nom);
   for(const lien of source.voisins||[])assert(vue.includes([lien.partner,lien.success,lien.attempt,lien.failures,lien.code].join(' ').toLowerCase()));
   if(!source.voisins)assert.match(vue,/réplication inconnue. vérifiez les droits et l’accès au contrôleur/)
  }
  // Une source devenue injoignable perd son état. L’autre garde le sien.
  await s.banc({op:'joignable',controleur:'srv-demo2.wxdemo.local',present:false});
  await choisir('srv-demo2','srv-demo3');
  const suite=await s.lire('.ad-health');
  assert.match(suite,/srv-demo2.wxdemo.local Lecture indisponible · état inconnu/i);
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
 // Chaque geste du clic droit est joué ici. Il lit, prépare un aperçu ou montre un bouton. Aucun n’écrit.
 async menus(s){
  const {page,app}=s,menu=page.locator('#wxMenu'),camille=compte('Camille Exemple');
  await s.banc({op:'poser',dn:camille,attribut:'lockoutTime',valeurs:['133000000000000000']});
  const avant=await s.photo(),ici='Entreprise Test › 990001-DEMO Exempleville › ';
  const ouvrir=async cible=>{
   await cible.click({button:'right'});await menu.waitFor();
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
    assert(vu.startsWith(attendu),nom+' · '+vu.slice(0,120));
    if(vu.startsWith('Encadré'))assert.equal(await s.statut(),nom.slice(0,-1)+' · '+(statut||'Vérifiez la fiche, puis utilisez l’élément encadré. Rien n’est envoyé.'));
    else if(statut)assert.equal(await s.statut(),nom.slice(0,-1)+' · '+statut);
    assert.deepEqual(await s.ecritures(),[],nom);
    if(process.env.WX_SCREENS)await s.vue('menus-'+tete.split(' ')[0]+'-'+nom.normalize('NFD').replace(/[^A-Za-z]+/g,''))
   }
  };
  const creations=[['Créer une sous-unité…','Encadré · Créer une sous-unité'],['Créer un groupe…','Encadré · Créer un groupe dans cette unité']];
  const lectures=(bilan='Choix')=>[['Afficher le contenu','Lu · '+bilan],['Charger les sous-unités','Lu · ']];
  await jouer(unite('DEMO 00'),()=>s.clic('Charger les sous-unités'),'DEMO 00 Racine de l’annuaire',[...lectures('0 sur 0 objets · DEMO 00'),...creations]);
  await jouer(unite('Accueil'),()=>s.unite('Utilisateurs','Accueil'),'Accueil Unité d’organisation '+ici+'Utilisateurs',
   [...lectures(),['Garder en favori','Lu · '],...creations,['Examiner avant retrait…','Lu · Étudier le retrait de cette unité']]);
  await jouer(ligne('Camille Exemple'),()=>contenu('Utilisateurs','Accueil'),'Camille Exemple Utilisateur · camille.exemple · verrouillé '+ici+'Utilisateurs › Accueil',[
   ['Lire la fiche et les groupes','Lu · Utilisateur · Détail'],['Groupes imbriqués','Lu · Lire les groupes imbriqués'],
   ['Dernière connexion par contrôleur','Lu · Vérifier la dernière connexion'],['Diagnostic des verrouillages','Lu · Période des verrouillages'],
   ['Déverrouiller…','Encadré · Déverrouiller le compte utilisateur'],['Réinitialiser le mot de passe…','Encadré · Changer le mot de passe…'],
   ['Exiger un nouveau mot de passe…','Aperçu · Annuler'],['Modifier l’échéance…','Encadré · Modifier l’expiration du compte'],
   ['Ajouter à un groupe…','Encadré · Gérer les groupes directs'],['Corriger la fiche…','Encadré · Corriger la fiche'],['Déplacer…','Encadré · Déplacer l’utilisateur'],
   ['Désactiver…','Aperçu · Annuler'],['Options de sécurité…','Encadré · Options de sécurité du compte'],['Examiner avant retrait…','Lu · Étudier le retrait de ce compte']]);
  // Un mot de passe sans expiration ajoute un geste. Le motif du refus, puis l’aperçu, viennent de la fiche.
  const dominique=ligne('Dominique Essai'),retablir='Rétablir l’expiration du mot de passe…';
  await contenu('Utilisateurs','Accueil');assert.match(await geste(dominique,retablir),/^Encadré · /);
  assert.equal(await s.statut(),'Rétablir l’expiration du mot de passe · Indisponible. D’autres options du compte empêchent ce retrait. Traitez-les d’abord.');
  const groupes=()=>contenu('Groupes','Applications'),debut=[['Lire la fiche et les membres','Lu · Groupe · Détail'],['Membres imbriqués','Lu · Lire les groupes imbriqués'],
   ['Ajouter un membre…','Encadré · Gérer les membres directs'],['Corriger la fiche…','Encadré · Corriger la fiche']];
  await jouer(ligne('GG Vide'),groupes,'GG Vide Groupe '+ici+'Groupes › Applications',[...debut,['Déplacer…','Encadré · Déplacer le groupe'],['Supprimer le groupe vide…','Aperçu · Annuler']]);
  // Un geste impossible dit pourquoi, avec la règle appliquée par la fiche.
  await jouer(ligne('GG Accueil'),groupes,'GG Accueil Groupe '+ici+'Groupes › Applications',[...debut,
   ['Déplacer…','Lu · ','Réservé aux groupes sans appartenance, sans compte principal et sans protection.'],
   ['Supprimer le groupe vide…','Encadré · Vérifier avant suppression','Le groupe a des membres ou appartient à un autre groupe.']]);
  const recherche=['Rechercher dans l’annuaire','Lu · Choix'],accueil=['Utilisateurs','Accueil'],applications=['Groupes','Applications'];
  const deCamille=()=>fiche(accueil,'Camille Exemple','Lire la fiche et les groupes');
  await jouer(lien('GG Accueil'),deCamille,'GG Accueil Groupe '+ici+'Groupes › Applications',[recherche,['Retirer le compte de ce groupe…','Lu · Gérer les ']]);
  await jouer(lien('Camille Exemple'),()=>fiche(applications,'GG Accueil','Lire la fiche et les membres'),'Camille Exemple Membre du groupe '+ici+'Utilisateurs › Accueil',[recherche,['Retirer ce membre du groupe…','Lu · Gérer les ']]);
  await jouer(lien('Alex Principal'),async()=>{await fiche(applications,'GG Équipe','Lire la fiche et les membres');await s.clic('Lire les membres par groupe principal')},
   'Alex Principal Utilisateur '+ici+'Utilisateurs › Technique',[recherche]);
  // Le responsable et chaque étape d’un lien imbriqué se retrouvent aussi, avec leur chemin exact.
  const trouve=async nom=>assert.match(await s.lire(app.locator('.card:has(.ad-results)').last()),new RegExp('Relation · CN='+nom+','));
  await jouer(app.locator('.ad-card div[data-object*="findManager"]'),deCamille,'Sacha Démo Compte '+ici+'Utilisateurs › Technique',[recherche]);await trouve('Sacha Démo');
  const imbrique=nom=>app.locator('.ad-card summary[data-object*="'+nom+'"]');
  await jouer(imbrique('GG Métier'),()=>fiche(accueil,'Camille Exemple','Groupes imbriqués'),'GG Métier Groupe '+ici+'Groupes › Applications',[recherche]);await trouve('GG Métier');
  await jouer(imbrique('Camille Exemple'),()=>fiche(applications,'GG Métier','Membres imbriqués'),'Camille Exemple Membre indirect '+ici+'Utilisateurs › Accueil',[recherche]);await trouve('Camille Exemple');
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

 // Prise d’appel : une saisie, la personne et ses postes, puis le déverrouillage sans changer d’écran.
 async appel(s){
  const {page}=s,cible=compte('Camille Exemple'),nom='P990001AA123001';
  await s.banc({op:'verrouiller',dn:cible,evenements:[[2,'P990001AA123002'],[3]]});
  await s.parc([releve(1,nom,'wxdemo.local','WXDEMO\\camille.exemple'),releve(2,'P990001AA123002')]);
  const vue=page.locator('#Appel'),libre=()=>page.waitForFunction(()=>!wxBusy()),lire=cible=>s.lire(vue.locator(cible));
  const chercher=async texte=>{await vue.locator('#apQuery').fill(texte);await vue.locator('#apQuery').press('Enter');await libre()};
  await page.evaluate(()=>show('Appel'));
  // Deux comptes portent ce mot, puis une faute de frappe : la liste, jamais un choix.
  await chercher('jetable');assert.match(await lire('#apSaid'),/^2 réponses/);assert(await vue.locator('#apFile').isHidden());
  // Au clavier, un compte désactivé se réactive avec sa confirmation. Annuler rend le clavier au même bouton.
  const clavier=()=>page.evaluate(()=>document.activeElement===document.body?'BODY':document.activeElement.textContent.trim());
  await vue.locator('#apRows button',{hasText:'Désactivé'}).press('Enter');await libre();assert.equal(await clavier(),'Jetable Inactif');
  const autres=vue.locator('#apUser').getByRole('button',{name:'Autres gestes'}),reactiver=page.locator('#wxMenu button',{hasText:'Réactiver le compte'});
  await autres.press('Enter');assert.match(await s.question(reactiver),/jetable\.inactif/);await s.refuser();assert.deepEqual(await s.ecritures(),[]);assert.equal(await clavier(),'Autres gestes');
  await autres.press('Enter');await s.question(reactiver);assert.match(await s.accepter(),/Compte réactivé/);await libre();
  assert.match(await lire('#apUser'),/^Jetable Inactif Relire Actif /);assert.equal((await s.ecritures()).length,1);
  await chercher('camile exemple');assert.match(await lire('#apSaid'),/^Aucune réponse exacte/);assert.match(await lire('#apRows'),/^Noms proches Camille Exemple/i);
  await chercher('introuvable zz');assert.match(await lire('#apSaid'),/^Aucune réponse dans l’annuaire \(périmètre de la console\) ni dans le parc/);
  // Son identifiant ouvre sa fiche. Le journal désigne un autre poste que celui où elle travaille.
  await chercher('camille.exemple');
  assert.match(await lire('#apUser'),/Camille Exemple.*Verrouillé.*GG Accueil.*Verrouillages 1 .*Poste appelant P990001AA123002/i);
  assert.deepEqual(await vue.locator('[data-block=host] h3').allTextContents(),[nom,'P990001AA123002']);
  assert.match(await vue.locator('[data-block=host]').first().innerText(),/Erreurs\s+2/);await s.vue('appel');
  const ouvrir=vue.locator('[data-command=accountUnlock]');
  assert.match(await s.question(ouvrir),/camille\.exemple/);await s.refuser();
  assert.deepEqual(await s.ecritures(),[]);assert.match(await lire('#apUser'),/Verrouillé depuis/);
  await s.question(ouvrir);await s.accepter();await libre();
  assert.deepEqual(await s.constat(cible,'lockoutTime'),['0']);assert.equal((await s.ecritures()).length,1);
  // L’écran n’a pas changé. La fiche dit l’état relu, et le diagnostic reste pour la note de ticket.
  assert.equal(await page.evaluate(()=>document.body.dataset.page),'Appel');assert.match(await lire('#apUser'),/Non verrouillé.*Verrouillages 1 .*Poste appelant P990001AA123002/);assert(await ouvrir.isDisabled());
  await vue.locator('#apNote summary').click();await page.waitForFunction(()=>document.getElementById('apNoteText').textContent);
  assert.match(await lire('#apNoteText'),/Compte · non inclus .*Verrouillage · Non verrouillé .*Verrouillages lus · 1 sur .*Poste appelant · non inclus/)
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
 }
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

(async()=>{
 const choix=(process.env.WX_SCENARIO||Object.keys(scenarios).join()).split(','),nombre=choix.length;
 const bin=programme(),html=source();
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const echecs=[];
 const suite=async()=>{
  for(let nom;nom=choix.shift();){
   const debut=Date.now();let s;
   try{s=await fenetre(browser,bin,html);await scenarios[nom](s);await s.fermer();console.log(nom+' · '+(Date.now()-debut)+' ms')}
   catch(error){echecs.push(nom);console.error(nom,error);if(s)await s.vue('echec-'+nom)}
  }
 };
 try{await Promise.all(Array.from({length:Math.min(4,os.availableParallelism())},suite))}
 finally{await browser.close()}
 if(echecs.length)throw new Error('Scénarios en échec : '+echecs.join(', '));
 console.log('Recette AD · '+nombre+' scénario(s) joué(s) depuis l’interface sur données fictives.')
})().catch(error=>{console.error(error);process.exit(1)});
