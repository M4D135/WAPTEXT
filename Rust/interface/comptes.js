;(()=>{
 'use strict';
 // Comptes, groupes, paquets et sites hors de leur écran. Leurs gestes rejoignent le registre commun.
 // Chacun ouvre la fiche, l’aperçu ou la confirmation qui existent déjà. Aucun n’envoie rien lui-même.
 const clean=v=>String(v??'').trim();
 const called=t=>clean(t.display)||clean(t.name)||clean(t.login);
 const entry=(kind,id)=>({op:'openObject',key:kind+':'+id});
 const ask=(form,context)=>send('Studio',{module:'Annuaire',form,selected:[],revision:window.wxSource.current()?.revision||0},{page:'Annuaire',...context});
 // La fiche s’ouvre par son identifiant unique. Si l’explorateur lit déjà, elle attend son tour.
 const explore=kind=>target=>show('Annuaire',entry(kind,target.id));
 // Le geste part de l’écran où se trouve le technicien. Rust relit d’abord le compte, puis
 // vérifie que l’action vise bien cette fiche : une autre ouverte entre-temps, rien ne part.
 function act(op,target,done){
  if(window.wxReads.busy('annuaire')){notice('L’explorateur AD termine une lecture. Réessayez ensuite.','warn');return false}
  return ask(entry('user',target.id),{label:'Fiche de '+called(target),prompt:'Relecture du compte avant toute action…',
   // Relecture refusée : rien n’a été demandé, donc rien n’a changé.
   reply:r=>{if(r.ok&&!ask({op,id:target.id},{reply:done})&&locked())notice('Une autre opération est en cours. L’action n’a pas été demandée.','warn')}})
 }
 const listeners=new Set(),changed=target=>{for(const fn of listeners)fn(target)};
 // Un refus de la confirmation n’a rien changé. Tout autre résultat se relit, même incertain.
 const write=op=>target=>act(op,target,r=>{if(!r.decision)changed(target)});
 // Une lecture du compte dans l’explorateur : la fiche d’abord, puis le résultat demandé. L’écran
 // peut déjà lire quelque chose en s’ouvrant. La demande prend sa suite, sauf s’il a été quitté.
 function follow(run){
  if(page!=='Annuaire')return;
  if(locked()||window.wxReads.busy('annuaire'))setTimeout(()=>follow(run),50);else run()
 }
 const read=op=>target=>{
  show('Annuaire');
  queueMicrotask(()=>follow(()=>ask(entry('user',target.id),{reply:r=>{if(r.ok)ask({op})}})))
 };
 // Sans motif connu, le geste reste possible : Rust décide au moment de l’aperçu.
 const why=op=>target=>window.wxGarde?.readOnly()?'Lecture seule activée. Désactivez-la en haut de l’écran.':
  clean(target.reasons?.[op])||(op==='accountUnlock'&&target.locked===false?'Ce compte n’est pas verrouillé.':'');
 const copy=(field,fallback)=>target=>send('Copy',{text:clean(target[field])||clean(target[fallback])});
 const hosts=()=>!!window.wxSource.current();
 // Un compte ou un groupe se relit par son identifiant unique. Une ligne qui n’en porte que le nom
 // n’a aucun de ces gestes.
 // Les gestes de paquet et de site, comme la copie d’un compte, laisseront la place à ceux de
 // `menus.js` quand les deux branches se rejoindront.
 const readable=(shown=()=>true)=>t=>!!clean(t.id)&&shown(t);
 function installs(target){
  show('Requetes');document.querySelector('[data-query-op="package"]').click();
  const n=$('q-argument');n.value=target.name;n.dispatchEvent(new Event('input'));$('q-run').click()
 }
 const quoted=v=>'"'+clean(v).replace(/"/g,'')+'"';
 const find=text=>{if(window.wxPostes.open(text)===false)notice('Chargez le parc pour chercher ses postes.','warn')};
 for(const [on,group,gestures] of [
  ['account','',[
   ['call','Prise d’appel','phone',t=>window.wxPrise.open({account:t}),{feature:'Appel',shown:t=>!window.wxPrise.shows(t),words:['appel']}],
   ['card','Fiche dans l’explorateur AD','tree',explore('user'),{feature:'Annuaire',words:['fiche','compte']}]]],
  ['account','Accès',[
   ['accountUnlock','Déverrouiller…','unlock',write('accountUnlock'),{feature:['Annuaire','unlockAccount'],words:['déverrouiller'],danger:true,reason:why('accountUnlock')}],
   ['passwordReset','Réinitialiser le mot de passe…','key',write('passwordReset'),{feature:['Annuaire','passwordReset'],words:['réinitialiser','mot de passe'],danger:true,reason:why('passwordReset')}],
   ['accountEnable','Réactiver le compte…','ok',write('accountEnable'),{feature:['Annuaire','enableAccount'],words:['réactiver'],danger:true,shown:t=>t.enabled!==true,reason:why('accountEnable')}]]],
  ['account','Lectures',[
   ['lockouts','Verrouillages récents','lock',read('lockouts'),{feature:['Annuaire','lockouts'],words:['verrouillages']}],
   ['lastLogons','Dernière connexion par contrôleur','history',read('lastLogons'),{feature:['Annuaire','lastLogons'],words:['dernière connexion']}],
   ['machines','Ses postes dans le parc','monitor',t=>find('utilisateur:'+quoted(t.login)),{feature:'Postes',shown:t=>hosts()&&!!clean(t.login),words:['postes de']}],
   ['copy','Copier l’identifiant','copy',copy('login','name')]]],
  ['host','',[['call','Prise d’appel','phone',h=>window.wxPrise.open({host:h}),{feature:'Appel',effect:'read',shown:h=>!window.wxPrise.shows(h),words:['appel']}]]],
  ['group','',[
   ['card','Fiche du groupe dans l’explorateur AD','tree',explore('group'),{feature:'Annuaire',words:['fiche','membres']}],
   ['copy','Copier le nom du groupe','copy',copy('name','login')]]],
  ['package','',[
   ['installs','Postes qui ont ce paquet','list',installs,{feature:'Requetes',words:['installations']}],
   ['depot','Versions dans le dépôt','box',t=>{show('Depot');const n=$('dpSearch');n.value=t.name;n.dispatchEvent(new Event('input'))},{feature:'Depot',words:['versions']}],
   ['copy','Copier le nom du paquet','copy',copy('name')]]],
  ['site','',[
   ['machines','Postes de ce site','monitor',t=>find('site:'+quoted(t.code)),{feature:'Postes',words:['postes de']}],
   ['map','Sites et carte','location',()=>show('Terrain'),{feature:'Terrain',words:['carte']}],
   ['copy','Copier le code du site','copy',copy('code')]]]
 ])for(const [id,title,icon,run,more={}] of gestures)window.wxGestes.add(on,id,{title,icon,group,run,...more,...['account','group'].includes(on)&&{shown:readable(more.shown)}});
 window.wxComptes=Object.freeze({act,called,changed:fn=>{listeners.add(fn)},
  // Lecture en tâche de fond, sans toucher à la fiche de l’explorateur.
  read:(form,reply,context={})=>send('DirectoryAccount',form,{own:true,quiet:true,...context,reply})})
})();
