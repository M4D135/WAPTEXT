#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
// WAPTEXT • Hôte WebView2 et contrôleur. Aucun serveur HTTP local.
#[cfg(any(windows, test))]
mod carnet;
#[cfg(any(windows, test))]
mod tableaux;
mod clock;
#[cfg(any(windows, test))]
mod coffre;
mod command_lang;
mod commands;
mod terminal;
pub use terminal::run_cli;
mod acl;
pub mod aide;
#[cfg(any(windows, test))]
mod admin;
#[cfg(any(windows, test))]
mod controller;
mod depot;
mod deploy;
mod desktop;
mod diagnostics;
mod directory;
mod domenia;
mod effects;
mod enterprise;
#[cfg(any(windows, test))]
mod etat;
mod feuille;
mod formats;
mod garde;
mod gestures;
mod http;
mod imaging;
mod insights;
mod lien;
mod lectures;
#[cfg(any(windows, test))]
mod local;
mod liste;
mod master;
mod menu;
mod native;
mod ops;
mod passage;
mod permissions;
mod pesto_work;
mod prefs;
#[cfg(any(windows, test))]
mod presentation_export;
mod profile;
mod queries;
#[cfg(any(windows, test))]
mod releves;
#[cfg(any(windows, test))]
mod resumes;
mod repair;
#[cfg(any(windows, test))]
mod reprise;
mod schedule;
mod selection;
mod settings;
mod sites;
mod studio;
mod taskbar;
mod transport;
#[cfg(any(windows, test))]
mod voies;
mod wads;
mod waves;
#[cfg(any(windows, test))]
mod ecrans;
#[cfg(windows)]
mod window;
mod workshop;
#[cfg(any(windows, test))]
mod zoom;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

const END: &str = "##CLOSE##";
const TOOLS: &[&str] = &[
    "Console",
    "Annuaire",
    "Interventions",
    "Operations",
    "Terrain",
    "Lieux",
    "Entreprise",
    "ClientWapt",
    "Pack",
    "Reglages",
    "Analyse",
    "Applications",
    "Lots",
    "deploiement",
    "wads",
    "acl",
    "Parc",
    "Supervision",
    "Postes",
    "Traiter",
    "Garanties",
    "Serveur",
    "Depot",
    "Requetes",
    "Accueil",
    "Remplacement",
    "Ping",
    "Partage",
    "Liste",
    "Ou",
    "Renommer",
    "Laps",
    "Reboot",
    "Suivi",
    "Compte",
    "Inventaire",
    "Cache",
    "Journaux",
    "Service",
    "Menu",
    "Toolbox",
];
#[derive(Debug, Default)]
struct Launch {
    page: String,
    computer: String,
    dns: String,
    ip: String,
    test: bool,
    /// Lien reçu d’un collègue, lu par la page une fois ouverte.
    link: String,
}
fn parse(mut args: impl Iterator<Item = String>) -> Result<Launch, String> {
    let mut out = Launch {
        page: "Parc".to_owned(),
        ..Default::default()
    };
    while let Some(key) = args.next() {
        if key == "--verifier" {
            out.test = true;
            continue;
        }
        // Tout ce qui suit est le lien. Une faute s’explique dans la fenêtre ouverte.
        if key == "--open" {
            out.link = args.collect::<Vec<_>>().join(" ");
            if out.link.len() > lien::LIMIT {
                return Err("Lien trop long. Copiez-le de nouveau depuis WAPTEXT.".into());
            }
            break;
        }
        let val = args.next().ok_or("Valeur de démarrage manquante.")?;
        if (val.is_empty() && key == "--outil")
            || val.starts_with('-')
            || val.len() > 512
            || val.chars().any(|c| c.is_control() || c == '"')
        {
            return Err("Valeur de démarrage incorrecte.".into());
        }
        match key.as_str() {
            "--outil" if TOOLS.contains(&val.as_str()) => out.page = val,
            "--poste" => out.computer = val,
            "--dns" => out.dns = val,
            "--ip" => out.ip = val,
            _ => return Err("Option ou outil inconnu.".into()),
        }
    }
    Ok(out)
}

