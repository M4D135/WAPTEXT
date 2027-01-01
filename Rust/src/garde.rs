//! Interrupteur Lecture seule. Le refus est central. Il passe avant la
//! préparation, la confirmation et l’exécution.
//!
//! Ces listes disent ce qui reste possible. Tout le reste est refusé, y compris
//! une action ajoutée plus tard et oubliée ici. Les essais comparent ces listes
//! aux aiguillages du programme et à celles de la page.
//!
//! Règle de tri. Rien ne part vers le parc, l’annuaire, un poste ou le serveur,
//! et la configuration partagée ne change pas (fichier maître hors affichage,
//! menu WAPT, comptes enregistrés, connexion). Restent possibles les lectures,
//! les exports, les copies, les préférences d’affichage, le cahier local de
//! l’annuaire, les notes du technicien et l’ouverture ou la fermeture d’une session.
//! Une note, une étiquette ou un rappel s’écrit sur ce PC, jamais dans WAPT.
//!
//! La même liste sert au relevé périmé. Les lectures restent possibles, plus ce
//! qui ne part pas du relevé. Une action inconnue attend donc une relecture.
use crate::string;
use serde_json::Value;

pub(crate) const REFUSED: &str = "Lecture seule activée. Rien n’a été envoyé.";

const ACTIONS: &[&str] = &[
    // Fenêtre et session. Decision ne trouve plus rien à confirmer.
    "Init",
    "Stop",
    "Decision",
    "ReadOnly",
    "Mask",
    "ApiLogout",
    "SessionAccount",
    "TestAccount",
    // Affichage du technicien, même quand il est gardé dans le fichier portable.
    "SaveStyle",
    "SaveViews",
    "SavePins",
    "SaveSupervision",
    "BoardMemory",
    "ConsoleHistory",
    "LastView",
    // Carnet local : note, étiquette et rappel, puis registre des garanties.
    "Notes",
    "Warranties",
    "Solutions",
    // Lectures et calculs.
    "Convert",
    "Waves",
    "Link",
    // État de WAPTEXT et dossier du fichier maître refusé, sur ce PC seulement.
    "AppState",
    "OpenMaster",
    // Guide du dossier Aide, et version dont les nouveautés ont été lues.
    "OpenGuide",
    "NewsSeen",
    "SupervisionDemo",
    "Demonstration",
    "RefreshAdMetrics",
    "LiveHardware",
    "Detacher",
    "DirectoryCard",
    "DirectoryAccount",
    "KeptFleet",
    // Résumés, repères et notes de courbe : des nombres gardés sur ce PC.
    "Summaries",
    // Menu actuel, menu proposé et sauvegardes présentes. Rien n’est écrit.
    "PreviewMenu",
    "Fleet",
    "Names",
    "Network",
    "Ping",
    "Service",
    "Cache",
    "Journaux",
    "Diagnostic",
    "Services",
    "Sessions",
    "Trust",
    "Admins",
    "Policies",
    "Crashes",
    "LastStart",
    "SeriesStates",
    "SeriesSessions",
    "QuickCheck",
    "Protection",
    "Profiles",
    "PingBatch",
    "FindOU",
    "FindName",
    "Laps",
    "ResetLaps",
    "BitLocker",
    "BitLockerKey",
    // Presse-papiers et fichiers choisis par le technicien.
    "CopyLaps",
    "CopyBitLocker",
    "Paste",
    "Copy",
    "AtelierCopy",
    "ImportList",
    "ExportFleet",
    "SaveList",
    "AtelierSave",
    "ExportPresentation",
    "ExportTable",
    "Inspect",
];

// « apply » pose dans la fenêtre un relevé déjà lu en tâche de fond, « kept » celui
// que ce PC a gardé.
const API: &[&str] = &[
    "probe",
    "connect",
    "kept",
    "apply",
    "hosts",
    "catalog",
    "package",
    "host",
    "inventory",
    "tracking",
    "tasks",
    "reports",
    "report",
    "equipment",
    "agentUsers",
    "server",
    "software",
    "updates",
    "notes",
    "warranties",
    "wakeInfo",
    "extended",
    "fleetRead",
    "fleetSoftware",
    "fleetUpdates",
    "fleetUpdate",
    "fleetAudit",
    "depot",
    "packageCard",
    "fleetErrors",
    "fleetCauses",
    "serverCard",
    "myRights",
    "roles",
];

