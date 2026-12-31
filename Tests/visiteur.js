'use strict';
// Visiteur automatique. Il ouvre la vraie page reliée au vrai contrôleur, au serveur
// WAPT fictif et à l’annuaire fictif, puis clique, tape, trie, coche et change d’écran
// au hasard. La même graine rejoue les mêmes gestes. Il ne tourne pas dans la CI.
//   node Tests/visiteur.js --graine 1 --pas 400 --taille 1366x768 --theme sombre
// Au premier écart : la graine, le pas, les dix derniers gestes et une capture.
// --tout continue après un écart et nomme chaque écart une seule fois. --journal écrit chaque geste.
// --sauf curseur,cadre tait des familles d’écarts déjà connues.
const fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const {chromium}=require('playwright');
const {programme,source,fenetre,dossier}=require('./pilote-natif.js');
const {nom}=require('./test-recette-parc.js');
const allerA=require('./navigation.js');

function options(args){
 const lues={graine:1,pas:400,taille:'1366x768',theme:'clair',postes:120,sauf:'',tout:false,journal:false};
 for(let i=0;i<args.length;i++){
  const cle=args[i].replace(/^--/,'');
  if(!Object.hasOwn(lues,cle))throw new Error('Option inconnue : '+args[i]);
  if(lues[cle]===false){lues[cle]=true;continue}
  lues[cle]=typeof lues[cle]==='number'?Number(args[++i]):args[++i]
 }
 const [largeur,hauteur]=lues.taille.split('x').map(Number);
 if(!(largeur>0&&hauteur>0&&lues.pas>0&&['clair','sombre'].includes(lues.theme)))throw new Error('Options incorrectes.');
 return {...lues,largeur,hauteur}
}
// Une suite de nombres fixée par la graine (mulberry32).
function tirage(graine){
 let a=graine>>>0;
 const suivant=()=>{
  a=a+0x6D2B79F5|0;let t=Math.imul(a^a>>>15,1|a);
  t=t+Math.imul(t^t>>>7,61|t)^t;return ((t^t>>>14)>>>0)/4294967296
 };
 return {
  chance:p=>suivant()<p,
  entier:n=>Math.floor(suivant()*n),
  parmi:liste=>liste[Math.floor(suivant()*liste.length)],
  // Chaque choix pèse le nombre donné.
  pese(liste,poids){
   const total=liste.reduce((s,x)=>s+poids(x),0);let r=suivant()*total;
   for(const x of liste)if((r-=poids(x))<0)return x;
   return liste.at(-1)
  }
 }
}
const TEXTES=['P990001AA123001','p990001bb','AA|BB','demo','demo-agenda','demo-polices','3','0','-1','99999999','été','l’agent',"l'agent",'<b>gras</b>','%','*','(','"',
 'Camille Martin','OU=','192.0.2.1','2026-12-31','a',' ','\u202e','x'.repeat(300),'wapt','erreur','1.0-1','#3','lecteur','00000000-0000-4000-8000-000000000005'];
// Ce que le serveur peut faire subir à une console ordinaire.
const PANNES=[
 {route:'hosts',genre:'code',code:503},{route:'hosts',genre:'illisible'},{route:'hosts',genre:'coupee'},{route:'host_data',genre:'refus',msg:'Lecture non autorisée'},
 {route:'packages',genre:'code',code:429,attente:'2'},{route:'',genre:'lente',ms:400},{route:'reporting_exec',genre:'refus',msg:'Rapport refusé'},
 {route:'',genre:'expiree'},{route:'trigger-action',genre:'perdue'},{route:'list-hosts',genre:'refus',msg:'forbidden'},{route:'host_tasks_status',genre:'code',code:500}];

