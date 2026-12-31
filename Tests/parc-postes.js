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
