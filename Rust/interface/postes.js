;(()=>{
 'use strict';
 const root=document.getElementById('machines');
 if(!root||root.dataset.ready)return;
 // Vérifier la destination avant de changer la sélection ou le poste cible.
 const accessible=(...keys)=>keys.every(key=>window.wxFeatures?.can(key)!==false)||window.wxFeatures.deny();
 const node=(type,cls='',text='')=>{
  const n=document.createElement(type);n.className=cls;n.textContent=text;return n
 };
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
 const css=node('style','',[
 '#machines{font-variant-numeric:tabular-nums}#machines .pc-desk{padding:10px 13px 12px;gap:8px;min-width:0}',
 '#machines .pc-source{gap:6px;min-width:0}#machines .pc-source small{flex:1 1 200px;min-width:0;font-size:12px;overflow-wrap:anywhere;color:var(--secondary)}',
 '#machineScope{padding:4px 8px 4px 10px;border-left:3px solid var(--blue);border-radius:5px;background:var(--wx-soft,#eff6ff);color:var(--ink);font-size:13px;gap:8px}',
 '#machineScope .pc-scope-name{flex:1;min-width:120px;overflow-wrap:anywhere}#machineScope small{font-size:12px}#machineScope button{padding:6px 9px;font-size:12px}',
 '#machineGuide{padding:11px 12px;border-radius:10px;background:#eff6ff;border:1px solid #d6e5f7;gap:8px}#machineGuide small{color:#324e77;line-height:1.55;overflow-wrap:anywhere}',
 '#machineGuide .field{min-width:min(100%,112px);flex:1}#machineGuide .field.pc-value{flex:2}#machineGuide input{font-size:13px;padding:7px 10px;min-height:32px}',
 '#machineGuide .pc-bar{align-items:flex-end}#machineGuide button{min-height:32px}#machineCriteria[aria-expanded=true]{background:#e5f0ff;color:#154cb4;border-color:#96bde9}',
 '#machineCompare:enabled{background:#eaf1ff;color:#164eae;border-color:#bcd3fa}#machineCompare:enabled:hover{background:#dcecff}',
 '#machineComparison{width:min(1120px,calc(100vw - 28px));max-width:calc(100vw - 28px);font-variant-numeric:tabular-nums}',
 '#machineComparison .dialog-content{padding:18px;gap:12px}#machineComparison .pc-diffbar{padding:8px 11px;background:#edf4ff;border-radius:9px;color:#23436d;font-size:12px}',
 '#machineComparison .pc-diffbar small{font-size:12px}#machineComparison .pc-diffbar label{font-weight:600;cursor:pointer}',
 '#machineComparison .pc-compare-grid{overflow:auto;max-height:calc(88vh - 150px);border:1px solid var(--line);border-radius:11px;background:white}',
 '#machineComparison table{table-layout:fixed;border-collapse:separate;border-spacing:0;width:100%;font-size:13px;text-align:left}',
 '#machineComparison td,#machineComparison th{padding:9px 12px;overflow-wrap:anywhere;border-bottom:1px solid #e6edf7;background:#fff;vertical-align:middle}',
 '#machineComparison th{font-size:12px;background:#f4f8ff;color:#3d5577;font-weight:600}',
 '#machineComparison th:first-child{width:142px;position:sticky;left:0;z-index:1;box-shadow:1px 0 #d9e3f3}',
 '#machineComparison thead th{position:sticky;z-index:2;top:0;background:#eaf1fe;color:#19375e;font-size:13px;box-shadow:0 1px #d1dff2}',
 '#machineComparison thead th:first-child{z-index:3}#machineComparison button.link{font-size:12px;min-height:24px;padding:3px 0;white-space:normal}',
 '#machineComparison thead strong{display:block;font-size:14px}#machineComparison tbody tr:last-child>*{border-bottom:0}',
 '#machineComparison tr.pc-different th{border-left:3px solid #d69631;background:#fff6e6;color:#885209;padding-left:9px}',
 '#machineComparison td.pc-delta{font-weight:600;color:#824c05;background:#fff7e8}#machineComparison .pc-none{text-align:center;padding:20px}',
 '#machineComparison td.pc-missing{color:#687991;font-weight:400;font-style:italic}#machineComparison .pc-uuid td{font:12px Consolas,monospace}',
 '@media(max-width:670px){#machineComparison .dialog-content{padding:12px;gap:8px}#machineComparison h2{font-size:17px}#machineComparison th:first-child{width:105px}#machineComparison td,#machineComparison th{padding:8px}#machineComparison .pc-compare-grid{max-height:calc(86vh - 165px)}}',
 ':root[data-theme=dark] :is(#machineScope,#machineGuide,#machineComparison .pc-diffbar){background:var(--wx-soft);border-color:var(--line);color:var(--ink)}',
 ':root[data-theme=dark] :is(#machineGuide small,#machineComparison .pc-diffbar small,#machineComparison td.pc-missing){color:var(--secondary)}',
 ':root[data-theme=dark] :is(#machineCriteria[aria-expanded=true],#machineCompare:enabled){color:var(--blue);background:var(--wx-hover);border-color:var(--wx-stroke)}',
 ':root[data-theme=dark] #machineComparison :is(.pc-compare-grid,td,th){background:var(--surface);color:var(--ink);border-color:var(--line)}',
 ':root[data-theme=dark] #machineComparison th{background:var(--wx-raised);color:var(--secondary);box-shadow:1px 0 var(--line)}',
 ':root[data-theme=dark] #machineComparison :is(tr.pc-different th,td.pc-delta){background:var(--wx-amber);color:var(--wx-warn)}',
 ':root[data-theme=dark] #machineComparison tr.pc-different th{border-left-color:var(--wx-4)}',
 '#machines .pc-desk button{font-size:12px;padding:5px 8px;min-height:31px}#machines .pc-tools{padding:5px 7px;background:var(--wx-soft,#eff6ff);border-radius:8px}',
 '#machines .pc-search,#machines .pc-results{min-width:0;gap:8px}#machines .pc-find{position:relative;flex:1 1 235px;min-width:min(210px,100%)}#machines .pc-find svg{position:absolute;left:11px;top:10px;color:var(--secondary);width:16px;height:16px}',
 '#machineQuery{padding:8px 12px 8px 35px;font-size:13px;min-height:36px}',
 '#machines .pc-site{display:flex;align-items:center;gap:7px;min-width:0;font-size:12px;font-weight:600;color:var(--secondary)}#machines #machineSite{width:clamp(112px,12vw,185px);min-height:36px;font-weight:600}',
 '#machines .pc-filters{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:9px;padding:9px;background:var(--wx-soft,#f1f7ff);border-radius:8px}',
 '#machines #machineFilters:is([aria-expanded=true],[data-active=true]),#machines #machineSite[data-active=true]{border-color:var(--blue);color:var(--blue);background:var(--wx-hover,#eff6ff)}',
 '#machineFilters svg{width:15px;height:15px}#machines .pc-commands{gap:6px}#machines .pc-results .pc-count{margin-right:5px}#machines .pc-results .pc-nav{margin-left:auto}',
 '#machines .field span{font-size:10px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;letter-spacing:.4px}',
 '#machines select,#machines input[type=number]{font-size:12px;padding:6px 4px;min-height:32px;text-overflow:ellipsis}',
 '#machines .pc-bar{display:flex;flex-wrap:wrap;align-items:center;gap:7px;min-width:0}',
 '#machineBatchPanel{border:1px solid var(--line);border-radius:11px;background:var(--wx-soft,#f1f7ff);padding:13px;gap:10px;color:var(--ink)}',
 '#machineBatchPanel small{color:var(--secondary);font-size:12px;line-height:1.55}#machineBatchPanel strong{font-size:13px}',
 '#machines :is(#machineBatches,#machineReview)[aria-expanded=true]{background:var(--wx-hover,#deedff);color:var(--blue);border-color:var(--blue)}',
 '#machineReviewList{max-height:215px;overflow:auto;scrollbar-width:thin;border:1px solid var(--line);border-radius:9px;background:var(--surface)}',
 '#machineReviewList .pc-bar{padding:5px 10px}#machineReviewList .pc-bar+.pc-bar{border-top:1px solid var(--line)}',
 '#machineReviewList span:first-child{flex:1;overflow-wrap:anywhere;min-width:95px;font-size:12px}#machineReviewList .pc-away{color:var(--wx-warn,#90530c)}',
 '#machineReviewBox{gap:7px}#machineReviewBox input{font-size:12px;padding:7px 10px;flex:1;min-width:min(185px,100%)}#machineWaves:empty{display:none}',
 '#machines .pc-count{margin-right:auto;font-size:13px}#machines .pc-count strong{font-size:15px;color:var(--blue)}',
 '#machines .pc-nav{font-size:12px;color:var(--secondary)}#machines .pc-nav select{width:auto}#machines .pc-nav input{width:63px;text-align:center}',
 '#machines .pc-nav button{padding:5px 6px}#machinePrev svg{transform:rotate(180deg)}',
 '#machines .pc-hint{padding:8px 11px;background:#fff5e3;color:#83470c;border-radius:8px;font-size:12px}',
 '#machines .pc-holder{max-height:max(260px,calc(100vh - 295px));overflow:auto;scrollbar-width:thin;border:1px solid var(--line);border-radius:9px}',
 '#machines table{width:100%;border-spacing:0;border-collapse:separate;text-align:left;font-size:12px}',
 '#machines td,#machines th{padding:5px 8px;white-space:nowrap;max-width:19em;overflow:hidden;text-overflow:ellipsis;border-bottom:1px solid #e8eef5;background:white}',
 '#machines th{position:sticky;top:0;z-index:2;background:#eef5fc}',
 '#machines tr>:first-child{width:38px;min-width:38px;max-width:38px;text-align:center;left:0;padding:4px 0}',
 '#machines tr>:nth-child(2){left:38px;max-width:min(17em,36vw);box-shadow:1px 0 #e1eaf4}',
 '#machines tr>:nth-child(-n+2){position:sticky}#machines tbody tr>:nth-child(-n+2){z-index:1}#machines thead tr>:nth-child(-n+2){z-index:3}',
 '#machines input[type=checkbox]{cursor:pointer;vertical-align:middle}#machines input:disabled{cursor:default}',
 '#machines table button.link{min-height:22px;border:none;padding:0;max-width:100%;color:var(--blue)}',
 '#machines table button.link span{overflow:hidden;text-overflow:ellipsis}#machines table button:focus-visible{outline-offset:0}',
 '#machines th:not([aria-sort]) button.link{color:#3f5975}#machines tbody tr{cursor:pointer}',
 '#machines .pc-heading{display:flex;align-items:center;gap:4px;justify-content:space-between}#machines .pc-heading .link{min-width:0}',
 '#machines .pc-heading button.pc-funnel{width:24px;min-height:24px;flex:none;border-radius:6px;padding:3px;color:var(--secondary);background:transparent}',
 '#machines .pc-funnel svg{width:15px;height:15px}#machines .pc-heading button.pc-funnel:hover,#machines .pc-heading button.pc-funnel[aria-expanded=true]{background:var(--wx-hover,#dbeaff);color:var(--blue)}',
 '#machines .pc-heading button.pc-funnel[aria-pressed=true]{background:#145ad4;color:white}#machines th.pc-filtered{box-shadow:inset 0 -3px var(--blue)}',
 '#machineColumnTags{display:flex;flex-wrap:wrap;gap:6px;min-width:0}#machineColumnTags>div{display:flex;min-width:0;max-width:100%;border-radius:8px;background:var(--wx-hover,#eaf2ff)}',
 '#machineColumnTags button.link{max-width:100%;min-height:29px;padding:3px 7px;min-width:0;color:var(--blue)}#machineColumnTags button:first-child span{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}#machineColumnTags button:last-child{flex:none;padding:3px 6px}',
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
 '#machineColumnDialog .pc-layout{display:grid;grid-template-columns:1fr 1fr;gap:11px 8px;padding:11px;background:var(--wx-soft,#f1f6fc);border-radius:8px}#machineColumnDialog .pc-layout label{overflow-wrap:anywhere;min-width:0}',
 '#machineColumnDialog #machineColumnRules{flex:2}#machineColumnDialog .pc-values{max-height:min(28vh,215px);overflow:auto;border:1px solid var(--line);border-radius:9px;padding:3px;scrollbar-width:thin}#machineColumnDialog .pc-values label{padding:5px 8px;display:flex;align-items:center;gap:9px;cursor:pointer;font-size:13px;border-radius:6px}',
 '#machineColumnDialog .pc-values label:hover{background:var(--wx-hover,#eaf2ff)}#machineColumnDialog .pc-values label span{flex:1;min-width:0;overflow-wrap:anywhere}#machineColumnDialog .pc-values small{padding:3px;color:var(--secondary)}',
 '@media(max-width:415px){#machineColumnDialog .dialog-content{padding:12px}#machineColumnDialog .pc-rule{grid-template-columns:1fr}#machineColumnDialog button{font-size:12px;padding:6px 7px}}',
 '#machines tbody tr:hover td{background:#f3f8ff}#machines tr.pc-mark td{background:#e8f3ff}#machines tr:last-child td{border-bottom:none}',
 '#machines .tag{font-size:11.5px;padding:3px 7px;display:inline-block;vertical-align:middle;overflow:hidden;text-overflow:ellipsis}',
 '#machines .pc-bad{background:#fceaf0;color:var(--danger)}#machines .pc-warn{background:#fff2dc;color:#90530c}',
 '#machines .pc-active{color:var(--teal);font-weight:600}#machines .pc-blank{padding:20px;text-align:center;font-size:13px;color:var(--secondary)}',
 '@media(max-width:1110px){#machines .pc-filters{grid-template-columns:repeat(3,minmax(0,1fr))}}',
 '@media(max-width:660px){#machines .pc-filters{grid-template-columns:repeat(2,minmax(0,1fr))}#machines .pc-desk{padding:9px}#machines .pc-find{flex-basis:100%}#machines .pc-site{flex:1 1 150px}#machines #machineSite{flex:1}#machines .pc-results .pc-nav{margin-left:0}}'
 ].join('\n'));
 const clean=x=>String(x??'').trim();
 const norm=x=>clean(x).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();
 const num=new Intl.NumberFormat('fr-FR').format;
 const compare=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}).compare;
 const date=new Intl.DateTimeFormat('fr-FR',{day:'2-digit',month:'2-digit',year:'numeric',hour:'2-digit',minute:'2-digit'});
 const dateSeconds=new Intl.DateTimeFormat('fr-FR',{dateStyle:'short',timeStyle:'medium'});
 const columns=[['name','Poste'],['site','Site métier'],['status','État WAPT'],['version','Agent'],['reachable','Connexion'],
  ['contact','Dernier contact'],['user','Utilisateur'],['ip','Adresse IP'],['os','Système'],['audit','Audit'],
  ['ou','Unité d’organisation'],['model','Modèle'],['inventory','Inventaire'],['fqdn','FQDN'],['uuid','UUID'],['adsite','Site AD brut'],['siteName','Lieu'],['siteTown','Ville'],['serviceCode','Service'],['ouSite','Site OU'],['siteOrigin','Origine du site'],['siteIssue','Écart de site'],['nameSite','Code du nom']];
 const choices=[['site','Site métier'],['ou','Unité (OU)'],['version','Agent'],['status','État WAPT'],['os','Système'],['reachable','Connexion'],['audit','Audit']];
 const stamp=node('small'),warning=node('div','note warning');
 const refresh=action('Refresh','Charger les postes','rotate','',()=>{
  window.wxSource.hosts(data=>{if(data!==snapshot)load(data)},true)
 });
 const importNames=action('Import','Importer des noms','upload','link',()=>{
  if(!locked()&&accessible('names'))toggleNames($('Liste').hidden)
 });
 importNames.setAttribute('aria-controls','Liste');importNames.setAttribute('aria-expanded','false');
 const banner=box('pc-bar pc-source',stamp,importNames,refresh);
 const query=input('Query','search','Rechercher plusieurs mots ou des noms exacts séparés par |');
 query.placeholder='Nom, IP, PC01|PC02 ou site:AA';query.spellcheck=false;query.oninput=filter;
 const fieldNames={name:'poste',site:'site',adsite:'sitead',siteName:'lieu',siteTown:'ville',serviceCode:'service',ouSite:'siteou',siteOrigin:'origine',siteIssue:'ecart',nameSite:'sitenom',status:'statut',version:'agent',reachable:'connexion',contact:'contact',user:'utilisateur',ip:'ip',os:'os',audit:'audit',ou:'ou',model:'modele',inventory:'inventaire',fqdn:'fqdn',uuid:'uuid'};
 const aliases=new Map([['etat','status'],['nom','name'],['systeme','os'],['version','version'],['dns','fqdn']]);
 const field=identified(node('select'),'Field','Champ de recherche');
 for(const [key,title] of columns){
  aliases.set(key,key);aliases.set(fieldNames[key],key);
  field.add(new Option(title,fieldNames[key]))
 }
 const mode=identified(node('select'),'Mode','Mode du critère');
 mode.add(new Option('Inclure',''));mode.add(new Option('Exclure','-'));
 const term=input('Term','text','Valeur du critère');
 const suggestions=identified(node('datalist'),'Suggestions');term.setAttribute('list',suggestions.id);
 const addTerm=action('AddTerm','Ajouter','plus','',insertTerm);
 const guideText=identified(node('small','','Séparez les critères par un espace. Entourez une expression de guillemets et utilisez le signe moins pour exclure un résultat. Pour un site exact, utilisez site:AA ou sitenom:AA pour le code d’origine. Essayez site:AA utilisateur:"Anne Dupont" -os:"Windows 10" ou PC01|PC02 pour des noms exacts.'),'Help');
 const group=(title,control,wide=false)=>{
  const label=node('label','field'+(wide?' pc-value':''));label.append(node('span','',title),control);return label
 };
 const guide=identified(box('stack',box('pc-bar',group('Champ',field),group('Mode',mode),group('Valeur',term,true),addTerm),suggestions,guideText),'Guide');
 const criteria=action('Criteria','Recherche guidée','settings','outline',()=>setGuide(guide.hidden));
 criteria.setAttribute('aria-controls',guide.id);criteria.title='Aide et ajout de critères de recherche';
 query.setAttribute('aria-describedby',guideText.id);
 const feedback=identified(node('small','pc-hint'),'QueryHint');feedback.setAttribute('role','status');
 guide.onkeydown=e=>{
  if(e.key==='Escape'){e.preventDefault();setGuide(false);criteria.focus()}
  else if(e.key==='Enter'&&e.target===term){e.preventDefault();insertTerm()}
 };
 field.onchange=()=>{term.value='';suggest()};term.oninput=suggest;
 function setGuide(open){
  criteria.setAttribute('aria-expanded',String(open));guide.hidden=!open;
  if(open){suggest();field.focus()}
  else{suggestions.replaceChildren();term.placeholder=term.value=mode.value='';field.value='poste'}
 }
 function suggest(){
  const key=aliases.get(field.value),part=norm(term.value),values=new Set();
  for(const r of scopeRows()){
   const value=r.display[key];
   if(value&&!value.includes('"')&&norm(value).includes(part))values.add(value);
   if(values.size>=75)break
  }
  suggestions.replaceChildren(...[...values].sort(compare).map(v=>new Option(v,v)));
  term.placeholder='Ex. '+(values.values().next().value||field.value);
  addTerm.disabled=!part||term.value.includes('"');
  term.setCustomValidity(term.value.includes('"')?'Saisissez la valeur sans guillemets.':'')
 }
 function insertTerm(){
  const value=clean(term.value);
  if(!value||!term.reportValidity())return;
  const atom=mode.value+field.value+':'+(/\s|\|/.test(value)?'"'+value+'"':value);
  query.value=[clean(query.value),atom].filter(Boolean).join(' ');term.value='';filter();suggest();term.focus()
 }
 function compile(text){
  // Les mots d’une expression entre guillemets restent dans le même critère.
  const tests=[],chunks=[];let word='',quoted=false,join=false;
  for(const ch of norm(text)){
   if(ch==='"'){quoted=!quoted;continue}
   if(!quoted&&ch==='|'){
    if(!word&&chunks.length)word=chunks.pop();
    word+='|';join=true;continue
   }
   if(!quoted&&/\s/.test(ch)){
    if(word&&!join){chunks.push(word);word=''}
    continue
   }
   join=false;word+=ch
  }
  if(quoted)return {error:'Fermez les guillemets pour terminer la recherche.'};
  if(word)chunks.push(word);
  for(const chunk of chunks){
   const exclude=chunk.length>1&&chunk[0]==='-',raw=exclude?chunk.slice(1):chunk;
   const colon=raw.indexOf(':'),key=colon>0?aliases.get(raw.slice(0,colon)):null;
   const value=key?raw.slice(colon+1):raw;
   if(!value)return {error:'Ajoutez une valeur après le nom du champ.'};
   let test;
   if(!key&&value.includes('|')){
    const names=new Set(value.split('|').map(v=>v.replace(/\.$/,'')).filter(Boolean));
    test=r=>names.has(r.short)||names.has(r.full)
   }else if(key==='ip'&&/^(?:\d{1,3}\.){3}\d{1,3}$/.test(value)){
    test=r=>r.terms.ip.split(/[ ,;|]+/).includes(value)
   }else if(key){
    let val=value;
    if(key==='reachable')val=norm(reach(value))||value;
    if(key==='status'||key==='audit'){
     if(value==='erreur')val='error';if(value==='mise a jour')val='to-upgrade'
    }
    test=key==='site'||key==='nameSite'?r=>r.terms[key]===val:r=>r.terms[key].includes(val)
   }else test=r=>r.query.includes(value);
   tests.push(exclude?r=>!test(r):test)
  }
  return {tests}
 }

 const headings=new Map(),columnFilters=new Map();
 const popover=identified(node('dialog'),'ColumnDialog');document.body.append(popover);
 const hiddenColumns=new Set();
 // Comparaison de caractères, sans convertir une saisie utilisateur en expression régulière.
 // L'astérisque accepte aussi une chaîne vide. Le point d'interrogation consomme un caractère.
 function wildcard(expression){
  const pattern=Array.from(norm(expression).replace(/\*+/g,'*'));
  return text=>{
   const chars=Array.from(text);
   let i=0,k=0,star=-1,next=0;
   while(i<chars.length){
    if(pattern[k]==='*'){star=k++;next=i}
    else if(pattern[k]==='?'||pattern[k]===chars[i]){k++;i++}
    else if(star>=0){k=star+1;i=++next}
    else return false
   }
   return k===pattern.length||k===pattern.length-1&&pattern[k]==='*'
  }
 }
 const dateKey=k=>k==='contact'||k==='inventory';
 const operations=[
  ['pattern','Expression personnalisée'],['has','Contient'],['not','Ne contient pas'],
  ['starts','Commence par'],['ends','Finit par'],['eq','Égal à'],['ne','Différent de'],
  ['empty','Est vide'],['filled','N’est pas vide'],['gt','Supérieur à'],['lt','Inférieur à'],
  ['ge','Supérieur ou égal à'],['le','Inférieur ou égal à']
 ];
 const dateLabels={eq:'Le',ne:'Sauf le',gt:'Après le',lt:'Avant le',ge:'À partir du',le:'Jusqu’au'};
 const opText=(key,id)=>dateKey(key)&&dateLabels[id]||operations.find(([name])=>name===id)?.[1]||'';
 const accepts=op=>op&&op!=='empty'&&op!=='filled';
 const isDate=(key,op)=>dateKey(key)&&!!dateLabels[op];
 const cell=(r,k)=>dateKey(k)&&r[k]===null?'':r.display[k];
 const displayCell=(k,v)=>(k==='status'||k==='audit')&&v==='TO-UPGRADE'?'Mise à jour':
  (k==='status'||k==='audit')&&v==='ERROR'?'Erreur':v;
 function condition(key,{op,value}){
  if(op==='empty')return r=>!cell(r,key);
  if(op==='filled')return r=>!!cell(r,key);
  if(isDate(key,op)){
   // Comparer des jours calendaires locaux y compris lors des changements d’heure.
   const start=new Date(value+'T00:00:00'),next=new Date(start);next.setDate(start.getDate()+1);
   return r=>{
    const t=r[key];if(t===null)return false;
    return op==='eq'?t>=start&&t<next:op==='ne'?t<start||t>=next:
     op==='gt'?t>=next:op==='lt'?t<start:op==='ge'?t>=start:t<next
   }
  }
  const val=norm(value),match=op==='pattern'?wildcard(value):op==='has'||op==='not'?t=>t.includes(val):
   op==='starts'?t=>t.startsWith(val):op==='ends'?t=>t.endsWith(val):t=>t===val;
  return r=>{
   const value=cell(r,key),raw=norm(value),shown=norm(displayCell(key,value));
   if(['lt','gt','le','ge'].includes(op)){
    if(!value)return false;
    const c=compare(shown,val);
    return op==='lt'?c<0:op==='gt'?c>0:op==='le'?c<=0:c>=0
   }
   const yes=match(raw)||raw!==shown&&match(shown)||dateKey(key)&&r[key]!==null&&match(norm(date.format(r[key])));
   return op==='not'||op==='ne'?!yes:yes
  }
 }
 // Filtre d’une colonne, composé dans sa fenêtre ou repris de la dernière vue.
 function columnFilter(key,{values,rules,join}){
  if(values){
   const label=values.size===1?(displayCell(key,[...values][0])||'Non renseigné'):num(values.size)+' valeurs';
   return {values,label,match:r=>values.has(cell(r,key))}
  }
  const tests=rules.map(p=>condition(key,p));
  const text=p=>[opText(key,p.op),isDate(key,p.op)?p.value.split('-').reverse().join('/'):p.value].filter(Boolean).join(' ');
  return {rules,join,label:rules.map(text).join(join==='and'?' ET ':' OU '),match:r=>join==='and'?tests.every(t=>t(r)):tests.some(t=>t(r))}
 }
 function closeColumn(){
  if(popover.open)popover.close();
  headings.get(popover.dataset.key)?.trigger.setAttribute('aria-expanded','false');
  delete popover.dataset.key;popover.replaceChildren();
  popover.onclick=popover.onkeydown=null
 }
 function clearColumns(){
  closeColumn();columnFilters.clear();columnTags.replaceChildren();columnTags.hidden=true;
  for(const {th,trigger} of headings.values()){
   trigger.setAttribute('aria-pressed','false');th.classList.remove('pc-filtered')
  }
 }
 function editFilter(key,next){
  closeColumn();
  if(next)columnFilters.set(key,next);else columnFilters.delete(key);
  columnTags.replaceChildren();columnTags.hidden=!columnFilters.size;
  for(const [k,{th,caption,trigger}] of headings){
   const f=columnFilters.get(k);
   trigger.setAttribute('aria-pressed',String(!!f));th.classList.toggle('pc-filtered',!!f);
   if(!f)continue;
   const edit=action('',caption+' · '+f.label,'','link',()=>openColumn(k));
   edit.title='Modifier le filtre · '+edit.textContent;
   const remove=identified(action('','','close','link',()=>editFilter(k,null)),'','Retirer le filtre de la colonne '+caption);
   const tag=box('',edit,remove);tag.dataset.column=k;columnTags.append(tag)
  }
  filter()
 }
 function positionColumn(){
  if(!popover.open)return;
  const button=headings.get(popover.dataset.key).trigger;
  const anchor=(button.offsetWidth?button:columnTags).getBoundingClientRect();
  const w=popover.offsetWidth,h=popover.offsetHeight;
  const below=innerHeight-anchor.bottom-16,above=anchor.top-16;
  const y=below>=h?anchor.bottom+6:above>=h?anchor.top-h-6:anchor.bottom+6;
  popover.style.left=Math.max(10,Math.min(innerWidth-w-10,anchor.left-9))+'px';
  popover.style.top=Math.max(10,Math.min(innerHeight-h-10,y))+'px'
 }
 window.addEventListener('resize',positionColumn);
 popover.addEventListener('cancel',e=>{e.preventDefault();closeColumn()});
 function openColumn(key){
  if(!snapshot)return;
  closeColumn();
  const {caption,trigger}=headings.get(key),existing=columnFilters.get(key);
  const scope=matching(key).items,counts=new Map();
  for(const r of scope){
   const v=cell(r,key);counts.set(v,(counts.get(v)||0)+1)
  }
  const chosen=new Set(existing?.values||[]);
  for(const v of chosen)if(!counts.has(v))counts.set(v,0);
  const distinct=[...counts].sort(([a],[b])=>compare(displayCell(key,a),displayCell(key,b)));
  let tab=existing?.values?'values':'rules',join=existing?.join||'and',draft=null;
  const heading=identified(node('h2','',caption),'ColumnTitle');
  const top=box('between',box('title-row',box('icon-box',funnel()),box('fill',node('div','caps','Filtrer la colonne'),heading)),
   identified(action('ColumnClose','','close','link',closeColumn),'','Fermer le filtre'));
  const custom=action('ColumnRules','Expression personnalisée…','','',()=>switchTab('rules'));
  const choose=action('ColumnValues','Valeurs ('+num(distinct.length)+')','','',()=>switchTab('values'));
  const tabs=box('segment',custom,choose);
  const help=node('small');
  const and=action('And','ET','','',()=>combine('and')),or=action('Or','OU','','',()=>combine('or'));
  const connector=box('pc-join',box('segment',and,or));
  const controls=[1,2].map(n=>{
   const op=identified(node('select'),'Rule'+n,'Condition '+n);
   if(n===2)op.add(new Option('Aucune condition',''));
   for(const [name] of operations)op.add(new Option(opText(key,name),name));
   const initial=existing?.rules?.[n-1];
   op.value=initial?.op||(n===1?'pattern':'');
   const value=input('Value'+n,'text','Valeur '+n);
   const wrap=(caption,control)=>{const label=node('label','pc-rule-part');label.append(node('span','',caption),control);return label};
   const row=box('pc-rule',wrap(n===1?'Condition 1':'Condition 2 · facultative',op),wrap('Valeur',value));
   function setup(){
    const type=isDate(key,op.value)?'date':'text';
    if(value.type!==type){value.value='';value.type=type}
    value.disabled=!accepts(op.value);value.maxLength=180;value.spellcheck=false;
    value.placeholder=value.disabled?'—':op.value==='pattern'?'Ex. *'+(key==='os'?'Windows':key==='name'?'PC':dateKey(key)?'/2026':key==='site'?'NOR':'abc')+'*':'Saisir une valeur'
   }
   op.onchange=()=>{setup();preview()};value.oninput=preview;
   setup();value.value=initial?.value||'';
   return {op,value,row}
  });
  const rules=box('stack',controls[0].row,connector,controls[1].row,help);
  const find=input('ColumnSearch','search','Chercher dans les valeurs');find.placeholder='Rechercher une valeur…';
  const list=identified(box('pc-values'),'ColumnList'),selectedCount=node('small');
  const selectResults=action('ColumnCheck','Cocher les résultats','','link',()=>{
   for(const [v] of shown)chosen.add(v);drawValues()
  });
  const uncheck=action('ColumnUncheck','Tout décocher','','link',()=>{chosen.clear();drawValues()});
  const values=box('stack',find,box('between',selectResults,uncheck),list,selectedCount);
  let shown=[],limit=80;
  function drawValues(){
   const q=norm(find.value);
   shown=distinct.filter(([v])=>norm(displayCell(key,v)||'Non renseigné').includes(q)||norm(v).includes(q));
   const fragment=document.createDocumentFragment();
   for(const [v,n] of shown.slice(0,limit)){
    const label=node('label'),check=input('','checkbox','');check.checked=chosen.has(v);
    check.onchange=()=>{if(check.checked)chosen.add(v);else chosen.delete(v);preview()};
    label.append(check,node('span','',displayCell(key,v)||'Non renseigné'),node('small','',num(n)));
    fragment.append(label)
   }
   if(!shown.length)fragment.append(node('small','','Aucune valeur correspondante.'));
   if(shown.length>limit)fragment.append(action('ColumnMore','Afficher la suite','down','link',()=>{
    const old=limit;limit+=80;drawValues();list.querySelectorAll('input')[old]?.focus()
   }));
   list.replaceChildren(fragment);selectResults.disabled=!shown.length;preview()
  }
  find.oninput=()=>{limit=80;list.scrollTop=0;drawValues()};
  const result=identified(node('div','pc-preview'),'ColumnCount');result.setAttribute('aria-live','polite');
  const erase=action('ColumnClear','Supprimer l’expression','','link',()=>editFilter(key,null));erase.disabled=!existing;
  const eraseAll=action('ColumnClearAll','Effacer tous les filtres','','link',resetFilters);eraseAll.disabled=reset.disabled;
  const cancel=action('ColumnCancel','Annuler','','outline',closeColumn);
  const apply=action('ColumnApply','Appliquer','ok','gradient',()=>{if(draft)editFilter(key,draft)});
  const actions=box('pc-column-actions',result,cancel,apply);
  const setup=action('ColumnSetup','Afficher/masquer les colonnes','settings','link',()=>{
   layout.hidden=!layout.hidden;setup.setAttribute('aria-expanded',String(!layout.hidden));
   editor.hidden=!layout.hidden;positionColumn()
  });
  const restore=action('ColumnRestore','Restaurer les colonnes','rotate','link',()=>{
   hiddenColumns.clear();refreshColumns()
  });
  const layout=identified(box('pc-layout'),'ColumnLayout');
  layout.hidden=true;setup.setAttribute('aria-expanded','false');setup.setAttribute('aria-controls',layout.id);
  for(const [k,caption] of columns){
   const check=input('','checkbox','');check.dataset.field=k;check.checked=!hiddenColumns.has(k);
   check.onchange=()=>{
    if(check.checked)hiddenColumns.delete(k);else hiddenColumns.add(k);
    refreshColumns()
   };
   const label=node('label','check');label.append(check,caption);layout.append(label)
  }
  function refreshColumns(){
   for(const box of layout.querySelectorAll('input')){
    box.checked=!hiddenColumns.has(box.dataset.field);
    box.disabled=box.checked&&hiddenColumns.size===columns.length-1
   }
   restore.disabled=!hiddenColumns.size;
   for(const [k,h] of headings)h.th.hidden=hiddenColumns.has(k);
   if(hiddenColumns.has(by)){by=columns.find(([k])=>!hiddenColumns.has(k))[0];order=1}
   filter()
  }
  restore.disabled=!hiddenColumns.size;
  const editor=box('stack',tabs,rules,values,actions);
  const options=box('pc-options',erase,eraseAll,setup,restore);
  function combine(value){
   join=value;and.setAttribute('aria-pressed',String(join==='and'));or.setAttribute('aria-pressed',String(join==='or'));
   preview()
  }
  function preview(){
   draft=null;
   if(tab==='values'){
    const n=chosen.size;
    selectedCount.textContent=num(n)+' valeur'+(n>1?'s cochées':' cochée')+' sur '+num(distinct.length);
    uncheck.disabled=!n;
    if(n)draft=columnFilter(key,{values:chosen})
   }else{
    const parts=controls.map(({op,value})=>({op:op.value,value:accepts(op.value)?clean(value.value):''})).filter(p=>p.op);
    const dated=parts.some(p=>isDate(key,p.op));
    help.textContent=parts.some(p=>p.op==='pattern')?
     'Utilisez * au début, au milieu ou à la fin, et ? pour un seul caractère. Exemples : P990001VA*, *VA* ou *0?1.':
     dated?'Comparaison par jour dans le fuseau horaire de ce poste.':'La comparaison ignore la casse et les accents.';
    if(parts.every(p=>!accepts(p.op)||p.value))draft=columnFilter(key,{rules:parts,join})
   }
   apply.disabled=!draft;result.classList.toggle('bad',!draft);
   if(!draft){result.textContent=tab==='values'?'Cochez une valeur.':'Saisissez une valeur.';return}
   const total=scope.reduce((n,r)=>n+Number(draft.match(r)),0);
   result.textContent=num(total)+' / '+num(scope.length)+' postes'
  }
  function switchTab(next){
   tab=next;
   rules.hidden=tab!=='rules';values.hidden=tab!=='values';
   custom.setAttribute('aria-pressed',String(!rules.hidden));choose.setAttribute('aria-pressed',String(!values.hidden));
   if(tab==='values')drawValues();else preview();
   positionColumn();
   (tab==='values'?find:controls[0].value.disabled?controls[0].op:controls[0].value).focus()
  }
  popover.dataset.key=key;popover.setAttribute('aria-labelledby',heading.id);
  popover.append(box('dialog-content stack',top,editor,layout,options));
  popover.onkeydown=e=>{
   if(e.key==='Enter'&&controls.some(c=>e.target===c.value)){
    e.preventDefault();if(!apply.disabled)apply.click()
   }
  };
  popover.onclick=e=>{
   if(e.target!==popover)return;
   const b=popover.getBoundingClientRect();
   if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)closeColumn()
  };
  trigger.setAttribute('aria-expanded','true');combine(join);
  rules.hidden=tab!=='rules';values.hidden=tab!=='values';
  popover.showModal();switchTab(tab)
 }
 function matching(skip){
  const {tests,error}=compile(query.value);
  const active=[...controls].filter(([,s])=>s.value).map(([k,s])=>[k,s.value]);
  const extra=[...columnFilters].filter(([key])=>key!==skip).map(([,entry])=>entry.match);
  const items=error?[]:scopeRows().filter(r=>active.every(([key,v])=>valueOf(r,key)===v)&&tests.every(t=>t(r))&&extra.every(t=>t(r)));
  return {items,error,active}
 }
 const reset=action('Reset','Effacer','close','link',resetFilters);
 reset.title='Effacer tous les filtres, y compris les filtres de colonnes';
 const filters=identified(box('pc-filters'),'FilterFields'),controls=new Map();
 const toggleFilters=action('Filters','Filtres','','outline',()=>setFilters(filters.hidden));
 toggleFilters.prepend(funnel());
 toggleFilters.setAttribute('aria-controls',filters.id);
 const siteField=node('label','pc-site');
 function setFilters(open){
  filters.hidden=!open;toggleFilters.setAttribute('aria-expanded',String(open))
 }
 setFilters(false);
 filters.onkeydown=e=>{
  if(e.key==='Escape'){e.preventDefault();setFilters(false);toggleFilters.focus()}
 };
 for(const [key,title] of choices){
  const s=identified(node('select'),key[0].toUpperCase()+key.slice(1),title);
  if(key==='site')siteField.append('Site',s);else filters.append(group(title,s));
  s.onchange=filter;controls.set(key,s)
 }
 const columnTags=identified(box(''),'ColumnTags');columnTags.hidden=true;
 const search=box('stack pc-search',box('pc-bar',box('pc-find',window.icon('scan'),query),siteField,box('pc-bar pc-commands',toggleFilters,criteria,reset)),filters,guide,feedback,columnTags);
 const scopeName=identified(node('strong','pc-scope-name'),'ScopeName'),scopeCount=node('small');
 const scopeBar=identified(box('between',window.icon('fleet'),scopeName,scopeCount,
  action('AllHosts','Revenir au parc complet','close','outline',()=>setScope(null,'',preserveOnReturn))),'Scope');
 scopeBar.setAttribute('role','status');
 const total=identified(node('div','pc-count'),'Count');
 const count=identified(node('strong','pc-count'),'Selected');count.setAttribute('aria-live','polite');
 const add=action('All','Tout sélectionner','ok','soft',()=>modify(()=>{
  for(const r of filtered)if(r.name)selected.add(r)
 }));
 add.title='Sélectionner tous les résultats, sur toutes les pages';
 const clear=action('Clear','Tout décocher','close','link',()=>modify(()=>selected.clear()));
 const push=action('List','Reprendre la sélection','list','outline',()=>transfer('list'));
 $('allNames').after(push);
 const prepare=action('Windows','Préparer Windows','windows','',()=>transfer('prepare'));
 prepare.dataset.view='Parc';prepare.dataset.command='fleet';
 const pesto=action('Pesto','Renommage par lot','edit','outline',()=>window.show('Interventions'));
 const deploy=action('Deploy','Déployer','fleet','gradient',()=>window.show('deploiement'));
 const wads=action('Wads','WADS','box','outline',()=>window.show('wads'));
 wads.dataset.view='wads';
 const hint=box('between pc-hint'),hintText=node('span');
 hint.append(hintText,action('Reveal','Retirer les filtres','','link',resetFilters));
 const prev=identified(action('Prev','','right','outline',()=>go(page-1)),'','Page précédente');
 const next=identified(action('Next','','right','outline',()=>go(page+1)),'','Page suivante');
 const number=input('Page','number','Numéro de page');number.min='1';
 number.onchange=()=>go(number.value);number.onkeydown=e=>{if(e.key==='Enter')number.blur()};
 const size=identified(node('select'),'Size','Lignes par page');
 for(const n of [25,50,100,250])size.add(new Option(n+' lignes',String(n)));size.value='50';size.onchange=()=>go(1);
 const pages=node('span'),nav=box('pc-bar pc-nav',size,prev,'Page',number,pages,next);
 const table=identified(node('table'),'Table','Postes WAPT'),thead=node('thead'),headers=node('tr'),body=node('tbody');
 const pageToggle=input('PageToggle','checkbox','Cocher ou décocher cette page');
 const toggleCell=node('th');toggleCell.scope='col';toggleCell.append(pageToggle);headers.append(toggleCell);
 function funnel(){
  const icon=window.icon('settings');
  icon.firstElementChild.setAttribute('d','M3 4H21L14 12V19L10 21V12L3 4Z');
  return icon
 }
 for(const [key,caption] of columns){
  const th=node('th');th.scope='col';
  const sort=action('',caption,'','link',()=>{order=by===key?-order:1;by=key;filter()});
  sort.setAttribute('aria-label','Trier par '+caption);
  const trigger=identified(action('','','','pc-funnel',()=>openColumn(key)),'','Filtrer la colonne '+caption);
  trigger.replaceChildren(funnel());trigger.dataset.column=key;
  trigger.setAttribute('aria-keyshortcuts','Shift+F10');th.title='Clic droit ou Maj + F10 pour filtrer cette colonne';
  const context=e=>{
   e.preventDefault();e.stopPropagation();
   if(locked()||popover.open)return;
   if(e.type==='contextmenu')trigger.focus({preventScroll:true});
   openColumn(key)
  };
  th.oncontextmenu=context;
  th.onkeydown=e=>{if(e.key==='ContextMenu'||e.shiftKey&&e.key==='F10')context(e)};
  trigger.setAttribute('aria-haspopup','dialog');trigger.setAttribute('aria-controls',popover.id);trigger.setAttribute('aria-expanded','false');
  th.append(box('pc-heading',sort,trigger));headers.append(th);headings.set(key,{th,sort,trigger,caption})
 }
 thead.append(headers);table.append(thead,body);
 const scroll=box('pc-holder',table);scroll.tabIndex=0;
 const blank=node('div','pc-blank');
 const compareBtn=action('Compare','Comparer','menu','outline',openComparison);
 const batches=action('Batches','Lots et sélections','list','outline',()=>expand(batches,panel,panel.hidden));
 const batchSummary=identified(node('strong'),'BatchSummary');batchSummary.setAttribute('aria-live','polite');
 const invert=action('Invert','Inverser les résultats','','outline',()=>modify(()=>{
  for(const r of filtered)if(r.name)toggle(r,!selected.has(r))
 }));
 function restrict(keep){
  const found=new Set(filtered);
  modify(()=>{for(const r of selected)if(found.has(r)!==keep)selected.delete(r)})
 }
 const keep=action('Keep','Restreindre au filtre','','outline',()=>restrict(true));
 const subtract=action('Subtract','Soustraire les résultats','','outline',()=>restrict(false));
 const online=action('Online','Garder les joignables','','outline',()=>modify(()=>{
  for(const r of selected)if(r.reachable!=='Joignable')selected.delete(r)
 }));
 const undo=action('Undo','Annuler la modification','rotate','link',()=>{
  if(!history.length)return;
  selected.clear();for(const r of history.pop())selected.add(r);
  anchor=null;sync()
 });
 const review=action('Review','Voir la sélection','scan','soft',()=>expand(review,reviewBox,reviewBox.hidden));
 const reviewFind=input('ReviewFind','search','Chercher dans la sélection');
 reviewFind.placeholder='Nom, site ou UUID, y compris hors filtre';
 const reviewList=identified(box(''),'ReviewList');reviewList.tabIndex=0;
 const reviewPage=node('small');
 const back=action('ReviewPrev','Précédent','','outline',()=>drawReview(reviewIndex-1));
 const more=action('ReviewNext','Suivant','','outline',()=>drawReview(reviewIndex+1));
 const reviewBox=identified(box('stack',box('pc-bar',reviewFind,reviewPage,back,more),reviewList),'ReviewBox');
 // Les références de lignes sont privées au relevé courant. Toute relecture
 // efface ensemble, historique et aperçu, même si les noms se ressemblent.
 const PREVIOUS='Sélection avant changement de vue';
 const groups=new Map(),history=[],groupBox=identified(node('details'),'Groups');
 const groupName=input('GroupName','text','Nom de l’ensemble');
 groupName.placeholder='Nom de l’ensemble';groupName.maxLength=48;
 const source=identified(node('select'),'GroupSource','Ensemble à combiner');
 const operation=identified(node('select'),'GroupOp','Opération sur les cases');
 for(const [key,label] of [['replace','Remplacer'],['add','Ajouter'],['remove','Retirer'],['common','Garder en commun'],['invert','Inverser dans le groupe']])operation.add(new Option(label,key));
 const preview=identified(node('small'),'GroupPreview');preview.setAttribute('role','status');
 const feedbackGroup=identified(node('small'),'GroupFeedback');feedbackGroup.setAttribute('role','status');
 function choicesForGroups(current=''){
  source.replaceChildren(new Option('Vue de Postes · dynamique',''));
  for(const [name,set] of groups)source.add(new Option(name+' · '+num(set.size),name));
  source.value=current;previewGroup()
 }
 function variation(){
  if(!source.value&&!feedback.hidden)return null;
  const target=source.value?groups.get(source.value):new Set(filtered.filter(r=>r.name));
  if(!target)return null;
  const result=new Set(operation.value==='replace'?[]:selected);
  if(operation.value==='common'){
   for(const r of result)if(!target.has(r))result.delete(r)
  }else for(const r of target){
   if(operation.value==='remove'||(operation.value==='invert'&&result.has(r)))result.delete(r);
   else result.add(r)
  }
  let added=0;for(const r of result)if(!selected.has(r))added++;
  return {result,added,removed:selected.size+added-result.size}
 }
 function previewGroup(){
  removeGroup.disabled=!source.value;
  const v=variation();
  applyGroup.disabled=!snapshot||!v||(!v.added&&!v.removed);
  preview.textContent=v?'Après application · '+num(v.result.size)+' cochés  (+'+num(v.added)+' / −'+num(v.removed)+')':'Ensemble indisponible'
 }
 const saveGroup=action('GroupSave','Figer les cases','list','outline',()=>{
  const name=groupName.value.trim();
  if(!name||norm(name)===norm('Sélection avant changement de vue')||groups.size>=20||[...groups.keys()].some(k=>norm(k)===norm(name))){
   feedbackGroup.textContent='Choisissez un nom distinct. Limite de 20 ensembles par relevé.';return
  }
  groups.set(name,new Set(selected));groupName.value='';choicesForGroups(name);
  feedbackGroup.textContent='Ensemble figé jusqu’à la prochaine actualisation.'
 });
 const applyGroup=action('GroupApply','Appliquer','','soft',()=>{
  const v=variation();if(!v||!snapshot)return;
  modify(()=>{selected.clear();for(const r of v.result)selected.add(r)});
  feedbackGroup.textContent='Cases mises à jour. Vous pouvez annuler cette modification.'
 });
 const removeGroup=action('GroupRemove','Oublier','trash','link',()=>{
  groups.delete(source.value);choicesForGroups();feedbackGroup.textContent='Ensemble oublié. Les cases sont conservées.'
 });
 source.onchange=operation.onchange=()=>{feedbackGroup.textContent='';previewGroup()};
 groupBox.append(node('summary','','Ensembles du relevé'),box('pc-bar',groupName,saveGroup,feedbackGroup),
   box('pc-bar',source,operation,applyGroup,removeGroup),preview);
 const metrics=identified(box(''),'Summary'),counters=new Map();
 for(const [id,title] of [['Total','Parc'],['View','Dans la vue'],['Picked','Cochés'],['Masked','Masqués'],['Eligible','Éligibles']]){
  const b=action(id,title,'','',()=>{
   if(!accessible('Postes'))return;
   const entries=counters.get(id).items;
   if(id==='Total')setScope(null,'',true);
   else if(id!=='View')setScope(entries,title+' · lot',true);
   window.show('Postes')
  });
  const n=node('strong');b.prepend(n);metrics.append(b);
  counters.set(id,{b,n,items:[]})
 }
 counters.get('Eligible').b.title='Cases cochées, identité WAPT unique et joignable. Les droits et paquets restent à contrôler.';
 function updateLot(hidden){
  const found=new Set(filtered),picked=[...selected],assessed=Array.isArray(snapshot?.eligibility)&&snapshot.eligibility.length===snapshot.hosts.length;
  // Sans relevé, aucun compte n’est connu. Un zéro ferait croire à un parc vide.
  const lists=!snapshot?{}:{Total:rows,View:filtered,Picked:picked,Masked:picked.filter(r=>!found.has(r)),
   Eligible:assessed?picked.filter(r=>snapshot.eligibility[r.index]==='ready'):null};
  for(const [id,c] of counters){
   c.items=lists[id];c.n.textContent=c.items?num(c.items.length):'—';
   c.b.disabled=!c.items?.length
  }
  const badge=$('openLotsCount'),label=num(selected.size);
  if(badge.textContent!==label){
   badge.textContent=label;
   $('openLots').classList.toggle('has-selection',selected.size>0);
   if(window.wxFeatures?.can('motion')!==false&&matchMedia('screen and (prefers-reduced-motion:no-preference)').matches){
    badge.getAnimations().forEach(a=>a.cancel());
    badge.animate?.([{transform:'scale(.88)'},{transform:'scale(1.09)',offset:.42},{transform:'none'}],{duration:195,easing:'ease-out'})
   }
  }
  $('openLots').dataset.hidden=String(hidden>0);
  $('openLots').title='Lots et vagues · '+num(selected.size)+' cochés · '+num(hidden)+' masqués';
  $('openLots').setAttribute('aria-label',$('openLots').title);
  $('lotsOrigin').textContent=snapshot?[stamp.textContent,'Relevé '+(snapshot.revision??'—'),scopeName.textContent].filter(Boolean).join(' · '):'Chargez le parc depuis Postes pour préparer un lot.';
  $('lotsWarning').textContent=[clean(snapshot?.warning),hidden?'Envoi bloqué. Cliquez sur « Cochés » pour revoir tout le lot ou réduisez-le au filtre.':''].filter(Boolean).join(' ');
  saveGroup.disabled=!snapshot;previewGroup()
 }
 const waves=identified(box(''),'Waves');
 const panel=identified(box('stack',metrics,box('between',batchSummary,undo),
  box('pc-bar',review,invert,keep,subtract,online),
  node('small','','Maj + clic sur une case étend le choix depuis la dernière case, même entre deux pages. Inverser agit sur les résultats filtrés. Les joignables sont ceux du dernier relevé WAPT.'),
  reviewBox,groupBox,waves),'BatchPanel');
 function expand(button,area,open){
  button.setAttribute('aria-controls',area.id);button.setAttribute('aria-expanded',String(open));area.hidden=!open;
  if(area===reviewBox&&open){drawReview(0);reviewFind.focus()}
 }
 function drawReview(index){
  const found=new Set(filtered),q=norm(reviewFind.value);
  const entries=[...selected].filter(r=>!q||[r.name,r.fqdn,r.uuid,r.site].some(v=>norm(v).includes(q)));
  entries.sort((a,b)=>Number(found.has(a))-Number(found.has(b))||compare(a.name,b.name));
  const last=Math.max(0,Math.ceil(entries.length/50)-1);
  reviewIndex=Math.min(last,Math.max(0,index));back.disabled=!reviewIndex;more.disabled=reviewIndex>=last;
  reviewPage.textContent=num(entries.length)+' postes · '+(reviewIndex+1)+' / '+(last+1);
  reviewList.replaceChildren(...entries.slice(reviewIndex*50,reviewIndex*50+50).map(r=>{
   const label=node('span','',[r.name,r.site,r.reachable].filter(Boolean).join(' · '));label.title=r.uuid;
   const remove=action('','Retirer','close','link',()=>modify(()=>selected.delete(r)));
   remove.setAttribute('aria-label','Retirer '+r.name);
   return box('pc-bar',label,found.has(r)?node('small','','Dans le filtre'):node('small','pc-away','Hors filtre'),remove)
  }));
  reviewList.scrollTop=0
 }
 reviewFind.oninput=()=>drawReview(0);
 const tools=box('pc-bar pc-tools',count,clear,compareBtn,prepare,pesto,wads,deploy);
 const results=box('stack pc-results',box('pc-bar',total,add,batches,nav),tools,hint,panel,scroll,blank);
 // Sans relevé, le bouton du bandeau passe dans la carte. Un seul bouton par geste.
 const absent=window.wxVide.absent('Chargez le parc pour chercher, filtrer et sélectionner des postes.',refresh,window.wxVide.demo());
 root.append(css,box('card pc-desk',banner,$('Liste'),warning,scopeBar,search,absent,results));
 // Un seul panneau pour les deux entrées. Conserver références, saisies et plan.
 let inline=false;
 window.addEventListener('wxPage',e=>{
  const dedicated=e.detail==='Lots';
  if(dedicated&&panel.parentNode!==$('lotsPanel')){
   inline=!panel.hidden;$('lotsPanel').append(panel);panel.hidden=false
  }else if(!dedicated&&panel.parentNode!==results){
   hint.after(panel);expand(batches,panel,inline)
  }
 });
 const gotoLots=action('OpenLots','Lots et vagues','right','link',()=>window.show('Lots'));
 gotoLots.dataset.view='Lots';
 batchSummary.after(gotoLots);
 window.addEventListener('wxPage',e=>gotoLots.hidden=e.detail==='Lots');
 const dialog=identified(node('dialog'),'Comparison');
 const title=identified(node('h2','','Comparer les postes'),'CompareTitle');
 const summary=identified(node('small'),'CompareSummary');
 const close=action('CompareClose','Fermer','close','outline',()=>dialog.close());
 const diff=input('Differences','checkbox','Différences seules');
 const diffLabel=node('label','check');diffLabel.append(diff,'Différences seules');
 const diffHint=node('small','','Les valeurs surlignées diffèrent de la première colonne.');
 const grid=identified(box('pc-compare-grid'),'CompareGrid');grid.tabIndex=0;
 grid.setAttribute('role','region');grid.setAttribute('aria-label','Comparaison côte à côte');
 const noDiff=node('p','pc-none','Les champs comparés sont identiques.');
 dialog.setAttribute('aria-labelledby',title.id);dialog.setAttribute('aria-describedby',summary.id);
 dialog.append(box('dialog-content stack',box('between',box('title-row',box('icon-box',window.icon('menu')),box('fill',title,summary)),close),box('between pc-diffbar',diffLabel,diffHint),grid));
 document.body.append(dialog);
 function clearComparison(){
  if(dialog.open)dialog.close();
  grid.replaceChildren();summary.textContent='';diff.checked=false;diff.onchange=null
 }
 dialog.addEventListener('close',()=>{if(!dialog.open)clearComparison()});
 function openComparison(){
  const items=[...selected];
  if(!snapshot||items.length<2||items.length>4||!items.every(r=>filtered.includes(r)))return;
  const table=identified(node('table'),'CompareTable','Données de l’inventaire WAPT');
  const top=node('thead'),heading=node('tr'),body=node('tbody');
  const header=node('th','','Champ');header.scope='col';heading.append(header);
  for(const r of items){
   const th=node('th');th.scope='col';
   const open=action('','Ouvrir la fiche','external','link',()=>{
    if(!accessible('Accueil'))return;
    dialog.close();window.wxSource.open(r.host)
   });
   open.dataset.view='Accueil';
   open.setAttribute('aria-label','Ouvrir la fiche de '+r.name);
   th.append(node('strong','',r.name),open);heading.append(th)
  }
  top.append(heading);table.append(top,body);
  table.style.minWidth=(145+items.length*173)+'px';
  const lines=[];
  for(const [k,caption] of columns.slice(1)){
   const values=items.map(r=>r.display[k]),changed=values.some(v=>v!==values[0]);
   const tr=node('tr',(changed?'pc-different ':'')+'pc-'+k);tr.dataset.field=k;
   const label=node('th','',caption);label.scope='row';tr.append(label);
   if(changed)label.setAttribute('aria-label',caption+' · écart');
   for(const v of values){
    const text=k==='status'||k==='audit'?(v==='ERROR'?'Erreur':v==='TO-UPGRADE'?'Mise à jour':v):v;
    const delta=v!==values[0],td=node('td',(delta?'pc-delta ':'')+(v?'':'pc-missing'),text||'Non renseigné');
    if(delta)td.setAttribute('aria-label',(text||'Non renseigné')+' · différent de la première colonne');
    tr.append(td)
   }
   body.append(tr);lines.push({tr,changed})
  }
  const n=lines.filter(x=>x.changed).length;
  summary.textContent=items.length+' postes · '+n+' champ'+(n>1?'s':'')+' différent'+(n>1?'s':'')+' sur '+lines.length+' · Inventaire WAPT';
  diff.checked=false;noDiff.hidden=true;
  diff.onchange=()=>{
   for(const {tr,changed} of lines)tr.hidden=diff.checked&&!changed;
   noDiff.hidden=!diff.checked||!!n;grid.scrollTop=0
  };
  grid.replaceChildren(table,noDiff);dialog.showModal();grid.scrollTop=grid.scrollLeft=0;diff.focus()
 }
 let snapshot=null,rows=[],filtered=[],visible=[],page=1,by='name',order=1,focusRows=null;
 const scopeRows=()=>focusRows||rows;
 let uuidFilter='';
 const uuidHeading=node('th','','Contrôle UUID');uuidHeading.scope='col';
 const uuidScope=reason=>'Qualité du parc · '+wxUuid.labels[reason];
 function showWarning(){if(snapshot)wxUuid.banner(warning,snapshot,'postes',uuidFilter)}
 let preserveOnReturn=false;
 function setScope(subset,label,preserve=false,reason=''){
  uuidFilter=reason;closedGroup=null;showWarning();
  preserveOnReturn=!!subset&&preserve;
  clearColumns();clearComparison();setGuide(false);
  if(!preserve){
   if(selected.size){
    const key=PREVIOUS;
    groups.set(key,new Set(selected));choicesForGroups(key);
    feedbackGroup.textContent='La sélection précédente reste disponible ici. Utilisez Remplacer puis Appliquer pour la retrouver.';
    groupBox.open=true
   }
   resetSelection()
  }
  focusRows=subset;
  scopeBar.hidden=!subset;scopeName.textContent=subset?(clean(label)||'Groupe du tableau de bord'):'';
  scopeCount.textContent=subset?num(subset.length)+' sur '+num(rows.length)+' postes':'';
  query.value='';for(const s of controls.values())s.value='';
  by=columns.find(([k])=>!hiddenColumns.has(k))[0];order=1;updateChoices();
  if(subset?.length&&/^Sites? (?:métier )?· /i.test(label)&&controls.get('site').options.length===2)controls.get('site').selectedIndex=1;
  filter()
 }
 // Un groupe tient aux fiches du relevé précédent. Pour le rouvrir, ne retenir
 // que les UUID sûrs. Une identité absente ou partagée viserait un autre poste.
 let closedGroup=null;
 const REOPENED=' · groupe rouvert';
 function remember(){
  const label=scopeName.textContent;
  return {label:label.endsWith(REOPENED)?label.slice(0,-REOPENED.length):label,hosts:wxUuid.trace(snapshot,focusRows.map(r=>r.host))}
 }
 function reopen(){
  if(!closedGroup||!snapshot)return;
  const {label,hosts}=closedGroup,refs=new Set(wxUuid.follow(hosts,snapshot).map(t=>t.host)),total=hosts.length;
  const found=rows.filter(r=>refs.has(r.host)),count=num(found.length)+' sur '+num(total);
  if(!found.length)return window.wxNotice?.('Aucun poste de ce groupe retrouvé dans le nouveau relevé.','warn');
  // Des cases déjà remises à la demande du technicien restent cochées.
  setScope(found,label+REOPENED,selected.size>0);
  window.wxNotice?.('Groupe rouvert avec les mêmes postes et leurs valeurs actuelles. '+count+' retrouvés.',found.length===total?'ok':'warn')
 }
 // Une liste vide a plusieurs causes. Chacune se dit et propose son geste.
 function vacancy(){
  const whole={label:'Revenir au parc complet',image:'fleet',run:()=>setScope(null,'',preserveOnReturn)};
  if(!rows.length)return window.wxVide.none();
  if(focusRows&&!focusRows.length){
   if(uuidFilter)return {title:'Aucune fiche concernée',text:'Le dernier relevé ne signale plus ce défaut d’UUID.',image:'ok',actions:[whole]};
   if(closedGroup)return {title:'Groupe fermé après l’actualisation',image:'fleet',
    text:'Le relevé a changé. '+(closedGroup.hosts.some(t=>!t.reason)?'Rouvrez le même groupe de postes ou recalculez-le depuis la vue d’origine.':'Aucun poste de ce groupe n’a d’UUID sûr. Recalculez-le depuis la vue d’origine.'),
    actions:[closedGroup.hosts.some(t=>!t.reason)&&{label:'Rouvrir le groupe',image:'fleet',main:true,run:reopen},whole]};
   return {title:'Groupe vide',text:'Aucun poste dans ce groupe.',image:'fleet',actions:[whole]}
  }
  const clear={label:'Effacer les filtres',image:'close',main:true,run(){resetFilters();query.focus()}};
  if(!feedback.hidden)return {title:'Recherche à corriger',text:feedback.textContent,image:'scan',actions:[clear]};
  const total=scopeRows().length;
  return {title:'Aucun poste ne correspond aux filtres',image:'scan',
   text:num(total)+(total>1?' postes sont masqués':' poste est masqué')+' par la recherche ou les filtres.',actions:[clear,focusRows&&whole]}
 }
 const parts=({rules,join})=>rules[0]?.op==='is'?{values:new Set(rules.map(r=>r.value))}:{rules,join};
 window.wxPostes={
  reach,
  // Postes cochés, visibles ou non. Sans relevé, il n’y a rien à compter.
  checked:()=>snapshot?selected.size:null,
  // Ce qu’une actualisation va effacer : les cases et le groupe ouvert, ou celui qu’elle a déjà fermé.
  marks:()=>snapshot&&{checked:wxUuid.trace(snapshot,[...selected].map(r=>r.host)),group:closedGroup||(focusRows?.length&&!uuidFilter?remember():null)},
  // Coche ces fiches du relevé affiché, à la demande de l’utilisateur. Rend le nombre de cases ajoutées.
  recheck(hosts){
   if(!snapshot||!Array.isArray(hosts)||locked())return 0;
   const wanted=new Set(hosts),list=rows.filter(r=>r.name&&wanted.has(r.host)&&!selected.has(r));
   // Un groupe fermé masque ces postes. Revenir au parc complet garde alors les cases.
   if(focusRows)preserveOnReturn=true;
   if(list.length)modify(()=>{for(const r of list)selected.add(r)});
   return list.length
  },
  // Vue à retrouver au prochain lancement. Ni les cases cochées, ni un groupe ouvert.
  view(){
   if(!snapshot||focusRows)return null;
   const first=visible.findIndex(({tr})=>tr.offsetTop+tr.offsetHeight>scroll.scrollTop+thead.offsetHeight);
   return {query:query.value,fields:Object.fromEntries([...controls].filter(([,s])=>s.value).map(([k,s])=>[k,s.value])),
    columns:[...columnFilters].map(([key,{values,rules,join}])=>values?{key,join:'or',rules:[...values].map(value=>({op:'is',value}))}:{key,join,rules}),
    sort:{key:by,order},row:(page-1)*Number(size.value)+Math.max(0,first)}
  },
  // Cette vue en toutes lettres, avant même qu’un parc soit chargé.
  describe:({query,fields,columns=[],sort={}})=>[query&&'« '+query+' »',
   ...choices.filter(([k])=>fields[k]).map(([k,title])=>title+' : '+(fields[k]==='—'?'Non renseigné':displayCell(k,fields[k]))),
   ...columns.filter(c=>headings.has(c.key)).map(c=>headings.get(c.key).caption+' : '+columnFilter(c.key,parts(c)).label),
   headings.has(sort.key)&&(sort.key!=='name'||sort.order<0)&&'tri par '+headings.get(sort.key).caption+(sort.order<0?', décroissant':'')].filter(Boolean),
  restore({query:text,fields,columns=[],sort={},row=0}){
   if(!snapshot)return;
   clearColumns();query.value=text;updateChoices(fields);
   for(const c of columns)if(headings.has(c.key))editFilter(c.key,columnFilter(c.key,parts(c)));
   if(headings.has(sort.key)){by=sort.key;order=sort.order}
   const per=Number(size.value);
   filter();go(Math.floor(row/per)+1);
   scroll.scrollTop=(visible[row%per]?.tr.offsetTop||0)-thead.offsetHeight
  },
  batchInfo(){
   const indices=filtered.filter(r=>selected.has(r)).map(r=>r.index);
   return {revision:snapshot?.revision,indices:indices.length===selected.size?indices:[]}
  },
  useBatch(indices,revision,strict=false){
   if(!snapshot||!Number.isSafeInteger(revision)||snapshot.revision!==revision||
     !Array.isArray(indices)||!indices.length||indices.length>filtered.length||new Set(indices).size!==indices.length)return false;
   const allowed=new Map(filtered.filter(r=>r.name).map(r=>[r.index,r]));
   for(const r of selected)if(!allowed.has(r.index))return false;
   for(const i of indices)if(!allowed.has(i))return false;
   if(strict){
    const wanted=new Set(indices);
    let offset=0;
    for(const i of allowed.keys())if(wanted.has(i)&&i!==indices[offset++])return false
   }
   modify(()=>{selected.clear();for(const i of indices)selected.add(allowed.get(i))});
   return true
  },
  selected(){
   const group=filtered.filter(r=>selected.has(r));
   return snapshot&&group.length===selected.size?group.map(r=>r.host):[]
  },
  focusUuid(data,reason){
   if(data!==snapshot||!snapshot||!Object.hasOwn(wxUuid.labels,reason))return false;
   const targets=wxUuid.audit(data)[reason];
   return !!targets.length&&this.focus(targets,uuidScope(reason),false,reason)
  },
  // Ouvrir Postes sur une recherche écrite, comme si elle venait d’être saisie. Aucun poste
  // n’est coché. Une sélection en cours reste rappelable dans Lots et sélections.
  open(text=''){
   if(!snapshot||locked())return false;
   if(!accessible('Postes'))return 'denied';
   setScope(null);query.value=clean(text);filter();
   window.show('Postes');return true
  },
  focus(hosts,label,asLot=false,reason=''){
   if(!snapshot||!Array.isArray(hosts)||locked())return false;
   const destination=asLot?'Lots':'Postes';
   // Refus déjà expliqué. Une valeur vraie évite que l’appelant accuse le relevé.
   if(!accessible(destination))return 'denied';
   const refs=new Set(hosts),subset=rows.filter(r=>refs.has(r.host));
   if(new Set(subset.map(r=>r.host)).size!==refs.size)return false;
   if(asLot&&(!subset.length||!subset.some(r=>r.name)))return false;
   setScope(subset,label,false,reason);
   if(asLot){preserveOnReturn=true;add.click()}
   window.show(destination);return true
  }
 };
 // Identité locale à la réponse. Deux fiches de même nom restent distinctes.
 const selected=new Set();
 let anchor=null,reviewIndex=0;
 function resetSelection(){
  selected.clear();history.length=0;anchor=null;reviewIndex=0;
  if(document.body.dataset.page==='Lots')inline=false;
  reviewList.replaceChildren();reviewFind.value=reviewPage.textContent='';
  expand(review,reviewBox,false);expand(batches,panel,document.body.dataset.page==='Lots')
 }
 window.addEventListener('wxAutoRefresh',e=>{
  if(selected.size){
   e.preventDefault();e.detail.reason='Des postes sont cochés.';
   e.detail.mark=[...selected].map(r=>r.index).join()
  }
  // Un relevé déjà prêt peut aussi attendre ce qui ne se retrouve pas après lui.
  if(!e.detail.ready)return;
  const kept=[...groups.keys()].filter(name=>name!==PREVIOUS);
  if(kept.length){
   e.preventDefault();e.detail.reason='Des sélections nommées seraient perdues.';e.detail.mark=kept.join('\n')
  }
  if(focusRows?.length&&!uuidFilter&&['Postes','Lots'].includes(document.body.dataset.page)){
   e.preventDefault();e.detail.reason='Un groupe de postes est ouvert.';e.detail.mark=scopeName.textContent+' '+focusRows.length
  }
 });
 function modify(change,start=null){
  const before=new Set(selected);
  change();anchor=start;
  if(before.size!==selected.size||[...before].some(r=>!selected.has(r))){
   history.push(before);if(history.length>20)history.shift()
  }
  sync()
 }
 function toggle(r,checked){
  if(!r.name)return;
  if(checked)selected.add(r);else selected.delete(r)
 }
 // Une seule case visible pilote le bandeau. Un lot ne doit jamais laisser
 // une ancienne cible sélectionnée automatiquement pour une action unitaire.
 let lastSingle=null;
 function followSelection(hidden){
  const single=selected.size===1&&!hidden?[...selected][0]:null;
  if(single===lastSingle)return;
  lastSingle=single;window.wxSource?.selectTarget?.(single?.host||null)
 }
 window.wxGetSelection=()=>window.wxPostes.selected().map(host=>({uuid:host.uuid,name:host.name,fqdn:host.fqdn}));
 const valueOf=(r,key)=>r[key]||'—';
 function reach(v){
  const s=norm(v);
  if(/^(true|1|yes|ok|reachable|connected|online|oui|joignable|en ligne)$/.test(s))return 'Joignable';
  if(/^(false|0|no|ko|disconnected|unreachable|offline|non|injoignable|hors ligne)$/.test(s))return 'Hors ligne';
  return ''
 }
 function normalize(host){
  const r={host};
  for(const [k] of columns)r[k]=clean(host[k]);
  r.adsite=r.site;r.site=clean(host.businessSite??host.site);
  r.name=r.name||r.fqdn;r.reachable=reach(host.reachable);
  r.status=r.status.toUpperCase();r.audit=r.audit.toUpperCase();
  r.full=norm(r.fqdn).replace(/\.$/,'');r.short=norm(r.name).split('.')[0];
  r.query=norm(columns.map(([key])=>r[key]).join(' '));
  r.display={};r.terms={};
  for(const [key] of columns)r.display[key]=r[key];
  for(const k of ['contact','inventory']){
   const s=r[k].replace(/^(\d\d)\/(\d\d)\/(\d{4})/,'$3-$2-$1');
   const ms=/^\d{10}(?:\d{3})?$/.test(s)?Number(s)*(s.length===10?1000:1):Date.parse(s);
   r[k]=Number.isFinite(ms)&&Math.abs(ms)<=8640000000000000?ms:null;
   if(r[k]!==null)r.display[k]=dateSeconds.format(ms)
  }
  for(const [key] of columns)r.terms[key]=norm(r.display[key]);
  return r
 }
 function load(data){
  if(!Array.isArray(data?.hosts))return;
 // Un relevé qui arrive seul garde la page consultée et sa hauteur.
  const previous=selected.size,place=page,top=scroll.scrollTop;
  if(focusRows?.length&&!uuidFilter&&snapshot)closedGroup=remember();
  snapshot=data;rows=data.hosts.flatMap((h,index)=>h&&typeof h==='object'?[Object.assign(normalize(h),{index})]:[]);
  closeColumn();resetSelection();resetGroups();clearComparison();setGuide(false);
  if(uuidFilter){
   // La règle, et non les anciennes références, se réapplique après correction.
   const report=wxUuid.audit(data);
   focusRows=rows.filter(r=>uuidFilter==='all'?report.reasons.has(r.host):report.reasons.get(r.host)===uuidFilter);
   scopeName.textContent=uuidScope(uuidFilter);
   scopeCount.textContent=focusRows.length?num(focusRows.length)+' sur '+num(rows.length)+' postes':'Aucune fiche concernée sur le dernier relevé'
  }else if(focusRows){
   // Un transfert de fiches ne contient pas forcément tous les postes du site.
   // Le recalculer depuis le seul code pourrait élargir le lot.
   focusRows=[];preserveOnReturn=false;
   scopeName.textContent=(closedGroup?.label||'Groupe')+' · fermé après l’actualisation';
   scopeCount.textContent='0 sur '+num(rows.length)+' postes'
  }
  stamp.textContent=[clean(data.server),clean(data.user),clean(data.stamp)].filter(Boolean).join(' · ');
  refresh.lastElementChild.textContent='Actualiser';banner.append(refresh);absent.hidden=true;
  showWarning();
  search.hidden=results.hidden=false;
  updateChoices();filter();if(place>1)go(place);scroll.scrollTop=top;
  if(previous){count.textContent='Sélection effacée après actualisation';tools.hidden=false}
 }
 function updateChoices(wanted){
  for(const [key,s] of controls){
   const current=wanted?wanted[key]||'':s.value,buckets=new Set(scopeRows().map(r=>valueOf(r,key)));
   s.replaceChildren(new Option('Tous',''));
   for(const v of [...buckets].sort(compare))s.add(new Option(v==='—'?'Non renseigné':v,v));
   if(current&&!buckets.has(current))s.add(new Option(current+' · absent',current));
   s.value=current
  }
 }
 function resetGroups(){
  groups.clear();groupName.value=feedbackGroup.textContent='';operation.value='replace';groupBox.open=false;choicesForGroups()
 }
 function forget(){
  clearColumns();hiddenColumns.clear();for(const {th} of headings.values())th.hidden=false;
  clearComparison();setGuide(false);uuidFilter='';focusRows=closedGroup=null;scopeBar.hidden=true;scopeName.textContent=scopeCount.textContent='';
  feedback.hidden=true;feedback.textContent='';term.placeholder='';
  snapshot=null;rows=[];filtered=[];visible=[];resetSelection();resetGroups();by='name';order=1;
  query.value='';size.value='50';for(const s of controls.values())s.replaceChildren();
  stamp.textContent='Connectez-vous pour parcourir les postes visibles avec votre compte.';
  refresh.lastElementChild.textContent='Charger le parc';absent.querySelector('.actions').prepend(refresh);absent.hidden=false;
  setFilters(false);warning.textContent='';warning.hidden=search.hidden=results.hidden=true;
  body.replaceChildren();go(1)
 }
 function resetFilters(){
  clearColumns();query.value='';for(const s of controls.values())s.value='';
  if(!guide.hidden){term.value=mode.value='';suggest()}
  filter()
 }
 function filter(){
  anchor=null;
  const {items,error,active}=matching();
  feedback.textContent=error||'';feedback.hidden=!error;query.setAttribute('aria-invalid',String(!!error));
  filtered=items;
  reset.disabled=!query.value&&!active.length&&!columnFilters.size;
  reset.hidden=reset.disabled;
  const secondary=active.filter(([k])=>k!=='site');
  controls.get('site').dataset.active=String(!!controls.get('site').value);
  toggleFilters.dataset.active=String(!!secondary.length);
  toggleFilters.lastElementChild.textContent=secondary.length?'Filtres · '+secondary.length:'Filtres';
  toggleFilters.title=secondary.map(([k,v])=>controls.get(k).title+' · '+v).join(' / ')||'Unité, agent, état WAPT, système, connexion et audit';
  for(const [k,{th,sort,caption}] of headings){
   if(k===by)th.setAttribute('aria-sort',order===1?'ascending':'descending');else th.removeAttribute('aria-sort');
   sort.lastElementChild.textContent=caption+(k===by?(order===1?' ↑':' ↓'):'')
  }
  filtered.sort((a,b)=>{
   const x=a[by],y=b[by],empty=v=>v===null||v==='';
   if(empty(x)||empty(y))return Number(empty(x))-Number(empty(y));
   return order*(typeof x==='number'?x-y:compare(x,y))||compare(a.name,b.name)
  });
  go(1)
 }
 function transfer(method){
  if(!(method==='prepare'?accessible('Parc','windows'):accessible('Postes','names')))return;
  const chosen=filtered.filter(r=>selected.has(r));
  if(!snapshot||!chosen.length||chosen.length!==selected.size)return;
  window.wxSource[method](chosen.map(r=>r.name))
 }
 function sync(){
  const available=visible.filter(v=>v.r.name);
  let pageChecked=0;
  for(const {tr,cb,r} of visible){
   cb.checked=selected.has(r);tr.classList.toggle('pc-mark',cb.checked);
   if(cb.checked)pageChecked++
  }
  pageToggle.checked=available.length>0&&pageChecked===available.length;
  pageToggle.indeterminate=pageChecked>0&&pageChecked<available.length;pageToggle.disabled=!available.length;
  const n=selected.size,hidden=n-filtered.reduce((sum,r)=>sum+Number(selected.has(r)),0);
  const up=[...selected].reduce((sum,r)=>sum+Number(r.reachable==='Joignable'),0);
  batchSummary.textContent=num(n)+' sélectionnés · '+num(n-hidden)+' dans le filtre · '+num(hidden)+' hors filtre · '+num(up)+' joignables';
  updateLot(hidden);
  undo.title=history.length+' modification(s) annulable(s)';
  undo.disabled=!history.length;keep.disabled=!hidden||!feedback.hidden;subtract.disabled=n===hidden;
  invert.disabled=!filtered.some(r=>r.name);online.disabled=n===up;
  review.disabled=!n;
  if(!n){expand(review,reviewBox,false);reviewFind.value='';reviewList.replaceChildren()}
  else if(!reviewBox.hidden)drawReview(reviewIndex);
  followSelection(hidden);
  $('target').placeholder=hidden?'Sélection masquée':n>1?'Sélection multiple':'Poste cible ou nom DNS';
  tools.hidden=!n;
  for(const control of [clear,prepare,pesto,wads,deploy])control.hidden=!n;
  compareBtn.hidden=n<2||n>4;
  count.textContent=num(n)+(n>1?' sélectionnés':' sélectionné');count.dataset.count=String(n);
  compareBtn.disabled=n<2||n>4||!!hidden;
  compareBtn.title=hidden?'Affichez les postes hors filtre pour les comparer.':compareBtn.disabled?'Cochez de deux à quatre postes.':'Comparer les '+n+' postes';
  compareBtn.lastElementChild.textContent=compareBtn.disabled?'Comparer (2 à 4)':'Comparer ('+n+')';
  clear.disabled=!n;push.disabled=prepare.disabled=pesto.disabled=deploy.disabled=wads.disabled=!n||!!hidden;
  window.dispatchEvent(new Event('wxSelection'));
  add.disabled=!filtered.some(r=>r.name&&!selected.has(r));
  hint.hidden=!hidden;hintText.textContent=num(hidden)+' hors filtre. Affichez toute la sélection avant le transfert.'
 }
 pageToggle.onchange=()=>modify(()=>{for(const {r} of visible)toggle(r,pageToggle.checked)});
 function go(n){
  const per=Number(size.value),last=Math.max(1,Math.ceil(filtered.length/per));
  page=Math.min(last,Math.max(1,Math.floor(Number(n))||1));
  pages.textContent='sur '+num(last);number.max=String(last);number.value=String(page);
  prev.disabled=page===1;next.disabled=page===last;
  nav.hidden=!filtered.length;scroll.hidden=!filtered.length&&!columnFilters.size;blank.hidden=!!filtered.length;
  window.wxVide.into(blank,!filtered.length&&snapshot?vacancy():null);
  const available=scopeRows().length;
  total.replaceChildren(node('strong','',num(filtered.length)),filtered.length===available?(available===1?' poste':' postes'):' sur '+num(available)+' postes');
  total.dataset.count=String(filtered.length);
  const identities=snapshot&&wxUuid.audit(snapshot);
  if(uuidFilter)headings.get('name').th.after(uuidHeading);else uuidHeading.remove();
  const fragment=document.createDocumentFragment();visible=[];
  for(const r of filtered.slice((page-1)*per,page*per)){
   const tr=node('tr'),tick=node('td'),cb=input('','checkbox','Sélectionner '+(r.name||'Sans nom'));
   cb.disabled=!r.name;
   let extend=false;
   cb.onclick=e=>{extend=e.shiftKey};
   cb.onchange=()=>{
    const from=extend&&anchor?filtered.indexOf(anchor):-1,to=filtered.indexOf(r);
    extend=false;
    modify(()=>{
     if(from<0)toggle(r,cb.checked);
     else for(let i=Math.min(from,to);i<=Math.max(from,to);i++)toggle(filtered[i],cb.checked)
    },from<0?r:anchor)
   };
   tick.append(cb);tr.append(tick);visible.push({tr,cb,r});
   tr.onclick=e=>{if(!tick.contains(e.target)&&!e.target.closest('.pc-account')&&!locked())window.wxSource.open(r.host)};
   for(const [k] of columns){
    const c=node('td'),v=r[k];c.hidden=hiddenColumns.has(k);
    if(k==='name'){
     const b=action('',v||'Sans nom','','link',()=>{});b.title=r.fqdn||v;c.append(b)
    }else if(k==='user'&&Array.isArray(r.host.relationUsers)&&r.host.relationUsers.length){
     const b=action('',v||'Comptes','','link pc-account',()=>{
      if(!accessible('Accueil','relations'))return;
      if(window.wxSource.selectTarget(r.host)){window.show('Accueil');window.wxFiche.showUsers()}
     });
     b.title='Utilisateurs du poste · '+(v||r.name);c.append(b)
    }else if(k==='contact'||k==='inventory')c.textContent=v===null?'—':date.format(v);
    else if(k==='status'||k==='audit'){
     const cls=v==='OK'?'ok':/^(ERROR|FAILED|KO|CRITICAL)$/.test(v)?'pc-bad':/^(TO-UPGRADE|WARNING)$/.test(v)?'pc-warn':'';
     c.append(node('span','tag '+cls,v==='TO-UPGRADE'?'Mise à jour':v==='ERROR'?'Erreur':v||'—'));c.title=v
    }else{
     c.textContent=v||'—';c.title=v;
     if(k==='site'){
      c.title=[r.site,r.siteName,r.nameSite&&'Nom · '+r.nameSite,r.siteOrigin,r.siteIssue,r.ouSite&&'OU · '+r.ouSite,r.adsite&&'AD · '+r.adsite].filter(Boolean).join(' / ');
      if(r.nameSite&&r.nameSite!==r.site)c.append(node('small','',' ('+r.nameSite+')'));
      if(r.siteIssue){c.style.color='var(--wx-warn)';c.append(document.createTextNode(' ⚠'))}
     }
     if(k==='reachable'&&v==='Joignable')c.className='pc-active'
    }
    tr.append(c)
   }
   if(identities?.reasons.has(r.host)){
    const why=wxUuid.describe(identities,r.host);
    tr.dataset.uuidIssue=identities.reasons.get(r.host);
    const nameCell=tr.children[1];
    if(uuidFilter){
     const issue=node('td','pc-uuid-issue',why);
     if(r.fqdn&&norm(r.fqdn)!==norm(r.name))issue.append(node('small','',r.fqdn));
     if(r.uuid)issue.append(node('small','',r.uuid));
     nameCell.after(issue)
    }else{
     const mark=node('span','pc-uuid-issue',' ⚠');
     mark.title=why;mark.setAttribute('aria-label',why);nameCell.append(mark)
    }
   }
   window.wxActions?.bind(tr,r.host);
   fragment.append(tr)
  }
  body.replaceChildren(fragment);scroll.scrollTop=0;sync()
 }
 window.addEventListener('wxData',e=>load(e.detail));
 window.addEventListener('wxSitesChanged',({detail})=>{
  if(!snapshot||detail!==snapshot)return;
  // Sélection, groupes, historique et transferts utilisent les mêmes objets de ligne.
  for(const r of rows){
   const h=r.host;
   if(r.site!==clean(h.businessSite??h.site)||r.siteName!==clean(h.siteName)||
      r.siteTown!==clean(h.siteTown)||r.siteOrigin!==clean(h.siteOrigin)||r.siteIssue!==clean(h.siteIssue))Object.assign(r,normalize(h))
  }
  closeColumn();updateChoices();
  if(!guide.hidden)suggest();
  filter()
 });
 window.addEventListener('wxClear',forget);
 forget();root.dataset.ready='1'
})();