const ADMIN: &[&str] = &[
    "LogsRead",
    "LogsExport",
    "LogsFolder",
    // Données gardées sur ce PC. Les effacer protège, et rien ne part ailleurs.
    "LocalState",
    "LocalKeep",
    "LocalErase",
    "LocalPreview",
    "LocalClear",
    "CheckPersonal",
    "Certificate",
    "PersonalCertificate",
    "DiscoverTLS",
    // Un GET sans compte, sans cookie et sans enregistrement.
    "TestServer",
    "Capabilities",
    "Acl",
    "AclFile",
    "PermissionsList",
    "ImagingList",
    "ImagingDiscard",
    "WadsInspect",
    "WadsPrepare",
    // Simulation du panier. La préparation et l’envoi d’une étape sont refusés.
    "CampaignPreview",
    "CampaignRead",
    "CampaignClose",
    // Écarter un poste des lots ne concerne que cette session.
    "SetAside",
    // Garder, reprendre ou effacer une campagne sur ce PC. Décider et reprendre un échec sont refusés.
    "CampaignKeep",
    "CampaignRestore",
    "CampaignForget",
    // Relire l’issue d’envois déjà partis. Oublier leurs reçus est refusé.
    "SendsRead",
    // Fiche relue et enregistrée dans un fichier choisi. Son retrait est refusé.
    "HostCopy",
];

const CONSOLE: &[&str] = &[
    "help",
    "commands",
    "version",
    "pages",
    "open",
    "config",
    "waves.plan",
    "campaign.plan",
    "whoami",
    "clear",
    "fields",
    "selection.audit",
    "commands.log",
    "inventory.count",
    "inventory.summary",
    "workspace.sections",
    "hosts.count",
    "hosts.find",
    "hosts.show",
    "hosts.stats",
    "hosts.compare",
    "hosts.duplicates",
    "hosts.empty",
    "hosts.silent",
    "fields.empty",
    "hosts.filter",
    "sites.list",
    "sites.errors",
    "report",
    "list.convert",
];

// Opérations des écrans composés par Rust. « open » les redessine toutes.
const STUDIO: &[(&str, &[&str])] = &[
    ("Annuaire", ANNUAIRE),
    // Le plan de noms et d’unités reste local. Chaque envoi passe par
    // Renommer ou Déplacer, qui sont refusés.
    (
        "Interventions",
        &[
            "",
            "open",
            "prepareHost",
            "addHost",
            "setup",
            "review",
            "capacity",
            "series",
            "audit",
            "preview",
            "appendPreview",
            "plan",
            "undo",
            "drop",
            "dropConflicts",
            "correct",
            "clear",
            "filter",
            "unfilter",
            "previous",
            "next",
            "export",
            "focus",
        ],
    ),
    // « apply » lance ici une recherche dans le relevé.
    (
        "Analyse",
        &[
            "open",
            "focus",
            "export",
            "summary",
            "scope",
            "tab",
            "recipe",
            "field",
            "absent",
            "resetValue",
            "value",
            "findValue",
            "another",
            "apply",
            "clear",
            "pin",
            "forget",
            "reuse",
            "page",
        ],
    ),
    (
        "Operations",
        &[
            "open",
            "filter",
            "all",
            "pending",
            "reviewed",
            "reopen",
            "export",
            // Journal des interventions. Sa durée et son effacement sont refusés.
            "journalFamily",
            "journalExport",
            "cancelJournal",
        ],
    ),
    // Thème, volet, graphiques, filtres et widgets. Un profil importé ne
    // change pas la lecture seule.
    (
        "Reglages",
        &[
            "open", "cancel", "export", "import", "defaults", "preset", "apply",
        ],
    ),
    ("ClientWapt", &["open", "check", "auto", "pick", "dates"]),
    // Configuration, règles et lieux. Les aperçus et les exports restent
    // possibles, l’enregistrement est refusé.
    (
        "Pack",
        &[
            "open",
            "loadMap",
            "loadRules",
            "clearMap",
            "clearRules",
            "readUnits",
            "filesOnly",
            "compareMaster",
            "copyMaster",
            "undoMaster",
            "exportPortable",
            "preview",
            "save",
        ],
    ),
    ("Entreprise", &["open", "cancel", "auto", "preview"]),
    (
        "Lieux",
        &[
            "open",
            "googleMaps",
            "cancelPlaces",
            "exportPlaces",
            "importPlaces",
            "restorePlaces",
            "defaultPlaces",
            "linkPreprod",
            "dropPlaces",
            "mapPlaces",
            "mergePlaces",
            "copyPlace",
            "deletePlace",
            "editPlace",
            "unmapped",
        ],
    ),
    (
        "Terrain",
        &[
            "open",
            "filter",
            "all",
            "background",
            "wide",
            "layer",
            "out",
            "pan",
            "zoom",
            "site",
            "sheet",
            "figure",
            "focusUnplaced",
            "focusFlags",
            "focusCause",
            "focusService",
            "back",
            "focus",
            "lots",
            "lotsFlags",
            "step",
            "batch",
            "batchGo",
        ],
    ),
];

