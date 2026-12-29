;(()=>{
 'use strict';
 const make=(tag,text='',cls='')=>{
  const n=document.createElement(tag);n.textContent=text;if(cls)n.className=cls;return n
 };
 const select=(label,items)=>{
  const n=make('select');n.setAttribute('aria-label',label);
  for(const [id,title] of items)n.add(new Option(title,id));
  return n
 };
 const button=(label,action)=>{
  const n=make('button',label,'outline');n.type='button';n.onclick=action;return n
 };
 const escape=s=>s.replace(/[\\()*\0]/g,c=>'\\'+c.charCodeAt(0).toString(16).padStart(2,'0'));
 // L’assistant est local au formulaire. Une navigation dans l’arbre
 // reconstitue ses lignes sans exécuter de recherche ni modifier le filtre.
 function draft(form){
  if(!form||!window.wxFeatures?.can('adBuilder')||!window.wxFeatures.can('ldapSearch'))return;
  const panel=form.querySelector('.ad-builder');
  if(!panel)return;
  return {open:panel.open,mode:panel.querySelector(':scope > .actions > select').value,
   rules:[...panel.querySelectorAll('.ad-builder-rules > div')].map(row=>
    [...row.querySelectorAll('select,input')].map(control=>control.value))}
 }
 function builder(ldap,saved){
  if(ldap.querySelector('.ad-builder'))return;
  const target=ldap.querySelector('textarea[name=ldap]');
  const fields=ldap.querySelector('p.mono')?.textContent.split(' · ').filter(k=>/^[a-zA-Z]+$/.test(k));
  if(!target||!fields?.length)return;
  const panel=make('details','','ad-builder'),rows=make('div','','ad-builder-rules'),tools=make('div','','actions');
  const mode=select('Combiner les conditions',[['&','Toutes les conditions'],['|','Une condition au moins']]);
  const msg=make('small');msg.setAttribute('role','status');
  const add=rule=>{
   if(rows.children.length===8){msg.textContent='Huit conditions au maximum dans l’assistant.';return}
   const row=make('div','','actions');
   const field=select('Propriété',fields.map(k=>[k,k]));
   const op=select('Opérateur',[['is','est égal à'],['prefix','commence par'],['contains','contient'],['not','est différent de'],['present','est renseigné'],['empty','est absent']]);
   const input=make('input');input.placeholder='Valeur littérale';input.setAttribute('aria-label','Valeur de la condition');input.maxLength=128;
   op.onchange=()=>{input.hidden=input.disabled=['present','empty'].includes(op.value)};
   if(rule){[field.value,op.value,input.value]=rule;op.onchange()}
   input.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();e.stopPropagation();apply()}};
   row.append(field,op,input,button('Retirer',()=>{row.remove();if(!rows.children.length)add()}));rows.append(row)
  };
  const apply=()=>{
   const rules=[];
   for(const row of rows.children){
    const [field,op,input]=row.children,value=input.value.trim(),kind=op.value;
    if(!input.disabled&&(!value||['prefix','contains'].includes(kind)&&Array.from(value).length<2)){
     msg.textContent='Complétez la condition. Un texte partiel doit comporter au moins deux caractères.';input.focus();return
    }
    const literal=escape(value),term=input.disabled?'*':kind==='prefix'?literal+'*':kind==='contains'?'*'+literal+'*':literal;
    let rule='('+field.value+'='+term+')';
    if(kind==='not'||kind==='empty')rule='(!'+rule+')';
    rules.push(rule)
   }
   const expression=rules.length===1?rules[0]:'('+mode.value+rules.join('')+')';
   if(new TextEncoder().encode(expression).length>1024){msg.textContent='Le filtre dépasse 1 024 octets.';return}
   target.value=expression;target.dispatchEvent(new Event('input',{bubbles:true}));target.focus();
   msg.textContent='Expression préparée. Vérifiez le périmètre avant la recherche.'
  };
  tools.append(mode,button('Ajouter une condition',()=>add()),button('Préparer le filtre',apply));
  panel.append(make('summary','Construire un filtre'),rows,tools,msg);
  if(saved?.rules.length){
   panel.open=saved.open;mode.value=saved.mode;saved.rules.forEach(add)
  }else add();
  target.closest('label').before(panel);
  const save=make('button','Comparer et enregistrer','outline');
  save.type='button';save.dataset.op='deskTemplate';target.closest('label').nextElementSibling.append(save)
 }
 function render(root,previous){
  const ldap=root.querySelector('.ad-ldap');if(ldap)builder(ldap,draft(previous));
  for(const panel of root.querySelectorAll('.ad-attributes')){
   const form=panel.closest('form'),fields=form.elements.namedItem('field');
   const value=form.elements.namedItem('value'),clear=form.elements.namedItem('clear');
   function update(){
    for(const entry of panel.querySelectorAll('[data-attr]')){
     const selected=fields.value===entry.dataset.attr;
     entry.hidden=!selected;
     if(selected)value.maxLength=Number(entry.dataset.limit)
    }
   }
   fields.addEventListener('change',()=>{value.value='';clear.checked=false;update()});
   update()
  }
  const plan=root.querySelector('.ad-desk .ws-alert button[data-op=deskCancel]');
  if(plan)plan.focus({preventScroll:true})
 }
 window.wxAdDesk={render}
})();
