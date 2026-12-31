;(()=>{
 'use strict';
 // Historique d’un poste : ce que la console a déjà lu, remis dans l’ordre. Aucune lecture ne part d’ici.
 const {instant,plural,state}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 document.head.append(el('style','',[
 '.hs-day{display:grid;gap:0}.hs-day h3{font-size:13.5px;margin:6px 0 4px}.hs-line{display:grid;grid-template-columns:52px 9px minmax(0,1fr) auto;gap:3px 11px;align-items:baseline;padding:8px 0;border-top:1px solid var(--wx-grid);font-size:13px}.hs-line time{font-variant-numeric:tabular-nums;color:var(--secondary);font-size:12px}.hs-line i{width:8px;height:8px;border-radius:50%;background:var(--wx-accent);align-self:center}.hs-line i[data-level=ok]{background:var(--teal)}.hs-line i[data-level=warn]{background:var(--wx-warn)}.hs-line i[data-level=bad]{background:var(--danger)}',
 '.hs-line div{min-width:0;overflow-wrap:anywhere}.hs-line small{color:var(--secondary)}.hs-sources{display:flex;flex-wrap:wrap;gap:5px 14px;font-size:12px;color:var(--secondary)}'
 ].join('\n')));
 const LEVELS={ok:'réussi',info:'information',warn:'à vérifier',bad:'erreur'};
 // Les dates de WAPT arrivent en texte. Une date illisible compte comme absente.
 const ms=raw=>{const t=instant(raw)?.time;return Number.isFinite(t)?t:null};
 const dated=(list,day)=>list&&{rows:list.rows.map(r=>({...r,date:ms(r[day]),...(r.audit?{audit:state(r.audit,'audit').text}:{})}))};
 const host=h=>h&&{...h,contact:ms(h.contact),inventory:ms(h.inventory),reachable:state(h.reachable,'reach').text};
 function lire(data){
  const {live,packages,updates,card,previous}=data;
  return window.wxChronologie.build({host:host(live),packages:dated(packages,'date'),updates:dated(updates,'date'),
   card:card&&{Changed:ms(card.Changed)},previous:previous&&{at:previous.at,row:previous.row}})
 }
 function dessiner(container,target){
  const data=window.wxFiche.data(),head=box('between',box('',el('h2','','Historique'),el('p','','Ce que la console a lu pour ce poste. Des dates proches ne prouvent pas une cause.')));
  if(!target||data.host!==target){container.replaceChildren(head,el('p','','Sélectionnez une fiche WAPT unique.'));return}
  const got=lire(data),missing=window.wxFiche.missing();
  if(missing.length){const b=button('Compléter les lectures','rotate','outline',()=>{if(!locked())window.wxFiche.complete()});b.id='hsComplete';head.append(b)}
  const words={read:'lu',denied:'accès refusé',missing:'non lu'},sources=box('hs-sources',...got.sources.map(s=>{const n=el('span','',s.title+' · '+(s.state==='read'&&s.count?plural(s.count,'ligne'):words[s.state]));n.dataset.source=s.key;return n}));
  const days=got.days.map(day=>box('hs-day',el('h3','',day.title),...day.rows.map(r=>{
   const time=el('time','',new Date(r.at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'})),dot=el('i'),text=box('',el('strong','',r.title+(r.times>1?' ×'+r.times:'')),r.detail?' · '+r.detail:'');
   time.dateTime=new Date(r.at).toISOString();dot.dataset.level=r.level;dot.setAttribute('role','img');dot.setAttribute('aria-label',LEVELS[r.level]||LEVELS.info);
   return box('hs-line',time,dot,text,el('small','',r.source))
  })));
  container.replaceChildren(head,sources,...(days.length?days:[el('p','','Aucun événement daté dans ce qui a été lu.')]),
   ...(got.undated?[el('small','',plural(got.undated,'ligne')+' sans date, non affichée'+(got.undated<2?'':'s')+'.')]:[]))
 }
 window.wxHistorique=Object.freeze({dessiner,lire})
})();
