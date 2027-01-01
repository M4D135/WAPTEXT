;(()=>{
 'use strict';
 // L’annuaire en trois volets : l’arbre, la liste, la fiche. Rust écrit la fiche en sections nommées,
 // `ad-pane-…`. Ce module les présente en onglets, garde la place du technicien et passe d’un volet
 // à l’autre au clavier. Il ne lit rien et ne prépare rien.
 const can=key=>window.wxFeatures?.can(key)!==false,root=()=>$('Annuaire');
 const wide=matchMedia('(min-width:1200px)');
 // Une lecture écrit son résultat dans un volet précis, même si son bouton existe ailleurs.
 const homes={adTeam:'details',adChanges:'details',adGroupUse:'liens',nestedGroups:'liens',groups:'liens',cancelGroup:'liens',groupLookup:'liens',manageRelation:'liens'};
 let tab={card:'',name:'etat'},line=null,again='',inside=false;
 // Une source lue depuis la synthèse d’incident laisse la fiche sur le même onglet et le clavier sur son bouton.
 document.addEventListener('click',e=>{inside=!!e.target.closest?.('#Annuaire .ad-incident [data-op]')},true);
 const same=pane=>pane?.className.match(/ad-pane-(\w+)/)?.[1]||'';
 const cardOf=view=>{const head=view.querySelector('.ad-card>.between');return head&&view.querySelector('.ad-card>.ad-dn code')?.textContent||''};

 function select(card,name,focus=false){
  for(const b of card.querySelectorAll('.ad-tabs>button')){
   const on=b.dataset.pane===name;
   b.setAttribute('aria-selected',String(on));b.tabIndex=on?0:-1;
   if(on&&focus)b.focus({preventScroll:true})
  }
  for(const pane of card.querySelectorAll('.ad-pane'))pane.hidden=same(pane)!==name;
  tab={card:cardOf(root()),name}
 }
 // Un geste ou une recherche vise une ligne rangée dans un onglet fermé.
 function reveal(node){
  const pane=node?.closest?.('.ad-pane');
  if(pane?.hidden)select(pane.closest('.ad-card'),same(pane))
 }
 function tabs(card,op){
  const panes=[...card.querySelectorAll(':scope>.ad-pane')];
  // Un aperçu n’a qu’un volet : pas d’onglet à choisir.
  if(panes.length<2)return;
  const bar=el('div','ad-tabs');bar.setAttribute('role','tablist');bar.setAttribute('aria-label','Parties de la fiche');
  for(const pane of panes){
   const name=same(pane),b=el('button','',pane.getAttribute('aria-label'));
   b.type='button';b.id='adTab-'+name;b.dataset.pane=name;b.setAttribute('role','tab');
   pane.id='adPane-'+name;pane.setAttribute('role','tabpanel');pane.setAttribute('aria-labelledby',b.id);pane.removeAttribute('aria-label');
   b.setAttribute('aria-controls',pane.id);b.onclick=()=>select(card,name);bar.append(b)
  }
  bar.addEventListener('keydown',e=>{
   const all=[...bar.children],at=all.indexOf(e.target);
   const to={ArrowRight:(at+1)%all.length,ArrowLeft:(at+all.length-1)%all.length,Home:0,End:all.length-1}[e.key];
   if(at<0||to===undefined||e.altKey||e.ctrlKey||e.metaKey)return;
   e.preventDefault();select(card,all[to].dataset.pane,true)
  });
  panes[0].before(bar);
  const known=tab.card===cardOf(root());
  let name=known?tab.name:'etat';
  if(op&&!inside){
   // La synthèse reprend des boutons rangés dans d’autres volets : elle ne compte pas.
   const home=homes[op],hold=panes.filter(p=>p.querySelector('[data-op="'+CSS.escape(op)+'"]:not(.ad-incident *)'));
   if(home&&panes.some(p=>same(p)===home))name=home;
   else if(known&&hold.length&&!hold.some(p=>same(p)===name))name=same(hold[0])
  }
  select(card,name)
 }

 // Repère en haut de l’écran : ce que cette console peut faire dans l’annuaire. Il ne dit rien des droits
 // du compte, que seule la délégation d’une fiche relue indique.
 const writes=['directoryEdit','groupAdd','groupRemove','passwordChange','passwordReset','enableAccount','unlockAccount','accountDisable','accountExpiry','accountForceChange','accountHarden','accountEnforceExpiry','userMove','groupMove','groupCreate','groupDelete','accountCreate','ouCreate','ouDelete','leafDelete','recycleRestore'];
 function banner(){
  const tag=root()?.querySelector('.ad-banner'),mode=tag?.querySelector('.ad-mode');
  if(!mode)return;
  const only=!!window.wxGarde?.readOnly(),open=!only&&writes.some(can);
  mode.textContent=open?'Lecture et modification':'Lecture seule';
  tag.classList.toggle('ad-writes',open);
  tag.title=only?'Lecture seule activée en haut de l’écran.':open?'Fonctions de modification actives dans la configuration. Les droits du compte se vérifient sur chaque fiche.':'Aucune fonction de modification active dans la configuration.'
 }
 const EXTENT={user:'utilisateurs',computer:'postes',group:'groupes',all:'tous les objets'};
 function scope(form){
  const line=form?.querySelector('.ad-scope');
  if(!line)return;
  const show=()=>{
   const f=form.elements,ldap=clean(f.namedItem('ldap')?.value);
   line.textContent='Portée · '+(EXTENT[f.namedItem('kind').value]||EXTENT.all)+' · '+(f.namedItem('recursive').checked?'unité et sous-unités':'unité seule')+' · '+
    (f.namedItem('match').value==='prefix'?'commence par':'correspondance exacte')+(ldap?' · filtre LDAP prêt':'')
  };
  form.addEventListener('input',show);form.addEventListener('change',show);show()
 }
 const clean=v=>String(v??'').trim();

 // Compteur sous une saisie bornée. Au-delà de la limite, la vérification attend une valeur plus courte.
 // La limite d’un champ peut baisser après la saisie, quand un autre champ est choisi.
 function counter(input,button,{max=()=>input.maxLength,size=v=>v.length,unit='caractères',also=null}={}){
  if(!input||!button||input.dataset.counted)return;
  input.dataset.counted='1';
  const count=el('small','ad-count');count.setAttribute('role','status');input.after(count);
  const closed=button.disabled;
  const show=()=>{
   const n=size(input.value),limit=max(),over=limit>0&&n>limit;
   count.textContent=!n||limit<1?'':over?n+' '+unit+' pour '+limit+' au maximum. Raccourcissez la valeur.':n+' / '+limit+' '+unit+(n===limit?' · limite atteinte':'');
   count.classList.toggle('ad-over',over);
   if(closed)return;
   // Un même bouton peut attendre plusieurs saisies : une seule trop longue suffit à le fermer.
   const long=over||!!input.form.querySelector('.ad-count.ad-over');
   for(const b of [button,also].filter(Boolean)){
    b.disabled=long;
    if(long)b.dataset.why='Une valeur dépasse sa limite. Raccourcissez-la.';else delete b.dataset.why
   }
  };
  input.addEventListener('input',show);
  // `ad-desk.js` change la limite après le choix du champ.
  input.form.addEventListener('change',()=>queueMicrotask(show));
  show()
 }
 function counters(view){
  for(const [form,op,names] of [['.ad-directoryEdit form','prepareDirectoryEdit',['value']],['.ad-ouCreate form','prepareOuCreate',['name','description']],['.ad-group-create form','prepareGroupCreate',['name','account','description']],['.ad-account-create form','prepareAccountCreate',['given','surname','name','account']]]){
   const f=view.querySelector(form);
   if(f)for(const name of names)counter(f.elements.namedItem(name),f.querySelector('[data-op='+op+']'))
  }
  const ldap=view.querySelector('.ad-ldap textarea[name=ldap]'),bytes=new TextEncoder();
  // Le serveur compte des octets : une lettre accentuée en prend deux.
  if(ldap)counter(ldap,view.querySelector('.ad-ldap [data-op=ldapSearch]'),{max:()=>1024,size:v=>bytes.encode(v).length,unit:'octets',also:view.querySelector('.ad-ldap [data-op=ldapPreview]')})
 }

 function paths(view){
  for(const box of view.querySelectorAll('details.ad-dn')){
   const code=box.querySelector('code');
   if(!code||box.querySelector('.ad-copy-dn'))continue;
   const b=el('button','link ad-copy-dn','Copier le chemin');b.type='button';
   b.onclick=()=>send('Copy',{text:code.textContent});code.after(b)
  }
 }
 // Autre compte Windows, puis la même fiche. Une fenêtre refermée sans connexion ne relit rien.
 function blind(view){
  const box=view.querySelector('.ad-blind'),key=box?.querySelector('[data-op=openObject]')?.dataset.key;
  if(!key)return;
  const b=el('button','soft','Relire avec un autre compte');b.type='button';
  b.onclick=()=>{
   const login=$('accessLogin');
   if(!login||login.disabled||locked()){notice('Une opération est en cours. Réessayez ensuite.','warn');return}
   again=key;login.click();
   const dialog=document.querySelector('dialog[open]');
   if(dialog)dialog.addEventListener('close',()=>setTimeout(()=>{again=''},400),{once:true});else again=''
  };
  box.querySelector('[data-op=openObject]').replaceWith(b)
 }
 window.addEventListener('wxCredentialsChanged',()=>{
  const key=again;again='';line=null;
  if(!key)return;
  const wait=()=>{
   if(page!=='Annuaire')return;
   if(locked()||window.wxReads?.busy('annuaire')){setTimeout(wait,50);return}
   show('Annuaire',{op:'openObject',key})
  };
  setTimeout(wait,0)
 });

 // --- Place du technicien. Le tableau commun garde les filtres, la hauteur et le repère de la liste. Il reste ici la ligne
 // dont la fiche s’est ouverte, et la hauteur de la page à ce moment-là.
 const leaves=new Set(['find','list','ldapSearch','filter','refresh','historyItem','archiveRow','branch','prefillUser','prefillComputer','clear','adHygieneUnit']);
 const toRow=()=>!!line&&wxTableau.toRow('ad-resultats',line.key);
 function settle(view,op){
  const list=view.querySelector('.ad-results'),current=list?.querySelector('[aria-current=true]')?.closest('tr');
  // La fiche ouverte resserre la liste : la ligne ouverte reste en vue.
  if(current){
   const holder=current.closest('.tw-holder'),box=holder.getBoundingClientRect(),at=current.getBoundingClientRect(),head=holder.querySelector('thead').offsetHeight;
   if(at.top<box.top+head)holder.scrollTop-=box.top+head-at.top;else if(at.bottom>box.bottom)holder.scrollTop+=at.bottom-box.bottom+4
  }
  // Une recherche qui rend des lignes les montre. Le formulaire reste en place quand rien ne sort.
  if(['find','list','ldapSearch'].includes(op)&&list){
   const first=list.querySelector('tbody tr')?.getBoundingClientRect(),main=$('main').getBoundingClientRect();
   if(first&&first.bottom>main.bottom)list.closest('.card').scrollIntoView({block:'start'})
  }
  // Une série, un aperçu ou une action inverse à confirmer a déjà sa propre place de lecture.
  if(inside||view.querySelector('.ad-edit-plan,.ad-group-plan,.ad-arrival-plan,.ad-queue,.ad-undo')||!focusFree(root()))return;
  if(op==='adHygieneUnit'){
   // Une unité ouverte depuis une liste se montre dans l’arbre.
   const unit=view.querySelector('.ad-unit[aria-selected=true]');
   unit?.focus({preventScroll:true});unit?.scrollIntoView({block:'center'});return
  }
  const card=view.querySelector('.ad-card'),head=card?.querySelector('h2');
  if(!card){
   if(!['close','adCardList'].includes(op)||!line)return;
   $('main').scrollTop=line.main;toRow();return
  }
  const panel={departureRead:'.ad-departure',alignOpen:'.ad-align',alignPair:'.ad-align',alignRead:'.ad-align'}[op];
  if(panel&&view.querySelector(panel)){
   const title=view.querySelector(panel+' h2');
   title.focus({preventScroll:true});title.closest('.card').scrollIntoView({block:'start'});return
  }
  if(op==='peek'&&wide.matches&&toRow())return;
  if(['peek','openObject','findGroup','findMember','findManager','adCardBack','noteOpen'].includes(op)||['adTeam','nestedGroups','adGroupUse'].includes(op)&&!card.querySelector('.ad-pane:not([hidden]) [data-op='+op+'][data-key$=lose]')){
   if(!head)return;
   head.tabIndex=-1;head.focus({preventScroll:true});card.scrollIntoView({block:'nearest'});
   // Ouverte depuis le bas d’une longue liste, la fiche se montre par son début.
   const main=$('main').getBoundingClientRect(),at=head.getBoundingClientRect();
   if(at.top<main.top||at.bottom>main.bottom)card.scrollIntoView({block:'start'})
  }else if(op==='detail')card.querySelector('.ad-tabs>[aria-selected=true]')?.focus({preventScroll:true});
  else if(['adTeam','adGroupUse'].includes(op))card.querySelector('.ad-pane:not([hidden]) [data-op='+op+'][data-key=close]')?.focus()
 }

 // --- F6 : du menu des unités à la liste, puis à la fiche
 const zones=()=>[...root().querySelectorAll('.ad-zone')].filter(n=>n.getClientRects().length);
 document.addEventListener('keydown',e=>{
  if(e.key!=='F6'||e.altKey||e.ctrlKey||e.metaKey||page!=='Annuaire'||document.querySelector('dialog[open]'))return;
  const all=zones();
  if(!all.length)return;
  e.preventDefault();
  const at=all.findIndex(z=>z.contains(document.activeElement)),n=all.length;
  const zone=all[at<0?(e.shiftKey?n-1:0):(at+(e.shiftKey?n-1:1))%n];
  zone.focus({preventScroll:true});zone.scrollIntoView({block:'nearest'})
 });
 window.wxRaccourcis?.add('Annuaire','Entre l’arbre, la liste et la fiche',[
  ['adZones',['F6','Maj F6'],'Passer au volet suivant ou précédent']]);

 // height : hauteur de la page avant ce rendu.
 function render(view,op='',height=$('main').scrollTop){
  banner();scope(view.querySelector('.ad-query'));counters(view);paths(view);blind(view);
  const open=op==='peek'&&view.querySelector('.ad-results [aria-current=true]');
  if(open)line={key:open.dataset.key,main:height};else if(leaves.has(op))line=null;
  const card=view.querySelector('.ad-card');
  if(card)tabs(card,op);else tab={card:'',name:'etat'};
  queueMicrotask(()=>{if(view.isConnected&&page==='Annuaire'&&!locked())settle(view,op)})
 }
 for(const event of ['wxFeaturesChanged','wxReadOnly','wxPage'])window.addEventListener(event,banner);
 document.head.append(el('style','',`
 #Annuaire .ad-explorer{display:grid;gap:14px;align-items:start;grid-template-columns:minmax(0,1fr)}
 #Annuaire .ad-zone{display:grid;gap:12px;min-width:0;align-content:start;grid-template-columns:minmax(0,1fr);border-radius:12px}
 #Annuaire .ad-zone>*{min-width:0}
 #Annuaire .ad-zone:focus{outline:none}
 #Annuaire .ad-departure-lists{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,270px),1fr));gap:4px 20px;align-items:start}
 #Annuaire .ad-departure-lists>*{margin:0;min-width:0;overflow-wrap:anywhere}
 #Annuaire .ad-departure-lists ul{margin:4px 0;max-height:190px;overflow:auto}
 #Annuaire .ad-departure-lists>p{padding:9px 0}
 #Annuaire .ad-departure form{margin-top:6px;align-items:center}
 #Annuaire .ad-departure-gaps ul{margin:4px 0 0}
 #Annuaire .ad-align-choice{align-items:flex-end;flex-wrap:wrap;gap:12px 28px}
 #Annuaire .ad-align-choice form{align-items:flex-end;margin:0}
 #Annuaire .ad-align-model p{margin:0 0 6px}
 #Annuaire .ad-align-lists{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,300px),1fr));gap:12px 20px;align-items:start;margin:12px 0}
 #Annuaire .ad-align-lists>div{margin:0;min-width:0;border:1px solid var(--line);border-radius:10px;padding:8px 12px}
 #Annuaire .ad-align-lists h4{margin:0 0 4px}
 #Annuaire .ad-align-lists ul{list-style:none;margin:0;padding:0;max-height:300px;overflow:auto}
 #Annuaire .ad-align-lists li{padding:6px 2px;overflow-wrap:anywhere}
 #Annuaire .ad-align-lists label{display:flex;align-items:flex-start;gap:8px;cursor:pointer}
 #Annuaire .ad-align-lists input{width:auto;min-height:0;margin:3px 0 0}
 #Annuaire .ad-align-lists small{display:block}
 #Annuaire .ad-align-closed{padding-left:24px!important}
 #Annuaire .ad-paste,#Annuaire .ad-listed{margin:10px 0}
 #Annuaire .ad-paste>summary,#Annuaire .ad-listed>summary{cursor:pointer;font-weight:600}
 #Annuaire .ad-listed .actions{margin-top:10px}
 #Annuaire .ad-paste-form,#Annuaire .ad-paste-book{margin-top:10px}
 #Annuaire .ad-paste-form .actions,#Annuaire .ad-paste-save{align-items:flex-end;flex-wrap:wrap}
 #Annuaire .ad-paste-book ul{list-style:none;margin:0;padding:0}
 #Annuaire .ad-paste-book li{display:flex;flex-wrap:wrap;align-items:center;gap:8px;padding:6px 0}
 #Annuaire .ad-paste-book li>span{flex:1 1 200px;min-width:0;overflow-wrap:anywhere}
 #Annuaire .ad-paste-book li small{display:block}
 #Annuaire .ad-zone:focus-visible{outline:2px solid var(--wx-accent);outline-offset:3px}
 @media(min-width:1200px){
  #Annuaire .ad-explorer{grid-template-columns:minmax(250px,300px) minmax(0,1fr)}
  #Annuaire .ad-explorer.ad-has-card{grid-template-columns:minmax(220px,250px) minmax(0,1fr) minmax(0,1.15fr)}
  #Annuaire .ad-zone:is(.ad-zone-tree,.ad-zone-card){position:sticky;top:8px;max-height:calc(100vh - 150px);overflow:auto;overscroll-behavior:contain;scrollbar-width:thin}
 }
 @media(max-width:1199.98px){
  #Annuaire .ad-has-card>:is(.ad-zone-tree,.ad-zone-list){display:none}
 }
 #Annuaire .ad-zone-card .ws-grid{grid-template-columns:repeat(auto-fit,minmax(min(150px,100%),1fr))}
 #Annuaire .ad-has-card .ad-zone-list form.stack>.actions{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(140px,100%),1fr));align-items:end}
 #Annuaire .ad-has-card .ad-zone-list form.stack>.actions>*{min-width:0;margin:0}
 #Annuaire .ad-unit-tools{display:grid;gap:10px;align-items:start;grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr))}
 #Annuaire .ad-unit-tools>:is(h2,details[open],form,p){grid-column:1/-1}
 #Annuaire .ad-unit-tools>*{margin:0;min-width:0}
 #Annuaire .ad-list-tools{display:flex;flex-wrap:wrap;gap:8px;align-items:start}
 #Annuaire .ad-list-tools>details{flex:1 1 auto;margin:0;min-width:0}
 #Annuaire .ad-list-tools>:is(details[open],.ad-summary){flex-basis:100%}
 #Annuaire .ad-list-tools>details>summary{font-size:13px;font-weight:600}
 #Annuaire .ad-place{margin:2px 0 0;color:var(--secondary)}
 #Annuaire .ad-fresh{margin:0;color:var(--secondary);font-size:12.5px}
 #Annuaire .ad-dn>summary{cursor:pointer;overflow-wrap:anywhere}
 #Annuaire .ad-dn .ad-path{margin-top:6px}
 #Annuaire .ad-dn>summary>small{color:var(--secondary);font-weight:400}
 #Annuaire .ad-zone-card .ad-pane-liens>.ws-grid{grid-template-columns:repeat(auto-fit,minmax(min(340px,100%),1fr))}
 #Annuaire .ad-pane-liens td:not(.tw-sheet td){vertical-align:top;overflow-wrap:break-word}
 #Annuaire .ad-pane-liens td .ad-dn{border:0;padding:0;margin:0;background:none;min-width:110px}
 #Annuaire .ad-pane-liens td .ad-dn>summary{padding:0;overflow-wrap:break-word}
 #Annuaire .ad-pane-liens td .ad-dn>summary>small{display:block}
 #Annuaire .ad-pane-liens td:not(.tw-sheet td) button.link{overflow-wrap:normal;text-align:start;justify-content:flex-start;padding:0}
 #Annuaire .ad-primary{display:grid;gap:4px;margin:8px 0}
 #Annuaire .ad-copy-dn{margin-top:4px}
 #Annuaire .ad-card>.between{align-items:flex-start;flex-wrap:wrap}
 #Annuaire .ad-tabs{display:flex;flex-wrap:wrap;gap:4px;border-bottom:1px solid var(--line);position:sticky;top:0;z-index:3;background:var(--surface);padding-top:4px}
 #Annuaire .ad-tabs>button{background:none;border:0;border-bottom:3px solid transparent;border-radius:8px 8px 0 0;padding:7px 11px;color:var(--secondary);font-weight:600;box-shadow:none}
 #Annuaire .ad-tabs>button:hover{background:var(--wx-hover)}
 #Annuaire .ad-tabs>[aria-selected=true]{color:var(--wx-accent);border-bottom-color:var(--wx-accent)}
 #Annuaire .ad-pane{display:grid;gap:12px;min-width:0;grid-template-columns:minmax(0,1fr)}
 #Annuaire .ad-pane>*{min-width:0}
 #Annuaire .ad-blind{display:grid;gap:8px;justify-items:start}
 #Annuaire .ad-cover{font-size:11.5px;justify-self:start;width:fit-content}
 #Annuaire .ad-cover:is(.ad-cover-masked,.ad-cover-partial,.ad-cover-unproven){color:var(--wx-warn);border:1px solid currentColor}
 #Annuaire .ad-scope{margin:0;font-weight:600;font-size:13px}
 #Annuaire .ad-count{display:block;min-height:1.2em}
 #Annuaire :is(.ad-count.ad-over,.ad-limit){color:var(--danger);font-weight:600}
 #Annuaire .ad-parent{display:grid;gap:4px;margin:8px 0}
 #Annuaire .ad-zone-list .ad-selection.actions{position:sticky;top:0;z-index:2;background:var(--surface);padding-block:6px}
 /* La liste passe sous la barre de sélection, en-tête compris. */
 #Annuaire .ad-results{isolation:isolate}
 #Annuaire .ad-results .tw-holder{scroll-margin-top:44px}
 #Annuaire .ad-results tr:has([aria-current=true]) td{background:var(--wx-soft);box-shadow:inset 0 1px var(--wx-accent),inset 0 -1px var(--wx-accent)}
 #Annuaire :is(.ad-team,.ad-group-use){min-width:0;border-block-start:1px solid var(--line);padding-block-start:10px}
 #Annuaire .ad-unseen{color:var(--secondary)}
 `));
 window.wxVolets=Object.freeze({render,reveal,banner})
})();
