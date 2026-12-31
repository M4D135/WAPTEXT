;(()=>{
 'use strict';
 // Ce que Postes sait d’une fiche : ses colonnes, leurs valeurs et ses critères de recherche.
 // Aucun accès au document : Postes, les vues enregistrées et les essais lisent les mêmes règles.
 // Un texte comparable ne se prépare qu’au premier besoin. Dix mille fiches s’ouvrent donc sans
 // attendre un travail dont personne ne se servira peut-être.
 const {fold}=window.wxRecherche,{instant,date,age,state}=window.wxFormat;
 const clean=v=>String(v??'').trim();
 // clé, nom dans la recherche, titre, ce que dit la colonne, autres noms acceptés
 const columns=Object.freeze([
  ['name','poste','Poste','Nom court donné par l’agent WAPT.',['nom']],
  ['site','site','Site métier','Site retenu par WAPTEXT, d’après le nom du poste et son unité.'],
  ['status','statut','État WAPT','Dernier état des paquets annoncé par l’agent.',['etat']],
  ['version','agent','Agent','Version de l’agent WAPT.',['version']],
  ['reachable','connexion','Connexion','L’agent répondait-il au serveur au moment du relevé ?'],
  ['contact','contact','Dernier contact','Dernier échange entre l’agent et le serveur WAPT.'],
  ['user','utilisateur','Utilisateur','Session signalée par WAPT, sinon dernier compte connu.'],
  ['ip','ip','Adresse IP','Adresses annoncées par l’agent.'],
  ['os','os','Système','Système annoncé par l’agent.',['systeme']],
  ['audit','audit','Audit','Résultat des audits de paquets.'],
  ['ou','ou','Unité d’organisation','Unité de l’ordinateur, lue par l’agent.'],
  ['model','modele','Modèle','Modèle annoncé par le matériel.'],
  ['inventory','inventaire','Inventaire','Date du dernier inventaire envoyé par l’agent.'],
  ['fqdn','fqdn','FQDN','Nom DNS complet.',['dns']],
  ['uuid','uuid','UUID','Identifiant de la fiche dans WAPT.'],
  ['adsite','sitead','Site AD brut','Site Active Directory, tel que l’agent le donne.'],
  ['siteName','lieu','Lieu','Nom du lieu dans votre table des sites.'],
  ['siteTown','ville','Ville','Ville du lieu dans votre table des sites.'],
  ['serviceCode','service','Service','Code du service rattaché.'],
  ['ouSite','siteou','Site OU','Code de site trouvé dans l’unité.'],
  ['siteOrigin','origine','Origine du site','Ce qui a permis de retenir le site métier.'],
  ['siteIssue','ecart','Écart de site','Le nom et l’unité ne désignent pas le même site.'],
  ['nameSite','sitenom','Code du nom','Code de site trouvé dans le nom du poste.']
 ].map(([key,name,title,help,aliases=[]])=>Object.freeze({key,name,title,help,aliases})));
 const stamps=['contact','inventory'],coded=['status','audit'],keys=columns.map(c=>c.key),plain=keys.filter(k=>!stamps.includes(k));
 // Calculés par WAPTEXT : vides pour tout le monde, ils disent bien qu’il n’y a rien à signaler.
 const derived=['name','site','siteName','siteTown','serviceCode','ouSite','siteOrigin','siteIssue','nameSite'];
 const known={online:'Joignable',offline:'Hors ligne'};
 const reach=v=>({ok:known.online,off:known.offline})[state(v,'reach').tone]||'';

 // Une date illisible n’est ni récente ni ancienne : elle s’affiche telle quelle et se trie en dernier.
 function time(raw){
  let t=instant(raw)?.time??null;
  if(Number.isNaN(t))t=Date.parse(clean(raw).replace(/^(\d\d)\/(\d\d)\/(\d{4})/,'$3-$2-$1'));
  return Number.isFinite(t)&&Math.abs(t)<=864e13?t:null
 }
 class Poste{
  constructor(host,index){this.host=host;this.index=index;this.read()}
  // Sélection, groupes et historique gardent ces objets : un site corrigé se relit sur place.
  read(){
   const h=this.host;
   for(const k of plain)this[k]=clean(h[k]);
   this.adsite=this.site;this.site=clean(h.businessSite??h.site);
   this.name=this.name||this.fqdn;this.reachable=reach(h.reachable);
   for(const k of coded)this[k]=this[k].toUpperCase();
   this.memo={}
  }
  get contact(){const t=this.memo.contactAt;return t===undefined?this.memo.contactAt=time(this.host.contact):t}
  get inventory(){const t=this.memo.inventoryAt;return t===undefined?this.memo.inventoryAt=time(this.host.inventory):t}
  get full(){return this.memo.full??=fold(this.fqdn).replace(/\.$/,'')}
  get short(){return this.memo.short??=fold(this.name).split('.')[0]}
  // Ce que montre la colonne, sans mise en forme : copie, export, impression, valeurs d’un filtre.
  text(key){
   const v=this[key];
   if(stamps.includes(key))return clean(this.host[key])?date(this.host[key],{relative:false}).replace(/^–$/,''):'';
   if(coded.includes(key))return v?state(v,key==='audit'?'audit':'host').text:'';
   return v||''
  }
  // Les mêmes valeurs, prêtes à être comparées à une saisie. Un code WAPT reste cherchable à côté du mot français.
  folded(key){return this.memo[key]??=this.fold(key)}
  fold(key){
   if(coded.includes(key))return this[key]?[fold(this.text(key)),fold(this[key])]:[''];
   if(key==='reachable')return fold(this.reachable)||'inconnu';
   if(!stamps.includes(key))return fold(this[key]);
   if(this[key]===null)return fold(this.host[key]);
   const short=this.text(key),d=new Date(this[key]);
   return [short,short+':'+String(d.getSeconds()).padStart(2,'0')]
  }
  // Recherche libre : toutes les colonnes telles que le serveur les a écrites.
  get query(){return this.memo.query??=fold(keys.map(k=>stamps.includes(k)?clean(this.host[k]):this[k]).join(' '))}
 }

 // Comptes d’un poste, un ensemble par source : session vue par WAPT, dernier compte connu.
 function accounts(r){
  const by={};
  for(const u of Array.isArray(r.host.relationUsers)?r.host.relationUsers:[]){
   const login=fold(u?.login||clean(u?.account).split('\\').pop().split('@')[0]);
   if(login)(by[u.source]??=new Set()).add(login)
  }
  return Object.values(by)
 }
 // Deux relevés du même poste qui ne citent aucun compte commun.
 const conflict=r=>{const sets=accounts(r);return sets.some((a,i)=>sets.slice(i+1).some(b=>![...a].some(x=>b.has(x))))};

 const meanings=new Map(Object.entries({
  erreur:'erreur',erreurs:'erreur','a mettre a jour':'a mettre a jour','mise a jour':'a mettre a jour',maj:'a mettre a jour',
  ok:'ok','a jour':'ok',avertissement:'avertissement',attention:'avertissement','en cours':'en cours','en attente':'en attente',inconnu:'inconnu'
 }));
 const GIB=2**30,sizes={mo:2**20,mio:2**20,go:GIB,gio:GIB,to:1024*GIB,tio:1024*GIB};
 const NOT_READ='Ce critère demande le relevé étendu du parc, qui n’a pas été lu.';
 const NOT_GIVEN='Le relevé étendu ne donne pas cette information.';
 const NO_SOFTWARE='Les logiciels de tout le parc ne sont pas lus. La fiche d’un poste montre les siens.';

 // wide() rend le relevé étendu : {at, data(uuid)}, ou rien tant qu’il n’a pas été lu.
 function create({now=Date.now,wide=()=>null}={}){
  let rows=[],memo={},given='';
  const once=(key,make)=>Object.hasOwn(memo,key)?memo[key]:memo[key]=make();
  // Un parc vide compte bien zéro poste. Un parc où personne n’a la réponse ne compte rien.
  const some=(key,test)=>once(key,()=>!rows.length||rows.some(test));
  const filled=key=>()=>some('known '+key,r=>stamps.includes(key)?r[key]!==null:!!r[key]);

  // La version la plus récente du relevé sert de référence tant qu’aucune autre n’est donnée.
  const reference=()=>given||once('newest',()=>window.wxAnalyses.agents(rows,'').versions[0]?.version||'');
  const late=()=>once('late',()=>new Set(window.wxAnalyses.agents(rows,reference()).late));
  const networks=()=>once('networks',()=>{
   const list=window.wxAnalyses.subnets(rows);
   return {odd:new Set(list.flatMap(s=>s.odd)),usual:new Map(list.filter(s=>s.network).map(s=>[s.site,s.network]))}
  });

  // Une fiche sans UUID, ou dont l’UUID est partagé, ne reçoit la mesure de personne.
  const alone=()=>once('alone',()=>{const n=new Map();for(const r of rows)n.set(fold(r.uuid),(n.get(fold(r.uuid))||0)+1);return n});
  const measure=r=>{const id=fold(r.uuid);return id&&alone().get(id)===1&&wide()?.data(id)||null};
  const disk=w=>{const list=Array.isArray(w?.drives)?w.drives:[];return list.find(d=>d?.system===true)||list.find(d=>/^c:?$/i.test(clean(d?.name)))||null};
  const full=()=>once('full',()=>new Set(window.wxAnalyses.hardware(rows,wide()?{get:id=>wide().data(id)}:null).disk.map(d=>d.row)));
  const extended=(key,name,title,has,field,lack='')=>({key,name,title,extended:true,need:'extended',measured:r=>has(measure(r)),
   missing:()=>once('wide '+key,()=>rows.some(r=>has(measure(r))))?'':lack||(wide()?.at?NOT_GIVEN:NOT_READ),...field});
  const list=v=>v===true?['attendu']:v===false?[]:(Array.isArray(v)?v:[v]).map(fold).filter(Boolean);

  const own={
   site:{type:'exact'},nameSite:{type:'exact'},
   status:{state:v=>meanings.get(v)||(s=>s.known?fold(s.text):'')(state(v,'host'))},
   audit:{state:v=>meanings.get(v)||(s=>s.known?fold(s.text):'')(state(v,'audit'))},
   reachable:{state:v=>fold(reach(v)),label:c=>c==='joignable'?known.online:known.offline,value:r=>fold(r.reachable)},
   version:{marks:{retard:{title:()=>'en retard sur '+reference(),test:r=>late().has(r),
    missing:()=>reference()?'':'Aucune version d’agent lisible dans ce relevé.'}}},
   contact:{type:'date',example:'>30j'},inventory:{type:'date',example:'>30j'},
   user:{marks:{conflit:{title:'comptes différents selon le relevé',test:conflict,
    missing:()=>some('accounts',r=>accounts(r).length>1)?'':'Aucun poste n’a deux relevés de compte à comparer.'}}},
   siteIssue:{missing:()=>some('sites',r=>r.siteIssue||r.nameSite&&(r.ouSite||r.adsite))?'':'Aucun poste n’a à la fois un site dans son nom et une unité à comparer.'},
   ip:{type:'ip',marks:{inhabituelle:{title:'hors du réseau habituel de son site',test:r=>networks().odd.has(r),
    missing:()=>networks().usual.size?'':'Aucun site n’a de réseau majoritaire dans ce relevé. Il faut au moins cinq postes avec une adresse.'}}}
  };
  for(const key of coded){
   const domain=key==='audit'?'audit':'host',texts=new Map();
   own[key].label=c=>texts.get(c)||c;own[key].value=r=>r[key]?r.folded(key)[0]:'';
   for(const v of ['ERROR','TO-UPGRADE','OK','WARNING','RUNNING','PENDING','UNKNOWN']){const t=state(v,domain).text;texts.set(fold(t),t)}
  }
  const fields=[...columns.map(c=>({...c,value:stamps.includes(c.key)?r=>r[c.key]:r=>r.folded(c.key),shown:r=>r.folded(c.key),
    ...(derived.includes(c.key)?{}:{known:filled(c.key)}),...own[c.key]})),
   extended('disk','disque','Disque système',w=>typeof disk(w)?.free==='number',{aliases:['libre'],type:'number',units:sizes,unit:'go',labels:{mo:'Mio',mio:'Mio',go:'Gio',gio:'Gio',to:'Tio',tio:'Tio'},
    example:'<10go',value:r=>{const n=disk(measure(r))?.free;return typeof n==='number'?n:null},
    marks:{plein:{title:'presque plein, moins de 10 % ou de 10 Gio libres',test:r=>full().has(r)}}}),
   extended('boot','demarrage','Dernier démarrage',w=>!!clean(w?.boot),{type:'date',example:'>30j',value:r=>time(measure(r)?.boot)}),
   extended('pending','redemarrage','Redémarrage',w=>w?.pending!==undefined&&w?.pending!==null,{value:r=>list(measure(r)?.pending),
    marks:{attendu:{title:'attendu par Windows ou par un paquet',test:r=>list(measure(r)?.pending).length>0}}}),
   extended('group','groupe','Groupe WAPT',w=>Array.isArray(w?.groups),{value:r=>list(measure(r)?.groups)}),
   extended('adgroup','groupead','Groupe AD',w=>Array.isArray(w?.adGroups),{value:r=>list(measure(r)?.adGroups)}),
   // Le nom vient de la normalisation de WAPT. Aucun bouton ne lit ces listes d’ici : le motif ne promet rien.
   extended('software','logiciel','Logiciel',w=>Array.isArray(w?.software),{need:'software',value:r=>list(measure(r)?.software)},NO_SOFTWARE)
  ];
  const engine=window.wxRecherche.create({fields,words:r=>r.query,names:r=>[r.short,r.full],now});
  return Object.freeze({
   columns,fields,engine,
   get rows(){return rows},
   load(hosts){memo={};rows=hosts.flatMap((h,i)=>h&&typeof h==='object'?[new Poste(h,i)]:[]);return rows},
   // Les fiches n’ont pas bougé, mais ce qu’on en déduit doit être recalculé.
   refresh(){memo={}},
   // Des sites ont été corrigés dans les mêmes fiches.
   reread(){
    memo={};
    for(const r of rows){
     const h=r.host;
     if(r.site!==clean(h.businessSite??h.site)||['siteName','siteTown','siteOrigin','siteIssue','serviceCode','ouSite','nameSite'].some(k=>r[k]!==clean(h[k])))r.read()
    }
   },
   reference,setReference(version){given=clean(version);memo={}},
   usualNetwork:r=>networks().usual.get(r.site)||'',unusual:r=>networks().odd.has(r),
   measure,wideAt:()=>wide()?.at||null
  })
 }
 // Pourquoi un poste est à recontacter. La recherche décide, ceci ne fait que le dire.
 const followQuery=days=>'connexion:"hors ligne" contact:>'+days+'j inventaire:[absent]|>'+days+'j';
 const followReason=(r,now=Date.now())=>['Hors ligne','contact '+age(r.contact,now),r.inventory===null?'aucun inventaire':'inventaire '+age(r.inventory,now)].join(' · ');
 window.wxChamps=Object.freeze({create,columns,reach,time,conflict,followDays:Object.freeze([7,30,90]),followQuery,followReason})
})();