const ANNUAIRE: &[&str] = &[
    // Recherche, fiche et navigation.
    "open",
    "search",
    "observations",
    "comparison",
    "history",
    "archive",
    "clear",
    "tree",
    "treeToggle",
    "treePage",
    "treeFilter",
    "treeFold",
    "treeReveal",
    "branch",
    "pin",
    "ldapSearch",
    "ldapPreview",
    "list",
    "find",
    "findGroup",
    "findMember",
    "findManager",
    "openObject",
    "refresh",
    "historyItem",
    "archiveFilter",
    "archiveRow",
    "filter",
    "peek",
    "detail",
    "groups",
    "close",
    "saveList",
    "focus",
    "focusRow",
    "focusObservations",
    "observeFilter",
    "observePage",
    "observeDetach",
    "observed",
    "prefillUser",
    "prefillComputer",
    "noteOpen",
    // Retour à une fiche ou à la liste quittée.
    "adCardBack",
    "adCardList",
    // Lectures approfondies.
    "nestedGroups",
    "adTeam",
    "adGroupUse",
    "compareNested",
    "explainGroup",
    "adPolicy",
    "adPolicyCompare",
    "adUnitPolicy",
    "adUnitCompare",
    "adRecycle",
    "adRecycleRead",
    "adDelegation",
    "adFieldRead",
    "adHealth",
    "adHealthCompare",
    "adHealthLive",
    "lastLogons",
    "lockouts",
    "adChanges",
    "adHygiene",
    "adHygieneUnit",
    "adHygieneProbe",
    "adAccountReview",
    "adTimeline",
    "adGaps",
    "adGapsShow",
    "adGapsSource",
    "adGapsRead",
    "adGapsHosts",
    "adReport",
    "adTimingsClear",
    "adTimingsExport",
    // Le diagnostic de retrait lit. La suite, qui prépare le retrait, est refusée.
    "adRetireUnit",
    "adRetireAccount",
    "adRetireExport",
    // Fiches comparées et relevés gardés sur ce PC.
    "compareA",
    "compareB",
    "forgetA",
    "forgetB",
    "saveCard",
    "saveSearch",
    "records",
    "reviewRecord",
    "forgetRecord",
    "recordA",
    "recordB",
    "reopenSearch",
    "checkRecord",
    // Sélection et colonnes.
    "adPick",
    "adOnly",
    "adUnpick",
    "adSaveSelection",
    "adColumnsSave",
    "adColumnsLoad",
    "adColumnsUse",
    "adColumnsDelete",
    "adColumnsRestore",
    // Sorties d’un aperçu, d’une série ou d’un lot de liens déjà ouverts.
    "cancelEditPlan",
    "cancelGroupPlan",
    // Suite d’une arrivée : relire, exporter ou fermer. Créer et ajouter restent refusés.
    "arrivalCancel",
    "arrivalOpen",
    "arrivalReport",
    "arrivalClose",
    // Le diagnostic d’un départ lit. Désactiver et retirer restent refusés.
    "departureRead",
    "departureOpen",
    "departureReport",
    "departureClose",
    // Un alignement compare. Préparer ses ajouts et ses retraits reste refusé.
    "alignOpen",
    "alignPair",
    "alignRead",
    "alignReport",
    "alignClose",
    // Notes locales : modèle d’une unité, liste collée et sélections gardées.
    "alignModelKeep",
    "alignModelDrop",
    "adListRead",
    "adListReport",
    "adListClose",
    "adListBook",
    "adListSave",
    "adListRecall",
    "adListForget",
    "cancelGroup",
    "adSkip",
    "adStop",
    "adDismiss",
    "adSaveSeries",
    "adCheckpointReview",
    "adCheckpointForget",
    "adLinkBoard",
    "adLinkNext",
    "adLinkSkip",
    "adLinkExport",
    "adLinkClose",
    // Cahier local. Il ne peut pas armer une écriture dans l’annuaire.
    "desk",
    "deskCancel",
    "deskSave",
    "deskFilter",
    "deskItem",
    "deskRestore",
    "deskRestoreApply",
    "deskIndex",
    "deskLive",
    "deskAudit",
    "deskAuditCompare",
    "deskShareExport",
    "deskShareImport",
    "deskShareImportApply",
    "deskBundleExport",
    "deskBundleImport",
    "deskBundleApply",
    "deskBundleStop",
    "deskBundleFollow",
    "deskBundleCheck",
    "deskBundleFollowApply",
    "deskBundleSave",
    "deskCensusStart",
    "deskCensusResume",
    "deskCensusSkip",
    "deskCensusClear",
    "deskCensusClearApply",
    "deskCensusSave",
    "deskCensusSaveApply",
    "deskCensusSync",
    "deskCensusSyncApply",
    "deskCensusExport",
    "deskCensusExportSave",
    "deskCensusOpen",
    "deskCensusPlan",
    "deskCensusPlanApply",
    "deskCensusNext",
    "deskCensusStop",
    "deskCensusStopApply",
    "deskBase",
    "deskBaseAuto",
    "deskApplyBase",
    "deskScopeArchive",
    "deskScopeCopy",
    "deskScopeCensus",
    "deskScopeRead",
    "deskScopeApply",
    "deskQueue",
    "deskSkip",
    "deskCollect",
    "deskRetry",
    "deskCampaign",
    "deskRefreshStale",
    "deskCampaignSwitch",
    "deskCampaignRemove",
    "deskCampaignRemoveApply",
    "deskCampaignName",
    "deskCampaignPage",
    "deskLibrary",
    "deskTemplate",
    "deskUse",
    "deskTemplateApply",
    "deskTemplateRestore",
    "deskSupervision",
    "deskWidgetCreate",
    "deskWidgetApply",
    "deskWidgetRefresh",
    "deskWidgetRefreshAll",
    "deskWidgetDelete",
    "deskWidgetDeleteApply",
    "deskWidgetOpen",
    "deskWidgetExport",
    "deskProbes",
    "deskProbeCreate",
    "deskProbePreset",
    "deskProbeApply",
    "deskProbeRun",
    "deskProbeRunAll",
    "deskProbeDelete",
    "deskProbeDeleteApply",
    "deskProbeExport",
    "deskTicket",
    "deskPin",
    "deskNote",
    "deskProcedures",
    "deskProcedureTemplate",
    "deskProcedureApply",
    "deskProcedureRestore",
    "deskProcedureUse",
    "deskProcedureFocus",
    "deskProcedureStep",
    "deskProcedureNote",
    "deskProcedureBefore",
    "deskProcedureAfter",
    "deskProcedureFinish",
    "deskAssignments",
    "deskAssign",
    "deskImport",
    "deskImportApply",
    "deskUndo",
    "deskCandidates",
    "deskUnassign",
    "deskLinksOpen",
    "deskLinksExport",
    "deskLinksSave",
    "deskSettings",
    "deskPolicy",
    "deskPurge",
    "deskPurgeApply",
    "deskBackupList",
    "deskBackupSettings",
    "deskBackupSettingsApply",
    "deskBackupCreate",
    "deskBackupCreateApply",
    "deskBackupRestore",
    "deskBackupTrim",
    "deskBackupTrimApply",
    "deskBackupRestoreApply",
    "deskMigration",
    "deskMigrationToggle",
    "deskMigrationPreview",
    "deskMigrationApply",
    "deskMigrationRestore",
    "deskMigrationRestoreApply",
];

