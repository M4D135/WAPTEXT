;(()=>{
 'use strict';
 // « Seuils du parc » : chaque seuil, son effet et le nombre de postes concernés avant d’appliquer.
 const S=window.wxSeuils,F=window.wxFormat,A=window.wxAnalyses,P=window.wxParc,B=S.bounds;
 const can=key=>window.wxFeatures?.can(key)!==false;
 const card=el('section','card'),about=el('div','fill'),origin=el('small'),rows=el('div','sl-rows'),bar=el('div','actions');
 card.id='wxSeuils';card.setAttribute('aria-labelledby','wxSeuilsTitle');
 const title=el('h2','','Seuils du parc');title.id='wxSeuilsTitle';
 about.append(title,el('small','','Un seul réglage pour les listes de Postes, le Tableau de bord, Supervision, les analyses et la fiche d’un poste.'),origin);
 const fields={},counts={};
 const number=(key,name,unit)=>{
  const n=el('input'),box=el('label','row small');[n.min,n.max]=B[key];n.type='number';n.step='1';n.required=true;n.dataset.seuil=key;
  n.setAttribute('aria-label',name);n.oninput=draw;fields[key]=n;box.append(n,unit);return box
 };
 const agent=el('select');agent.dataset.seuil='agentParts';agent.setAttribute('aria-label','Écart de version qui compte comme un retard');agent.onchange=draw;fields.agentParts=agent;
 for(const [value,text] of [[4,'Tout écart, même 2.6.1.17705 face à 2.6.1.17765'],[3,'Une version corrective, 2.6.0 face à 2.6.1'],[2,'Une version mineure, 2.5 face à 2.6']])agent.add(new Option(text,String(value)));
 function row(id,name,controls,effect){
  const line=el('div','sl-row'),text=el('div'),count=el('p');line.dataset.id=id;count.setAttribute('role','status');counts[id]=count;
  text.append(el('strong','',name),el('small','',effect));const set=el('div','sl-set');set.append(...controls);line.append(text,set,count);rows.append(line)
 }
 row('contact','Contact ancien',['Plus de',number('contact','Contact ancien, en jours','jours')],'Liste « Contact ancien », postes silencieux par site, postes à recontacter, champ « Jours » du Tableau de bord, fiche.');
 row('inventory','Inventaire ancien',['Plus de',number('inventory','Inventaire ancien, en jours','jours')],'Liste « Inventaire ancien », contrôle des cibles avant un envoi, fiche.');
 row('disk','Disque presque plein',['Moins de',number('diskPercent','Place libre du disque système, en pour cent','%'),'ou de',number('diskGib','Place libre du disque système, en Gio','Gio')],'Disque système. Liste « Disque presque plein », Matériel à renouveler, fiche.');
 row('agent','Agent en retard',[agent],'Face à la version du dépôt, ou à celle du serveur. Liste « Agent en retard », analyses, fiche.');
 const usual=button('Valeurs d’origine','','link',()=>{fill(S.full());draw()}),cancel=button('Annuler','','link',()=>{fill(S.values());draw()}),save=button('Appliquer','ok','gradient',()=>{
  if(locked()||save.disabled)return;
  const thresholds=S.changed(read());
  // L’affichage suit aussitôt. Un enregistrement refusé rend les seuils précédents et le dit.
  window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{thresholds}}));window.wxSaveStyle({thresholds})
 });
 bar.append(usual,cancel,save);const top=el('div','row sl-top');top.append(icon('settings'),about);card.append(top,rows,bar);
 queueMicrotask(()=>$('Reglages').querySelector('#wxFeatures').after(card));

 const fill=values=>{for(const [key,n] of Object.entries(fields))n.value=String(values[key])};
 const read=()=>Object.fromEntries(Object.entries(fields).map(([key,n])=>[key,n.value.trim()===''?NaN:Number(n.value)]));
 // Les mêmes calculs que les listes ouvertes dans Postes : le nombre annoncé est celui qu’on y trouvera.
 function measure(id,v){
  const list=window.wxPostes?.screen;if(!list?.snapshot())return {why:'Nombre inconnu : aucun parc lu.'};
  const all=list.rows();
  if(id==='contact'||id==='inventory'){
   const name=id==='contact'?'contact':'inventaire',found=P.read(name+':>'+v[id]+'j'),none=P.read(name+':[absent]');
   return found.rows?{n:found.rows.length,unknown:none.rows?.length||0}:{why:'Nombre inconnu : '+found.error}
  }
  if(id==='disk'){
   const wide=window.wxEtendu;if(!wide?.at)return {why:'Nombre inconnu : relevé étendu non lu.',read:true};
   const r=A.hardware(all,{get:key=>wide.data(key)},v);return {n:r.disk.length,unknown:r.unknown.disk}
  }
  const {version,why}=P.reference();if(!version)return {why:'Nombre inconnu : '+why};
  const r=A.agents(all,version,v.agentParts);return {n:r.late.length,unknown:r.unknown.length}
 }
 const KEYS={contact:['contact'],inventory:['inventory'],disk:['diskPercent','diskGib'],agent:['agentParts']};
 function draw(){
  if(card.closest('[hidden]'))return;
  const now=S.values(),next=read(),wrong=Object.keys(fields).filter(k=>!S.valid(k,next[k])),dirty=Object.keys(fields).some(k=>next[k]!==now[k]);
  for(const [id,keys] of Object.entries(KEYS)){
   const n=counts[id],bad=keys.find(k=>wrong.includes(k));n.replaceChildren();n.dataset.tone='';
   for(const k of keys)fields[k].toggleAttribute('aria-invalid',wrong.includes(k));
   if(bad){n.dataset.tone='warn';n.append('De '+B[bad][0]+' à '+F.number(B[bad][1])+' '+(bad==='diskGib'?'Gio':bad==='diskPercent'?'%':'jours')+', en nombre entier.');continue}
   const was=measure(id,now),is=measure(id,next),lost=is.unknown?' · '+F.plural(is.unknown,'inconnu'):'';
   if(is.why){n.append(is.why);if(is.read&&can('extended')){n.append(' ',button('Lire le relevé étendu','','link',()=>{if(!locked())window.wxEtendu.ask()}))}continue}
   const same=keys.every(k=>now[k]===next[k]);
   n.append(same?F.plural(is.n,'poste concerné','postes concernés')+lost:'Aujourd’hui '+F.number(was.n)+', avec ce choix ');
   if(!same)n.append(el('strong','',F.plural(is.n,'poste')),lost)
  }
  save.disabled=!dirty||!!wrong.length;cancel.disabled=!dirty;usual.disabled=Object.keys(fields).every(k=>next[k]===B[k][2]);
  save.dataset.why=wrong.length?'Corrigez la valeur signalée.':'Aucun seuil changé.';cancel.dataset.why='Aucun seuil changé.';usual.dataset.why='Les valeurs d’origine sont déjà là.'
 }
 fill(S.values());
 window.addEventListener('wxThresholds',()=>{fill(S.values());draw()});
 window.addEventListener('wxPrefs',({detail})=>{if(detail?.origin)origin.textContent=(window.wxFeatures?.from(detail.origin.thresholds)||'').replace('Ces choix viennent','Ces seuils viennent')});
 // Les listes se recomptent d’abord : le nombre lu ici vient du même relevé.
 for(const event of ['wxPage','wxData','wxClear','wxExtended','wxReference'])window.addEventListener(event,()=>queueMicrotask(draw));
 document.head.append(el('style','',`
 #wxSeuils .sl-top{align-items:flex-start;gap:13px}#wxSeuils .sl-top>svg{color:var(--wx-accent);margin-top:2px}#wxSeuils .fill>small{display:block;margin-top:3px}
 #wxSeuils :is(.sl-rows,.actions){width:100%}#wxSeuils .sl-rows{display:grid}#wxSeuils .sl-row{display:grid;grid-template-columns:minmax(0,1.5fr) minmax(0,1.2fr) minmax(0,1fr);gap:6px 18px;align-items:center;padding:11px 0;border-top:1px solid var(--line)}
 #wxSeuils .sl-row strong,#wxSeuils .sl-row small{display:block}#wxSeuils .sl-row small{color:var(--secondary)}#wxSeuils .sl-row p{margin:0;font-size:13px;font-variant-numeric:tabular-nums}#wxSeuils .sl-row p strong{display:inline}
 #wxSeuils .sl-row p[data-tone=warn]{color:var(--danger)}#wxSeuils .sl-set{display:flex;flex-wrap:wrap;align-items:center;gap:7px;font-size:13px}#wxSeuils input{width:76px;min-height:32px;padding:4px 8px}#wxSeuils input[aria-invalid]{border-color:var(--danger)}#wxSeuils select{max-width:100%}
 #wxSeuils .actions{justify-content:flex-end}@media(max-width:900px){#wxSeuils .sl-row{grid-template-columns:minmax(0,1fr)}}
 `))
})();
