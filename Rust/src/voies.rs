//! Voie de chaque demande de la page. Rust décide : une lecture connue part en
//! tâche de fond, tout le reste passe seul et dans l’ordre par le contrôleur.
//! `Rust/interface/voies.json` porte les mêmes listes pour la page.
use crate::string;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Voie {
    /// Lecture du serveur WAPT.
    Wapt,
    /// Lecture d’annuaire. Elle emprunte l’état de l’écran Annuaire.
    Annuaire,
    /// Contrôle d’un poste, avec une copie en lecture du compte actif.
    Poste,
    /// Écriture, confirmation, session, compte, réglage ou boîte de fichiers.
    Exclusive,
}
/// Opérations de l’action `Api`. « notes » et « warranties » relisent le carnet de ce PC, sans interroger le serveur.
pub(crate) const WAPT: &[&str] = &[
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
    "wakeInfo",
    "extended",
    "warranties",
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
/// Actions qui lisent un poste, sa fiche d’annuaire ou un compte.
pub(crate) const POSTE: &[&str] = &[
    "Network",
    "Ping",
    "Fleet",
    "Service",
    "Cache",
    "Journaux",
    "Diagnostic",
    "LiveHardware",
    "DirectoryCard",
    "DirectoryAccount",
    // Relevé de la veille, gardé sur ce PC. Le relire peut durer.
    "KeptFleet",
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
    // Résumés par jour, gardés sur ce PC. Rien ne part ailleurs.
    "Summaries",
    "AppState",
];
/// Écritures de l’annuaire. Chacune ouvre une confirmation.
pub(crate) const CONFIRMATIONS: &[&str] = &[
    "accountEnable",
    "accountUnlock",
    "groupAdd",
    "groupRemove",
    "userMove",
    "groupMove",
    "accountHarden",
    "accountEnforceExpiry",
    "directoryEdit",
    "accountDisable",
    "accountExpiry",
    "accountForceChange",
    "ouCreate",
    "ouDelete",
    "leafDelete",
    "recycleRestore",
    "groupCreate",
    "accountCreate",
    "groupDelete",
    "passwordChange",
    "passwordReset",
];
/// Commandes de l’annuaire qui ouvrent une boîte de fichiers ou l’Explorateur.
pub(crate) const FICHIERS: &[&str] = &[
    "adTimingsExport",
    "saveList",
    "adLinkExport",
    "arrivalReport",
    "departureReport",
    "alignReport",
    "adListReport",
    "adRetireExport",
    "adSaveSelection",
    "adSaveSeries",
    "adReport",
    "deskLinksSave",
    "deskLinksOpen",
    "deskBundleSave",
    "deskBundleImport",
    "deskBundleFollow",
    "deskCensusOpen",
    "deskCensusExportSave",
    "deskWidgetExport",
    "deskProbeExport",
    "revealExport",
];

pub(crate) fn voie(v: &Value) -> Voie {
    match string(&v["action"]) {
        "Api" if WAPT.contains(&string(&v["op"])) => Voie::Wapt,
        "RefreshAdMetrics" => Voie::Annuaire,
        "Studio" if v["module"] == "Annuaire" => {
            let op = string(&v["form"]["op"]);
            if CONFIRMATIONS.contains(&op) || FICHIERS.contains(&op) {
                Voie::Exclusive
            } else {
                Voie::Annuaire
            }
        }
        action if POSTE.contains(&action) => Voie::Poste,
        _ => Voie::Exclusive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn la_page_et_rust_tiennent_les_memes_voies() {
        let page: Value = serde_json::from_str(include_str!("../interface/voies.json")).unwrap();
        assert_eq!(
            page,
            json!({"wapt":WAPT,"poste":POSTE,
                "annuaire":{"actions":["RefreshAdMetrics"],"confirmations":CONFIRMATIONS,"fichiers":FICHIERS}})
        );
    }
    /// La page embarque sa propre copie des listes, comparée ici mot à mot.
    #[test]
    fn la_page_range_ses_demandes_comme_rust() {
        let page = include_str!("../interface/index.html");
        assert!(page.contains("function laneOf("));
        let apres = |texte: &'static str, debut: &str, fin: char| {
            let (_, suite) = texte.split_once(debut).unwrap_or_else(|| panic!("{debut} absent"));
            suite.split_once(fin).expect("fin de liste").0
        };
        let (_, voies) = page.split_once("const lanes={").expect("voies de la page");
        for (nom, liste) in [("wapt:'", WAPT), ("poste:'", POSTE), ("fichiers:'", FICHIERS)] {
            assert_eq!(apres(voies, nom, '\'').split(' ').collect::<Vec<_>>(), liste, "{nom}");
        }
        assert_eq!(apres(voies, "actions:[", ']'), "'RefreshAdMetrics'");
        assert_eq!(apres(voies, "confirmations:[", ']'), "...adChanges");
        let mut ecritures = vec![];
        for nom in ["typedDirectoryActions=new Set([", "adChanges=new Set(["] {
            ecritures.extend(apres(page, nom, ']').split('\'').skip(1).step_by(2));
        }
        ecritures.sort();
        let mut attendues = CONFIRMATIONS.to_vec();
        attendues.sort();
        assert_eq!(ecritures, attendues);
    }
    #[test]
    fn seule_une_lecture_connue_quitte_le_controleur() {
        let api = |op: &str| voie(&json!({"action":"Api","op":op}));
        assert!(WAPT.iter().all(|op| api(op) == Voie::Wapt));
        // Le relevé préparé, la connexion et une opération inconnue restent exclusifs.
        for op in ["connect", "probe", "kept", "apply", "inconnue", ""] {
            assert_eq!(api(op), Voie::Exclusive, "{op}");
        }
        assert!(POSTE.iter().all(|a| voie(&json!({"action":a})) == Voie::Poste));
        for action in [
            "Init", "Demonstration", "Detacher", "Decision", "ApiLogout", "Admin", "UseAccount", "SaveAccount", "Laps", "BitLocker", "BitLockerKey", "CopyBitLocker",
            "CopyLaps", "FindOU", "Move", "Rename", "Restart", "StartService", "RestartService",
            "SaveStyle", "LastView", "OpenLogs", "OpenCache", "Share", "Console", "ExportFleet", "Autre",
            "RemoteDesktop", "PurgeCache",
        ] {
            assert_eq!(voie(&json!({"action":action})), Voie::Exclusive, "{action}");
        }
        let annuaire = |op: &str| voie(&json!({"action":"Studio","module":"Annuaire","form":{"op":op}}));
        for op in ["open", "list", "detail", "ldapSearch", "prepareOuCreate"] {
            assert_eq!(annuaire(op), Voie::Annuaire, "{op}");
        }
        // Une espace en trop ne fait pas passer une écriture pour une lecture.
        for op in CONFIRMATIONS.iter().chain(FICHIERS) {
            assert_eq!(annuaire(op), Voie::Exclusive, "{op}");
            assert_eq!(annuaire(&format!(" {op} ")), Voie::Exclusive, "{op}");
        }
        for module in ["Reglages", "Lieux", "Terrain", " Annuaire"] {
            let v = json!({"action":"Studio","module":module,"form":{"op":"open"}});
            assert_eq!(voie(&v), Voie::Exclusive, "{module}");
        }
    }
    /// Le suivi des opérations note ce qui passe par le contrôleur. Aucune lecture
    /// en tâche de fond ne devait donc y laisser un reçu.
    #[test]
    fn aucune_lecture_de_fond_n_attendait_un_recu() {
        let ecran = |op: &&str| json!({"action":"Studio","module":"Annuaire","form":{"op":op}});
        let mut carnet = crate::studio::Studio::default().book;
        let lectures = WAPT.iter().map(|op| json!({"action":"Api","op":op}));
        let lectures = lectures.chain(POSTE.iter().map(|a| json!({"action":a})));
        for v in lectures.chain([json!({"action":"RefreshAdMetrics"}), ecran(&"list")]) {
            assert!(voie(&v) != Voie::Exclusive && carnet.begin(&v).is_none(), "{v}");
        }
        for v in CONFIRMATIONS.iter().map(ecran) {
            assert!(voie(&v) == Voie::Exclusive && carnet.begin(&v).is_some(), "{v}");
        }
    }
    /// Une faute de frappe ici enverrait une boîte de fichiers en tâche de fond.
    #[test]
    fn chaque_commande_citee_existe() {
        for action in POSTE.iter().chain(&["RefreshAdMetrics"]) {
            let texte = json!({"action":action}).to_string();
            assert!(matches!(crate::route(&texte), crate::Route::Native(_)), "{action}");
        }
        for op in WAPT {
            let texte = json!({"action":"Api","op":op,"arg":"12"}).to_string();
            assert!(matches!(crate::route(&texte), crate::Route::Native(_)), "{op}");
        }
        let mut sources = String::new();
        let mut dossiers = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(dossier) = dossiers.pop() {
            for entree in std::fs::read_dir(dossier).unwrap() {
                let chemin = entree.unwrap().path();
                if chemin.is_dir() {
                    dossiers.push(chemin);
                } else if !chemin.ends_with("voies.rs") && chemin.extension().is_some_and(|e| e == "rs") {
                    sources += &std::fs::read_to_string(chemin).unwrap();
                }
            }
        }
        for op in CONFIRMATIONS.iter().chain(FICHIERS) {
            assert!(sources.contains(&format!("\"{op}\"")), "{op}");
        }
    }
}