/// Vrai si la demande peut passer quand aucune écriture n’est admise.
pub(crate) fn permitted(v: &Value) -> bool {
    let op = string(&v["op"]);
    match string(&v["action"]) {
        "Api" => API.contains(&op),
        "Admin" => ADMIN.contains(&op),
        "Studio" => {
            let (module, op) = (string(&v["module"]), string(&v["form"]["op"]));
            // Ouvrir dans l’Explorateur le dossier du dernier export vérifié.
            STUDIO.iter().any(|(name, _)| *name == module) && op == "revealExport"
                || STUDIO
                    .iter()
                    .any(|(name, ops)| *name == module && ops.contains(&op))
        }
        "RepairHost" => v["mode"] == "simulation",
        "Console" => console(string(&v["line"])),
        // Changer de compte actif prépare des lectures. L’affecter à un usage ou
        // au prochain lancement modifie le carnet de comptes.
        "UseAccount" => {
            v.get("scope").is_none() && v.get("makeDefault").is_none_or(|flag| *flag == false)
        }
        action => ACTIONS.contains(&action),
    }
}

// Écritures qui ne partent pas du relevé WAPT. L’annuaire relit chaque objet avant
// d’agir, les paquets se choisissent dans une boîte Windows et le reste est local.
const AUTONOMES: &[&str] = &[
    "Share",
    "OpenCache",
    "OpenLogs",
    "CreateHours",
    "BuildWapt",
    "SignWapt",
    "UploadWapt",
    "ApplyMenu",
    "RestoreMenu",
    "SaveAccount",
    "DeleteAccount",
    "UseAccount",
];
const MODULES_AUTONOMES: &[&str] = &[
    "Annuaire",
    "Pack",
    "Entreprise",
    "Lieux",
    "Operations",
    "Reglages",
];
// Permises en lecture seule, car rien ne part. Leur seule suite est pourtant une
// écriture sur les postes du relevé.
const PREPARATIONS: &[&str] = &["Waves", "RepairHost"];
const PREPARATIONS_ADMIN: &[&str] = &["WadsPrepare", "CampaignPreview", "CampaignRead", "CampaignRestore"];
const PREPARATIONS_NOMS: &[&str] = &[
    "prepareHost",
    "addHost",
    "preview",
    "appendPreview",
    "plan",
    "series",
    "correct",
];

