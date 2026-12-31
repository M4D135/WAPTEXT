;(()=>{
 'use strict';
 // Une date, un état et une taille s’écrivent de la même façon sur tous les écrans.
 // Les formateurs sont créés une seule fois : ils servent des milliers de fois par relevé.
 const dateFmt=new Intl.DateTimeFormat('fr-FR',{day:'2-digit',month:'2-digit',year:'numeric'});
 const timeFmt=new Intl.DateTimeFormat('fr-FR',{hour:'2-digit',minute:'2-digit',hour12:false});
 const numberCache=new Map();
 const absentText=new Set(['','-','–','—','n/a','non renseigné','non indiquée']);
 const isAbsent=s=>s==null||typeof s==='string'&&absentText.has(s.trim().toLowerCase());
 const pad=(n,l=2)=>String(n).padStart(l,'0');
 const daysInMonth=(y,m)=>new Date(Date.UTC(y,m,0)).getUTCDate();
 function validDay(y,m,d){return m>=1&&m<=12&&d>=1&&d<=daysInMonth(y,m)}
 function localTime(y,m,d,h,mi,s,ms){
  const t=new Date(y,m-1,d,h,mi,s,ms);
  // Une date locale inexistante (31 février, trou d'heure d'été) est rejetée
  // au lieu de laisser Date la décaler silencieusement.
  return t.getFullYear()===y&&t.getMonth()===m-1&&t.getDate()===d&&t.getHours()===h&&t.getMinutes()===mi&&t.getSeconds()===s?t.getTime():NaN
 }
 function instant(raw){
  if(isAbsent(raw))return null;
  if(typeof raw==='number'){
   if(!Number.isSafeInteger(raw)||raw<0)return {time:NaN,dayOnly:false};
   const digits=String(raw).length;
   return digits===10?{time:raw*1000,dayOnly:false}:digits===13?{time:raw,dayOnly:false}:{time:NaN,dayOnly:false}
  }
  if(typeof raw!=='string')return {time:NaN,dayOnly:false};
  const s=raw.trim();
  if(!s)return {time:NaN,dayOnly:false};
  if(/^\d{10}$/.test(s))return {time:Number(s)*1000,dayOnly:false};
  if(/^\d{13}$/.test(s))return {time:Number(s),dayOnly:false};
  let m=/^(\d{4})(\d{2})(\d{2})$/.exec(s);
  if(m){
   const y=+m[1],mo=+m[2],d=+m[3];
   return {time:validDay(y,mo,d)?localTime(y,mo,d,0,0,0,0):NaN,dayOnly:true}
  }
  // Date de WMI, au décalage en minutes. Un pilote ou un BIOS n’a qu’un jour, écrit à minuit UTC.
  if(/^\d{8}0{6}\.0{6}[+-]000$/.test(s))return instant(s.slice(0,8));
  m=/^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)(\d\d)\.(\d{3})\d{3}([+-]\d{3})$/.exec(s);
  if(m){
   const [y,mo,d,h,mi,se,ms]=m.slice(1,8).map(Number);
   return {time:validDay(y,mo,d)&&h<24&&mi<60&&se<60&&Math.abs(m[8])<=840?Date.UTC(y,mo-1,d,h,mi,se,ms)-m[8]*60000:NaN,dayOnly:false}
  }
  m=/^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if(m){
   const y=+m[1],mo=+m[2],d=+m[3];
   return {time:validDay(y,mo,d)?localTime(y,mo,d,0,0,0,0):NaN,dayOnly:true}
  }
  m=/^(\d{2})\/(\d{2})\/(\d{4})(?: (\d{2}):(\d{2})(?::(\d{2}))?)?$/.exec(s);
  if(m){
   const d=+m[1],mo=+m[2],y=+m[3];
   if(!validDay(y,mo,d))return {time:NaN,dayOnly:!m[4]};
   if(!m[4])return {time:localTime(y,mo,d,0,0,0,0),dayOnly:true};
   const h=+m[4],mi=+m[5],se=+(m[6]||0);
   if(h>23||mi>59||se>59)return {time:NaN,dayOnly:false};
   return {time:localTime(y,mo,d,h,mi,se,0),dayOnly:false}
  }
  m=/^(\d{4})-(\d{2})-(\d{2})[T ](\d{2}):(\d{2})(?::(\d{2})(?:\.(\d+))?)?(Z|[+-]\d{2}(?::?\d{2})?)?$/.exec(s);
  if(!m)return {time:NaN,dayOnly:false};
  const y=+m[1],mo=+m[2],d=+m[3],h=+m[4],mi=+m[5],se=+(m[6]||0);
  if(!validDay(y,mo,d)||h>23||mi>59||se>59)return {time:NaN,dayOnly:false};
  const ms=m[7]?Number((m[7]+'000').slice(0,3)):0;
  const off=m[8];
  if(!off)return {time:localTime(y,mo,d,h,mi,se,ms),dayOnly:false};
  if(off==='Z')return {time:Date.UTC(y,mo-1,d,h,mi,se,ms),dayOnly:false};
  const sign=off[0]==='-'?-1:1,parts=off.slice(1).replace(':','').split('');
  const oh=+parts.slice(0,2).join(''),om=parts.length>2?+parts.slice(2).join(''):0;
  if(oh>14||om>59||oh===14&&om)return {time:NaN,dayOnly:false};
  return {time:Date.UTC(y,mo-1,d,h,mi,se,ms)-sign*(oh*3600+om*60)*1000,dayOnly:false}
 }
 const dayNumber=t=>{const d=new Date(t);return Math.round(Date.UTC(d.getFullYear(),d.getMonth(),d.getDate())/86400000)};
 function age(ms,now,opts){
  const dayOnly=opts===true||opts&&opts.dayOnly===true;
  if(!Number.isFinite(ms))return 'Inconnu';
  const ref=Number.isFinite(now)?now:Date.now();
  if(dayOnly){
   const diff=dayNumber(ms)-dayNumber(ref);
   if(diff===0)return 'aujourd’hui';
   if(diff===-1)return 'hier';
   if(diff===1)return 'demain';
   return diff<0?`il y a ${-diff} j`:`dans ${diff} j`
  }
  const diff=ref-ms,abs=Math.abs(diff),past=diff>=0;
  if(abs<60000)return 'à l’instant';
  // Au-delà de vingt-quatre heures, on compte des jours de calendrier : « hier » et « il y a 2 j » se suivent.
  const mins=Math.floor(abs/60000),hours=Math.floor(abs/3600000),days=Math.abs(dayNumber(ms)-dayNumber(ref));
  if(mins<60)return past?`il y a ${mins} min`:`dans ${mins} min`;
  if(hours<24)return past?`il y a ${hours} h`:`dans ${hours} h`;
  if(days===1)return past?'hier':'demain';
  if(days<60)return past?`il y a ${days} j`:`dans ${days} j`;
  if(days<730){
   const mo=Math.max(2,Math.floor(days/30.44));
   return past?`il y a ${mo} mois`:`dans ${mo} mois`
  }
  const y=Math.floor(days/365);
  return past?`il y a ${y} ans`:`dans ${y} ans`
 }
 function date(raw,options){
  const opts=options||{},now=opts.now===undefined?Date.now():opts.now,relative=opts.relative!==false;
  const got=instant(raw);
  if(!got)return '–';
  if(Number.isNaN(got.time))return typeof raw==='string'?raw:String(raw);
  let out=dateFmt.format(got.time);
  if(!got.dayOnly)out+=' '+timeFmt.format(got.time);
  if(!relative)return out;
  const rel=got.dayOnly?age(got.time,now,true):age(got.time,now);
  return rel?out+' · '+rel:out
 }
 const day=d=>`${pad(d.getFullYear(),4)}-${pad(d.getMonth()+1)}-${pad(d.getDate())}`;
 function title(raw){
  const got=instant(raw);
  if(!got)return 'Donnée absente';
  if(Number.isNaN(got.time))return 'Date illisible · texte d’origine';
  const d=new Date(got.time);
  // Un jour sans heure n’a pas de fuseau : le convertir en UTC le reculerait d’une journée.
  if(got.dayOnly)return 'Jour '+day(d);
  const ymd=`${pad(d.getUTCFullYear(),4)}-${pad(d.getUTCMonth()+1)}-${pad(d.getUTCDate())}`;
  return `UTC ${ymd} ${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}:${pad(d.getUTCSeconds())}`
 }
 // Dans une colonne étroite, la ligne se coupe avant l’âge, jamais entre le jour et l’heure.
 function write(el,text){
  const cut=text.indexOf(' · ');
  if(cut<0){el.textContent=text;return}
  const part=t=>Object.assign(document.createElement('span'),{textContent:t});
  el.replaceChildren(part(text.slice(0,cut)),document.createTextNode(' '),part(text.slice(cut+1)))
 }
 function dress(el,raw,options){
  const got=instant(raw);
  write(el,date(raw,options));
  el.title=title(raw);
  if(got&&!Number.isNaN(got.time)){
   el.dateTime=got.dayOnly?day(new Date(got.time)):new Date(got.time).toISOString();
   if(options?.relative!==false&&options?.now===undefined){el.className='wx-when';live.set(el,[raw,options])}
  }
  return el
 }
 const dateNode=(raw,options)=>dress(document.createElement('time'),raw,options);
 // Une vue calculée par Rust porte l’instant dans <time> et le code WAPT dans <data>.
 function fill(root){
  for(const el of root.querySelectorAll('time[datetime]')){const got=el.textContent;dress(el,el.getAttribute('datetime')).dataset.raw=got}
  for(const el of root.querySelectorAll('data[value]')){const n=stateNode(el.getAttribute('value'),el.className);n.dataset.raw=el.textContent;el.replaceWith(n)}
 }
 // Une copie faite depuis une vue garde le texte de Rust, sans l’âge affiché.
 function source(node){
  const copy=node.cloneNode(true);
  for(const el of copy.querySelectorAll('[data-raw]'))el.textContent=el.dataset.raw;
  return copy.textContent
 }
 // « il y a 3 h » reste vrai sans relire le serveur. Seules les dates affichées sont réécrites.
 const live=new WeakMap(),reads=new WeakMap();
 function tick(){
  for(const el of document.querySelectorAll('time.wx-when')){const v=live.get(el);if(v){const t=date(...v);if(el.textContent!==t)write(el,t)}}
  for(const el of document.querySelectorAll('time.wx-read'))if(reads.has(el))stamp(el)
 }
 // Une lecture directe ne vaut que pour son heure. Après dix minutes, elle le dit d’elle-même.
 function stamp(el){
  const [at,note]=reads.get(el),old=Date.now()-at>600000,t='Lu à '+timeFmt.format(at)+(old?' · ancien':'')+(note?', '+note:'');
  if(el.textContent!==t)el.textContent=t;
  el.dataset.old=String(old)
 }
 function readNode(at,note=''){
  const el=document.createElement('time');el.className='wx-read';el.dateTime=new Date(at).toISOString();
  reads.set(el,[at,note]);stamp(el);return el
 }
 if(typeof document!=='undefined'&&document.querySelectorAll)setInterval(()=>{if(!document.hidden)tick()},60000);
 const entry=(text,tone)=>[text,tone,true];
 // Un essai Rust relit ces listes : les filtres et les bilans donnent le même mot au même code.
 const badCodes=['ERROR','ERRORS','FAILED','FAILURE','ERREUR','ECHEC','KO','CRITICAL'];
 const badHost=['INSTALL-ERROR','UPGRADE-ERROR'];
 const domains={
  host:new Map([
   ['OK',entry('OK','ok')],['UP-TO-DATE',entry('OK','ok')],
   ['TO-UPGRADE',entry('À mettre à jour','warn')],['UPGRADE-NEEDED',entry('À mettre à jour','warn')],
   ['TO-UPDATE',entry('À mettre à jour','warn')],['UPDATES-NEEDED',entry('À mettre à jour','warn')],
   ['UPGRADE',entry('À mettre à jour','warn')],['A-METTRE-A-JOUR',entry('À mettre à jour','warn')],
   ['WARNING',entry('Avertissement','warn')],['RUNNING',entry('En cours','run')],['PENDING',entry('En attente','run')],
   ['UNKNOWN',entry('Inconnu','none')],['INCONNU',entry('Inconnu','none')]
  ]),
  audit:new Map([['OK',entry('OK','ok')],['WARNING',entry('Avertissement','warn')],['UNKNOWN',entry('Inconnu','none')],['INCONNU',entry('Inconnu','none')]]),
  package:new Map([
   ['OK',entry('Installé','ok')],['WARNING',entry('Avertissement','warn')],
   ['INIT',entry('Préparation','run')],['DOWNLOAD',entry('Téléchargement','run')],
   ['PENDING',entry('En attente','run')],['RUNNING',entry('En cours','run')],
   ['INSTALLING',entry('Installation','run')],['UPGRADING',entry('Mise à jour en cours','run')],
   ['REMOVING',entry('Retrait','run')],['RETRY',entry('Nouvel essai','run')],
   ['CANCELED',entry('Annulé','off')],['CANCELLED',entry('Annulé','off')],
   ['MISSING',entry('Absent','warn')],['NEED-UPGRADE',entry('À mettre à jour','warn')],
   ['TO-UPGRADE',entry('À mettre à jour','warn')],['NEED-REMOVE',entry('À retirer','warn')],
   ['TO-REMOVE',entry('À retirer','warn')],['NEED-INSTALL',entry('À installer','warn')],
   ['TO-INSTALL',entry('À installer','warn')],['UNKNOWN',entry('Inconnu','none')]
  ]),
  // Correctifs Windows, d’après l’agent. Un correctif écarté l’est par les règles du parc.
  update:new Map([['OK',entry('Installé','ok')],['INSTALLED',entry('Installé','ok')],['INSTALLÉE',entry('Installé','ok')],
   ['PENDING',entry('En attente','run')],['MISSING',entry('En attente','run')],['NON-INSTALLÉE',entry('En attente','run')],['DISCARDED',entry('Écarté','off')]]),
  service:new Map([
   ['RUNNING',entry('Démarré','ok')],['STOPPED',entry('Arrêté','off')],
   ['PAUSED',entry('En pause','warn')],['START-PENDING',entry('Démarrage','run')],
   ['STOP-PENDING',entry('Arrêt en cours','run')]
  ])
 };
 for(const code of badCodes)for(const domain of ['host','audit','package','update'])domains[domain].set(code,entry('Erreur','bad'));
 for(const code of badHost)for(const domain of ['host','package'])domains[domain].set(code,entry('Erreur','bad'));
 const reachOk=new Set(['true','1','yes','ok','reachable','connected','online','oui','joignable','en ligne']);
 const reachOff=new Set(['false','0','no','ko','disconnected','unreachable','offline','non','injoignable','hors ligne']);
 function state(code,domain='host'){
  if(isAbsent(code))return {text:'–',tone:'none',code:'',known:false};
  if(domain==='reach'){
   const key=typeof code==='boolean'?String(code):String(code).trim().toLowerCase();
   if(reachOk.has(key))return {text:'Joignable',tone:'ok',code,known:true};
   if(reachOff.has(key))return {text:'Hors ligne',tone:'off',code,known:true};
   return {text:'Inconnu',tone:'none',code,known:false}
  }
  const key=String(code).trim().normalize('NFD').replace(/[\u0300-\u036f]/g,'').toUpperCase().replace(/[ _]/g,'-').replace(/-+/g,'-');
  const hit=(domains[domain]||domains.host).get(key);
  if(!hit)return {text:'Inconnu',tone:'none',code,known:false};
  return {text:hit[0],tone:hit[1],code,known:hit[2]}
 }
 // Le même état dans un titre ou une phrase. Un code nouveau reste lisible.
 function word(code,domain){
  const got=state(code,domain);
  return got.known?got.text:got.code===''?'':'Inconnu ('+String(got.code).trim()+')'
 }
 const symbols={ok:'✓',warn:'!',bad:'✕',run:'…',off:'○',none:'?'};
 // Une forme et un texte en plus de la couleur, pour tout état affiché.
 function mark(text,tone='none'){
  const el=document.createElement('span'),icon=document.createElement('i');
  el.className='tag wx-state';
  el.setAttribute('data-tone',tone);
  icon.setAttribute('aria-hidden','true');
  icon.textContent=symbols[tone]||symbols.none;
  el.append(icon,document.createTextNode(' '+text));
  return el
 }
 function stateNode(code,domain){
  const got=state(code,domain),el=mark(got.text,got.tone);
  if(got.code!==''&&got.code!=null)el.title='Code WAPT · '+got.code;
  return el
 }
 // Morceaux séparés par « · ». Une date et un état y restent des éléments vivants. Un tableau colle ses éléments.
 function sentence(el,...parts){
  const kept=parts.filter(p=>p!=null&&p!==''&&p!==false);
  el.replaceChildren(...kept.flatMap((p,i)=>[i?' · ':'',...[].concat(p)]).filter(p=>p!==''));
  return el
 }
 function number(n,digits=0){
  if(typeof n!=='number'||!Number.isFinite(n))return '–';
  const d=Number.isSafeInteger(digits)&&digits>=0&&digits<=20?digits:0;
  let fmt=numberCache.get(d);
  if(!fmt){
   fmt=new Intl.NumberFormat('fr-FR',{minimumFractionDigits:d,maximumFractionDigits:d});
   numberCache.set(d,fmt)
  }
  return fmt.format(n)
 }
 function plural(n,word,pluralForm){
  if(typeof n!=='number'||!Number.isFinite(n))return '–';
  return number(n)+' '+(Math.abs(n)<2?word:(pluralForm||word+'s'))
 }
 function bytes(n){
  if(typeof n!=='number'||!Number.isFinite(n)||n<0)return '–';
  if(n<1024)return plural(n,'octet');
  const units=['Kio','Mio','Gio','Tio','Pio'];
  let v=n/1024,i=0;
  // Arrondir avant de choisir l’unité : 1 048 575 octets font « 1 Mio », pas « 1 024 Kio ».
  while(Math.round(v)>=1024&&i<units.length-1){v/=1024;i++}
  const text=v>=99.95?number(v,0):number(v,1).replace(/,0$/,'');
  return text+' '+units[i]
 }
 // Les pastilles, compteurs et messages colorés sans passer par mark reprennent ses signes. Le texte
 // vide après « / » évite de les faire lire à voix haute.
 const signed={ok:'.tag.ok,.tag.ad-fresh,.pa-metric.ok>.caps,.note.success:not(:has(svg)),#formMessage[data-kind=ok]',
  warn:'.tag.warn,.tag.pc-warn,.tag.ad-expired,.pa-metric.warn>.caps,.ad-alert-hit .ad-big-num,.bar-badge[data-kind=warn],.note.warning:not(:has(svg))',
  bad:'.tag.bad,.tag.pc-bad,.tag.db-error,.pa-metric.bad>.caps,.bar-badge[data-kind=error],.term-error,#formMessage[data-kind=error],#apiMsg[data-kind=error]'};
 // Une pastille trop petite pour un signe garde une forme : disque joignable, anneau hors ligne, tiret inconnu.
 const dots=':root #dashboard .db-dot.off{box-sizing:border-box;background:none;border:2px solid #7c8ca3}'
  +':root #dashboard .db-dot.unknown{height:2px;border:0;border-radius:1px;background:#7c8ca3;vertical-align:middle}';
 // Le même état a la même forme et la même couleur partout. Le sombre définit --wx-amber et --wx-red.
 if(typeof document!=='undefined'&&document.head)document.head.append(Object.assign(document.createElement('style'),{textContent:
  'td>.tag.wx-state{white-space:nowrap}time.wx-when>span{white-space:nowrap}.wx-state i{font-style:normal;font-weight:700}'+[['ok','teal','teal-soft'],['warn','wx-warn','wx-amber,#fff0d3'],['bad','danger','wx-red,#fceaf0'],['run','wx-accent','wx-soft']]
   .map(([tone,ink,back])=>`:root .tag.wx-state[data-tone=${tone}]{color:var(--${ink});background:var(--${back})}`).join('')
  +Object.entries(signed).map(([tone,list])=>`:is(${list})::before{content:"${symbols[tone]} " / "";font-weight:700}`).join('')+dots}));
 window.wxFormat=Object.freeze({instant,date,age,title,dateNode,readNode,fill,source,tick,state,word,mark,stateNode,sentence,number,plural,bytes})
})();