#[derive(Default)]
struct Inventory {
    owner: Option<(String, String)>,
    previous: HashMap<String, Option<(String, String)>>,
    count: usize,
    insights: insights::Stats,
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}
impl Inventory {
    // Écart entre deux lectures du même périmètre, en mémoire uniquement.
    fn process(&mut self, data: &mut Value) {
        let Some(hosts) = data["hosts"].as_array() else {
            return;
        };
        let identity = (
            string(&data["server"]).to_owned(),
            string(&data["user"]).to_owned(),
        );
        let count = hosts.len();
        let same = self.owner.as_ref() == Some(&identity);
        let mut current = HashMap::with_capacity(count);
        let mut states = BTreeMap::new();
        let mut duplicate = 0;
        let mut missing = 0;
        let mut invalid = 0;
        let mut no_version = 0;
        for h in hosts {
            let raw = string(&h["uuid"]);
            let uid = queries::identity::key(raw);
            let issue = h["uuidIssue"].as_str().or_else(|| queries::identity::issue(raw));
            let version = string(&h["version"]);
            let state = string(&h["status"]).to_ascii_uppercase();
            *states.entry(state.clone()).or_insert(0usize) += 1;
            if version.is_empty() {
                no_version += 1
            }
            if issue == Some("missing") {
                missing += 1;
                continue;
            }
            if issue == Some("invalid") {
                invalid += 1;
                if uid.is_empty() {
                    continue;
                }
            }
            current.entry(uid).and_modify(|previous| {
                *previous = None;
                duplicate += 1;
            }).or_insert_with(|| issue.is_none().then(|| (state, version.to_owned())));
        }
        let mut added = 0;
        let mut removed = 0;
        let mut changed = 0;
        if same {
            for (id, new) in &current {
                let Some(new) = new else { continue };
                match self.previous.get(id) {
                    None => added += 1,
                    Some(Some(old)) if new != old => changed += 1,
                    _ => (),
                }
            }
            removed = self
                .previous
                .iter()
                .filter(|(k, old)| old.is_some() && !current.contains_key(*k))
                .count();
        }
        data["delta"] = json!({"initial":!same,"previous":if same {self.count}else{0},"added":added,"removed":removed,
            "changed":changed,"duplicate":duplicate,"missing":missing,"invalid":invalid,"unversioned":no_version,"states":states});
        let mut warnings = vec![string(&data["warning"]).to_owned()];
        if same && self.count >= 10 && count * 4 < self.count * 3 {
            warnings.push(format!("Périmètre réduit de {} à {} fiches. Contrôlez les droits, les filtres et la réponse du serveur avant toute conclusion.",self.count,count));
        }
        if let Some(other) = data["warningWithoutUuid"].as_str() {
            data["warningWithoutUuid"] = json!(format!("{} {}",other,warnings[1..].join(" ")).trim());
        }
        data["warning"] = Value::String(warnings.join(" ").trim().to_owned());
        self.owner = Some(identity);
        self.previous = current;
        self.count = count;
        self.insights.observe(data);
    }
}

