;(()=>{
 'use strict';
 // Redémarrage annoncé. Windows affiche le message et tient le délai sur le poste. La console retient
 // seulement l’heure prévue, pour garder l’annulation sous la main puis demander une relecture.
 const F=window.wxFormat,text=v=>v==null?'':String(v).trim(),key=name=>text(name).split('.')[0].toLowerCase();
 const can=id=>window.wxFeatures?.can(id)!==false,plans=new Map();
 const field=(label,node)=>{const n=el('label','field');n.append(el('span','',label),node);return n};
 const left=ms=>{const s=Math.max(0,Math.ceil(ms/1000));return s<60?s+' s':Math.floor(s/60)+' min '+String(s%60).padStart(2,'0')+' s'};
 document.head.append(el('style','',[
  '#wxDepart{position:sticky;top:0;z-index:7;max-width:1800px;margin:0 auto 14px;max-height:32vh;overflow:auto;border-radius:12px;color:var(--wx-warn);background:var(--wx-amber,#fff4d9);border:1px solid color-mix(in srgb,currentColor 30%,transparent)}#wxDepart[hidden]{display:none}',
  '#wxDepart>div{display:flex;flex-wrap:wrap;align-items:center;gap:6px 10px;padding:6px 8px 6px 13px}#wxDepart>div+div{border-top:1px solid color-mix(in srgb,currentColor 20%,transparent)}',
  '#wxDepart svg{width:17px;height:17px;flex:none}#wxDepart span{flex:1 1 220px;min-width:0;overflow-wrap:anywhere;font-variant-numeric:tabular-nums}',
  '#wxDepart button{min-height:30px;padding:3px 11px;font-size:13px}',
  '#planCard .dp-form{display:flex;flex-wrap:wrap;align-items:end;gap:12px 22px}#planCard .dp-form .field{width:190px}#planCard .dp-form .check{min-height:42px}',
  '#planCard ul{margin:6px 0 0;padding:0;list-style:none;display:grid;gap:4px}'
 ].join('\n')));

 // Bandeau commun à toutes les vues : une ligne par poste annoncé dans cette fenêtre.
 const bar=el('div');bar.id='wxDepart';bar.hidden=true;bar.setAttribute('role','region');bar.setAttribute('aria-label','Redémarrages annoncés');
 const main=$('main');main.prepend(bar);
 const small=(label,run,cls)=>{const b=button(label,null,cls,()=>{if(!locked())run()});b.type='button';return b};
 const phrase=p=>p.busy?' : lecture du dernier démarrage…':!p.over?(p.doubt?' : envoi non confirmé. S’il est parti, il redémarre dans ':' redémarre dans ')+left(p.due-Date.now()):' : '+(p.said||'délai écoulé. Relisez le poste avant de conclure.');
 function draw(){
  // Une ligne se redessine sans prendre le clavier à une autre.
  const at=bar.contains(document.activeElement)&&document.activeElement.closest('[data-host]')?.dataset.host;
  bar.replaceChildren(...[...plans.values()].map(p=>{
   const line=el('div'),said=el('span');p.node=el('b','',phrase(p));
   p.node.style.fontWeight='400';p.node.setAttribute('role','timer');said.append(el('strong','',p.host),p.node);
   line.dataset.host=key(p.host);line.append(icon('power'),said);
   if(p.over){const b=small('Relire le poste',()=>check(p),'soft');b.setAttribute('aria-busy',String(!!p.busy));line.append(b,small('Masquer',()=>forget(p.host),'link'))}
   else{const b=small('Annuler…',()=>cancel(p.host),'outline');b.dataset.write='';b.setAttribute('aria-label','Annuler le redémarrage de '+p.host+'…');line.append(b)}
   return line
  }));
  bar.hidden=!plans.size;run();
  // Le bandeau colle en haut : ce que le clavier ou une lecture amène à l’écran s’arrête dessous.
  main.style.scrollPaddingTop=bar.hidden?'':parseFloat(getComputedStyle(main).paddingTop)+bar.offsetHeight+8+'px';
  if(at)[...bar.children].find(n=>n.dataset.host===at)?.querySelector('button').focus({preventScroll:true})
 }
 let clock=0;
 function run(){
  const active=[...plans.values()].some(p=>!p.over);
  if(active&&!clock)clock=setInterval(tick,1000);
  if(!active&&clock){clearInterval(clock);clock=0}
 }
 function tick(){
  const ended=[];
  for(const p of plans.values()){
   if(!p.over&&Date.now()>=p.due){p.over=true;ended.push(p.host)}
   else if(!p.over)p.node.textContent=phrase(p)
  }
  // Deux délais peuvent échoir ensemble : tous les postes sont nommés.
  if(ended.length){draw();if(!locked())notice('Délai écoulé sur '+ended.join(', ')+'. Relisez '+(ended.length>1?'ces postes':'le poste')+' avant de conclure.','warn')}
 }
 function track(host,minutes,doubt){
  const now=Date.now();
  plans.set(key(host),{host,since:now,due:now+minutes*60000,doubt,over:false,said:''});draw()
 }
 function forget(host){plans.delete(key(host));draw()}

 function announce(){
  const host=pc(),minutes=Number(delay.value);
  if(!host){notice('Renseignez le poste en haut de la fenêtre.','warn');$('target').focus();return}
  send('PlanRestart',{target:host,delay:minutes,force:force.checked},{direct:true,prompt:'Annonce du redémarrage de '+host+'…',reply(r){
   // Une réponse perdue laisse peut-être un compte à rebours sur le poste : il reste annulable.
   const doubt=!r.ok&&r.effect==='uncertain';
   if(r.ok||doubt)track(host,Number(r.data?.minutes)||minutes,doubt);
   notice(text(r.ok?r.data?.message:r.error)||'Opération interrompue.',r.ok?'ok':'error')
  }})
 }
 function cancel(host){
  if(!text(host)){notice('Renseignez le poste en haut de la fenêtre.','warn');$('target').focus();return}
  send('CancelRestart',{target:host},{direct:true,prompt:'Annulation du redémarrage de '+host+'…',reply(r){
   if(r.ok)forget(host);
   notice(text(r.ok?r.data?.message:r.error)||'Opération interrompue.',r.ok?'ok':'error')
  }})
 }
 // Seule la date de démarrage donnée par Windows permet de conclure. Le bandeau reste utilisable
 // pendant la lecture : un autre poste peut avoir quelques minutes pour être annulé.
 function check(p){
  if(p.busy)return;
  const end=()=>{p.busy=false;draw()};
  p.busy=true;draw();
  if(send('LastStart',{target:p.host,since:p.since},{direct:true,holds:el('span'),prompt:'Lecture du dernier démarrage de '+p.host+'…',drop:end,reply(r){
   const data=r.data||{};p.busy=false;
   // Cette lecture répond à une annonce. Le poste a pu être annoncé de nouveau entre-temps, ou sa ligne masquée.
   if(plans.get(key(p.host))!==p){draw();notice(p.host+(plans.has(key(p.host))?' a été annoncé de nouveau pendant la lecture. Résultat écarté.':' : '+(text(r.ok?data.message:r.error)||'Lecture interrompue.')),'warn');return}
   if(!r.ok){p.said='poste pas encore relu. '+(text(r.error)||'Lecture interrompue.');draw();notice(text(r.error)||'Lecture interrompue.','warn');return}
   if(data.restarted===true)forget(p.host);else{p.said=text(data.message);draw()}
   notice(text(data.message),data.restarted===true?'ok':'warn')
  }})===false)end()
 }

 // Écran Redémarrage : l’annonce passe avant l’ordre immédiat.
 const card=el('section','card stack'),head=el('div','title-row'),mark=el('span','icon-box'),names=el('div'),where=el('span','small'),delay=el('select'),force=el('input'),closing=el('label','check'),form=el('div','dp-form'),who=el('div','inset'),acts=el('div','actions');
 card.id='planCard';mark.append(icon('bell'));names.append(el('h2','','Prévenir puis redémarrer'),where);head.append(mark,names);
 for(const n of [5,10,15,30,60]){const o=el('option','',n+' minutes');o.value=n;delay.append(o)}
 delay.value='15';force.type='checkbox';closing.append(force,'Fermer les applications encore ouvertes à la fin du délai');
 form.append(field('Délai laissé à la personne',delay),closing);
 const go=button('Prévenir puis redémarrer…','bell','',()=>{if(!locked())announce()}),undo=button('Annuler un redémarrage annoncé…','close','outline',()=>{if(!locked())cancel(pc())});
 go.id='planRestart';undo.id='planCancel';for(const b of [go,undo]){b.type='button';b.dataset.pc='';b.dataset.write=''}
 acts.append(go,undo);
 card.append(head,el('p','','Windows affiche un message fixe à la personne connectée et tient lui-même le délai. Le texte exact est montré avant l’envoi.'),form,who,acts,
  el('small','','Si la case reste vide, une application qui attend une réponse peut retenir le redémarrage. Fermer WAPTEXT n’arrête pas le délai.'));
 $('Reboot').prepend(card);
 function people(){
  const p=window.wxPoste.sessions,known=p.data&&key(p.host)===key(pc()),rows=known?p.data.sessions||[]:[],{span,seated}=window.wxPoste;
  who.hidden=!can('sessions');where.textContent=pc()||'Aucune cible sélectionnée';
  const line=el('div','between'),again=button(known?'Relire les sessions':'Lire les sessions','user','soft',()=>{if(!locked())p.read()});again.type='button';
  const at=known?new Date(p.at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'}):'';
  line.append(el('strong','',!known?'Sessions non lues. Lisez-les pour savoir qui serait coupé.':!rows.length||p.data.detail===false?seated(p.data)+' à '+at+'.':F.plural(rows.length,'session serait fermée','sessions seraient fermées')+', selon la lecture de '+at),again);
  const list=el('ul');
  for(const s of rows)list.append(el('li','',[s.user,s.place,s.disconnected?'Déconnectée'+(s.left==null?'':' depuis '+span(s.left).toLowerCase()):s.state].filter(Boolean).join(' · ')));
  who.replaceChildren(line,...(rows.length?[list]:[]),...(known&&p.data.warning?[el('small','',p.data.warning)]:[]))
 }
 for(const event of ['wxSessions','wxTarget','wxFeaturesChanged','wxCredentialsChanged'])window.addEventListener(event,()=>queueMicrotask(people));
 window.addEventListener('wxPage',e=>{if(e.detail==='Reboot')people()});
 // Un ordre immédiat remplace le délai : le compte à rebours affiché ne vaut plus rien.
 window.addEventListener('wxWritten',e=>{
  const p=e.detail.key==='Restart'&&plans.get(key(e.detail.target));
  if(p&&(e.detail.ok||e.detail.effect==='uncertain')){p.over=true;p.said='redémarrage immédiat demandé pendant le délai. Relisez le poste.';draw()}
 });
 window.wxGestes.add('host','planRestart',{title:'Prévenir puis redémarrer…',icon:'bell',group:'Contrôler et intervenir',effect:'danger',menu:false,feature:['planRestart','Reboot'],words:['prévenir'],
  run:host=>{if(window.wxSource.selectTarget(host)){show('Reboot');delay.focus()}}});
 people();
 window.wxDepart=Object.freeze({list:()=>[...plans.values()].map(({host,due,over,doubt})=>({host,due,over,doubt})),cancel})
})();
