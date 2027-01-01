;(()=>{
 'use strict';
 // Seuil d’un widget : un nombre, une part de l’effectif ou une hausse depuis le relevé précédent, pour tout
 // le périmètre ou pour chaque site ou service. Une donnée absente ne franchit rien et ne vaut pas zéro.
 const {number,plural}=window.wxFormat;
 const can=()=>window.wxFeatures?.can('Supervision')!==false&&window.wxFeatures?.can('alertRules')!==false;
 const KINDS={count:'Un nombre',percent:'Une part de l’effectif',delta:'Une hausse en nombre',growth:'Une hausse en pourcentage'};
 const BY={all:'Ensemble du widget',site:'Chaque site métier',service:'Chaque service'};
 const UNIT={count:'',percent:' %',delta:'',growth:' %'},MAX={count:1e7,percent:100,delta:1e7,growth:1000};
 const ruleOf=w=>({kind:w.rule?.kind||'count',by:w.rule?.by||'all'});
 const differs=(a,b)=>Math.abs(a-b)*5>Math.max(a,b);
 function formula(w){
  const {kind,by}=ruleOf(w),n='≥ '+number(w.threshold)+UNIT[kind],each={all:'',site:' de chaque site',service:' de chaque service'}[by];
  if(kind==='percent')return n+(by==='all'?' de l’effectif':' de l’effectif'+each);
  if(kind==='count')return n+(by==='all'?'':by==='site'?' par site':' par service');
  return 'hausse '+n+(by==='all'?'':by==='site'?', site par site':', service par service')+(by==='all'?'':',')+' depuis le relevé précédent'
 }
 // Une ligne : ce qui est mesuré, à partir de combien de postes le seuil est atteint, et ce qui manque.
 function line(kind,threshold,group,now,past,reason){
  const out={group,value:now.value,total:now.total,before:past?.value??null,limit:null,known:false,on:false,why:''};
  if(now.value===null)out.why='Donnée absente.';
  else if(kind==='count')out.limit=threshold;
  else if(kind==='percent'){
   if(!now.total)out.why='Effectif inconnu.';else out.limit=Math.ceil(threshold*now.total/100-1e-9)
  }else if(!past||past.value===null||past.value===undefined)out.why=reason||'Aucun relevé précédent à comparer.';
  else if(now.total!==null&&past.total!==null&&past.total!==undefined&&differs(now.total,past.total))out.why='Périmètre différent : '+plural(past.total,'poste')+', puis '+number(now.total)+'.';
  else if(kind==='delta')out.limit=past.value+threshold;
  else if(!past.value)out.why='Aucun poste au relevé précédent : pas de pourcentage.';
  else out.limit=Math.ceil(past.value*(100+threshold)/100-1e-9);
  out.known=!out.why;out.on=out.known&&now.value>=out.limit;return out
 }
 // now et past : {value,total,parts?}. `parts` associe un site ou un service à ses propres nombres.
 function judge(w,now,past=null){
  if(w.threshold===null||w.threshold===undefined)return {alert:false,known:false,lines:[],text:'',why:''};
  const {kind,by}=ruleOf(w),text=formula(w),reason=past?.why||'';
  if(w.rule&&!can())return {alert:false,known:false,lines:[],text,why:'Seuils avancés désactivés dans les réglages.'};
  let lines;
  if(by==='all')lines=[line(kind,w.threshold,'',now,past&&!reason?past:null,reason)];
  else if(!now.parts)return {alert:false,known:false,lines:[],text,why:'Cet indicateur ne donne pas ses postes '+(by==='site'?'par site.':'par service.')};
  else lines=[...now.parts].map(([key,p])=>line(kind,w.threshold,p.title||key||'Non renseigné',p,past&&!reason?past.parts?.get(key)||null:null,reason||(past&&!past.parts?'Le résumé gardé n’a pas ce détail.':'Absent du relevé précédent.')));
  const on=lines.filter(l=>l.on).sort((a,b)=>b.value-a.value),known=lines.some(l=>l.known);
  return {alert:!!on.length,known,lines,on,text,why:known?'':lines[0]?.why||'Aucun poste.'}
 }
 const said=l=>number(l.value)+(l.total?' sur '+number(l.total):'')+' · seuil '+(l.limit===null?'–':number(l.limit))+(l.before===null?'':' · '+number(l.before)+' avant');
 const names=v=>{const all=(v.on||[]).map(l=>l.group).filter(Boolean);return all.length>3?all.slice(0,2).join(', ')+' et '+(all.length-2)+' autres':all.join(', ')};

 // --- Franchissements. Le premier état connu sert de référence. Une mesure absente garde le dernier état.
 let state={},last=new Map(),journal=[],fresh=[],due=0,seen=null;
 function observe(){
  due=0;
  const list=window.wxSupervision?.alerts?.();
  if(!list||!window.wxSource.current())return;
  const snap=window.wxSource.current();
  const rules=list.map(l=>({id:l.id,value:1,operator:'>=',line:l}));
  const got=window.wxResume.thresholds(rules,{read:r=>r.line.known?Number(r.line.on):null,state,now:Date.now()});
  state={...state,...got.state};
  const had=fresh.length;if(snap!==seen){fresh=[];seen=snap}
  const crossed=got.crossed.map(({rule:{line:l},on})=>({id:l.id,on,title:l.title,board:l.board,group:l.group,text:l.text,before:last.get(l.id)??null,value:l.value,limit:l.limit,at:l.at,open:l.open}));
  for(const l of list)if(l.known)last.set(l.id,l.value);
  if(!crossed.length){if(had&&!fresh.length)window.wxSupervision.refresh();return}
  fresh.push(...crossed);journal=[...crossed,...journal].slice(0,200);
  window.wxSupervision.refresh();
  window.dispatchEvent(new CustomEvent('wxCrossed',{detail:crossed}))
 }
 const later=()=>{if(!due)due=setTimeout(observe,0)};
 for(const name of ['wxData','wxReport','wxAdSupervision','wxJours','wxExtended','wxLogiciels','wxIndicators','wxFleetRead'])window.addEventListener(name,later);
 bridge?.addEventListener('message',({data:r})=>{if(r?.action==='RefreshAdMetrics')later()});
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>{state={};last.clear();journal=[];fresh=[];seen=null});
 const hour=at=>new Date(at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 const label=c=>c.title+(c.group?' · '+c.group:'');

 function open(){
  const dialog=el('dialog','sv-modal sv-inspector'),panel=el('div','dialog-content stack'),head=el('div','sv-head');
  dialog.setAttribute('aria-label','Seuils franchis pendant la session');
  head.append(el('h2','','Seuils franchis pendant la session'),button('Fermer','close','soft',()=>dialog.close()));
  const grid=window.wxTableau.list({label:'Seuils franchis pendant la session',rows:journal,columns:[
   {key:'at',title:'Heure',pinned:true,value:c=>c.at,text:c=>new Date(c.at).toLocaleString('fr-FR').replace(',','').slice(0,16)},
   {key:'title',title:'Indicateur',value:label,text:label},{key:'board',title:'Tableau',value:c=>c.board,text:c=>c.board},
   {key:'on',title:'Passage',value:c=>c.on?'Seuil atteint':'Repassé sous le seuil',text:c=>c.on?'Seuil atteint':'Repassé sous le seuil'},
   {key:'before',title:'Avant',type:'number',value:c=>c.before,text:c=>c.before===null?'–':number(c.before)},
   {key:'value',title:'Après',type:'number',value:c=>c.value,text:c=>number(c.value)},
   {key:'limit',title:'Seuil',type:'number',value:c=>c.limit,text:c=>c.limit===null?'–':number(c.limit)},{key:'text',title:'Règle',value:c=>c.text,text:c=>c.text}
  ],empty:()=>'Aucun seuil franchi depuis la connexion.'});
  panel.append(head,el('small','sv-scope','Le premier relevé sert de référence. Ce journal se vide à la fermeture de la session.'),grid.root);
  dialog.append(panel);dialog.onclose=()=>dialog.remove();document.body.append(dialog);dialog.showModal()
 }
 // Seulement ce qui vient de basculer au dernier relevé. Un seuil resté atteint ne revient pas.
 function band(){
  if(!can()||!journal.length)return null;
  const now=fresh.filter(c=>c.on),back=fresh.filter(c=>!c.on),n=el('div','sv-band');n.id='svCrossed';
  if(now.length||back.length){
   n.dataset.tone=now.length?'bad':'ok';n.append(icon(now.length?'alert':'ok'),el('strong','',now.length?plural(now.length,'seuil vient d’être atteint','seuils viennent d’être atteints'):'Retour sous le seuil'));
   for(const c of [...now,...back].slice(0,6)){
    const text=label(c)+' : '+number(c.value)+(c.on?', seuil '+number(c.limit):', sous le seuil')+' · '+hour(c.at),b=button(text,'','link',()=>{if(!locked())c.open()});
    b.type='button';b.title=[c.text,c.before===null?'':'Avant : '+number(c.before),'Ouvrir le détail'].filter(Boolean).join(' · ');n.append(b)
   }
   if(fresh.length>6)n.append(el('span','','et '+(fresh.length-6)+' autres'))
  }else n.append(icon('history'),el('span','','Aucun nouveau seuil franchi au dernier relevé.'));
  const j=button('Journal · '+number(journal.length),'history','link',open);j.type='button';j.id='svJournal';n.append(j);return n
 }
 window.wxSeuilsWidgets=Object.freeze({KINDS,BY,MAX,ruleOf,formula,judge,said,names,can,band,journal:()=>journal.slice(),open})
})();
