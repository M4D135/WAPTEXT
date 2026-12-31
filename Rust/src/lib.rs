#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
// WAPTEXT • Hôte WebView2 et contrôleur. Aucun serveur HTTP local.
#[cfg(any(windows, test))]
#[allow(dead_code)] // Branché avec le lot 3.
mod carnet;
mod clock;
#[cfg(any(windows, test))]
#[allow(dead_code)] // Branché par le relevé conservé, puis par les notes et les garanties.
mod coffre;
mod command_lang;
mod commands;
mod terminal;
pub use terminal::run_cli;
mod acl;
#[cfg(any(windows, test))]
mod admin;
#[cfg(any(windows, test))]
mod controller;
#[cfg_attr(not(test), allow(dead_code))] // Branché avec le lot 6.
mod depot;
mod deploy;
mod desktop;
mod diagnostics;
mod directory;
mod domenia;
mod enterprise;
mod http;
mod imaging;
mod insights;
mod liste;
mod master;
mod menu;
mod native;
mod ops;
mod permissions;
mod pesto_work;
mod prefs;
#[cfg(any(windows, test))]
mod presentation_export;
mod profile;
mod queries;
mod repair;
mod schedule;
mod selection;
mod settings;
mod sites;
mod studio;
mod transport;
mod wads;
mod waves;
#[cfg(windows)]
mod window;
mod workshop;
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
    "Lots",
    "deploiement",
    "wads",
    "acl",
    "Parc",
    "Supervision",
    "Postes",
    "Serveur",
    "Depot",
    "Requetes",
    "Accueil",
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
            "probe" | "connect" | "hosts" | "catalog" | "package" | "host" | "inventory"
            | "tracking" | "tasks" | "reports" | "equipment" | "agentUsers" | "server"
            | "software" | "updates" => (),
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
        "CreateHours" | "LiveHardware" | "Waves" | "Console" | "Admin" | "Stop" | "Init"
        | "SupervisionDemo" | "RefreshAdMetrics" | "SaveSupervision" | "ExportPresentation"
        | "SaveViews" | "SaveStyle" | "SavePins" | "ApiLogout" | "BuildWapt" | "SignWapt"
        | "UploadWapt" | "Paste" | "Copy" | "AtelierCopy" | "ImportList" | "ExportFleet"
        | "SaveList" | "AtelierSave" | "Inspect" | "UseAccount" | "DeleteAccount"
        | "TestAccount" | "SaveAccount" | "SessionAccount" | "ApplyMenu" | "RestoreMenu"
        | "CopyLaps" | "Fleet" | "Names" | "Network" | "Ping" | "Service" | "StartService"
        | "RestartService" | "Cache" | "Journaux" | "OpenLogs" | "OpenCache" | "Share" | "Laps"
        | "FindOU" | "Move" | "FindName" | "Rename" | "Restart" | "Diagnostic" | "Decision"
        | "ResetLaps" | "DirectoryCard" | "Studio" => (),
        _ => return reject(op, "Action indisponible."),
    }
    Route::Native(v)
}
/// Un message de la page, du routage à la réponse. None demande la fermeture.
#[cfg(any(windows, test))]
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
/// Une demande d’arrêt n’attend pas son tour derrière l’opération en cours.
#[cfg(any(windows, test))]
fn stops(raw: &str, active: &std::sync::atomic::AtomicU8) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    let stop = raw.len() < 4096
        && serde_json::from_str::<Value>(raw).is_ok_and(|v| v["action"] == "Stop");
    if stop || raw == END {
        let _ = active.compare_exchange(1, 2, SeqCst, SeqCst);
    }
    stop
}

#[cfg(windows)]
fn app() -> Result<(), String> {
    use std::{
        sync::{
            atomic::{AtomicU8, Ordering},
            mpsc, Arc,
        },
        thread,
        time::Duration,
    };
    let args = parse(std::env::args().skip(1))?;
    let path = std::env::current_exe().map_err(|_| "Exécutable introuvable.")?;
    let root = path.parent().ok_or("Dossier d’installation introuvable.")?;
    if !root.join("Web/index.html").is_file() {
        return Err("Interface WAPTEXT introuvable.".into());
    }
    let (to_view, from_engine) = mpsc::channel::<String>();
    if args.test {
        return window::run(root, true, |_| {}, from_engine);
    }
    let (tx, rx) = mpsc::channel::<String>();
    let home = root.to_path_buf();
    let busy = Arc::new(AtomicU8::new(0));
    let active = busy.clone();
    let writer = thread::Builder::new()
        .name("WAPTEXT".into())
        .spawn(move || {
            let mut state = controller::Controller::new(&home, args);
            loop {
                let raw = match rx.recv_timeout(Duration::from_millis(500)) {
                    Ok(s) => s,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        state.expire();
                        continue;
                    }
                };
                let Some(answer) = answer(raw, &mut state, &to_view, &active) else {
                    break;
                };
                if to_view.send(answer).is_err() {
                    break;
                }
            }
            drop(state);
            let _ = to_view.send(END.to_owned());
        })
        .map_err(|_| "Démarrage du contrôleur Windows impossible.")?;
    let incoming = tx.clone();
    let flag = busy.clone();
    let result = window::run(
        root,
        false,
        move |s| {
            if !stops(&s, &flag) {
                let _ = incoming.send(s);
            }
        },
        from_engine,
    );
    if result.is_err() {
        busy.store(2, Ordering::SeqCst);
        let _ = tx.send(END.to_owned());
    }
    drop(tx);
    writer
        .join()
        .map_err(|_| "Interruption du contrôleur natif.")?;
    result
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
