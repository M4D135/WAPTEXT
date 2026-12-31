'use strict';
// Parc fictif commun aux suites de Postes. Même nombre demandé, mêmes postes : quarante sites avec
// chacun son réseau, des adresses qui n’en font pas partie, des comptes qui se contredisent, des
// champs absents et des identités douteuses. Aucun nom, réseau ni compte réel.
const DAY=86400000,pad=(n,l)=>String(n).padStart(l,'0'),iso=t=>new Date(t).toISOString().slice(0,19);
const code=n=>String.fromCharCode(65+Math.floor(n/26))+String.fromCharCode(65+n%26);
const systems=['Windows 11 Entreprise','Windows 11 Entreprise','Windows 11 Entreprise','Windows 10 Entreprise','Windows Server 2022'];
const models=['Bureau 400 G9','Portable 840 G10','Portable 640 G8','Mini 260 G4','Tour Z2'];
exports.code=code;
exports.parc=(count=2844,now=Date.now())=>Array.from({length:count},(_,i)=>{
 const s=i%40,site=code(s),name=site+'P'+pad(i+1,6),user='EXEMPLE\\compte'+pad(i%1700,4),far=i%97===13;
 const days=i%11===5?45+i%80:i%6;
 const h={
  name,fqdn:name.toLowerCase()+'.exemple.invalid',uuid:'10000000-0000-4000-8000-'+pad(i+1,12),
  site:'Site-AD-'+site,businessSite:site,nameSite:site,siteName:'Lieu '+site,siteTown:'Ville '+site,serviceCode:'S'+pad(s%9,2),
  ouSite:site,siteOrigin:'Nom et OU',siteIssue:'',
  status:i%17===3?'ERROR':i%7===2?'TO-UPGRADE':'OK',audit:i%31===4?'WARNING':'OK',version:i%9===4?'2.5.5.15697':'2.6.1.17705',
  reachable:i%11===5?'DISCONNECTED':i%53===9?'':'OK',contact:iso(now-days*DAY-(i%600)*60000),inventory:iso(now-(days+i%4)*DAY-(i%600)*60000),
  user,relationUsers:[{account:user,source:'connected',stamp:'',login:'compte'+pad(i%1700,4)}],
  // Un poste sur 97 porte l’adresse d’un autre site, un sur 211 une adresse que Windows s’est donnée.
  ip:i%211===7?'169.254.'+(i%250+1)+'.9':'10.'+(far?(s+7)%40+20:s+20)+'.'+Number(Math.floor(i/40)%8===7)+'.'+(Math.floor(i/40)%250+1),
  os:systems[i%5],model:models[i%5],ou:'OU=Postes,OU='+site+',OU=Sites,DC=exemple,DC=invalid',mac_addresses:''
 };
 // Deux comptes différents : la session vue par WAPT n’est pas celle du dernier utilisateur connu.
 if(i%61===8)h.relationUsers.push({account:'EXEMPLE\\autre'+pad(i%90,3),source:'last',stamp:'',login:'autre'+pad(i%90,3)});
 if(i%71===11){h.siteIssue='Écart nom / OU';h.ouSite=code((s+1)%40)}
 if(i%83===17)h.inventory='';
 if(i%89===21)h.version='';
 if(i%101===30)h.ip='';
 if(i%503===100)h.uuid='';
 if(i%997===200||i%997===201)h.uuid='20000000-0000-4000-8000-'+pad(Math.floor(i/997)+1,12);
 return h
});

// Le relevé étendu que Rust rend pour ce parc. Un poste sur 19 n’est pas dans la réponse, un sur 23 y est
// sans aucune mesure. Une identité absente ou partagée n’est rattachée à personne, comme dans Rust.
const GIB=2**30,releases=[['Windows 11 Entreprise','10.0.26100.7000','24H2'],['Windows 11 Entreprise','10.0.22631.4460','23H2'],['Windows 11 Entreprise','10.0.26200.7000','25H2'],['Windows 10 Entreprise','10.0.19045.5011','22H2'],['Windows Server 2022','10.0.20348.2000','']];
exports.etendu=(hosts,now=Date.now())=>{
 const seen=new Map();for(const h of hosts)seen.set(h.uuid,(seen.get(h.uuid)||0)+1);
 const rows=hosts.flatMap((h,i)=>{
  if(!h.uuid||seen.get(h.uuid)>1||i%19===6)return [];
  const base={uuid:h.uuid,name:h.name,manufacturer:'Exemple',model:h.model,serial:'',kind:'',cpu:'',arch:'',memory:null,drives:[],boot:'',os:h.os,osVersion:'',osRelease:'',osInstalled:'',bios:'',pending:null,measured:iso(now-DAY)};
  if(i%23===8)return [base];
  const [os,osVersion,osRelease]=releases[i%5],size=(i%3?256:512)*GIB;
  return [{...base,os,osVersion:i%41===12?'10.0.99999.1':osVersion,osRelease:i%41===12?'':osRelease,serial:'SN'+pad(i,6),kind:i%5===1||i%5===2?'portable':'fixe',cpu:'Processeur '+(i%4*2+4)+' cœurs',arch:'x64',
   memory:[4,8,16,32][i%4]*GIB*.98,drives:[{name:'C:',size,free:i%29===3?6*GIB:size*(20+i%60)/100},{name:'D:',size:GIB,free:0}],
   boot:i%37===10?'':iso(now-(i%13===4?20+i%70:i%9)*DAY),osInstalled:iso(now-(200+i%900)*DAY),bios:i%31===2?'':iso(now-(100+i*7%2600)*DAY).slice(0,10),
   pending:i%5===4?null:i%17===5?['Windows Update']:i%43===7?['Fichiers à remplacer']:[]}]
 });
 return {rows,matched:rows.length,missing:hosts.length-rows.length,ambiguous:0,truncated:false}
};
