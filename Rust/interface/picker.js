;(()=>{
 'use strict';
 const clean=v=>String(v??'').trim(),norm=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const sort=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}),fmt=v=>v.toLocaleString('fr-FR');
 const box=(css,...children)=>{const n=el('div',css);n.append(...children);return n};
 document.head.append(el('style','',[
 '.pk-board{display:grid;gap:8px;min-width:0;width:100%;flex:1 0 100%;text-align:left;color:var(--ink)}',
 '.pk-bar{display:flex;align-items:center;gap:9px;flex-wrap:wrap}.pk-bar input[type=search]{min-width:min(180px,100%);flex:1;width:auto;height:35px;font-size:13px}.pk-bar>span{font-size:12px;color:var(--secondary)}',
 '.pk-scroll{overflow:auto;max-height:clamp(230px,37vh,440px);overscroll-behavior:contain;border:1px solid var(--line);border-radius:11px;background:var(--surface,#fff);scroll-padding-top:42px}.pk-wide .pk-scroll{max-height:72vh}',
 '.pk-board .pk-table{border-collapse:separate;border-spacing:0;border:none;table-layout:fixed;width:100%;min-width:445px;font-size:12.5px;line-height:1.35}.pk-table thead{position:sticky;top:0;z-index:2;background:var(--wx-soft,#f1f6fc)}',
 '.pk-board .pk-table :is(td,th){border:0;border-bottom:1px solid var(--line);padding:8px 11px;text-align:left;overflow-wrap:anywhere;white-space:normal;vertical-align:middle}.pk-board .pk-table th{padding:3px 11px;background:var(--wx-soft,#f1f6fc);color:var(--secondary)}',
 '.pk-board .pk-table :is(td,th):first-child{width:53%}.pk-board .pk-table :is(td,th):last-child{width:92px;text-align:right}.pk-table .pk-hit{cursor:pointer;outline-offset:-2px}.pk-table .pk-hit:hover td,.pk-table .pk-hit:focus-visible td{background:var(--wx-hover,#eff5ff)}',
 '.pk-table .pk-hit[aria-selected=true] td{background:var(--wx-hover,#ebf3ff);color:var(--wx-accent,var(--blue))}.pk-table .pk-hit[aria-selected=true] td:first-child{box-shadow:inset 3px 0 var(--wx-accent,var(--blue))}',
 'body .pk-board button{padding:5px 8px;min-height:28px;font-size:12px;box-shadow:none}.pk-board .pk-table th button{padding:5px 0;color:var(--secondary)}.pk-board .pk-table b{font-weight:650}.pk-table .pk-meta{display:block;color:var(--secondary);font-size:11.5px;margin-top:3px}.pk-table td:last-child{font-weight:600;color:var(--wx-accent,var(--blue))}',
 '.pk-board .pk-footer{display:flex;gap:7px;align-items:center;justify-content:end;flex-wrap:wrap;font-size:12px}.pk-footer strong{margin-right:auto;overflow-wrap:anywhere;color:var(--wx-accent,var(--blue))}.pk-empty{padding:22px;text-align:center;color:var(--secondary)}'
 ].join('\n')));
 function create({id,versions=false,onPick}){
  let items=[],matches=[],page=0,by='name',order=1,selected='',release='';
  const per=80,root=box('pk-board');root.id=id;root.hidden=true;
  const search=el('input');search.type='search';search.placeholder='Rechercher un paquet, une version, une architecture…';search.setAttribute('aria-label','Rechercher dans les paquets');search.autocomplete='off';
  const count=el('span'),more=button('Agrandir','external','outline',()=>{const wide=root.classList.toggle('pk-wide');more.lastElementChild.textContent=wide?'Réduire':'Agrandir';more.setAttribute('aria-expanded',wide)});
  count.setAttribute('aria-live','polite');const table=el('table','pk-table'),head=el('thead'),h=el('tr'),body=el('tbody'),empty=el('div','pk-empty','Aucun paquet pour cette recherche.');
  table.setAttribute('aria-label','Paquets disponibles');table.append(head,body);head.append(h);
  const scroll=box('pk-scroll',table,empty),chosen=el('strong'),index=el('span');
  const prev=button('Précédent','','outline',()=>{page--;draw()}),next=button('Suivant','','outline',()=>{page++;draw()});
  const headers=[];
  for(const [key,title] of [['name','Paquet'],['version',versions?'Version':'Versions disponibles']]){
   const th=el('th'),b=button(title,'','link',()=>{order=by===key?-order:1;by=key;filter()});
   th.scope='col';th.append(b);h.append(th);headers.push({key,title,th,b})
  }
  h.append(Object.assign(el('th','','Choix'),{scope:'col'}));root.append(box('pk-bar',search,count,more),scroll,box('pk-footer',chosen,prev,index,next));
  function reflect(name='',version=''){
   selected=norm(name);release=norm(version);
   const item=items.find(r=>norm(r.name)===selected&&(!versions||norm(r.version)===release));
   chosen.textContent=item?'Choisi · '+item.name+(versions&&item.version?' · '+item.version:''):selected?'Saisie manuelle':'Sélectionnez une ligne';
   for(const tr of body.rows){const yes=matches[Number(tr.dataset.index)]===item;tr.setAttribute('aria-selected',yes);tr.lastChild.textContent=yes?'✓ Choisi':'Choisir'}
  }
  function draw(){
   const n=Math.max(1,Math.ceil(matches.length/per));page=Math.max(0,Math.min(n-1,page));
   index.textContent=(page+1)+' / '+n;prev.disabled=!page;next.disabled=page+1>=n;
   prev.hidden=index.hidden=next.hidden=n===1;count.textContent=fmt(matches.length)+' / '+fmt(items.length)+(versions?' versions':' paquets');
   const frag=document.createDocumentFragment();empty.hidden=!!matches.length;
   for(const [i,r] of matches.slice(page*per,(page+1)*per).entries()){
    const tr=el('tr','pk-hit'),name=el('td'),v=el('td','mono',r.version||'–');tr.tabIndex=0;
    tr.dataset.index=String(i+page*per);tr.dataset.package=r.name;tr.dataset.version=r.version;
    name.append(el('b','',r.name));if(r.description)name.append(el('span','pk-meta',r.description));
    if(r.meta)v.append(el('span','pk-meta',r.meta));tr.append(name,v,el('td'));
    tr.onclick=()=>{if(locked())return;const version=versions?r.version:'';reflect(r.name,version);onPick(r.name,version)};
    tr.onkeydown=e=>{
     if(e.key==='Enter'||e.key===' '){e.preventDefault();tr.click()}
     if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();(e.key==='ArrowUp'?tr.previousElementSibling:tr.nextElementSibling)?.focus()}
    };
    frag.append(tr)
   }
   for(const {key,title,b,th} of headers){th.setAttribute('aria-sort',by!==key?'none':order>0?'ascending':'descending');b.lastChild.textContent=title+(key===by?order>0?' ↑':' ↓':'')}
   body.replaceChildren(frag);scroll.scrollTop=0;reflect(selected,release)
  }
  function filter(){
   const words=norm(search.value).split(/\s+/).filter(Boolean);
   matches=items.filter(r=>words.every(w=>r.text.includes(w))).sort((a,b)=>order*sort.compare(a[by],b[by])||sort.compare(b.version,a.version));
   page=0;draw()
  }
  function load(rows){
   const map=new Map();
   for(const r of rows||[]){
    const name=clean(r?.name),version=clean(r?.version);if(!name)continue;
    const k=JSON.stringify([norm(name),versions?norm(version):'']);
    if(!map.has(k))map.set(k,{name,versions:new Set(),description:'',meta:new Set()});
    const entry=map.get(k);if(version)entry.versions.add(version);
    if(!entry.description)entry.description=clean(r.description);
    for(const s of [r.architecture,r.maturity])if(clean(s))entry.meta.add(clean(s))
   }
   items=Array.from(map.values(),r=>{
    const version=[...r.versions].sort((a,b)=>sort.compare(b,a)).join(' · '),meta=[...r.meta].join(' · ');
    return {name:r.name,description:r.description,version,meta,text:norm([r.name,r.description,version,meta].join(' '))}
   });
   search.value='';root.hidden=false;filter()
  }
  function clear(){items=[];matches=[];search.value='';root.hidden=true;reflect();page=0;draw()}
  search.oninput=filter;search.onkeydown=e=>{if(e.key==='ArrowDown'){e.preventDefault();body.rows[0]?.focus()}else if(e.key==='Enter'&&matches.length===1){e.preventDefault();body.rows[0]?.click()}};
  window.addEventListener('wxClear',clear);
  return {root,search,load,clear,reflect}
 }
 window.wxPackages={create}
})();
