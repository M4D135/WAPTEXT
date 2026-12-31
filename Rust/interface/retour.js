;(()=>{
 'use strict';
 // Une actualisation efface les cases et ferme le groupe ouvert. Le bandeau dit quels
 // postes le nouveau relevé retrouve sans doute possible. Rien ne se recoche sans un clic.
 const {plural,number}=window.wxFormat;
 const can=()=>window.wxFeatures?.can('recheck')!==false;
 // État, mot au singulier et au pluriel, raison donnée dans la liste.
 const states=[
  ['found','retrouvé','retrouvés'],
  ['shared','en double','en double',t=>'Son identifiant WAPT désigne plusieurs fiches'+(t.now.length>1&&t.now.length<4?' : '+t.now.map(h=>str(h.name||h.fqdn)||'Sans nom').join(', '):'')+'.'],
  ['changed','à vérifier','à vérifier',t=>t.now.length?'Même identifiant WAPT, autre nom : '+str(t.now[0].name||t.now[0].fqdn)+'.':'Même nom, autre identifiant WAPT.'],
  ['unsafe','sans identifiant sûr','sans identifiant sûr',()=>'Sa fiche n’a pas de nom ou d’identifiant WAPT valide.'],
  ['gone','absent','absents',()=>'Absent du nouveau relevé.']
 ];
 const LONG=200;
 // Avant la relecture : les traces. Après : leur suite dans le relevé affiché.
 let before=null,checked=[],group=[],label='',size=0,done=0;
 const bar=el('div'),text=el('div','fill'),ticks=el('p'),scope=el('p'),actions=el('div','actions'),area=el('div');
 bar.id='wxRetour';bar.setAttribute('role','region');bar.setAttribute('aria-label','Sélection d’avant l’actualisation');
 text.setAttribute('role','status');area.id='wxRetourList';area.hidden=true;
 const press=(title,image,kind,run)=>{const b=button(title,image,kind,()=>{if(!locked())run()});b.type='button';return b};
 const again=press('Recocher','ok','soft',recheck),rest=press('Voir','list','outline',()=>unfold(area.hidden)),leave=press('Ignorer','close','link',close);
 rest.setAttribute('aria-controls',area.id);
 text.append(ticks,scope);actions.append(again,rest,leave);bar.append(icon('monitor'),text,actions,area);
 const lost=list=>list.filter(t=>t.state!=='found');
 function tally(list,all=true){
  const parts=states.map(([state,one,many])=>[list.filter(t=>t.state===state).length,one,many]);
  const words=parts.slice(all?0:1).filter(([n])=>n).map(([n,one,many])=>number(n)+' '+(n>1?many:one));
  return (all&&!parts[0][0]?['aucun retrouvé']:[]).concat(words).join(', ')
 }
 // Un poste peut être à la fois coché et dans le groupe. Il ne se lit qu’une fois.
 const others=()=>[...new Map([...lost(checked),...group].map(t=>[t.id+'\n'+t.name+'\n'+t.state,t])).values()];
 function draw(){
  const n=checked.length,found=n-lost(checked).length,left=others();
  bar.hidden=!(n&&!done)&&!left.length;
  if(bar.hidden){unfold(false);return}
  ticks.textContent=!n?'':done?plural(done,'poste recoché','postes recochés')+(lost(checked).length?'. Restent '+tally(checked,false)+'.':'.'):
   plural(n,'poste coché','postes cochés')+' avant l’actualisation : '+tally(checked)+'.';
  scope.textContent=group.length?'Groupe « '+label+' » : '+plural(group.length,'poste')+' sur '+number(size)+(group.length>1?' non retrouvés (':' non retrouvé (')+tally(group,false)+').':'';
  for(const p of [ticks,scope])p.hidden=!p.textContent;
  again.hidden=!found||!!done;again.lastElementChild.textContent=found>1?'Recocher les '+number(found):'Recocher ce poste';
  rest.hidden=!left.length;
  rest.lastElementChild.textContent=(area.hidden?'Voir ':'Masquer ')+(found||done?left.length>1?'les '+number(left.length)+' autres':'l’autre':left.length>1?'les '+number(left.length)+' postes':'le poste');
  leave.lastElementChild.textContent=n&&!done?'Ignorer':'Fermer'
 }
 function unfold(open){
  area.hidden=!open;rest.setAttribute('aria-expanded',String(open));
  if(!open){area.replaceChildren();if(!bar.hidden)draw();return}
  const list=others(),lines=el('ul'),why=t=>states.find(([state])=>state===t.state)[3](t);
  lines.append(...list.slice(0,LONG).map(t=>{
   const line=el('li');line.append(el('strong','',t.name||'Sans nom'),el('span','',t.site||'–'),el('span','',why(t)));return line
  }));
  area.append(lines);
  if(list.length>LONG)area.append(el('small','','Les '+number(LONG)+' premiers sont affichés. La copie contient toute la liste.'));
  area.append(press('Copier la liste','copy','link',()=>send('Copy',{text:list.map(t=>[t.name||'Sans nom',t.site,why(t)].join('\t')).join('\r\n')})));
  draw()
 }
 // La sélection vient de ce geste. Elle s’ajoute aux cases cochées depuis et s’annule de même.
 function recheck(){
  const hosts=checked.filter(t=>t.state==='found').map(t=>t.host);
  window.wxPostes.recheck(hosts);done=hosts.length;before=null;draw();
  notice(plural(done,'poste recoché','postes recochés')+'.','ok');
  (bar.hidden?$('title'):rest).focus({preventScroll:true})
 }
 function forget(){before=null;checked=group=[];label='';size=done=0;draw()}
 function close(){forget();$('title').focus({preventScroll:true})}
 // Postes efface ses cases en recevant le relevé. Elles se lisent donc avant lui.
 function hold(){
  const marks=can()&&window.wxPostes.marks();
  // Sans autre case cochée, la question restée sans réponse vaut encore.
  before=marks?{checked:marks.checked.length?marks.checked:before?.checked||[],group:marks.group}:null
 }
 window.addEventListener('wxData',({detail})=>{
  const {follow}=window.wxUuid;
  unfold(false);done=0;checked=before?follow(before.checked,detail):[];
  // Le groupe se rouvre depuis sa carte. Seuls ses postes non retrouvés manquent ici.
  const {label:name='',hosts=[]}=before?.group||{};
  label=name;size=hosts.length;group=follow(hosts,detail).filter(t=>!t.host);
  draw()
 });
 window.addEventListener('wxClear',forget);
 window.addEventListener('wxFeaturesChanged',()=>{if(!can())forget()});
 // Postes et Lots montrent la même sélection.
 const place=lots=>(lots?$('lotsPanel'):$('machineTable').closest('.pc-results')).before(bar);
 window.addEventListener('wxPage',({detail})=>place(detail==='Lots'));
 place(page==='Lots');forget();
 window.wxRetour={hold};
 document.head.append(el('style','',`
 #wxRetour{display:flex;flex-wrap:wrap;align-items:center;gap:8px 11px;min-width:0;padding:9px 12px;border:1px solid var(--line);border-left:3px solid var(--wx-accent);border-radius:10px;background:var(--wx-soft)}
 #wxRetour[hidden],#wxRetour [hidden]{display:none}
 #wxRetour>svg{width:17px;height:17px;flex:none;color:var(--wx-accent)}
 #wxRetour .fill{flex:1 1 300px;min-width:0}
 #wxRetour p{font-size:13px;line-height:1.5;color:var(--ink);overflow-wrap:anywhere}
 #wxRetour .actions{gap:6px 8px;align-items:center;flex-wrap:wrap}
 #wxRetour button{min-height:30px;padding:4px 10px;font-size:12.5px}
 #wxRetourList{flex:1 1 100%;min-width:0;max-height:230px;overflow:auto}
 #wxRetourList ul{display:grid;margin:0;padding:0;list-style:none;font-size:12.5px;line-height:1.45}
 #wxRetourList li{display:grid;grid-template-columns:minmax(0,2fr) minmax(0,1.5fr) minmax(0,6fr);gap:2px 12px;padding:5px 0;border-bottom:1px solid var(--line)}
 #wxRetourList li>*{min-width:0;overflow-wrap:anywhere}
 #wxRetourList small{display:block;margin-top:6px}
 #wxRetour:not([hidden])+.pc-results>.pc-tools:has([data-count="0"]){display:none}
 @media(max-width:660px){#wxRetourList li{grid-template-columns:1fr 1fr}#wxRetourList li>:last-child{grid-column:1/-1}}
 `))
})();
