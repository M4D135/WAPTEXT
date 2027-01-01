;(()=>{
 'use strict';
 // Le répertoire est descriptif. Seuls les contrôles de Requêtes WAPT lancent des lectures.
 const t=x=>String(x??'').trim();
 const norm=x=>t(x).toLocaleLowerCase('fr-FR').normalize('NFD').replace(/[\u0300-\u036f]/g,'');
 const node=(type,id,cls='',label='')=>{const n=el(type,cls,label);n.id='qb'+id;return n};
 function box(cls,...children){const n=el('div',cls);n.append(...children);return n}
 function cmd(id,title,fn,img='',cls='outline'){
  const b=button(title,img,cls,()=>{if(!locked())fn()});if(id)b.id='qb'+id;return b
 }
 function select(id,title,items=[]){
  const n=el('select');if(id)n.id='qb'+id;n.setAttribute('aria-label',title);
  for(const [key,value] of items)n.add(new Option(value,key));return n
 }
 function field(title,n){
  const f=el('label','field');f.append(el('span','',title),n);return f
 }
 const F=wxFormat;
 const operators=[['eq','Est égal à'],['ne','Est différent de'],['has','Contient'],['not','Ne contient pas'],['prefix','Commence par'],['suffix','Finit par'],['empty','Est vide'],['present','Est renseigné'],['gt','Supérieur à (nombre)'],['lt','Inférieur à (nombre)']];
 function accept(v,{op,value}){
  const a=norm(v),b=norm(value);
  switch(op){
  case 'eq':return a===b;
  case 'ne':return a!==b;
  case 'has':return a.includes(b);
  case 'not':return !a.includes(b);
  case 'prefix':return a.startsWith(b);
  case 'suffix':return a.endsWith(b);
  case 'empty':return !a;
  case 'present':return !!a;
  case 'gt':case 'lt':return !!a&&Number.isFinite(Number(a))&&(op==='gt'?Number(a)>Number(b):Number(a)<Number(b));
  default:return false
  }
 }
 // Un critère porte sur le code reçu ou sur le mot affiché. Une exclusion porte sur les deux.
 function meets(row,c){
  const said=row.words?.[c.col],hit=accept(row.cells[c.col],c);
  return !said?hit:['ne','not'].includes(c.op)?hit&&accept(said,c):hit||accept(said,c)
 }
 const compare=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 function attach({head,controls,operations,choose,display,apply}){
  const style=el('style','',[
   '#queries .qb-pane{padding:14px;border:1px solid var(--line);border-radius:14px;background:var(--surface);min-width:0;gap:12px}',
   '#queries .qb-tools{display:flex;align-items:end;gap:8px;flex-wrap:wrap;min-width:0}#queries .qb-tools :is(input,select){max-width:100%;width:auto;min-width:0}',
   '#queries .qb-tools .field{flex:1;min-width:min(100%,150px)}#queries .qb-tools .field :is(input,select){width:100%}',
   '#queries .qb-tools button{font-size:13px;padding:7px 10px;min-height:34px}#queries .qb-rule{align-items:center}',
   '#queries .qb-rule :is(input,select){flex:1 1 130px;min-width:0}#queries .qb-rule button{min-width:34px}',
   '#qbApiRows{max-height:37vh;overflow:auto;overscroll-behavior:contain}#qbApiRows details{padding:9px 5px;border-bottom:1px solid var(--line);font-size:13px;overflow-wrap:anywhere}',
   '#qbApiRows summary{cursor:pointer;font-weight:600}#qbApiRows p{margin:6px 0;font-size:13px}#qbApiRows code{user-select:text;white-space:pre-wrap}',
   '#qbPlan{white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;font:13px/1.6 Consolas,monospace;margin:0}#qbRules:empty,#qbError:empty,#qbStatus:empty{display:none}',
   '#queries #qbBuilder,#queries #qbDirectory{display:grid}#queries [hidden]{display:none!important}',
   '#queries #qbStatus{color:var(--blue)}#queries .qb-tools label{min-width:0}#queries #qbRules{gap:7px}'
  ].join('\n'));
  const directory=node('section','Directory','qb-pane'),builder=node('section','Builder','qb-pane');
  const catalogue=cmd('Catalogue','Répertoire',()=>toggle(directory),'list');
  const create=cmd('Create','Créer une requête',()=>toggle(builder),'plus','soft');
  const status=node('small','Status'),err=node('p','Error','note warning');
  err.setAttribute('role','alert');status.setAttribute('role','status');
  head.append(box('qb-tools',catalogue,create));controls.append(style,directory,builder,status);
  directory.hidden=builder.hidden=true;
  function toggle(panel){
   const open=panel.hidden;
   for(const [item,tab] of [[directory,catalogue],[builder,create]]){
    item.hidden=item!==panel||!open;tab.setAttribute('aria-expanded',String(!item.hidden));tab.setAttribute('aria-controls',item.id)
   }
   if(!open)return;
   if(panel===directory){drawCatalogue();find.focus()}
   else{if(!headers.length&&wxSource.current?.()?.hosts)display();redraw()}
  }
  const find=node('input','ApiSearch');find.type='search';find.placeholder='Paquet, inventaire, chemin API, droit…';
  const sections=[...new Set((window.wxApiCatalog||[]).map(r=>r.section))].sort(compare.compare);
  const family=select('Family','Domaine',[['','Tous les domaines'],...sections.map(k=>[k,k])]);
  const method=select('Method','Méthode',[['','Toutes'],...Array.from(new Set((window.wxApiCatalog||[]).map(r=>r.method))).sort().map(k=>[k,k])]);
  const version=select('ApiVersion','Serveur WAPT',[['','Toutes les versions'],...[...new Set((window.wxApiCatalog||[]).flatMap(r=>r.versions))].sort(compare.compare).map(k=>[k,'WAPT '+k])]);
  // Droits déclarés du compte, rapprochés de ceux que les sources WAPT exigent.
  const D=window.wxDroits,verdicts={yes:['Permise par mes droits','ok'],scope:['Permise sur une partie du parc','warn'],no:['Droit manquant','bad'],check:['À vérifier','none'],unknown:['À vérifier','none'],gone:['Absente de ce serveur','none']};
  const codes=[...new Set((window.wxApiCatalog||[]).flatMap(r=>[r.rights,r.laterRights]).filter(s=>s&&s!=='Authentification requise').flatMap(s=>s.split(' ou ')))].sort(compare.compare);
  const named=c=>D.title(c)?D.title(c)+' ('+c+')':c;
  const right=select('Right','Droit exigé',[['','Tous les droits'],...codes.map(c=>[c,c])]);
  const mine=select('Mine','Mes droits déclarés',[['','Toutes'],['yes','Permises par mes droits'],['no','Droit manquant'],['check','À vérifier'],['gone','Absentes de ce serveur']]);
  const rights=box('qb-tools',field('Droit exigé',right),field('Mes droits',mine)),basis=node('small','Basis');rights.id='qbRights';
  const linked=()=>window.wxFeatures?.can('rightsLink')!==false;
  const count=node('small','ApiCount'),list=node('div','ApiRows');
  const available=box('qb-tools');
  for(const [id,op] of operations)available.append(cmd('',op.title,()=>{choose(id);toggle(directory)},op.icon,'link'));
  available.append(cmd('ServerReports','Rapports du serveur',()=>{choose('report');toggle(directory);window.wxReports?.load()},'rotate','soft'));
  directory.append(el('h3','','Lectures intégrées'),available,el('h3','','Référence des opérations WAPT'),
   box('qb-tools',field('Rechercher',find),field('Domaine',family),field('Méthode',method),field('Version',version)),rights,count,list,basis);
  function drawCatalogue(){
   list.replaceChildren();const terms=norm(find.value).split(/\s+/).filter(Boolean);
   const routes=window.wxApiCatalog||[];
   const on=linked(),wanted=on?right.value.split(' ').filter(Boolean):[],kind=on?mine.value:'',judged=new Map(on?routes.map(r=>[r,D.verdict(r)]):[]);
   const group=s=>s==='scope'?'yes':s==='unknown'?'check':s;
   F.sentence(basis,...!on?['Cette référence ne vérifie pas les droits de votre compte']:D.can?[...D.when(),'WAPT garde la décision à chaque demande']:['Connectez-vous à WAPT pour comparer avec vos droits déclarés'],
    'Aucune opération ne part d’ici');
   const visible=routes.filter(r=>(!wanted.length||judged.get(r).codes.some(c=>wanted.includes(c)))&&(!kind||group(judged.get(r).state)===kind)&&(!family.value||r.section===family.value)&&(!method.value||r.method===method.value)&&(!version.value||r.versions.includes(version.value))&&
    terms.every(word=>norm([r.method,r.path,r.title,r.section,r.params,r.rights,r.laterRights].join(' ')).includes(word)));
   count.textContent=visible.length+' sur '+routes.length+' entrées';
   for(const r of visible){
    const row=el('details'),caption=el('summary','',r.title+' · '+r.section),v=judged.get(r);
    // Hors connexion, seules les opérations incertaines portent une marque.
    if(v&&(D.can||v.state==='check')){caption.append(' ',F.mark(...verdicts[v.state]));row.dataset.right=v.state}
    row.append(caption,el('code','',r.method+' '+r.path),el('p','',r.versions.map(v=>'WAPT '+v).join(' et ')+(r.versions.length>1?'':' seulement')),
     el('p','','Paramètres · '+(r.params||'À vérifier pour cette version')),
     el('p','','Accès · '+(r.rights||'Selon la configuration et les droits')+(r.laterRights?' · avec WAPT 2.7 : '+r.laterRights:'')),...v?.state==='no'?[el('p','','Il manque à votre compte · '+v.codes.map(named).join(', ou '))]:[],...r.note?[el('p','',r.note)]:[],el('p','','Conditions · '+(r.requirements||'Selon la version')),el('small','',[r.build,r.file+' · ligne '+r.line,r.source].join(' · ')));
    list.append(row)
   }
  }
  find.oninput=family.onchange=method.onchange=version.onchange=right.onchange=mine.onchange=drawCatalogue;
  for(const name of ['wxRights','wxData','wxFeaturesChanged'])window.addEventListener(name,()=>{
   for(const o of right.options)if(o.value&&!o.value.includes(' '))o.textContent=named(o.value);
   if(!directory.hidden)drawCatalogue()
  });
  // Ouvrir le répertoire sur un droit refusé. Les autres filtres repartent de zéro.
  window.wxOperations=Object.freeze({open({codes:wanted=[],mine:kind=''}={}){
   if(window.wxFeatures?.can('Requetes')===false||!linked())return;
   show('Requetes');if(page!=='Requetes')return;
   const value=wanted.join(' ');right.querySelector('[data-pair]')?.remove();
   if(wanted.length>1){const o=new Option(wanted.map(named).join(' ou '),value);o.dataset.pair='';right.add(o,1)}
   find.value=family.value=method.value=version.value='';right.value=value;mine.value=kind;
   if(directory.hidden)toggle(directory);else drawCatalogue();
   right.focus();directory.scrollIntoView({block:'nearest'})
  }});
  const local=cmd('Local','Utiliser le parc chargé',()=>{if(wxSource.current?.()?.hosts)display(true);else err.textContent='Connectez-vous ou exécutez Inventaire.'},'fleet');
  const intro=node('p','Intro'),rules=node('div','Rules','stack'),plan=node('pre','Plan');
  const mode=select('Mode','Logique',[['all','Tous les critères'],['any','Au moins un critère']]);
  const sort=select('Sort','Trier les résultats'),dir=select('Order','Ordre',[['asc','Croissant'],['desc','Décroissant']]);
  const more=cmd('Add','Ajouter un critère',()=>rule(),'plus'),test=cmd('Apply','Appliquer au tableau',commit,'ok','soft');
  const reset=cmd('Reset','Retirer les critères',()=>{selected=null;resetDraft();apply();redraw()},'rotate','link');
  const name=node('input','Name');name.placeholder='Nom du modèle';name.maxLength=60;
  const saved=select('Saved','Mes modèles'),save=cmd('Save','Mémoriser',store,'list'),forget=cmd('Forget','Oublier',()=>{recipes.delete(saved.value);drawSaved()},'trash','link');
  const templates=select('Template','Exemples pour le parc',[['','Exemple rapide…'],['error','Postes en erreur'],['offline','Postes hors ligne'],['audit','Audit en erreur'],['version','Agent non renseigné'],['site','Site métier absent']]);
  const recipes=new Map();
  let selected=null,headers=[],kind='',arg='',serial=0;
  builder.append(box('between',el('h3','','Assistant de requêtes'),local),intro,
   box('qb-tools',field('Combiner',mode),templates,more),rules,
   box('qb-tools',field('Trier par',sort),field('Sens',dir),reset,test),err,plan,
   box('qb-tools',field('Modèle de session',name),save,field('Réutiliser sur cette source',saved),forget),
   el('small','','Les critères s’appliquent à toutes les pages du résultat, avant la recherche rapide. Le modèle reste dans cette session. Les widgets épinglés conservent leur source WAPT.'));
  function rule(r={}){
   if(rules.children.length>=12||!headers.length)return;
   const column=select('','Colonne',headers.map((v,i)=>[i,v+' · '+(i+1)])),op=select('','Comparaison',operators);
   const value=el('input');value.maxLength=180;value.placeholder='Valeur';value.setAttribute('aria-label','Valeur');
   column.value=String(r.col??0);op.value=r.op||'eq';value.value=r.value||'';
   const row=box('qb-tools qb-rule',column,op,value,cmd('','Retirer',()=>{row.remove();redraw()},'close','link'));
   function update(){value.disabled=['empty','present'].includes(op.value);redraw()}
   rules.append(row);column.onchange=op.onchange=update;value.oninput=update;update()
  }
  function draft(){
   return {logic:mode.value,sort:sort.value,dir:dir.value,rules:[...rules.children].map(row=>{
    const [col,op,value]=row.children;return {col:Number(col.value),op:op.value,value:value.disabled?'':t(value.value)}
   })}
  }
  function resetDraft(d={rules:[]}){
   rules.replaceChildren();mode.value=d.logic||'all';sort.value=d.sort||'';dir.value=d.dir||'asc';templates.value='';
   for(const r of d.rules)rule(r);redraw()
  }
  const criteria=data=>data.rules.map(r=>headers[r.col]+' '+operators.find(([id])=>id===r.op)[1].toLowerCase()+(r.value?' « '+r.value+' »':'')).join(data.logic==='all'?' ET ':' OU ');
  function redraw(){
   const data=draft();err.textContent='';
   test.disabled=more.disabled=save.disabled=!headers.length;more.disabled||=data.rules.length>=12;
   dir.disabled=!data.sort;templates.hidden=kind!=='hosts';
   intro.textContent=headers.length?'Source · '+sourceName()+' · '+headers.length+' colonnes':'Exécutez une lecture ci-dessus pour obtenir ses colonnes, ou utilisez le parc déjà chargé.';
   plan.textContent=criteria(data)+(data.sort?'\nTri · '+headers[data.sort]+' · '+dir.selectedOptions[0].textContent:'');
   preview(data)
  }
  // Noms contrôlés dans model.py (WAPT 2.6.1). Le rapport est préparé
  // pour relecture. Le pont n'accepte jamais du SQL comme requête à lancer.
  const sql=node('details','Sql'),code=node('pre','Code'),copy=cmd('CopySql','Copier le SELECT',()=>{
   if(!copy.disabled)send('Copy',{text:code.textContent})
  },'copy');
  code.style.cssText='white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;font:13px/1.6 Consolas,monospace';
  const sqlNotice=el('small','','Modèle PostgreSQL pour Reporting WAPT 2.6.1. Vérifiez les droits, la version et le périmètre avant utilisation. Le classement des accents et des valeurs vides peut différer du filtre local.');
  sql.append(el('summary','','Préparer le rapport SQL'),sqlNotice,code,copy);builder.append(sql);
  const fields={
   hosts:['h.computer_name','h.last_seen_on','h.host_status','h.wapt_version','h.os_name',null,null,'h.computer_fqdn','h.uuid','h.computer_ad_site','h.computer_ad_ou','h.productname','h.audit_status'],
   package:['h.computer_name','p.package','p.version','p.install_status','h.uuid'],
   host:['p.package','p.version','p.install_status','p.install_date','p.last_audit_status']
  };
  const literal=value=>"E'"+String(value).replaceAll('\\','\\\\').replaceAll("'","''")+"'";
  function preview(data){
   const columns=fields[kind];
   sql.hidden=!columns;copy.disabled=true;code.textContent='';
   if(!columns)return;
   const clauses=[];
   if(kind==='host')clauses.push('h.uuid = '+literal(arg));
   if(kind==='package')clauses.push('p.package = '+literal(arg));
   const parts=[];
   for(const r of data.rules){
    const column=columns[r.col];
    if(!column||['lt','gt'].includes(r.op)||(!r.value&&!['empty','present'].includes(r.op))||/[\u0000-\u001f]/.test(r.value)){
     code.textContent='Ce critère est incomplet ou propre au tableau local.';return
    }
    if(/_status$/.test(column)&&r.value!==r.value.toUpperCase()){
     code.textContent='Ce critère reprend un mot affiché. Pour le rapport, saisissez le code WAPT donné en infobulle, par exemple ERROR.';return
    }
    const a="LOWER(BTRIM(COALESCE("+column+"::text, '')))",b='LOWER('+literal(r.value)+')';
    parts.push(({eq:a+' = '+b,ne:a+' <> '+b,has:'STRPOS('+a+', '+b+') > 0',not:'STRPOS('+a+', '+b+') = 0',
     prefix:'LEFT('+a+', LENGTH('+b+')) = '+b,suffix:'RIGHT('+a+', LENGTH('+b+')) = '+b,empty:a+" = ''",present:a+" <> ''"})[r.op])
   }
   if(data.sort&&!columns[data.sort]){code.textContent='Ce tri porte sur un champ calculé localement.';return}
   if(parts.length)clauses.push('('+parts.join(data.logic==='all'?' AND ':' OR ')+')');
   const select=kind==='hosts'?'h.uuid AS host_uuid, h.computer_name, h.computer_fqdn, h.host_status, h.wapt_version, h.audit_status':
    'h.uuid AS host_uuid, h.computer_name, p.package, p.version, p.install_status, p.install_date, p.last_audit_status';
   code.textContent='SELECT '+select+'\nFROM hosts h'+(kind==='hosts'?'':'\nJOIN hostpackagesstatus p ON p.host_id = h.uuid')+
    (clauses.length?'\nWHERE '+clauses.join('\n  AND '):'')+'\nORDER BY '+(data.sort?columns[data.sort]+(data.dir==='desc'?' DESC':' ASC')+', ':'')+'h.uuid';
   copy.disabled=false
  }
  function sourceName(){return [operations.get(kind)?.title,arg].filter(Boolean).join(' · ')}
  function verify(data){
   if(!headers.length||data.rules.some(r=>!['empty','present'].includes(r.op)&&(!r.value||['lt','gt'].includes(r.op)&&!Number.isFinite(Number(r.value))))){
    err.textContent='Complétez les critères avec une valeur adaptée ou retirez les lignes inutiles.';return false
   }
   err.textContent='';return true
  }
  function commit(){const d=draft();if(!verify(d))return;selected=d;apply()}
  function drawSaved(id=''){
   saved.replaceChildren(new Option('Choisir un modèle…',''));
   for(const [key,r] of recipes)if(r.signature===signature())saved.add(new Option(r.name,key));
   saved.value=id;forget.disabled=!saved.value
  }
  function signature(){return JSON.stringify([kind,arg,headers])}
  function store(){
   const d=draft();if(!verify(d))return;
   if(!t(name.value)||recipes.size>=30||Array.from(recipes.values()).some(r=>r.signature===signature()&&norm(r.name)===norm(name.value))){
    err.textContent='Donnez un nom distinct au modèle. Limite de 30 par session.';return
   }
   const id=String(++serial);
   recipes.set(id,{signature:signature(),name:t(name.value),data:d});name.value='';drawSaved(id);
   status.textContent='Modèle enregistré pour cette source et ces colonnes.'
  }
  saved.onchange=()=>{const r=recipes.get(saved.value);forget.disabled=!r;if(r&&r.signature===signature())resetDraft(r.data)};
  templates.onchange=()=>{
   const def={error:[2,'eq','ERROR'],offline:[13,'eq','Hors ligne'],audit:[12,'eq','ERROR'],version:[3,'empty',''],site:[14,'empty','']}[templates.value];
   if(def){const [col,op,value]=def;resetDraft({rules:[{col,op,value}]})}
  };
  mode.onchange=sort.onchange=dir.onchange=redraw;
  function setup(k,a,cols){
   headers=cols;kind=k;arg=a;selected=null;status.textContent='';
   sort.replaceChildren(new Option('Ordre de la source',''),...cols.map((c,i)=>new Option(c+' · '+(i+1),i)));
   resetDraft();drawSaved()
  }
  function filter(rows){
   if(!selected)return rows;
   const d=selected;
   const view=d.rules.length?rows.filter(r=>d.rules[d.logic==='all'?'every':'some'](c=>meets(r,c))):rows.slice();
   if(d.sort)view.sort((a,b)=>(d.dir==='desc'?-1:1)*compare.compare(a.cells[d.sort],b.cells[d.sort]));
   status.textContent=d.rules.length||d.sort?'Assistant actif · '+d.rules.length+' critère(s) · '+view.length+' sur '+rows.length+' lignes de '+sourceName():'';
   return view
  }
  function logout(){recipes.clear();name.value=find.value='';family.value=method.value='';list.replaceChildren();setup('','',[]);builder.hidden=directory.hidden=true}
  for(const tab of [catalogue,create])tab.setAttribute('aria-expanded','false');
  return {setup,filter,logout,applied:()=>selected?criteria(selected):''}
 }
 window.wxQueryBuilder={attach}
})();