enum Route {
    Local(String),
    Native(Value),
    Close,
}
fn reject(action: &str, message: &str) -> Route {
    Route::Local(json!({"action":action,"ok":false,"error":message}).to_string())
}
fn route(raw: &str) -> Route {
    if raw == END {
        return Route::Close;
    }
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return reject("Invalid", "Message local illisible.");
    };
    let op = v["action"].as_str().unwrap_or("");
    match op {
        "Convert" => {
            return match liste::convert(&v) {
                Ok(data) => {
                    Route::Local(json!({"action":"Convert","ok":true,"data":data}).to_string())
                }
                Err(e) => reject("Convert", &e),
            }
        }
        "Api" => match string(&v["op"]) {
            "probe" | "connect" | "kept" | "hosts" | "apply" | "catalog" | "package" | "host" | "inventory"
            | "tracking" | "tasks" | "reports" | "equipment" | "agentUsers" | "server"
            | "software" | "updates" | "notes" | "warranties" | "wakeInfo" | "extended" | "fleetRead" | "fleetSoftware"
            | "fleetUpdates" | "fleetUpdate" | "fleetAudit" | "depot" | "packageCard" | "fleetErrors"
            | "fleetCauses" | "serverCard" | "myRights" | "roles" => (),
            "report" => {
                let arg = string(&v["arg"]);
                if arg.is_empty()
                    || arg.starts_with('0')
                    || arg.len() > 9
                    || !arg.bytes().all(|c| c.is_ascii_digit())
                {
                    return reject(op, "Numéro de rapport WAPT incorrect.");
                }
            }
            _ => return reject(op, "Requête WAPT inconnue."),
        },
        "RepairHost" => {
            if v["mode"] != "simulation"
                || !matches!(v["op"].as_str(), Some("read" | "detach" | "restore"))
            {
                return reject(op, "Seule la simulation de dépendances est disponible.");
            }
        }
        "Notes" if !matches!(v["op"].as_str(), Some("set" | "remove")) => {
            return reject(op, "Demande inconnue pour une note.")
        }
        "Warranties" if !matches!(v["op"].as_str(), Some("set" | "remove" | "preview" | "apply")) => {
            return reject(op, "Demande inconnue pour une garantie.")
        }
        "Solutions" if !matches!(v["op"].as_str(), Some("read" | "set" | "remove")) => {
            return reject(op, "Demande inconnue pour une solution.")
        }
        "Notes" | "Warranties" | "Solutions" | "ExportTable" | "CreateHours" | "LiveHardware" | "Waves" | "Console" | "ConsoleHistory" | "Admin" | "Stop" | "Init"
        | "SupervisionDemo" | "Demonstration" | "RefreshAdMetrics" | "SaveSupervision" | "ExportPresentation" | "BoardMemory"
        | "SaveViews" | "SaveStyle" | "SavePins" | "ApiLogout" | "BuildWapt" | "SignWapt"
        | "UploadWapt" | "Paste" | "Copy" | "AtelierCopy" | "ImportList" | "ExportFleet"
        | "SaveList" | "AtelierSave" | "Inspect" | "UseAccount" | "DeleteAccount"
        | "TestAccount" | "SaveAccount" | "SessionAccount" | "PreviewMenu" | "ApplyMenu" | "RestoreMenu"
        | "CopyLaps" | "Fleet" | "Names" | "Network" | "Ping" | "Service" | "StartService"
        | "RestartService" | "Cache" | "Journaux" | "OpenLogs" | "OpenCache" | "Share" | "Laps"
        | "FindOU" | "Move" | "FindName" | "Rename" | "Restart" | "Diagnostic" | "Decision"
        | "ResetLaps" | "Detacher" | "BitLocker" | "BitLockerKey" | "CopyBitLocker" | "DirectoryCard" | "DirectoryAccount" | "KeptFleet" | "Summaries" | "LastView" | "Link" | "Studio"
        | "ReadOnly" | "Mask" | "Services" | "ChangeService"
        | "Sessions" | "SessionMessage" | "CloseSession" | "PlanRestart" | "CancelRestart"
        | "Trust" | "Admins" | "Policies" | "RefreshPolicies" | "Crashes" | "LastStart"
        | "SeriesStates" | "SeriesRestart" | "SeriesSessions" | "QuickCheck"
        | "Protection" | "Profiles" | "PingBatch" | "RemoteDesktop" | "PurgeCache"
        | "AppState" | "OpenMaster" | "OpenGuide" | "NewsSeen" => (),
        _ => return reject(op, "Action indisponible."),
    }
    Route::Native(v)
}
/// Un message de la page, du routage à la réponse, sans passer par le répartiteur.
/// Les essais du contrôleur seul entrent ici. None demande la fermeture.
#[cfg(test)]
fn answer(
    raw: String,
    state: &mut controller::Controller<'_>,
    view: &std::sync::mpsc::Sender<String>,
    active: &std::sync::atomic::AtomicU8,
) -> Option<String> {
    let mut raw = zeroize::Zeroizing::new(raw);
    let route = route(&raw);
    zeroize::Zeroize::zeroize(&mut *raw);
    match route {
        Route::Close => None,
        Route::Native(v) => Some(state.handle(v, view, active)),
        Route::Local(s) => Some(s),
    }
}
/// Une demande d’arrêt n’attend pas son tour derrière l’opération en cours. Avec
/// un numéro, elle ne vise que cette demande. Sans numéro, l’opération exclusive.
#[cfg(any(windows, test))]
fn stops(raw: &str, arrets: &controller::Arrets) -> bool {
    if raw == END {
        arrets.tout();
        return false;
    }
    if raw.len() >= 4096 {
        return false;
    }
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    let rid = controller::numero(&v);
    // Un numéro illisible ne vise personne, surtout pas une écriture en cours.
    if v["action"] == "Stop" && (rid.is_some() || v["rid"].is_null()) {
        arrets.demander(rid);
    }
    v["action"] == "Stop"
}

