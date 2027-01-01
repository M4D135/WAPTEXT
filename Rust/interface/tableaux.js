;(()=>{
 'use strict';
 // Autour d’un tableau de Supervision : écran mural, versions, fichiers du tableau entier et chiffres de la séance.
 // `host` vient de supervision.js : le tableau affiché, ses lectures et l’enregistrement restent à une seule place.
 const F=()=>window.wxFormat,can=k=>window.wxFeatures?.can(k)!==false,num=v=>v===null||v===undefined?'–':v.toLocaleString('fr-FR',{maximumFractionDigits:2});
 const box=(cls,...kids)=>{const n=el('div',cls);n.append(...kids);return n};
 const field=(text,input)=>{const n=el('label','field');n.append(el('span','',text),input);return n};
 const choice=(text,value,help='')=>{const n=el('label','sv-choice'),c=el('input');c.type='checkbox';c.checked=value;n.append(c,el('span','',text));if(help)n.append(el('small','',help));n.input=c;return n};
 const close=dialog=>button('Fermer','close','link',()=>dialog.close());
 let captures=[];
 function create(host){
  let wall=null,seconds=20,chosen=null;
  function dialog(title,...content){
   const d=el('dialog','sv-modal sv-board-dialog');d.setAttribute('aria-label',title);d.append(box('dialog-content stack',el('h2','',title),...content));
   d.onclose=()=>d.remove();document.body.append(d);d.showModal();return d
  }

  // 1. Écran mural. Une fenêtre modale sans aucun bouton : la page derrière ne répond plus.
  function wallSetup(){
   const boards=host.boards().filter(b=>b.widgets.length),picks=boards.map(b=>{const c=choice(b.title,chosen?chosen.has(b.id):b.id===host.board().id);c.board=b;return c});
   const time=el('input');time.type='number';time.min=5;time.max=600;time.step=5;time.value=seconds;
   const error=el('p','sv-error');error.setAttribute('role','alert');
   const start=button('Afficher en plein écran','monitor','gradient',()=>{
    const list=picks.filter(p=>p.input.checked).map(p=>p.board),every=time.valueAsNumber;
    if(!list.length){error.textContent='Choisissez au moins un tableau.';return}
    if(!Number.isInteger(every)||every<5||every>600){error.textContent='Durée entre 5 et 600 secondes.';time.focus();return}
    seconds=every;chosen=new Set(list.map(b=>b.id));d.close();show(list)
   });
   const d=dialog('Écran mural',el('p','','Les tableaux choisis défilent en plein écran. Aucune action n’est possible et le relevé ne se rafraîchit pas. Échap revient à Supervision.'),
    box('sv-choices',...picks),field('Durée de chaque tableau, en secondes',time),error,box('sv-tools sv-end',close(d2()),start));
   function d2(){return {close:()=>d.close()}}
   start.focus()
  }
  function show(list){
   const stage=box('wall-stage'),title=el('h2',''),page=el('span','wall-page'),age=el('span','wall-age'),clock=el('time','wall-clock'),hint=el('span','wall-hint','Échap pour revenir');
   const d=el('dialog','sv-wall');d.setAttribute('aria-label','Écran mural');d.tabIndex=-1;
   d.append(box('wall-head',title,page,age,clock),stage,hint);
   let screens=[],turn=null,timer=0,full=false,previous='';
   // Un tableau trop chargé se partage en plusieurs écrans plutôt que de rapetisser.
   function split(){
    const room=Math.max(1,Math.floor(innerWidth/300)*Math.floor((innerHeight-90)/205));
    screens=list.flatMap(b=>{const parts=Math.ceil(b.widgets.length/room),size=Math.ceil(b.widgets.length/parts);return Array.from({length:parts},(_,i)=>({board:b,from:i*size,to:(i+1)*size,part:i,parts}))});
    turn=window.wxMural.create({boards:screens,seconds});draw(0)
   }
   function draw(i){
    const s=screens[i],widgets=host.read(s.board).slice(s.from,s.to),grid=window.wxMural.scale({width:stage.clientWidth||innerWidth,height:stage.clientHeight||innerHeight-90,count:widgets.length});
    title.textContent=s.board.title;page.textContent=[s.parts>1&&(s.part+1)+' / '+s.parts,screens.length>1&&'écran '+(i+1)+' sur '+screens.length].filter(Boolean).join(' · ');
    stage.style.gridTemplateColumns='repeat('+Math.max(1,grid.columns)+',minmax(0,1fr))';stage.style.gridAutoRows='minmax(0,1fr)';
    stage.replaceChildren(...widgets.map(w=>{const c=box('wall-card',el('h3','',w.title),box('sv-frame',window.wxSupervision.render(w)),...(w.from?[window.wxFraicheur.note(w.from)]:[]));c.dataset.alert=String(!!w.alert);return c}))
   }
   function tick(){
    const now=Date.now(),s=host.demo()?{key:'fresh',sign:'✓',text:'Démonstration',age:''}:window.wxFraicheur.state(now),late=!['fresh','reading'].includes(s.key);
    const said=(late?s.sign+' '+s.text+' · ':'')+'Relevé du '+host.context().date+(s.age?' · '+s.age:'');
    if(said!==previous){previous=said;age.textContent=said}age.toggleAttribute('data-old',late);
    clock.textContent=new Date(now).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
    const step=turn.tick(now);if(step.changed)draw(step.index)
   }
   const finish=()=>{if(d.open)d.close()},screen=()=>{if(document.fullscreenElement===d)full=true;else if(full)finish();else split()};
   d.onkeydown=e=>{e.stopPropagation();e.preventDefault();if(e.key==='Escape')finish()};
   d.oncancel=e=>{e.preventDefault();finish()};
   d.onfullscreenchange=screen;addEventListener('resize',split);
   d.onclose=()=>{clearInterval(timer);removeEventListener('resize',split);if(document.fullscreenElement)document.exitFullscreen().catch(()=>{});d.remove();if(wall===d)wall=null;$('sv-more')?.querySelector('summary').focus({preventScroll:true})};
   wall=d;document.body.append(d);d.showModal();d.focus();split();tick();timer=setInterval(tick,1000);
   setTimeout(()=>hint.remove(),6000);
   d.requestFullscreen?.().catch(()=>{/* La projection reste alors dans la fenêtre. */})
  }

  // 2. Versions. L’aperçu dit ce qui changera, puis une seconde fenêtre confirme.
  async function versions(){
   const board=host.board();let list;
   try{list=(await host.native('BoardMemory',{op:'versions',board:board.id})).versions}catch(e){notice(e.message,'error');return}
   if(host.board()!==board)return;
   const out=box('sv-diff'),back=()=>{d.close();versions()},rows=box('sv-versions');out.setAttribute('role','status');
   const words=(k,v)=>host.word(k,v);
   for(const v of list){
    const at=v.at||'Date inconnue',changes=window.wxVersions.diff(board,v.board,words),same=!changes.length,why=window.wxVersions.problems(v.board,host.known());
    const see=button('Aperçu','','outline',()=>{
     for(const b of rows.querySelectorAll('button'))b.setAttribute('aria-pressed',String(b===see));
     const restore=button('Restaurer cette version…','rotate','gradient',()=>confirm(v,at,changes));
     restore.disabled=!!why.length;if(why.length)restore.dataset.why='Cette version contient un élément indisponible.';
     out.replaceChildren(el('h3','','Version du '+at),el('p','',F().plural(v.board.widgets.length,'widget')+' · '+F().plural(v.board.slides.length,'diapo')),
      ...(why.length?[el('strong','sv-error','Restauration refusée.'),...why.map(t=>el('p','sv-error',t))]:[el('p','','Ce qui changera dans le tableau affiché :')]),list1(changes),box('sv-tools sv-end',restore));
     restore.scrollIntoView({block:'nearest'})
    });
    see.disabled=same;if(same)see.dataset.why='Cette version est celle affichée.';see.setAttribute('aria-label','Aperçu de la version du '+at);
    rows.append(box('sv-version',el('b','',at),el('span','',same?'Version affichée':F().plural(changes.length,'différence')),see))
   }
   const d=dialog('Versions de « '+board.title+' »',el('p','','Les cinq dernières versions enregistrées sur ce PC. Elles ne rejoignent ni le fichier de configuration ni un export.'),
    ...(list.length?[rows]:[el('p','','Aucune version gardée. La première apparaîtra au prochain enregistrement du tableau.')]),out,box('sv-tools sv-end',button('Fermer','close','outline',()=>d.close())));
   function list1(items){const n=el('ul','sv-changes');for(const t of items)n.append(el('li','',t));return n}
   function confirm(v,at,changes){
    d.close();
    const error=el('p','sv-error');error.setAttribute('role','alert');
    const ok=button('Restaurer','rotate','gradient',async()=>{
     if(locked())return;ok.disabled=true;
     try{if(host.board()!==board)throw Error('Le tableau affiché a changé. Rouvrez ses versions.');await host.restore(board.id,v.board);c.close();notice('Version du '+at+' restaurée. « Annuler », dans Personnaliser, revient au tableau précédent.','ok')}
     catch(e){error.textContent=e.message;ok.disabled=false}
    });
    const c=dialog('Restaurer « '+board.title+' » ?',el('p','','La version du '+at+' remplacera le tableau affiché. '+F().plural(changes.length,'changement')+'.'),el('p','',window.wxVersions&&!host.demo()?'La version actuelle reste dans la liste des versions.':''),error,
     box('sv-tools sv-end',button('Annuler','','link',()=>{c.close();back()}),ok));
    c.querySelector('.link').focus()
   }
  }

  // 3. Le tableau entier dans un fichier. Une valeur absente y reste vide.
  function files(){
   const secret=choice('Version anonyme',false,'Sites en lettres, noms retirés, effectifs de moins de 5 masqués. Un aperçu précède l’enregistrement.');
   const said=el('p','sv-said');said.setAttribute('role','status');
   const run=format=>async()=>{
    if(locked())return;said.classList.remove('sv-error');said.textContent='Préparation…';
    try{const r=await host.exportBoard(format,!secret.hidden&&secret.input.checked);said.textContent=r}catch(e){said.classList.add('sv-error');said.textContent=e.message}
   };
   secret.hidden=!can('slideAnon');
   const d=dialog('Exporter « '+host.board().title+' »',el('p','',host.context().source+' · '+host.context().date),el('p','','Le CSV donne une ligne par widget et par catégorie. Le fichier HTML montre les widgets, leurs dates et leurs légendes sans connexion, sans bouton ni lien.'),secret,said,
    box('sv-tools sv-end',button('Fermer','close','link',()=>d.close()),button('Exporter le tableau en HTML','download','outline',run('boardHtml')),button('Exporter le tableau en CSV','download','gradient',run('boardCsv'))))
  }

  // 4. Les chiffres de la séance. Ils restent en mémoire et partent à la déconnexion.
  function capture(){
   const widgets=host.read(host.board()),title=host.board().title,names=Object.fromEntries(widgets.map(w=>[w.id,w.title]));
   const pick=n=>{const s=el('select');s.setAttribute('aria-label','Valeur '+(n+1));s.append(...Object.entries({'':'–',...names}).map(([v,t])=>{const o=el('option','',t);o.value=v;return o}));s.value=widgets[n]?.id||'';return s};
   const selects=[0,1,2,3].map(pick),table=box('sv-captures'),said=el('p','sv-said');said.setAttribute('role','status');
   const wipe=button('Effacer les captures','trash','link',()=>{captures=[];fill()});
   function fill(){
    wipe.disabled=!captures.length;wipe.dataset.why='Aucune capture pour l’instant.';
    // Le tableau commun apporte la copie et l’export CSV, avec une colonne par valeur.
    const columns=[{key:'at',title:'Capturé le',pinned:true,value:c=>c.at},{key:'title',title:'Tableau',value:c=>c.title},
     ...[0,1,2,3].flatMap(n=>[{key:'n'+n,title:'Indicateur '+(n+1),value:c=>c.values[n][0]||'–'},{key:'v'+n,title:'Valeur '+(n+1),type:'number',value:c=>c.values[n][1],text:c=>num(c.values[n][1])}]),
     {key:'date',title:'Relevé',value:c=>c.date},{key:'source',title:'Source',value:c=>c.source},{key:'scope',title:'Périmètre',value:c=>c.scope}];
    table.replaceChildren(captures.length?window.wxTableau.list({label:'Chiffres capturés',rows:[...captures],search:false,columns}).root:el('p','','Aucune capture pendant cette séance.'))
   }
   const add=button('Capturer les chiffres','plus','gradient',()=>{
    const now=host.read(host.board()),by=new Map(now.map(w=>[w.id,w])),context=host.context();
    captures.unshift({at:F().date(Date.now(),{relative:false}),date:context.date,title,source:context.source,scope:context.context,values:selects.map(s=>by.has(s.value)?[by.get(s.value).title,by.get(s.value).expired?null:by.get(s.value).value]:['',null])});
    captures.length=Math.min(captures.length,200);said.textContent='';fill();said.textContent='Ligne ajoutée.'
   });
   const d=dialog('Capturer les chiffres',el('p','','Une ligne datée par capture, gardée pendant la séance et effacée à la déconnexion.'),box('sv-fields',...selects.map((s,i)=>field('Valeur '+(i+1),s))),box('sv-tools sv-end',add),table,said,box('sv-tools sv-end',wipe,button('Fermer','close','outline',()=>d.close())));
   fill();add.focus()
  }
  async function letters(){
   try{window.wxPartage.kept((await host.native('BoardMemory',{op:'letters'})).letters)}catch(e){notice(e.message,'error')}
  }

  // Un seul menu : la barre du tableau garde ses gestes courants.
  function menu(){
   const demo=host.demo(),items=[['boardWall','sv-wall','Écran mural…','monitor',wallSetup,!host.boards().some(b=>b.widgets.length)&&'Ajoutez d’abord un widget.'],
    ['boardFiles','sv-files','Exporter le tableau…','download',files,!host.board().widgets.length&&'Ajoutez d’abord un widget.'],
    ['boardCapture','sv-capture','Capturer les chiffres…','plus',capture,!host.board().widgets.length&&'Ajoutez d’abord un widget.'],
    ['boardVersions','sv-versions','Versions du tableau…','rotate',versions,demo&&'La démonstration ne garde aucune version.'],
    ['slideAnon','sv-letters','Correspondances anonymes…','lock',letters,demo&&'La démonstration ne garde aucune correspondance.']].filter(([k])=>can(k));
   if(!items.length)return [];
   const n=el('details','sv-more'),s=el('summary','outline','Plus'),list=box('sv-more-list');n.id='sv-more';s.setAttribute('aria-label','Plus de gestes sur ce tableau');
   for(const [,id,text,image,run,why] of items){
    const b=button(text,image,'link',()=>{n.open=false;if(!locked())run()});b.id=id;if(why){b.disabled=true;b.dataset.why=why}list.append(b)
   }
   n.onkeydown=e=>{if(e.key==='Escape'&&n.open){e.preventDefault();e.stopPropagation();n.open=false;s.focus()}};
   n.addEventListener('focusout',e=>{if(n.open&&e.relatedTarget&&!n.contains(e.relatedTarget))n.open=false});
   n.append(s,list);return [n]
  }
  document.addEventListener('pointerdown',e=>{const n=$('sv-more');if(n?.open&&!n.contains(e.target))n.open=false});
  // Pendant l’affichage, un nouveau relevé attend : l’écran montrerait d’autres chiffres sans le dire.
  window.addEventListener('wxAutoRefresh',e=>{if(!wall)return;e.preventDefault();e.detail.reason='L’écran mural est affiché.';e.detail.mark='mural'});
  return {menu,closeWall:()=>wall?.close(),walling:()=>!!wall}
 }
 window.addEventListener('wxLogout',()=>{captures=[]});
 window.wxTableaux=Object.freeze({create,captures:()=>captures.length});
 document.head.append(el('style','',`
.sv-more{position:relative}.sv-more>summary{list-style:none;cursor:pointer;display:inline-flex;align-items:center;min-height:36px;padding:6px 13px;border:1px solid var(--line);border-radius:9px;font-size:13px;font-weight:600;background:var(--surface);color:var(--ink)}
.sv-more>summary::-webkit-details-marker{display:none}.sv-more>summary::after{content:'▾';margin-left:7px;font-size:11px}.sv-more[open]>summary{border-color:var(--wx-accent);color:var(--wx-accent)}
.sv-more>summary:focus-visible{outline:2px solid var(--wx-accent);outline-offset:2px}
.sv-more-list{position:absolute;z-index:30;top:calc(100% + 5px);right:0;min-width:250px;display:grid;gap:2px;padding:6px;border:1px solid var(--line);border-radius:11px;background:var(--surface);box-shadow:0 14px 38px #10264133}
.sv-more-list button{justify-content:flex-start;width:100%;min-height:34px}
.sv-modal.sv-board-dialog{width:min(900px,94vw);max-width:none}.sv-board-dialog .sv-end{justify-content:flex-end}.sv-choices{display:grid;gap:6px;max-height:34vh;overflow:auto}.sv-choice{display:grid;grid-template-columns:auto 1fr;gap:2px 9px;align-items:center;cursor:pointer}.sv-choice[hidden]{display:none}.sv-choice small{grid-column:2;color:var(--secondary)}
.sv-versions{display:grid;gap:5px}.sv-version{display:grid;grid-template-columns:minmax(120px,auto) 1fr auto;gap:12px;align-items:center;border:1px solid var(--line);border-radius:9px;padding:6px 10px}
.sv-diff:empty{display:none}.sv-diff{border-top:1px solid var(--line);padding-top:10px;display:grid;gap:7px}.sv-diff :is(h3,p),.sv-changes{margin:0}.sv-changes{padding-left:20px;max-height:26vh;overflow:auto;overflow-wrap:anywhere}
.sv-said:empty{display:none}.sv-said{overflow-wrap:anywhere}.sv-board-dialog .sv-fields{grid-template-columns:repeat(auto-fit,minmax(150px,1fr))}.sv-captures{--tw-height:30vh;min-width:0}
.sv-wall{position:fixed;inset:0;width:100vw;height:100dvh;max-width:none;max-height:none;margin:0;border:0;border-radius:0;padding:14px 18px;background:var(--wx-soft,#eef3f9);color:var(--ink);overflow:hidden;cursor:none;outline:0}
.sv-wall[open]{display:grid;grid-template-rows:auto minmax(0,1fr);gap:12px}.sv-wall::backdrop{background:var(--wx-soft,#eef3f9)}
.wall-head{display:flex;align-items:baseline;gap:18px;min-width:0}.wall-head h2{margin:0;font-size:clamp(20px,2.4vw,44px);min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.wall-page{color:var(--secondary);font-size:clamp(12px,1.1vw,22px);white-space:nowrap}.wall-age{margin-left:auto;font-size:clamp(13px,1.3vw,26px);font-weight:600;white-space:nowrap}.wall-age[data-old]{color:var(--wx-warn,#b65d00)}.wall-clock{font-size:clamp(16px,1.9vw,38px);font-weight:700;font-variant-numeric:tabular-nums}
.wall-stage{display:grid;gap:12px;min-height:0;min-width:0}.wall-card{display:flex;flex-direction:column;gap:6px;min-width:0;min-height:0;overflow:hidden;border:1px solid var(--line);border-radius:16px;background:var(--surface);padding:12px 16px;--sv-paper:var(--surface)}
.wall-card[data-alert=true]{border-color:var(--danger);box-shadow:inset 5px 0 var(--danger)}.wall-card h3{margin:0;font-size:clamp(14px,1.35vw,28px);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:none}
.sv-wall .sv-frame,.sv-wall .sv-frame:has(.sv-key){height:auto;flex:1;min-height:0}.sv-wall .wx-age{font-size:clamp(11px,.9vw,18px);flex:none}
.sv-wall .sv-chart.sv-key .sv-number{font-size:min(30cqw,58cqh)}.sv-wall .sv-chart .sv-caption{font-size:clamp(11px,min(5cqw,11cqh),30px)}.sv-wall .sv-chart .sv-legend .sv-entry{font-size:clamp(11px,min(4.6cqw,9cqh),32px)}.sv-wall .sv-center .sv-number{font-size:29cqw}
.wall-hint{position:absolute;left:50%;bottom:18px;transform:translateX(-50%);background:#0b182bd9;color:#fff;border-radius:20px;padding:7px 18px;font-size:14px}
@media(max-width:900px){.wall-head{flex-wrap:wrap;gap:4px 14px}}
`))
})();
