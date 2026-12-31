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
 function probeEditor(editor){
  if(editor.dataset.bound)return;
  const form=editor.querySelector('form');
  if(!form)return;
  editor.dataset.bound='1';
  const metric=form.elements.namedItem('metric');
  const scope=form.elements.namedItem('scope');
  const site=form.elements.namedItem('siteFilter');
  const group=form.elements.namedItem('groupBy');
  const days=form.elements.namedItem('days');
  if(!metric||!scope||!site||!group||!days)return;
  const waptGroups=new Set(['status','reach','os','agent','site']);
  const adGroups=new Set(['kind','state']);
  const sync=()=>{
   const isAd=metric.value.startsWith('ad_copy_');
   const usesDays=metric.value==='wapt_stale_contact'||metric.value==='wapt_stale_inventory';
   for(const opt of scope.options)opt.disabled=isAd&&opt.value!=='all';
   if(isAd&&scope.value!=='all')scope.value='all';
   const needSite=!isAd&&scope.value==='site';
   site.disabled=!needSite;site.required=needSite;
   if(!needSite)site.value='';
   days.disabled=!usesDays;
   for(const opt of group.options){
    opt.disabled=isAd?waptGroups.has(opt.value):adGroups.has(opt.value)
   }
   if(group.selectedOptions[0]?.disabled)group.value='none'
  };
  metric.addEventListener('change',sync);
  scope.addEventListener('change',sync);
  sync()
 }
 function focusCancel(root){
  if(!root.isConnected||page!=='Annuaire'||locked()||document.querySelector('dialog[open]'))return;
  const plan=[...root.querySelectorAll('.ad-desk .ws-alert button[data-op=deskCancel]')].find(
   b=>!b.disabled&&!b.closest('[inert],[hidden]')&&b.getClientRects().length>0);
  if(!plan)return;
  plan.focus({preventScroll:true});
  plan.scrollIntoView({block:'nearest'})
 }
 function cadenceEditor(form){
  if(!form||form.dataset.cadenceBound)return;
  form.dataset.cadenceBound='1';
  const picker=form.querySelector('.ad-presets'),info=form.querySelector('.ad-preset-info');
  if(!picker||!info)return;
  const saved=Object.fromEntries(new FormData(form));
  // Les plages restent celles du technicien, y compris pour un profil proposé.
  const presets={
   saved,
   support:{hours:8,batch:5,widgetBatch:5,probeBatch:10,campaignMinutes:30,userMinutes:10,computerMinutes:15,groupMinutes:60,widgetMinutes:15,probeMinutes:15,slowMs:1500},
   inventory:{hours:24,batch:15,widgetBatch:10,probeBatch:20,campaignMinutes:120,userMinutes:60,computerMinutes:90,groupMinutes:240,widgetMinutes:60,probeMinutes:90,slowMs:3000},
   light:{hours:48,batch:2,widgetBatch:1,probeBatch:5,campaignMinutes:240,userMinutes:120,computerMinutes:240,groupMinutes:480,widgetMinutes:180,probeMinutes:180,slowMs:5000}
  };
  picker.onchange=()=>{
   for(const [k,v] of Object.entries(presets[picker.value]))form.elements.namedItem(k).value=v;
   info.textContent=picker.value==='saved'?'Réglages enregistrés rétablis dans le formulaire.':'Proposition chargée. Les plages UTC sont conservées. Enregistrez pour appliquer.'
  };
  form.addEventListener('input',e=>{if(e.target!==picker)info.textContent='Réglages modifiés, à enregistrer.'})
 }
 // Cette table est déjà projetée et filtrée par le moteur natif. Aucun
 // attribut supplémentaire n’est demandé au contrôleur depuis la page.
 const rightsRefresh=new WeakMap();
 window.addEventListener('wxPrefs',()=>queueMicrotask(()=>{
  for(const panel of document.querySelectorAll('#Annuaire .ad-rights'))rightsRefresh.get(panel)?.()
 }));
 function technicalGrid(root,panel,copy){
  const table=panel.querySelector('table'),body=table?.tBodies[0];
  if(!body||panel.dataset.gridBound)return;
  panel.dataset.gridBound='1';
  const rights=panel.classList.contains('ad-rights'),gate=rights?'adRights':'adAttributes';
  const rows=Array.from(body.rows),heads=Array.from(table.tHead.rows[0].cells);
  const collator=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
  const plain=s=>s.toLocaleLowerCase('fr').normalize('NFD').replace(/\p{M}/gu,'');
  const search=make('input'),controls=make('div','','actions'),count=make('small');
  search.type='search';search.placeholder=rights?'Opération, droit ou port…':'Attribut ou valeur…';
  search.setAttribute('aria-label',rights?'Filtrer les prérequis':'Filtrer les attributs techniques');count.setAttribute('aria-live','polite');
  const clipboard=button(rights?'Copier le CSV visible':'Copier les lignes visibles',()=>{
   if(!window.wxFeatures.can(gate)||!panel.isConnected)return;
   const visible=Array.from(body.rows).filter(row=>!row.hidden);
   if(!visible.length)return;
   if(rights){
    const csv=cells=>Array.from(cells,c=>'"'+c.textContent.replaceAll('"','""')+'"').join(';');
    copy([csv(heads),...visible.map(row=>csv(row.cells))].join('\r\n'));
    return
   }
   copy(visible.map(row=>Array.from(row.cells).slice(0,3).map(cell=>cell.textContent).join(' · ')).join('\r\n'))
  });
  const facets=[];
  if(rights){
   for(const [i,title] of [[1,'Toutes les familles'],[2,'Tous les effets']]){
    const values=[...new Set(rows.map(r=>r.cells[i].textContent))].sort(collator.compare);
    const menu=select(title,[['',title],...values.map(v=>[v,v])]);
    facets.push([i,menu]);controls.append(menu)
   }
  }
  const ordered=rows.map(row=>[row,plain(Array.from(row.cells).slice(0,rights?-1:3).map(c=>c.textContent).join(' '))]);
  const filter=()=>{
   let visible=0;const needle=plain(search.value.trim());
   for(const [row,text] of ordered){
    let label='';
    if(rights){
     const active=row.dataset.key?.split(' ').every(k=>window.wxFeatures.can(k));
     label=active==null?'À vérifier':active?'Activée':'Masquée';
     row.cells[6].textContent=label
    }
    row.hidden=!(text+' '+plain(label)).includes(needle)||facets.some(([i,menu])=>menu.value&&menu.value!==row.cells[i].textContent);
    if(!row.hidden)visible++
   }
   count.textContent=visible+' sur '+rows.length;clipboard.disabled=!visible
  };
  if(rights){
   rightsRefresh.set(panel,filter);
   for(const [,menu] of facets)menu.onchange=filter;
   controls.append(button('Réinitialiser les filtres',()=>{
    for(const [,menu] of facets)menu.value='';
    search.value='';filter();search.focus()
   }))
  }
  search.addEventListener('input',filter);filter();
  controls.prepend(search);controls.append(count,clipboard);table.parentElement.before(controls);
  heads.forEach((head,i)=>{
   const label=head.textContent;
   const sort=button(label,()=>{
    const desc=head.getAttribute('aria-sort')==='ascending';
    for(const th of heads)th.removeAttribute('aria-sort');
    head.setAttribute('aria-sort',desc?'descending':'ascending');
    rows.sort((a,b)=>(desc?-1:1)*collator.compare(a.cells[i].textContent,b.cells[i].textContent));
    body.append(...rows)
   });
   sort.className='link';head.replaceChildren(sort)
  });
  if(rights)return;
  const editor=root.querySelector('.ad-directoryEdit .ad-attributes')?.closest('form');
  if(!editor||!window.wxFeatures.can('directoryEdit'))return;
  const choices=new Map(Array.from(editor.querySelectorAll('[data-attr]'),item=>[item.querySelector('code').textContent,item]));
  for(const row of rows){
   const item=choices.get(row.cells[0].textContent);
   if(!item)continue;
   const use=button('Corriger',()=>{
    if(!window.wxFeatures.can('directoryEdit')||!editor.isConnected)return;
    const select=editor.elements.namedItem('field');
    select.value=item.dataset.attr;select.dispatchEvent(new Event('change'));
    editor.closest('details').open=true;item.parentElement.open=true;
    const value=editor.elements.namedItem('value');
    value.focus()
   });
   use.className='link';use.setAttribute('aria-label','Corriger '+row.cells[0].textContent);
   row.cells[3].append(' ',use)
  }
 }
 // Un champ masqué ne reste ni choisi, ni accessible au clavier.
 function technicalChoices(root){
  const off=window.wxFeatures?.can('technicalEdit')===false;
  for(const option of root.querySelectorAll('option.ad-technical-edit')){
   option.disabled=off;
   const list=option.closest('select');
   if(off&&option.selected){list.selectedIndex=0;list.dispatchEvent(new Event('change'))}
  }
 }
 window.addEventListener('wxFeaturesChanged',()=>technicalChoices($('Annuaire')));
 // La valeur relue quitte l’écran avec la page, sans attendre une réponse. Arrivée
 // après le départ, elle attend d’avoir été vue une fois.
 window.addEventListener('wxPage',e=>{
  if(e.detail!=='Annuaire')for(const n of document.querySelectorAll('#Annuaire [data-studio]:not([data-unseen]) .ad-read-result'))n.remove()
 });
 function fieldReading(root){
  const panel=root.querySelector('.ad-field-read'),result=panel?.querySelector('.ad-read-result');
  if(!result)return;
  const choice=panel.querySelector('select[name=field]');
  queueMicrotask(()=>{
   if(!result.isConnected||page!=='Annuaire'||locked()||!focusFree(root)||!window.wxFeatures.can('adFieldRead'))return;
   choice.focus({preventScroll:true});panel.scrollIntoView({block:'nearest'})
  });
  const editor=root.querySelector('.ad-directoryEdit .ad-attributes')?.closest('form');
  if(!editor||!result.matches('.ad-read-ready'))return;
  const use=button('Corriger ce champ',()=>{
   if(!window.wxFeatures.can('directoryEdit')||!window.wxFeatures.can('technicalEdit')||!editor.isConnected)return;
   const field=editor.elements.namedItem('field');
   field.value=result.querySelector('code').textContent;field.dispatchEvent(new Event('change'));
   editor.closest('details').open=true;
   editor.elements.namedItem('value').focus()
  });
  use.classList.add('ad-technical-edit','ad-directoryEdit');result.append(use)
 }
 function render(root,previous,copy){
  technicalChoices(root);fieldReading(root);
  const rights=root.querySelector('.ad-rights');
  if(rights&&copy&&window.wxFeatures)technicalGrid(root,rights,copy);
  const grid=root.querySelector('.ad-technical');
  if(grid&&copy&&window.wxFeatures?.can('adAttributes'))technicalGrid(root,grid,copy);
  cadenceEditor(root.querySelector('.ad-cadence-form'));
  const ldap=root.querySelector('.ad-ldap');if(ldap)builder(ldap,draft(previous));
  const editor=root.querySelector('.ad-procedure-editor');
  if(editor&&window.wxFeatures?.can('adProcedures')!==false)procedureEditor(editor);
  const probes=root.querySelector('.ad-probe-editor');
  if(probes&&window.wxFeatures?.can('adProbes')!==false)probeEditor(probes);
  for(const panel of root.querySelectorAll('.ad-attributes')){
   const form=panel.closest('form'),fields=form.elements.namedItem('field');
   const value=form.elements.namedItem('value'),clear=form.elements.namedItem('clear');
   function update(){
    for(const entry of panel.querySelectorAll('[data-attr]')){
     const selected=fields.value===entry.dataset.attr;
     entry.hidden=!selected;
     if(selected){
      value.maxLength=Number(entry.dataset.limit);
      value.placeholder=value.maxLength>256?'Numéros séparés par ; · une modification à la fois':'';
      const previous=entry.querySelector('.mono')?.textContent;
      if(value.maxLength>256&&previous&&previous!=='Valeur absente ou non lisible')value.value=previous
     }
    }
   }
   fields.addEventListener('change',()=>{value.value='';clear.checked=false;update()});
   update()
  }
  if(root.querySelector('.ad-desk .ws-alert button[data-op=deskCancel]'))queueMicrotask(()=>{if(focusFree(root))focusCancel(root)})
 }
 document.head.append(make('style',`
 #Annuaire .ad-rights .actions{margin:8px 0;gap:8px;display:flex;flex-wrap:wrap}
 #Annuaire .ad-rights .actions input{flex:1 1 190px}
 #Annuaire .ad-rights .actions select{width:auto;max-width:100%}
 #Annuaire .ad-rights .ws-scroll{max-height:24rem;overflow:auto}
 #Annuaire .ad-rights .ws-scroll table{min-width:880px}
 #Annuaire .ad-rights :is(td,th){white-space:normal;overflow-wrap:anywhere;vertical-align:top}
 #Annuaire .ad-rights td:nth-child(5){width:29%}
 #Annuaire .ad-rights [aria-sort=ascending] button::after{content:' ↑'}
 #Annuaire .ad-rights [aria-sort=descending] button::after{content:' ↓'}
 #Annuaire .ad-read-result{margin-top:12px}
 #Annuaire .ad-read-result>.outline{margin-top:10px}
 #Annuaire .ad-read-value{max-height:12rem;margin:8px 0 4px;padding:10px;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;background:var(--wx-soft);border-radius:8px;user-select:text}
 #Annuaire .ad-edit.ad-accountHarden form{flex-direction:column;align-items:flex-start;gap:12px}
 #Annuaire .ad-choice{display:grid;gap:2px;max-width:100%}
 #Annuaire .ad-choice label{display:flex;align-items:center;gap:8px}
 #Annuaire .ad-choice small{padding-inline-start:24px}
 #Annuaire :is(.ad-gestures,.ad-accountHarden) dd small{font-weight:450}
 #Annuaire .ad-technical .actions{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-block:8px}
 #Annuaire .ad-technical .ws-scroll{max-height:22rem;overflow:auto}
 #Annuaire .ad-technical :is(td,code){overflow-wrap:anywhere;white-space:normal}
 #Annuaire .ad-technical [aria-sort=ascending] button::after{content:' ↑'}
 #Annuaire .ad-technical [aria-sort=descending] button::after{content:' ↓'}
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
 #Annuaire :is(.ad-section-supervision,.ad-section-probes) :is(.ad-widget-card,button,code,small,p,li,td,th,summary){min-width:0;max-width:100%;overflow-wrap:anywhere}
 #Annuaire :is(.ad-section-supervision,.ad-section-probes) :is(button,code){white-space:normal}
 #Annuaire .ad-widget-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,300px),1fr));gap:12px;align-items:start}
 #Annuaire .ad-widget-card{min-width:0;border:1px solid var(--line)}
 #Annuaire .ad-widget-card.ad-alert-hit{border-color:var(--wx-warn,#cb3b59);box-shadow:inset 3px 0 var(--wx-warn,#cb3b59)}
 #Annuaire .ad-big-num{font-size:clamp(22px,4vw,32px);font-weight:720;line-height:1.1;color:var(--wx-accent);font-variant-numeric:tabular-nums}
 #Annuaire .ad-alert-hit .ad-big-num{color:var(--wx-warn,#cb3b59)}
 #Annuaire .tag.ad-fresh{color:var(--teal);border-color:var(--teal)}
 #Annuaire .tag.ad-expired{color:var(--wx-warn,#cb3b59);border-color:var(--wx-warn,#cb3b59)}
 #Annuaire .ad-warn-text{color:var(--wx-warn,#cb3b59);font-weight:600}
 #Annuaire .ad-spark{width:100%;height:68px;display:block;border-radius:8px;background:var(--wx-soft,rgba(128,144,170,.08))}
 #Annuaire .ad-agg-table meter{width:min(100%,110px)}
 #Annuaire .ad-probe-stats{margin:0}
 #Annuaire .ad-cadences{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,210px),1fr));gap:12px}
 #Annuaire .ad-cadences .ad-family{display:grid;gap:8px;min-width:0;border:1px solid var(--line);border-radius:10px;padding:12px}
 #Annuaire .ad-cadences .ad-family>strong{padding:0 6px;font-weight:650}
 #Annuaire .ad-cadences :is(input,label){min-width:0;width:100%}
 #Annuaire .ad-section-campaign :is(td,small,p){overflow-wrap:anywhere;white-space:normal}
 #Annuaire .ad-section-campaign progress{width:100%;accent-color:var(--wx-accent)}
 `));
 window.wxAdDesk={render}
})();
