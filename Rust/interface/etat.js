;(()=>{
 'use strict';
 // État de WAPTEXT : Rust lit ce PC et juge chaque ligne. La page ouvre l’écran concerné et n’écrit rien.
 const on=()=>window.wxFeatures?.can('appState')!==false,WORDS={ok:'OK',check:'À vérifier',none:'–'};
 const LINES={
  folder:['Dossier local','Pack'],server:['Serveur WAPT','server'],client:['Client WAPT','ClientWapt'],master:['Fichier maître','Pack'],
  places:['Sites et codes','Lieux'],certificates:['Certificats','ClientWapt'],features:['Fonctionnalités','Reglages']
 };
 let ready=false,rows=null,version='',at=0,due=0,asking=false,more=false,chosen=null,fleet=false;
 const card=el('section','card et-card'),head=el('div','between'),title=el('h2','','État de WAPTEXT'),read=el('small'),list=el('ul','et-list'),trouble=el('div','ws-alert'),bar=el('div','actions');
 const toggle=button('État de WAPTEXT','','outline',()=>{chosen=card.hidden;draw();if(!card.hidden)title.focus()});
 const again=button('Actualiser','rotate','outline',()=>ask()),copy=button('Copier le bilan','copy','outline',()=>transfer(report(),'Bilan copié. Il ne contient que des états et des nombres.'));
 card.id='wxEtat';card.hidden=true;title.tabIndex=-1;title.id='wxEtatTitle';card.setAttribute('aria-labelledby',title.id);
 toggle.id='wxEtatToggle';toggle.hidden=true;toggle.setAttribute('aria-controls',card.id);
 trouble.hidden=true;trouble.setAttribute('role','status');
 bar.append(read,again,copy);head.append(title,bar);card.append(head,trouble,list);
 $('viewsBar').querySelector('.segment').after(toggle);$('viewsBar').after(card);
 function transfer(text,done){send('Copy',{text},{direct:true,reply:r=>notice(r.ok?done:r.error||'Copie impossible.',r.ok?'ok':'error')})}
 function features(){
  const off=(window.wxFeatures?.list()||[]).filter(f=>f.off),shipped=off.filter(f=>f.shipped).length,n=off.length-shipped;
  const text=(n?window.wxFormat.plural(n,'fonction désactivée','fonctions désactivées'):'Aucune fonction désactivée')+(shipped?' · '+window.wxFormat.plural(shipped,'livrée éteinte','livrées éteintes'):'');
  return {id:'features',state:'ok',text,brief:text.toLowerCase()}
 }
 const all=()=>rows?[...rows,features()]:[];
 function report(){
  return ['État de WAPTEXT '+version+' · '+window.wxFormat.date(Date.now(),{relative:false}),...all().map(r=>LINES[r.id][0]+' : '+WORDS[r.state]+' · '+r.brief)].join('\r\n')
 }
 function reach(id){const to=LINES[id][1];if(to==='server')$('apiOpen').click();else show(to)}
 function line(r){
  const [name,to]=LINES[r.id],li=el('li'),go=button(r.state==='check'?'Corriger':'Voir','','link',()=>reach(r.id));
  li.dataset.state=r.state;li.dataset.id=r.id;go.setAttribute('aria-label',go.textContent.trim()+' · '+name);
  if(to!=='server'&&window.wxFeatures?.can(to)===false){go.disabled=true;go.title=go.dataset.why='Écran désactivé dans Réglages, Fonctionnalités.'}
  li.append(el('b','',name),el('em','',WORDS[r.state]),el('span','',r.text),go);return li
 }
 function draw(){
  const shown=ready&&on();
  toggle.hidden=!shown;card.hidden=!shown||!(chosen??!fleet);toggle.setAttribute('aria-expanded',String(!card.hidden));
  if(!shown)return;
  const n=all().filter(r=>r.state==='check').length;
  toggle.dataset.state=n?'check':'';toggle.querySelector('span').textContent='État de WAPTEXT'+(n?' · '+n+' à vérifier':'');
  read.replaceChildren(at?window.wxFormat.readNode(at):'Lecture de ce PC…');copy.disabled=!rows;
  // Le bouton suivi au clavier garde le focus après une relecture.
  const held=document.activeElement?.closest?.('#wxEtat li')?.dataset.id;
  list.replaceChildren(...all().map(line));
  if(held)list.querySelector('[data-id="'+held+'"] button')?.focus()
 }
 function ask(){
  clearTimeout(due);
  if(!ready||!on())return;
  // Le parc est arrivé pendant la lecture : elle ne le connaît pas, une autre suit.
  if(asking){more=true;return}
  if(locked()){due=setTimeout(ask,300);return}
  more=false;asking=send('AppState',{},{quiet:true,direct:true,own:true,reply(r){
   asking=false;trouble.hidden=r.ok;
   if(r.ok){rows=r.data.rows.filter(x=>LINES[x.id]);version=String(r.data.version).replace(/\.(\d+)$/,'-$1');at=Date.now()}
   else trouble.textContent='État non relu. '+(r.error||'');
   draw();if(more)ask()
  },drop(){asking=false;if(more||!rows)due=setTimeout(ask,300)}})
 }
 // Fichier maître refusé au lancement. Le bandeau reste jusqu’à la fermeture de WAPTEXT.
 function refused(alert,reason){
  if(!on())return;
  const actions=el('div','actions');
  actions.append(button('Ouvrir l’emplacement','folder','outline',()=>send('OpenMaster')),
   button('Copier le diagnostic','copy','outline',()=>transfer('WAPTEXT '+version_()+' · fichier maître refusé · '+window.wxFormat.date(Date.now(),{relative:false})+'\r\n'+reason,'Diagnostic copié, sans le contenu du fichier.')));
  alert.append(actions)
 }
 const version_=()=>version||/3\.\d+-\d+/.exec(document.querySelector('.brand span').textContent)?.[0]||'';
 // Client WAPT : dates de fin des certificats publics du profil enregistré.
 function dates(n,found){
  if(!found||window.wxFeatures?.can('certDates')===false)return;
  const box=el('section','card et-dates'),facts=el('dl','pk-facts'),bar=el('div','actions');
  box.append(el('h2','','Dates de fin des certificats'),el('p','','Certificats publics du serveur enregistré dans ce profil. Aucune clé privée n’est ouverte. La date passe en orange à moins de 30 jours de la fin.'));
  for(const c of found){
   const ca=c.kind==='ca',dd=el('dd'),say=(...parts)=>dd.append(...parts.filter(Boolean)),when=()=>window.wxFormat.dateNode(c.end);
   dd.dataset.state=c.state;
   if(c.state==='none')say(ca?'Autorités de confiance de Windows. Aucun fichier à surveiller.':'Aucun certificat personnel déclaré.');
   else if(c.state==='network')say('Sur un partage réseau. La date se lit sur demande.');
   else if(!c.end)say('– inconnu',el('small','',(c.reason||'La date de fin de ce fichier ne se lit pas.')+' La connexion ne change pas.'));
   else{
    say({ok:'Valable jusqu’au ',soon:'Expire bientôt : ',expired:'Expiré : ',early:'Pas encore valable. Fin : '}[c.state],when());
    const more=c.state==='soon'?'Préparez le renouvellement avant cette date.':c.state==='expired'?(ca?(c.other?'Un autre certificat du même fichier est valable. La connexion reste possible.':'La connexion est refusée tant que ce fichier n’est pas remplacé.'):'La signature est refusée. La connexion Windows n’en dépend pas.'):c.state==='early'?'Vérifiez la date et l’heure de ce PC.':'';
    if(more)say(el('small','',more))
   }
   facts.append(el('dt','',ca?'Autorité du serveur':'Certificat personnel'),dd)
  }
  if(!found.length)facts.append(el('dt','','Certificats'),el('dd','','– Enregistrez d’abord le serveur dans « Serveur et certificat ».'));
  if(found.some(c=>c.state==='network')){const b=button('Lire la date sur le partage','','outline');b.dataset.op='dates';bar.append(b)}
  bar.append(button('Serveur et certificat','settings','outline',()=>$('apiOpen').click()));
  box.append(facts,bar);n.append(box)
 }
 // Client WAPT : ce que le dernier contrôle a lu. Une valeur absente reste « – », sans alerte.
 const READY={ready:['Prêt','ok'],version:['Version manquante','warn'],commands:['Commandes manquantes','warn'],unknown:['Indéterminé','']};
 function client(n,c){
  const card=n.querySelector('.client-card');if(!card||!c)return;
  const F=window.wxFormat,[word,tone]=READY[c.state]||READY.unknown,badge=el('span','tag '+tone,word),checked=el('p','et-checked');
  badge.id='clientState';
  const heading=card.querySelector('h2'),top=el('div','between');heading.before(top);top.append(heading,badge);
  checked.append('Dernier contrôle : ',c.at?F.dateNode(c.at):'Jamais contrôlé');
  top.after(checked);
  const facts=el('dl','pk-facts'),fact=(name,...value)=>{const dd=el('dd');dd.append(...value.filter(Boolean));facts.append(el('dt','',name),dd)};
  if(!c.found)fact('Client',c.reason||'–',el('small','','Installez l’agent WAPT ou choisissez l’exécutable ci-dessous.'));
  else{
   const has=arr(c.commands).filter(x=>x.found).map(x=>x.name),lacks=arr(c.commands).filter(x=>!x.found).map(x=>x.name);
   fact('Chemin',c.path);
   fact('Origine',c.session?'Votre choix':c.origin,c.session&&el('span','tag blue','Session uniquement'));
   fact('Version',c.version||'–');
   fact('Commandes disponibles',has.join(', ')||'–');
   for(const name of lacks)fact(name,'–',el('small','','Absente de l’aide de ce client.'));
   fact('Dernier test',c.at?F.dateNode(c.at):'–',c.at&&el('small','','Retenu jusqu’à la fermeture de WAPTEXT.'));
   if(c.reason)fact('Remarque',c.reason)
  }
  checked.after(facts)
 }
 window.addEventListener('wxPage',e=>{if(e.detail==='Parc')queueMicrotask(ask)});
 window.addEventListener('wxData',()=>{fleet=true;draw();ask()});
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>{fleet=false;draw()});
 window.addEventListener('wxFeaturesChanged',()=>{draw();if(!at)ask()});
 window.wxEtat={init(data){ready=data.appState!==undefined;if(data.appState===false){draw();return}draw();ask()},refused,dates,client};
 document.head.append(el('style','',`.et-card{padding:10px 16px;gap:6px}.et-card .actions{align-items:center;gap:8px}.et-card .actions button{min-height:29px;padding:4px 10px;font-size:12.5px}.et-list{list-style:none;margin:0;padding:0}.et-list li{display:grid;grid-template-columns:132px 82px minmax(0,1fr) auto;align-items:center;gap:2px 12px;min-height:31px;border-top:1px solid var(--line)}
 .et-list b{font-size:13px}.et-list em{font-style:normal;font-size:12.5px;font-weight:600;color:var(--secondary)}.et-list [data-state=ok] em{color:var(--teal)}.et-list [data-state=check] em,#wxEtatToggle[data-state=check]{color:var(--wx-warn)}
 .et-list span{font-size:12.5px;line-height:1.4;overflow-wrap:anywhere;user-select:text}.et-list button{min-height:27px;padding:3px 8px;font-size:12.5px}.et-list button span{font-size:inherit}
 #viewsBar #wxEtatToggle{margin-right:auto}.client-card .pk-facts dd{overflow-wrap:anywhere;user-select:text}.client-card .pk-facts small{display:block;color:var(--secondary)}.client-card .pk-facts .tag{margin-left:8px}.client-card .et-checked{font-size:12.5px;color:var(--secondary)}.et-dates dd small{display:block;color:var(--secondary)}.et-dates dd:is([data-state=soon],[data-state=expired],[data-state=early]){color:var(--wx-warn);font-weight:600}.et-dates dd[data-state=expired]{color:var(--danger)}.et-dates dd small{font-weight:400}
 .master-refused{margin-bottom:12px}@media(max-width:760px){.et-list li{grid-template-columns:minmax(0,1fr) auto auto;padding:5px 0}.et-list span{grid-column:1/-1;grid-row:2}}`))
})();
