;(()=>{
 'use strict';
 // Barre de recherche de Postes. Le texte saisi dit tout : menus, filtres de colonne, exemples et vues
 // enregistrées y écrivent, les pastilles le relisent. Aucun autre filtre ne peut agir sans se voir.
 const node=(type,cls='',text='')=>{const n=document.createElement(type);n.className=cls;n.textContent=text;return n};
 const box=(cls,...nodes)=>{const n=node('div',cls);n.append(...nodes);return n};
 const identified=(n,key,label)=>{
  if(key)n.id='machine'+key;
  if(label){n.title=label;n.setAttribute('aria-label',label)}
  return n
 };
 function action(key,caption,symbol,cls,run){
  const n=identified(node('button',cls),key);n.type='button';
  if(symbol)n.append(window.icon(symbol));
  n.append(node('span','',caption));
  n.onclick=()=>{if(!locked())run()};
  return n
 }
 function input(key,type,title){
  const n=identified(node('input'),key,title);n.type=type;n.autocomplete='off';return n
 }
 // Une icône de la console, redessinée : même trait, même taille.
 const symbol=(name,path)=>{const i=window.icon(name);i.firstElementChild.setAttribute('d',path);return i};
 const funnel=()=>symbol('settings','M3 4H21L14 12V19L10 21V12L3 4Z');
 const {fold}=window.wxRecherche,clean=v=>String(v??'').trim(),num=new Intl.NumberFormat('fr-FR').format;
 const compare=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}).compare;
 const hosts=n=>num(n)+(n>1?' postes':' poste');
 const ABSENT='—',OTHER='…';
 document.head.append(node('style','',[
  '#machines .pc-search{min-width:0;gap:8px;container:pcsearch/inline-size}@container pcsearch (max-width:850px){#machineBack span,#machineReset span{display:none}}#machines .pc-find{position:relative;flex:1 1 235px;min-width:min(210px,100%)}#machines .pc-find svg{position:absolute;left:11px;top:10px;color:var(--secondary);width:16px;height:16px}',
  '#machineQuery{padding:8px 12px 8px 35px;font-size:13px;min-height:36px}#machineQuery[aria-invalid=true]{border-color:var(--wx-warn,#90530c)}',
  '#machines .pc-site{display:flex;align-items:center;gap:7px;min-width:0;font-size:12px;font-weight:600;color:var(--secondary)}#machines #machineSite{width:clamp(112px,12vw,185px);min-height:36px;font-weight:600}',
  '#machines .pc-filters{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:9px;padding:9px;background:var(--wx-soft,#f1f7ff);border-radius:8px}',
  '#machines #machineFilters:is([aria-expanded=true],[data-active=true]),#machines .pc-search select[data-active=true]{border-color:var(--blue);color:var(--blue);background:var(--wx-hover,#eff6ff)}',
  '#machineFilters svg{width:15px;height:15px}#machineBack svg{width:15px;height:15px}#machines .pc-commands{gap:6px}',
  '#machineGuide{padding:11px 12px;border-radius:10px;background:var(--wx-soft,#eff6ff);border:1px solid var(--line);gap:9px;color:var(--ink)}#machineGuide small{color:var(--secondary);line-height:1.55;overflow-wrap:anywhere}',
  '#machineGuide .field{min-width:min(100%,112px);flex:1}#machineGuide .field.pc-value{flex:2}#machines #machineGuide :is(input,select,.pc-bar button){font-size:13px;min-height:36px}#machineGuide input{padding:7px 10px}',
  '#machines #machineGuide .pc-bar{align-items:flex-end}#machineCriteria[aria-expanded=true]{background:var(--wx-hover,#e5f0ff);color:var(--blue);border-color:var(--blue)}',
  '#machineExamples{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(232px,100%),1fr));gap:6px}#machines #machineExamples button{justify-content:flex-start;text-align:left;gap:8px;padding:6px 9px;background:var(--surface);border:1px solid var(--line);color:var(--ink);font-weight:500;min-height:40px}',
  '#machineExamples button>span{flex:1;min-width:0;display:grid;gap:1px;line-height:1.3}#machineExamples code{font:11px Consolas,monospace;color:var(--secondary);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}#machineExamples strong{color:var(--blue);font-variant-numeric:tabular-nums}#machineExamples button:hover:enabled{border-color:var(--blue)}',
  '#machineColumnTags{display:flex;flex-wrap:wrap;gap:6px;min-width:0}#machineColumnTags>div{display:flex;align-items:center;min-width:0;max-width:100%;border-radius:8px;background:var(--wx-hover,#eaf2ff)}',
  '#machineColumnTags button.link{max-width:100%;min-height:29px;padding:3px 7px;min-width:0;color:var(--blue);gap:6px}#machineColumnTags button:first-child span{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}#machineColumnTags button:last-child{flex:none;padding:3px 6px}',
  '#machineColumnTags small{font-size:11.5px;font-weight:700;padding:1px 6px;border-radius:9px;background:var(--surface);color:var(--ink);font-variant-numeric:tabular-nums}#machineColumnTags [data-exclude=true] button:first-child span{text-decoration:underline dotted}',
  '#machines .pc-heading-tools{flex:none}#machines th button.pc-funnel{width:24px;min-height:24px;flex:none;border-radius:6px;padding:3px;color:var(--secondary);background:transparent;border:0;box-shadow:none}',
  '#machines .pc-funnel svg{width:15px;height:15px}#machines button.pc-funnel:hover,#machines button.pc-funnel[aria-expanded=true]{background:var(--wx-hover,#dbeaff);color:var(--blue)}#machines button.pc-funnel:focus-visible{outline-offset:0}',
  '#machines button.pc-funnel[aria-pressed=true]{background:var(--blue,#145ad4);color:var(--surface,#fff)}#machines th.pc-filtered{box-shadow:inset 0 -3px var(--blue)}',
  '#machineColumnDialog{position:fixed;inset:auto;margin:0;width:min(430px,calc(100vw - 20px));max-width:calc(100vw - 20px);max-height:calc(100vh - 20px);overflow:auto;background:var(--surface);border:1px solid var(--line);border-radius:15px;box-shadow:0 12px 45px #16365c40;color:var(--ink)}',
  '#machineColumnDialog::backdrop{background:#122c5017;backdrop-filter:none}#machineColumnDialog .dialog-content{gap:13px;padding:17px}',
  '#machineColumnDialog h2{font-size:17px;color:var(--ink)}#machineColumnDialog .icon-box{width:36px;height:36px}#machineColumnDialog .caps{color:var(--blue);font-size:10px;letter-spacing:1px;margin-bottom:3px}',
  '#machineColumnDialog button,#machineColumnDialog input,#machineColumnDialog select{font-size:13px;padding:7px 9px;min-height:33px}#machineColumnDialog input[type=checkbox]{min-height:0;padding:0}',
  '#machineColumnDialog .pc-rule{display:grid;grid-template-columns:minmax(0,51fr) minmax(0,49fr);gap:9px}#machineColumnDialog .pc-rule-part{display:grid;gap:5px;font-weight:600;min-width:0;font-size:12px}',
  '#machineColumnDialog .pc-rule-part :is(input,select){font-weight:400}#machineColumnDialog .pc-join{display:flex;gap:12px;align-items:center}#machineColumnDialog .pc-join:after{content:"";height:1px;background:var(--line);flex:1}',
  '#machineColumnDialog .segment{display:flex;width:100%}#machineColumnDialog .segment button{flex:1}#machineColumnDialog .pc-join .segment{width:120px}#machineColumnDialog .pc-join button{min-height:25px;padding:3px 11px;font-size:12px}',
  '#machineColumnDialog .stack{gap:11px}#machineColumnDialog button.link{padding-inline:6px}#machineColumnDialog .pc-column-actions{display:flex;flex-wrap:wrap;align-items:center;gap:6px;border-top:1px solid var(--line);padding-top:12px}',
  '#machineColumnDialog .pc-preview{margin-right:auto;font-weight:600;color:var(--teal);font-size:13px}#machineColumnDialog .pc-preview.bad{color:var(--secondary);font-weight:400;font-size:12px}',
  '#machineColumnDialog .pc-options{display:grid;grid-template-columns:minmax(0,55fr) minmax(0,45fr);border-top:1px solid var(--line);padding-top:7px;gap:2px 6px}',
  '#machineColumnDialog .pc-options button{justify-content:flex-start;min-width:0;font-size:12px;padding:4px 5px;line-height:1.2;min-height:25px;text-align:left}#machineColumnDialog .pc-options button svg{width:14px;height:14px}',
  '#machineColumnDialog #machineColumnRules{flex:2}#machineColumnDialog .pc-values{max-height:min(28vh,215px);overflow:auto;border:1px solid var(--line);border-radius:9px;padding:3px;scrollbar-width:thin}#machineColumnDialog .pc-values label{padding:5px 8px;display:flex;align-items:center;gap:9px;cursor:pointer;font-size:13px;border-radius:6px}',
  '#machineColumnDialog .pc-values label:hover{background:var(--wx-hover,#eaf2ff)}#machineColumnDialog .pc-values label span{flex:1;min-width:0;overflow-wrap:anywhere}#machineColumnDialog .pc-values small{padding:3px;color:var(--secondary)}',
  '@media(max-width:415px){#machineColumnDialog .dialog-content{padding:12px}#machineColumnDialog .pc-rule{grid-template-columns:1fr}#machineColumnDialog button{font-size:12px;padding:6px 7px}}',
  '@media(max-width:1110px){#machines .pc-filters{grid-template-columns:repeat(3,minmax(0,1fr))}}@media(max-width:660px){#machines .pc-filters{grid-template-columns:repeat(2,minmax(0,1fr))}#machines .pc-find{flex-basis:100%}#machines .pc-site{flex:1 1 150px}#machines #machineSite{flex:1}}'
 ].join('\n')));

 // champs : colonnes et moteur. rows : postes parmi lesquels chercher. changed(résultat) : la liste suit.
 // scope, restore : le groupe ouvert fait partie du filtre qu’on retrouve en revenant en arrière.
 // secret(clé) : colonne masquée. Ses valeurs ne se proposent plus, mais une recherche écrite les trouve encore.
 function create({champs,rows,changed,scope=()=>null,restore=()=>{},ready=()=>true,secret=()=>false,leave,columnsPanel}){
  const {engine,fields}=champs,columns=[...champs.columns,...champs.extras],byKey=new Map(fields.map(f=>[f.key,f]));
  const nothing={items:[],conditions:[],effects:[],error:'',need:''};
  let typed='',typing=0,result=nothing;
  const past=[];

  const query=input('Query','search','Rechercher plusieurs mots ou des noms exacts séparés par |');
  query.placeholder='Nom, IP, PC01|PC02 ou site:AA';query.spellcheck=false;
  query.oninput=()=>{
   // Une saisie d’un trait ne compte que pour un retour en arrière.
   if(!typing)remember();
   clearTimeout(typing);typing=setTimeout(()=>{typing=0},1200);
   typed=query.value;run()
  };
  query.onblur=()=>{clearTimeout(typing);typing=0};
  query.onkeydown=e=>{if(e.key==='ArrowDown'&&!e.altKey&&!e.ctrlKey&&result.items.length&&leave){e.preventDefault();leave()}};

  function remember(){
   const entry={text:typed,scope:scope()},top=past.at(-1);
   if(top&&top.text===entry.text&&top.scope===entry.scope)return;
   past.push(entry);if(past.length>40)past.shift()
  }
  // Un clic, un menu, une vue ou un autre écran écrivent la recherche comme si elle avait été tapée.
  function set(text,keep=true){
   const next=String(text??'');
   if(keep&&next!==typed)remember();
   clearTimeout(typing);typing=0;typed=query.value=next;run()
  }
  const back=action('Back','Filtre précédent','','link',()=>{
   const last=past.pop();if(!last)return;
   if(last.scope!==scope()){restore(last.scope);fill()}
   clearTimeout(typing);typing=0;typed=query.value=last.text;run()
  });
  // Une flèche de retour, pas celle d’« Actualiser » : dans une fenêtre étroite, il ne reste que l’icône.
  back.prepend(symbol('rotate','M9 14L4 9L9 4M4 9H14.5A5.5 5.5 0 0 1 14.5 20H11'));back.title='Revenir au filtre précédent. Les postes cochés le restent.';

  const label=c=>c.title+' · '+(c.exclude?'sauf ':'')+c.detail;
  function run(){
   const {conditions,error,need}=engine.read(typed);
   const {items,effects}=error?nothing:engine.sift(rows(),conditions);
   result={items,conditions,effects,error,need};draw();changed(result)
  }
  function draw(){
   const {conditions,effects,error,need}=result;
   feedback.replaceChildren(...(error?[error]:[]));feedback.hidden=!error;
   if(need==='extended'&&window.wxEtendu?.ask)feedback.append(' ',action('ReadExtended','Lire le relevé étendu','inventory','link',()=>window.wxEtendu.ask()));
   // Le nom demandé part dans l’écran qui sait le chercher.
   if(need==='software'&&window.wxApplications&&['Applications','fleetSoftware'].every(k=>window.wxFeatures?.can(k)!==false))
    feedback.append(' ',action('FindSoftware','Le chercher dans tout le parc','scan','link',()=>window.wxApplications.open('software',/logiciel\s*:\s*(?:"([^"]*)"|(\S+))/i.exec(typed)?.slice(1).find(Boolean)||'')));
   query.setAttribute('aria-invalid',String(!!error&&!need));
   back.hidden=!past.length;reset.disabled=!typed.trim();reset.hidden=reset.disabled;
   const held=tags.contains(document.activeElement)?document.activeElement.closest('[data-column]'):null;
   tags.hidden=!conditions.length;
   tags.replaceChildren(...conditions.map((c,i)=>{
    const {alone,without}=effects[i],text=label(c);
    const edit=action('',text,'','link',()=>{if(columns.some(x=>x.key===c.key))openColumn(c.key);else{query.focus();query.setSelectionRange(c.start,c.end)}});
    edit.append(node('small','',num(alone)));
    edit.title='Seul, ce critère garde '+hosts(alone)+'. Sans lui, la liste en compterait '+num(without)+'.\nCliquez pour le modifier.';
    const remove=identified(action('','','close','link',()=>set(engine.without(typed,c.start))),'','Retirer le critère '+text);
    const pill=box('',edit,remove);pill.dataset.column=c.key;pill.dataset.exclude=String(c.exclude);return pill
   }));
   // Retirer un critère au clavier ne doit pas renvoyer le curseur en haut de la page.
   if(held)(tags.querySelector('[data-column="'+CSS.escape(held.dataset.column)+'"] button')||query).focus({preventScroll:true});
   let active=0;
   for(const [key,s] of menus){
    s.querySelector('[data-other]')?.remove();
    const mine=conditions.filter(c=>c.key===key),shown=option(s,key,mine);
    if(mine.length&&shown===null){const o=new Option(mine.map(c=>(c.exclude?'sauf ':'')+c.detail).join(', '),OTHER);o.dataset.other='1';s.add(o,1);s.value=OTHER}
    else s.value=shown??'';
    s.dataset.active=String(!!mine.length);if(mine.length&&key!=='site')active++
   }
   toggle.dataset.active=String(!!active);toggle.lastElementChild.textContent=active?'Filtres · '+active:'Filtres';
   toggle.title=[...menus].filter(([k,s])=>k!=='site'&&s.dataset.active==='true').map(([,s])=>s.title+' · '+s.selectedOptions[0]?.textContent).join(' / ')||'Unité, agent, état WAPT, système, connexion et audit';
   for(const t of document.querySelectorAll('#machineTable .pc-funnel'))mark(t);
   if(!guide.hidden)drawExamples()
  }
  const feedback=identified(node('div','pc-hint'),'QueryHint');feedback.setAttribute('role','status');feedback.hidden=true;
  const tags=identified(box(''),'ColumnTags');tags.hidden=true;tags.setAttribute('role','group');tags.setAttribute('aria-label','Critères actifs');
  const reset=action('Reset','Effacer','close','link',()=>set(''));reset.title='Effacer toute la recherche, filtres de colonnes compris';

  // Menus : une valeur, son nombre de postes, et le critère s’écrit dans la recherche.
  const menus=new Map(),filters=identified(box('pc-filters'),'FilterFields'),siteField=node('label','pc-site');
  const toggle=action('Filters','Filtres','','outline',()=>setFilters(filters.hidden));
  toggle.prepend(funnel());toggle.setAttribute('aria-controls',filters.id);
  const group=(title,control,wide=false)=>{const n=node('label','field'+(wide?' pc-value':''));n.append(node('span','',title),control);return n};
  for(const [key,title] of [['site','Site métier'],['ou','Unité (OU)'],['version','Agent'],['status','État WAPT'],['os','Système'],['reachable','Connexion'],['audit','Audit']]){
   const s=identified(node('select'),key[0].toUpperCase()+key.slice(1),title);
   if(key==='site')siteField.append('Site',s);else filters.append(group(title,s));
   s.onchange=()=>{
    const o=s.selectedOptions[0];if(s.value===OTHER)return;
    set(engine.replace(typed,key,!s.value?'':s.value===ABSENT?byKey.get(key).name+':[absent]':engine.write(key,o.dataset.text,false,true)))
   };
   menus.set(key,s)
  }
  function setFilters(open){filters.hidden=!open;toggle.setAttribute('aria-expanded',String(open))}
  setFilters(false);
  filters.onkeydown=e=>{if(e.key==='Escape'){e.preventDefault();setFilters(false);toggle.focus()}};
  // keep : la recherche n’a pas changé. Une valeur choisie que plus aucun poste ne porte reste au menu, avec son zéro.
  function fill(keep=false){
   for(const [key,s] of menus){
    const found=new Map(),last=s.selectedOptions[0];
    for(const r of rows()){const text=r.text(key),at=found.get(text);if(at)at.n++;else found.set(text,{n:1,value:key==='status'||key==='audit'?r[key]:text})}
    if(keep&&last?.dataset.text&&!found.has(last.dataset.text))found.set(last.dataset.text,{n:0,value:last.value});
    s.replaceChildren(new Option('Tous',''));
    for(const [text,{n,value}] of [...found].sort(([a],[b])=>!a-!b||compare(a,b))){
     const o=new Option((text||(key==='reachable'?'Inconnu':'Non renseigné'))+' ('+num(n)+')',text?value:ABSENT);o.dataset.text=text;s.add(o)
    }
   }
  }
  // Un seul critère positif et entier se montre dans son menu. Tout autre critère s’y résume.
  function option(s,key,mine){
   if(!mine.length)return '';
   const [c]=mine,[p]=c.parts||[];
   if(mine.length>1||c.exclude||c.parts.length>1||p.flip)return null;
   if(p.op==='absent')return [...s.options].some(o=>o.value===ABSENT)?ABSENT:null;
   if(p.op!=='is')return null;
   const f=byKey.get(key),same=v=>f.state?.(fold(v))||fold(v),wanted=same(p.value);
   return [...s.options].find(o=>o.dataset.text&&same(o.dataset.text)===wanted)?.value??null
  }

  // Recherche guidée : un critère à la fois, et des exemples qui disent combien de postes ils gardent.
  const field=identified(node('select'),'Field','Champ de recherche'),mode=identified(node('select'),'Mode','Mode du critère');
  mode.add(new Option('Inclure',''));mode.add(new Option('Exclure','-'));
  const term=input('Term','text','Valeur du critère'),suggestions=identified(node('datalist'),'Suggestions');term.setAttribute('list',suggestions.id);
  const addTerm=action('AddTerm','Ajouter','plus','',insertTerm),examples=identified(box(''),'Examples');
  const guideText=identified(node('small','','Séparez les critères par un espace. Entourez une expression de guillemets et utilisez le signe moins pour exclure un résultat. site:AA|BB accepte deux sites. contact:>30j retient les contacts de plus de 30 jours. ip:10.1.0.0/16 désigne un réseau, ip:10.1. un début d’adresse. [absent] retient les postes sans valeur. * remplace une suite de caractères, ? un seul. PC01|PC02 cherche des noms exacts.'),'Help');
  const guide=identified(box('stack',box('pc-bar',group('Champ',field),group('Mode',mode),group('Valeur',term,true),addTerm),suggestions,examples,guideText),'Guide');
  const criteria=action('Criteria','Recherche guidée','settings','outline',()=>setGuide(guide.hidden));
  criteria.setAttribute('aria-controls',guide.id);criteria.title='Exemples, aide et ajout de critères';
  query.setAttribute('aria-describedby',guideText.id);
  guide.onkeydown=e=>{
   if(e.key==='Escape'){e.preventDefault();setGuide(false);criteria.focus()}
   else if(e.key==='Enter'&&e.target===term){e.preventDefault();insertTerm()}
  };
  field.onchange=()=>{term.value='';suggest()};term.oninput=suggest;
  function setGuide(open){
   criteria.setAttribute('aria-expanded',String(open));guide.hidden=!open;
   if(open){
    const kept=field.value;
    // Les champs du relevé étendu ne se proposent qu’une fois lus.
    field.replaceChildren(...fields.filter(f=>!f.extended||!f.missing()).map(f=>new Option(f.title,f.name)));
    field.value=[...field.options].some(o=>o.value===kept)?kept:'poste';drawExamples();suggest();field.focus()
   }else{suggestions.replaceChildren();term.placeholder=term.value=mode.value='';field.value='poste'}
  }
  function suggest(){
   const f=fields.find(x=>x.name===field.value),part=fold(term.value),values=new Set();
   // Un poste a plusieurs groupes : chacun se propose seul. Une mesure brute, elle, ne se choisit pas dans une liste.
   if(!secret(f.key)&&!(f.extended&&f.type))for(const r of rows()){
    for(const value of f.extended&&!f.wide?f.value(r):[r.text(f.key)])if(value&&!value.includes('"')&&fold(value).includes(part))values.add(value);
    if(values.size>=75)break
   }
   const marks=[['absent','non renseigné'],['present','renseigné'],...Object.entries(f.marks||{}).filter(([,m])=>!m.missing?.()).map(([k,m])=>[k,m.title instanceof Function?m.title():m.title])];
   suggestions.replaceChildren(...marks.filter(([k])=>('['+k).includes(part)).map(([k,t])=>new Option(t,'['+k+']')),...[...values].sort(compare).map(v=>new Option(v,v)));
   term.placeholder='Ex. '+(f.example||values.values().next().value||field.value);
   addTerm.disabled=!part||term.value.includes('"');
   term.setCustomValidity(term.value.includes('"')?'Saisissez la valeur sans guillemets.':'')
  }
  function insertTerm(){
   const value=clean(term.value);
   if(!value||!term.reportValidity())return;
   set([clean(engine.mend(typed)),mode.value+field.value+':'+(/\s|\|/.test(value)?'"'+value+'"':value)].filter(Boolean).join(' '));
   term.value='';suggest();term.focus()
  }
  function samples(){
   const net=!secret('ip')&&rows().map(champs.usualNetwork).find(Boolean),os=rows().find(r=>/windows 1\d/i.test(r.os))?.os.match(/windows 1\d/i)?.[0];
   return [['statut:erreur','En erreur'],['connexion:"hors ligne"','Hors ligne'],['contact:>'+window.wxSeuils.contact+'j','Sans contact depuis '+window.wxFormat.plural(window.wxSeuils.contact,'jour')],['inventaire:[absent]','Sans inventaire'],
    ['agent:[retard]','Agent en retard'],['ip:[inhabituelle]','Adresse hors du réseau du site'],['ip:automatique','Adresse automatique 169.254'],['utilisateur:[conflit]','Comptes différents selon le relevé'],
    ['ecart:[present]','Nom et unité en désaccord'],net&&['ip:'+net,'Réseau '+net],os&&['-os:"'+os+'"','Autre que '+os],['disque:[plein]','Disque presque plein'],['memoire:[faible]','Mémoire faible'],['support:[depasse]','Windows sans support'],['demarrage:>30j','Pas redémarré depuis plus de 30 jours'],['redemarrage:[windowsupdate]','Redémarrage Windows Update attendu']].filter(Boolean)
  }
  function drawExamples(){
   const focused=document.activeElement?.closest?.('#machineExamples button')?.dataset.query;
   examples.replaceChildren(...samples().map(([text,title])=>{
    const {conditions,error,need}=engine.read(text),found=error||result.error?null:result.items.filter(engine.matcher(conditions)).length;
    // Le relevé étendu se lit ailleurs : ses exemples attendent. Un champ que personne ne transmet, lui, se dit.
    if(need&&need!=='data')return null;
    const b=action('','','','',()=>set(engine.add(typed,text))),words=b.firstElementChild;
    words.append(title,node('code','',text));b.append(node('strong','',found===null?'–':num(found)));b.dataset.query=text;
    b.title=error||'Ajoute ce critère. '+(found===null?'La recherche en cours est à corriger.':hosts(found)+' dans la liste actuelle.');
    if(error){b.disabled=true;b.dataset.why=error}
    return b
   }).filter(Boolean));
   if(focused)[...examples.children].find(b=>b.dataset.query===focused)?.focus()
  }

  // Filtre de colonne. Ce qu’on y choisit devient un critère écrit, qu’on peut rouvrir et corriger.
  const popover=identified(node('dialog'),'ColumnDialog');document.body.append(popover);
  const dateKey=k=>byKey.get(k)?.type==='date';
  const operations=[
   ['pattern','Expression personnalisée'],['has','Contient'],['not','Ne contient pas'],
   ['starts','Commence par'],['ends','Finit par'],['eq','Égal à'],['ne','Différent de'],
   ['empty','Est vide'],['filled','N’est pas vide'],['gt','Supérieur à'],['lt','Inférieur à'],
   ['ge','Supérieur ou égal à'],['le','Inférieur ou égal à']
  ];
  const dateLabels={eq:'Le',ne:'Sauf le',gt:'Après le',lt:'Avant le',ge:'À partir du',le:'Jusqu’au'};
  const opText=(key,id)=>dateKey(key)&&dateLabels[id]||operations.find(([name])=>name===id)?.[1]||'';
  // Une mesure se compare. Chercher un bout de texte dans un nombre n’a pas de sens.
  const NUMERIC=['lt','le','gt','ge','eq','ne','empty','filled'];
  const accepts=op=>op&&op!=='empty'&&op!=='filled',isDate=(key,op)=>dateKey(key)&&!!dateLabels[op];
  const trigger=key=>document.querySelector('#machineTable .pc-funnel[data-column="'+CSS.escape(key)+'"]');
  // Un critère écrit à la main peut dépasser ce que montre le filtre de colonne : il se signale alors sans se perdre.
  const inverse={'>':'gt','<':'lt','>=':'ge','<=':'le',absent:'empty',present:'filled',is:'eq',has:'has'};
  function decode(list){
   if(!list.length)return null;
   const parts=list.flatMap(c=>c.parts.map(p=>({...p,no:c.exclude!==p.flip}))),[c]=list;
   if(list.length===1&&!c.exclude&&parts.every(p=>!p.no&&['is','absent'].includes(p.op)))return {values:parts.map(p=>p.op==='absent'?'':p.value)};
   if(parts.length>2||list.length===2&&list.some(x=>x.parts.length>1))return {};
   const rules=parts.map(({op,value,no})=>{
    if(op==='like'){
     const inner=value.replace(/^\*|\*$/g,''),head=value.startsWith('*'),tail=value.endsWith('*');
     op=/[*?]/.test(inner)||!inner||!head&&!tail?'pattern':head&&tail?'has':head?'ends':'starts';if(op!=='pattern')value=inner
    }else op=inverse[op];
    if(no)op={eq:'ne',has:'not',empty:'filled',filled:'empty'}[op];
    if(op&&isDate(list[0].key,op)){const m=/^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(value);if(!m)return null;value=m[3]+'-'+m[2].padStart(2,'0')+'-'+m[1].padStart(2,'0')}
    return op?{op,value}:null
   });
   return rules.includes(null)?{}:{rules,join:list.length===1&&!c.exclude&&rules.length>1?'or':'and'}
  }
  function closeColumn(){
   const key=popover.dataset.key;
   if(popover.open)popover.close();
   delete popover.dataset.key;popover.replaceChildren();popover.onclick=popover.onkeydown=null;
   if(key)trigger(key)?.setAttribute('aria-expanded','false')
  }
  function place(){
   if(!popover.open)return;
   const t=trigger(popover.dataset.key),b=(t?.offsetWidth?t:tags.offsetWidth?tags:query).getBoundingClientRect();
   const w=popover.offsetWidth,h=popover.offsetHeight,below=innerHeight-b.bottom-16,above=b.top-16;
   const y=below>=h?b.bottom+6:above>=h?b.top-h-6:b.bottom+6;
   popover.style.left=Math.max(10,Math.min(innerWidth-w-10,b.left-9))+'px';
   popover.style.top=Math.max(10,Math.min(innerHeight-h-10,y))+'px'
  }
  window.addEventListener('resize',place);
  popover.addEventListener('cancel',e=>{e.preventDefault();closeColumn()});
  function openColumn(key){
   if(!ready())return;
   closeColumn();
   if(secret(key)){window.wxNotice?.('Adresses et utilisateurs masqués. Affichez-les pour filtrer cette colonne.','warn');return}
   const caption=byKey.get(key).title,conditions=result.conditions,existing=decode(conditions.filter(c=>c.key===key));
   const others=engine.matcher(conditions.filter(c=>c.key!==key)),pool=rows().filter(others),counts=new Map();
   // Une date se choisit par jour : une valeur par minute ne servirait à personne.
   const cell=dateKey(key)?r=>r.at(key)===null?'':r.text(key).slice(0,10):r=>r.text(key),numeric=byKey.get(key).type==='number';
   for(const r of pool){const v=cell(r);counts.set(v,(counts.get(v)||0)+1)}
   const plain=new Map([...counts.keys()].map(v=>[fold(v),v]));
   const chosen=new Set((existing?.values||[]).map(v=>v?plain.get(byKey.get(key).state?.(fold(v))||fold(v))??v:''));
   for(const v of chosen)if(!counts.has(v))counts.set(v,0);
   const rank=dateKey(key)?v=>v.split('/').reverse().join():v=>v;
   const distinct=[...counts].sort(([a],[b])=>compare(rank(a),rank(b)));
   let tab=existing?.values?'values':'rules',join=existing?.join||'and',draft='';
   const heading=identified(node('h2','',caption),'ColumnTitle');
   const top=box('between',box('title-row',box('icon-box',funnel()),box('fill',node('div','caps','Filtrer la colonne'),heading)),
    identified(action('ColumnClose','','close','link',closeColumn),'','Fermer le filtre'));
   const custom=action('ColumnRules','Expression personnalisée…','','',()=>switchTab('rules'));
   const choose=action('ColumnValues','Valeurs ('+num(distinct.length)+')','','',()=>switchTab('values'));
   const and=action('And','ET','','',()=>combine('and')),or=action('Or','OU','','',()=>combine('or')),help=node('small');
   const rows2=[1,2].map(n=>{
    const op=identified(node('select'),'Rule'+n,'Condition '+n);
    if(n===2)op.add(new Option('Aucune condition',''));
    for(const [name] of operations)if(!numeric||NUMERIC.includes(name))op.add(new Option(opText(key,name),name));
    const initial=existing?.rules?.[n-1];
    op.value=initial?.op||(n===1?numeric?'lt':'pattern':'');
    const value=input('Value'+n,'text','Valeur '+n);
    const wrap=(text,control)=>{const l=node('label','pc-rule-part');l.append(node('span','',text),control);return l};
    function setup(){
     const type=isDate(key,op.value)?'date':'text';
     if(value.type!==type){value.value='';value.type=type}
     value.disabled=!accepts(op.value);value.maxLength=180;value.spellcheck=false;
     value.placeholder=value.disabled?'–':numeric?'Ex. '+byKey.get(key).example.replace(/^\D+/,''):op.value==='pattern'?'Ex. *'+(key==='os'?'Windows':key==='name'?'PC':dateKey(key)?'/2026':key==='site'?'NOR':'abc')+'*':'Saisir une valeur'
    }
    op.onchange=()=>{setup();preview()};value.oninput=preview;
    setup();value.value=initial?.value||'';
    return {op,value,row:box('pc-rule',wrap(n===1?'Condition 1':'Condition 2 · facultative',op),wrap('Valeur',value))}
   });
   const rules=box('stack',rows2[0].row,box('pc-join',box('segment',and,or)),rows2[1].row,help);
   const find=input('ColumnSearch','search','Chercher dans les valeurs');find.placeholder='Rechercher une valeur…';
   const list=identified(box('pc-values'),'ColumnList'),selectedCount=node('small');
   const selectResults=action('ColumnCheck','Cocher les résultats','','link',()=>{for(const [v] of shown)chosen.add(v);drawValues()});
   const uncheck=action('ColumnUncheck','Tout décocher','','link',()=>{chosen.clear();drawValues()});
   const values=box('stack',find,box('between',selectResults,uncheck),list,selectedCount);
   let shown=[],limit=80;
   const named=v=>v||(key==='reachable'?'Inconnu':'Non renseigné');
   function drawValues(){
    const q=fold(find.value);
    shown=distinct.filter(([v])=>fold(named(v)).includes(q));
    const fragment=document.createDocumentFragment();
    for(const [v,n] of shown.slice(0,limit)){
     const l=node('label'),check=input('','checkbox','');check.checked=chosen.has(v);
     check.onchange=()=>{if(check.checked)chosen.add(v);else chosen.delete(v);preview()};
     l.append(check,node('span','',named(v)),node('small','',num(n)));fragment.append(l)
    }
    if(!shown.length)fragment.append(node('small','','Aucune valeur correspondante.'));
    if(shown.length>limit)fragment.append(action('ColumnMore','Afficher la suite','down','link',()=>{
     const old=limit;limit+=80;drawValues();list.querySelectorAll('input')[old]?.focus()
    }));
    list.replaceChildren(fragment);selectResults.disabled=!shown.length;preview()
   }
   find.oninput=()=>{limit=80;list.scrollTop=0;drawValues()};
   const count=identified(node('div','pc-preview'),'ColumnCount');count.setAttribute('aria-live','polite');
   const erase=action('ColumnClear','Supprimer ce filtre','','link',()=>{closeColumn();set(engine.replace(typed,key,''))});erase.disabled=!existing;
   const eraseAll=action('ColumnClearAll','Effacer tous les filtres','','link',()=>{closeColumn();set('')});eraseAll.disabled=reset.disabled;
   const apply=action('ColumnApply','Appliquer','ok','gradient',()=>{if(!draft)return;const text=draft;closeColumn();set(engine.replace(typed,key,text))});
   const actions=box('pc-column-actions',count,action('ColumnCancel','Annuler','','outline',closeColumn),apply);
   const setup=action('ColumnSetup','Choisir les colonnes','settings','link',()=>{closeColumn();columnsPanel?.()});
   const hide=action('ColumnHide','Masquer cette colonne','close','link',()=>{closeColumn();columnsPanel?.(key)});hide.hidden=key==='name';
   choose.hidden=numeric;const editor=box('stack',box('segment',custom,choose),rules,values,actions),options=box('pc-options',erase,eraseAll,setup,hide);
   function combine(value){
    join=value;and.setAttribute('aria-pressed',String(join==='and'));or.setAttribute('aria-pressed',String(join==='or'));
    preview()
   }
   function preview(){
    draft='';
    if(tab==='values'){
     const n=chosen.size;
     selectedCount.textContent=num(n)+' valeur'+(n>1?'s cochées':' cochée')+' sur '+num(distinct.length);uncheck.disabled=!n;
     if(n)draft=byKey.get(key).name+':'+[...chosen].map(v=>v?engine.write(key,v,false,true).slice(byKey.get(key).name.length+1):'[absent]').join('|')
    }else{
     const parts=rows2.map(({op,value})=>({op:op.value,value:accepts(op.value)?clean(value.value):''})).filter(p=>p.op);
     help.textContent=existing&&!existing.rules&&!existing.values?'Cette colonne porte déjà un critère écrit dans la recherche. L’appliquer ici le remplace.':
      parts.some(p=>p.op==='pattern')?'Utilisez * au début, au milieu ou à la fin, et ? pour un seul caractère. Exemples : P990001VA*, *VA* ou *0?1.':
      parts.some(p=>isDate(key,p.op))?'Comparaison par jour dans le fuseau horaire de ce poste.':'La comparaison ignore la casse et les accents.';
     if(parts.every(p=>!accepts(p.op)||p.value))draft=engine.compose(key,parts.map(p=>isDate(key,p.op)?{...p,value:p.value.split('-').reverse().join('/')}:p),join)
    }
    const read=draft?engine.read(draft):null;
    if(read?.error)draft='';
    apply.disabled=!draft;count.classList.toggle('bad',!draft);
    count.textContent=draft?num(pool.filter(engine.matcher(read.conditions)).length)+' / '+num(pool.length)+' postes':read?.error||(tab==='values'?'Cochez une valeur.':'Saisissez une valeur.')
   }
   function switchTab(next){
    tab=next;rules.hidden=tab!=='rules';values.hidden=tab!=='values';
    custom.setAttribute('aria-pressed',String(!rules.hidden));choose.setAttribute('aria-pressed',String(!values.hidden));
    if(tab==='values')drawValues();else preview();
    place();(tab==='values'?find:rows2[0].value.disabled?rows2[0].op:rows2[0].value).focus()
   }
   popover.dataset.key=key;popover.setAttribute('aria-labelledby',heading.id);
   popover.append(box('dialog-content stack',top,editor,options));
   popover.onkeydown=e=>{if(e.key==='Enter'&&rows2.some(c=>e.target===c.value)){e.preventDefault();if(!apply.disabled)apply.click()}};
   popover.onclick=e=>{
    if(e.target!==popover)return;
    const b=popover.getBoundingClientRect();
    if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)closeColumn()
   };
   trigger(key)?.setAttribute('aria-expanded','true');combine(join);
   popover.showModal();switchTab(tab)
  }
  const mark=t=>{
   const on=result.conditions.some(c=>c.key===t.dataset.column);
   t.setAttribute('aria-pressed',String(on));t.closest('th')?.classList.toggle('pc-filtered',on)
  };
  // Entonnoir posé dans chaque en-tête, à refaire quand le tableau refait les siens.
  function heading(key,th){
   const c=byKey.get(key);if(!c)return null;
   const t=identified(action('','','','pc-funnel',()=>openColumn(key)),'','Filtrer la colonne '+c.title);
   t.replaceChildren(funnel());t.dataset.column=key;t.setAttribute('aria-keyshortcuts','Shift+F10');
   th.title='Clic droit ou Maj + F10 pour filtrer cette colonne';
   const context=e=>{
    e.preventDefault();e.stopPropagation();
    if(locked()||popover.open)return;
    if(e.type==='contextmenu')t.focus({preventScroll:true});
    openColumn(key)
   };
   th.oncontextmenu=context;th.onkeydown=e=>{if(e.key==='ContextMenu'||e.shiftKey&&e.key==='F10')context(e)};
   t.setAttribute('aria-haspopup','dialog');t.setAttribute('aria-controls',popover.id);t.setAttribute('aria-expanded',String(popover.open&&popover.dataset.key===key));
   const on=result.conditions.some(x=>x.key===key);
   t.setAttribute('aria-pressed',String(on));th.classList.toggle('pc-filtered',on);return t
  }

  setGuide(false);
  const root=box('stack pc-search',box('pc-bar',box('pc-find',window.icon('scan'),query),siteField,box('pc-bar pc-commands',toggle,criteria,back,reset)),filters,guide,feedback,tags);
  return Object.freeze({
   root,query,set,remember,openColumn,heading,label,
   get text(){return typed},get result(){return result},
   // De nouvelles fiches ou un autre groupe : menus et nombres se recomptent. Sans texte donné, la recherche reste.
   refresh(text=typed){const keep=text===typed;closeColumn();clearTimeout(typing);typing=0;if(!keep)query.value=text;typed=text;fill(keep);run();if(!guide.hidden)suggest()},
   // Un groupe tient aux fiches du relevé précédent : ces retours n’ont plus de sens.
   renew(){for(let i=past.length-1;i>=0;i--)if(past[i].scope)past.splice(i,1)},
   close(){closeColumn();setGuide(false)},
   clear(){past.length=0;clearTimeout(typing);typing=0;typed=query.value='';closeColumn();setGuide(false);setFilters(false);for(const s of menus.values())s.replaceChildren();result=nothing;draw()},
   // Tous les critères de ce texte sont-ils encore dans la recherche ? Un texte que ce relevé ne permet pas de lire
   // n’en a aucun : seul le même texte lui répond.
   contains(text){const {conditions,error}=engine.read(text);return error?clean(typed)===clean(text):conditions.every(c=>result.conditions.some(x=>x.key===c.key&&x.exclude===c.exclude&&x.detail===c.detail))},
   // Ce que chaque critère cache à lui seul, pour en retirer un plutôt que tout effacer.
   removals:()=>result.conditions.map((c,i)=>({label:label(c),count:result.effects[i].without,run:()=>set(engine.without(typed,c.start))}))
  })
 }
 window.wxFiltres=Object.freeze({create,ui:Object.freeze({node,box,identified,action,input,symbol,compare,num})})
})();
