;(()=>{
 'use strict';
 // « ? » ouvre la feuille des raccourcis de l’écran ouvert, puis des raccourcis généraux. La feuille
 // décrit des touches déjà en place, elle n’en change aucune. test-raccourcis.js rejoue chaque ligne.
 const list=[],can=key=>window.wxFeatures?.can(key)!==false;
 // views : écrans concernés, vide pour tous. place : endroit où les touches agissent.
 // rows  : [identifiant, touches, effet, fonctions nécessaires…]. Une fonction coupée retire la ligne.
 function add(views,place,rows){
  for(const [id,keys,effect,...features] of rows){
   if(list.some(r=>r.id===id))throw new Error('Raccourci en double · '+id);
   list.push(Object.freeze({id,views:[].concat(views||[]),place,keys,effect,features}))
  }
 }
 const move=['↑','↓','Début','Fin'],turn=['←','→','Début','Fin'];
 add('','Sur tous les écrans',[
  ['keys',['?'],'Ouvrir ou fermer cette feuille, hors d’un champ de saisie'],
  ['quick',['Ctrl K'],'Rechercher un poste ou un outil','quick'],
  ['console',['F12'],'Ouvrir l’écran Console, puis revenir au précédent','Console'],
  ['back',['Alt ←'],'Revenir à l’écran précédent','recent'],
  ['mask',['Ctrl Maj M'],'Masquer l’écran','mask'],
  ['escape',['Échap'],'Fermer la fenêtre ou le menu ouvert']
 ]);
 add('','Dans la recherche rapide',[
  ['quickMove',['↑','↓'],'Passer d’un résultat à l’autre','quick'],
  ['quickOpen',['Entrée'],'Ouvrir le premier résultat','quick'],
  ['quickTab',['Tab'],'Voir les gestes de ce résultat','quick','quickVerbs'],
  ['quickBack',['Échap'],'Revenir des gestes aux résultats','quick','quickVerbs']
 ]);
 add('','Dans le menu de gauche',[
  ['navMove',move,'Passer d’un écran à l’autre'],
  ['navFold',['←','→'],'Replier ou déplier un groupe']
 ]);
 add('','Sur la ligne d’un poste',[
  ['rowOpen',['Entrée'],'Ouvrir la vue du poste'],
  ['rowMenu',['Maj F10','Menu'],'Ouvrir le menu des actions','context'],
  ['menuMove',move,'Passer d’une action à l’autre','context']
 ]);
 // Un écran qui dessine ses propres onglets a sa ligne plus bas.
 add(Object.keys(pages).filter(id=>modeSet(id)&&!modeSet(id).tabs),'Dans les onglets en haut de l’écran',[['modes',turn,'Passer d’un onglet à l’autre']]);
 add(['Accueil','Inventaire'],'Dans la vue du poste',[
  ['hostWalk',['Alt ↑','Alt ↓'],'Passer au poste voisin'],
  ['hostTabs',turn,'Sur un onglet, passer d’un onglet à l’autre']
 ]);
 add('Parc','Dans le choix d’un widget',[
  ['widgetFind',['Ctrl F'],'Revenir à la recherche','widgets'],
  ['widgetMove',['↑','↓'],'Passer d’un widget à l’autre','widgets']
 ]);
 add('Supervision','Dans les tableaux',[
  ['boardOpen',['Ctrl 1','Ctrl 8'],'Ouvrir le premier tableau, jusqu’au huitième','boardKeys'],
  ['boardAlert',['Alt A'],'Aller au prochain widget en alerte','boardKeys']
 ]);
 add('Supervision','Dans la légende d’un graphique',[['legend',move,'Passer d’une valeur à l’autre']]);
 add('Supervision','En préparant une présentation',[
  ['slideSave',['Ctrl S'],'Enregistrer','slides'],
  ['slideUndo',['Ctrl Z','Ctrl Y'],'Annuler ou rétablir','slides'],
  ['slideTurn',['Page ↑','Page ↓'],'Changer de diapositive','slides']
 ]);
 add('Supervision','Sur un widget de la diapositive',[
  ['tileMove',['←','→','↑','↓'],'Le déplacer','slides'],
  ['tileSize',['Ctrl ←','Ctrl →','Ctrl ↑','Ctrl ↓'],'Le redimensionner','slides'],
  ['tileDrop',['Suppr'],'Le retirer','slides']
 ]);
 add('Supervision','Pendant la projection',[
  ['showTurn',turn,'Changer de diapositive','slides'],
  ['showQuit',['Échap'],'Arrêter la projection','slides']
 ]);
 add('Postes','Sur le titre d’une colonne',[['columnFilter',['Maj F10','Menu'],'Filtrer la colonne']]);
 add('Postes','Dans la recherche guidée ou les filtres',[['guideClose',['Échap'],'Refermer le volet']]);
 add('Terrain','Sur la carte',[
  ['mapMove',['←','→','↑','↓'],'Déplacer la carte agrandie','map'],
  ['mapPin',['←','→','↑','↓'],'Sur un repère, passer au repère voisin','map','siteTouches'],
  ['mapOpen',['Entrée'],'Ouvrir le site du repère','map'],
  ['mapZoom',['+','-'],'Agrandir ou réduire l’échelle','map'],
  ['mapWide',['Début'],'Revoir tous les sites','map'],
  ['mapClose',['Échap'],'Quitter la carte en grand','map']
 ]);
 add('deploiement','Dans la liste des paquets',[
  ['packageMove',['↑','↓'],'Passer d’un paquet à l’autre'],
  ['packagePick',['Entrée'],'Choisir le paquet']
 ]);
 add('Requetes','Dans un graphique',[['chartMove',['↑','↓'],'Passer d’une valeur à l’autre','charts']]);
 add('Console','Dans la ligne de commande',[
  ['consoleRun',['Entrée'],'Lancer la commande'],
  ['consoleTab',['Tab'],'Compléter la commande'],
  ['consolePast',['↑','↓'],'Reprendre une commande déjà lancée'],
  ['consoleClear',['Ctrl L'],'Effacer l’écran et l’historique'],
  ['consoleQuit',['Échap'],'Effacer la saisie, puis revenir à l’écran précédent']
 ]);
 add('Accueil','Dans le champ Poste cible',[['target',['Entrée'],'Vérifier le réseau de ce poste']]);
 add('Toolbox','Sur les onglets',[['tabs',turn,'Passer d’un onglet à l’autre']]);
 add('Annuaire','Dans l’arbre des unités',[
  ['treeMove',move,'Passer d’une unité à l’autre'],
  ['treeFold',['←','→'],'Replier ou déplier l’unité'],
  ['treeReload',['F5'],'Relire l’arbre']
 ]);
 add('Annuaire','Dans une requête LDAP',[['ldap',['Ctrl Entrée'],'Lancer la recherche','ldapSearch']]);

 const lines=view=>list.filter(r=>r.features.every(can)&&(view?r.views.includes(view):!r.views.length));
 // Un lecteur d’écran ne lit pas toujours une flèche ou un signe seul.
 const spoken={'←':'flèche gauche','→':'flèche droite','↑':'flèche haut','↓':'flèche bas','?':'point d’interrogation','+':'plus','-':'moins'};
 function key(name){
  const n=el('kbd');
  for(const part of name.split(' ')){
   if(n.childNodes.length)n.append(' ');
   if(!spoken[part]){n.append(part);continue}
   const sign=el('span','',part);sign.setAttribute('aria-hidden','true');n.append(sign,el('span','wx-sr',spoken[part]))
  }
  return n
 }
 function section(title,rows){
  const box=el('section'),h=el('h3','',title);
  box.append(h);
  if(!rows.length)box.append(el('p','','Pas de touche particulière sur cet écran.'));
  let place='',zone;
  for(const r of rows){
   if(r.place!==place){place=r.place;zone=el('dl');box.append(el('h4','',place),zone)}
   const row=el('div'),keys=el('dt');row.dataset.shortcut=r.id;
   keys.append(...r.keys.map(key));row.append(keys,el('dd','',r.effect));zone.append(row)
  }
  return box
 }
 const sheet=el('dialog'),content=el('div','dialog-content stack'),head=el('div','between'),title=el('h2','','Raccourcis clavier'),zones=el('div','ky-zones');
 const shut=button('Fermer','','link',()=>sheet.close());
 sheet.id='wxKeys';title.id='wxKeysTitle';shut.type='button';sheet.setAttribute('aria-labelledby',title.id);
 const guide=button('Ouvrir le guide','','outline',()=>{sheet.close();window.wxAide.open()}),ends=el('div','actions');
 ends.append(guide,shut);head.append(title,ends);content.append(head,zones);sheet.append(content);document.body.append(sheet);
 function open(){
  if(!can('keys')||document.querySelector('dialog[open]'))return;
  const modes=modeSet(page),name=modes?modes.title+' · '+modes.modes[page]:pages[page][1];
  zones.replaceChildren(section('Cet écran · '+name,lines(page)),section('Partout dans WAPTEXT',lines('')));
  guide.hidden=!window.wxAide.ready();sheet.showModal();content.scrollTop=0;shut.focus()
 }
 const typing=n=>!!n?.closest?.('input:not([type=checkbox],[type=radio],[type=range],[type=button],[type=submit]),textarea,select,[contenteditable=true]');
 document.addEventListener('keydown',e=>{
  if(e.key!=='?'||e.ctrlKey||e.altKey||e.metaKey||e.isComposing||e.repeat||e.defaultPrevented)return;
  if(sheet.open){e.preventDefault();sheet.close();return}
  if(typing(e.target)||!can('keys')||document.querySelector('dialog[open],[role=menu]:not([hidden])'))return;
  e.preventDefault();open()
 });
 // Le bouton accompagne l’aide de l’écran. Il sert quand le curseur reste dans un champ.
 icons.keys='M3 6H21V18H3ZM7 10H7.1M11 10H11.1M15 10H15.1M17 14H17.1M7 14H13';
 const opener=button('Raccourcis de cet écran','keys','link',open);
 opener.id='wxKeysOpen';opener.type='button';opener.setAttribute('aria-haspopup','dialog');opener.setAttribute('aria-keyshortcuts','?');opener.append(el('kbd','','?'));
 $('subtitle').after(opener);
 window.addEventListener('wxFeaturesChanged',()=>{if(sheet.open&&!can('keys'))sheet.close()});
 document.head.append(el('style','',`
 #wxKeys{width:min(920px,calc(100vw - 32px))}
 #wxKeys .dialog-content{max-height:92vh;overflow:auto;gap:14px;padding:20px 24px 22px}
 #wxKeys .ky-zones{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(370px,100%),1fr));gap:20px 34px;align-items:start}
 #wxKeys h3{margin:0;font-size:14px;color:var(--ink);padding-bottom:7px;border-bottom:1px solid var(--line)}
 #wxKeys h4{margin:12px 0 3px;font-size:12px;font-weight:600;color:var(--secondary)}
 #wxKeys p{margin:10px 0 0;color:var(--secondary)}
 #wxKeys dl{margin:0}
 #wxKeys dl>div{display:grid;grid-template-columns:148px minmax(0,1fr);gap:12px;align-items:baseline;padding:4px 0}
 #wxKeys dt{display:flex;flex-wrap:wrap;gap:4px;text-transform:none;letter-spacing:0}
 #wxKeys dd{margin:0;font-size:13px;color:var(--ink)}
 kbd{position:relative}
 #wxKeys kbd,#wxKeysOpen kbd{margin:0}
 #wxKeysOpen{align-self:flex-start;margin-top:4px;padding-inline:0;min-height:26px;font-size:12.5px;gap:7px}
 #subtitle[hidden]~#wxKeysOpen{display:none}
 `));
 window.wxRaccourcis=Object.freeze({add,open,list:()=>list.slice()})
})();