#[cfg(windows)]
fn app() -> Result<(), String> {
    use controller::{Arrets, Evenement, Moteur};
    use std::{
        sync::{mpsc, Arc},
        thread,
    };
    // Aucun ciblage ni mode de vérification ne se combine avec la liaison.
    let liaison = std::env::args_os().skip(1).eq([std::ffi::OsString::from("--relais-stdio-v1")]);
    let args = if liaison {
        if !controller::relais::consent() {
            return Ok(());
        }
        parse(std::iter::empty())?
    } else {
        parse(std::env::args().skip(1))?
    };
    let path = std::env::current_exe().map_err(|_| "Exécutable introuvable.")?;
    let root = path.parent().ok_or("Dossier d’installation introuvable.")?;
    if !root.join("Web/index.html").is_file() {
        return Err("Interface WAPTEXT introuvable.".into());
    }
    let (pilotage,navigation) = if liaison && controller::relais::pilotage() {
        let (pilotage,navigation)=controller::relais::navigation::paire();
        (Some(pilotage),Some(navigation))
    } else {(None,None)};
    let (to_view, from_engine) = mpsc::channel::<String>();
    if args.test {
        return window::run(root, window::Mode::Verification, None, None, |_| {}, from_engine);
    }
    let (tx, rx) = mpsc::channel::<Evenement>();
    let home = root.to_path_buf();
    let arrets = Arc::new(Arrets::default());
    let (registre, retour) = (arrets.clone(), tx.clone());
    let seconde = controller::seconde::Lien::default();
    let partage = seconde.clone();
    controller::garder_les_paniques();
    let writer = thread::Builder::new()
        .name(controller::FIL.into())
        .spawn(move || {
            let mut console = controller::Controller::new(&home, args);
            console.seconde = partage;
            let mut moteur = Moteur::new(console, registre, to_view, retour);
            if liaison {
                moteur.lier(pilotage);
            }
            moteur.tourner(&rx)
        })
        .map_err(|_| "Démarrage du contrôleur Windows impossible.")?;
    let incoming = tx.clone();
    let registre = arrets.clone();
    let result = window::run(
        root,
        window::Mode::Console,
        Some(&seconde),
        navigation,
        move |s| {
            // Le contrôleur est prévenu, pour répondre si la demande attendait.
            let suite = if stops(&s, &registre) {
                Evenement::Reveil
            } else {
                Evenement::Message(s)
            };
            let _ = incoming.send(suite);
        },
        from_engine,
    );
    if result.is_err() {
        arrets.tout();
        let _ = tx.send(Evenement::Message(END.to_owned()));
    }
    drop(tx);
    let exercice = writer
        .join()
        .map_err(|_| "Interruption du contrôleur natif.")?;
    result?;
    // L’ancienne fenêtre est détruite, le contrôleur et sa session ont terminé.
    // Une page neuve ne reçoit ni les réponses ni le canal de la console.
    if let Some(options) = exercice {
        let (vue, messages) = mpsc::channel();
        window::run(root, window::Mode::Demonstration, None, None, options.pont(vue), messages)?;
    }
    Ok(())
}
#[cfg(windows)]
pub fn run_gui() {
    if let Err(message) = app() {
        // La sonde de recette doit pouvoir terminer sur un bureau non interactif.
        if std::env::args().skip(1).any(|s| s == "--verifier") {
            eprintln!("{message}");
            std::process::exit(if message.contains("40 secondes") {
                124
            } else if message.contains("WebView2 indisponible") {
                3
            } else {
                1
            });
        }
        use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::*};
        unsafe {
            let _ = MessageBoxW(
                None,
                &HSTRING::from(message.as_str()),
                &HSTRING::from("WAPTEXT"),
                MB_ICONERROR,
            );
        }
        std::process::exit(1)
    }
}
#[cfg(not(windows))]
pub fn run_gui() {
    eprintln!("WAPTEXT requiert Windows x64 et Edge WebView2.");
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Un écran retiré de la page ne reste ni dans `pages`, ni dans `open`, ni au lancement.
    #[test]
    fn chaque_ecran_annonce_existe_dans_la_page() {
        let html = include_str!("../interface/index.html");
        let from = html.find("const pages={").expect("liste des écrans");
        let list = &html[from..from + html[from..].find("\n};").expect("fin de la liste")];
        let mut screens: Vec<&str> = list
            .lines()
            .filter_map(|line| line.trim_start().split_once(":[").map(|(id, _)| id))
            .collect();
        // Deux noms gardés pour le menu WAPT et l’import : un mode de Redémarrage et un volet de Postes.
        screens.extend(["Suivi", "Liste"]);
        screens.sort_unstable();
        let mut tools = TOOLS.to_vec();
        tools.sort_unstable();
        assert_eq!(tools, screens);
    }
    #[test]
    fn launcher() {
        assert_eq!(
            parse(vec!["--outil".into(), "Postes".into()].into_iter())
                .unwrap()
                .page,
            "Postes"
        );
        assert!(parse(
            vec![
                "--poste".into(),
                "PC-DEMO".into(),
                "--dns".into(),
                "".into(),
                "--ip".into(),
                "".into()
            ]
            .into_iter()
        )
        .is_ok());
        assert!(parse(vec!["--outil".into(), "inconnu".into()].into_iter()).is_err());
        assert!(parse(vec!["--dns".into(), "-commande".into()].into_iter()).is_err());
        let open = |args: &[&str]| parse(args.iter().map(|s| s.to_string()));
        for words in [&["--open", "poste PC-01"][..], &["--open", "poste", "PC-01"]] {
            let launch = open(words).unwrap();
            assert_eq!((launch.link.as_str(), launch.page.as_str()), ("poste PC-01", "Parc"));
        }
        // Rien de ce qui suit le lien ne redevient une option.
        assert_eq!(open(&["--open", "x", "--poste", "PC-02"]).unwrap().computer, "");
        assert!(open(&["--open", &"a".repeat(lien::LIMIT + 1)]).is_err());
    }
    #[test]
    fn scopes() {
        let mut inventory = Inventory::default();
        let mut data = json!({"server":"https://exemple.invalid","user":"demo","hosts":(0..2000).map(|id|json!({"uuid":id.to_string(),"status":"OK","version":"2.6.1"})).collect::<Vec<_>>()});
        inventory.process(&mut data);
        assert_eq!(data["delta"]["initial"], true);
        data["hosts"].as_array_mut().unwrap().truncate(48);
        data["hosts"][0]["status"] = json!("ERROR");
        inventory.process(&mut data);
        assert_eq!(data["delta"]["changed"], 1);
        assert_eq!(data["delta"]["removed"], 1952);
        assert!(string(&data["warning"]).contains("48"));
        data["user"] = json!("autre");
        data["warning"] = json!("");
        inventory.process(&mut data);
        assert_eq!(data["delta"]["initial"], true);
        assert_eq!(data["warning"], "");
        inventory = Inventory::default();
        assert_eq!(inventory.count, 0)
    }
    #[test]
    fn inventory_opens_a_page_and_only_uses_the_wapt_api() {
        let launch = parse(
            ["--outil", "Inventaire", "--poste", "PC-DEMO"]
                .into_iter()
                .map(str::to_owned),
        )
        .unwrap();
        assert_eq!(launch.page, "Inventaire");
        assert_eq!(launch.computer, "PC-DEMO");
        assert!(matches!(
            route(r#"{"action":"Inventaire","target":"PC-DEMO"}"#),
            Route::Local(reply) if reply.contains("Action indisponible.")
        ));
        assert!(matches!(
            route(r#"{"action":"System","target":"PC-DEMO"}"#),
            Route::Local(reply) if reply.contains("Action indisponible.")
        ));
        for op in ["inventory", "equipment", "agentUsers", "tracking", "tasks"] {
            let message = json!({"action":"Api","op":op,"arg":"test-uuid"});
            assert!(matches!(route(&message.to_string()), Route::Native(v) if v == message));
        }
    }
    #[test]
    fn repair_simulation_only() {
        for op in ["read", "detach", "restore"] {
            let mut request = json!({"action":"RepairHost","op":op});
            assert!(matches!(route(&request.to_string()), Route::Local(_)));
            request["mode"] = json!("simulation");
            assert!(matches!(route(&request.to_string()), Route::Native(_)));
        }
        let unsupported = json!({"action":"RepairHost","mode":"simulation","op":"upload"});
        assert!(matches!(route(&unsupported.to_string()), Route::Local(_)));
    }

    #[test]
    fn routes() {
        assert!(
            matches!(route(r#"{"action":"Api","op":"report","arg":"24"}"#), Route::Native(x) if x["arg"]=="24")
        );
        assert!(
            matches!(route(r#"{"action":"Api","op":"report","arg":"12Q"}"#), Route::Local(x) if x.contains("false"))
        );
        assert!(matches!(
            route(r#"{"action":"unexpected"}"#),
            Route::Local(_)
        ));
        assert!(matches!(route(END), Route::Close));
    }
}