// Noms internes qui ne doivent jamais s’afficher : réglages, actions et opérations.
function internes(){
 const lire=f=>fs.readFileSync(path.join(__dirname,'..',f),'utf8'),noms=new Set();
 const garder=nom=>{if(/^[a-zA-Z]+[a-z][A-Z][A-Za-z]*$/.test(nom))noms.add(nom)};
 const natif=lire('Rust/src/lib.rs');
 for(const [,nom] of natif.slice(natif.indexOf('fn route('),natif.indexOf('fn answer(')).matchAll(/"([A-Za-z]+)"/g))garder(nom);
 for(const [,nom] of lire('Rust/src/garde.rs').matchAll(/^\s+"([A-Za-z]+)",?$/gm))garder(nom);
 for(const [,nom] of lire('Rust/interface/garde.js').match(/\/\*refus\*\/(.*?)\/\*refus\*\//s)[1].matchAll(/"([A-Za-z]+)"/g))garder(nom);
 for(const [,nom] of lire('Rust/interface/features.js').matchAll(/^\s+\['[^']+','([A-Za-z]+)'/gm))garder(nom);
 return [...noms]
}

// Dans la page. Les commandes que le technicien peut atteindre maintenant.
function commandes(){
 const vu=n=>n.checkVisibility({opacityProperty:true,visibilityProperty:true});
 const ouvertes=[...document.querySelectorAll('dialog[open]')].filter(d=>d.matches(':modal'));
 // La fenêtre du dessus est la seule qui répond au centre de l’écran ou d’elle-même.
 const dessus=ouvertes.find(d=>{const r=d.getBoundingClientRect(),n=document.elementFromPoint(r.x+r.width/2,r.y+Math.min(r.height,innerHeight)/2);return n&&n.closest('dialog')===d})||ouvertes.at(-1);
 const racine=dessus||document.body,groupes=new Map();
 const cibles=[];window.visite=cibles;
 const titre=n=>(n.getAttribute('aria-label')||n.innerText||n.title||n.placeholder||n.closest('label')?.innerText||n.name||'').replace(/\s+/g,' ').trim().slice(0,60);
 for(const n of racine.querySelectorAll('button,a[href],summary,input:not([type=hidden]),select,textarea,[role=button],[role=tab],[role=menuitem],[role=option],[role=treeitem],[role=switch],th[tabindex],tr[tabindex],td[tabindex],[tabindex="0"]')){
  if(!vu(n)||n.disabled||n.matches(':disabled')||n.getAttribute('aria-disabled')==='true'||n.closest('[inert]'))continue;
  const r=n.getBoundingClientRect();if(r.width<3||r.height<3)continue;
  const ancre=n.closest('[id]')?.id||'',donnees=Object.keys(n.dataset).sort().join();
  const groupe=(n.id&&!/\d/.test(n.id)?'#'+n.id:[n.tagName,n.type||'',n.className&&typeof n.className==='string'?n.className.split(/\s+/)[0]:'',donnees,ancre.replace(/\d+/g,'')].join('.'));
  if(!groupes.has(groupe))groupes.set(groupe,{rangs:[],fond:!!n.closest('main,dialog,[role=menu],#barPanel')});
  groupes.get(groupe).rangs.push(cibles.length);cibles.push(n)
 }
 const genre=n=>n.tagName==='SELECT'?'choix':n.tagName==='TEXTAREA'||n.tagName==='INPUT'&&!['checkbox','radio','button','submit','range','color','file'].includes(n.type)?n.readOnly?'clic':'texte':'clic';
 const infos=cibles.map(n=>({genre:genre(n),type:n.type||'',ligne:!!n.closest('tbody tr'),nom:n.tagName.toLowerCase()+(n.id?'#'+n.id:'')+' « '+titre(n)+' »',choix:n.tagName==='SELECT'?[...n.options].map((o,i)=>o.disabled?-1:i).filter(i=>i>=0):[]}));
 return {dessus:dessus?.id||(dessus?'sans nom':''),fenetres:ouvertes.length,ecran:typeof page==='string'?page:'',groupes:[...groupes],infos}
}

// Dans la page. Ce qui recouvre une commande visible, une fois amenée à l’écran.
function couvert(n){
 n.scrollIntoView({block:'center',inline:'center'});
 const r=n.getBoundingClientRect(),x=r.x+r.width/2,y=r.y+r.height/2;
 if(x<0||y<0||x>=innerWidth||y>=innerHeight)return null;
 const haut=document.elementFromPoint(x,y);
 if(!haut||n.contains(haut)||haut.contains(n)||n.closest('label')?.contains(haut)||[...n.labels||[]].some(l=>l.contains(haut)))return null;
 // Une liste déroulante ouverte se pose aussi par-dessus le reste.
 const volet=haut.closest('details[open]');let pose=false;
 for(let p=haut;volet&&p!==volet;p=p.parentElement)pose=pose||/absolute|fixed/.test(getComputedStyle(p).position);
 const panneau=[haut.closest('#barPanel,#wxBulle,#wxThemeMenu,[role=menu],[popover],.pr-details,.pr-work[data-panel] .pr-pane,dialog'),pose&&volet].find(p=>p&&!p.contains(n));
 const p=haut.closest('[id]');
 return {panneau:panneau?panneau.id?'#'+panneau.id:panneau.tagName.toLowerCase()+(panneau.classList[0]?'.'+panneau.classList[0]:''):'',lieu:haut.tagName.toLowerCase()+(p?' de #'+p.id:'')}
}

// Dans la page. Tout ce qui ne devrait jamais se voir, après un geste.
function regarder({internes,ferme}){
 const ecarts=[],vu=n=>n.checkVisibility({opacityProperty:true,visibilityProperty:true});
 const lieu=n=>{const p=n.closest('[id]');return n.tagName.toLowerCase()+(n.id?'#'+n.id:p?' dans #'+p.id:'')};
 const court=t=>t.replace(/\s+/g,' ').trim().slice(0,110);
 const interdit=/\bundefined\b|\bNaN\b|\bInfinity\b|\bnull\b|\[object /,cles=new Set(internes);
 const juger=(texte,n,quoi)=>{
  if(!texte)return;
  const mauvais=texte.match(interdit)||[...texte.matchAll(/[A-Za-z]+/g)].find(m=>cles.has(m[0]));
  if(mauvais)ecarts.push(['texte',quoi+' « '+mauvais[0]+' » : '+court(texte.slice(Math.max(0,mauvais.index-40)))+' ('+lieu(n)+')'])
 };
 const marche=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
 for(let t;t=marche.nextNode();){
  const n=t.parentElement;
  if(!n||!t.data.trim()||['SCRIPT','STYLE','NOSCRIPT','TEXTAREA'].includes(n.tagName)||!vu(n))continue;
  juger(t.data,n,'texte')
 }
 const L=innerWidth,H=innerHeight;
 // Ce qui reste d’un élément une fois coupé par les zones qui défilent ou masquent.
 const reste=n=>{
  let {left,right,top,bottom}=n.getBoundingClientRect();
  for(let p=n.parentElement,fixe=getComputedStyle(n).position==='fixed';p&&!fixe;p=p.parentElement){
   const s=getComputedStyle(p);
   if(s.overflowX!=='visible'||s.overflowY!=='visible'){const r=p.getBoundingClientRect();left=Math.max(left,r.left);right=Math.min(right,r.right);top=Math.max(top,r.top);bottom=Math.min(bottom,r.bottom)}
   fixe=s.position==='fixed'
  }
  return {left,right,top,bottom}
 };
 const large=document.scrollingElement;
 if(large.scrollWidth>large.clientWidth+1)ecarts.push(['cadre','la page dépasse de '+(large.scrollWidth-large.clientWidth)+' px en largeur']);
 for(const n of document.querySelectorAll('button,a[href],input:not([type=hidden]),select,textarea,summary,h1,h2,h3,h4,p,small,strong,label,td,th,[role=button],[role=tab],[role=menuitem]')){
  if(!vu(n))continue;
  const brut=n.getBoundingClientRect();if(brut.width<2||brut.height<2)continue;
  if(brut.right>L+1||brut.left<-1){
   const r=reste(n);
   if(r.right-r.left>1&&r.bottom-r.top>1&&(r.right>L+1||r.left<-1))ecarts.push(['cadre','hors de la fenêtre : '+lieu(n)+' « '+court(n.innerText||n.value||'')+' » de '+Math.round(r.left)+' à '+Math.round(r.right)+' px'])
  }
  juger(n.title,n,'bulle');juger(n.getAttribute('aria-label'),n,'nom');juger(n.placeholder,n,'exemple');
  // Le visiteur ne tape jamais ces mots. S’ils sont dans un champ, le programme les y a mis.
  if(n.matches('select'))for(const o of n.options)juger(o.label,n,'choix');
  else if(n.matches('input:not([type=checkbox],[type=radio]),textarea'))juger(n.value,n,'valeur');
  if(n.matches('button,a[href],summary,input,select,textarea,[role=button],[role=tab],[role=menuitem]')){
   const nomme=n.getAttribute('aria-label')||(n.getAttribute('aria-labelledby')||'').split(/\s+/).map(i=>document.getElementById(i)?.textContent||'').join('').trim()||n.innerText?.trim()||n.title||n.placeholder||
    n.labels?.length&&[...n.labels].map(l=>l.innerText).join('').trim()||n.querySelector('svg title,img[alt]')?.textContent;
   if(!nomme)ecarts.push(['nom','commande sans nom : '+lieu(n)+' '+court(n.outerHTML)])
  }
 }
 for(const n of document.querySelectorAll('dialog[open],[role=menu],[popover]:popover-open,#barPanel,.wx-tip,#wxBulle')){
  if(!vu(n))continue;
  const r=n.getBoundingClientRect();if(r.width<2||r.height<2)continue;
  if(r.left<-1||r.top<-1||r.right>L+1||r.bottom>H+1)ecarts.push(['cadre','fenêtre ou menu coupé : '+lieu(n)+' '+[r.left,r.top,r.right,r.bottom].map(Math.round).join(', ')+' pour '+L+' × '+H])
 }
 if(ferme){
  const a=document.activeElement;
  if(!a||a===document.body||!vu(a)||a.closest('[inert]'))ecarts.push(['curseur','après la fermeture d’une fenêtre, le curseur clavier est sur '+(a?lieu(a):'rien')+(a&&a!==document.body&&!vu(a)?' (caché)':'')])
 }
 return ecarts
}

async function visiter(o){
 const bin=programme(),html=source(),cles=internes(),de=tirage(o.graine),place=dossier();
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const gestes=[],ecarts=new Map(),consoles=[],vus=new Set(),touches=new Map();
 const s=await fenetre(browser,{bin,html,racine:'body',env:{...place.env,WX_PARC:String(o.postes),WX_PAGE:'Parc'},
  contexte:{viewport:{width:o.largeur,height:o.hauteur},colorScheme:o.theme==='sombre'?'dark':'light',reducedMotion:'reduce'}});
 const {page}=s,debut=Date.now();
 page.setDefaultTimeout(2500);
 // Les fonds de carte sont refusés par la recette. Le reste ne doit rien écrire en rouge.
 page.on('console',m=>{if(m.type()==='error'&&!/ERR_FAILED|net::/.test(m.text()))consoles.push(m.text())});
 let pas=0,accord=-9;
 const envois={wapt:0,annuaire:0};
 const recouvertes=[],tus=new Set(o.sauf.split(','));
 const dire=texte=>{gestes.push(pas+' · '+texte);if(o.journal)console.log(gestes.at(-1))};
 const wapt=(ordre,plus={})=>s.banc({op:'wapt',ordre,...plus});
 // Une question posée attend le technicien. La page a le droit de rester occupée derrière.
 const calme=()=>page.waitForFunction(()=>document.getElementById('confirmDialog').open||!wxBusy()&&![...document.querySelectorAll('[aria-busy=true]')].some(n=>n.checkVisibility()),null,{timeout:15000});
 // La page seule. Un arrêt du contrôleur se lit au prochain ordre du banc.
 const modales=()=>page.evaluate(()=>document.querySelectorAll('dialog[open]').length);
 async function connexion(compte){
  const f=page.locator('#apiDialog');
  if(!await f.isVisible())await page.locator('#apiOpen').click();
  await f.waitFor();await calme();
  if(await page.locator('#apiManual').isVisible())await page.locator('#apiManual').click();
  if(!await page.locator('#apiUser').isVisible()){dire('connexion impossible, session déjà ouverte');return page.keyboard.press('Escape')}
  await page.locator('#apiUser').fill(compte);await page.locator('#apiPass').fill('valeur-fictive');await page.locator('#apiSubmit').click();await calme()
 }
 // Approuver une demande comme le ferait son auteur : relire, recopier, confirmer.
 const ACCORDS={confirmDialog:'#approve','deploy-confirm':'#deploy-send','imaging-confirm':'#imaging-submit','perm-confirm':'#perm-apply'};
 async function approuver(id){
  const f=page.locator('#'+id),champ=f.locator('#confirmGroupInput,#deploy-number,#imaging-answer,#perm-answer');
  for(const c of await f.locator('input[type=checkbox]').all())if(await c.isVisible())await c.check();
  if(await champ.count()&&await champ.first().isVisible()){
   const attendu=await page.evaluate(id=>{
    const f=document.getElementById(id),code={confirmDialog:'#confirmGroupId','imaging-confirm':'code','perm-confirm':'.field code'}[id];
    // Un envoi demande le nombre de postes. Son résumé ne chiffre pas une cible seule.
    return code?f.querySelector(code).textContent:((f.querySelector('summary')?.textContent||'').match(/\d[\d\s]*/)||['1'])[0].replace(/\D/g,'')
   },id);
   await champ.first().fill(attendu)
  }
  accord=pas;await page.locator(ACCORDS[id]).click()
 }
 // Le menu peut être replié. Le technicien le rouvre d’abord.
 async function aller(id){
  if(!await page.locator('#nav').isVisible())await page.locator('#toggleNav').click();
  await allerA(page,id);await calme()
 }
 // Des gestes enchaînés, pour atteindre les envois et le fond de l’annuaire.
 const cliquer=async cible=>{await page.locator(cible).first().click();await calme()};
 const ELANS={
  async cocher(){
   const noms=Array.from({length:1+de.entier(4)},()=>nom(1+de.entier(o.postes)));
   dire('élan : cocher '+noms.join(', '));
   await aller('Postes');await page.locator('#machineQuery').fill(noms.join('|'));await cliquer('#machineAll')
  },
  async envoyer(){
   const op=de.parmi(['install','install','remove','auditPackage','audit','update','upgrade']),paquet=de.parmi(['demo-agenda','demo-polices','demo-bureau','demo-ancien','absent']);
   if(de.chance(.7))await ELANS.cocher();
   dire('élan : préparer '+op+' '+paquet);
   await aller('deploiement');await cliquer('#deploy-check');await cliquer('[data-deploy-op='+op+']');
   if(await page.locator('#deploy-package').isVisible())await page.locator('#deploy-package').fill(paquet);
   await cliquer('#deploy-prepare')
  },
  async fiche(){
   const cible=nom(1+de.entier(o.postes));dire('élan : ouvrir la fiche de '+cible);
   await aller('Postes');await page.locator('#machineQuery').fill(cible);
   await cliquer('#machineTable tbody tr')
  },
  // Une unité, puis un de ses objets, jusqu’à sa fiche complète.
  async annuaire(){
   const [haut,unite]=de.parmi([['Utilisateurs','Accueil'],['Utilisateurs','Accueil'],['Essais','Unité pleine'],['Groupes','Applications']]);
   dire('élan : ouvrir un objet de '+unite+' dans l’annuaire');
   await aller('Annuaire');
   if(await s.bouton('Charger les sous-unités').count())await s.clic('Charger les sous-unités');
   if(await s.bouton('Déplier '+haut).count())await s.clic('Déplier '+haut);
   await s.clic(page.locator('#Annuaire button[data-op=branch][title^="OU='+unite+',"]').last());
   await s.clic('Afficher le contenu');
   const objets=await page.locator('#Annuaire button[data-op=peek]').count();
   await s.clic(page.locator('#Annuaire button[data-op=peek]').nth(de.entier(objets)));
   if(await s.op('detail').count())await s.clic(s.op('detail'))
  },
  // Une correction de fiche, jusqu’à la question. Le geste suivant y répond.
  async corriger(){
   await ELANS.annuaire();
   const texte=de.parmi(TEXTES).slice(0,60);dire('élan : corriger la description, « '+texte+' »');
   const bouton=await s.montrer(s.op('prepareDirectoryEdit')),forme=page.locator('.ad-directoryEdit').first();
   await forme.locator('[name=field]').selectOption('description');await forme.locator('[name=value]').fill(texte);
   await s.apres(()=>bouton.click());
   if(await s.op('directoryEdit').count())await (await s.montrer(s.op('directoryEdit'))).click()
  },
  // Un droit d’un autre compte WAPT, jusqu’à la question.
  async droits(){
   dire('élan : changer un droit WAPT');
   await aller('acl');await cliquer('#perm-load');
   const comptes=page.locator('#perm-accounts button');await comptes.nth(de.entier(await comptes.count())).click();
   const choix=page.locator('#perm-detail select'),nombre=await choix.count();if(!nombre)return;
   await choix.nth(de.entier(nombre)).selectOption(de.parmi(['allow','deny']));await cliquer('#perm-preview')
  },
  // Une réinstallation WADS de la sélection, jusqu’à la question.
  async reinstaller(){
   await ELANS.cocher();dire('élan : préparer une réinstallation');
   await cliquer('#machineWads');await cliquer('#imaging-load');
   await page.locator('#imaging-config').selectOption({index:1});await cliquer(de.chance(.7)?'#imaging-schedule':'#imaging-cancel')
  },
  // La lecture seule bloque la suite. Le technicien la quitte par la même question.
  async ecrire(){
   if(!await page.evaluate(()=>wxGarde.readOnly()))return ELANS.envoyer();
   dire('élan : quitter la lecture seule');await page.locator('#wxReadOnly').click()
  }
 };
 async function geste(){
  const vue=await page.evaluate(commandes);vus.add(vue.ecran);
  const seule=vue.fenetres>0;
  // Le rideau ignore les gestes de sa première demi-seconde.
  if(vue.dessus==='wxMask')await page.waitForTimeout(600);
  if(ACCORDS[vue.dessus]&&de.chance(.5)){dire('approbation dans #'+vue.dessus);return approuver(vue.dessus)}
  if(seule&&de.chance(.12)||!seule&&de.chance(.03)){dire('Échap');return page.keyboard.press('Escape')}
  if(!seule){
   if(de.chance(.07))return ELANS[de.parmi(['cocher','envoyer','envoyer','fiche','annuaire','corriger','corriger','droits','reinstaller','ecrire'])]();
   if(de.chance(.06)){const ecran=de.pese(ECRANS,e=>vus.has(e)?1:4);dire('menu vers '+ecran);return aller(ecran)}
   if(de.chance(.03)){const panne=de.parmi(PANNES);dire('panne du serveur '+JSON.stringify(panne));return wapt('panne',panne)}
   if(de.chance(.03)){const etape=de.parmi(['demarrer','finir','finir','echouer','annuler']);dire('tâches des postes : '+etape);return wapt('taches',{etape})}
   if(de.chance(.015)){dire('un poste change sur le serveur');return wapt('modifier',{poste:'00000000-0000-4000-8000-'+String(1+de.entier(30)).padStart(12,'0'),champs:{host_status:de.parmi(['OK','ERROR','TO-UPGRADE'])}})}
   if(de.chance(.01)){const minutes=1+de.entier(6);dire(minutes+' minutes passent');return s.banc({op:'patienter',minutes})}
   if(de.chance(.02)){dire('Ctrl + K');return page.keyboard.press('Control+K')}
   if(!/WAPT connecté/.test(await page.locator('#apiOpen').textContent())&&de.chance(.3)){
    const compte=de.parmi(['pilote','pilote','pilote','lecteur','technicien','nord']);dire('connexion WAPT '+compte);return connexion(compte)
   }
  }
  if(!vue.infos.length){dire('aucune commande, Échap');return page.keyboard.press('Escape')}
  // Un groupe de commandes semblables d’abord, les moins essayées en tête.
  const [groupe,{rangs}]=de.pese(vue.groupes,([g,{fond}])=>(fond?8:1)/(1+3*(touches.get(vue.ecran+g)||0)));
  touches.set(vue.ecran+groupe,(touches.get(vue.ecran+groupe)||0)+1);
  const rang=de.parmi(rangs),cible=vue.infos[rang];
  const n=(await page.evaluateHandle(i=>window.visite[i],rang)).asElement();
  const titre=cible.nom+' · '+vue.ecran+(vue.dessus?' · #'+vue.dessus:'');
  if(cible.genre==='choix'&&cible.choix.length){
   const index=de.parmi(cible.choix);dire('choix '+index+' dans '+titre);return n.selectOption({index})
  }
  if(cible.genre==='texte'){
   const nombre=['number','date','time','range','datetime-local','month','week','color'].includes(cible.type);
   const texte=cible.type==='date'?'2026-12-31':cible.type==='time'?'08:30':nombre?String(de.parmi([0,1,5,-1,50,1000,99999])):de.parmi(TEXTES);
   const entree=de.chance(.3);dire('texte « '+texte.slice(0,40)+' » dans '+titre+(entree?' puis Entrée':''));
   await n.fill(texte);if(entree)await n.press('Enter');return
  }
  const droit=cible.ligne&&de.chance(.12),double=!droit&&cible.ligne&&de.chance(.05);
  dire((droit?'clic droit ':double?'double clic ':'clic ')+titre);
  const dessus=await n.evaluate(couvert);
  // Un panneau ouvert cache ce qu’il a dessous. Un clic à côté le referme.
  if(dessus?.panneau){gestes[gestes.length-1]+=' (sous '+dessus.panneau+', Échap)';return page.keyboard.press('Escape')}
  if(dessus)recouvertes.push(['recouvert',titre+' sous '+dessus.lieu]);
  // Une approbation cliquée au hasard compte comme celle de l’opérateur.
  if(ACCORDS[vue.dessus]&&'button'+ACCORDS[vue.dessus]===cible.nom.split(' ')[0])accord=pas;
  return double?n.dblclick():n.click(droit?{button:'right'}:{})
 }
 async function noter(liste){
  for(const [famille,texte] of liste){
   const cle=famille+' '+texte.replace(/\d+/g,'0');
   if(ecarts.has(cle)){ecarts.get(cle).fois++;continue}
   const capture=path.join(process.env.WX_SCREENS||os.tmpdir(),'visiteur-'+o.graine+'-'+o.theme+'-'+o.taille+'-'+pas+'.png');
   await page.screenshot({path:capture,timeout:5000}).catch(()=>{});
   ecarts.set(cle,{pas,famille,texte,gestes:gestes.slice(-10),capture,fois:1})
  }
 }
 let arret='';
 // Tous les écrans que la page connaît, les nouveaux compris.
 const ECRANS=await page.evaluate(()=>Object.keys(pages));
 try{
  await connexion('pilote');
  for(pas=1;pas<=o.pas;pas++){
   const avant=await modales(),liste=[];
   try{await geste()}
   catch(erreur){
    const texte=String(erreur.message);
    // Une commande peut disparaître ou se griser entre le choix et le clic.
    if(!/Timeout|not attached|detached|not visible|not enabled|not an? |outside of the viewport/.test(texte))throw erreur;
    gestes[gestes.length-1]+=' (sans effet)'
   }
   liste.push(...recouvertes.splice(0));
   await calme().catch(async()=>liste.push(['occupé','la page attend encore après quinze secondes : '+await page.evaluate(()=>[...document.querySelectorAll('[aria-busy=true]')].map(n=>n.tagName.toLowerCase()+(n.id?'#'+n.id:'')).join(', ')||'aucune zone signalée')]));
   // Une image de plus, pour les fenêtres qui rendent le curseur à la suivante.
   await page.evaluate(()=>new Promise(f=>requestAnimationFrame(()=>requestAnimationFrame(()=>setTimeout(f,20)))));
   const parc=await wapt('journal'),ad=await s.banc({op:'ecritures'}),recues=[...parc,...ad];
   envois.wapt+=parc.length;envois.annuaire+=ad.length;
   if(recues.length&&accord<pas-1)liste.push(['écriture','reçue sans confirmation : '+JSON.stringify(recues).slice(0,300)]);
   liste.push(...(await wapt('inconnues')).map(r=>['route','inconnue du banc : '+r]));
   liste.push(...s.erreurs.splice(0).map(e=>['erreur','page : '+e]),...consoles.splice(0).map(e=>['erreur','console : '+e.slice(0,200)]));
   const ferme=await modales()<avant;
   // Le curseur peut attendre la réponse du contrôleur avant de revenir.
   if(ferme)await page.waitForFunction(()=>{const a=document.activeElement;return a&&a!==document.body&&a.checkVisibility()&&!a.closest('[inert]')},null,{timeout:500}).catch(()=>{});
   liste.push(...await page.evaluate(regarder,{internes:cles,ferme}));
   const retenus=liste.filter(([f])=>!tus.has(f));
   if(!retenus.length)continue;
   await noter(retenus);
   if(!o.tout)break;
   if(liste.some(([f])=>f==='occupé')){page.setDefaultTimeout(20000);await s.ouvrir();page.setDefaultTimeout(2500);dire('page rechargée')}
  }
 }catch(erreur){
  arret=String(erreur.stack||erreur);
  await noter([['arrêt',arret.slice(0,1500)]])
 }
 // Le programme natif se ferme normalement. Une ressource oubliée ou un arrêt brutal se voit ici.
 try{await (arret?s.abandonner():s.fermer())}
 catch(erreur){await noter([['arrêt','à la fermeture : '+String(erreur.message).slice(0,1500)]]);await s.abandonner().catch(()=>{})}
 await browser.close();place.effacer();
 console.log('Graine '+o.graine+' · '+o.taille+' · '+o.theme+' · '+Math.min(pas,o.pas)+' pas sur '+o.pas+' · '+vus.size+' écrans sur '+ECRANS.length+' · '+touches.size+' commandes · écritures confirmées : '+envois.wapt+' WAPT, '+envois.annuaire+' AD · '+Math.round((Date.now()-debut)/1000)+' s');
 for(const e of ecarts.values()){
  console.log('\nÉcart au pas '+e.pas+(e.fois>1?' ('+e.fois+' fois)':'')+' · '+e.famille+' · '+e.texte+'\n  '+e.gestes.join('\n  ')+'\n  capture '+e.capture)
 }
 return ecarts.size
}
if(require.main===module){
 visiter(options(process.argv.slice(2))).then(n=>{process.exitCode=n?1:0}).catch(erreur=>{console.error(erreur);process.exit(1)})
}
module.exports={tirage,internes,commandes,couvert,regarder};
