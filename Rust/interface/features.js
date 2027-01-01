;(()=>{
 'use strict';
 // Préférences d'interface de la console. Les autorisations sont toujours
 // contrôlées séparément par Windows, l’annuaire et le serveur WAPT.
 const features=new Map(),commands=new Map(),groups=new Map();
 // Ce qu’une fonction coupée emporte avec elle, dans la page comme dans Rust (prefs::PARENTS, même table).
 // Un geste absent de tout écran n’a pas de parent : il se coupe par sa seule case.
 const children=/*parents*/{
  "workspace":["tiling"],
  "quick":["quickAccounts","quickVerbs","quickRecent"],
  "Parc":["steps","moves","chartCheck","chartPicks","chartCopy"],
  "Supervision":["editBoard","inspect","slides","taskThresholds","summaries","boardFiles","boardVersions","slideAnon","sinceYesterday"],
  "Postes":["tableLayout","tableCopy","hostViews","hostFollow","hostFavorites","hostTree","hostPreview","hostPrivacy","recheck"],
  "Terrain":["map","siteCauses","siteTouches"],
  "map":["mapOnline"],
  "Ping":["pingBatch"],
  "Lots":["waves","signalLot"],
  "deploiement":["send","campaign"],
  "send":["deploy.install","deploy.remove","deploy.auditPackage","deploy.audit","deploy.update","deploy.upgrade"],
  "Operations":["operationJournal"],
  "wads":["imageWrite"],
  "Analyse":["analyses"],
  "Applications":["fleetSoftware","softwareRules","fleetUpdate","fleetAudit"],
  "Requetes":["charts"],
  "Console":["consoleHistory"],
  "Accueil":["relations","agentUsers"],
  "updates":["wuaScan"],
  "wakeInfo":["wake"],
  "Reboot":["restart","planRestart"],
  "Service":["startService","restartService","queueCheck","schedule"],
  "Cache":["openCache","cachePurge"],
  "Journaux":["openLogs"],
  "Laps":["copyLaps"],
  "Ou":["move"],
  "Renommer":["rename"],
  "Toolbox":["services","sessionActions","series","trust","localAdmins","appliedPolicies","quickCheck","protection","oldProfiles","bitlocker","crashes","remoteDesktop","wake","wuaScan","removeHost"],
  "services":["serviceChange"],
  "sessions":["sessionActions"],
  "appliedPolicies":["policyRefresh"],
  "Annuaire":["quickAccounts","ldapSearch","adSelection","adRetire","adMembershipBatch","adSelectionSummary","adSeries","adColumns","adSummary","lastLogons","adDesk","adBuilder","adRights","directoryEdit","adFieldRead","adGestures","accountDisable","accountExpiry","accountForceChange","ouCreate","ouDelete","adDelegation","adHealth","adAttributes","adGaps","adReport","groupMove","accountHarden","accountEnforceExpiry","userMove","adPolicy","groupCreate","groupDelete","groupAdd","groupRemove","passwordChange","passwordReset","nestedGroups","lockouts","objectHistory","adPerformance","records","enableAccount","unlockAccount","adRecycle","adUnitPolicy","adTeam","adChanges","adHygiene","accountCreate"],
  "adRecycle":["recycleRestore"],
  "adDelegation":["adGroupUse"],
  "adHygiene":["adAccountReview"],
  "slides":["slidePages"],
  "adSelection":["adSeries","adPaste"],
  "nestedGroups":["groupAlign","accountDeparture"],
  "adTeam":["accountDeparture","adCopyManagers"],
  "adRetire":["leafDelete"],
  "adHealth":["adHealthLive"],
  "records":["adReview","adUndo"],
  "directoryEdit":["technicalEdit"],
  "adReport":["adSelectionSummary"],
  "privileges":["adDelegation"],
  "adDesk":["adIndex","adCensus","adMigration","adShare","adCollect","adAssignments","adTicket","adProcedures","adLibrary","adSupervision","adProbes","adMaintenance","adDefault"],
  "adTicket":["adSelectionSummary"],
  "adProbes":["adSelectionSummary"],
  "adIndex":["adCensus","adMigration","adCopyManagers"],
  "adLibrary":["adShare"],
  "ldapSearch":["adLibrary","adSupervision"],
  "Serveur":["serverCards"],
  "acl":["aclWrite","waptRoles"],
  "Depot":["build","upload"],
  "Compte":["profiles"],
  "Pack":["masterCompare","masterCopies"],
  "Lieux":["siteImport","placeFilters","placeChecks","siteExport","removeSite","geo"],
  "Menu":["menuWrite","menuRestore"]
 }/*parents*/,parents=new Map();
 for(const [key,list] of Object.entries(children))for(const child of list)parents.set(child,[...parents.get(child)||[],key]);
 function add(section,key,label,selectors='',operations=''){
  features.set(key,{section,label,selectors});
  for(const name of operations.split(' ').filter(Boolean))commands.set(name,key)
 }
 const extra={
  Ou:'#peFollow,#peStep2,#peVerifyOu',acl:'#accessWaptAudit',
  Parc:'#viewServer',Postes:'#dash-postes',Traiter:'#fcNote,#ntDue,[data-command=note]',Garanties:'#fcWarranty,#ivWarranty,[data-command=warranty]',Supervision:'#sv-board',
  Remplacement:'#rpBar,[data-command=replace]',Accueil:'#dash-open-one,[data-command=host],#hostCard [role=tab]:not(#hostInventory)',Inventaire:'#hostInventory,[data-command=inventory]',
  Lots:'#machineBatches,#openLots,#cart-return,#cart-settings',deploiement:'#machineDeploy,#cart-check,#cart-prepare,#cart-more,#hrsDeploy,#sends-see',
  Annuaire:'#fcRead,#fcComputer,#fcCompare,#fcTabAnnuaire,#fcAnnuaire,[data-command=directory]',
  Applications:'#machineFleetAudit,[data-lg=software]',Interventions:'#machinePesto,[data-view=prepareOne],[data-command=prepare]',Ping:'#machinePing'
 };
 const nativePages={
  Interventions:'Studio.prepareHost',Console:'Console',Ping:'Ping',Partage:'Share',Reboot:'Restart',
  Cache:'Cache OpenCache',Journaux:'Journaux OpenLogs',Laps:'Laps CopyLaps',
  Service:'Service StartService RestartService',Ou:'FindOU Move',Renommer:'Names FindName Rename',
  Annuaire:'DirectoryCard',Traiter:'Notes Api.notes Studio.noteOpen',Garanties:'Warranties Api.warranties',Menu:'PreviewMenu ApplyMenu RestoreMenu',Lots:'Waves',Inventaire:'Api.inventory',Applications:'Api.fleetRead'
 };
 for(const [key,[section,title]] of Object.entries(pages)){
  if(key==='Reglages')continue;
  const g=modeSet(key);
  const links='[data-go="'+key+'"]:not(nav button),[data-view="'+key+'"],[data-command="'+key+'"]';
  add(section,key,g?g.title+' · '+g.modes[key]:title,links+(extra[key]?','+extra[key]:''),nativePages[key])
 }
 const controls=[
  ['Interface','motion','Animations'],
  ['Interface','workspace','Menus et onglets de travail','#wxDesk'],
  ['Interface','tiling','Répartir les sections ouvertes','#deskArrange,#deskStage'],
  ['Interface','secondWindow','Deuxième fenêtre','#wxDetach','Detacher'],
  ['Interface','demonstration','Démonstration sans serveur','#wxDemoStart','Demonstration'],
  ['Interface','quick','Recherche rapide et Ctrl + K','#finder'],
  // Rust suit la même règle pour la recherche de Ctrl + K dans l’annuaire.
  ['Interface','quickAccounts','Comptes et groupes de l’annuaire dans Ctrl + K'],
  ['Interface','quickVerbs','Verbes et gestes dans Ctrl + K'],
  ['Interface','quickRecent','Postes ouverts et recherches récentes dans Ctrl + K'],
  ['Interface','links','Liens vers un poste, une recherche ou une fiche','[data-command=link],#Annuaire .ad-link','Link'],
  ['Interface','recent','Vues récentes et retour','#navBack'],
  ['Interface','targetHints','Noms proposés pour le poste cible','#tgList'],
  ['Interface','theme','Choix du thème','#wxTheme'],
  ['Interface','comfort','Confort de lecture, densité, taille et contraste','#wxComfort'],
  ['Interface','hints','Aide des écrans','#toggleHint,#subtitle,#wxKeysOpen'],
  ['Interface','keys','Feuille des raccourcis (touche ?)','#wxKeysOpen'],
  ['Interface','speak','Annonces pour lecteur d’écran'],
  ['Interface','statusBar','Barre d’état','#wxBar'],
  ['Interface','messageLog','Cloche et historique des messages','#barBell,#barPanel,#footerLog'],
  ['Interface','auto','Actualisation automatique','#autoLabel'],
  ['Interface','context','Menu contextuel (clic droit)','#wxMenu:not(.cx-wide)'],
  ['Interface','menuRecent','Actions récentes en tête du clic droit'],
  ['Interface','wideView','Bouton Pleine largeur','#wideView'],
  ['Interface','print','Aperçu et impression','.wx-print,[data-op=sheet]','Studio.sheet'],
  ['Interface','backgroundReads','Travailler pendant une lecture'],
  ['Interface','parallelReads','Plusieurs lectures en même temps'],
  ['Interface','keepScreen','Garder l’écran après une coupure'],
  ['Interface','resume','Reprendre la dernière vue au lancement','#wxReprise','LastView'],
  // Couper la case retire l’interrupteur, jamais une lecture seule déjà active.
  ['Interface','readOnly','Lecture seule','#wxReadOnly[aria-pressed=false]'],
  ['Interface','mask','Masquage de l’écran','#wxMaskButton,#wxMaskCard'],
  ['Interface','taskProgress','Avancement sur l’icône Windows'],
  ['Interface','taskReads','Icône qui clignote après une lecture longue'],
  ['Interface','taskSends','Icône qui clignote après un envoi'],
  ['Interface','taskThresholds','Icône qui clignote quand un seuil est atteint'],
  ['Interface','chartPalette','Palette accessible des graphiques','#wxPalette'],
  ['Interface','showWork','Voir le travail qui retient un relevé','#barWork'],
  ['Interface','unsaved','Rappel des modifications non enregistrées','#wxUnsaved'],
  ['Parc','freshness','Âge et provenance des chiffres','.wx-fresh,.wx-age,.bar-old,#dashDeclared'],
  ['Parc','steps','Étapes avant la connexion','#dashSteps'],
  ['Parc','moves','Changements depuis la dernière lecture','#delta'],
  ['Parc','chartCheck','Tout cocher dans un graphique','.pa-key [data-every]'],
  ['Parc','chartPicks','Tri des sites et agents par site','.pa-picks [data-pick]'],
  ['Parc','chartCopy','Copie des relevés de la courbe','#pa-copy'],
  ['Parc','definitions','Définition de chaque chiffre','.df-ask'],
  ['Parc','widgets','Widgets de requêtes','#pinAdd,#q-pin,#pins,#widgetReportsLoad','SavePins'],
  ['Parc','editBoard','Personnalisation des tableaux','#sv-edit,#sv-board + button'],
  ['Parc','inspect','Détail des indicateurs','.sv-expand'],
  ['Parc','slides','Présentations et projection','#sv-present','ExportPresentation'],
  ['Parc','slideCheck','Contrôle avant de présenter ou d’exporter',''],
  ['Parc','slidePages','Couverture, textes, notes et carte dans les diapos','','Studio.figure'],
  ['Parc','slideFiles','Diapo seule, feuilles par section et graphiques PowerPoint','#wxPresentation .pr-options .pr-single'],
  ['Parc','slideAnon','Version anonyme d’un export','#sv-letters','BoardMemory.letters'],
  ['Parc','boardWall','Écran mural','#sv-wall'],
  ['Parc','boardVersions','Brouillon et versions des tableaux','#sv-versions','BoardMemory.versions'],
  ['Parc','boardFiles','Export CSV et HTML d’un tableau','#sv-files'],
  ['Parc','boardCapture','Chiffres capturés pendant la séance','#sv-capture'],
  ['Parc','windows','Bilan Windows','#viewWindows,#desktopChecks,[data-command=fleet],#toFleet,#fleetStart','Fleet ExportFleet'],
  ['Parc','exitFolder','Dossier de sortie d’un poste','[data-command=exitFolder]'],
  ['Parc','compare','Comparaison des postes','#machineCompare,[data-command=compareSite],[data-command=compareTwins]'],
  ['Parc','fleetTwins','Repérer une machine sous deux noms','#qualityGrid .ql-twin,#qualityPairs'],
  ['Parc','tableLayout','Choix des colonnes et groupement des postes','#machineLayout,#machineLayoutPanel,#machineColumnSetup,#machineColumnHide'],
  ['Parc','tableCopy','Copie de la liste des postes','#machineCopy'],
  ['Parc','tableExport','Export CSV des tableaux','#machineExport,#ntExportSave,#egExport,.tw-export','ExportTable'],
  ['Parc','hostViews','Vues enregistrées de Postes','#machineViewSave,#machineViewForm,#machineLastView'],
  ['Parc','hostFollow','Postes à recontacter','#machineChips [data-view=recontacter]'],
  ['Parc','hostFavorites','Favoris de la session','#machineChips [data-view=favoris],#wxMenu :is([data-command=star],[data-command=unstar])'],
  ['Parc','hostTree','Arbre des unités, groupes et sites du relevé','#deskTree,#deskTreeToggle'],
  ['Parc','hostPreview','Aperçu d’un poste à droite du tableau','#machinePeek,#machineAside'],
  ['Parc','hostPrivacy','Masquer les adresses et les utilisateurs','#machineMask,#machineHushed'],
  ['Parc','hostReference','Copier la référence d’un poste','#hostReference,#machineAsideReference,#wxMenu [data-command=reference]'],
  ['Parc','names','Import de noms et listes','#machineImport,#machineList','Convert ImportList'],
  // L’effacement de ce qui est gardé reste possible une fois la fonction coupée.
  ['Parc','keepFleet','Relevé du parc gardé sur ce PC','#wxGarder,.kp-offer','KeptFleet Api.kept'],
  ['Configuration','localData','Données locales : compter et effacer par catégorie','','Admin.LocalPreview Admin.LocalClear'],
  ['Configuration','accountUses','Tableau « Qui fait quoi » des comptes','#accessWho',''],
  ['Parc','recheck','Retrouver les postes cochés après une actualisation','#wxRetour'],
  ['Parc','pingBatch','Test de connexion d’une sélection','#pgBatch,#machinePing','PingBatch'],
  ['Parc','map','Carte des sites','[data-map-tool=map]'],
  ['Parc','siteCauses','Cause dominante, tendance et site suivant dans Sites et carte','#Terrain :is(.geo-cause,.geo-trend,.geo-step)','Studio.focusCause Studio.step'],
  ['Parc','siteTouches','Services cliquables, postes cochés, vue précédente et flèches sur la carte','#Terrain :is([data-op=back],.geo-picked,.geo-badge,.geo-service)','Studio.focusService Studio.back'],
  ['Parc','nearPlaces','Lieux à moins de 200 mètres dans Sites et lieux','#Lieux .near-places'],
  ['Parc','signalLot','Lots des seuls postes en signal et des sites filtrés','#Terrain :is([data-op=lotsFlags],[data-op=batch],.geo-batch)','Studio.lotsFlags Studio.batch Studio.batchGo'],
  ['Parc','mapOnline','Plan IGN et photos aériennes en ligne','.geo-background','Studio.background'],
  ['Interface','navCounts','Compteurs dans le menu'],
  ['Déploiement','lotPrepare','Préparer un lot depuis une ligne de poste'],
  ['Déploiement','followSent','Passer au Suivi après un envoi'],
  ['Déploiement','waves','Planification des vagues','#machineWaves,#waveBuild','Waves'],
  ['Déploiement','wavePreview','Vagues en direct, correctif urgent et un poste par site','#wavePreview,#waveUrgent,#waveMode option[value=one]'],
  ['Déploiement','selectionCheck','Motifs, nettoyage et pilote de la sélection','#avPropose,#avErrors,#avIdentity,#avInventory,#avWhy,#avPlaces'],
  ['Déploiement','setAside','Mise de côté d’un poste pour la session','#wxMenu :is([data-command=setAside],[data-command=giveBack])','Admin.SetAside'],
  ['Déploiement','preflight','Contrôle avant l’envoi','#avant dl,#avVerdict,#avRepo'],
  ['Déploiement','wadsCheck','Contrôle de l’image avant une réinstallation','#imaging-checks,#imaging-image'],
  ['Déploiement','wadsCompare','Comparaison après une annulation WADS','#imaging-compare,#imaging-diff'],
  ['Déploiement','campaign','Panier et campagnes','#lotsCart,#cart,#cart-return,#cart-add,#lotsBasket','Admin.CampaignPrepare Admin.CampaignPreview Admin.CampaignRead'],
  ['Déploiement','campaignKeep','Campagne gardée sur ce PC','#cart-keep,#cart-kept','Admin.CampaignKeep Admin.CampaignRestore'],
  ['Déploiement','campaignRule','Règle de passage entre les vagues','#cgRule,#cart-decision','Admin.CampaignDecide Admin.CampaignRetry'],
  ['Déploiement','campaignModels','Modèles de campagne','#cgModels'],
  ['Déploiement','packageProfiles','Profils de paquets attendus','#pfCard'],
  ['Déploiement','campaignReport','Compte rendu de campagne','#cart-report,#cgSummary,#cart-step-csv'],
  ['Déploiement','send','Envoi des actions WAPT','#deploy-prepare,#cart-prepare,#deploy-send,#hrsDeploy','Admin.Deploy Admin.DeployConfirm Admin.CampaignPrepare'],
  ['Déploiement','sendReceipts','Reçus des envois directs','#sends-card,#sends-banner,#deploy-read','Admin.SendsRead Admin.SendsPurge Admin.SendsPurgeConfirm'],
  ['Déploiement','operationJournal','Journal des interventions','#Operations .op-journal','Studio.journalFamily Studio.journalKeep Studio.journalErase Studio.journalApply Studio.journalExport'],
  ['Déploiement','packageErrors','Erreurs de paquets du parc par cause','#ecTabs,#ecPane','Api.fleetErrors Api.fleetCauses Solutions'],
  ['Déploiement','queueStall','Alerte de file gelée et points à vérifier','#trackStall,#trackCheck'],
  ['Déploiement','failureHelp','Que vérifier après un échec et diagnostic à copier','.ec-verify,.ec-digest'],
  ['Déploiement','cancelTask','Annuler une tâche de l’agent','.tr-cancel','Admin.cancelTask'],
  ['Déploiement','tracking','File et journal des paquets','#trackFromHost,#fcFile,[data-command=tracking],.wx-track-link','Api.tracking Api.tasks'],
  ['Déploiement','repair','Dépannage de la file','[data-command=repair],.wx-repair-link','RepairHost'],
  ['Déploiement','imageWrite','Planifier ou annuler une réinstallation','#imaging-schedule,#imaging-cancel','Admin.ImagingPrepare Admin.ImagingConfirm'],
  ['Analyse','fleetSoftware','Un logiciel dans tout le parc','[data-tab=software],[data-lg=software]','Api.fleetSoftware'],
  ['Analyse','softwareRules','Logiciels attendus et interdits','[data-tab=rules],#lgToRule'],
  ['Analyse','fleetUpdate','Un correctif Windows dans tout le parc','[data-tab=updates]','Api.fleetUpdates Api.fleetUpdate'],
  ['Analyse','updateBatch','Liste d’identifiants de correctifs à copier','#lgUpdatePick','Copy.updateBatch'],
  ['Analyse','packageTrend','Paquets en erreur et régressions entre deux relevés étendus','#bilans [data-bilan=paquets]'],
  ['Analyse','widgetNotes','Note courte sous le titre d’un widget','#Supervision :is(.sv-note,.sv-noted)'],
  ['Analyse','boardKeys','Pastilles des tableaux, Ctrl + 1 à 8 et Alt + A','#Supervision .sv-pills'],
  ['Analyse','widgetFind','Recherche et tri des widgets pendant la modification','#Supervision .sv-sift'],
  ['Analyse','slideTouches','Aperçu agrandi des miniatures et minuteur de projection','#wxPresentation :is(.pr-peek,.pr-clock)'],
  ['Analyse','boardModels','Modèles Sécurité, Unités et Direction, copie d’un widget avec variante','.sv-models,#Supervision .sv-variant'],
  ['Analyse','fleetAudit','Valeurs d’audit d’une sélection','[data-tab=audit],#machineFleetAudit','Api.fleetAudit'],
  ['Analyse','reports','Rapports WAPT et titres du serveur','[data-query-op=report],#widgetReportsLoad,#repSelect','Api.report Api.reports'],
  ['Analyse','consoleHistory','Historique de la console gardé sur ce PC','#consoleKeepBox','ConsoleHistory'],
  ['Analyse','summaries','Résumé du parc gardé chaque jour, tendances et variations','#Supervision [data-vue=jours],#Supervision .sv-moved','Summaries'],
  ['Analyse','sinceYesterday','Ce qui a changé depuis le relevé de la veille','#Supervision [data-vue=hier]'],
  ['Analyse','whereToStart','Nouveautés et ordre de travail dans Supervision','#svNews,#Supervision .vl-plan'],
  ['Analyse','alertRules','Seuils en pourcentage, en hausse, par site ou par service','#svCrossed'],
  ['Analyse','ownRules','Indicateurs composés avec « Nouvelle règle »','#svRule,#svConditions'],
  ['Analyse','complianceWidgets','Widgets de conformité : paquet attendu, erreurs, qualité, bilan, sites, inventaires, utilisateurs','#Supervision .sv-read-package'],
  ['Analyse','compareBoards','Comparer deux sites, deux dates, deux tableaux ou deux rapports','#Supervision [data-vue=comparer]'],
  ['Analyse','siteHeat','Sites et indicateurs, couche Dégradation de la carte','#Supervision [data-vue=sites],#Terrain [data-key=worse]'],
  ['Analyse','mondayMeeting','Réunion préparée étape par étape','#Supervision [data-vue=reunion]'],
  ['Analyse','charts','Graphiques de requêtes','#q-chart,[data-chart-type]'],
  ['Poste Windows','software','Logiciels installés','#hostSoftware,[data-command=software]','Api.software'],
  ['Poste Windows','packages','Paquets du poste','#hostPackages,[data-command=packages]','Api.host'],
  ['Poste Windows','updates','Windows Update','#hostUpdates,[data-command=updates]','Api.updates'],
  ['Poste Windows','hardware','Matériel et WMI','#hostEquipment,[data-command=equipment]','Api.equipment'],
  ['Poste Windows','relations','Liens entre utilisateurs et postes','#fcTabUsers,#fcUsers,[data-view=agentUsers]'],
  ['Poste Windows','agentUsers','Relevé utilisateur WMI du serveur','#fcAgentUsers,[data-view=agentUsers]','Api.agentUsers'],
  ['Poste Windows','findings','Ce qui cloche sur un poste','#fcWatch,#fcChecks'],
  ['Poste Windows','ticket','Note pour ticket','#fcTicket,[data-command=ticket]'],
  ['Poste Windows','restart','Ordre de redémarrage','#restart','Restart'],
  ['Poste Windows','planRestart','Prévenir puis redémarrer','#planCard','PlanRestart LastStart'],
  ['Poste Windows','services','Services Windows du poste','[data-suite=services]','Services'],
  ['Poste Windows','serviceChange','Démarrer, arrêter ou relancer un service Windows','#pn-services [data-write]','ChangeService'],
  ['Poste Windows','sessions','Sessions ouvertes','','Sessions'],
  ['Poste Windows','sessionActions','Message ou fermeture d’une session','#pn-sessions [data-write]','SessionMessage CloseSession'],
  ['Poste Windows','series','Même geste sur dix postes','#machineSeries','SeriesStates SeriesSessions SeriesRestart'],
  ['Poste Windows','history','Historique d’un poste','#fcTabHistorique,#fcHistorique'],
  ['Poste Windows','trust','Approbation du domaine','','Trust'],
  ['Poste Windows','localAdmins','Administrateurs locaux','','Admins'],
  ['Poste Windows','appliedPolicies','Stratégies appliquées','','Policies'],
  ['Poste Windows','policyRefresh','Demander le traitement des stratégies','#pn-strategies [data-write]','RefreshPolicies'],
  ['Poste Windows','quickCheck','Contrôle rapide du poste','','QuickCheck'],
  ['Poste Windows','protection','État de la protection','','Protection'],
  ['Poste Windows','bitlocker','Lire et copier une clé BitLocker','','BitLocker BitLockerKey CopyBitLocker'],
  ['Poste Windows','oldProfiles','Vieux profils Windows','','Profiles'],
  ['Poste Windows','crashes','Plantages des applications',''],
  ['Poste Windows','remoteDesktop','Bureau à distance','','RemoteDesktop'],
  ['Poste Windows','wakeInfo','Adresses et relais de réveil','#pgWake','Api.wakeInfo'],
  ['Parc','thresholds','Seuils du parc','#wxSeuils'],
  ['Parc','extended','Relevé étendu du parc','.wx-extended','Api.extended'],
  ['Analyse','analyses','Analyses du parc','#bilans,#machineBilans'],
  ['Poste Windows','wake','Réveil d’un poste','#deployWake','Admin.wake'],
  ['Poste Windows','wuaScan','Recherche Windows Update sur un poste','','Admin.wuaScan'],
  ['Poste Windows','removeHost','Retrait d’une fiche WAPT','','Admin.removeHost Admin.HostCopy'],
  ['Agent WAPT','startService','Démarrage du service','[data-job=StartService]','StartService'],
  ['Agent WAPT','restartService','Redémarrage du service','[data-job=RestartService]','RestartService'],
  ['Agent WAPT','agentCheck','Réponse de l’agent selon WAPT','#agentCard'],
  ['Agent WAPT','queueCheck','Vérification de la file avant de relancer le service','#svcQueue'],
  ['Agent WAPT','schedule','Horaires du service','#hoursDesk','CreateHours'],
  ['Agent WAPT','openCache','Ouverture du dossier de cache','[data-job=OpenCache]','OpenCache'],
  ['Agent WAPT','cachePurge','Vidage du cache WAPT','#cachePurge','PurgeCache'],
  ['Agent WAPT','openLogs','Ouverture du dossier des journaux','#openLogs','OpenLogs'],
  ['Annuaire','ldapSearch','Recherche LDAP avancée','#Annuaire .ad-ldap,#Annuaire .ad-section-library,#Annuaire [data-op=deskLibrary],#Annuaire [data-op=ldapSearch],#Annuaire [data-ldap="1"],#Annuaire [data-op=ldapPreview]','Studio.ldapSearch Studio.ldapPreview'],
  ['Annuaire','adSelection','Sélection multiple dans l’annuaire','#Annuaire .ad-selection,#Annuaire .ad-series,#Annuaire [data-op=adUnpick],#Annuaire [data-op=adOnly],#Annuaire [data-op=adSaveSelection]','Studio.adPick Studio.adUnpick Studio.adOnly Studio.adSaveSelection'],
  ['Annuaire','adRetire','Préparer un retrait','#Annuaire .ad-retire,#Annuaire [data-op^=adRetire]','Studio.adRetireAccount Studio.adRetireUnit Studio.adRetireExport Studio.adRetireDisable Studio.adRetireUndo'],
  ['Annuaire','adMembershipBatch','Série de changements de groupes','#Annuaire .ad-link-batch,#Annuaire [data-op^=adLink]:not([data-op=adLinkClose]):not([data-op=adLinkSkip])','Studio.adLinkQueue Studio.adLinkBoard Studio.adLinkReview Studio.adLinkNext Studio.adLinkExport'],
  ['Annuaire','adSelectionSummary','Bilan de sélection pour ticket','#Annuaire .ad-selection-summary',''],
  ['Annuaire','adSeries','Interventions guidées sur plusieurs comptes','#Annuaire .ad-series,#Annuaire [data-op=adPlanEnable],#Annuaire [data-op=adPlanUnlock],#Annuaire [data-op=adReviewNext],#Annuaire [data-op=adSkip],#Annuaire [data-op=adSaveSeries],#Annuaire [data-op=adPlanDisable],#Annuaire [data-op=adPlanExpiry],#Annuaire [data-op=adPlanForceChange],#Annuaire [data-op=adResumeSeries]','Studio.adPlanEnable Studio.adPlanUnlock Studio.adReviewNext Studio.adSkip Studio.adSaveSeries Studio.adPlanDisable Studio.adPlanExpiry Studio.adPlanForceChange Studio.adResumeSeries Studio.adCheckpointReview Studio.adCheckpointRecall Studio.adCheckpointStart Studio.adCheckpointForget'],
  ['Annuaire','adColumns','Colonnes de l’explorateur','#Annuaire .ad-columns,#Annuaire [data-op^=adColumns]','Studio.adColumnsLoad Studio.adColumnsSave Studio.adColumnsUse Studio.adColumnsDelete Studio.adColumnsRestore'],
  ['Annuaire','adSummary','Synthèse des comptes à traiter','#Annuaire .ad-summary',''],
  ['Annuaire','lastLogons','Dernière connexion par contrôleur','#Annuaire .ad-logons,#Annuaire [data-op=lastLogons]','Studio.lastLogons'],
  ['Annuaire','adDesk','Espace de travail local','#Annuaire .ad-desk,#Annuaire .ad-default,#Annuaire .ad-copy,#Annuaire [data-op=deskPin],#Annuaire [data-op=deskProcedureBefore],#Annuaire [data-op=deskProcedureAfter],#Annuaire [data-op=deskTemplate],#Annuaire [data-op=desk]','Studio.desk'],
  ['Annuaire','adCopyManagers','Garder les responsables dans les copies privées pour comparer les comptes','#Annuaire .ad-copy-managers'],
  ['Annuaire','adIndex','Copies hors connexion et écarts','#Annuaire .ad-section-index,#Annuaire .ad-section-audit,#Annuaire [data-op=deskIndex],#Annuaire [data-op=deskAudit],#Annuaire [data-op=deskSave],#Annuaire [data-op=deskRestore],#Annuaire [data-op=deskRestoreApply],#Annuaire [data-op=deskItem],#Annuaire [data-op=deskLive],#Annuaire [data-op=deskFilter],#Annuaire [data-op=deskAuditCompare]','Studio.deskIndex Studio.deskAudit Studio.deskSave Studio.deskRestore Studio.deskRestoreApply Studio.deskItem Studio.deskLive Studio.deskFilter Studio.deskAuditCompare'],
  ['Annuaire','adCensus','Recensement des unités','#Annuaire .ad-census,#Annuaire [data-op^=deskCensus],#Annuaire [data-op=deskCensusSync],#Annuaire [data-op=deskCensusSyncApply]','Studio.deskCensusStart Studio.deskCensusResume Studio.deskCensusSkip Studio.deskCensusClear Studio.deskCensusClearApply Studio.deskCensusSave Studio.deskCensusSaveApply Studio.deskCensusSync Studio.deskCensusSyncApply Studio.deskCensusExport Studio.deskCensusExportSave Studio.deskCensusOpen Studio.deskCensusPlan Studio.deskCensusPlanApply Studio.deskCensusNext Studio.deskCensusStop Studio.deskCensusStopApply'],
  ['Annuaire','adMigration','Import hors connexion','#Annuaire .ad-section-migration,#Annuaire [data-op^=deskMigration]','Studio.deskMigration Studio.deskMigrationToggle Studio.deskMigrationPreview Studio.deskMigrationApply Studio.deskMigrationRestore Studio.deskMigrationRestoreApply'],
  ['Annuaire','adShare','Partage de filtres LDAP','#Annuaire .ad-share,#Annuaire [data-op^=deskShare],#Annuaire [data-op=deskBundleExport],#Annuaire [data-op=deskBundleImport],#Annuaire [data-op=deskBundleApply],#Annuaire [data-op^=deskBundle]','Studio.deskShareExport Studio.deskShareImport Studio.deskShareImportApply Studio.deskBundleExport Studio.deskBundleSave Studio.deskBundleImport Studio.deskBundleApply Studio.deskBundleFollow Studio.deskBundleFollowApply Studio.deskBundleCheck Studio.deskBundleStop'],
  ['Annuaire','adCollect','Campagne de relevés AD','#Annuaire .ad-section-campaign,#Annuaire [data-op=deskQueue],#Annuaire [data-op=deskCampaign],#Annuaire [data-op=deskCollect],#Annuaire [data-op=deskRetry],#Annuaire [data-op=deskSkip],#Annuaire [data-op=deskRefreshStale],#Annuaire [data-op^=deskCampaign]','Studio.deskQueue Studio.deskCampaign Studio.deskCollect Studio.deskRetry Studio.deskSkip Studio.deskRefreshStale Studio.deskCampaignSwitch Studio.deskCampaignRemove Studio.deskCampaignRemoveApply Studio.deskCampaignName Studio.deskCampaignPage'],
  ['Annuaire','adAssignments','Affectations déclarées','#Annuaire .ad-section-assign,#Annuaire [data-op=deskAssignments],#Annuaire [data-op=deskAssign],#Annuaire [data-op=deskImport],#Annuaire [data-op=deskImportApply],#Annuaire [data-op=deskUndo],#Annuaire [data-op=deskCandidates],#Annuaire [data-op=deskUnassign],#Annuaire [data-op^=deskLinks]','Studio.deskAssignments Studio.deskAssign Studio.deskImport Studio.deskImportApply Studio.deskUndo Studio.deskCandidates Studio.deskUnassign Studio.deskLinksOpen Studio.deskLinksExport Studio.deskLinksSave'],
  ['Annuaire','adTicket','Dossier d’assistance','#Annuaire .ad-section-ticket,#Annuaire [data-op=deskTicket],#Annuaire [data-op=deskPin],#Annuaire [data-op=deskNote]','Studio.deskTicket Studio.deskPin Studio.deskNote'],
  ['Annuaire','adProcedures','Procédures guidées de support','#Annuaire .ad-section-procedures,#Annuaire [data-op=deskProcedures],#Annuaire [data-op=deskProcedureTemplate],#Annuaire [data-op=deskProcedureApply],#Annuaire [data-op=deskProcedureRestore],#Annuaire [data-op=deskProcedureUse],#Annuaire [data-op=deskProcedureFocus],#Annuaire [data-op=deskProcedureStep],#Annuaire [data-op=deskProcedureNote],#Annuaire [data-op=deskProcedureBefore],#Annuaire [data-op=deskProcedureAfter],#Annuaire [data-op=deskProcedureFinish]','Studio.deskProcedures Studio.deskProcedureTemplate Studio.deskProcedureApply Studio.deskProcedureRestore Studio.deskProcedureUse Studio.deskProcedureFocus Studio.deskProcedureStep Studio.deskProcedureNote Studio.deskProcedureBefore Studio.deskProcedureAfter Studio.deskProcedureFinish'],
  ['Annuaire','adLibrary','Bibliothèque des filtres LDAP','#Annuaire .ad-section-library,#Annuaire [data-op=deskLibrary],#Annuaire [data-op=deskUse],#Annuaire [data-op=deskTemplate],#Annuaire [data-op=deskTemplateApply],#Annuaire [data-op=deskTemplateRestore]','Studio.deskLibrary Studio.deskUse Studio.deskTemplate Studio.deskTemplateApply Studio.deskTemplateRestore'],
  ['Annuaire','adSupervision','Widgets de supervision AD','#Annuaire .ad-section-supervision,#Annuaire [data-op=deskSupervision],#Annuaire [data-op=deskWidgetCreate],#Annuaire [data-op=deskWidgetApply],#Annuaire [data-op=deskWidgetRefresh],#Annuaire [data-op=deskWidgetRefreshAll],#Annuaire [data-op=deskWidgetDelete],#Annuaire [data-op=deskWidgetDeleteApply],#Annuaire [data-op=deskWidgetOpen],#Annuaire [data-op=deskWidgetExport]','Studio.deskSupervision Studio.deskWidgetCreate Studio.deskWidgetApply Studio.deskWidgetRefresh Studio.deskWidgetRefreshAll Studio.deskWidgetDelete Studio.deskWidgetDeleteApply Studio.deskWidgetOpen Studio.deskWidgetExport'],
  ['Annuaire','adProbes','Sondes personnalisées d’inventaire','#Annuaire .ad-section-probes,#Annuaire [data-op=deskProbes],#Annuaire [data-op=deskProbeCreate],#Annuaire [data-op=deskProbePreset],#Annuaire [data-op=deskProbeApply],#Annuaire [data-op=deskProbeRun],#Annuaire [data-op=deskProbeRunAll],#Annuaire [data-op=deskProbeDelete],#Annuaire [data-op=deskProbeDeleteApply],#Annuaire [data-op=deskProbeExport]','Studio.deskProbes Studio.deskProbeCreate Studio.deskProbePreset Studio.deskProbeApply Studio.deskProbeRun Studio.deskProbeRunAll Studio.deskProbeDelete Studio.deskProbeDeleteApply Studio.deskProbeExport'],
  ['Annuaire','adMaintenance','Entretien des données locales','#Annuaire .ad-section-settings,#Annuaire [data-op=deskSettings],#Annuaire [data-op=deskPurge],#Annuaire [data-op=deskPurgeApply],#Annuaire [data-op=deskPolicy],#Annuaire [data-op^=deskBackup]','Studio.deskSettings Studio.deskPurge Studio.deskPurgeApply Studio.deskPolicy Studio.deskBackupList Studio.deskBackupSettings Studio.deskBackupSettingsApply Studio.deskBackupCreate Studio.deskBackupCreateApply Studio.deskBackupRestore Studio.deskBackupRestoreApply Studio.deskBackupTrim Studio.deskBackupTrimApply'],
  ['Annuaire','adBuilder','Assistant de filtre LDAP','#Annuaire .ad-builder',''],
  ['Annuaire','adRights','Droits nécessaires par opération','#Annuaire .ad-rights',''],
  ['Annuaire','directoryEdit','Corriger les champs de la fiche','#Annuaire .ad-directoryEdit,#Annuaire [data-op=prepareDirectoryEdit],#Annuaire [data-op=directoryEdit],#Annuaire [data-op=adPrepareDraft],#Annuaire [data-op=adDraftNext]','Studio.prepareDirectoryEdit Studio.directoryEdit Studio.adPrepareDraft Studio.adDraftNext'],
  ['Annuaire','technicalEdit','Corriger les champs techniques','#Annuaire .ad-technical-edit'],
  ['Annuaire','adFieldRead','Relire un champ technique','#Annuaire .ad-field-read','Studio.adFieldRead'],
  ['Annuaire','adGestures','Actions possibles sur un compte','#Annuaire .ad-gestures'],
  ['Annuaire','accountDisable','Désactiver un compte','#Annuaire .ad-accountDisable,#Annuaire [data-op=prepareAccountDisable],#Annuaire [data-op=accountDisable]','Studio.prepareAccountDisable Studio.accountDisable'],
  ['Annuaire','accountExpiry','Modifier l’échéance du compte','#Annuaire .ad-accountExpiry,#Annuaire [data-op=prepareAccountExpiry],#Annuaire [data-op=accountExpiry]','Studio.prepareAccountExpiry Studio.accountExpiry'],
  ['Annuaire','accountForceChange','Exiger un nouveau mot de passe','#Annuaire .ad-accountForceChange,#Annuaire [data-op=prepareAccountForceChange],#Annuaire [data-op=accountForceChange]','Studio.prepareAccountForceChange Studio.accountForceChange'],
  ['Annuaire','ouCreate','Créer une unité d’organisation','#Annuaire .ad-ouCreate,#Annuaire [data-op=prepareOuCreate],#Annuaire [data-op=ouCreate]','Studio.prepareOuCreate Studio.ouCreate'],
  ['Annuaire','leafDelete','Supprimer un compte désactivé ou une unité vide','#Annuaire .ad-leafDelete,#Annuaire [data-op=leafDelete]','Studio.adRetireLeaf Studio.leafDelete'],
  ['Annuaire','adRecycle','Lire la corbeille de l’annuaire','#Annuaire .ad-recycle,#Annuaire [data-op=adRecycle],#Annuaire [data-op=adRecycleRead]','Studio.adRecycle Studio.adRecycleRead'],
  ['Annuaire','recycleRestore','Restaurer un objet supprimé','#Annuaire .ad-recycle-restore,#Annuaire [data-op=prepareRecycleRestore],#Annuaire .ad-recycleRestore','Studio.prepareRecycleRestore Studio.recycleRestore'],
  ['Annuaire','ouDelete','Annuler la création d’une unité vide','#Annuaire .ad-ouDelete,#Annuaire [data-op=prepareOuDelete],#Annuaire [data-op=ouDelete]','Studio.prepareOuDelete Studio.ouDelete'],
  ['Annuaire','adDelegation','Lire la délégation de cette fiche','#Annuaire .ad-acl,#Annuaire [data-op=adDelegation]','Studio.adDelegation'],
  ['Annuaire','adHealthLive','Contrôler les services et la réplication','#Annuaire .ad-health-live','Studio.adHealthLive'],
  ['Annuaire','adHealth','État des contrôleurs','#Annuaire .ad-health,#Annuaire [data-op=adHealth]','Studio.adHealth Studio.adHealthCompare'],
  ['Annuaire','adAttributes','Détail des attributs de la fiche','#Annuaire .ad-attributes,#Annuaire .ad-technical',''],
  ['Annuaire','adGaps','Écarts entre WAPT et l’annuaire','#Annuaire .ad-gaps,#Annuaire [data-op^=adGaps],#machineDirectory','Studio.adGaps Studio.adGapsShow Studio.adGapsSource Studio.adGapsRead Studio.adGapsHosts'],
  ['Annuaire','adReport','Bilan anonyme des résultats AD','#Annuaire .ad-report,#Annuaire [data-op=adReport]','Studio.adReport'],
  ['Annuaire','groupMove','Déplacer un groupe','#Annuaire .ad-groupMove,#Annuaire [data-op=prepareGroupMove],#Annuaire [data-op=groupMove]','Studio.prepareGroupMove Studio.groupMove'],
  ['Annuaire','accountHarden','Renforcer les options de sécurité du compte','#Annuaire .ad-accountHarden,#Annuaire [data-op=prepareAccountHarden],#Annuaire [data-op=accountHarden]','Studio.prepareAccountHarden Studio.accountHarden'],
  ['Annuaire','accountEnforceExpiry','Rétablir l’expiration des mots de passe','#Annuaire .ad-accountEnforceExpiry,#Annuaire [data-op=prepareAccountEnforceExpiry],#Annuaire [data-op=accountEnforceExpiry]','Studio.prepareAccountEnforceExpiry Studio.accountEnforceExpiry'],
  ['Annuaire','userMove','Déplacer un utilisateur','#Annuaire .ad-userMove,#Annuaire [data-op=prepareUserMove],#Annuaire [data-op=userMove]','Studio.prepareUserMove Studio.userMove'],
  ['Annuaire','adPolicy','Stratégies des comptes et postes','#Annuaire .ad-policy,#Annuaire [data-op=adPolicy],#Annuaire [data-op=adPolicyCompare]','Studio.adPolicy Studio.adPolicyCompare'],
  ['Annuaire','adUnitPolicy','Stratégies liées à une unité','#Annuaire .ad-unit-policy,#Annuaire [data-op=adUnitPolicy],#Annuaire [data-op=adUnitCompare]','Studio.adUnitPolicy Studio.adUnitCompare'],
  ['Annuaire','adReview','Visa manuel d’un reçu','#Annuaire .ad-receipt-review,#Annuaire [data-op=reviewRecord]','Studio.reviewRecord'],
  ['Annuaire','adDefault','Unité de travail préférée','#Annuaire .ad-default,#Annuaire [data-op=deskBase],#Annuaire [data-op=deskApplyBase],#Annuaire [data-op=deskBaseAuto],#Annuaire [data-op^=deskScope]','Studio.deskBase Studio.deskApplyBase Studio.deskBaseAuto Studio.deskScopeArchive Studio.deskScopeCopy Studio.deskScopeCensus Studio.deskScopeRead Studio.deskScopeApply'],
  ['Annuaire','groupCreate','Créer un groupe','#Annuaire .ad-group-create,[data-op=prepareGroupCreate],[data-op=groupCreate]','Studio.prepareGroupCreate Studio.groupCreate'],
  ['Annuaire','groupAlign','Aligner les groupes d’un compte sur un autre','#Annuaire .ad-align,#Annuaire .ad-align-start,[data-op=alignOpen],[data-op=alignPair]','Studio.alignOpen Studio.alignPair Studio.alignRead Studio.alignPrepare Studio.alignReport Studio.alignModelKeep Studio.alignModelDrop'],
  ['Annuaire','adPaste','Coller une liste et garder une sélection','#Annuaire .ad-paste,#Annuaire .ad-listed','Studio.adListRead Studio.adListReport Studio.adListBook Studio.adListSave Studio.adListRecall Studio.adListForget'],
  ['Annuaire','accountDeparture','Suivre le départ d’une personne','#Annuaire .ad-departure,#Annuaire .ad-departure-start,[data-op=departureRead]','Studio.departureRead Studio.departureOpen Studio.departureReport Studio.departureDisable Studio.departureGroups'],
  ['Annuaire','accountCreate','Créer un compte désactivé et suivre une arrivée','#Annuaire .ad-account-create,#Annuaire .ad-arrival,[data-op=prepareAccountCreate],[data-op=accountCreate]','Studio.prepareAccountCreate Studio.accountCreate Studio.arrivalField Studio.arrivalGroups Studio.arrivalOpen Studio.arrivalReport'],
  ['Annuaire','groupDelete','Supprimer un groupe vide','#Annuaire .ad-group-delete,[data-op=prepareGroupDelete],[data-op=groupDelete]','Studio.prepareGroupDelete Studio.groupDelete'],
  ['Annuaire','groupAdd','Ajouter un membre à un groupe','[data-op=groupAdd],#Annuaire .ad-groupAdd','Studio.groupAdd'],
  ['Annuaire','groupRemove','Retirer un membre d’un groupe','[data-op=groupRemove],[data-op=manageRelation],#Annuaire .ad-groupRemove','Studio.groupRemove Studio.manageRelation'],
  ['Annuaire','passwordChange','Changer le mot de passe d’un compte','[data-op=passwordChange]','Studio.passwordChange'],
  ['Annuaire','passwordReset','Réinitialiser le mot de passe d’un compte','[data-op=passwordReset],#Annuaire .ad-can-reset','Studio.passwordReset'],
  ['Annuaire','nestedGroups','Groupes et membres imbriqués','[data-op=nestedGroups],[data-op=compareNested],[data-op=explainGroup],#Annuaire .ad-explain','Studio.nestedGroups Studio.compareNested Studio.explainGroup'],
  ['Annuaire','adTeam','Équipe d’un responsable','#Annuaire .ad-team,#Annuaire [data-op=adTeam]','Studio.adTeam'],
  ['Annuaire','adGroupUse','À quoi sert ce groupe','#Annuaire .ad-group-use,#Annuaire [data-op=adGroupUse]','Studio.adGroupUse'],
  ['Annuaire','lockouts','Diagnostic des verrouillages','#Annuaire .ad-lockouts,[data-op=lockouts]','Studio.lockouts'],
  ['Annuaire','adChanges','Qui a modifié un compte ou un groupe','#Annuaire .ad-changes,#Annuaire [data-op=adChanges]','Studio.adChanges'],
  ['Annuaire','adIncident','Incident de sécurité sur un compte','#Annuaire .ad-incident',''],
  ['Annuaire','adHygiene','Hygiène de l’annuaire','#Annuaire .ad-hygiene,#Annuaire [data-op=adHygiene]','Studio.adHygiene Studio.adHygieneUnit Studio.adHygieneProbe'],
  ['Annuaire','adAccountReview','Comptes à privilèges et comptes de service','#Annuaire .ad-account-review','Studio.adAccountReview'],
  ['Annuaire','objectHistory','Historique individuel des fiches','#Annuaire .ad-object-history,#Annuaire .ad-timeline','Studio.adTimeline'],
  ['Annuaire','adPerformance','Mesures de la session annuaire','#Annuaire .ad-performance','Studio.adTimingsClear Studio.adTimingsExport'],
  ['Annuaire','records','Relevés et interventions de l’annuaire','[data-op=records],[data-op=saveCard],[data-op=saveSearch],#Annuaire [data-view=Ou][data-key]','Studio.records Studio.saveCard Studio.saveSearch Studio.reopenSearch Studio.checkRecord Studio.recordA Studio.recordB Studio.forgetRecord'],
  ['Annuaire','adUndo','Défaire une modification d’annuaire','#Annuaire [data-op=undoRecord],#Annuaire .ad-undo-why','Studio.undoRecord'],
  ['Annuaire','enableAccount','Réactiver un compte','[data-op=accountEnable],[data-op=adPlanEnable],#Annuaire .ad-can-enable','Studio.accountEnable'],
  ['Annuaire','unlockAccount','Déverrouiller un utilisateur','[data-op=accountUnlock],[data-op=adPlanUnlock],#Annuaire .ad-can-unlock','Studio.accountUnlock'],
  ['Annuaire','move','Déplacement dans l’annuaire','#move,#peFollow,#peStep2,#Annuaire .ad-Move,#Annuaire [data-view=Ou][data-key]','Move'],
  ['Annuaire','rename','Exécution du renommage','#rename','Rename'],
  ['Annuaire','copyLaps','Copie du mot de passe géré','#copyLaps','CopyLaps'],
  ['Serveur WAPT','serverCan','Ce que je peux faire maintenant','#sv-can',''],
  ['Serveur WAPT','serverCards','Contrôles du serveur','#sv-cards','Api.serverCard'],
  ['Serveur WAPT','rightsRead','Relire mes droits déclarés','.rights-read','Api.myRights'],
  ['Serveur WAPT','rightsLink','Mes droits dans le répertoire des opérations WAPT','.rights-link,#qbRights',''],
  ['Serveur WAPT','waptRoles','Rôles WAPT 2.7 en lecture seule','#acl-roles','Api.roles'],
  ['Serveur WAPT','aclWrite','Modification des autorisations','#perm-preview,#perm-apply,[id^=perm-right-]','Admin.PermissionsPreview Admin.PermissionsApply'],
  ['Serveur WAPT','packageCard','Fiche d’un paquet','[data-command=pkg-card]','Api.packageCard'],
  ['Serveur WAPT','repoHealth','Contrôle du dépôt','#dpCheck','Api.depot'],
  ['Serveur WAPT','rollback','Retour à la version d’avant','#dpBackPart'],
  ['Serveur WAPT','build','Construction et signature','[data-package-action=build]','BuildWapt'],
  ['Serveur WAPT','sign','Signature d’une archive','#hrsSign,[data-package-action=sign]','SignWapt'],
  ['Serveur WAPT','upload','Publication d’une archive','[data-package-action=upload]','UploadWapt'],
  ['Configuration','serverTest','Test de lecture d’un serveur sans session','#apiTest,#tlsTest','Admin.TestServer'],
  ['Configuration','serverList','Serveurs trouvés sur ce PC','#cnMore,#cnFound,#cnClient,#cnOrigin',''],
  ['Configuration','privileges','Détail des privilèges','#accessPrivileges,#accessRights,#accessWaptRights,#Annuaire .ad-delegation'],
  ['Configuration','profiles','Création et modification des profils','#addProfile,#saveAccount,#accessScopes,#accessLogin','SaveAccount DeleteAccount'],
  ['Configuration','siteImport','Import des sites','[data-op=importPlaces],.lx-zone','Studio.importPlaces Studio.dropPlaces Studio.mapPlaces'],
  ['Configuration','placeFilters','Pastilles de la liste des lieux','.lx-chips'],
  ['Configuration','placeChecks','Contrôle des rattachements et doublons de lieux','.lx-checks','Studio.mergePlaces'],
  ['Configuration','masterCompare','Comparer et importer un fichier maître','.pk-compare','Studio.compareMaster'],
  ['Configuration','masterCopies','Copies datées du fichier maître','.pk-copies','Studio.copyMaster Studio.undoMaster'],
  ['Configuration','siteExport','Export des sites','[data-op=exportPlaces]','Studio.exportPlaces'],
  ['Configuration','removeSite','Suppression de lieux','[data-op=deletePlace]','Studio.deletePlace'],
  ['Configuration','geo','Recherche Google Maps','.wx-google','Studio.googleMaps'],
  ['Configuration','appState','État de WAPTEXT','#wxEtat,#wxEtatToggle,.master-refused .actions','AppState OpenMaster'],
  ['Configuration','guides','Guides livrés avec WAPTEXT','','OpenGuide'],
  ['Configuration','news','Nouveautés après une mise à jour','#wxNews','NewsSeen'],
  ['Configuration','certDates','Dates de fin des certificats','.et-dates','Studio.dates'],
  ['Configuration','menuWrite','Remplacement du menu WAPT','#applyMenu','ApplyMenu'],
  ['Configuration','menuRestore','Restauration du menu WAPT','#restoreMenu','RestoreMenu']
 ];
 for(const item of controls)add(...item);
 for(const b of document.querySelectorAll('[data-deploy-op]')){
  const op=b.dataset.deployOp,others=op==='install'?',#hrsDeploy,#cart-prepare,#cart-more,#cart-add':'';
  add('Déploiement','deploy.'+op,b.querySelector('strong').textContent,'[data-deploy-op="'+op+'"]'+others)
 }
 const css=el('style');document.head.append(css);
 // Livrées éteintes. Seule leur propre case les allume. Rust garde la même liste.
 const optional=/*facultatif*/["cachePurge","removeHost","cancelTask","secondWindow","adCopyManagers"]/*facultatif*/;
 let disabled=new Set(),enabled=new Set();
 const chosen=key=>!disabled.has(key)&&(!optional.includes(key)||enabled.has(key));
 // Une fonction n’est active que si celles dont elle dépend le sont aussi.
 const can=key=>chosen(key)&&(parents.get(key)||[]).every(can);
 const panel=el('details','card'),summary=el('summary'),counts=el('small'),filter=el('input');
 panel.id='wxFeatures';panel.append(summary);
 summary.append(icon('settings'),el('strong','','Fonctionnalités'),counts);
 filter.type='search';filter.placeholder='Rechercher une fonction…';filter.setAttribute('aria-label','Filtrer les fonctionnalités');
 const bar=el('div','actions'),list=el('div','wx-features'),items=new Map(),notes=new Map();
 const help=el('small','','Ces préférences personnalisent la console. Les droits restent gérés par Windows, Active Directory et WAPT. Les confirmations critiques restent obligatoires.');
 const origin=el('small'),presets=el('div','row small'),advice=el('small'),waiting=el('section','wx-pending');
 const R=window.wxPrereglages;
 const save=button('Appliquer','ok','gradient',()=>{
  if(locked()||save.disabled)return;
  const pick=(extra,on)=>Array.from(items).filter(([key,n])=>optional.includes(key)===extra&&n.checked===on).map(([key])=>key);
  const next=pick(false,false),lit=pick(true,true),known=enabled.size;
  // Conserver les clés d’une version plus récente sans les interpréter.
  for(const k of disabled)if(!features.has(k))next.push(k);
  for(const k of enabled)if(!optional.includes(k))lit.push(k);
  apply(next,lit);window.wxSaveStyle({disabled:next,...(lit.length||known?{enabled:lit}:{})})
 });
 const cancel=button('Annuler','','link',restore);
 const copy=button('Copier les fonctions désactivées','copy','link',()=>send('Copy',{text:R.text(catalog(),raw())},
  {direct:true,reply:r=>notice(r.ok?'Liste copiée. Elle ne contient aucune donnée du parc.':r.error||'Copie impossible.',r.ok?'ok':'error')}));
 // Un préréglage coche et décoche. Rien ne change avant Appliquer.
 presets.setAttribute('role','group');presets.setAttribute('aria-label','Partir d’un préréglage');
 presets.append(el('span','','Partir d’un préréglage'),...R.presets.map(({key,title,help})=>{
  const b=button(title,'','soft',()=>{
   const {off}=R.choose(catalog(),key);
   // Une fonction livrée éteinte ne s’allume que par sa propre case.
   for(const [id,n] of items)n.checked=!off.has(id)&&(!optional.includes(id)||n.checked);
   filter.value='';filter.oninput();advice.textContent=title+'. '+help+' Vérifiez la liste, puis Appliquer.'
  });
  b.dataset.preset=key;b.title=help;return b
 }));
 advice.setAttribute('role','status');waiting.hidden=true;waiting.setAttribute('aria-label','Changements en attente');
 bar.append(filter,copy,cancel,save);
 panel.append(help,origin,presets,advice,bar,waiting,list);
 $('Reglages').prepend(panel);
 // Écrit, parle au poste, lit, ou ne règle qu’un affichage. Déduit des opérations : la lecture seule et les
 // voies de lecture disent déjà lesquelles. Une fonction sans opération suit celle dont elle dépend.
 const LOCAL=['AppState','KeptFleet','Summaries','DirectoryCard','DirectoryAccount'];
 function kind(key){
  const ops=[...commands].filter(([,owner])=>owner===key).map(([name])=>name.split('.'));
  const writes=([action,op])=>action==='Studio'?[...new Set(['Annuaire','Pack','Entreprise','Lieux','Operations'])].some(module=>window.wxGarde.writes(action,{module,form:{op}})):window.wxGarde.writes(action,{op});
  if(ops.some(writes)||(parents.get(key)||[]).some(k=>!ops.length&&kind(k)==='write'))return 'write';
  if(ops.some(([action])=>lanes.poste.includes(action)&&!LOCAL.includes(action)))return 'host';
  return ops.length?'read':'view'
 }
 let listed=null;
 const catalog=()=>listed||=Array.from(features,([key,f])=>({key,label:f.label,section:f.section,parents:(parents.get(key)||[]).filter(k=>features.has(k)),kind:kind(key),shipped:optional.includes(key)}));
 const saved=()=>new Set([...features.keys()].filter(key=>!chosen(key)));
 const raw=()=>items.size?new Set(Array.from(items).filter(([,n])=>!n.checked).map(([key])=>key)):saved();
 const names=fs=>fs.map(f=>f.label).join(', ');
 function tick(text){
  const n=el('input');n.type='checkbox';
  const label=el('label','check');label.append(n,el('span','',text));return {n,label}
 }
 function build(){
  if(items.size)return;
  for(const {key,label,section} of catalog()){
   if(!groups.has(section)){
    const group=el('div','wx-group-switch'),head=tick(section),children=[];
    head.n.onchange=()=>{for(const n of children)if(!n.parentElement.hidden&&!(head.n.checked&&optional.includes(n.dataset.feature)))n.checked=head.n.checked;update()};
    group.append(head.label);list.append(group);
    groups.set(section,{group,head:head.n,children})
   }
   const {group,children}=groups.get(section),row=tick(label),note=el('small'),below=R.hides(catalog(),key);
   row.n.dataset.feature=key;row.n.onchange=update;note.id='wxf-'+key.replace('.','-');
   row.n.setAttribute('aria-describedby',note.id);row.label.querySelector('span').append(note);
   // Trois noms suffisent dans la case. La liste entière s’écrit dès qu’on la décoche.
   notes.set(key,{note,base:[optional.includes(key)&&'Éteint au départ.',below.length&&'Masque aussi : '+names(below.slice(0,3))+(below.length>3?' et '+(below.length-3)+' autres':'')+'.'].filter(Boolean).join(' ')});
   items.set(key,row.n);children.push(row.n);group.append(row.label)
  }
  restore()
 }
 const several=(n,one,many)=>window.wxFormat.plural(n,one,many);
 function update(){
  const all=catalog(),before=saved(),after=raw(),dead=R.effective(all,after),change=R.preview(all,before,after),labels=new Map(all.map(f=>[f.key,f.label]));
  const off=[...after].filter(k=>!optional.includes(k)).length,hidden=[...dead].filter(k=>!after.has(k)).length,dirty=[...items].some(([key,n])=>n.checked!==chosen(key));
  for(const [key,{note,base}] of notes){
   const by=after.has(key)?[]:(parents.get(key)||[]).filter(k=>dead.has(k));
   note.textContent=by.length?'Masquée avec '+by.map(k=>'« '+labels.get(k)+' »').join(' et ')+'.':base;note.toggleAttribute('data-off',!!by.length)
  }
  for(const {group,head,children} of groups.values()){
   const shown=children.filter(n=>!n.parentElement.hidden),usual=shown.filter(n=>!optional.includes(n.dataset.feature));
   group.hidden=!shown.length;head.checked=shown.length>0&&(usual.length?usual:shown).every(n=>n.checked);
   head.indeterminate=!head.checked&&shown.some(n=>n.checked)
  }
  counts.textContent=(dirty?'En attente · ':'')+(off?several(off,'désactivée')+(hidden?' · '+several(hidden,'masquée')+' en plus':''):'Tout activé');
  save.disabled=cancel.disabled=!dirty;waiting.hidden=!dirty;
  if(!dirty)advice.textContent='';
  waiting.replaceChildren(el('strong','','En attente. Rien ne change avant Appliquer.'),...change.map(g=>{
   const words=[['off','désactivée'],['hidden','masquée avec elles','masquées avec elles'],['on','réactivée'],['shown','de nouveau visible','de nouveau visibles']].filter(([k])=>g[k].length);
   const fold=el('details'),head=el('summary','',g.section+' · '+words.map(([k,one,many])=>several(g[k].length,one,many)).join(', '));
   fold.dataset.section=g.section;fold.open=change.length===1;
   fold.append(head,...words.map(([k,one,many])=>el('p','',(many||one+'s')[0].toUpperCase()+(many||one+'s').slice(1)+' : '+names(g[k])+'.')));return fold
  }))
 }
 function restore(){
  for(const [key,n] of items)n.checked=chosen(key);
  update()
 }
 // D’où viennent les cases affichées. Rust le sait, la page le répète.
 const FROM={portable:'le fichier WAPTEXT-Master.json, à côté du programme. Toute personne qui ouvre ce dossier a les mêmes choix.',profile:'votre profil Windows sur ce PC.',
  model:'le modèle fourni avec WAPTEXT. Appliquer un choix ici l’enregistre dans votre profil Windows.',refused:'les réglages d’origine : le fichier maître est refusé, aucun choix ne s’enregistre.',default:'les réglages d’origine. Rien n’a encore été changé.'};
 const from=kind=>FROM[kind]?'Ces choix viennent de : '+FROM[kind]:'';
 panel.ontoggle=()=>{if(panel.open)build()};
 const fold=s=>s.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'');
 filter.oninput=()=>{
  const words=fold(filter.value.trim()).split(/\s+/);
  for(const [key,n] of items){
   const f=features.get(key),text=fold(f.label+' '+f.section);
   n.parentElement.hidden=!words.every(word=>text.includes(word))
  }
  update()
 };
 function apply(keys,on){
  disabled=new Set(Array.isArray(keys)?keys:[]);
  disabled.delete('Reglages');
  enabled=new Set(Array.isArray(on)?on:[]);
  const hide=[];
  for(const [key,{selectors}] of features)if(selectors&&!can(key))hide.push(selectors);
  if(!can('adSummary'))hide.push('#Annuaire [data-op^=deskScope]:not([data-op=deskScopeCensus])');
  if(!can('adIndex'))hide.push('#Annuaire [data-op^=deskScope]:not([data-op=deskScopeArchive])');
  if(!can('adCensus'))hide.push('#Annuaire [data-op=deskScopeCensus]');
  if(!can('adDesk'))hide.push('#Annuaire .ad-checkpoint');
  if(!can('adDesk')||!can('adIndex'))hide.push('#Annuaire .ad-timeline');
  if(!can('privileges'))hide.push(features.get('adDelegation').selectors);
  if(!can('privileges')||!can('adDelegation'))hide.push(features.get('adGroupUse').selectors);
  if(!can('adReport')||!can('adTicket')||!can('adProbes'))hide.push('#Annuaire .ad-selection-summary');
  if(!can('adMaintenance')||!can('adColumns'))hide.push('#Annuaire .ad-bundle,#Annuaire [data-op^=deskBundle]');
  if(!can('accountCreate'))hide.push('#Annuaire .ad-from-accountCreate');
  if(!can('groupAlign')||!can('nestedGroups'))hide.push('#Annuaire .ad-align,#Annuaire .ad-align-start,#Annuaire [data-op=alignPair],#Annuaire .ad-from-groupAlign');
  if(!can('adSelection'))hide.push('#Annuaire .ad-paste,#Annuaire .ad-listed');
  if(!can('adDesk'))hide.push('#Annuaire .ad-align-model,#Annuaire .ad-paste-book');
  if(!can('groupAdd'))hide.push('#Annuaire .ad-align-add input');
  if(!can('groupRemove'))hide.push('#Annuaire .ad-align-remove input');
  if(!can('accountDeparture')||!can('nestedGroups')||!can('adTeam'))hide.push('#Annuaire .ad-departure,#Annuaire .ad-departure-start,#Annuaire .ad-from-accountDeparture');
  if(!can('groupAdd')&&!can('groupRemove'))hide.push('#Annuaire .ad-membership,#Annuaire [data-op=groupLookup]');
  css.textContent=(hide.length?hide.join(',')+'{display:none!important}':'')+
   (can('motion')?'':'*,*::before,*::after,dialog::backdrop{animation:none!important;transition:none!important}');
  if(!can('motion'))document.getAnimations().forEach(a=>a.cancel());
  for(let i=recentPages.length-1;i>=0;i--)if(!can('recent')||!can(recentPages[i]))recentPages.splice(i,1);
  updateBack();
  for(const heading of $('nav').querySelectorAll('h2')){
   let visible=false;
   for(let b=heading.nextElementSibling;b?.dataset.go;b=b.nextElementSibling){
    const id=b.dataset.go,g=modeSet(id);
    b.hidden=g?!Object.keys(g.modes).some(can):!can(id);
    if(!b.hidden)visible=true
   }
   heading.hidden=!visible
  }
  $('pageModes').removeAttribute('data-home');
  if(!can('auto')&&$('autoRefresh').value!=='0'){
   $('autoRefresh').value='0';$('autoRefresh').dispatchEvent(new Event('change'))
  }
  window.dispatchEvent(new Event('wxFeaturesChanged'));
  if(items.size)restore();
  else update()
 }
 function deny(){
  notice('Fonction désactivée dans Configuration → Réglages et transferts → Fonctionnalités.','warn');return false
 }
 // Un geste qui en prépare un autre demande aussi la fonction de celui-ci.
 const also={adTimeline:['adDesk','adIndex'],adRetireDisable:['accountDisable'],adRetireUndo:['ouDelete'],adPlanDisable:['accountDisable'],
  adPlanExpiry:['accountExpiry'],adPlanForceChange:['accountForceChange'],adPlanEnable:['enableAccount'],adPlanUnlock:['unlockAccount']};
 function allow(action,params){
  if(action==='Detacher'){
   const vue={fiche:'Accueil',tableau:'Postes',journal:'operationJournal'}[params.kind];
   if(!can('secondWindow')||typeof vue!=='string'||!can(vue)||window.wxGarde?.masked())return deny()
  }
  if(action==='Demonstration'&&['demonstration','Postes','Lots','Annuaire'].some(k=>!can(k)))return deny();
  if(action==='Studio'&&!can(params.module))return deny();
  const op=params.form?.op||params.op;
  if(action==='Studio'&&params.module==='Terrain'){
   if(op==='figure'&&(!can('Supervision')||!can('slides')||!can('map')))return deny();
   if(op==='layer'&&params.form?.key==='worse'&&!can('siteHeat'))return deny()
  }
  if(action==='Copy'&&op==='updateBatch'&&(!can('Applications')||!can('fleetUpdate')))return deny();
  if(action==='Summaries'&&!(op==='days'&&params.days===0)&&(!can('Supervision')||!can('summaries')))return deny();
  if(action==='Studio'&&params.module==='Annuaire'){
   if(['adPlanEnable','adPlanUnlock','adPlanDisable','adPlanExpiry','adPlanForceChange','adResumeSeries','adReviewNext','adSkip','adSaveSeries'].includes(op)&&!can('adSelection')||['reviewRecord','undoRecord'].includes(op)&&!can('records'))return deny();
   if(op==='deskAuditCompare'&&(params.form?.manager||params.form?.what==='manager')&&!can('adCopyManagers'))return deny();
   if(op==='adAccountReview'&&!can('adHygiene'))return deny();
   if(op==='adHealthLive'&&!can('adHealth')||op==='adGroupUse'&&(!can('adDelegation')||!can('privileges')))return deny();
   if(['leafDelete','adRetireLeaf'].includes(op)&&(!can('leafDelete')||!can('adRetire')))return deny();
   if(['prepareRecycleRestore','recycleRestore'].includes(op)&&(!can('adRecycle')||!can('recycleRestore')))return deny();
   if(op==='arrivalGroups'&&(!can('groupAdd')||!can('adMembershipBatch')))return deny();
   if(/^align(?!Close)/.test(op)&&!can('nestedGroups')||(/^alignModel/.test(op)||op==='alignRead'&&params.form?.key==='model')&&!can('adDesk'))return deny();
   if(op==='alignPrepare'&&(!can('adMembershipBatch')||Object.keys(params.form||{}).some(k=>k.startsWith('a')&&!can('groupAdd')||k.startsWith('r')&&!can('groupRemove'))))return deny();
   if(/^adList(?!Close)/.test(op)&&(!can('adSelection')||/Book|Save|Recall|Forget/.test(op)&&!can('adDesk')))return deny();
   if(/^departure(?!Close)/.test(op)&&(!can('nestedGroups')||!can('adTeam'))||op==='departureDisable'&&!can('accountDisable')||op==='departureGroups'&&(!can('groupRemove')||!can('adMembershipBatch')))return deny();
   if(also[op]?.some(id=>!can(id))||op?.startsWith('adCheckpoint')&&['adDesk','adSeries'].some(id=>!can(id)))return deny();
   if(op?.startsWith('desk')&&op!=='deskCancel'&&!can('adDesk'))return deny();
   if(op?.startsWith('deskScope')){
    if(op==='deskScopeCensus'?!can('adCensus'):!can('adSummary'))return deny();
    if(op!=='deskScopeArchive'&&!can('adIndex'))return deny();
   }
   if(op?.startsWith('deskBundle')&&(!can('adMaintenance')||!can('adColumns')))return deny();
   // Le catalogue des champs techniques vient de la fiche rendue par Rust.
   if(!can('technicalEdit')){
    const names=[...document.querySelectorAll('#Annuaire option.ad-technical-edit')].map(o=>o.value);
    if(op==='prepareDirectoryEdit'&&names.includes(params.form?.field)||
     op==='directoryEdit'&&document.querySelector('#Annuaire .ad-technical-edit[data-op=directoryEdit]'))return deny()
   }
   if(op==='groupLookup'&&!can('groupAdd')&&!can('groupRemove'))return deny();
   // Historique et favoris partagent leurs commandes avec les lectures ordinaires.
   if(!can('ldapSearch')&&['historyItem','reopenSearch','refresh','saveSearch'].includes(op)){
    const marked=document.querySelectorAll('#Annuaire button[data-ldap="1"]');
    if([...marked].some(b=>b.dataset.op===op&&b.dataset.key===params.form?.key))return deny()
   }
  }
  if(action==='DirectoryAccount'&&!can('quickAccounts'))return deny();
  // Chronologie et plantages lisent les mêmes événements : l’une des deux suffit.
  if(action==='Crashes'&&!can('history')&&(!can('Toolbox')||!can('crashes')))return deny();
  if(action==='Api'&&op==='roles'&&!can('acl'))return deny();
  // Le tableau entier et la présentation partagent leur export, chacun avec sa case.
  const board=action==='ExportPresentation'&&String(params.format).startsWith('board'),key=board?'boardFiles':op?commands.get(action+'.'+op):commands.get(action);
  if(!can(key))return deny();
  for(const [id,names] of Object.entries(nativePages))if(!can(id)&&names.split(' ').includes(action))return deny();
  if(action==='Admin'){
   if(op==='Deploy'&&!can('deploy.'+params.operation)||op==='CampaignPrepare'&&!can('deploy.install'))return deny();
   if(!can('wads')&&/^(Wads|Imaging)/.test(op)||!can('acl')&&/^Permissions/.test(op)||!can('campaign')&&/^Campaign/.test(op))return deny()
  }
  return true
 }
 // Ctrl + K trouve un réglage par son nom et ouvre la liste dessus.
 function open(key){
  show('Reglages');
  if(!features.has(key))return;
  panel.open=true;build();filter.value=features.get(key).label;filter.oninput();
  // La page lit ses réglages en s’ouvrant : le curseur se pose quand elle répond de nouveau.
  const n=items.get(key),aim=()=>{if(page!=='Reglages')return;if(locked()||n.closest('[inert]'))setTimeout(aim,50);else{n.scrollIntoView({block:'center'});n.focus({preventScroll:true})}};queueMicrotask(aim)
 }
 const known=()=>Array.from(features,([key,f])=>({key,label:f.label,section:f.section,shipped:optional.includes(key),off:!chosen(key)}));
 window.wxFeatures={can,allow,deny,open,from,list:known,catalog,get size(){return features.size}};
 window.addEventListener('wxPrefs',({detail})=>{
  const change=detail||{},has=key=>Object.hasOwn(change,key);
  if(change.origin)origin.textContent=from(change.origin.disabled);
  if(has('disabled')||has('enabled'))apply(has('disabled')?change.disabled:[...disabled],has('enabled')?change.enabled:[...enabled])
 });
 // Avant les préférences de Rust, une fonction livrée éteinte n’apparaît pas.
 css.textContent=optional.map(key=>features.get(key)?.selectors).filter(Boolean).join(',')+'{display:none!important}';
 document.head.append(el('style','',`
 #wxFeatures{display:block;padding:13px 17px}
 #wxFeatures summary{display:flex;align-items:center;gap:10px;font-size:15px;cursor:pointer}
 #wxFeatures summary svg{color:var(--wx-accent)}
 #wxFeatures summary small{margin-left:auto;font-weight:500}
 #wxFeatures summary:after{content:'›';font-size:21px;line-height:1;color:var(--secondary)}
 #wxFeatures[open] summary:after{transform:rotate(90deg)}
 #wxFeatures>small{display:block;margin:10px 0}
 #wxFeatures .actions{position:sticky;top:0;padding:8px 0;z-index:2;background:var(--surface)}
 #wxFeatures input[type=search]{flex:1;min-width:min(100%,210px)}
 .wx-features{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,248px),1fr));gap:13px;align-items:start}
 .wx-group-switch{border:1px solid var(--line);border-radius:12px;padding:4px 11px 9px}
 #wxFeatures label{display:flex;padding:5px 0;gap:9px;font-size:13px}
 #wxFeatures label:first-child{font-weight:680;color:var(--wx-accent);padding-block:10px;margin-bottom:3px;border-bottom:1px solid var(--line)}
 #wxFeatures label:hover{color:var(--wx-accent)}
 #wxFeatures label small{display:block;color:var(--secondary);font-size:12px;font-weight:400}#wxFeatures label small:empty{display:none}#wxFeatures label small[data-off]{color:var(--wx-warn)}
 #wxFeatures [role=group]{flex-wrap:wrap;gap:7px;margin:10px 0}#wxFeatures>small:empty{display:none}
 #wxFeatures .wx-pending{border:1px solid var(--wx-accent);border-radius:12px;padding:10px 13px;margin:0 0 12px;display:grid;gap:4px}#wxFeatures .wx-pending[hidden]{display:none}
 #wxFeatures .wx-pending summary{font-size:13px;display:list-item}#wxFeatures .wx-pending summary:after{content:none}#wxFeatures .wx-pending p{margin:3px 0 6px 16px;font-size:12.5px;color:var(--secondary)}
 @media screen and (prefers-reduced-motion:no-preference){#wxFeatures[open] .wx-features{animation:wx-detail .18s var(--wx-ease)}}
 `))
})();
