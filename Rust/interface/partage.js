;(()=>{
 'use strict';
 // Version anonyme d’une présentation ou d’un tableau : ce qui sortira, montré avant l’enregistrement.
 // `anonyme.js` remplace et masque. Ici, le rapport prend sa forme, puis revient avec ses graphiques.
 const SMALL=5,MASK='[masqué]',txt=v=>String(v??'').trim(),few=v=>typeof v==='number'&&v>0&&v<SMALL;
 const F=()=>window.wxFormat,PLACES=['site','rawSite','ou','serviceCode'];
 // Un nom d’Active Directory partagé par plusieurs sites ne désigne aucune lettre.
 function dictionary(hosts=[]){
  const sites=new Map(),names=new Set(),users=new Set(),alias=new Map();
  const code=h=>txt(h.businessSite??h.site);
  for(const h of hosts){
   for(const v of [h.name,h.fqdn])if(txt(v))names.add(txt(v));
   for(const v of [h.user,...(Array.isArray(h.relationUsers)?h.relationUsers:[])].map(txt))if(v){users.add(v);if(v.includes('\\'))users.add(v.split('\\').pop())}
   const c=code(h);if(!c||c==='?')continue;
   if(!sites.has(c))sites.set(c,{code:c,name:'',town:'',aliases:[]});
   const s=sites.get(c);s.name||=txt(h.siteName);s.town||=txt(h.siteTown);
   for(const a of [h.site,h.ouSite].map(txt))if(a&&a!==c)alias.set(a,alias.has(a)&&alias.get(a)!==c?null:c)
  }
  for(const [a,c] of alias)if(c)sites.get(c).aliases.push(a);
  return {sites:[...sites.values()],hosts:[...names],users:[...users]}
 }
 // Un pourcentage ou un petit nombre écrit dans une précision permettrait de retrouver la valeur masquée.
 const caption=(text,masked)=>txt(text).split(' · ').filter(p=>!(masked&&/%|\d/.test(p))&&!/(^|[^\d,.])[1-4]\s+\p{L}{3,}/u.test(p)).join(' · ');
 // La source et le périmètre écrits dans une couverture suivent l’en-tête : masqués.
 const prose=text=>txt(text).replace(/^(\s*Source) : .*$/gm,'$1 : masquée').replace(/^(\s*Périmètre) : .*$/gm,'$1 : masqué').replace(/(^|[^\d,.\u202f\u00a0 ]\s?|\s)[1-4](?=\s+(?:postes?|comptes?|machines?|personnes?)\b)/g,'$1moins de 5');
 function prepare(report,hosts){
  const words=dictionary(hosts),slides=report.slides||[],widgets=report.widgets;
  // Un chiffre clé ne montre pas ses lignes : elles ne sortent pas.
  const lines=w=>w.type==='number'?[]:w.rows;
  const located=w=>PLACES.includes(w.metric)||w.places;
  // Un widget de l’annuaire redit son unité dans sa précision. Le périmètre est masqué partout.
  const shorter=w=>{const own=new Set(w.info?.reread?txt(w.info.scope).split(' · '):[]);return txt(w.caption).split(' · ').filter(p=>!own.has(p)).join(' · ')};
  const content={title:report.title,stamp:report.date,scope:report.context,source:report.source,pages:[
   {title:'',items:widgets.map(w=>({title:w.title,text:w.section,rows:[...lines(w).map(r=>({label:r.label,value:r.value})),...(w.value===null?[]:[{label:'Total',value:w.value}])]}))},
   {title:'',items:widgets.map(w=>({title:'',text:shorter(w)}))},
   ...slides.map(s=>({title:s.title,notes:s.notes||'',items:s.items.filter(i=>i.kind==='text').map(i=>({title:i.title,text:prose(i.text)}))}))]};
  const {content:out,map,hidden,notes}=window.wxAnonyme.apply(content,words,{small:SMALL}),[board,notices,...pages]=out.pages;
  const letters=new Set(map.map(m=>m.letter));
  const clean=widgets.map((w,i)=>{
   const item=board.items[i],total=w.value===null?null:item.rows.pop(),rows=[];let lost=0;
   item.rows.forEach((r,n)=>{
    if(typeof r.value!=='number'){lost++;return}
    const plain=/^(non renseigné|sans |autres?\b|\[masqué\])/i.test(r.label);
    rows.push({label:located(w)&&!letters.has(r.label)&&!plain?MASK:r.label,value:w.rows[n].value})
   });
   const masked=!!total&&typeof total.value!=='number';
   const {info,places,from,...keep}=w;
   return {...keep,...(from?{from:{date:from.date,source:'',scope:''}}:{}),title:item.title||'Indicateur',section:item.text,value:masked?null:w.value,masked,rows,
    // Un arc ou une barre laisserait mesurer la ligne retirée.
    type:!lost||w.type==='number'?w.type:rows.length?'table':'number',
    caption:[masked?'Moins de 5 postes':'',caption(notices.items[i].text,masked),lost?F().plural(lost,'valeur masquée','valeurs masquées'):''].filter(Boolean).join(' · ')}
  });
  const anonymous=clean.map(({masked,...w})=>masked?{...w,masked}:w);
  // La position d’un repère désigne le site, même sous une lettre.
  let maps=0;
  const kept=slides.map((s,n)=>{
   let at=0;const items=s.items.flatMap(i=>{
    if(i.kind==='map'){maps++;return []}
    if(i.kind!=='text')return [i];
    const t=pages[n].items[at++];return [{...i,title:t.title,text:t.text}]});
   return {title:pages[n].title||'Diapo '+(n+1),items}
  }).filter((s,n)=>s.items.length||!slides[n].items.length);
  const {map:drawn,...rest2}=report;
  const result={...rest2,title:out.title,source:out.source,context:out.scope,widgets:anonymous,...(report.slides?{slides:kept.length?kept:[{title:'Diapo 1',items:[]}]}:{})};
  const leaks=window.wxAnonyme.leaks({title:result.title,stamp:'',scope:result.context,source:result.source,pages:[
   {title:'',items:anonymous.map(w=>({title:w.title,text:w.section+' · '+w.caption,rows:[...w.rows,...(w.value===null?[]:[{label:'Total',value:w.value}])]}))},
   ...(result.slides||[]).map(s=>({title:s.title,items:s.items.filter(i=>i.kind).map(i=>({title:i.title,text:i.text}))}))]},words,{small:SMALL});
  return {report:result,letters:map,hidden,notes,maps,leaks}
 }
 const table=(label,columns,rows,cls='')=>{
  const t=el('table','pt-table '+cls),head=el('tr');t.setAttribute('aria-label',label);
  for(const c of columns){const th=el('th','',c);th.scope='col';head.append(th)}
  const top=el('thead'),body=el('tbody');top.append(head);
  for(const r of rows){const tr=el('tr');for(const v of r)tr.append(el('td','',v));body.append(tr)}
  t.append(top,body);return t
 };
 const num=v=>v===null||v===undefined?'–':v.toLocaleString('fr-FR',{maximumFractionDigits:2});
 // Rend vrai seulement après un clic sur le bouton d’export. Fermer n’écrit aucun fichier.
 function preview(p,demo=false){
  return new Promise(resolve=>{
   let go=false;const r=p.report,dialog=el('dialog','pt-dialog');dialog.setAttribute('aria-label','Aperçu de la version anonyme');
   const list=el('div','pt-list');list.tabIndex=0;list.setAttribute('role','region');list.setAttribute('aria-label','Ce qui sortira');
   list.append(el('p','',[r.title,r.date,r.source,r.context].join(' · ')));
   const by=new Map(r.widgets.map(w=>[String(w.id),w]));
   const show=w=>{
    const n=el('section');n.append(el('h4','',w.title),el('strong','',w.masked?'< 5':num(w.value)),el('small','',w.caption));
    if(w.type!=='number'&&w.rows.length)n.append(table(w.title,['Libellé','Valeur'],w.rows.map(x=>[x.label,num(x.value)])));
    return n
   };
   if(r.slides)r.slides.forEach((s,i)=>{list.append(el('h3','','Diapo '+(i+1)+' · '+s.title));
    for(const item of s.items){if(item.kind){const n=el('section');n.append(el('h4','',item.title),el('p','pt-text',item.text));list.append(n)}else if(by.has(item.id))list.append(show(by.get(item.id)))}});
   else list.append(...r.widgets.map(show));
   const out=[p.hidden.hosts&&F().plural(p.hidden.hosts,'nom de poste retiré','noms de poste retirés'),p.hidden.users&&F().plural(p.hidden.users,'nom de personne retiré','noms de personne retirés'),
    p.hidden.small&&F().plural(p.hidden.small,'effectif masqué','effectifs masqués'),p.notes&&F().plural(p.notes,'page de notes retirée','pages de notes retirées'),p.maps&&F().plural(p.maps,'carte retirée','cartes retirées')].filter(Boolean);
   const cancel=button('Annuler','','link',()=>dialog.close()),ok=button('Exporter la version anonyme','download','gradient',()=>{go=true;dialog.close()});
   ok.disabled=p.leaks.length>0;
   const alarm=p.leaks.length?el('div','pt-leaks',''):null;
   if(alarm){alarm.setAttribute('role','alert');ok.dataset.why='Un nom reste visible. Corrigez-le avant d’exporter.';
    alarm.append(el('strong','','Export arrêté. Un nom ou un petit effectif reste visible.'),...[...new Set(p.leaks.map(l=>l.kind+' · '+l.excerpt))].slice(0,8).map(l=>el('div','',l)),el('span','','Corrigez le titre ou le texte concerné, puis recommencez.'))}
   const letters=el('details');letters.append(el('summary','','Correspondance des sites, '+(demo?'non gardée en démonstration':'gardée sur ce PC')+' ('+p.letters.length+')'),table('Correspondance des sites',['Dans le fichier','Code','Lieu'],p.letters.map(l=>[l.letter,l.code,l.name||'–'])));
   const body=el('div','dialog-content stack');body.append(el('h2','','Aperçu de la version anonyme'),el('p','',out.length?out.join(' · ')+'.':'Aucun nom de poste ni petit effectif dans cette sélection.'),
    ...(alarm?[alarm]:[]),list,el('small','','Quand une seule ligne est masquée, la plus petite des autres l’est aussi. Un recoupement entre deux indicateurs reste possible. Relisez les titres et les textes avant l’envoi. La correspondance ne figure jamais dans le fichier.'),letters);
   const foot=el('div','pt-foot');foot.append(cancel,ok);body.append(foot);dialog.append(body);
   dialog.onkeydown=e=>e.stopPropagation();dialog.onclose=()=>{dialog.remove();resolve(go)};document.body.append(dialog);dialog.showModal();(ok.disabled?cancel:ok).focus()
  })
 }
 // Correspondances déjà gardées, de la plus récente à la plus ancienne.
 function kept(list){
  const dialog=el('dialog','pt-dialog');dialog.setAttribute('aria-label','Correspondances gardées sur ce PC');
  const body=el('div','dialog-content stack'),close=button('Fermer','close','outline',()=>dialog.close()),foot=el('div','pt-foot');foot.append(close);
  body.append(el('h2','','Correspondances gardées sur ce PC'),el('p','',list.length?'Les dix dernières versions anonymes. Réglages permet de tout effacer.':'Aucune version anonyme exportée avec ce compte.'),
   ...list.map((k,i)=>{const d=el('details');d.open=!i;d.append(el('summary','',txt(k.at)+' · '+txt(k.title)),table('Correspondance du '+txt(k.at),['Dans le fichier','Code','Lieu'],k.map.map(l=>[l.letter,l.code,l.name||'–'])));return d}),foot);
  dialog.append(body);dialog.onclose=()=>dialog.remove();document.body.append(dialog);dialog.showModal();close.focus()
 }
 // Un titre peut citer un poste ou une personne. La page de fin ne les répète pas.
 const unnamed=(text,hosts)=>window.wxAnonyme.apply({title:text,pages:[]},{...dictionary(hosts),sites:[]},{small:SMALL}).content.title;
 window.wxPartage=Object.freeze({prepare,preview,kept,unnamed});
 document.head.append(el('style','',`
.pt-dialog{width:min(760px,94vw);max-height:92vh;padding:0;overflow:auto}
.pt-list{border:1px solid var(--line);border-radius:10px;padding:10px 14px;max-height:44vh;overflow:auto;display:flex;flex-direction:column;gap:10px;background:var(--surface)}
.pt-list :is(h3,h4,p){margin:0}.pt-list h3{border-top:1px solid var(--line);padding-top:8px;font-size:14px}.pt-list h4{font-size:13px}
.pt-list section{display:flex;flex-wrap:wrap;gap:4px 12px;align-items:baseline}.pt-list section .pt-table,.pt-list small,.pt-text{flex:1 1 100%}.pt-text{white-space:pre-wrap;overflow-wrap:anywhere}
.pt-table{width:100%;border-collapse:collapse;font-size:12px}.pt-table :is(td,th){text-align:left;padding:4px 8px;border-bottom:1px solid var(--line);overflow-wrap:anywhere}.pt-table :is(td,th):last-child{font-variant-numeric:tabular-nums}
.pt-leaks{border:1px solid var(--danger);border-radius:9px;padding:9px 12px;color:var(--danger);overflow-wrap:anywhere}
.pt-foot{display:flex;justify-content:flex-end;gap:8px;flex-wrap:wrap}.pt-dialog summary{cursor:pointer;font-weight:600;font-size:13px;margin-bottom:6px}
`))
})();
