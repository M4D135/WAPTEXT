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
 '#dashboard .db-headline{display:flex;align-items:center;flex-wrap:wrap;gap:4px 10px}#dashboard .db-headline h2{margin:0}',
 '#dashboard .db-live{flex:none;font-size:12.5px;font-weight:600;color:var(--accent)}',
 // Les trois étapes avant la première lecture.
 '#dashboard .db-steps{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fit,minmax(min(215px,100%),1fr));gap:10px;width:min(820px,100%);text-align:left}',
 '#dashboard .db-steps li{display:grid;grid-template-columns:24px minmax(0,1fr) auto;align-items:center;align-content:start;gap:2px 9px;padding:9px 12px;border:1px solid var(--border);border-radius:11px;background:var(--wx-soft)}',
 '#dashboard .db-steps i{display:grid;place-items:center;width:22px;height:22px;border:1px solid var(--muted);border-radius:50%;font-style:normal;font-size:12px;font-weight:700;color:var(--muted)}',
 '#dashboard .db-steps b{font-size:13px;color:var(--ink2)}#dashboard .db-steps em{font-style:normal;font-size:12px;font-weight:600;color:var(--muted)}',
 '#dashboard .db-steps small{grid-column:2/-1;font-size:12px;line-height:1.4;overflow-wrap:anywhere}',
 '#dashboard .db-steps [data-state=done] :is(i,em){color:var(--teal);border-color:currentColor}#dashboard .db-steps [data-state=fix]{border-color:var(--danger)}#dashboard .db-steps [data-state=fix] :is(i,em){color:var(--danger);border-color:currentColor}',
 // Première lecture : les titres sont en place, les valeurs arrivent.
 '#dashboard [aria-busy=true] :is(strong,.db-share){color:transparent;background:var(--wx-grid);border-radius:6px;min-height:1em;width:64%}#dashboard [aria-busy=true] .db-share{width:82%}',
 '#dashboard .db-declared{margin:0;font-size:12.5px;line-height:1.45;color:var(--muted)}#dashboard .db-declared b{color:var(--ink2)}',
 '#dashboard .db-refresh{flex:none}',
 '#dashboard .db-grid{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:12px}',
 '#dashboard .db-cell{position:relative;display:grid;min-width:0}#dashboard .db-cell>.df-ask{position:absolute;right:7px;bottom:16px}#dashboard .db-grid .db-metric{container-type:inline-size;display:flex;flex-direction:column;align-items:stretch;justify-content:space-between;min-width:0;min-height:82px;padding:9px 13px 10px;gap:5px;border:1px solid var(--border);border-radius:16px;text-align:left;color:var(--ink2);box-shadow:0 2px 6px #152c5110}',
 '#dashboard .db-grid .db-metric:hover{border-color:var(--tone);box-shadow:0 2px 7px color-mix(in srgb,var(--tone) 13%,transparent),inset 0 0 0 1px var(--tone)}',
 '#dashboard .db-metric .db-label,#dashboard .db-reading{display:flex;align-items:center;gap:6px;min-width:0}',
 '#dashboard .db-metric .db-reading{align-items:baseline;justify-content:space-between;flex-wrap:wrap;row-gap:0}',
 '#dashboard .db-metric strong{font-size:clamp(19px,16cqi,29px);font-weight:680;letter-spacing:-.04em;color:var(--ink2);line-height:1.08;overflow-wrap:anywhere}',
 '#dashboard .db-metric .icon-box{flex:none;width:21px;height:21px;background:var(--tint);color:var(--tone);border-radius:7px}',
 '#dashboard .db-metric .icon-box svg{width:14px;height:14px}',
 '#dashboard .db-caption{font-size:12px;line-height:1.2;color:var(--muted);white-space:normal}',
 '#dashboard .db-share{padding-right:22px;font-weight:620;font-size:12px;line-height:1.4;color:var(--tone)}',
 '#dashboard .db-meter{height:4px;background:color-mix(in srgb,var(--tone) 12%,transparent);border-radius:6px;overflow:hidden}',
 '#dashboard .db-meter>div{height:100%;border-radius:6px;background:var(--tone);background-image:linear-gradient(90deg,color-mix(in srgb,var(--tone) 76%,white),var(--tone));transform-origin:left}',
 '#dashboard .db-health{margin-inline-start:auto;display:inline-flex;align-items:center;gap:6px;font-size:11.5px;font-weight:650;line-height:1.2;color:var(--teal);white-space:nowrap}',
 '#dashboard .db-ring{width:24px;aspect-ratio:1;border-radius:50%;background:conic-gradient(var(--wx-d2,var(--teal)) 0 var(--ok),var(--wx-d4,#df912b) var(--ok) var(--updates),var(--wx-d5,var(--danger)) var(--updates) var(--errors),var(--wx-d8,#93a2b8) var(--errors) 100%);mask:radial-gradient(closest-side,transparent 60%,#000 66%,#000 93%,transparent 100%);print-color-adjust:exact}',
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
 '#dashboard .db-version-keys button:hover{background:#e8f2ff;color:var(--accent)}',
 '#dashboard .db-version-keys b{color:var(--ink2)}',
 '#dashboard .db-swatch{display:inline-block;width:8px;height:8px;flex:none;border-radius:3px;background:var(--tone)}',
 '#dashboard .db-empty{color:var(--muted);text-align:center;padding:24px 12px;font-size:13px}',
 '#dashboard .db-controls{display:grid;grid-template-columns:minmax(0,2fr) minmax(0,1fr) minmax(0,1fr) minmax(0,1.3fr) minmax(0,1.2fr) 63px;gap:9px;align-items:end}',
 '#dashboard .field>span{font-size:10px;letter-spacing:.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
 '#dashboard input,#dashboard select{font-size:12.5px;min-height:34px;padding:6px 7px}',
 '#dashboard .card.db-explorer{padding:10px 12px;gap:8px}',
 '#dashboard .db-controls .field{gap:3px}',
 '#dashboard .db-controls select,#dashboard .db-controls input{height:31px;min-height:31px;padding-block:4px}',
 '#dashboard .db-controls select{padding-right:2px;text-overflow:ellipsis}',
 // Le même bandeau sert au Tableau de bord et à la Supervision.
 '#dash-groups{position:sticky;top:-14px;z-index:20;display:flex;flex-wrap:wrap;align-items:center;gap:6px 10px;padding:7px 12px;border:1px solid var(--wx-accent);border-left-width:4px;border-radius:10px;background:var(--wx-raised);color:var(--ink);box-shadow:var(--wx-popup-shadow);font-size:12.5px;line-height:1.35}',
 '#dash-groups button{max-width:100%;min-height:29px;padding:4px 9px;font-size:12px}#dash-groups small{color:var(--secondary);font-size:12px}#dash-groups[data-expired]{border-color:var(--wx-warn)}#dashboard #dash-groups[data-expired] #dash-group-all{display:none}',
 '.db-group-labels{display:flex;flex-wrap:wrap;gap:5px;min-width:0;max-height:68px;overflow:auto}.db-group-labels button{white-space:normal;overflow-wrap:anywhere;text-align:left}',
 '.db-combine{display:flex;gap:2px;padding:2px;border:1px solid var(--line);border-radius:9px;background:var(--wx-soft)}#dash-groups .db-combine button{border:0;box-shadow:none;background:none;color:var(--secondary);min-height:25px;padding:3px 8px}',
 '#dash-groups .db-combine [aria-pressed=true]{color:white;background:linear-gradient(112deg,#0964df,#6154ea)}.db-group-tools{display:flex;flex-wrap:wrap;align-items:center;gap:5px;margin-left:auto}',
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
 '#dashboard .db-bar button,#dashboard .db-create button{min-height:31px;padding:6px 7px;font-size:12px}',
 '#dashboard .db-count{display:flex;flex:1 1 250px;align-items:center;gap:9px;min-width:0;font-size:12.5px;color:var(--muted)}#dashboard .db-count>span{flex:none}',
 '#dashboard .db-bar .db-pill{min-width:0;max-width:100%;padding:5px 11px;border:1px solid var(--border);border-radius:16px;background:var(--surface);color:var(--muted);font-weight:600;box-shadow:none}',
 '#dashboard .db-pill>span{display:flex;min-width:0;white-space:pre}.db-pill em{min-width:0;overflow:hidden;text-overflow:ellipsis;font-style:normal}#dashboard .db-bar .db-pill:is(:hover,[aria-expanded=true]){border-color:var(--wx-accent);background:var(--wx-hover)}',
 '#dashboard .db-bar .db-pill[data-on]{border-color:var(--wx-accent);background:var(--wx-hover);color:var(--ink2)}',
 '.db-pill b{flex:none;min-width:19px;padding:1px 5px;border-radius:10px;background:var(--wx-accent);color:var(--surface);font-size:11px;line-height:1.5;text-align:center}',
 '.db-active{display:grid;grid-template-columns:104px minmax(0,1fr) auto;align-items:center;gap:8px}.db-active small{font-size:12px}#wxBulle .db-active button{min-height:27px;padding:3px 8px;font-size:12px}',
 '#dashboard .db-dot{height:8px;width:8px;border-radius:50%;display:inline-block;margin-right:8px;flex:none}',
 '#dashboard .db-dot.ok{background:#13a48d}#dashboard .db-dot.off{background:#8899ad}#dashboard .db-dot.unknown{box-sizing:border-box;border:1.5px solid #899eb6}',
 '#dashboard .db-states{display:flex;align-items:center;flex-wrap:wrap;gap:3px 8px}',
 '#dashboard .db-states .db-quick{padding:4px 7px;border-radius:10px;min-height:29px;font-size:12px;font-weight:550;gap:4px;color:var(--muted);background:transparent;border:1px solid transparent}',
 '#dashboard .db-quick .db-dot{margin-right:1px}',
 '#dashboard .db-states .db-quick:hover{color:var(--accent);background:var(--wx-soft,#e9f1fc);border-color:var(--border)}',
 '#dashboard .db-quick b{font-weight:650;color:var(--ink2)}',
 '#dashboard .db-quick svg{width:15px;height:15px}',
 '@media(prefers-reduced-motion:no-preference) and (hover:hover){#dashboard .db-grid .db-metric{transition:transform .18s ease,box-shadow .18s ease,border-color .18s ease}#dashboard .db-metric:hover{transform:translateY(-2px)}#dashboard .db-metric:active{transform:scale(.986)}}',
 '@media print,(prefers-reduced-motion:reduce){#dashboard .db-grid *,#dashboard .db-bands{animation:none!important;transition:none!important;transform:none!important;opacity:1!important}}',
 '@media print{#dashboard .db-grid .db-metric{box-shadow:none;background:white;color:black;break-inside:avoid}#dashboard .db-metric :is(strong,.db-caption,.db-share){color:black!important}#dashboard .db-meter{print-color-adjust:exact}}',
 '@media(max-width:1030px){#dashboard .db-grid{grid-template-columns:repeat(3,minmax(0,1fr))}#dashboard .db-controls{grid-template-columns:minmax(0,2fr) repeat(2,minmax(0,1.1fr))}#dashboard .db-grid .db-metric{padding:8px}#dashboard .db-metric .icon-box{width:21px;height:21px}}',
 '@media(max-width:720px){#dashboard .db-controls{grid-template-columns:repeat(2,minmax(0,1fr))}#dashboard .db-tools .db-states{order:3}}',
 '@media(max-width:500px){#dashboard .db-grid{grid-template-columns:repeat(2,minmax(0,1fr))}#dashboard .db-metric .icon-box{display:none}}',
 '@container(max-width:117px){#dashboard .db-metric .icon-box{display:none}#dashboard .db-share{font-size:11px}}'
 ].join('\n'));
 const clean=x=>String(x??'').trim();
 const lower=s=>clean(s).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();
 const format=new Intl.NumberFormat('fr-FR');
 const num=x=>format.format(x);
 const collator=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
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
  stale:r=>Number.isFinite(r.contact),anomaly:r=>!!r.status,versions:r=>!!r.version};
 const known=(key,list=rows)=>!list.length||!Object.hasOwn(fields,key)||list.some(fields[key]);
 const ABSENT='Donnée absente du relevé WAPT.';
 // Un nom par mesure, le même sur les cartes, les courbes, la Supervision et ses exports.
 const names={total:'Postes du parc',online:'Joignables',offline:'Hors ligne',error:'En erreur',upgrade:'À mettre à jour',stale:'Contact ancien',undated:'Sans date de contact',
  anomaly:'Anomalies',auditError:'Audits en erreur',unassigned:'Sans site métier',untagged:'Sans version d’agent'};
 const validDays=x=>Math.max(1,Math.min(3650,Math.floor(Number(x))||window.wxSeuils.contact));
 function normalize(h){
  const name=clean(h.name)||clean(h.fqdn);
  const site=clean(h.businessSite??h.site);
  const status=clean(h.status).toUpperCase(),s=lower(status).replace(/[ _]+/g,'-');
  const net=lower(h.reachable);
  const reach=/^(true|1|yes|ok|reachable|connected|online|oui|joignable|en ligne)$/.test(net)?'ok':
   /^(false|0|no|ko|disconnected|unreachable|offline|non|injoignable|hors ligne)$/.test(net)?'off':'unknown';
  const error=/^(error|errors|failed|failure|erreur|echec|ko|critical|install-error|upgrade-error)$/.test(s);
  const upgrade=/^(to-upgrade|upgrade-needed|to-update|updates-needed|a-mettre-a-jour)$/.test(s);
  const state=error?'Erreur':upgrade?'À mettre à jour':s==='ok'?'OK':status||'Inconnu';
  const contact=time(h.contact), inventory=time(h.inventory);
  const query=[name,h.fqdn,h.uuid,h.ip,h.os,h.user,h.model,h.version,site,h.site,h.siteName,h.siteTown,h.siteOrigin,h.ouSite,h.serviceCode,status].map(lower).join(' ');
  return {h,name,site,reach,status,state,error,upgrade,contact,inventory,query,
   version:clean(h.version),ip:clean(h.ip),user:clean(h.user),os:clean(h.os),model:clean(h.model)}
 }
 const sub=node('span','small'),live=node('span','db-live');live.id='dashLive';live.hidden=true;
 const refresh=button('Se connecter','user','db-refresh',()=>{
  const api=window.wxSource;
  if(!api?.hosts){note('Connexion WAPT indisponible.','error');return}
  // Une session fermée laisse son relevé à l’écran. La rouvrir vient avant la relecture.
  if(window.wxFraicheur.state().key==='closed'){document.getElementById('apiOpen').click();return}
  api.hosts(data=>{if(data&&data!==snapshot)load(data)},true)
 });
 refresh.id='dash-refresh';
 const banner=box('between db-banner',box('title-row fill',box('icon-box',ico('fleet')),
  box('fill',box('db-headline',node('h2','','Inventaire WAPT'),window.wxFraicheur.badge('dashFresh')),sub)),live,refresh);
 const warning=node('div','note warning');warning.hidden=true;
 const grid=label(attr(box('db-grid'),'role','group'),'Indicateurs de tout le parc'),panels=new Map();
 const percentFormat=new Intl.NumberFormat('fr-FR',{style:'percent',maximumFractionDigits:1});
 const shareText=ratio=>ratio>0&&ratio<.0005?'< 0,1 %':ratio<1&&ratio>.9995?'> 99,9 %':percentFormat.format(ratio);
 const okShare=node('span'),ring=node('i','db-ring'),health=attr(box('db-health',okShare,ring),'aria-hidden',true);
 const metrics=[
  ['all','Total','fleet','#165ebb','#eaf3ff'],
  ['online',names.online,'wave','#007965','#e1f7f0'],
  ['offline',names.offline,'power','#52647c','#edf1f6'],
  ['error',names.error,'alert','#b32b48','#fcecf1'],
  ['upgrade',names.upgrade,'download','#85540a','#fff3d8'],
  ['stale',names.stale,'history','#6853ab','#f0edff']
 ];
 // La carte ouvre ses postes. Son bouton voisin dit ce qu’elle compte.
 for(const [key,title,symbol,tone,tint] of metrics){
  const n=button('','','db-metric',()=>openScope(key,title));
  const value=node('strong'),caption=node('span','db-caption',title),bar=box(''),share=node('span','db-share');
  n.dataset.scope=key;
  n.style.setProperty('--tone',tone);n.style.setProperty('--tint',tint);
  const heading=box('db-label',box('icon-box',ico(symbol)),caption);
  if(key==='all')heading.append(health);
  n.append(heading,value,share,attr(box('db-meter',bar),'aria-hidden',true));
  grid.append(box('db-cell',n,window.wxDefinitions.ask(title,()=>[[title,key==='all'?'total':key]])));panels.set(key,{n,value,caption,bar,share,title})
 }
 // Le serveur compte parfois des postes que ce compte ne voit pas. L’écart se lit sous les totaux.
 const declared=node('p','db-declared');declared.id='dashDeclared';declared.hidden=true;
 const bands=box('db-bands'),keys=box('db-version-keys'),versionCount=node('strong');
 const versions=node('details','db-versions'),versionSummary=node('summary');
 versionSummary.append(ico('right'),versionCount,bands);versions.append(versionSummary,keys);
 const query=input('search','query','Rechercher un nom, une adresse IP, un utilisateur ou un modèle');
 query.placeholder='Nom, IP, utilisateur…';query.maxLength=180;
 const site=select('site','Site'),version=select('version','Version WAPT'),status=select('status','État WAPT'),scope=select('scope','Sélection rapide');
 const days=input('number','days','Seuil d’ancienneté du dernier contact en jours');
 days.min='1';days.max='3650';days.value=String(window.wxSeuils.contact);days.title='Dernier contact de plus de ce nombre de jours';
 const scopes={all:'Tous',...Object.fromEntries(['online','offline','error','upgrade','stale','undated','anomaly'].map(k=>[k,names[k]]))};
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
 const clear=button('Effacer les filtres','close','link',()=>wipe(clear));clear.id='dash-clear';
 // Bandeau du groupe coché. Il reste en haut de l’écran tant que le groupe filtre.
 const groupCount=attr(node('strong'),'role','status'),groupLabels=box('db-group-labels'),groupHint=node('small'),combine=attr(attr(box('db-combine'),'role','group'),'aria-label','Combiner les groupes cochés');
 for(const [id,title,help] of [['union','Au moins un','Tous les postes des groupes cochés, sans doublon'],['intersection','Tous','Seulement les postes communs à tous les groupes cochés']]){
  const n=button(title,'','',()=>hands.combine(id));n.dataset.combine=id;n.title=help;combine.append(n)
 }
 const showGroup=button('Ouvrir ces postes','monitor','outline',focusHosts),resume=button('Reprendre mes filtres','history','link',()=>releaseGroups(true)),whole=button('Revenir au parc complet','fleet','outline',reset);
 showGroup.id='dash-group-open';resume.id='dash-group-resume';resume.title='Retirer le groupe et retrouver les filtres d’avant';whole.id='dash-group-all';whole.title='Retirer le groupe et tous les filtres';
 const groupBar=box('db-groups',groupCount,combine,groupLabels,box('db-group-tools',groupHint,resume,showGroup,whole));
 groupBar.id='dash-groups';groupBar.hidden=true;
 // Pastille des filtres : son texte dit ce qui filtre et combien il reste de postes. Elle ouvre la liste.
 const pill=button(' ','','db-pill',()=>review(pill)),tally=node('b'),rest=node('span');
 pill.id='dash-filters';attr(attr(pill,'aria-haspopup','dialog'),'aria-expanded',false).append(tally);
 const count=attr(box('db-count',pill,rest),'aria-live','polite');
 const showHosts=button('Afficher dans Postes','monitor','outline',focusHosts);
 showHosts.id='dash-postes';showHosts.title='Ouvrir ces postes dans Postes avec les mêmes critères. Aucun poste n’est coché.';
 const prepare=button('Préparer le bilan Windows','windows','outline',()=>send('prepare'));
 const openOne=button('Ouvrir la fiche','right','soft',()=>{
  if(filtered.length===1)window.wxSource?.open?.(filtered[0].h)
 });
 openOne.hidden=true;openOne.id='dash-open-one';
 const actions=box('db-bar',count,clear,add,openOne,showHosts,prepare);
 const legend=box('db-states'),quick=new Map();
 // Joignables et Hors ligne ont leur carte. Restent les deux comptes qui n’y figurent pas.
 const quickRows={unknown:r=>r.reach==='unknown',anomaly:r=>inScope(r,'anomaly',validDays(days.value))};
 for(const [key,dot,text] of [['unknown','unknown','Connexion non renseignée'],['anomaly','',names.anomaly]]){
  const n=button('',dot?'':'alert','db-quick',()=>unread(key,text)||openRows(key==='unknown'?{reach:'non renseignée'}:null,rows.filter(quickRows[key]),text));
  if(dot)n.append(node('i','db-dot '+dot));
  const amount=node('b');
  n.dataset.quick=key;
  n.append(text+' ',amount);legend.append(n);quick.set(key,{n,amount})
 }
 legend.append(window.wxDefinitions.ask('Compteurs du parc',()=>[['Agents WAPT','versions'],['Connexion non renseignée','unknown'],[names.anomaly,'anomaly']]));
 const tools=box('db-tools',versions,legend);
 const empty=node('div','db-empty');
 const foot=node('small','db-description');
 const explorer=box('card db-explorer',filters,views,create,actions,foot,empty);
 // Sans relevé, le bouton du bandeau passe dans la carte. Un seul bouton par geste.
 const absent=box('card',window.wxVide.absent('Trois étapes, puis les indicateurs et les graphiques de votre parc s’affichent ici.',refresh,window.wxVide.demo())),steps=node('ol','db-steps');
 steps.id='dashSteps';absent.querySelector('.actions').before(steps);
 root.append(css,banner,warning,groupBar,absent,grid,declared,tools,explorer);
 let snapshot=null,rows=[],filtered=[],saved=[],pendingViews=null,waiting=false;
 // Ce que le moteur dit avant toute session, puis les lignes reçues pendant une lecture du parc.
 let server='',windows=false,refused='',lines=0;
 window.chrome?.webview?.addEventListener('message',({data:r})=>{
  const d=r?.data||{};
  if(r?.action==='Progress'){if(Number.isSafeInteger(d.lines)){lines=d.lines;invite()}return}
  if(r?.action==='Init'&&d.connection){server=clean(d.connection.server);windows=!!d.connection.windowsUser}
  else if(r?.action==='Api'&&!d.hosts&&(r.op==='probe'||Object.hasOwn(d,'savedUser'))){
   refused=r.ok===false?clean(r.error)||'Le serveur ne répond pas.':'';
   if(!refused){server=clean(d.server);windows=Object.hasOwn(d,'windowsUser')?!!d.windowsUser:windows}
  }else return;
  queueMicrotask(plan)
 });
 // La fenêtre de connexion connaît l’étape refusée et sa cause. Ses titres et son verdict servent ici.
 const at=n=>document.getElementById('cnStep'+n);
 const refusal=()=>[1,2,3].find(n=>at(n)?.dataset.state==='fix')||(refused?1:0);
 function plan(){
  if(snapshot)return;
  const fix=refusal(),done=fix?fix-1:server?2:0;
  const help=[server?server.replace(/^https?:\/\//i,''):'L’adresse de votre serveur WAPT.',windows?'Votre session Windows, sans mot de passe à saisir.':'Un compte WAPT et son mot de passe.','Le parc se charge dès l’ouverture de la session.'];
  steps.replaceChildren(...[1,2,3].map(n=>{
   const state=n===fix?'fix':n<=done?'done':'next',li=node('li'),[sign,word]={done:['✓','Fait'],fix:['✕','Bloqué'],next:[String(n),'À faire']}[state];
   const why=state==='fix'&&(clean(document.getElementById('cnWhy')?.textContent)||refused);
   li.dataset.state=state;li.append(attr(node('i','',sign),'aria-hidden',true),node('b','',at(n)?.querySelector('.cn-title button').textContent||'Étape '+n),node('em','',word),node('small','',why||help[n-1]));return li
  }));
  invite()
 }
 new MutationObserver(plan).observe(document.getElementById('cnSteps')||steps,{subtree:true,attributes:true,attributeFilter:['data-state']});
 // Un seul appel, qui suit l’état : ouvrir la session, charger le parc quand la session Windows suffit,
 // puis l’actualiser. Pendant la lecture il attend, avec le nombre de lignes déjà reçues.
 function invite(){
  const key=window.wxFraicheur.state().key,reading=key==='reading',first=reading&&!snapshot,held=document.activeElement===refresh;
  if(!reading)lines=0;
  const [name,sign]=snapshot&&key!=='closed'?['Actualiser','rotate']:!snapshot&&server&&windows&&!refusal()?['Charger le parc','download']:['Se connecter','user'];
  if(refresh.lastElementChild.textContent!==name){refresh.lastElementChild.textContent=name;refresh.firstElementChild.replaceWith(ico(sign))}
  refresh.disabled=reading;refresh.dataset.why=reading?'La lecture du parc est en cours. Ce bouton revient à la fin.':'';
  refresh.title=snapshot?refresh.textContent+' · '+window.wxFraicheur.last():'';
  live.hidden=!reading;live.textContent=lines?window.wxFormat.plural(lines,'ligne')+(lines>1?' reçues':' reçue'):'Lecture du parc…';
  if(snapshot||first){if(refresh.parentElement!==banner)banner.append(refresh)}
  else if(refresh.parentElement===banner)absent.querySelector('.actions').prepend(refresh);
  if(held&&!refresh.disabled)refresh.focus({preventScroll:true});
  if(first===waiting)return;
  waiting=first;absent.hidden=!!snapshot||first;grid.hidden=!snapshot&&!first;
  grid.inert=first;attr(grid,'aria-busy',first);window.wxPanorama?.wait(first)
 }
 let groupFilter=null,siteCount=0;
 const missing='—';
 function send(method){
  const names=filtered.map(r=>r.name).filter(Boolean).sort(collator.compare);
  if(names.length&&snapshot)window.wxSource?.[method]?.(names)
 }
 // Chaque compteur ouvre exactement ses postes, avec son critère écrit dans la recherche quand il s’écrit.
 function openRows(filter,items,label){
  if(!snapshot)return;
  if(items.length)window.wxCriteres.ouvrir(filter,items.map(r=>r.h),label);else note(label+' · aucun poste à ouvrir.')
 }
 // Une mesure absente du relevé n’est pas une liste vide. Le clic le dit.
 function unread(key,title){
  if(!snapshot||known(key))return false;
  note(title+' · '+ABSENT);return true
 }
 function openScope(key,title){
  const limit=validDays(days.value);
  if(unread(key,title))return;
  openRows({scope:key,days:limit},rows.filter(r=>inScope(r,key,limit)),key==='stale'?'Contact de plus de '+jours(limit):title)
 }
 function focusHosts(){
  if(!snapshot||!filtered.length)return;
  const title=['Tableau de bord',groupFilter?.label,scope.value!=='all'&&scopes[scope.value],
   site.value&&'Site '+say('site',site.value),version.value&&'Agent '+say('version',version.value),say('status',status.value),
   clean(query.value)&&'Recherche'].filter(Boolean).join(' · ');
  openRows(groupFilter?null:currentCriteria(),filtered,title)
 }
 // Le nom d’une valeur à l’écran. Un état WAPT se lit comme dans les graphiques, pas par son code.
 const say=(key,x)=>key==='status'&&x?normalize({status:x===missing?'':x}).state:x===missing?'Non renseigné':x;
 function options(e,title,key){
  const current=e.value;
  const buckets=new Set(rows.map(r=>r[key]||missing));
  if(e===site)siteCount=buckets.size-Number(buckets.has(missing));
  // Deux codes WAPT peuvent porter le même nom. Le code les distingue alors.
  const names=Array.from(buckets,x=>say(key,x)),twice=new Set(names.filter((t,i)=>names.indexOf(t)!==i));
  const values=Array.from(buckets,(x,i)=>[names[i]+(twice.has(names[i])?' · '+x:''),x]);
  values.sort((a,b)=>(a[1]===missing)-(b[1]===missing)||collator.compare(a[0],b[0]));
  e.replaceChildren(new Option(title,''),...values.map(([name,x])=>new Option(name,x)));
  if(current&&!buckets.has(current))e.add(new Option(say(key,current)+' · absent',current));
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
  const byVersion=new Map(),paint=window.wxPalette,palette=['#165ebb','#149888','#7352bc','#da8b32','#899bb2'],rank=i=>i<4?i:7;
  let ok=0,updates=0,errors=0;
  for(const r of rows){
   const key=r.version||missing;byVersion.set(key,(byVersion.get(key)||0)+1);
   if(r.status==='OK')ok++;else if(r.upgrade)updates++;else if(r.error)errors++
  }
  distribution(ok,updates,errors);
  const data=Array.from(byVersion).sort((a,b)=>b[1]-a[1]||collator.compare(b[0],a[0]));
  const named=data.length-Number(byVersion.has(missing));
  versionCount.textContent='Agents WAPT · '+(known('versions')?num(named)+(named>1?' versions':' version'):'–');
  if(data.length>5)data.splice(4,Infinity,[null,data.slice(4).reduce((sum,pair)=>sum+pair[1],0)]);
  data.forEach(([v,total],i)=>{
   const text=v===null?'Autres':v===missing?'Non renseigné':v;
   const band=box('');band.style.flexGrow=String(total);band.style.backgroundColor=paint.color(rank(i),palette[i]);
   const percent=(100*total/rows.length).toLocaleString('fr-FR',{maximumFractionDigits:1})+' %';
   band.title=text+' · '+num(total)+' · '+percent;bands.append(band);
   const dot=paint.dress(node('span','db-swatch'),rank(i),palette[i]);
   const others=new Set(data.slice(0,i).map(pair=>pair[0]));
   const b=button('','','',()=>openRows(v===null?null:{version:v},rows.filter(r=>v===null?!others.has(r.version||missing):(r.version||missing)===v),'Agent · '+text));
   b.title=band.title+' · Ouvrir ces postes';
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
  const previous=groupFilter?.previous;
  dropGroups(true);
  snapshot=data;rows=data.hosts.filter(h=>h&&typeof h==='object').map(normalize);
  const stamp=clean(data.stamp);
  sub.textContent=[num(rows.length)+(rows.length>1?' postes':' poste'),stamp&&'lu le '+stamp.replace(' ',' à '),data.revision&&'relevé n° '+data.revision,
   clean(data.server),clean(data.user)].filter(Boolean).join(' · ');
  const counted=window.wxFraicheur.declared();
  declared.hidden=!counted?.gap;declared.replaceChildren(node('b','','Postes gérés déclarés'),' · '+(counted?.text||''));
  absent.hidden=true;invite();
  // Chaque nombre ouvre ses fiches. Ce ne sont pas des bascules : le filtre s’applique dans Postes.
  wxUuid.banner(warning,data,'postes');for(const n of warning.querySelectorAll('[aria-pressed]'))n.removeAttribute('aria-pressed');
  grid.hidden=explorer.hidden=tools.hidden=false;versions.hidden=legend.hidden=!rows.length;
  options(site,'Tous','site');options(status,'Tous','status');options(version,'Toutes','version');
  overview();
  if(previous){
   // Un groupe est attaché aux objets du relevé précédent. Ses références
   // sont invalides après actualisation et ne peuvent pas devenir « Tous ».
   setGroups([{title:'Groupe à actualiser',hosts:[]}]);
   // La carte vide a été écrite avant ce marquage. Elle est refaite pour parler du groupe, pas des filtres.
   groupFilter.previous=previous;groupFilter.expired=true;showVacancy();showGroups();showFilters()
  }else filter();
  revealPending=rows.length>0;
  revealMetrics()
 }
 function forget(){
  revealPending=false;
  const active=!!snapshot;
  snapshot=null;rows=[];filtered=[];
  dropGroups(active);
  query.value='';scope.value='all';days.value=String(window.wxSeuils.contact);
  for(const s of [site,status,version])s.replaceChildren();
  sub.textContent='Accédez aux postes visibles avec votre compte WAPT.';
  absent.hidden=false;
  warning.textContent=foot.textContent=versionCount.textContent='';
  warning.hidden=grid.hidden=declared.hidden=tools.hidden=versions.hidden=explorer.hidden=true;versions.open=false;
  bands.replaceChildren();keys.replaceChildren();
  distribution(0,0,0);
  count.dataset.count='0';
  for(const p of panels.values()){p.share.textContent=p.value.textContent='';p.value.dataset.count='0';p.bar.style.width='0';p.n.title=p.title}
  for(const {amount} of quick.values())amount.textContent='';
  closeSave();showFilters();plan()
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
  add.disabled=false;add.title='';delete add.dataset.why;
  if(notify)window.dispatchEvent(new CustomEvent('wxGroupsReset'))
 }
 function releaseGroups(notify){
  if(!groupFilter)return;
  const previous=groupFilter.previous;
  dropGroups(notify);
  run(previous)
 }
 // Les cases vivent dans les graphiques et les widgets. Eux seuls savent retirer un morceau.
 let hands={drop(){},combine(){}};
 function setGroups(groups,mode='union',acts=null){
  if(!snapshot||!Array.isArray(groups))return;
  if(acts)hands=acts;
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
  groupFilter={included,previous,label:titles.join(all?' et ':' ou '),short:titles.length>1?num(titles.length)+' groupes cochés':titles[0]};
  groupLabels.replaceChildren(...groups.map((g,i)=>{
   const n=button(titles[i],'close','soft',()=>hands.drop(g.id));n.title='Retirer · '+titles[i]+' · '+postes(Array.isArray(g?.hosts)?g.hosts.length:0);return n
  }));
  for(const n of combine.children)attr(n,'aria-pressed',n.dataset.combine===mode);
  add.disabled=true;add.dataset.why=add.title='Retirez le groupe coché pour mémoriser les critères.';
  if(first)run({days:previous.days});else filter();
  showGroups()
 }
 const postes=n=>window.wxFormat.plural(n,'poste'),jours=n=>window.wxFormat.plural(n,'jour');
 function showGroups(){
  const {included,previous,expired}=groupFilter,parts=groupLabels.childElementCount,kept=describe(previous).length>0;
  groupBar.hidden=false;groupBar.toggleAttribute('data-expired',!!expired);
  groupCount.textContent=expired?'Groupe fermé par le nouveau relevé':(parts>1?num(parts)+' groupes filtrants · ':'Groupe filtrant · ')+postes(included.size);
  groupLabels.hidden=showGroup.hidden=!!expired;combine.hidden=!!expired||parts<2;resume.hidden=!kept;
  groupHint.textContent=expired?'Choisissez-le de nouveau pour ce relevé.':kept?'Vos filtres d’avant sont suspendus.':''
 }
 function reset(){dropGroups(true);run({days:validDays(days.value)})}
 // Les critères, avec leur nom à l’écran. Une seule description pour la pastille, la Supervision et ses exports.
 function describe(c,group='',short=group){
  const list=[],put=(key,name,value)=>{if(value)list.push({key,name,value,short:value})};
  put('group','Groupe coché',group);if(group)list[0].short=short;put('query','Recherche',clean(c.query)&&'« '+clean(c.query)+' »');
  for(const [key,name] of [['site','Site métier'],['version','Agent'],['status','État WAPT']])put(key,name,say(key,c[key]));
  put('scope','Sélection',c.scope&&c.scope!=='all'?c.scope==='stale'?names.stale+', plus de '+jours(validDays(c.days)):scopes[c.scope]:'');
  return list
 }
 const actives=()=>describe(currentCriteria(),groupFilter&&(groupFilter.expired?'Fermé par le nouveau relevé':groupFilter.label),groupFilter?.expired?'Groupe fermé':groupFilter?.short);
 function retire(key){
  if(key==='group'){releaseGroups(true);return}
  if(key==='scope')scope.value='all';else ({query,site,version,status})[key].value='';
  filter()
 }
 // Effectif, filtre partagé et période dans une seule ligne, la même sur le Tableau de bord et dans la Supervision.
 function line(s=current(),quiet=false){
  const total=s.snapshot?.hosts.length||0,list=describe(s.criteria||{},s.group,s.short);
  return [s.rows.length===total?postes(total):num(s.rows.length)+' sur '+postes(total),list.length?'filtre partagé : '+list.map(a=>quiet&&a.key==='query'?'une recherche':a.short).join(', '):'aucun filtre','contact ancien au-delà de '+jours(s.days)].join(' · ')
 }
 function showFilters(){
  const list=actives(),n=list.length;
  pill.toggleAttribute('data-on',!!n);tally.hidden=!n;tally.textContent=num(n);
  // Quand la place manque, le nom du filtre se raccourcit, jamais le nombre de postes.
  pill.firstElementChild.replaceChildren(node('em','',n?(n>1?'Filtres actifs : ':'Filtre actif : ')+list.slice(0,2).map(a=>a.short).join(', ')+(n>3?' et '+(n-2)+' autres':n>2?' et un autre':''):'Filtre inactif'),n?' · '+postes(filtered.length):'');
  rest.textContent=(n?'sur ':'')+postes(rows.length);
  pill.title=n?list.map(a=>a.name+' : '+a.value).join(' · ')+'. Voir et retirer.':'Voir comment filtrer le parc';
  attr(pill,'aria-label',pill.firstElementChild.textContent+(n?'. Voir et retirer les filtres':''));
  if(asker&&window.wxBulle.of()===asker)window.wxBulle.refresh()
 }
 // Chaque filtre se retire seul. L’effacement complet passe par ici quand il en enlève plus de deux.
 let asker=null;
 function review(from,asking=false){
  asker=from;
  window.wxBulle.open(from,asking?'Effacer ces filtres ?':'Filtres du parc',()=>{
   const list=actives();
   if(!list.length)return asking?[]:[node('p','','Aucun filtre. Les graphiques et l’ouverture dans Postes portent sur tout le parc.'),node('p','','Choisissez un site, un état ou une recherche, ou cochez une catégorie dans un graphique.')];
   const wash=button('Tout effacer','close',asking?'gradient':'outline',()=>{window.wxBulle.close();reset();pill.focus({preventScroll:true})});
   const tools=box('bu-tools',wash);
   if(asking)tools.append(button('Garder','','outline',()=>window.wxBulle.close(true)));
   return [...list.map(a=>{
    const off=button('Retirer','','outline',()=>retire(a.key));label(off,'Retirer le filtre '+a.name+' · '+a.value);
    return box('db-active',node('small','',a.name),node('span','',a.value),off)
   }),node('small','',num(filtered.length)+' sur '+postes(rows.length)),tools]
  })
 }
 function wipe(from){if(actives().length>2)review(from,true);else reset()}
 function closeSave(){create.hidden=true;newTitle.value='';saveError.textContent='';typed()}
 const typed=()=>window.wxFraicheur.work('filter',newTitle.value.trim()&&!create.hidden?{text:'Le filtre « '+clean(newTitle.value)+' » n’est pas enregistré.',show:()=>window.wxFraicheur.point(newTitle)}:null);
 function showViews(){
  views.replaceChildren();views.hidden=!saved.length;
  for(const item of saved){
   const use=button(item.title,'','',()=>{run(item);focusHosts()});use.title='Appliquer ce filtre et ouvrir ses postes · '+item.title;
   const remove=label(button('','close','',()=>persist(saved.filter(e=>item!==e))),'Supprimer le filtre '+item.title);
   views.append(box('db-view',use,remove))
  }
 }
 function restoreViews(items){
  saved=(Array.isArray(items)?items:[]).filter(Boolean).slice(0,20).map(criteria).filter(v=>v.title);
  pendingViews=null;showViews();closeSave();transfer()
 }
 const asView=v=>({nom:v.title,recherche:window.wxCriteres.versRecherche(v)});
 const hostViews=()=>window.wxFeatures?.can('hostViews')!==false&&window.wxVues?.importer?window.wxVues:null;
 // Un filtre enregistré ici devient une vue de Postes, une seule fois : il quitte ensuite cette liste, et Rust s’en souvient.
 // Celui qui ne s’écrit pas comme une recherche reste ici. Un refus laisse tout en place et dit pourquoi.
 // La liste enregistrée n’est pas réécrite : un fichier portable sert à plusieurs profils, qui la reprennent chacun une fois.
 // Rien ne part avant un relevé affiché : à l’ouverture, l’envoi prendrait la place de la connexion.
 let moving=false,settled='';
 async function transfer(){
  const list=saved.map(asView).filter(v=>v.recherche!==null),key=JSON.stringify(list);
  if(moving||!list.length||key===settled||!snapshot||locked()||!hostViews())return;
  moving=true;
  try{
   const added=await window.wxVues.importer(list,true);
   if(added===false)return;
   saved=saved.filter(v=>asView(v).recherche===null);showViews();
   if(added)note(list.length>1?'Vos '+list.length+' filtres enregistrés sont maintenant des vues de Postes.':'Votre filtre « '+list[0].nom+' » est maintenant une vue de Postes.','ok')
  }catch(e){settled=key;note('Vos filtres restent sur le Tableau de bord. '+e.message,'warn')}
  finally{moving=false}
 }
 for(const event of ['wxData','wxReads'])window.addEventListener(event,()=>setTimeout(transfer));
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
  const view=asView({title,...currentCriteria()});
  if(hostViews()&&view.recherche!==null){
   Promise.resolve(window.wxVues.importer([view])).then(added=>{
    if(added===false){saveError.textContent='Une opération est en cours. Réessayez quand elle est terminée.';return}
    closeSave();note(added?'Vue « '+title+' » ajoutée dans Postes.':'Postes contient déjà la vue « '+title+' ».','ok')
   },e=>{saveError.textContent=e.message});return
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
  // Les widgets restent indépendants de leurs propres groupes. Seuls le compte,
  // l’ouverture dans Postes et le bilan Windows utilisent leur combinaison.
  filtered=groupFilter?standard.filter(r=>groupFilter.included.has(r.h)):standard;
  for(const [key,p] of panels){
   const read=known(key),value=read?totals[key]:'';
   if(p.value.dataset.count!==String(value)||!p.value.textContent){
    p.value.textContent=read?num(value):'–';p.value.dataset.count=String(value)
   }
   const ratio=rows.length?value/rows.length:0;
   p.bar.style.width=100*ratio+'%';
   p.share.textContent=key==='all'?(siteCount>0?num(siteCount)+(siteCount>1?' sites':' site'):''):
    !read?'–':'sur '+num(rows.length)+(rows.length?' · '+shareText(ratio):'');
   p.n.title=window.wxDefinitions.compte(key==='all'?'total':key)+' '+(read?num(value)+' sur '+postes(rows.length)+'.':ABSENT)+(value?' Ouvrir ces postes.':'');
   if(key==='stale')p.caption.textContent='Contact > '+limit+' j'
  }
  for(const [key,{n,amount}] of quick){
   amount.textContent=known(key)?num(totals[key]):'–';n.hidden=key==='unknown'&&!totals.unknown;n.title=window.wxDefinitions.compte(key)+' Ouvrir ces postes.'
  }
  count.dataset.count=String(filtered.length);showFilters();
  showHosts.disabled=showGroup.disabled=!filtered.length;
  openOne.hidden=filtered.length!==1||!filtered[0].name;
  prepare.disabled=!filtered.some(r=>r.name);
  clear.disabled=!actives().length;
  const missingNames=filtered.reduce((n,r)=>n+Number(!r.name),0);
  foot.textContent=[mode==='anomaly'?'Les anomalies regroupent les erreurs, mises à jour et contacts anciens, absents ou futurs.':'',
   missingNames?window.wxFormat.plural(missingNames,'fiche')+' sans nom, '+(missingNames>1?'exclues':'exclue')+' du bilan Windows.':''].filter(Boolean).join(' ');
  foot.hidden=!foot.textContent;
  window.wxPanorama?.render(snapshot,standard,limit);
  window.wxSupervision?.refresh();
  showVacancy()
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
 function showVacancy(){
  empty.hidden=!!filtered.length;
  // La carte emprunte le bouton de la barre. Une fois rendu il est grisé : le focus va à la recherche.
  const card=!filtered.length&&snapshot?vacancy():null,lent=!!card?.actions.includes(clear),focused=document.activeElement===clear;
  clear.className=lent?'gradient':'link';
  if(!lent&&clear.parentElement!==actions){count.after(clear);if(focused)query.focus()}
  window.wxVide.into(empty,card)
 }
 newTitle.onkeydown=e=>{
  if(e.key==='Escape')closeSave();
  if(e.key==='Enter'){e.preventDefault();save()}
 };
 newTitle.oninput=typed;query.oninput=filter;
 for(const control of [site,version,status,scope])control.onchange=filter;
 days.onchange=()=>{days.value=String(validDays(days.value));filter()};
 days.onkeydown=e=>{if(e.key==='Enter')days.blur()};
 window.addEventListener('wxData',e=>load(e.detail));
 window.addEventListener('wxAutoRefresh',e=>{
  if(!groupFilter||groupFilter.expired)return;
  e.preventDefault();e.detail.reason='Un groupe est coché dans les graphiques.';
  e.detail.mark=groupFilter.label+' '+groupFilter.included.size;
  e.detail.montrer=()=>window.wxFraicheur.point(groupBar)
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
 for(const event of ['wxQuery','wxStaged','wxStale'])window.addEventListener(event,invite);
 // Le champ « Jours » part du seuil du parc. Un nombre choisi ici reste en place.
 window.addEventListener('wxThresholds',({detail})=>{if(validDays(days.value)!==detail.contact)return;days.value=String(window.wxSeuils.contact);if(snapshot)filter()});
 window.addEventListener('wxLogout',forget);
 window.addEventListener('wxClear',forget);
 window.addEventListener('wxViews',e=>restoreViews(e.detail));
 const current=()=>({snapshot,rows:filtered,criteria:currentCriteria(),days:validDays(days.value),group:groupFilter?.label||'',short:groupFilter?.short,expired:!!groupFilter?.expired});
 window.wxDashboard={run,setGroups,viewsResult,saved:()=>saved.map(criteria),scope:current,wipe,line,describe,names,filters,groupBar,normalize,inScope,scopes,known,absent:ABSENT};
 forget();showViews()
})();