/// Vrai si la demande reste possible quand le relevé affiché est périmé.
pub(crate) fn sans_releve(v: &Value) -> bool {
    let (action, op) = (string(&v["action"]), string(&v["op"]));
    let (module, form) = (string(&v["module"]), string(&v["form"]["op"]));
    if AUTONOMES.contains(&action)
        || action == "Studio" && MODULES_AUTONOMES.contains(&module)
        || action == "Admin" && op == "SetupTLS"
    {
        return true;
    }
    let prepare = PREPARATIONS.contains(&action)
        || action == "Admin" && PREPARATIONS_ADMIN.contains(&op)
        || action == "Studio" && module == "Interventions" && PREPARATIONS_NOMS.contains(&form)
        || action == "Console" && appelle(string(&v["line"]), "waves.plan");
    permitted(v) && !prepare
}
/// Vrai si la ligne de la console contient cette commande, seule ou dans une suite.
fn appelle(line: &str, name: &str) -> bool {
    crate::command_lang::parse(line)
        .is_ok_and(|calls| calls.iter().any(|c| c.name.eq_ignore_ascii_case(name)))
}

/// Même liste pour la console de la fenêtre et pour la ligne de commande. Une
/// saisie illisible passe. L’interpréteur la refuse ensuite sans l’exécuter.
fn console(line: &str) -> bool {
    crate::command_lang::parse(line)
        .map_or(true, |calls| calls.iter().all(|c| command(&c.name)))
}
pub(crate) fn command(name: &str) -> bool {
    reads(name, crate::commands::known(name))
}
// Un nom inconnu passe aussi, pour être refusé par son nom.
fn reads(name: &str, known: bool) -> bool {
    !known || CONSOLE.iter().any(|n| n.eq_ignore_ascii_case(name))
}
#[cfg(test)]
pub(crate) mod tests;
