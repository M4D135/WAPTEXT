;(()=>{
 'use strict';
 // Guides livrés avec WAPTEXT et nouveautés de la version. La page nomme un guide, Rust choisit le fichier.
 const can=key=>window.wxFeatures?.can(key)!==false,OFF='Fonction désactivée dans Réglages, Fonctionnalités.';
 icons.book='M12 6C10 4 6 4 3 5V19C6 18 10 18 12 20C14 18 18 18 21 19V5C18 4 14 4 12 6ZM12 6V20';
 let help=null,seen=false,due=0;
 const lines=()=>{const list=el('ul','gu-news');list.append(...help.news.map(text=>el('li','',text)));return list};
 // Fenêtre de choix. « Fermer » et Échap n’envoient rien.
 const sheet=el('dialog'),content=el('div','dialog-content stack'),head=el('div','between'),title=el('h2','','Ouvrir le guide'),about=el('p'),near=el('div','gu-near'),groups=el('div','gu-groups'),said=el('p','gu-said');
 const shut=button('Fermer','','link',()=>sheet.close());
 sheet.id='wxGuides';title.id='wxGuidesTitle';sheet.setAttribute('aria-labelledby',title.id);said.setAttribute('role','alert');
 head.append(title,shut);content.append(head,about,said,near,groups);sheet.append(content);document.body.append(sheet);
 function read(guide){
  if(locked()){said.textContent='Une opération est en cours. Ouvrez le guide ensuite.';return}
  said.textContent='';
  send('OpenGuide',{guide},{direct:true,prompt:'Ouverture du guide…',reply(r){
   if(!r.ok){if(sheet.open)said.textContent=r.error||'Guide non ouvert.';else notice(r.error||'Guide non ouvert.','error');return}
   sheet.close();notice(r.data.message,r.data.current?'ok':'warn')
  }})
 }
 function entry(g,kind){
  const b=button(g.title,'',kind||'link',()=>read(g.id));b.dataset.guide=g.id;b.setAttribute('aria-label',g.title+'. '+g.about);return b
 }
 function open(){
  if(!help||!can('guides'))return notice(OFF,'warn');
  if(document.querySelector('dialog[open]'))return;
  const one=help.guides.find(g=>g.pages.split(' ').includes(page))||help.guides[0];
  about.textContent='Le guide s’ouvre dans votre navigateur, sans Internet. Version '+help.version+' du '+help.date+'.';said.textContent='';
  near.replaceChildren(el('span','','Pour cet écran'),entry(one,'gradient'));
  const parts=new Map();
  for(const g of help.guides){
   if(!parts.has(g.group)){const box=el('section'),list=el('ul');box.append(el('h3','',g.group),list);parts.set(g.group,[box,list])}
   const li=el('li');li.append(entry(g),el('small','',g.about));parts.get(g.group)[1].append(li)
  }
  const every=el('li');every.append(entry({id:'index',title:'Tous les guides',about:'La liste, dans le navigateur.'}),el('small','','La liste, dans le navigateur.'));
  [...parts.values()][0][1].append(every);
  groups.replaceChildren(...[...parts.values()].map(p=>p[0]));
  sheet.showModal();content.scrollTop=0;near.querySelector('button').focus()
 }
 // Réglages : les guides et les nouveautés restent à portée après la fermeture de la carte.
 const card=el('section','card'),words=el('small'),bar=el('div','actions'),fresh=el('div');
 const guide=button('Ouvrir le guide','book','gradient',open),news=button('Voir les nouveautés','','outline',()=>{fresh.hidden=!fresh.hidden;news.setAttribute('aria-expanded',String(!fresh.hidden))});
 card.id='wxAide';card.hidden=true;fresh.id='wxAideNews';fresh.hidden=true;news.setAttribute('aria-controls',fresh.id);news.setAttribute('aria-expanded','false');
 const heading=el('h2','','Aide et nouveautés');heading.id='wxAideTitle';card.setAttribute('aria-labelledby',heading.id);
 bar.append(guide,news);card.append(heading,words,bar,fresh);queueMicrotask(()=>$('Reglages').prepend(card));
 // Tableau de bord : une carte par version, jusqu’à sa fermeture.
 const top=el('section','card gu-card'),topHead=el('div','between'),topTitle=el('h2'),done=button('Fermer les nouveautés','','outline',()=>{
  // Le bouton disparaît avec la carte : le clavier repart du choix de vue.
  seen=true;draw();$('viewsBar').querySelector('button:not([disabled])')?.focus();tell()
 });
 top.id='wxNews';top.hidden=true;topTitle.id='wxNewsTitle';top.setAttribute('aria-labelledby',topTitle.id);topHead.append(topTitle,done);top.append(topHead);
 $('viewsBar').after(top);
 // Rust inscrit la version vue. Une opération en cours fait seulement attendre.
 function tell(){
  clearTimeout(due);if(locked()){due=setTimeout(tell,300);return}
  send('NewsSeen',{},{quiet:true,direct:true,reply:r=>{if(!r.ok)notice('Les nouveautés reviendront à la prochaine ouverture. '+(r.error||''),'warn')},drop(){due=setTimeout(tell,300)}})
 }
 function draw(){
  if(!help)return;
  const guides=can('guides'),fresh_=can('news');
  card.hidden=!guides&&!fresh_;guide.hidden=!guides;news.hidden=!fresh_;if(!fresh_){fresh.hidden=true;news.setAttribute('aria-expanded','false')}
  top.hidden=!fresh_||!help.fresh||seen;if(!guides&&sheet.open)sheet.close()
 }
 window.addEventListener('wxFeaturesChanged',draw);
 window.wxAide={open,ready:()=>!!help&&can('guides'),init(data){
  if(!data?.guides)return;
  help=data;words.textContent='Guides et programme en version '+data.version+' du '+data.date+'. Les guides s’ouvrent dans votre navigateur, sans Internet.';
  topTitle.textContent='Nouveautés de la version '+data.version;fresh.replaceChildren(lines());top.append(lines());draw()
 }};
 document.head.append(el('style','',`#wxGuides{width:min(880px,calc(100vw - 32px))}#wxGuides .dialog-content{max-height:92vh;overflow:auto;gap:12px;padding:20px 24px 22px}#wxGuides p{margin:0;color:var(--secondary);font-size:13px}#wxGuides .gu-said{color:var(--wx-warn);font-weight:600}.gu-said:empty{display:none}
 .gu-near{display:flex;align-items:center;gap:12px;flex-wrap:wrap}.gu-near span:first-child{font-size:13px}.gu-groups{columns:3 230px;column-gap:26px}.gu-groups section{break-inside:avoid;margin-bottom:14px}.gu-groups h3{margin:0 0 4px;font-size:13px;color:var(--secondary)}
 .gu-groups ul{list-style:none;margin:0;padding:0}.gu-groups li{padding:3px 0}.gu-groups button{min-height:26px;padding:2px 0;text-align:left;justify-content:flex-start}.gu-groups small{display:block;color:var(--secondary);font-size:12px;line-height:1.35}
 .gu-card{padding:10px 16px;gap:4px}.gu-card .between button{min-height:29px;padding:4px 10px;font-size:12.5px}.gu-news{margin:0;padding-left:18px;font-size:13px;line-height:1.5}.gu-news li{margin:2px 0}#wxAide{gap:8px}`))
})();
