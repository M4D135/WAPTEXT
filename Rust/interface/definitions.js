;(()=>{
 'use strict';
 // Ce que compte chaque chiffre du parc, ce qu’il laisse de côté et ce que dit chaque colonne de
 // Postes. Une définition fausse est pire que rien : Tests/test-definitions.js recompte chaque
 // mesure avec une règle écrite à part, et queries.rs vérifie d’où vient chaque colonne.
 const CONNEXION='Les postes dont WAPT ne renseigne pas la connexion. Ils ont leur propre nombre.';
 const REGLES={
  'conf-package':['Les postes où le paquet manque, n’a pas la version attendue ou est en erreur, d’après la dernière lecture de ce paquet.','Les postes conformes. Une lecture incomplète, un état en cours ou un UUID à vérifier donne un poste inconnu, jamais un paquet absent.'],
  'conf-errors':['Les postes dont l’agent annonce au moins un paquet en erreur. Relevé étendu.','Les postes dont l’agent n’a rien dit. Ils sont inconnus, pas sans erreur.'],
  'conf-quality':['Les fiches avec au moins un point à vérifier, comme dans Qualité du parc.','Les fiches sans contact ou sans inventaire daté : leurs dates n’ont pas pu être comparées.'],
  'conf-windows':['Les postes du dernier Bilan Windows de cette fenêtre dont l’état n’est pas OK.','Les postes non interrogés, et ceux dont le nom désigne plusieurs fiches.'],
  'conf-site':['Les postes dont le nom ne s’accorde pas avec l’unité, le site AD ou le nom DNS.','Les postes sans site reconnu : rien à comparer.'],
  'conf-inventory':['Les postes dont le dernier inventaire a plus de {jours}.','Les postes sans date d’inventaire, ou avec une date future.'],
  'conf-users':['Les postes pour lesquels WAPT donne un utilisateur connecté ou le dernier connu. Aucun nom n’est affiché.','Les postes sans utilisateur lu.'],
  total:['Toutes les fiches du dernier relevé WAPT, même sans nom.','Les postes que votre compte WAPT ne voit pas.'],
  online:['Les postes que le serveur WAPT voyait connectés au moment du relevé.',CONNEXION],
  offline:['Les postes que le serveur WAPT voyait déconnectés au moment du relevé.',CONNEXION],
  unknown:['Les postes pour lesquels WAPT n’indique ni connexion ni coupure.','Les postes joignables et les postes hors ligne.'],
  error:['Les postes dont l’état WAPT est une erreur.','Les audits en erreur. Ils ont leur ligne dans Priorités.'],
  upgrade:['Les postes dont l’état WAPT annonce une mise à jour.','Les postes en erreur. WAPT ne donne qu’un état par poste.'],
  stale:['Les postes dont le dernier contact date de plus de {jours}. Ce seuil se règle dans « Jours ».','Les postes sans date de contact, et ceux dont la date est dans le futur.'],
  undated:['Les postes sans date de contact, ou dont la date est illisible.','Les postes dont le contact est connu, même ancien.'],
  anomaly:['Les postes en erreur, à mettre à jour, sans contact depuis plus de {jours}, sans date de contact ou datés de plus d’un jour dans le futur. Chacun compte une fois.','Les audits en erreur et les postes seulement hors ligne.'],
  auditError:['Les postes dont le résultat des audits est une erreur.','L’état WAPT du poste, compté à part.'],
  unassigned:['Les postes pour lesquels aucun site métier n’a été trouvé.','Les postes dont le site est trouvé mais présente un écart.'],
  untagged:['Les postes dont la version de l’agent est absente du relevé.','Les postes dont l’agent est ancien.'],
  versions:['Les versions différentes de l’agent WAPT dans tout le parc. Au-delà de cinq lignes, les moins présentes sont réunies.','Les postes sans version. Ils gardent leur ligne, sans compter comme une version.'],
  moves:['Les postes modifiés, apparus ou sortis entre les deux derniers relevés. Neuf informations sont comparées : nom, état WAPT, agent, connexion, audit, système, site AD, unité et modèle.','Les dates de contact et d’inventaire, et les postes sans UUID sûr.'],
  history:['La mesure choisie, à chaque lecture du parc de cette session. Les 96 dernières sont gardées.','Les sessions précédentes.'],
  status:['L’état donné par WAPT à chaque poste. Un poste n’en a qu’un.','Le résultat des audits. Il a son graphique dans Personnaliser.'],
  reach:['La connexion vue par le serveur WAPT au moment du relevé.','Ce qui a changé depuis. Un poste a pu s’allumer ou s’éteindre.'],
  age:['Le temps écoulé depuis le dernier contact de l’agent avec le serveur WAPT.','Les dates absentes ou futures. Elles ont leur propre ligne.'],
  site:['Le site métier : le lieu que WAPTEXT retient pour chaque poste, selon la règle de votre profil et vos rattachements.','Le site AD brut et le code lu dans le nom. Ils peuvent désigner un autre lieu.'],
  rawSite:['Le site Active Directory donné par l’agent, sans correction.','Vos rattachements et la règle de votre profil. Ils ne changent que le site métier.'],
  siteOrigin:['Ce qui a décidé du site métier : le nom du poste, l’unité, les deux ou le site AD seul.','Le site lui-même. Il a son graphique.'],
  siteIssue:['Les désaccords entre le nom du poste, son nom DNS, son unité et son site AD.','Les écarts que vos rattachements expliquent.'],
  serviceCode:['Le second code lu dans le nom du poste. Il désigne un service, pas un lieu.','Les noms qui ne suivent pas la nomenclature. Ils sont non renseignés.'],
  agent:['La version de l’agent WAPT installée sur chaque poste.','Les postes sans version. Ils sont non renseignés.'],
  audit:['Le résultat des audits de paquets de chaque poste.','L’état WAPT. Un poste peut être OK avec un audit en erreur.'],
  os:['Le système annoncé par l’agent.'],model:['Le modèle annoncé par le matériel.'],ou:['L’unité d’organisation de l’ordinateur, donnée par l’agent.','L’annuaire. Il peut être plus récent que le relevé.']
 };
 // Trois notions proches et distinctes : le code du nom est lu, l’origine explique, le site métier décide.
 const COLONNES={
  name:'Nom de l’ordinateur donné par l’agent. À défaut, le début du nom DNS.',
  site:'Lieu retenu par WAPTEXT, selon la règle de votre profil. Un rattachement peut le remplacer.',
  status:'État donné par WAPT. Un poste n’en a qu’un à la fois.',
  version:'Version de l’agent WAPT installée sur le poste.',
  reachable:'Connexion au serveur WAPT au moment du relevé, pas à l’instant présent.',
  contact:'Dernier contact de l’agent avec le serveur WAPT.',
  user:'Comptes connectés selon l’agent. À défaut, le dernier compte connu.',
  ip:'Adresses des connexions actives. À défaut, celles de l’inventaire.',
  os:'Système annoncé par l’agent.',
  audit:'Résultat des audits de paquets, donné à part de l’état WAPT.',
  ou:'Unité d’organisation de l’ordinateur, donnée par l’agent. L’annuaire peut être plus récent.',
  model:'Modèle annoncé par le matériel.',
  inventory:'Date du dernier inventaire. Une simple mise à jour de la fiche ne la change pas.',
  fqdn:'Nom DNS complet donné par l’agent.',
  uuid:'Identifiant de la fiche dans WAPT. Deux postes ne doivent pas avoir le même.',
  adsite:'Site Active Directory donné par l’agent, sans correction.',
  siteName:'Nom du site métier dans votre table des sites.',
  siteTown:'Commune du site métier dans votre table des sites.',
  serviceCode:'Second code lu dans le nom du poste. Il désigne un service, pas un lieu.',
  ouSite:'Code ou nom de site lu dans l’unité d’organisation.',
  siteOrigin:'Ce qui a décidé du site métier : nom du poste, unité, les deux ou site AD seul. Un rattachement s’y ajoute.',
  siteIssue:'Site introuvable, nom DNS différent, ou désaccord du nom avec l’unité ou le site AD. Vide : rien à signaler.',
  nameSite:'Code de site lu dans le nom du poste. Un rattachement ne le change pas. Vide si le nom DNS diffère.',
  memory:'Mémoire installée. Relevé étendu. « – » : non lue pour ce poste, jamais « faible ».',
  disk:'Place libre sur le disque de Windows. Relevé étendu. « – » : non lue pour ce poste, jamais « plein ».',
  boot:'Dernier démarrage lu par l’agent, pas à l’instant présent. Relevé étendu.',
  pending:'Ce qui attend un redémarrage selon l’agent, dont Windows Update. Relevé étendu, avec WAPT 2.7. « – » : inconnu.',
  build:'Version complète de Windows, avec son numéro de build. Relevé étendu.',
  support:'Fin des correctifs de cette version selon la table fournie avec WAPTEXT. « Inconnu » : version absente ou hors de la table.',
  age:'Âge estimé d’après la plus ancienne des dates du BIOS et de l’installation de Windows. Un BIOS mis à jour rajeunit le poste.',
  serial:'Numéro de série annoncé par le matériel. Relevé étendu.',
  cpu:'Processeur annoncé par le matériel. Relevé étendu.'
 };
 const OUVRE='Ouvre ces postes dans Postes. Aucun n’est coché.',postes=n=>window.wxFormat.plural(n,'poste');
 const regle=id=>{const {days}=window.wxDashboard.scope();return (REGLES[id]||[]).map(t=>t.replace('{jours}',window.wxFormat.plural(days,'jour')))};
 // Sans nombre filtré, la mesure porte sur tout le parc. Un groupe coché ne réduit jamais les
 // graphiques : on peut ainsi en cocher un autre.
 function filtres(seen,only){
  const base=window.wxDashboard,s=base.scope(),total=s.snapshot?.hosts.length||0;
  if(seen===undefined)return 'Sans effet. Ce chiffre porte sur tout le parc, soit '+postes(total)+'.';
  const list=base.describe(s.criteria).map(a=>a.name+' : '+a.value).concat(only||[]);
  return (list.length?list.join(' · ')+'. '+postes(seen)+' sur '+window.wxFormat.number(total)+'.':'Aucun. '+postes(total)+'.')+(s.group?' Le groupe coché ne réduit pas les graphiques.':'')
 }
 // Bouton posé à côté d’un chiffre. entries : [[nom, clé ou règle]], relu à l’ouverture. seen : les
 // postes que les filtres de l’écran laissent à cette mesure. only : ce que sa carte retient en plus.
 // autres et source : un widget épinglé compte le résultat de sa propre requête, pas le parc.
 function ask(title,entries,{seen,only,clic=OUVRE,autres,source}={}){
  const b=button('','info','df-ask',()=>window.wxBulle.open(b,title,()=>{
   const list=entries(),dl=el('dl','bu-list'),put=(name,text)=>{if(text)dl.append(el('dt','',name),el('dd','',text))};
   for(const [name,rule] of list){
    const [compte,exclu]=typeof rule==='string'?regle(rule):rule;
    if(list.length>1)dl.append(el('dt','df-name',name));
    if(typeof rule==='string'&&!window.wxDashboard.known(rule))put('Valeur',window.wxDashboard.absent);
    put('Compté',compte);put('Exclu',exclu)
   }
   if(list.length>1)dl.append(el('dt','df-name','Pour tous'));
   put('Filtres',autres||filtres(seen,only));put('Clic',clic);
   put('Source',source||'Relevé WAPT, '+window.wxFraicheur.last()+'.');return [dl]
  }));
  b.type='button';b.lastElementChild.remove();b.title='D’où vient ce chiffre ?';b.setAttribute('aria-label',b.title+' '+title);b.setAttribute('aria-haspopup','dialog');b.setAttribute('aria-expanded','false');return b
 }
 document.head.append(el('style','',`
 button.df-ask{flex:none;width:24px;min-width:24px;min-height:24px;height:24px;padding:4px;border:0;border-radius:50%;box-shadow:none;background:none;color:var(--secondary)}
 button.df-ask svg{width:15px;height:15px}button.df-ask:is(:hover,[aria-expanded=true]){color:var(--wx-accent);background:var(--wx-hover)}button.df-ask:focus-visible{outline:2px solid var(--wx-accent);outline-offset:1px}
 .bu-list .df-name{grid-column:1/-1;margin-top:7px;color:var(--ink);font-size:12.5px;font-weight:650}.bu-list .df-name:first-child{margin-top:0}
 @media print{.df-ask{display:none!important}}
 `));
 window.wxDefinitions={ask,colonne:key=>COLONNES[key]||'',compte:id=>REGLES[id]?regle(id)[0]:''}
})();
