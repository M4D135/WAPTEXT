;(() => {
 'use strict';
 // Les relevés restent en mémoire. Seuls les critères explicitement
 // enregistrés sont transmis au gestionnaire des favoris.
 const root=document.getElementById('dashboard');
 if(!root||root.dataset.ready)return;
 root.dataset.ready='1';
 const node=(type,cls='',text='')=>{
  const n=document.createElement(type);n.className=cls;n.textContent=text;return n
 };
 const box=(css,...children)=>{const n=node('div',css);n.append(...children);return n};
 const attr=(e,key,value)=>{e.setAttribute(key,String(value));return e};
 const label=(e,title)=>attr(e,'aria-label',title);
 const ico=key=>typeof window.icon==='function'?window.icon(key):node('span');
 const note=(text,kind='info')=>window.wxNotice?.(text,kind);
 function button(text,icon,cls,run){
  const n=node('button',cls);n.type='button';
  if(icon)n.append(ico(icon));
  if(text)n.append(node('span','',text));
  n.onclick=()=>{if(!locked())run()};
  return n
 }
 function input(type,id,title){
  const e=label(node('input'),title);e.type=type;e.id='dash-'+id;e.autocomplete='off';e.spellcheck=false;return e
 }
 function select(id,title){
  const e=label(node('select'),title);e.id='dash-'+id;e.title=title;return e
 }
 function field(title,e){const n=node('label','field');n.append(node('span','',title),e);return n}
 const css=node('style','',[
 '#dashboard{gap:8px;--muted:var(--secondary,#506782);--border:var(--line,#dce4ef);--ink2:var(--ink,#172e47);--accent:var(--blue,#125bbe);font-variant-numeric:tabular-nums}',
 '#dashboard .card{padding:14px 16px;gap:12px}',
 '#dashboard .db-banner.between{padding:6px 12px;gap:8px}',
 '#dashboard .db-banner .small{overflow-wrap:anywhere}',
 '#dashboard .db-refresh{color:#123c59;background:#c9faef;border-color:#a6f7e1;flex:none}',
 '#dashboard .db-refresh:hover{background:#a7f5e1}',
 '#dashboard .db-grid{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:10px}',
 '#dashboard .db-grid .db-metric{container-type:inline-size;display:flex;flex-direction:column;align-items:stretch;justify-content:space-between;min-width:0;min-height:82px;padding:9px 13px 10px;gap:5px;border:1px solid var(--border);border-radius:16px;text-align:left;color:var(--ink2);box-shadow:0 2px 6px #152c5110}',
 '#dashboard .db-grid .db-metric:is(:hover,[aria-pressed=true]){border-color:var(--tone);box-shadow:0 2px 7px color-mix(in srgb,var(--tone) 13%,transparent),inset 0 0 0 1px var(--tone)}',
 '#dashboard .db-metric .db-label,#dashboard .db-reading{display:flex;align-items:center;gap:6px;min-width:0}',
 '#dashboard .db-metric .db-reading{align-items:baseline;justify-content:space-between;flex-wrap:wrap;row-gap:0}',
 '#dashboard .db-metric strong{font-size:clamp(19px,16cqi,29px);font-weight:680;letter-spacing:-.04em;color:var(--ink2);line-height:1.08;overflow-wrap:anywhere}',
 '#dashboard .db-metric .icon-box{flex:none;width:21px;height:21px;background:var(--tint);color:var(--tone);border-radius:7px}',
 '#dashboard .db-metric .icon-box svg{width:14px;height:14px}',
 '#dashboard .db-caption{font-size:12px;line-height:1.2;color:var(--muted);white-space:normal}',
 '#dashboard .db-share{font-weight:620;font-size:12px;line-height:1.4;color:var(--tone)}',
 '#dashboard .db-meter{height:4px;background:color-mix(in srgb,var(--tone) 12%,transparent);border-radius:6px;overflow:hidden}',
 '#dashboard .db-meter>div{height:100%;border-radius:6px;background:var(--tone);background-image:linear-gradient(90deg,color-mix(in srgb,var(--tone) 76%,white),var(--tone));transform-origin:left}',
 '#dashboard .db-health{margin-inline-start:auto;display:inline-flex;align-items:center;gap:6px;font-size:11.5px;font-weight:650;line-height:1.2;color:var(--teal);white-space:nowrap}',
 '#dashboard .db-ring{width:24px;aspect-ratio:1;border-radius:50%;background:conic-gradient(var(--teal) 0 var(--ok),#df912b var(--ok) var(--updates),var(--danger) var(--updates) var(--errors),#93a2b8 var(--errors) 100%);mask:radial-gradient(closest-side,transparent 60%,#000 66%,#000 93%,transparent 100%);print-color-adjust:exact}',
 '@container(max-width:155px){#dashboard .db-health span{display:none}}',
 '@container(max-width:90px){#dashboard .db-ring{width:17px}}',
 '#dashboard .db-bands{transform-origin:left}',
 '#dashboard .db-tools{display:flex;align-items:flex-start;flex-wrap:wrap;gap:4px 14px;min-width:0}',
 '#dashboard .db-tools .db-states{min-height:31px}',
 '#dashboard .db-tools .pw-tools{display:flex;align-items:center;gap:6px;flex-wrap:wrap;margin-left:auto}',
 '#dashboard .db-tools .pw-tools button{font-size:12px;min-height:31px;padding:5px 9px}',
 '#dashboard .db-bands{display:flex;flex:1;max-width:220px;border-radius:5px;height:6px;overflow:hidden;background:var(--border);gap:2px}',
 '#dashboard .db-bands>div{min-width:2px}',
 '#dashboard .db-tools .db-versions{flex:1 1 205px;min-width:0;padding:0}',
 '#dashboard .db-versions summary{display:flex;align-items:center;gap:9px;cursor:pointer;min-height:31px;list-style:none;color:var(--muted);font-size:12px}',
 '#dashboard .db-versions summary::-webkit-details-marker{display:none}',
 '#dashboard .db-versions summary svg{width:14px;height:14px;color:var(--accent)}',
 '#dashboard .db-versions[open] summary svg{transform:rotate(90deg)}',
 '#dashboard .db-versions summary:focus-visible{outline:2px solid var(--accent);outline-offset:1px;border-radius:5px}',
 '#dashboard .db-version-keys{display:flex;flex-wrap:wrap;gap:2px 6px;margin-top:5px}',
 '#dashboard .db-version-keys button{background:transparent;color:var(--muted);gap:6px;font-size:12px;min-height:23px;padding:2px 5px;max-width:100%;white-space:nowrap;overflow:hidden}',
 '#dashboard .db-version-keys button:hover,#dashboard .db-version-keys [aria-pressed=true]{background:#e8f2ff;color:var(--accent)}',
 '#dashboard .db-version-keys b{color:var(--ink2)}',
 '#dashboard .db-swatch{display:inline-block;width:8px;height:8px;flex:none;border-radius:3px}',
 '#dashboard .db-empty{color:var(--muted);text-align:center;padding:24px 12px;font-size:13px}',
 '#dashboard .db-controls{display:grid;grid-template-columns:minmax(0,2fr) minmax(0,1fr) minmax(0,1fr) minmax(0,1.3fr) minmax(0,1.2fr) 63px;gap:9px;align-items:end}',
 '#dashboard .field>span{font-size:10px;letter-spacing:.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
 '#dashboard input,#dashboard select{font-size:12.5px;min-height:34px;padding:6px 7px}',
 '#dashboard .card.db-explorer{padding:10px 12px;gap:8px}',
 '#dashboard .db-controls .field{gap:3px}',
 '#dashboard .db-controls select,#dashboard .db-controls input{height:31px;min-height:31px;padding-block:4px}',
 '#dashboard .db-controls select{padding-right:2px;text-overflow:ellipsis}',
 '#dashboard .db-groups{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;padding:10px 12px;border:1px solid var(--border);border-left:3px solid var(--accent);border-radius:10px;background:var(--wx-soft,#f1f6ff)}',
 '#dashboard .db-group-summary{display:grid;min-width:0;flex:1 1 320px;gap:5px;font-size:13px;color:var(--ink2);overflow-wrap:anywhere}',
 '#dashboard .db-group-summary small{color:var(--muted);font-size:12px}',
 '#dashboard .db-group-labels{display:flex;gap:5px;flex-wrap:wrap;min-width:0}',
 '#dashboard .db-group-labels span{max-width:100%;padding:3px 7px;border-radius:6px;border:1px solid var(--border);background:var(--surface);color:var(--accent);font-size:12px;font-weight:600}',
 '#dashboard .db-groups button{max-width:100%;white-space:normal;min-height:32px;font-size:12px;padding:6px 9px}',
 '#dashboard .db-views{display:flex;gap:8px;flex-wrap:wrap;align-items:center}',
 '#dashboard .db-views .db-view{display:flex;align-items:center;max-width:100%;min-width:0;background:#f0f5fb;border-radius:7px}',
 '#dashboard .db-view button{background:transparent;color:#1c548a;min-height:30px;font-size:12px;padding:4px 8px;min-width:0;max-width:100%}',
 '#dashboard .db-view button span{white-space:nowrap;text-overflow:ellipsis;overflow:hidden}',
 '#dashboard .db-view button:hover{background:#e2ecf6}',
 '#dashboard .db-view button:last-child{padding:3px 6px;flex:none;color:#637c94}',
 '#dashboard .db-view button:last-child:hover{color:#a62339;background:#fcebf0}',
 '#dashboard .db-view svg{height:13px;width:13px}',
 '#dashboard .db-create{background:#f4f8fc;padding:9px;border-radius:10px;display:flex;align-items:center;gap:8px;flex-wrap:wrap}',
 '#dashboard .db-create input{flex:1;min-width:140px}',
 '#dashboard .db-bar{display:flex;align-items:center;gap:5px;flex-wrap:wrap}',
 '#dashboard .db-bar .db-nav{margin-left:auto}',
 '#dashboard .db-bar button,#dashboard .db-nav button,#dashboard .db-create button{min-height:31px;padding:6px 7px;font-size:12px}',
 '#dashboard .db-count{font-size:13px;font-weight:650;color:var(--ink2);margin-right:auto;line-height:1.15}',
 '#dashboard .db-count small{display:block;color:var(--muted);font-weight:500;line-height:1.2;font-size:11.5px}',
 '#dashboard .db-count span{color:var(--accent);font-size:15px}',
 '#dashboard .db-nav{display:flex;align-items:center;flex-wrap:wrap;gap:6px;font-size:12px;color:var(--muted)}',
 '#dashboard .db-nav input{width:58px;min-height:30px;padding:4px 6px}',
 '#dashboard .db-nav select{width:auto;min-height:30px;padding:4px 6px}',
 '#dashboard .db-nav button{padding:4px 7px}',
 '#dashboard .db-prev svg{transform:rotate(180deg)}',
 // La table défile dans l’espace restant, même avec les alertes et les filtres ouverts.
 '@media screen{#dashboard .db-table{contain:size;min-height:170px;flex:1 0 auto}}',
 '#dashboard .db-table{overflow:auto;border:1px solid var(--border);border-radius:9px;scrollbar-width:thin}',
 '#dashboard table{width:100%;border-collapse:separate;border-spacing:0;text-align:left;font-size:12px}',
 '#dashboard table td,#dashboard table th{border-bottom:1px solid #e8eef5;padding:6px 10px;white-space:nowrap;max-width:19em;overflow:hidden;text-overflow:ellipsis;background:white}',
 '#dashboard table th{position:sticky;top:0;z-index:1;background:#f1f5fb}',
 '#dashboard table th:first-child,#dashboard table td:first-child{position:sticky;left:0;box-shadow:1px 0 #e8eef5}',
 '#dashboard table th:first-child{z-index:2}',
 '#dashboard table th button,#dashboard table td button{font-size:12px;background:none;color:var(--muted);padding:0;min-height:21px;border:none;max-width:100%}',
 '#dashboard table th button:hover,#dashboard table td button,#dashboard table th[aria-sort] button{color:var(--accent)}',
 '#dashboard table td button span{overflow:hidden;text-overflow:ellipsis}',
 '#dashboard table button:focus-visible{outline-offset:0}',
 '#dashboard table tr:hover td{background:#f1f7ff;cursor:pointer}',
 '#dashboard table tr:last-child td{border-bottom:none}',
 '#dashboard .db-dot{height:8px;width:8px;border-radius:50%;display:inline-block;margin-right:8px;flex:none}',
 '#dashboard .db-dot.ok{background:#13a48d}#dashboard .db-dot.off{background:#8899ad}#dashboard .db-dot.unknown{box-sizing:border-box;border:1.5px solid #899eb6}',
 '#dashboard .db-late{color:#9a520a}#dashboard .tag{font-size:11.5px;padding:3px 7px}',
 '#dashboard .db-states{display:flex;align-items:center;flex-wrap:wrap;gap:3px 8px}',
 '#dashboard .db-states .db-quick{padding:4px 7px;border-radius:10px;min-height:29px;font-size:12px;font-weight:550;gap:4px;color:var(--muted);background:transparent;border:1px solid transparent}',
 '#dashboard .db-quick .db-dot{margin-right:1px}',
 '#dashboard .db-states .db-quick:is(:hover,[aria-pressed=true]){color:var(--accent);background:var(--wx-soft,#e9f1fc);border-color:var(--border)}',
 '#dashboard .db-quick b{font-weight:650;color:var(--ink2)}',
 '#dashboard .db-states .db-quick[aria-pressed=true]{border-color:var(--accent)}',
 '#dashboard .db-quick svg{width:15px;height:15px}',
 '@media(prefers-reduced-motion:no-preference) and (hover:hover){#dashboard .db-grid .db-metric{transition:transform .18s ease,box-shadow .18s ease,border-color .18s ease}#dashboard .db-metric:hover{transform:translateY(-2px)}#dashboard .db-metric:active{transform:scale(.986)}}',
 '@media print,(prefers-reduced-motion:reduce){#dashboard .db-grid *,#dashboard .db-bands{animation:none!important;transition:none!important;transform:none!important;opacity:1!important}}',
 '@media print{#dashboard .db-grid .db-metric{box-shadow:none;background:white;color:black;break-inside:avoid}#dashboard .db-metric :is(strong,.db-caption,.db-share){color:black!important}#dashboard .db-meter{print-color-adjust:exact}#dashboard .db-table{max-height:none;overflow:visible}}',
 '#dashboard .tag.db-error{background:#fceaf0;color:#a62339}',
 '@media(max-width:1030px){#dashboard .db-controls{grid-template-columns:minmax(0,2fr) repeat(2,minmax(0,1.1fr))}#dashboard .db-grid .db-metric{padding:8px}#dashboard .db-metric .icon-box{width:21px;height:21px}}',
 '@media(max-width:720px){#dashboard .db-grid{grid-template-columns:repeat(3,minmax(0,1fr))}#dashboard .db-controls{grid-template-columns:repeat(2,minmax(0,1fr))}#dashboard .db-tools .db-states{order:3}#dashboard .db-bar .db-nav{margin-left:0}}',
 '@media(max-width:500px){#dashboard .db-grid{grid-template-columns:repeat(2,minmax(0,1fr))}#dashboard .db-metric .icon-box{display:none}}',
 '@container(max-width:117px){#dashboard .db-metric .icon-box{display:none}#dashboard .db-share{font-size:11px}}'
 ].join('\n'));
 const clean=x=>String(x??'').trim();
 const lower=s=>clean(s).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();
 const format=new Intl.NumberFormat('fr-FR');
 const num=x=>format.format(x);
 const collator=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 const when=new Intl.DateTimeFormat('fr-FR',{year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit'});
 function time(x){
  const s=clean(x);if(!s)return NaN;
  if(/^\d{10}(?:\d{3})?$/.test(s))return Number(s)*(s.length===10?1000:1);
  const local=s.match(/^(\d\d?)[\/.](\d\d?)[\/.](\d{4})(.*)$/);
  const iso=local?local[3]+'-'+local[2].padStart(2,'0')+'-'+local[1].padStart(2,'0')+local[4]:s;
  if(!/^\d{4}-\d{2}-\d{2}(?:[ T].*)?$/.test(iso))return NaN;
  const n=Date.parse(iso);return Number.isFinite(n)?n:NaN
 }
 // Un champ absent de tout le relevé est inconnu, pas nul. Le tableau de bord
 // et la Supervision appliquent la même règle. Un parc sans audit n’a en
 // revanche aucun audit en erreur.
 const fields={online:r=>r.reach!=='unknown',offline:r=>r.reach!=='unknown',error:r=>!!r.status,upgrade:r=>!!r.status,
  stale:r=>Number.isFinite(r.contact)};
 const known=(key,list=rows)=>!list.length||!Object.hasOwn(fields,key)||list.some(fields[key]);
 const ABSENT='Donnée absente du relevé WAPT.';
 const validDays=x=>Math.max(1,Math.min(3650,Math.floor(Number(x))||30));
 function normalize(h){
  const name=clean(h.name)||clean(h.fqdn);
  const site=clean(h.businessSite??h.site);
  const status=clean(h.status).toUpperCase(),s=lower(status).replace(/[ _]+/g,'-');
  const net=lower(h.reachable);
  const reach=/^(true|1|yes|ok|reachable|connected|online|oui|joignable|en ligne)$/.test(net)?'ok':
   /^(false|0|no|ko|disconnected|unreachable|offline|non|injoignable|hors ligne)$/.test(net)?'off':'unknown';
  const error=/^(error|errors|failed|failure|erreur|echec|ko|critical|install-error|upgrade-error)$/.test(s);
  const upgrade=/^(to-upgrade|upgrade-needed|to-update|updates-needed|a-mettre-a-jour)$/.test(s);
  const state=error?'Erreur':upgrade?'Mise à jour':s==='ok'?'OK':status||'Inconnu';
  const contact=time(h.contact), inventory=time(h.inventory);
  const query=[name,h.fqdn,h.uuid,h.ip,h.os,h.user,h.model,h.version,site,h.site,h.siteName,h.siteTown,h.siteOrigin,h.ouSite,h.serviceCode,status].map(lower).join(' ');
  return {h,name,site,reach,status,state,error,upgrade,contact,inventory,query,
   version:clean(h.version),ip:clean(h.ip),user:clean(h.user),os:clean(h.os),model:clean(h.model)}
 }
 const sub=node('span','small');
 const refresh=button('Charger le parc','rotate','db-refresh',()=>{
  const api=window.wxSource;
  if(!api?.hosts){note('Connexion WAPT indisponible.','error');return}
  api.hosts(data=>{if(data&&data!==snapshot)load(data)},true)
 });
 refresh.id='dash-refresh';
 const banner=box('between db-banner',box('title-row fill',box('icon-box',ico('fleet')),box('fill',node('h2','','Inventaire WAPT'),sub)),refresh);
 const warning=node('div','note warning');warning.hidden=true;
 const grid=label(attr(box('db-grid'),'role','group'),'Indicateurs de tout le parc'),panels=new Map();
 const percentFormat=new Intl.NumberFormat('fr-FR',{style:'percent',maximumFractionDigits:1});
 const shareText=ratio=>ratio>0&&ratio<.0005?'< 0,1 %':ratio<1&&ratio>.9995?'> 99,9 %':percentFormat.format(ratio);
 const okShare=node('span'),ring=node('i','db-ring'),health=attr(box('db-health',okShare,ring),'aria-hidden',true);
 function toggleScope(key){
  scope.value=scope.value===key?'all':key;
  filter()
 }
 const metrics=[
  ['all','Total','fleet','#165ebb','#eaf3ff','Toutes les fiches du serveur'],
  ['online','Joignables','wave','#007965','#e1f7f0','Connexion indiquée par le serveur WAPT'],
  ['error','En erreur','alert','#b32b48','#fcecf1','État du poste signalé en erreur par WAPT'],
  ['upgrade','À mettre à jour','download','#85540a','#fff3d8','Postes signalés TO-UPGRADE par WAPT'],
  ['stale','Contact ancien','history','#6853ab','#f0edff','Dernier contact antérieur au seuil choisi']
 ];
 for(const [key,title,symbol,tone,tint,hint] of metrics){
  const n=button('','','db-metric',()=>{
   if(key==='all')reset();
   else toggleScope(key)
  });
  const value=node('strong'),caption=node('span','db-caption',title),bar=box(''),share=node('span','db-share');
  n.dataset.scope=key;n.title=hint;
  n.style.setProperty('--tone',tone);n.style.setProperty('--tint',tint);
  const heading=box('db-label',box('icon-box',ico(symbol)),caption);
  if(key==='all')heading.append(health);
  n.append(heading,box('db-reading',value,share),attr(box('db-meter',bar),'aria-hidden',true));
  grid.append(n);panels.set(key,{n,value,caption,bar,share,hint})
 }
 const bands=box('db-bands'),keys=box('db-version-keys'),versionCount=node('strong');
 const versions=node('details','db-versions'),versionSummary=node('summary');
 versionSummary.append(ico('right'),versionCount,bands);versions.append(versionSummary,keys);
 const query=input('search','query','Rechercher un nom, une adresse IP, un utilisateur ou un modèle');
 query.placeholder='Nom, IP, utilisateur…';query.maxLength=180;
 const site=select('site','Site'),version=select('version','Version WAPT'),status=select('status','État WAPT'),scope=select('scope','Sélection rapide');
 const days=input('number','days','Seuil d’ancienneté du dernier contact en jours');
 days.min='1';days.max='3650';days.value='30';days.title='Dernier contact de plus de ce nombre de jours';
 const scopes={all:'Tous',online:'Joignables',error:'En erreur',upgrade:'À mettre à jour',stale:'Contact ancien',anomaly:'Anomalies',offline:'Hors ligne',undated:'Sans date'};
 for(const [k,v] of Object.entries(scopes))scope.add(new Option(v,k));
 const filters=box('db-controls',field('Recherche',query),field('Site métier',site),field('Agent',version),field('État WAPT',status),field('Sélection',scope),field('Jours',days));
 const views=box('db-views'),newTitle=input('text','title','Nom du filtre');
 newTitle.maxLength=48;newTitle.placeholder='Ex. Postes à vérifier';
 const saveError=attr(node('small'),'role','status');
 const create=box('db-create',newTitle,button('Enregistrer','ok','',save),button('Annuler','','link',closeSave),saveError);
 create.hidden=true;
 const add=button('Mémoriser','plus','link',()=>{
  create.hidden=false;newTitle.focus();saveError.textContent=''
 });
 const clear=button('Effacer les filtres','close','link',reset);
 const groupCount=node('strong'),groupLabels=box('db-group-labels'),groupHint=node('small');
 const removeGroups=button('Retirer le filtre des widgets','close','outline',()=>releaseGroups(true));
 const groupBar=box('db-groups',attr(box('db-group-summary',groupCount,groupLabels,groupHint),'aria-live','polite'),removeGroups);
 groupBar.id='dash-groups';groupBar.hidden=true;
 const count=attr(node('div','db-count'),'aria-live','polite');
 const showHosts=button('Afficher dans Postes','monitor','outline',focusHosts);
 showHosts.id='dash-postes';showHosts.title='Afficher toutes les pages du résultat dans Postes. La sélection précédente sera effacée.';
 const prepare=button('Préparer le bilan Windows','windows','',()=>send('prepare'));
 const openOne=button('Ouvrir la fiche','right','soft',()=>{
  if(filtered.length===1)window.wxSource?.open?.(filtered[0].h)
 });
 openOne.hidden=true;openOne.id='dash-open-one';
 const actions=box('db-bar',count,clear,add,openOne,showHosts,prepare);
 const legend=box('db-states'),quick=new Map();
 for(const [key,dot,text] of [['online','ok','Joignables'],['offline','off','Hors ligne'],['unknown','unknown','Non renseigné'],['anomaly','','À vérifier']]){
  const n=key==='unknown'?node('small'):button('',dot?'':'alert','db-quick',()=>toggleScope(key));
  if(dot)n.append(node('i','db-dot '+dot));
  const amount=node('b');
  n.dataset.quick=key;
  n.append(text+' ',amount);legend.append(n);quick.set(key,{n,amount});
  if(key==='anomaly')n.title='Erreurs, mises à jour et contacts anciens, absents ou futurs. Chaque poste compte une fois.'
 }
 const prev=label(button('','right','db-prev outline',()=>go(page-1)),'Page précédente');
 const next=label(button('','right','outline',()=>go(page+1)),'Page suivante');
 const pageNo=input('number','page','Numéro de page');pageNo.min='1';pageNo.value='1';
 const pageCount=node('span'),size=select('size','Lignes par page');
 for(const n of [25,50,100,250])size.add(new Option(n+' lignes',String(n)));size.value='50';
 const nav=box('db-nav',size,prev,node('span','','Page'),pageNo,pageCount,next);
 actions.append(nav);
 const tools=box('db-tools',versions,legend);
 const table=node('table');label(table,'Postes de l’inventaire WAPT');
 const body=node('tbody'),row=node('tr'),thead=node('thead');
 thead.append(row);table.append(thead,body);
 const scroll=box('db-table',table);scroll.tabIndex=0;
 const columns=[['name','Poste'],['site','Site métier'],['status','État WAPT'],['version','Agent'],['contact','Dernier contact'],
  ['ip','IP'],['user','Utilisateur'],['os','Système'],['model','Modèle'],['inventory','Inventaire']];
 const headings=[];
 for(const [k,title] of columns){
  const th=node('th'),sort=button(title,'','',()=>{
   order=k===sortBy?-order:1;sortBy=k;filter()
  });
  th.scope='col';th.append(sort);row.append(th);
  headings.push({th,sort,title,k})
 }
 const empty=node('div','db-empty');
 const foot=node('small','db-description');
 const explorer=box('card db-explorer',groupBar,filters,views,create,actions,foot,scroll,empty);
 // Sans relevé, le bouton du bandeau passe dans la carte. Un seul bouton par geste.
 const absent=box('card',window.wxVide.absent('Chargez le parc pour afficher ses indicateurs, ses graphiques et son inventaire.',refresh,window.wxVide.demo()));
 root.append(css,banner,warning,absent,grid,tools,explorer);
 let snapshot=null,rows=[],filtered=[],saved=[],pendingViews=null,page=1,sortBy='name',order=1;
 let groupFilter=null,siteCount=0;
 const missing='—';
 const namesOf=items=>items.map(r=>r.name).filter(Boolean);
 function send(method){
  if(!filtered.length||!snapshot)return;
  const names=namesOf(filtered);
  if(names.length)window.wxSource?.[method]?.(names)
 }
 function focusHosts(){
  if(!snapshot||!filtered.length)return;
  const title=['Tableau de bord',groupFilter?.label,scope.value!=='all'&&scopes[scope.value],
   site.value&&'Site '+site.value,version.value&&'Agent '+version.value,status.value,
   clean(query.value)&&'Recherche'].filter(Boolean).join(' · ');
  if(!window.wxPostes?.focus?.(filtered.map(r=>r.h),title))
   note('Le parc a changé. Actualisez le tableau de bord avant d’ouvrir les résultats dans Postes.','warn')
 }
 function options(e,title,key){
  const current=e.value;
  const buckets=new Set(rows.map(r=>r[key]||missing));
  if(e===site)siteCount=buckets.size-Number(buckets.has(missing));
  const values=Array.from(buckets).sort(collator.compare);
  e.replaceChildren(new Option(title,''));
  for(const x of values)e.add(new Option(x===missing?'Non renseigné':x,x));
  if(current&&!buckets.has(current))e.add(new Option(current+' · absent',current));
  e.value=current
 }
 // Les états WAPT forment une répartition sans chevauchement. Ni l’âge
 // du contact ni la joignabilité ne changent le classement d’une fiche.
 function distribution(ok,updates,errors){
  const total=known('error')?rows.length:0,card=panels.get('all').n;
  health.hidden=!total;
  if(!total){
   okShare.textContent='';ring.removeAttribute('style');health.removeAttribute('title');
   card.removeAttribute('aria-description');return
  }
  const other=total-ok-updates-errors;
  okShare.textContent=shareText(ok/total)+' OK';
  ring.style.setProperty('--ok',100*ok/total+'%');
  ring.style.setProperty('--updates',100*(ok+updates)/total+'%');
  ring.style.setProperty('--errors',100*(total-other)/total+'%');
  health.title='États WAPT du parc · '+num(ok)+' OK · '+num(updates)+' à mettre à jour · '+num(errors)+' en erreur · '+num(other)+' autres ou inconnus';
  attr(card,'aria-description',health.title)
 }
 function overview(){
  bands.replaceChildren();keys.replaceChildren();
  const byVersion=new Map(),palette=['#165ebb','#149888','#7352bc','#da8b32','#899bb2'];
  let ok=0,updates=0,errors=0;
  for(const r of rows){
   const key=r.version||missing;byVersion.set(key,(byVersion.get(key)||0)+1);
   if(r.status==='OK')ok++;else if(r.upgrade)updates++;else if(r.error)errors++
  }
  distribution(ok,updates,errors);
  const data=Array.from(byVersion).sort((a,b)=>b[1]-a[1]||collator.compare(b[0],a[0]));
  const known=data.length-Number(byVersion.has(missing));
  versionCount.textContent='Agents WAPT · '+num(known)+(known>1?' versions':' version');
  if(data.length>5)data.splice(4,Infinity,[null,data.slice(4).reduce((sum,pair)=>sum+pair[1],0)]);
  data.forEach(([v,total],i)=>{
   const text=v===null?'Autres':v===missing?'Non renseigné':v;
   const band=box('');band.style.flexGrow=String(total);band.style.backgroundColor=palette[i];
   const percent=(100*total/rows.length).toLocaleString('fr-FR',{maximumFractionDigits:1})+' %';
   band.title=text+' · '+num(total)+' · '+percent;bands.append(band);
   const dot=node('span','db-swatch');dot.style.backgroundColor=palette[i];
   const b=button('','','',()=>{if(v===null){version.focus();return}version.value=version.value===v?'':v;filter()});
   b.title=band.title+(v===null?' · Choisir la version dans le filtre Agent':'');
   if(v!==null)b.dataset.version=v;
   b.append(dot,node('span','text-ellipsis',text),node('b','',num(total)));keys.append(b)
  })
 }
 let revealPending=false;
 function revealMetrics(){
  if(!revealPending||root.closest('[hidden]'))return;
  revealPending=false;
  if(window.wxFeatures?.can('motion')===false||matchMedia('print, (prefers-reduced-motion: reduce)').matches)return;
  // Les valeurs restent lisibles dès réception. Seules les barres et les
  // valeurs du nouveau relevé sont animées, jamais les saisies de filtres.
  const ease='cubic-bezier(.2,.8,.2,1)';
  ring.animate?.([{transform:'scale(.7) rotate(-35deg)',opacity:.3},{transform:'none',opacity:1}],{duration:420,easing:ease});
  let delay=0;
  for(const {bar,value} of panels.values()){
   bar.animate?.([{transform:'scaleX(0)'},{transform:'scaleX(1)'}],{duration:420,delay,easing:ease,fill:'backwards'});
   value.animate?.([{opacity:.55,transform:'translateY(3px)'},{opacity:1,transform:'none'}],{duration:250,delay,easing:ease,fill:'backwards'});
   delay+=30
  }
  bands.animate?.([{transform:'scaleX(0)'},{transform:'scaleX(1)'}],{duration:460,easing:ease})
 }
 function load(data){
  if(!Array.isArray(data?.hosts))return;
  // Un relevé qui arrive seul garde la page consultée et sa hauteur.
  const previous=groupFilter?.previous,place=page,top=scroll.scrollTop;
  dropGroups(true);
  snapshot=data;rows=data.hosts.filter(h=>h&&typeof h==='object').map(normalize);
  const stamp=clean(data.stamp);
  sub.textContent=[clean(data.server),clean(data.user),stamp&&'Actualisé le '+stamp].filter(Boolean).join(' · ')||'Données du serveur WAPT';
  refresh.lastElementChild.textContent='Actualiser';banner.append(refresh);absent.hidden=true;
  wxUuid.banner(warning,data,'dashboard');
  grid.hidden=explorer.hidden=tools.hidden=false;versions.hidden=legend.hidden=!rows.length;
  options(site,'Tous','site');options(status,'Tous','status');options(version,'Toutes','version');
  overview();
  if(previous){
   // Un groupe est attaché aux objets du relevé précédent. Ses références
   // sont invalides après actualisation et ne peuvent pas devenir « Tous ».
   setGroups([{title:'Groupe à actualiser',hosts:[]}]);
   // La carte vide a été écrite avant ce marquage. Elle est refaite pour parler du groupe, pas des filtres.
   groupFilter.previous=previous;groupFilter.expired=true;go(1);
   groupHint.textContent='Le relevé a changé. Sélectionnez à nouveau un groupe ou retirez le filtre pour retrouver vos critères.'
  }else{filter();if(place>1)go(place);scroll.scrollTop=top}
  revealPending=rows.length>0;
  revealMetrics()
 }
 function forget(){
  revealPending=false;
  const active=!!snapshot;
  snapshot=null;rows=[];filtered=[];page=1;sortBy='name';order=1;
  dropGroups(active);
  query.value='';scope.value='all';days.value='30';
  for(const s of [site,status,version])s.replaceChildren();
  sub.textContent='Accédez aux postes visibles avec votre compte WAPT.';
  refresh.lastElementChild.textContent='Charger le parc';absent.querySelector('.actions').prepend(refresh);absent.hidden=false;
  warning.textContent=count.textContent=foot.textContent=versionCount.textContent='';
  warning.hidden=grid.hidden=tools.hidden=versions.hidden=explorer.hidden=true;versions.open=false;
  bands.replaceChildren();keys.replaceChildren();body.replaceChildren();
  distribution(0,0,0);
  count.dataset.count='0';
  for(const p of panels.values()){p.share.textContent=p.value.textContent='';p.value.dataset.count='0';p.bar.style.width='0';p.n.title=p.hint}
  for(const {amount} of quick.values())amount.textContent='';
  closeSave()
 }
 function criteria(raw={}){
  const s=raw&&typeof raw==='object'?raw:{};
  return {title:clean(s.title).slice(0,48),query:clean(s.query).slice(0,180),site:clean(s.site).slice(0,180),
   version:clean(s.version).slice(0,180),status:clean(s.status).slice(0,180),
   scope:Object.hasOwnProperty.call(scopes,s.scope)?s.scope:'all',days:validDays(s.days)}
 }
 function run(raw){
  const f=criteria(raw);
  if(!snapshot){window.wxSource?.hosts?.(data=>{if(data!==snapshot)load(data);if(snapshot)run(f)});return}
  for(const [el,key] of [[site,'site'],[version,'version'],[status,'status']]){
   const value=f[key];
   if(value&&!Array.from(el.options).some(o=>o.value===value))el.add(new Option(value+' · absent',value));
   el.value=value
  }
  query.value=f.query;scope.value=f.scope;days.value=String(f.days);
  closeSave();filter()
 }
 function currentCriteria(){
  return {query:query.value,site:site.value,version:version.value,status:status.value,scope:scope.value,days:validDays(days.value)}
 }
 function dropGroups(notify){
  groupFilter=null;
  groupBar.hidden=true;groupLabels.replaceChildren();groupCount.textContent=groupHint.textContent='';
  add.disabled=false;add.title='';
  if(notify)window.dispatchEvent(new CustomEvent('wxGroupsReset'))
 }
 function releaseGroups(notify){
  if(!groupFilter)return;
  const previous=groupFilter.previous;
  dropGroups(notify);
  run(previous)
 }
 function setGroups(groups,mode='union'){
  if(!snapshot||!Array.isArray(groups))return;
  // Le rendu des widgets vide aussi sa sélection lors du rechargement.
  if(!groups.length){if(!groupFilter?.expired)releaseGroups(false);return}
  // Rapprochement par référence dans le seul relevé actif. Des noms identiques,
  // UUID absents ou références d'un ancien relevé ne doivent rien ajouter.
  const first=!groupFilter,previous=groupFilter?.previous||currentCriteria();
  const all=mode==='intersection',members=new Set(),titles=[];
  for(const [index,g] of groups.entries()){
   const hosts=Array.isArray(g?.hosts)?g.hosts:[];
   if(all&&index){
    const part=new Set(hosts);
    for(const host of members)if(!part.has(host))members.delete(host)
   }else for(const host of hosts)members.add(host);
   titles.push(clean(g?.title)||'Groupe '+(index+1))
  }
  const included=new Set(rows.filter(r=>members.has(r.h)).map(r=>r.h));
  groupFilter={included,previous,label:titles.join(all?' ∩ ':' ∪ ')};
  const total=included.size;
  const modeName=titles.length===1?'1 groupe':num(titles.length)+' groupes · '+(all?'Intersection (tous)':'Union (au moins un)');
  groupCount.textContent=modeName+' · '+num(total)+(total>1?' postes':' poste');
  groupLabels.replaceChildren(...titles.map(t=>node('span','',t)));
  groupHint.textContent='Les filtres précédents sont suspendus. Affinez le tableau ci-dessous ou retirez le filtre des widgets pour les retrouver.';
  groupBar.hidden=false;
  add.disabled=true;add.title='Retirez le filtre des widgets pour mémoriser les critères du tableau.';
  if(first)run({days:previous.days});else filter()
 }
 function reset(){dropGroups(true);run({days:validDays(days.value)})}
 function closeSave(){create.hidden=true;newTitle.value='';saveError.textContent=''}
 function showViews(){
  views.replaceChildren();views.hidden=!saved.length;
  for(const item of saved){
   const use=button(item.title,'','',()=>run(item));use.title=item.title;
   const remove=label(button('','close','',()=>persist(saved.filter(e=>item!==e))),'Supprimer le filtre '+item.title);
   views.append(box('db-view',use,remove))
  }
 }
 function restoreViews(items){
  saved=(Array.isArray(items)?items:[]).slice(0,20).map(criteria).filter(v=>v.title);
  pendingViews=null;showViews();closeSave()
 }
 function persist(items){
  if(!window.wxSource?.saveViews){note('Enregistrement des filtres indisponible.','warn');return}
  if(pendingViews)return;
  pendingViews=items.map(criteria);saveError.textContent='';
  if(window.wxSource.saveViews(pendingViews)===false)pendingViews=null
 }
 function viewsResult(response){
  const proposed=pendingViews;pendingViews=null;
  if(!proposed)return;
  if(!response.ok){
   const reason='Filtres non enregistrés. '+(response.error||'Vérifiez les droits d’écriture.');
   saveError.textContent=reason;note(reason,'error');return
  }
  restoreViews(response.data?.views??proposed);
  note(response.data?.message||'Filtres enregistrés.','ok')
 }
 function save(){
  const title=clean(newTitle.value);
  if(!title||saved.some(v=>lower(v.title)===lower(title))){
   saveError.textContent=title?'Ce nom est déjà utilisé.':'Donnez un nom au filtre.';newTitle.focus();return
  }
  if(saved.length>=20){saveError.textContent='Limite de 20 filtres. Retirez un filtre pour en ajouter un autre.';return}
  persist([...saved,criteria({title,...currentCriteria()})])
 }
 function inScope(r,mode,limit,now=Date.now()){
   const online=r.reach==='ok',old=r.contact<now-limit*86400000;
   return !(mode==='online'&&!online||mode==='error'&&!r.error||mode==='upgrade'&&!r.upgrade||mode==='stale'&&!old||
      mode==='offline'&&r.reach!=='off'||mode==='undated'&&Number.isFinite(r.contact)||
      mode==='anomaly'&&!(old||r.error||r.upgrade||!Number.isFinite(r.contact)||r.contact>now+86400000));
 }
 function filter(){
  if(!snapshot)return;
  const now=Date.now(),limit=validDays(days.value),cutoff=now-limit*86400000;
  const totals={all:rows.length,online:0,offline:0,unknown:0,anomaly:0,error:0,upgrade:0,stale:0};
  const terms=lower(query.value).split(/\s+/).filter(Boolean),mode=scope.value;
  const standard=rows.filter(r=>{
   const online=r.reach==='ok',old=r.contact<cutoff;
   if(online)totals.online++;
   else if(r.reach==='off')totals.offline++;
   else totals.unknown++;
   if(inScope(r,'anomaly',limit,now))totals.anomaly++;
   if(r.error)totals.error++;
   if(r.upgrade)totals.upgrade++;
   if(old)totals.stale++;
   if(!inScope(r,mode,limit,now))return false;
   return (!site.value||site.value===(r.site||missing))&&(!status.value||status.value===(r.status||missing))&&
    (!version.value||version.value===(r.version||missing))&&terms.every(t=>r.query.includes(t))
  });
  // Les widgets restent indépendants de leurs propres groupes. Seuls le
  // tableau, sa pagination et les deux transferts utilisent leur combinaison.
  filtered=groupFilter?standard.filter(r=>groupFilter.included.has(r.h)):standard;
  for(const [key,p] of panels){
   const read=known(key),value=read?totals[key]:'';
   if(p.value.dataset.count!==String(value)||!p.value.textContent){
    p.value.textContent=read?num(value):'—';p.value.dataset.count=String(value)
   }
   const ratio=rows.length?value/rows.length:0;
   p.bar.style.width=100*ratio+'%';
   p.share.textContent=key==='all'?(siteCount>0?num(siteCount)+(siteCount>1?' sites':' site'):''):
    !rows.length||!read?'—':shareText(ratio);
   p.n.title=p.hint+' · '+(read?num(value)+' sur '+num(rows.length)+' fiches du parc. ':ABSENT+' ')+(key==='all'?'Effacer tous les filtres.':mode===key?'Retirer cette sélection.':'Filtrer les résultats.');
   attr(p.n,'aria-pressed',mode===key&&!(groupFilter&&key==='all'));
   if(key==='stale')p.caption.textContent='Contact > '+limit+' j'
  }
  for(const [key,{n,amount}] of quick){
   amount.textContent=known(key)?num(totals[key]):'—';
   if(key!=='unknown')attr(n,'aria-pressed',mode===key)
  }
  for(const b of keys.children)attr(b,'aria-pressed',b.dataset.version===version.value);
  for(const {th,k,title,sort} of headings){
   if(k===sortBy)attr(th,'aria-sort',order===1?'ascending':'descending');else th.removeAttribute('aria-sort');
   sort.firstElementChild.textContent=title+(k===sortBy?(order===1?' ↑':' ↓'):'')
  }
  const numeric=sortBy==='contact'||sortBy==='inventory';
  filtered.sort((a,b)=>{
   const x=a[sortBy],y=b[sortBy];
   if(numeric){
    if(!Number.isFinite(x)||!Number.isFinite(y))return Number.isFinite(y)?1:Number.isFinite(x)?-1:0;
    return order*(x-y)
   }
   return order*collator.compare(x,y)
  });
  count.replaceChildren(node('span','',num(filtered.length)),' / '+num(rows.length)+' fiches');
  if(filtered.length>Number(size.value))count.append(node('small','','Actions sur toutes les pages'));
  count.dataset.count=String(filtered.length);
  showHosts.disabled=!filtered.length;
  openOne.hidden=filtered.length!==1||!filtered[0].name;
  prepare.disabled=!filtered.some(r=>r.name);
  clear.disabled=!(groupFilter||terms.length||site.value||version.value||status.value||mode!=='all');
  const missingNames=filtered.reduce((n,r)=>n+Number(!r.name),0);
  foot.textContent=[mode==='anomaly'?'Les anomalies regroupent les erreurs, mises à jour et contacts anciens, absents ou futurs.':'',
   missingNames?num(missingNames)+' fiche(s) sans nom exclue(s) du bilan Windows.':''].filter(Boolean).join(' ');
  foot.hidden=!foot.textContent;
  window.wxPanorama?.render(snapshot,standard,limit);
  window.wxSupervision?.refresh();
  go(1)
 }
 // Zéro poste reçu, groupe périmé ou critères trop stricts : trois causes, trois gestes.
 function vacancy(){
  if(!rows.length)return window.wxVide.none();
  if(groupFilter?.expired)return {title:'Groupe fermé après l’actualisation',image:'fleet',
   text:'Le relevé a changé. Choisissez à nouveau un groupe dans les widgets ou revenez au parc.',
   actions:[{label:'Revenir au parc complet',image:'fleet',main:true,run:reset}]};
  return {title:'Aucun poste ne correspond aux critères',image:'scan',
   text:num(rows.length)+(rows.length>1?' postes sont masqués':' poste est masqué')+' par la recherche ou les filtres.',actions:[clear]}
 }
 function go(n){
  const per=Number(size.value),pages=Math.max(1,Math.ceil(filtered.length/per));
  page=Math.max(1,Math.min(pages,Math.floor(Number(n))||1));
  pageNo.max=String(pages);pageNo.value=String(page);
  pageCount.textContent='sur '+num(pages);prev.disabled=page===1;next.disabled=page===pages;
  scroll.hidden=!filtered.length;empty.hidden=!!filtered.length;nav.hidden=!filtered.length;
  // La carte emprunte le bouton de la barre. Une fois rendu il est grisé : le focus va à la recherche.
  const card=!filtered.length&&snapshot?vacancy():null,lent=!!card?.actions.includes(clear),focused=document.activeElement===clear;
  clear.className=lent?'gradient':'link';
  if(!lent&&clear.parentElement!==actions){count.after(clear);if(focused)query.focus()}
  window.wxVide.into(empty,card);
  const fragment=document.createDocumentFragment(),cutoff=Date.now()-validDays(days.value)*86400000;
  for(const r of filtered.slice((page-1)*per,page*per)){
   const tr=node('tr');
   window.wxActions?.bind(tr,r.h);
   tr.onclick=()=>{if(!locked())window.wxSource?.open?.(r.h)};
   for(const [k] of columns){
    const c=node('td');
    if(k==='name'){
     const dot=node('i','db-dot '+r.reach),hint=({ok:'Joignable',off:'Hors ligne',unknown:'Joignabilité inconnue'})[r.reach];
     dot.title=hint;
     const b=button(r.name||'Sans nom','','',()=>{});
     b.title=(clean(r.h.fqdn)||r.name)+' · '+hint;label(b,b.title);
     c.append(dot,b)
    }else if(k==='status'){
     const tone=r.error?'db-error':r.upgrade?'warn':r.status==='OK'?'ok':'';
     c.append(node('span','tag '+tone,r.state));c.title=r.status||'État absent'
    }else if(k==='contact'||k==='inventory'){
     c.textContent=Number.isFinite(r[k])?when.format(r[k]):'—';
     if(k==='contact'&&r[k]<cutoff)c.className='db-late'
    }else{c.textContent=r[k]||'—';c.title=k==='site'?[r.h.siteName,r.h.siteOrigin,r.h.siteIssue,r.h.site&&'AD · '+r.h.site].filter(Boolean).join(' / '):r[k]}
    tr.append(c)
   }
   fragment.append(tr)
  }
  body.replaceChildren(fragment);scroll.scrollTop=0
 }
 newTitle.onkeydown=e=>{
  if(e.key==='Escape')closeSave();
  if(e.key==='Enter'){e.preventDefault();save()}
 };
 query.oninput=filter;
 for(const control of [site,version,status,scope,size])control.onchange=filter;
 days.onchange=()=>{days.value=String(validDays(days.value));filter()};
 pageNo.onchange=()=>go(pageNo.value);
 for(const control of [days,pageNo])control.onkeydown=e=>{if(e.key==='Enter')control.blur()};
 window.addEventListener('wxData',e=>load(e.detail));
 window.addEventListener('wxAutoRefresh',e=>{
  if(!groupFilter||groupFilter.expired)return;
  e.preventDefault();e.detail.reason='Un groupe est coché dans les graphiques.';
  e.detail.mark=groupFilter.label+' '+groupFilter.included.size
 });
 // wxPage précède la mise à jour des attributs hidden. Attendre la fin
 // du changement de vue pour présenter une seule fois le nouveau relevé.
 window.addEventListener('wxPage',e=>{if(e.detail==='Parc')queueMicrotask(revealMetrics)});
 document.getElementById('viewServer').addEventListener('click',()=>queueMicrotask(revealMetrics));
 window.addEventListener('wxSitesChanged',({detail})=>{
  if(!snapshot||detail!==snapshot)return;
  // Les groupes ont conservé leurs fiches. Un code disparu reste un filtre sans résultat.
  rows=rows.map(r=>normalize(r.h));
  options(site,'Tous','site');filter()
 });
 window.addEventListener('wxLogout',forget);
 window.addEventListener('wxClear',forget);
 window.addEventListener('wxViews',e=>restoreViews(e.detail));
 window.wxDashboard={run,setGroups,viewsResult,saved:()=>saved.map(criteria),
  scope:()=>({snapshot,rows:filtered,criteria:currentCriteria(),days:validDays(days.value),group:groupFilter?.label||'',
   expired:!!groupFilter?.expired}),
  reset,filters,groupBar,normalize,inScope,scopes,known,absent:ABSENT};
 forget();showViews()
})();
