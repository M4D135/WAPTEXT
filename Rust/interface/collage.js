;(()=>{
 'use strict';
 // Liste collée de comptes ou de postes : découpage ligne par ligne. Rust cherche ensuite chaque saisie dans
 // l’annuaire et rend le résultat : trouvé, en double, à préciser, absent ou d’un autre type.
 // Marques invisibles des tableurs et des messageries, espaces insécables ramenées à une espace.
 const plain=/^[!-~]+(?: [!-~]+)*$/;
 const tidy=v=>typeof v!=='string'?'':plain.test(v)?v:v.replace(/[\u00ad\u061c\u180e\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g,'').replace(/[^\S\t\n]+/g,' ').trim();
 const fold=v=>{const s=tidy(v);return (plain.test(s)?s:s.normalize('NFD').replace(/\p{M}/gu,'')).toLowerCase()};
 const HEADERS=new Set(['nom','compte','comptes','login','identifiant','utilisateur','poste','postes','ordinateur','machine','nom du poste','nom de la machine','nom complet','computer','computername','computer_name','computer_fqdn','hostname','fqdn','dns','name','user','username','samaccountname','userprincipalname','guid','objectguid','sid','dn','distinguishedname','upn','mail','email','e-mail']);
 const PAIRS={'"':'"','\'':'\'','«':'»','“':'”','‘':'’'};
 function bare(v){
  let s=tidy(v).replace(/^(?:[•●▪·–—*-]|\d{1,4}[.)])\s+/,'');
  while(s.length>1&&PAIRS[s[0]]===s.at(-1))s=tidy(s.slice(1,-1));
  return s
 }
 const isDn=v=>/^(cn|ou|dc|uid)\s*=/i.test(v);
 function kind(v){
  if(/^\{?[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}\}?$/i.test(v))return 'guid';
  if(/^s-1(-\d{1,10}){2,14}$/i.test(v))return 'sid';
  if(isDn(v))return 'dn';
  if(/^[^\s\\@]+\\[^\\@]+$/.test(v))return 'account';
  if(/^[^\s@]+@[^\s@]+$/.test(v))return 'mail';
  return /[\p{L}\p{N}]/u.test(v)&&v.length<=256?'text':''
 }
 // Séparateurs d’une ligne : tabulation d’un tableur, point-virgule, et virgule seulement si tout tient sur
 // une ligne. « Martin, Claire » reste un nom, une virgule dans un DN aussi.
 function cells(line,single){
  if(line.includes('\t'))return line.split('\t');
  return line.split(/(?<!\\);/).flatMap(part=>single&&!isDn(bare(part))?part.split(','):[part])
 }
 function read(text,{max=2000,column=null}={}){
  const items=[],ignored=[],raw=(typeof text==='string'?text:'').split(/\r\n|\r|\n/),filled=raw.filter(l=>tidy(l)),single=filled.length===1,table=filled.some(l=>l.includes('\t'));
  let pick=Number.isInteger(column)?column:null,first=true,over=0;
  const push=(line,value)=>{
   const v=bare(value),type=kind(v);
   if(!v)return;
   if(!type){ignored.push({line,text:v.slice(0,120),why:'Non reconnu'});return}
   const key=type==='guid'?v.replace(/[{}]/g,'').toLowerCase():fold(v);
   if(items.length<max)items.push({line,kind:type,value:v,key});else over++
  };
  raw.forEach((body,i)=>{
   if(!tidy(body))return;
   const part=cells(body,single),names=part.map(c=>fold(bare(c))),start=first;first=false;
   // Ligne d’en-tête : elle désigne la colonne à lire dans un tableau.
   if(start&&!single&&names.some(n=>HEADERS.has(n))&&names.every(n=>!n||HEADERS.has(n)||table)){
    pick??=table?names.findIndex(n=>HEADERS.has(n)):null;ignored.push({line:i+1,text:tidy(body).slice(0,120),why:'En-tête'});return
   }
   if(!body.includes('\t')){part.forEach(c=>push(i+1,c));return}
   const cell=pick===null?part.find(c=>kind(bare(c))):part[pick];
   if(!bare(cell??''))ignored.push({line:i+1,text:tidy(body).slice(0,120),why:'Colonne vide'});else push(i+1,cell)
  });
  return {items,ignored,over}
 }

 // Ce que Rust reçoit. Une saisie non reconnue garde sa ligne, sans type : elle se verra dans le résultat.
 const lines=text=>{
  const {items,ignored}=read(text);
  return [...items.map(i=>[i.line,i.kind,i.value]),...ignored.filter(i=>i.why!=='En-tête').map(i=>[i.line,'',i.text])].sort((a,b)=>a[0]-b[0])
 };
 // Fichier d’une liste : UTF-8, sinon l’encodage habituel de Windows. Il remplit la zone, à relire avant de chercher.
 async function load(file){
  const check=size=>{if(size>60000)throw Error('Fichier trop long pour une liste. Limite de 60 000 octets.')};
  check(file.size);
  const bytes=new Uint8Array(await file.arrayBuffer());
  check(bytes.length);
  let text;try{text=new TextDecoder('utf-8',{fatal:true}).decode(bytes)}catch{text=new TextDecoder('windows-1252').decode(bytes)}
  if(text.includes('\0'))throw Error('Ce fichier n’est pas du texte. Enregistrez la liste en texte ou en CSV.');
  return text
 }
 function render(root){
  const form=root.querySelector('.ad-paste-form');if(!form)return;
  const pick=el('input');pick.type='file';pick.accept='.txt,.csv,.tsv';pick.hidden=true;
  const open=el('button','outline','Charger un fichier');open.type='button';open.onclick=()=>pick.click();
  pick.onchange=async()=>{
   const file=pick.files[0];pick.value='';if(!file)return;
   try{form.elements.namedItem('text').value=await load(file);form.elements.namedItem('text').focus();notice('Liste chargée. Relisez-la, puis lancez la recherche.')}
   catch(e){notice(e.message,'error')}
  };
  form.querySelector('.actions').append(open,pick)
 }
 window.wxCollage=Object.freeze({read,lines,load,render})
})();
