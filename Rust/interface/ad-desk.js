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
 function procedureEditor(editor){
  if(editor.querySelector('.ad-step-helper'))return;
  const target=editor.querySelector('textarea[name=steps]');
  if(!target)return;
  const helper=make('div','','actions ad-step-helper');
  const phase=select('Phase de l’étape',[['diagnostic','Diagnostic'],['intervention','Intervention'],['controle','Contrôle']]);
  const title=make('input');
  title.type='text';title.maxLength=128;title.placeholder='Libellé d’étape sans point-virgule';
  title.setAttribute('aria-label','Libellé d’étape à insérer');
  const msg=make('small');msg.setAttribute('role','status');
  const insert=()=>{
   const text=title.value.trim();
   if(!text||text.includes(';')){
    msg.textContent='Saisissez un libellé d’étape sans point-virgule.';title.focus();return
   }
   const existing=target.value.split(/\r?\n/).map(s=>s.trim()).filter(Boolean);
   if(existing.length>=12){msg.textContent='Douze étapes au maximum par modèle.';return}
   existing.push(phase.value+';'+text);
   target.value=existing.join('\n');
   title.value='';msg.textContent='Étape ajoutée au brouillon ('+existing.length+' / 12).';
   title.focus()
  };
  title.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();e.stopPropagation();insert()}};
  helper.append(phase,title,button('Insérer l’étape',insert));
  target.closest('label').before(helper,msg)
 }
 function focusCancel(root){
  if(!root.isConnected||page!=='Annuaire'||window.wxBusy()||document.querySelector('dialog[open]'))return;
  const plan=[...root.querySelectorAll('.ad-desk .ws-alert button[data-op=deskCancel]')].find(
   b=>!b.disabled&&!b.closest('[inert],[hidden]')&&b.getClientRects().length>0);
  if(!plan)return;
  plan.focus({preventScroll:true});
  plan.scrollIntoView({block:'nearest'})
 }
 function render(root,previous){
  const ldap=root.querySelector('.ad-ldap');if(ldap)builder(ldap,draft(previous));
  const editor=root.querySelector('.ad-procedure-editor');
  if(editor&&window.wxFeatures?.can('adProcedures')!==false)procedureEditor(editor);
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
  if(root.querySelector('.ad-desk .ws-alert button[data-op=deskCancel]'))queueMicrotask(()=>focusCancel(root))
 }
 document.head.append(make('style',`
 #Annuaire .ad-section-procedures :is(.ad-procedure-run,.ad-step-row,button,code,li){min-width:0;max-width:100%;overflow-wrap:anywhere}
 #Annuaire .ad-section-procedures :is(button,code){white-space:normal}
 #Annuaire .ad-procedure-run progress{width:100%;accent-color:var(--wx-accent)}
 #Annuaire .ad-step-row{padding:6px 0;border-bottom:1px solid var(--line);gap:8px}
 #Annuaire .ad-step-row:last-child{border-bottom:0}
 #Annuaire .ad-step-done>div>span:last-child{color:var(--teal);font-weight:600}
 #Annuaire .ad-diff-grid{align-items:start}
 #Annuaire .ad-diff-added{color:var(--teal);font-weight:600}
 #Annuaire .ad-diff-removed{color:var(--wx-warn);font-weight:600}
 #Annuaire .ad-step-helper{margin-bottom:4px}
 #Annuaire .ad-step-helper select{width:auto;max-width:100%}
 #Annuaire .ad-step-helper input{flex:1 1 180px}
 `));
 window.wxAdDesk={render}
})();
