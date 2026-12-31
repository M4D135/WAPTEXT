;(()=>{
 'use strict';
 // Passage d’une vague à la suivante : un verdict, aucune action.
 const parseTime=v=>{if(typeof v!=='string'||!/^\d{2}:\d{2}$/.test(v))return null;const h=Number(v.slice(0,2)),m=Number(v.slice(3,5));return h<24&&m<60?h*60+m:null};
 const validDays=days=>Array.isArray(days)&&days.length>0&&days.every(d=>Number.isInteger(d)&&d>=1&&d<=7);
 const isoDay=d=>{const g=d.getDay();return g===0?7:g};
 const WEEKDAYS=['dimanche','lundi','mardi','mercredi','jeudi','vendredi','samedi'];
 const MONTHS=['janvier','février','mars','avril','mai','juin','juillet','août','septembre','octobre','novembre','décembre'];
 const pad=v=>String(v).padStart(2,'0');
 const formatNext=t=>{const d=new Date(t);return WEEKDAYS[d.getDay()]+' '+d.getDate()+' '+MONTHS[d.getMonth()]+' à '+pad(d.getHours())+':'+pad(d.getMinutes())};

 function check(rule){
  if(!rule||typeof rule!=='object'||Array.isArray(rule))return{ok:false,errors:['Règle de passage absente.']};
  const errors=[];
  if(typeof rule.audit!=='boolean')errors.push('Dites si un audit réussi est exigé.');
  if(!Number.isInteger(rule.limit)||rule.limit<0||rule.limit>100)errors.push('Seuil d’échecs : un nombre entier de 0 à 100 %.');
  if(rule.window!==null&&rule.window!==undefined){
   const w=rule.window;
   if(!w||typeof w!=='object'||Array.isArray(w))errors.push('Plage horaire à vérifier.');
   else{
    const from=parseTime(w.from),to=parseTime(w.to);
    if(from===null||to===null)errors.push('Plage horaire : deux heures au format 08:00.');
    else if(from===to)errors.push('Plage horaire : le début et la fin sont identiques.');
    if(!validDays(w.days))errors.push('Plage horaire : choisissez au moins un jour.')
   }
  }
  return{ok:errors.length===0,errors}
 }

 function verdict(rows,rule,opts={}){
  const list=Array.isArray(rows)?rows:[];
  const o=opts&&typeof opts==='object'?opts:{};
  const sentAt=o.sentAt,auditRequired=rule?.audit===true;
  const limit=typeof rule?.limit==='number'&&Number.isFinite(rule.limit)?rule.limit:100;
  const out=list.map(row=>{
   const state=row?.state;
   let result,text;
   if(state==='verified'){
    // Un audit ancien ou sans date ne dit rien de l’envoi : rien n’est validé.
    const recent=typeof row?.auditAt==='number'&&Number.isFinite(row.auditAt)&&typeof sentAt==='number'&&Number.isFinite(sentAt)&&row.auditAt>sentAt;
    if(!auditRequired){result='ok';text='Vérifié'}
    else if(!recent){result='pending';text='Audit antérieur à l’envoi'}
    else if(row.audit==='OK'){result='ok';text='Vérifié'}
    else if(row.audit==='ERROR'){result='error';text='Audit en erreur'}
    else if(row.audit==='WARNING'){result='error';text='Audit avec avertissement'}
    else if(row.audit===''){result='pending';text='Audit manquant'}
    else{result='pending';text='État d’audit non reconnu'}
   }else if(state==='failed'){result='error';text='Échec'}
   else if(state==='blocked'){result='error';text='Bloqué'}
   else if(state==='unknown'){result='unknown';text='Inconnu'}
   else if(state==='planned'){result='pending';text='Non envoyé'}
   else if(state==='ready'){result='pending';text='Prêt à envoyer'}
   else if(state==='sent'){result='pending';text='En attente de vérification'}
   else if(state==='skipped'){result='pending';text='Non envoyé'}
   else{result='pending';text='En attente'}
   if(result==='error'&&typeof row?.tries==='number'&&Number.isFinite(row.tries)&&row.tries>=2)text='À relire avant tout nouvel essai';
   return{row,result,text}
  });
  const counts={ok:0,error:0,pending:0,unknown:0,total:out.length};
  for(const r of out)counts[r.result]++;
  const share=counts.total===0?0:100*(counts.error+counts.unknown)/counts.total;
  let state,decision=null;
  if(counts.total===0)state='wait';
  else if(counts.ok===counts.total){state='go';decision='go'}
  else if(share>limit){state='stop';decision='stop'}
  else if(counts.pending>0)state='wait';
  else state='decide';
  // decide reste sans decision : l’écran demande, le module ne tranche pas.
  return{state,rows:out,counts,share,decision}
 }

 function open(rule,now){
  const w=rule?.window;
  if(w===null||w===undefined)return{open:true,next:null,text:'Aucune plage horaire imposée'};
  const from=parseTime(w?.from),to=parseTime(w?.to);
  if(from===null||to===null||from===to||!validDays(w?.days))return{open:false,next:null,text:'Plage horaire à vérifier'};
  const at=typeof now==='number'&&Number.isFinite(now)?now:Date.now();
  const d=new Date(at);
  const minutes=d.getHours()*60+d.getMinutes();
  const today=isoDay(d),yesterday=isoDay(new Date(d.getFullYear(),d.getMonth(),d.getDate()-1));
  const isOpen=from<to?w.days.includes(today)&&minutes>=from&&minutes<to:(w.days.includes(today)&&minutes>=from)||(w.days.includes(yesterday)&&minutes<to);
  if(isOpen)return{open:true,next:null,text:'Dans la plage horaire'};
  // Date locale jour par jour : un ajout de 24 heures ment aux changements d’heure.
  for(let offset=0;offset<=7;offset++){
   const candidate=new Date(d.getFullYear(),d.getMonth(),d.getDate()+offset,Math.floor(from/60),from%60,0,0);
   if(candidate.getTime()>at&&w.days.includes(isoDay(candidate)))return{open:false,next:candidate.getTime(),text:'Hors plage horaire · prochaine ouverture '+formatNext(candidate.getTime())}
  }
  return{open:false,next:null,text:'Hors plage horaire'}
 }

 function retry(rows){
  if(!Array.isArray(rows))return[];
  return rows.filter(r=>{
   const h=r?.host;
   return r?.state==='failed'&&typeof r.tries==='number'&&Number.isFinite(r.tries)&&r.tries<2&&!!h&&typeof h==='object'&&!h.uuidIssue&&typeof h.uuid==='string'&&h.uuid.trim()!==''
  })
 }
 window.wxPassage=Object.freeze({check,verdict,open,retry})
})();
