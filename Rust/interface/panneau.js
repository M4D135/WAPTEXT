;(()=>{
 'use strict';
 // Gestes en direct sur un poste. Une déclaration donne le bouton de la Boîte à outils, l’entrée du
 // registre (clic droit, Intervenir, Ctrl + K), la lecture à la demande et sa date.
 // Ce qui est lu appartient au poste demandé : changer de poste ou de compte l’efface. Un échec garde
 // la lecture précédente et le dit. Un envoi passe par la confirmation de Rust, puis l’affichage est
 // donné comme antérieur jusqu’à la relecture.
 const target=$('target'),panels=[],text=v=>v==null?'':String(v).trim();
 const name=()=>target.value.trim(),same=(a,b)=>a.toLowerCase()===b.toLowerCase();
 const usable=p=>p.features.every(key=>window.wxFeatures?.can(key)!==false);
 document.head.append(el('style','',[
  '.pn-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(185px,1fr));gap:9px}',
  '.pn-grid button{justify-content:flex-start;gap:10px;min-height:44px;text-align:left;padding-inline:11px;background:var(--wx-raised);color:var(--ink);border:1px solid var(--line)}',
  '.pn-grid svg{color:var(--blue);width:18px;height:18px;flex:none}',
  '.pn-grid button:hover,.pn-grid [aria-pressed=true]{background:var(--wx-hover);color:var(--blue)}',
  '.pn-body:empty,.pn-aside:empty{display:none}.wx-read[data-old=true]{color:var(--wx-warn);font-weight:600}',
  '.pn-facts{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:9px;margin:0}',
  '.pn-facts>div{padding:9px 11px;border-radius:12px;background:var(--wx-soft);min-width:0}',
  '.pn-facts dt{font-size:12px;color:var(--secondary)}.pn-facts dd{margin:3px 0 0;font-weight:600;overflow-wrap:anywhere}',
  '.pn-facts small{display:block;font-weight:400}',
  // Le titre masqué du tableau reste dans sa boîte. Sinon il allonge la page et tout l’écran peut glisser.
  '.pn-list{position:relative;overflow:auto;max-height:46vh;border:1px solid var(--line);border-radius:12px}.pn-list .tag{white-space:nowrap}',
  '.pn-list table{width:100%;border-collapse:collapse}.pn-list caption{position:absolute;clip-path:inset(50%);width:1px;height:1px;overflow:hidden}',
  '.pn-list th{position:sticky;top:0;background:var(--wx-raised);text-align:left;font-size:12px}',
  '.pn-list th,.pn-list td{padding:8px 11px;border-bottom:1px solid var(--line);overflow-wrap:anywhere}.pn-list tr:last-child td{border-bottom:0}',
  '.pn-list .num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}.pn-list td.do{white-space:nowrap;text-align:right}'
 ].join('\n')));

 const chip=el('span','tag blue'),grid=el('div','pn-grid'),root=el('div','stack'),head=el('div','card stack'),line=el('div','between');
 grid.setAttribute('role','group');grid.setAttribute('aria-label','Gestes sur le poste');
 line.append(el('p','','Chaque bouton lit d’abord l’état du poste. Une modification demande votre accord, puis se vérifie.'),chip);
 head.append(line,grid);
 root.append(head);

 // Trois lectures Windows manquées de suite sur un poste : une quatrième n’apprendra rien de plus.
 const misses=new Map();
 function tried(host,ok){
  const key=host.toLowerCase(),n=ok?0:(misses.get(key)||0)+1;
  misses.set(key,n);
  if(n<3)return '';
  const box=el('div','note'),bar=el('div','actions divider');
  const ways=[['Ouvrir le partage C$','folder','Partage','le partage C$'],['Voir le relevé WAPT','inventory','Inventaire','le dernier relevé WAPT']].filter(w=>window.wxFeatures?.can(w[2])!==false);
  for(const [label,img,view] of ways){
   const b=button(label,img,'outline',()=>{if(!locked())show(view)});b.type='button';b.dataset.view=view;bar.append(b)
  }
  box.append(el('p','',n+' lectures Windows de suite ont échoué sur ce poste.'+(ways.length?' Essayez '+ways.map(w=>w[3]).join(' ou ')+'.':'')));
  if(ways.length)box.append(bar);
  return box
 }

 // Un résultat arrive souvent sous l’écran. Sa carte devient visible, sauf si le technicien est allé ailleurs.
 function raise(card){if(card?.offsetParent&&focusFree(card)){card.style.scrollMargin='12px';card.scrollIntoView({block:'nearest'})}}

 // Le serveur a fermé la session : les demandes WAPT le disent dans leur réponse.
 function closed(what,r){
  if(!['Api','Admin'].includes(what)||r.closed!==true&&r.data?.closed!==true)return false;
  window.wxSource?.expire?.(r);notice(text(r.error)||text(r.data?.error)||'Session fermée.','error');return true
 }

 // blank : draw(null) montre un état avant toute lecture. auto:false : ouvrir le panneau ne lit rien.
 // lost(data) : la réponse est arrivée, mais Windows n’a rien laissé lire.
 function add({id,title,icon:img='tools',help='',feature=[],label='Lire',action,params,draw,done,reads=true,auto=true,blank=!reads||!auto,lost,controls=[],
  gesture,group='Contrôler et intervenir',words=[],danger=false,menu=false,shown,reason,several}={}){
  const features=['Toolbox',...[].concat(feature)];
  if(!text(id)||!text(title)||!text(help)||typeof draw!=='function'||panels.some(p=>p.id===id))throw new Error('Panneau refusé · '+id);
  const body=el('div','pn-body stack'),aside=el('div','pn-aside'),note=el('div','note warning'),when=el('small'),card=el('section','card stack pn'),bar=el('div','actions'),top=el('div','between'),h=el('h2','',title);
  const tab=button(title,img,'',()=>open(id));tab.type='button';tab.dataset.panneau=id;tab.setAttribute('aria-pressed','false');
  const again=reads?button(label,'scan','',()=>read()):null;if(again){again.type='button';again.dataset.lire=id}
  card.id='pn-'+id;h.id=card.id+'-titre';card.setAttribute('aria-labelledby',h.id);h.tabIndex=-1;note.hidden=true;note.setAttribute('role','status');
  top.append(h,when);bar.append(...(again?[again]:[]),...controls);card.append(top,el('p','',help),bar,note,aside,body);card.hidden=true;
  grid.append(tab);root.append(card);
  const p={id,features,card,tab,body,heading:h,auto,data:null,host:'',at:0,read,put,act,clear,warn,redraw,several};
  let before=false;
  function stamp(){when.replaceChildren(p.at?window.wxFormat.readNode(p.at,before?'avant votre dernière action':''):reads?'Pas encore lu':'')}
  // Une lecture WAPT ne passe pas par Windows. Un arrêt demandé n’est pas un échec.
  const count=(host,ok)=>{if(action!=='Api')aside.replaceChildren(tried(host,ok))};
  function warn(why=''){note.textContent=why;note.hidden=!why}
  function clear(){p.data=null;p.host='';p.at=0;before=false;warn();aside.replaceChildren();stamp();redraw()}
  // Même données, autre état des boutons. Le clavier reste où il était.
  function redraw(){
   const parts=()=>[...body.querySelectorAll('button,input,select')],at=parts().indexOf(document.activeElement);
   body.replaceChildren();if(p.data||blank)draw(p.data,body,p);
   if(at>=0)parts()[at]?.focus({preventScroll:true})
  }

  // Montre une réponse de Rust, lue à l’instant.
  function put(data,host=name()){p.data=data;p.host=host;p.at=Date.now();before=false;warn(text(data?.warning));redraw();stamp()}
  function read(){
   if(!reads)return false;
   const host=name();
   if(!host){notice('Renseignez le poste en haut de la fenêtre.','warn');target.focus();return false}
   const more=params?params():{};
   if(!more)return false;
   return send(action,{target:host,...more},{direct:true,prompt:title+' · '+host+'…',reply(r,asked){
    if(closed(action,r))return;
    if(!same(host,name())){notice(title+' · La cible a changé pendant la lecture. Résultat écarté.','warn');return}
    const data=r.data||{},why=r.ok?text(data.error):text(r.error)||'Lecture interrompue.';
    if(why){warn(why+(p.data?' La lecture précédente reste affichée.':''));if(!asked.stopping)count(host,false);notice(why,asked.stopping?'warn':'error');return}
    put(data,host);count(host,!lost?.(data));
    raise(card);
    // done(data) rend la phrase finale, ou [phrase, ton].
    const [said,tone]=[].concat(done?.(data)??[]);
    notice(text(data.message)||said||title+' · '+host+' · lecture terminée.',data.warning?'warn':tone||'ok')
   }})
  }
  // `after(data)` reprend l’état relu par Rust quand sa réponse le contient, `failed(r)` son refus.
  function act(command,more={},{prompt='',after,failed}={}){
   const host=blank?name():p.host;
   if(!host||!same(host,name())){notice(blank?'Renseignez le poste en haut de la fenêtre.':'Relisez ce poste avant d’agir.','warn');return false}
   return send(command,{target:host,...more},{direct:true,prompt:prompt||title+' · '+host+'…',reply(r){
    if(closed(command,r))return;
    const data=r.data||{};
    // Une demande qui n’est pas partie ne vieillit pas ce qui est affiché.
    if(p.host&&same(p.host,host)&&r.effect!=='none'){before=true;stamp()}
    if(!r.ok){notice(text(r.error)||'Opération interrompue.','error');if(same(host,name()))failed?.(r);return}
    if(after&&same(host,name()))after(data);
    // Sans avertissement nouveau, celui de la lecture encore affichée revient.
    warn(text(data.warning)||text(p.data?.warning));
    notice(text(data.message)||'Opération terminée.',data.warning?'warn':'ok')
   }})
  }
  panels.push(p);clear();
  window.wxGestes.add('host',id,{title:gesture||title,icon:img,group,words,feature:features,danger,effect:danger?'danger':'read',menu,
   ...(shown?{shown}:{}),...(reason?{reason}:{}),run:host=>open(id,host)});
  refresh();return p
 }
 function reveal(p){for(const q of panels){q.card.hidden=q!==p;q.tab.setAttribute('aria-pressed',String(q===p))}}
 // Ouvre le panneau et lit le poste. Rien n’est modifié ici.
 function open(id,host){
  const p=panels.find(q=>q.id===id);
  if(!p||locked())return false;
  if(!usable(p)){window.wxFeatures?.deny?.();return false}
  // `several` : le panneau prend la sélection de Postes. Le poste choisi en haut n’y change rien.
  if(p.several)p.several();else if(host&&!window.wxSource?.selectTarget(host))return false;
  show('Toolbox');$('at-poste-tab').click();reveal(p);
  // Avant la lecture : elle gèle la vue, puis rend le clavier à l’endroit où il était.
  p.heading.focus({preventScroll:true});
  if(!p.data&&p.auto)p.read();
  p.card.scrollIntoView({block:'nearest'});return true
 }
 // La grille seule, sans rien lire.
 function deck(host){
  if(locked()||host&&!window.wxSource?.selectTarget(host))return false;
  show('Toolbox');$('at-poste-tab').click();return true
 }
 let seen=null,settled=()=>{};
 function refresh(){
  chip.textContent=name()||'Poste à sélectionner';
  for(const p of panels){const on=usable(p);p.tab.hidden=!on;if(!on)p.card.hidden=true}
  const tab=$('at-poste-tab');if(tab){tab.hidden=!panels.some(usable);settled()}
 }
 function moved(){if(seen!==null&&same(seen,name()))return;seen=name();for(const p of panels)p.clear();refresh()}
 window.addEventListener('wxTarget',moved);
 window.addEventListener('wxCredentialsChanged',()=>{seen=null;moved()});
 for(const event of ['wxFeaturesChanged','wxData','wxPrefs'])window.addEventListener(event,()=>queueMicrotask(refresh));

 // Faits courts. Une valeur absente s’affiche « – », jamais comme bonne.
 function facts(rows){
  const dl=el('dl','pn-facts');
  for(const [label,value,help=''] of rows){
   const box=el('div'),dd=el('dd');
   dd.append(value instanceof Node?value:text(value)||'–');if(help)dd.append(el('small','',help));
   box.append(el('dt','',label),dd);dl.append(box)
  }
  return dl
 }
 // Petit tableau d’un seul poste. Au-delà de quelques dizaines de lignes, wxTableau convient mieux.
 function list({caption,columns,rows,empty='Aucune ligne.'}){
  if(!rows.length)return el('p','',empty);
  const box=el('div','pn-list'),table=el('table'),thead=el('thead'),tbody=el('tbody'),line=el('tr');
  box.tabIndex=0;box.setAttribute('role','region');box.setAttribute('aria-label',caption);
  for(const c of columns){const th=el('th',c.num?'num':'',c.title);th.scope='col';line.append(th)}
  thead.append(line);
  for(const row of rows){
   const tr=el('tr');
   for(const c of columns){const td=el('td',c.num?'num':c.act?'do':''),v=c.cell(row);td.append(v instanceof Node?v:text(v)||(c.act?'':'–'));tr.append(td)}
   tbody.append(tr)
  }
  table.append(el('caption','',caption),thead,tbody);box.append(table);return box
 }
 // Bouton qui prépare un envoi. Grisé en lecture seule, ou avec la raison donnée.
 function write(label,img,run,{reason='',cls='soft'}={}){
  const b=button(label,img,cls,()=>{if(!locked())run()});b.type='button';b.dataset.write='';
  if(reason){b.disabled=true;b.title=b.dataset.why=reason}
  return b
 }
 window.wxPanneau=Object.freeze({add,open,deck,settle(f){settled=f;refresh()},facts,list,write,tried,closed,raise,root,panels:()=>panels.filter(usable).map(p=>p.id),any:()=>panels.some(usable)});
 moved()
})();
