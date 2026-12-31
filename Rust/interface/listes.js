;(()=>{
 'use strict';
 const root=$('Liste'),copy=$('copyList');
 if(!root||!copy||window.wxList)return;
 const actions=copy.closest('.actions'),summary=el('div'),count=el('strong'),note=el('span');
 summary.id='listMatch';summary.setAttribute('role','status');summary.setAttribute('aria-live','polite');
 summary.append(count,note);actions.before(summary);
 const open=button('Filtrer les postes','monitor','gradient',display);
 open.id='listPostes';open.setAttribute('aria-describedby',summary.id);
 actions.prepend(open);copy.classList.add('outline');
 document.head.append(el('style','',[
  '#listMatch{display:flex;align-items:baseline;gap:6px 14px;flex-wrap:wrap;min-width:0;background:var(--wx-soft);border-radius:11px;padding:12px 14px;font-size:12px;color:var(--secondary);line-height:1.55}',
  '#listMatch strong{font-size:13px;font-variant-numeric:tabular-nums;color:var(--wx-accent)}',
  '#listMatch[data-warn=true] strong{color:var(--wx-warn)}',
  '#Liste .list-box .actions{gap:8px;flex-wrap:wrap}#Liste .list-options>div{display:grid;gap:1px}#Liste .list-options small{font:11.5px Consolas,monospace;color:var(--secondary);padding-left:23px}',
  '#listRejects{border:1px solid var(--line);border-radius:11px;padding:8px 12px;font-size:12.5px;min-width:0}#listRejects[aria-busy=true]{opacity:.55}#listRejects summary{cursor:pointer;font-weight:600;color:var(--wx-warn,#83470c)}',
  '#listRejects ol{list-style:none;margin:8px 0 0;padding:0;max-height:min(30vh,210px);overflow:auto;scrollbar-width:thin}#listRejects li{display:grid;grid-template-columns:82px minmax(90px,30%) minmax(0,1fr);gap:4px 12px;align-items:baseline;padding:3px 0;border-top:1px solid var(--line)}',
  '#listRejects li>*{min-width:0;overflow-wrap:anywhere}#listRejects li button{min-height:22px;padding:0;justify-content:start;font-size:12px}#listRejects code{font:12px Consolas,monospace;color:var(--ink)}#listRejects .actions{margin-top:8px;color:var(--secondary);font-size:12px}',
  '@media(max-width:620px){#listRejects li{grid-template-columns:74px minmax(0,1fr)}#listRejects li span{grid-column:2}}'
 ].join('\n')));
 // Chaque case montre ce qu’elle change. Le bilan se recalcule dès qu’on la touche.
 for(const [id,text] of [['detect','Excel : la colonne des noms'],['dedupe','PC01, pc01 → PC01'],['short','pc01.exemple.fr → pc01'],['upper','pc01 → PC01'],['sort','PC02, PC01 → PC01, PC02']]){
  const choice=$(id),label=choice.closest('label'),sample=el('small','',text),group=el('div');
  sample.id=id+'Sample';choice.setAttribute('aria-describedby',sample.id);label.before(group);group.append(label,sample)
 }
 const fmt=n=>n.toLocaleString('fr-FR'),raw=$('raw');
 // Rust dit pourquoi chaque entrée est refusée et à quelle ligne. La source se corrige donc sans deviner.
 const refused=el('details'),heading=el('summary'),lines=el('ol'),rest=el('span');let rejects=[];
 refused.id='listRejects';refused.hidden=true;refused.open=true;
 refused.append(heading,lines,node(rest,button('Copier les rejets','copy','link',()=>{
  if(!locked())send('Copy',{text:[['Ligne','Entrée','Motif'],...rejects.map(r=>[r.line,r.text,r.why])].map(r=>r.join('\t')).join('\r\n')})
 })));
 root.querySelector('.counts').after(refused);
 function node(...children){const n=el('div','actions');n.append(...children);return n}
 // Montre l’entrée dans la source, sans la modifier.
 function goto({line}){
  const all=raw.value.split('\n'),start=all.slice(0,line-1).reduce((n,s)=>n+s.length+1,0);
  if(line>all.length)return;
  raw.focus();raw.setSelectionRange(start,start+all[line-1].length);
  raw.scrollTop=Math.max(0,(line-3)*(parseFloat(getComputedStyle(raw).lineHeight)||18))
 }
 function refusals(data){
  // Pendant la frappe, l’ancien détail reste en place, grisé : la page ne saute pas à chaque touche.
  if(data&&data.invalid===undefined&&!data.refused&&raw.value.trim()){refused.setAttribute('aria-busy','true');return}
  refused.removeAttribute('aria-busy');
  rejects=Array.isArray(data?.rejects)?data.rejects:[];
  const total=Number(data?.invalid)||0,left=total-rejects.length;
  refused.hidden=!total;heading.textContent=fmt(total)+(total>1?' entrées refusées':' entrée refusée');
  lines.replaceChildren(...rejects.map(r=>{
   const item=el('li'),jump=button('Ligne '+fmt(r.line),'','link',()=>goto(r)),text=el('code','',r.text);
   jump.title='Montrer cette ligne dans la source';item.append(jump,text,el('span','',r.why));return item
  }));
  rest.textContent=left>0?'Et '+fmt(left)+(left>1?' autres.':' autre.'):''
 }
 // problem : pourquoi rien n’est utilisable, en titre et en phrase.
 let current=null,index=null,found=[],problem=null;
 function render(){
  found=[];open.disabled=true;summary.dataset.warn='false';open.title='Afficher uniquement les postes trouvés, sans les cocher.';
  const names=current?.value;
  if(!names){
   [count.textContent,note.textContent]=problem||['Correspondances WAPT','Collez ou importez une liste de noms de postes.'];
   summary.dataset.warn=String(!!problem);return
  }
  if(!index){
   count.textContent='Parc à charger';note.textContent='« Filtrer les postes » ouvre la connexion WAPT pour retrouver les fiches de la liste.';
   open.disabled=false;return
  }
  // Travailler sur le filtre validé par Rust, après détection de la colonne,
  // conversion des noms courts et suppression éventuelle des doublons.
  const result=window.wxMatch.report(index,['computer_name'],names.split('|').map(s=>[s]));
  found=result.hosts;
  const n=found.length,{ambiguous,unmatched,duplicates}=result;
  const parts=[fmt(ambiguous)+(ambiguous>1?' noms ambigus':' nom ambigu'),fmt(unmatched)+' sans correspondance'];
  if(duplicates)parts.push(fmt(duplicates)+(duplicates>1?' correspondances répétées':' correspondance répétée'));
  parts.push(n?'Toutes les pages, sans sélection automatique.':'Vérifiez les noms et le périmètre du compte WAPT.');
  summary.dataset.warn=String(!n||ambiguous>0||unmatched>0);
  count.textContent=fmt(n)+(n>1?' postes trouvés':' poste trouvé');
  note.textContent=parts.join(' · ');
  open.disabled=!n;
  if(!n)open.title='Aucun poste identifié de façon unique.'
 }
 function display(){
  if(locked()||open.disabled||!current)return;
  const request=current;
  function showMatches(){
   if(request!==current||root.hidden||$('result').value!==request.value)return;
   if(!found.length){notice('Aucune fiche WAPT unique ne correspond à la liste.','warn');return}
   if(!window.wxPostes?.focus(found,'Noms importés · '+fmt(found.length)+(found.length>1?' postes':' poste')))
    notice('Le parc a changé. Actualisez le parc avant de réessayer.','warn')
  }
  // La saisie et la copie doivent continuer à fonctionner hors connexion.
  // Seul le clic demande la lecture initiale du parc si elle manque.
  if(index)showMatches();else window.wxSource.hosts(showMatches)
 }
 function changed(data,all=data){
  current=data?.count>0&&typeof data.value==='string'&&data.value?{value:data.value}:null;
  problem=all?.refused?['Liste non lue',all.refused]:all?.invalid>0?['Aucun nom valable','Corrigez les entrées refusées.']:null;
  refusals(all);render()
 }
 window.wxList={changed};
 window.addEventListener('wxData',e=>{index=Array.isArray(e.detail?.hosts)?window.wxMatch.index(e.detail.hosts):null;render()});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{index=null;changed(null)});
 changed(null)
})();
