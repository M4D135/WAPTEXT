//! Contrôleur du poste technicien. Les commandes et les confirmations restent
//! dans le même thread. Seules les mises à jour d'interface traversent le canal.
use crate::{admin, diagnostics, directory, domenia::changes, effects, ops, prefs, string, Launch};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{
    atomic::{AtomicU8, Ordering},
    mpsc::Sender,
};
use crate::clock::Instant;
use std::time::Duration;

pub(crate) mod demonstration;
pub(crate) mod seconde;
pub(crate) mod relais;
mod moteur;
pub(crate) use moteur::*;

/// Sortie vers la page. Le répartiteur y ajoute le numéro de la demande.
pub(crate) trait Ecran {
    fn send(&self, message: String) -> Result<(), String>;
}
impl Ecran for Sender<String> {
    fn send(&self, message: String) -> Result<(), String> {
        Sender::send(self, message).map_err(|_| "Fenêtre fermée.".into())
    }
}

type Data = Result<Value, String>;
const LIFE: Duration = Duration::from_secs(120);
/// Motif fermé et message d’une confirmation sans suite. Rien n’est parti.
type Refusal = (&'static str, &'static str);
const MISMATCH: Refusal = (
    "invalid",
    "Cette confirmation ne correspond plus à la demande. Rien n’a été envoyé. Relancez la demande.",
);
const EXPIRED: Refusal = ("expired", "Confirmation expirée. Relancez la demande.");
const CANCELLED: Refusal = ("cancelled", "Opération annulée. Rien n’a été envoyé.");
const WRONG: Refusal = (
    "invalid",
    "Valeur de confirmation incorrecte. Rien n’a été envoyé.",
);
struct Pending {
    request: Value,
    recovery: Option<Value>,
    token: String,
    challenge: Option<String>,
    created: Instant,
}
impl Pending {
    fn new(command: &Value) -> Result<Self, String> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
        use ring::rand::{SecureRandom, SystemRandom};
        let mut bytes = [0u8; 24];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| "Impossible de créer la confirmation.")?;
        Ok(Self {
            recovery: None,
            challenge: None,
            request: match string(&command["action"]) {
                // La requête est reconstruite par restart_request avant confirmation.
                "RestartService" if command["repair"] == true => {
                    json!({"action":"RestartService","target":command["target"],"repair":true,
                    "uuid":command["uuid"],"revision":command["revision"],"verified":command["verified"]})
                }
                // L’inventaire montré dans la question. Un écart arrête le vidage.
                "PurgeCache" => {
                    let seen = &command["seen"];
                    json!({"action":"PurgeCache","target":command["target"],
                        "seen":{"path":seen["path"],"count":seen["count"],"bytes":seen["bytes"]}})
                }
                _ => {
                    json!({"action":command["action"],"target":command["target"],"follow":command["follow"]==true})
                }
            },
            token: URL_SAFE_NO_PAD.encode(bytes),
            created: Instant::now(),
        })
    }
    fn decide(self, decision: &Value) -> Result<Value, Refusal> {
        if decision["token"] != self.token {
            return Err(MISMATCH);
        }
        if self.created.elapsed() > LIFE {
            return Err(EXPIRED);
        }
        if decision["approved"] != true {
            return Err(CANCELLED);
        }
        if self
            .challenge
            .as_ref()
            .is_some_and(|s| s.is_empty() || decision["challenge"].as_str() != Some(s.as_str()))
        {
            return Err(WRONG);
        }
        Ok(self.request)
    }
    /// Temps restant avant que `decide` ou le plan préparé ne refuse l’accord.
    fn left(&self, plan: Option<Duration>) -> Duration {
        let own = LIFE.saturating_sub(self.created.elapsed());
        plan.map_or(own, |plan| plan.min(own))
    }
}
fn response(action: &str, r: Data) -> String {
    match r {
        Ok(data) => json!({"action":action,"ok":true,"data":data}).to_string(),
        Err(reason) => {
            let mut reply = json!({"action":action,"ok":false,"error":reason});
            if let Some(next) = effects::next(&reason) {
                reply["next"] = json!(next);
            }
            reply.to_string()
        }
    }
}
fn phase(action: &str) -> &'static str {
    match action {
        "Init" => "init",
        "PreviewMenu" | "ApplyMenu" | "RestoreMenu" => "menu",
        "Fleet" => "fleet",
        "UseAccount" | "DeleteAccount" | "TestAccount" | "SaveAccount" | "SessionAccount" => {
            "accounts"
        }
        "Laps" | "CopyLaps" | "ResetLaps" | "BitLocker" | "BitLockerKey" | "CopyBitLocker" | "FindOU" | "Move" | "FindName" | "Rename" | "Names"
        | "DirectoryCard" | "DirectoryAccount" => "directory",
        "Network" | "Ping" | "PingBatch" => "ping",
        "Restart" => "restart",
        "StartService" | "RestartService" | "Service" | "Services" | "ChangeService"
        | "SeriesStates" | "SeriesRestart" => "service",
        "PlanRestart" | "CancelRestart" | "LastStart" => "restart",
        "Diagnostic" | "Sessions" | "SessionMessage"
        | "CloseSession" | "SeriesSessions" | "Trust" | "Admins" | "Policies"
        | "RefreshPolicies" | "Crashes" | "QuickCheck" | "Protection" | "Profiles" => "diagnostic",
        "Journaux" | "OpenLogs" => "logs",
        "Share" => "share",
        "OpenCache" | "Cache" | "PurgeCache" => "cache",
        "Inspect" => "inspector",
        "BuildWapt" | "SignWapt" | "UploadWapt" => "studio",
        "CreateHours" | "ImportList" | "ExportFleet" | "ExportTable" | "SaveList" | "AtelierSave"
        | "Notes" | "Warranties" | "Solutions" | "Summaries" => {
            "files"
        }
        _ => "",
    }
}
/// L’essai s’arrête avant l’Explorateur.
fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    return crate::desktop::open_directory(dir);
    #[cfg(not(all(windows, not(test))))]
    {
        let _ = dir;
        Ok(())
    }
}
const OFF: &str = "Fonction désactivée dans la configuration.";
/// Cases de Fonctionnalités dont dépend une demande. Une seule coupée la refuse, d’où
/// qu’elle vienne : bouton, raccourci, console ou menu contextuel.
fn operation_switches(v: &Value) -> &'static [&'static str] {
    match (string(&v["action"]), string(&v["op"])) {
        ("QuickCheck", _) => &["Toolbox", "quickCheck"],
        ("Protection", _) => &["Toolbox", "protection"],
        ("BitLocker" | "BitLockerKey" | "CopyBitLocker", _) => &["Toolbox", "bitlocker"],
        ("Profiles", _) => &["Toolbox", "oldProfiles"],
        ("RemoteDesktop", _) => &["Toolbox", "remoteDesktop"],
        ("PingBatch", _) => &["Ping", "pingBatch"],
        ("PurgeCache", _) => &["Cache", "cachePurge"],
        ("Api", "warranties") | ("Warranties", _) => &["Garanties"],
        ("Api", "packageCard") => &["Depot", "packageCard"],
        ("Api", "depot") => &["Depot", "repoHealth"],
        // Un retour emploie les mêmes envois : couper la désinstallation coupe aussi ce pas.
        ("Admin", "Deploy") if !v["rollback"].is_null() => match string(&v["operation"]) {
            "remove" => &["Depot", "packageCard", "rollback", "deploiement", "send", "deploy.remove"],
            _ => &["Depot", "packageCard", "rollback", "deploiement", "send", "deploy.install"],
        },
        // Chaque action WAPT a sa case dans les réglages. Une action inconnue est refusée plus loin.
        ("Admin", "Deploy") => match string(&v["operation"]) {
            "install" => &["deploiement", "send", "deploy.install"],
            "remove" => &["deploiement", "send", "deploy.remove"],
            "auditPackage" => &["deploiement", "send", "deploy.auditPackage"],
            "audit" => &["deploiement", "send", "deploy.audit"],
            "update" => &["deploiement", "send", "deploy.update"],
            "upgrade" => &["deploiement", "send", "deploy.upgrade"],
            _ => &["deploiement", "send"],
        },
        // Coupée entre l’aperçu et l’accord, la fonction arrête aussi l’accord.
        ("Admin", "DeployConfirm") => &["deploiement", "send"],
        ("Admin", "ImagingPrepare" | "ImagingConfirm") => &["wads", "imageWrite"],
        // Abandonner une demande préparée reste toujours possible.
        ("Admin", "ImagingDiscard") => &[],
        ("Admin", op) if op.starts_with("Imaging") || op.starts_with("Wads") => &["wads"],
        ("Admin", "PermissionsPreview" | "PermissionsApply") => &["acl", "aclWrite"],
        ("Admin", op) if op.starts_with("Permissions") => &["acl"],
        ("Api", "fleetErrors" | "fleetCauses") | ("Solutions", _) => &["Operations", "packageErrors"],
        ("Admin", "cancelTask") => &["tracking", "cancelTask"],
        // La durée se remet à zéro même fonction coupée : effacer reste possible.
        ("Summaries", "days") if v["days"] == 0 => &[],
        ("Summaries", _) => &["Supervision", "summaries"],
        ("KeptFleet", _) => &["Supervision", "sinceYesterday"],
        ("Studio", _) if v["module"] == "Terrain" => match string(&v["form"]["op"]) {
            "figure" => &["Supervision", "slides", "slidePages", "Terrain", "map"],
            "layer" if string(&v["form"]["key"]) == "worse" => &["siteHeat"],
            "step" | "focusCause" => &["siteCauses"],
            "focusService" | "back" => &["siteTouches"],
            "lotsFlags" | "batch" | "batchGo" => &["Lots", "signalLot"],
            _ => &[],
        },
        ("Api", "wakeInfo") => &["wakeInfo"],
        ("Api", "extended") => &["extended"],
        ("Api", "fleetRead") => &["Applications"],
        ("Api", "fleetSoftware") => &["Applications", "fleetSoftware"],
        ("Api", "fleetUpdates" | "fleetUpdate") => &["Applications", "fleetUpdate"],
        ("Copy", "updateBatch") => &["Applications", "fleetUpdate", "updateBatch"],
        ("Api", "fleetAudit") => &["Applications", "fleetAudit"],
        ("BoardMemory", "versions") => &["Supervision", "boardVersions"],
        ("BoardMemory", _) => &["Supervision", "slideAnon"],
        ("Admin", "Capabilities") if v["packages"].is_array() => &["preflight"],
        ("Admin", "SetAside") if v["reason"] != "" => &["setAside"],
        ("Waves", _) if v["mode"] == "one" => &["waves", "wavePreview"],
        ("Admin", "CampaignPreview") if v["mode"] == "one" => &["deploiement", "campaign", "wavePreview"],
        ("Api", "serverCard") => &["Serveur", "serverCards"],
        ("Api", "myRights") => &["rightsRead"],
        ("Api", "roles") => &["acl", "waptRoles"],
        ("Admin", "wake") => &["Toolbox", "wake"],
        ("Admin", "wuaScan") => &["Toolbox", "wuaScan"],
        ("Admin", "removeHost" | "HostCopy") => &["Toolbox", "removeHost"],
        // Effacer la campagne gardée et fermer la simulation restent toujours possibles.
        ("Admin", "CampaignKeep" | "CampaignRestore") => &["deploiement", "campaign", "campaignKeep"],
        ("Admin", "CampaignDecide" | "CampaignRetry") => &["deploiement", "campaign", "campaignRule"],
        ("Admin", "CampaignPreview") if v["resume"] == true && !v["rule"].is_null() => {
            &["deploiement", "campaign", "campaignKeep", "campaignRule"]
        }
        ("Admin", "CampaignPreview") if !v["rule"].is_null() => &["deploiement", "campaign", "campaignRule"],
        ("Admin", "CampaignPreview") if v["resume"] == true => &["deploiement", "campaign", "campaignKeep"],
        ("Admin", "CampaignPrepare") => &["deploiement", "campaign", "send", "deploy.install"],
        ("Admin", "CampaignPreview" | "CampaignRead") => &["deploiement", "campaign"],
        _ => &[],
    }
}
/// Les autres actions suivent leur écran et les options du profil.
fn switches(v: &Value) -> Vec<&str> {
    let extra = operation_switches(v);
    if !extra.is_empty() && !matches!(string(&v["action"]), "Studio" | "SaveStyle") {
        return extra.to_vec();
    }
    if v["action"] == "Studio" {
        // Chaque écran se coupe en entier, puis geste par geste. L’annuaire a ses propres règles.
        let module = string(&v["module"]);
        let feature = match (module, string(&v["form"]["op"])) {
            ("Lieux", "importPlaces" | "dropPlaces" | "mapPlaces") => "siteImport",
            ("Lieux", "exportPlaces") => "siteExport",
            ("Lieux", "deletePlace") => "removeSite",
            ("Lieux", "googleMaps") => "geo",
            ("Lieux", "mergePlaces") => "placeChecks",
            ("Pack", "compareMaster") => "masterCompare",
            ("Pack", "copyMaster" | "undoMaster") => "masterCopies",
            ("ClientWapt", "dates") => "certDates",
            ("Terrain", "sheet") => "print",
            ("Operations", op) if op.starts_with("journal") => "operationJournal",
            _ => module,
        };
        if module == "Reglages" {
            return vec![];
        }
        let mut keys = vec![module, feature];
        keys.extend_from_slice(extra);
        return keys;
    }
    let op = string(&v["op"]);
    match string(&v["action"]) {
        "Demonstration" => vec!["demonstration", "Postes", "Lots", "Annuaire"],
        "Move" => vec!["move"],
        "FindOU" => vec!["Ou"],
        "Rename" => vec!["rename"],
        "Names" | "FindName" => vec!["Renommer"],
        "Share" => vec!["Partage"],
        "Ping" => vec!["Ping"],
        "Service" => vec!["Service"],
        "Cache" => vec!["Cache"],
        "OpenCache" => vec!["openCache"],
        "Journaux" => vec!["Journaux"],
        "OpenLogs" => vec!["openLogs"],
        "Laps" => vec!["Laps"],
        "CopyLaps" => vec!["copyLaps"],
        "Console" => vec!["Console"],
        "Detacher" => vec!["secondWindow"],
        "DirectoryCard" => vec!["Annuaire"],
        "DirectoryAccount" => vec!["quickAccounts"],
        "CreateHours" => vec!["schedule"],
        "BuildWapt" => vec!["build"],
        "SignWapt" => vec!["sign"],
        "UploadWapt" => vec!["upload"],
        "SaveAccount" | "DeleteAccount" => vec!["profiles"],
        "RepairHost" => vec!["repair"],
        "Fleet" | "ExportFleet" => vec!["windows"],
        "Convert" | "ImportList" => vec!["names"],
        "Waves" => vec!["waves"],
        "ExportPresentation" if string(&v["format"]).starts_with("board") => vec!["boardFiles"],
        "ExportPresentation" => vec!["slides"],
        "SavePins" => vec!["widgets"],
        "AppState" | "OpenMaster" => vec!["appState"],
        "OpenGuide" => vec!["guides"],
        "NewsSeen" => vec!["news"],
        "PreviewMenu" => vec!["Menu"],
        "ApplyMenu" => vec!["menuWrite"],
        "RestoreMenu" => vec!["menuRestore"],
        "Notes" => vec!["Traiter"],
        "SaveStyle" => [("software", "softwareRules"), ("thresholds", "thresholds"), ("campaignModels", "campaignModels"), ("packageProfiles", "packageProfiles")]
            .into_iter()
            .filter_map(|(key, feature)| v["style"].get(key).map(|_| feature))
            .chain(v["style"].get("campaignModels").map(|_| "campaign"))
            .collect(),
        "Api" => match op {
            "notes" => vec!["Traiter"],
            "software" => vec!["software"],
            "host" => vec!["packages"],
            "updates" => vec!["updates"],
            "equipment" => vec!["hardware"],
            "agentUsers" => vec!["agentUsers"],
            "inventory" => vec!["Inventaire"],
            "tracking" | "tasks" => vec!["tracking"],
            "report" | "reports" => vec!["reports"],
            _ => vec![],
        },
        "Admin" => match op {
            "TestServer" => vec!["serverTest"],
            "LocalPreview" | "LocalClear" => vec!["localData"],
            "SendsRead" | "SendsPurge" | "SendsPurgeConfirm" => vec!["sendReceipts"],
            _ => vec![],
        },
        _ => vec![],
    }
}
// Seul un libellé de la liste fermée est journalisé, jamais l'erreur brute.
fn error_status(detail: &str) -> &'static str {
    let e = detail.to_lowercase();
    if e.contains("délai") || e.contains("timeout") {
        "timeout"
    } else if e.contains("refus") || e.contains("droits") || e.contains("autorisation") {
        "denied"
    } else if e.contains("nom ou domaine") || e.contains("incohérent") {
        "name_mismatch"
    } else if e.contains("aucun poste") || e.contains("introuvable") || e.contains("absent") {
        "missing"
    } else if e.contains("réservée à un poste distant") {
        "refused"
    } else if e.contains("inaccessible") || e.contains("indisponible") {
        "unavailable"
    } else if e.contains("invalide") || e.contains("domaine géré") {
        "invalid"
    } else {
        "failed"
    }
}
pub struct Controller<'a> {
    root: &'a Path,
    page: String,
    initial: (String, String),
    link: String,
    directory: directory::Directory,
    backup_clock: directory::desk::BackupClock,
    session: admin::Session,
    pub(crate) seconde: seconde::Lien,
    simulation: crate::repair::Simulation,
    studio: crate::studio::Studio,
    console: crate::commands::memoire::Memoire,
    fleet: Vec<Value>,
    /// Dernière lecture des sessions, par poste : la question d’un redémarrage la rappelle.
    seated: Vec<(String, String)>,
    pending: Option<Pending>,
    started: bool,
    pub(crate) disabled: Value,
    /// L’état de l’annuaire est chez une lecture en tâche de fond.
    prete: bool,
    // État de cette fenêtre. Il vaut même si son enregistrement a échoué.
    read_only: bool,
    /// Dernier état connu du relevé, pour ne réagir qu’à son changement.
    perime: bool,
    /// Serveur du profil au lancement, avant toute connexion.
    serveur: String,
}
impl<'a> Controller<'a> {
    pub fn new(root: &'a Path, args: Launch) -> Self {
        Self {
            root,
            page: args.page,
            initial: ops::resolve(&args.computer, &args.dns, &args.ip),
            link: args.link,
            directory: Default::default(),
            backup_clock: Default::default(),
            session: Default::default(),
            seconde: Default::default(),
            simulation: Default::default(),
            studio: Default::default(),
            console: Default::default(),
            fleet: vec![],
            seated: vec![],
            pending: None,
            started: false,
            // Avant la lecture des préférences, une fonction livrée éteinte le reste.
            disabled: prefs::switched_off(&Value::Null),
            prete: false,
            read_only: false,
            perime: false,
            serveur: String::new(),
        }
    }
    pub fn expire(&mut self) {
        self.directory.expire();
        // La sauvegarde AD attend la fin d’une lecture d’annuaire en cours.
        if self.started
            && !self.prete
            && self.pending.is_none()
            && !self.off("adMaintenance")
        {
            self.backup_clock.poll(Instant::now(), || {
                let started = Instant::now();
                let result = self
                    .directory
                    .desk_with_policy(&json!({"op":"load","catchUp":true}), true);
                if result.is_err() {
                    diagnostics::event("directory", "failed", started.elapsed().as_millis(), None);
                }
                result.is_ok()
            });
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.created.elapsed() > LIFE)
            && self
                .pending
                .as_ref()
                .is_some_and(|p| matches!(string(&p.request["action"]), "Move" | "Rename"))
        {
            self.directory.clear_plans()
        }
    }
    fn init(&mut self) -> Data {
        if self.started {
            return Err("La fenêtre est déjà initialisée.".into());
        }
        self.started = true;
        let mut result = self.directory.init();
        result["windowsToken"] = self.directory.windows_token();
        let mut p = prefs::init();
        for key in [
            "pins",
            "views",
            "hostViews",
            "style",
            "portablePins",
            "portableSave",
        ] {
            result[key] = p[key].take();
        }
        self.read_only = result["style"]["readOnly"] == true;
        self.suivre(&mut result["style"]);
        // Les restrictions du fichier refusé ne s’appliquent pas. Le dire dès l’ouverture.
        if crate::master::refused() {
            result["masterRefused"] = json!(crate::master::summary());
        }
        result["enterprise"] = crate::enterprise::active().info();
        result["api"] = json!(true);
        result["reportDirectory"] = json!(true);
        // Sans durée choisie, la page n’a rien à demander.
        if !self.off("summaries") {
            result["summaryDays"] = json!(crate::prefs::summary_days(None).ok().flatten());
        }
        result["notes"] = json!(true);
        result["appState"] = json!(!self.off("appState"));
        result["help"] = crate::aide::init();
        result["connection"] = admin::init_info();
        self.serveur = string(&result["connection"]["server"])
            .trim_end_matches('/')
            .into();
        result["resume"] = if self.off("resume") {
            json!({})
        } else {
            crate::reprise::proposer(&self.serveur)
        };
        result["engine"] = json!(concat!("Rust ", env!("CARGO_PKG_VERSION")));
        // Seule la vraie fenêtre lit les messages de l’icône. Un banc d’essai ne
        // doit pas les recevoir comme des demandes.
        result["taskbar"] = json!(cfg!(all(windows, not(test))));
        result["windowLayout"] = json!(cfg!(all(windows, not(test))) && !self.off("tiling"));
        result["page"] = json!(self.page);
        #[cfg(windows)]
        if result["windowLayout"] == true && self.page == "Parc" && self.link.is_empty()
            && self.initial.0.is_empty() && self.initial.1.is_empty() && !self.off("Postes")
        {
            // Le Trio s'ouvre sur l'inventaire. Aucun outil, cible ou lien explicite n'est remplacé.
            if prefs::fenetres(None).ok().flatten().as_deref().and_then(crate::ecrans::Plan::lire)
                .is_some_and(|p| p.bureau["panes"].as_array().is_some_and(|v| v.iter().any(|id| id=="Postes"))) {
                result["page"] = json!("Postes");
            }
        }
        result["target"] = json!(self.initial.0);
        result["ip"] = json!(self.initial.1);
        if !self.link.is_empty() {
            result["link"] = json!(std::mem::take(&mut self.link));
        }
        result["local"] = json!(std::env::var("COMPUTERNAME").unwrap_or_default());
        Ok(result)
    }
    /// Refus central de la lecture seule. Il précède la préparation, la
    /// confirmation et l’exécution, quel que soit l’écran qui demande.
    fn guard(&self, v: &Value) -> Result<(), String> {
        if self.read_only && !crate::garde::permitted(v) {
            diagnostics::event("readonly", "refused", 0, None);
            return Err(crate::garde::REFUSED.into());
        }
        Ok(())
    }
    /// La page affiche l’état réel de la fenêtre, pas la valeur enregistrée.
    fn mark(&self, style: &mut Value) {
        if style.is_object() {
            style["readOnly"] = json!(self.read_only);
            style["origin"] = json!({"disabled":prefs::origin("disabled"),"thresholds":prefs::origin("thresholds")});
        }
    }
    /// Réglages d’affichage relus. Couper la reprise efface la vue déjà retenue.
    fn suivre(&mut self, style: &mut Value) {
        let off = prefs::switched_off(style);
        // Un aperçu préparé par une fonction coupée depuis ne part plus.
        if off != self.disabled {
            self.session.cancel_plans();
        }
        self.disabled = off;
        // Dès la case décochée : plus rien ne pourrait rendre ces postes depuis l’écran.
        if self.off("setAside") {
            self.session.drop_aside();
        }
        self.mark(style);
        if self.off("resume") {
            let _ = crate::reprise::oublier();
        }
    }
    /// L’effet est immédiat. Un enregistrement refusé est signalé, sans empêcher
    /// de protéger la fenêtre ni de rendre la main en cas d’urgence.
    fn set_read_only(&mut self, v: &Value) -> Data {
        let on = v["on"].as_bool().ok_or("Choix de lecture seule absent.")?;
        // Couper la fonction retire l’interrupteur, jamais une protection active.
        if on && self.off("readOnly") {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        let refresh = if on { self.cancel_plans() } else { vec![] };
        if self.read_only != on {
            self.read_only = on;
            diagnostics::event("readonly", if on { "on" } else { "off" }, 0, None);
        }
        let mut result = json!({"on":on,"refresh":refresh});
        if let Err(e) = prefs::save_read_only(on) {
            result["warning"] = json!(format!(
                "Choix valable jusqu’à la fermeture de cette fenêtre. {e}"
            ));
        }
        Ok(result)
    }
    /// Écran couvert. Les lectures et la sélection restent, les secrets non.
    fn mask(&mut self) -> Data {
        if self.off("mask") {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        let refresh = self.cancel_plans();
        self.directory.clear_plans();
        Ok(json!({"refresh":refresh}))
    }
    /// Rien de ce qui attendait une confirmation ne reste envoyable. Rend les
    /// écrans composés par Rust à redessiner.
    fn cancel_plans(&mut self) -> Vec<&'static str> {
        self.pending = None;
        self.directory.cancel_plan();
        self.session.cancel_plans();
        self.studio.cancel_plans()
    }
    /// Qui serait coupé par un redémarrage de ce poste.
    fn seats(&self, name: &str) -> String {
        let found = self.seated.iter().find(|(host, _)| host.eq_ignore_ascii_case(name));
        found.map_or("Les sessions ouvertes n’ont pas été lues.", |(_, text)| text).to_owned()
    }
    /// Liens de l’annuaire en face des stratégies lues sur le poste. Un refus se dit : ce n’est pas « aucun lien ».
    fn links(&self, name: &str, read: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Value {
        if self.off("adPolicy") || self.off("Annuaire") {
            return json!({"unavailable":"Lecture coupée dans Fonctionnalités."});
        }
        match self.directory.machine_policy(name, stop) {
            Ok(v) => {
                let mut out = crate::domenia::gaps(read, &v["gpo"]);
                out["at"] = json!(ops::stamp(time::OffsetDateTime::now_utc()));
                out
            }
            Err(e) => json!({"unavailable":e}),
        }
    }
    /// Garder la dernière lecture des sessions. Un geste qui en ferme la périme.
    fn seat(&mut self, action: &str, host: &str, data: &Value) {
        if !matches!(action, "Sessions" | "CloseSession" | "Restart") {
            return;
        }
        self.seated.retain(|(name, _)| !name.eq_ignore_ascii_case(host));
        if let Some(text) = (action == "Sessions").then(|| ops::reminder(data)).flatten() {
            self.seated.push((host.to_owned(), text));
        }
    }
    fn check_features(&mut self, v: &mut Value) -> Result<(), String> {
        let action = string(&v["action"]).to_owned();
        if ops::features(v).iter().any(|id| self.off(id)) {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        if action == "Studio" && v["module"].as_str() != Some(string(&v["module"])) {
            return Err("Nom de module invalide.".into());
        }
        // Chronologie et plantages lisent les mêmes événements : l’une des deux suffit.
        if action == "Crashes" && self.off("history") && self.off("crashes") {
            return Err(OFF.into());
        }
        if switches(v).iter().any(|id| self.off(id)) {
            return Err(OFF.into());
        }
        if matches!(action.as_str(), "Api" | "Admin") {
            // Le réglage décide des serveurs à lister, jamais la demande reçue.
            if matches!(string(&v["op"]), "probe" | "DiscoverTLS") {
                v["servers"] = json!(!self.off("serverList"));
            }
            // Coupée, la fonction ne garde, ne propose et n’ouvre plus rien. L’état et
            // l’effacement de ce qui existe restent possibles.
            let coupee = self.off("keepFleet");
            if v["op"] == "connect" {
                v["kept"] = json!(!coupee);
            } else if coupee && (v["op"] == "kept" || v["op"] == "LocalKeep" && v["days"] != 0) {
                return Err("Fonction désactivée dans la configuration.".into());
            }
        }
        if action == "Studio"
            && v["module"] == "Terrain"
            && v["form"].get("background").is_some()
            && self.off("mapOnline")
        {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        if action == "Studio" && v["module"] == "Annuaire" {
            let op = string(&v["form"]["op"]);
            let blocked = |id: &str| prefs::cut(&self.disabled, id);
            self.studio
                .directory
                .measure_performance(!blocked("adPerformance"));
            self.studio.directory.set_scopes(
                !blocked("adDefault") && !blocked("adDesk"),
                !blocked("adSummary"),
            );
            if crate::domenia::desk::blocked("deskBundleFollow", blocked) {
                self.studio.directory.stop_following_library();
            }
            self.studio.directory.set_copy_managers(!blocked("adCopyManagers"));
            self.studio.directory.set_gaps(
                !blocked("adDesk") && !blocked("adIndex"),
                !blocked("ldapSearch"),
            );
            if blocked("adSummary") {
                self.studio.directory.clear_alert_filter();
                if op == "deskFilter" && !string(&v["form"]["column"]).is_empty() {
                    return Err("Fonction désactivée dans la configuration.".into());
                }
            }
            // La série conserve l’origine de chaque lien, même après un détour par la fiche.
            let origin = match op {
                "adLinkReview" | "groupAdd" | "groupRemove" => self.studio.directory.link_origin(),
                "accountDisable" if self.studio.directory.departure_plan() => "accountDeparture",
                "passwordReset" if self.studio.directory.arrival_reset() => "accountCreate",
                _ => "",
            };
            let unavailable = blocked("Annuaire")
                || !origin.is_empty() && blocked(origin)
                || matches!(origin, "accountDeparture" | "groupAlign") && blocked("nestedGroups")
                || origin == "accountDeparture" && blocked("adTeam")
                || op == "noteOpen" && blocked("Traiter")
                || crate::domenia::desk::blocked(op, blocked)
                || matches!(op, "compareNested" | "explainGroup" | "nestedGroups")
                    && blocked("nestedGroups")
                || op == "reviewRecord" && (blocked("records") || blocked("adReview"))
                || op == "undoRecord"
                    && (blocked("records")
                        || blocked("adUndo")
                        || self.studio.directory.undo_feature(string(&v["form"]["key"])).is_some_and(blocked))
                || (op.starts_with("adLink") && !matches!(op, "adLinkClose" | "adLinkSkip")
                    || self.studio.directory.reviewing_links()
                        && matches!(op, "groupAdd" | "groupRemove"))
                    && blocked("adMembershipBatch")
                || matches!(op, "adPrepareDraft" | "adDraftNext") && blocked("directoryEdit")
                || op == "ldapPreview" && blocked("ldapSearch")
                || matches!(
                    op,
                    "records" | "saveCard" | "saveSearch" | "reopenSearch" | "recordA" | "recordB"
                        | "checkRecord" | "forgetRecord"
                ) && blocked("records")
                || op.starts_with("adTimings") && blocked("adPerformance")
                || op == "adTimeline"
                    && (blocked("adDesk") || blocked("adIndex") || blocked("objectHistory"))
                || op == "adRetireDisable" && blocked("accountDisable")
                || op == "adRetireUndo" && blocked("ouDelete")
                || matches!(op, "adRetireLeaf" | "leafDelete")
                    && (blocked("adRetire") || blocked("leafDelete"))
                || op.starts_with("adRetire") && blocked("adRetire")
                || op == "adReport" && blocked("adReport")
                || op.starts_with("adGaps") && blocked("adGaps")
                || op == "adDelegation" && (blocked("adDelegation") || blocked("privileges"))
                || op == "adFieldRead" && blocked("adFieldRead")
                || op == "deskAuditCompare" && blocked("adCopyManagers")
                    && (!string(&v["form"]["manager"]).is_empty() || v["form"]["what"] == "manager")
                || op == "adTeam" && blocked("adTeam")
                // L’usage d’un groupe relit aussi des droits d’unités.
                || op == "adGroupUse"
                    && (blocked("adGroupUse") || blocked("adDelegation") || blocked("privileges"))
                || blocked("technicalEdit")
                    && (op == "prepareDirectoryEdit"
                        && directory::account_edit::technical(string(&v["form"]["field"]))
                            .is_some()
                        || op == "directoryEdit" && self.studio.directory.technical_plan())
                || matches!(op, "adLinkQueue" | "adLinkReview")
                    && self.studio.directory.link_feature(op).is_some_and(blocked)
                || matches!(op, "adHealth" | "adHealthCompare" | "adHealthLive")
                    && blocked("adHealth")
                || op == "adHealthLive" && blocked("adHealthLive")
                || matches!(op, "adPolicy" | "adPolicyCompare") && blocked("adPolicy")
                || matches!(op, "adRecycle" | "adRecycleRead") && blocked("adRecycle")
                || matches!(op, "prepareRecycleRestore" | "recycleRestore")
                    && (blocked("adRecycle") || blocked("recycleRestore"))
                || matches!(op, "adUnitPolicy" | "adUnitCompare") && blocked("adUnitPolicy")
                || op == "lastLogons" && blocked("lastLogons")
                || op == "lockouts" && blocked("lockouts")
                || op == "adChanges" && blocked("adChanges")
                || op.starts_with("adHygiene") && blocked("adHygiene")
                || op == "adAccountReview" && (blocked("adAccountReview") || blocked("adHygiene"))
                || op == "adHygieneProbe" && (blocked("adProbes") || blocked("adDesk"))
                || (op == "adHygieneUnit" || op == "adHygiene" && v["form"]["key"] == "de:copy")
                    && (blocked("adDesk") || blocked("adIndex"))
                || matches!(
                    op,
                    "adPick"
                        | "adOnly"
                        | "adUnpick"
                        | "adSaveSelection"
                ) && blocked("adSelection")
                || matches!(
                    op,
                    "adColumnsSave"
                        | "adColumnsLoad"
                        | "adColumnsUse"
                        | "adColumnsDelete"
                        | "adColumnsRestore"
                ) && blocked("adColumns")
                || matches!(
                    op,
                    "adPlanEnable"
                        | "adPlanUnlock"
                        | "adPlanDisable"
                        | "adPlanExpiry"
                        | "adPlanForceChange"
                        | "adResumeSeries"
                        | "adReviewNext"
                        | "adSkip"
                        | "adSaveSeries"
                ) && (blocked("adSeries") || blocked("adSelection"))
                || op.starts_with("adCheckpoint")
                    && (blocked("adSeries") || blocked("adDesk") || blocked("adSelection"))
                || self.studio.directory.monitored()
                    && blocked("adDesk")
                    && !matches!(op, "adStop" | "adDismiss" | "clear" | "open")
                || op == "adPlanDisable" && blocked("accountDisable")
                || op == "adPlanExpiry" && blocked("accountExpiry")
                || op == "adPlanForceChange" && blocked("accountForceChange")
                || matches!(
                    op,
                    "adReviewNext"
                        | "adResumeSeries"
                        | "accountEnable"
                        | "accountUnlock"
                        | "accountDisable"
                        | "accountExpiry"
                        | "accountForceChange"
                ) && self
                    .studio
                    .directory
                    .series_feature()
                    .is_some_and(|id| blocked(id) || blocked("adSeries") || blocked("adSelection"))
                || op == "adPlanEnable" && blocked("enableAccount")
                || op == "adPlanUnlock" && blocked("unlockAccount")
                || match op {
                    "prepareGroupCreate" | "groupCreate" => blocked("groupCreate"),
                    operation
                        if directory::account_edit::operation(operation).is_some_and(blocked) =>
                    {
                        true
                    }
                    "prepareAccountCreate" | "accountCreate" | "arrivalField" | "arrivalOpen" | "arrivalReport" => blocked("accountCreate"),
                    "departureRead" | "departureOpen" | "departureReport" | "departureDisable" | "departureGroups"
                        // Le diagnostic lit aussi les groupes imbriqués et l’équipe.
                        if ["accountDeparture", "nestedGroups", "adTeam"].into_iter().any(blocked) => true,
                    _ if op.starts_with("align") && op != "alignClose" && (blocked("groupAlign") || blocked("nestedGroups")) => true,
                    "alignModelKeep" | "alignModelDrop" => blocked("adDesk"),
                    "alignRead" if v["form"]["key"] == "model" => blocked("adDesk"),
                    "alignPrepare" => {
                        // « a » ajoute, « r » retire : chaque sens a son réglage.
                        let asks = |c: char| v["form"].as_object().is_some_and(|o| o.keys().any(|k| k != "op" && k.starts_with(c)));
                        blocked("adMembershipBatch") || asks('a') && blocked("groupAdd") || asks('r') && blocked("groupRemove")
                    }
                    _ if op.starts_with("adList") && op != "adListClose" && (blocked("adPaste") || blocked("adSelection")) => true,
                    "adListBook" | "adListSave" | "adListRecall" | "adListForget" => blocked("adDesk"),
                    "departureDisable" => blocked("accountDisable"),
                    "departureGroups" => blocked("groupRemove") || blocked("adMembershipBatch"),
                    "arrivalGroups" => blocked("accountCreate") || blocked("groupAdd") || blocked("adMembershipBatch"),
                    "prepareGroupDelete" | "groupDelete" => blocked("groupDelete"),
                    "accountEnable" => blocked("enableAccount"),
                    "accountUnlock" => blocked("unlockAccount"),
                    "groupLookup" => blocked("groupAdd") && blocked("groupRemove"),
                    "manageRelation" => blocked("groupRemove"),
                    "passwordReset" | "passwordChange" | "groupAdd" | "groupRemove"
                    | "ldapSearch" => blocked(op),
                    _ => false,
                };
            if unavailable {
                return Err("Fonction désactivée dans la configuration.".into());
            }
        }
        Ok(())
    }

    fn review(&mut self, v: &mut Value) -> Result<Option<Value>, String> {
        self.check_features(v)?;
        let action = string(&v["action"]).to_owned();
        if action == "Studio"
            && v["module"] == "Annuaire"
            && crate::voies::CONFIRMATIONS.contains(&string(&v["form"]["op"]))
        {
            let request =
                self.studio
                    .recovery_request(v, self.session.revision, self.session.hosts.len())?;
            let (question, label) = match string(&request["action"]) {
                "DirectoryEdit" => (
                    directory::account_edit::question(&request)?,
                    "Appliquer dans Active Directory",
                ),
                "DirectoryArrival" => (
                    directory::arrival::question(&request)?,
                    "Créer le compte désactivé",
                ),
                "DirectoryGroup" => (
                    directory::group_lifecycle::question(&request)?,
                    if request["operation"] == "groupCreate" {
                        "Créer le groupe"
                    } else {
                        "Supprimer le groupe"
                    },
                ),
                "DirectoryMembership" => (
                    directory::membership::question(&request)?,
                    if request["operation"] == "groupAdd" {
                        "Ajouter au groupe"
                    } else {
                        "Retirer du groupe"
                    },
                ),
                "DirectoryPassword" => (
                    directory::password::question(&request)?,
                    "Ouvrir la saisie Windows",
                ),
                _ => (
                    directory::recovery::question(&request)?,
                    "Confirmer l’action dans Active Directory",
                ),
            };
            let mut p = Pending::new(v)?;
            // Écarter la cible du bandeau et tout champ fourni en sus.
            p.request = json!({"action":"Studio","module":"Annuaire","revision":self.session.revision,
                "form":{"op":request["operation"]},"selected":v["selected"]});
            let mut result =
                json!({"operation":"Studio","token":p.token,"question":question,"label":label});
            if request["operation"] == "groupDelete"
                || matches!(string(&request["action"]), "DirectoryEdit" | "DirectoryArrival")
            {
                let key = string(
                    &request["object"][if matches!(
                        string(&request["operation"]),
                        "ouCreate" | "ouDelete"
                    ) || matches!(string(&request["operation"]), "leafDelete" | "recycleRestore")
                    {
                        "name"
                    } else {
                        "account"
                    }],
                );
                if key.is_empty() {
                    return Err("Identifiant de confirmation absent.".into());
                }
                p.challenge = Some(key.to_owned());
                result["challenge"] = json!(key);
            }
            effects::account(&request)?.join(
                &mut result,
                p.left(self.studio.directory.plan_left(string(&request["operation"]))),
            );
            result["changes"] = json!(changes::account(&request)?);
            result["operator"] = json!(self.directory.operator());
            p.recovery = Some(request);
            self.pending = Some(p);
            return Ok(Some(result));
        }
        if action == "Admin" && crate::gestures::Gesture::read(string(&v["op"])).is_some() {
            let order = self.session.geste(v)?;
            let mut p = Pending::new(v)?;
            // La fiche vient du relevé natif. Rien d’autre ne passe de la page à l’envoi.
            p.request = json!({"action":"Admin","op":v["op"],"uuid":order["uuid"],
                "revision":self.session.revision});
            let mut result = json!({"operation":"Admin","op":v["op"],"token":p.token,
                "question":order["question"],"label":order["label"]});
            if let Some(name) = order["challenge"].as_str() {
                p.challenge = Some(name.to_owned());
                result["challenge"] = json!(name);
            }
            effects::gesture(string(&v["op"]))?.join(&mut result, p.left(None));
            self.pending = Some(p);
            return Ok(Some(result));
        }
        if !matches!(
            action.as_str(),
            "Move" | "Rename" | "Restart" | "StartService" | "RestartService"
                | "ChangeService" | "SessionMessage" | "CloseSession"
                | "PlanRestart" | "CancelRestart" | "RefreshPolicies" | "SeriesRestart"
                | "PurgeCache"
        ) {
            return Ok(None);
        }
        if let Some(mut order) = ops::order(v)? {
            if action == "PlanRestart" {
                order.question = format!("{} {}", order.question, self.seats(string(&order.request["target"])));
            }
            let mut p = Pending::new(v)?;
            let mut result = json!({"operation":action,"token":p.token,"question":order.question,"label":order.label});
            if let Some(count) = &order.challenge {
                result["challenge"] = json!(count);
            }
            effects::host(&order.request, false)?.join(&mut result, p.left(None));
            (p.request, p.challenge) = (order.request, order.challenge);
            self.pending = Some(p);
            return Ok(Some(result));
        }
        if action == "RestartService" && v.get("repair").is_some() {
            self.session.identity()?;
            *v = crate::repair::restart_request(v, &self.session.hosts, self.session.revision)?;
        }
        let name = ops::validate(string(&v["target"]))?;
        v["target"] = json!(name);
        let question=match action.as_str(){
            "Move"|"Rename"=>self.directory.question(v)?,
            "Restart"=>format!("Forcer le redémarrage de {name} ? Le travail non enregistré risque d’être perdu. {}",self.seats(&name)),
            "StartService"=>format!("Démarrer le service WAPT sur {name} ?"),
            "RestartService"=>format!("Redémarrer le service WAPT sur {name} ? Une installation en cours risque d’être interrompue."),
            "PurgeCache"=>ops::purge_question(&name,&v["seen"])?,
            _=>return Err("Opération inconnue.".into())
        };
        let p = Pending::new(v)?;
        let mut result = json!({"operation":action,"token":p.token,"question":question});
        let plan = self
            .directory
            .planned()
            .filter(|_| matches!(action.as_str(), "Move" | "Rename"));
        effects::host(v, plan.is_some_and(|(_, movement)| movement))?
            .join(&mut result, p.left(plan.map(|(left, _)| left)));
        if let Some(proposed) = plan.and(self.directory.proposed()) {
            result["changes"] = json!(changes::machine(string(&v["target"]), &proposed)?);
            result["operator"] = json!(self.directory.operator());
        }
        self.pending = Some(p);
        Ok(Some(result))
    }
    /// Refus centraux de la lecture seule et du relevé périmé, avec la réponse
    /// complète pour la page.
    fn guarded(&self, action: &str, v: &Value) -> Result<(), String> {
        let unsent = effects::writes(v).then_some(effects::Effect::None);
        self.guard(v)
            .map_err(|e| effects::stamp(response(action, Err(e)), unsent))?;
        if !self.session.perime() || crate::garde::sans_releve(v) {
            return Ok(());
        }
        // Sans session, relire commence par une connexion.
        let next = if self.session.suspendue() { "connect" } else { "reload" };
        let refusal = json!({"action":action,"ok":false,"error":admin::PERIME,"next":next});
        Err(effects::stamp(refusal.to_string(), unsent))
    }
    /// Contrôles communs aux demandes immédiates et aux lectures en tâche de fond.
    /// Une erreur porte la réponse complète, refus ou confirmation à afficher.
    fn admettre(&mut self, action: &str, v: &mut Value) -> Result<(), String> {
        self.session.ecran_off = self.off("keepScreen");
        self.guarded(action, v)?;
        // Une écriture refusée ici n’a rien envoyé, et la page peut le dire.
        let unsent = effects::writes(v).then_some(effects::Effect::None);
        match self.review(v) {
            Ok(Some(prompt)) => Err(response("Confirmation", Ok(prompt))),
            Err(e) => Err(effects::stamp(self.refuse(action, e), unsent)),
            _ => Ok(()),
        }
    }
    /// Le journal des interventions voit passer chaque demande et sa réponse.
    /// Aucun chemin de `process` ne peut l’oublier ni dépendre de lui.
    pub fn handle(&mut self, v: Value, gui: &dyn Ecran, active: &AtomicU8) -> String {
        self.studio.book.journal.off = self.off("operationJournal");
        let montrer = !self.off("secondWindow") && !self.studio.book.journal.off;
        self.studio.book.journal.suivre(montrer);
        self.directory.undo_off = self.off("adUndo");
        let watch = self.studio.book.journal.watch(&v);
        let reply = self.process(v, gui, active);
        self.studio.book.journal.settle(watch, &reply, error_status);
        crate::taskbar::allow(|key| self.off(key));
        reply
    }
    fn process(&mut self, mut v: Value, gui: &dyn Ecran, active: &AtomicU8) -> String {
        self.expire();
        let mut action = string(&v["action"]).to_owned();
        if !self.started && action != "Init" {
            return response(&action, Err("Initialisez la fenêtre.".into()));
        }
        // Ces deux demandes passent devant une confirmation ouverte et l’annulent.
        match action.as_str() {
            "ReadOnly" => return response(&action, self.set_read_only(&v)),
            "Mask" => return response(&action, self.mask()),
            _ => (),
        }
        if let Err(reply) = self.guarded(&action, &v) {
            return reply;
        }
        let mut recovery = None;
        if action == "Decision" {
            let Some(mut p) = self.pending.take() else {
                return response(
                    "Decision",
                    Err("Aucune opération en attente de confirmation. Relisez l’état avant de recommencer.".into()),
                );
            };
            action = string(&p.request["action"]).into();
            recovery = p.recovery.take();
            match p.decide(&v) {
                Ok(original) => v = original,
                Err((why, message)) => {
                    if matches!(action.as_str(), "Move" | "Rename") {
                        self.directory.clear_plans()
                    }
                    if action == "Admin" {
                        self.session.oublier_geste()
                    }
                    return json!({"action":action,"ok":false,"error":message,"decision":why,
                        "effect":effects::Effect::None.key()})
                    .to_string();
                }
            }
            // La demande confirmée repasse par le refus central.
            if let Err(reply) = self.guarded(&action, &v) {
                self.cancel_plans();
                return reply;
            }
            // Une confirmation AD ne fige pas les autorisations de l’aperçu.
            if recovery.is_some() {
                if let Err(reason) = self.check_features(&mut v) {
                    self.cancel_plans();
                    return effects::stamp(response(&action, Err(reason)), Some(effects::Effect::None));
                }
            }
        } else {
            let unsent = effects::writes(&v).then_some(effects::Effect::None);
            if self.pending.is_some() {
                let busy = Err("Terminez d’abord la confirmation affichée.".into());
                return effects::stamp(response(&action, busy), unsent);
            }
            if let Err(reply) = self.admettre(&action, &mut v) {
                return reply;
            }
        }
        if matches!(action.as_str(), "Api" | "Admin" | "ApiLogout") {
            let receipt = self.studio.book.begin(&v);
            let reset = action == "ApiLogout"
                || matches!(string(&v["op"]), "probe" | "connect" | "kept" | "SetupTLS");
            let effacees = action == "Admin"
                && (v["op"] == "LocalErase" || v["op"] == "LocalClear" && v["part"] == "console");
            if action == "Admin" && v["op"] == "LocalClear" && v["part"] == "interventions" {
                // L’effacement peut réussir même si la relecture des catégories échoue.
                // Fermer la copie dès la demande admise, avant une autre commande en file.
                self.studio.book.journal.suivre(false);
                self.seconde.actualiser(self);
            }
            let previous = self.session.revision;
            self.session.sends_off = self.off("sendReceipts");
            self.session.back_off = self.off("rollback");
            self.session.preflight_off = self.off("preflight");
            self.session.wads_off(self.off("wadsCheck"));
            self.session.campagne_off = self.off("campaignKeep");
            let response = self
                .session
                .handle_with_metrics(v, self.root, gui, active, || {
                    crate::domenia::desk::saved_metrics(&mut self.directory, &self.disabled)
                });
            if reset || previous != self.session.revision {
                self.simulation = Default::default();
            }
            let closed = previous != 0 && self.session.revision == 0;
            if closed || action == "ApiLogout" {
                self.directory.reset_laps();
            }
            if effacees {
                // Les commandes tenues en mémoire réécriraient le fichier effacé.
                self.console = Default::default();
            }
            if reset || closed {
                self.directory.clear_plans();
            }
            self.suivre_releve();
            // Une connexion refusée sans session ouverte ne change ni compte ni
            // relevé. L’import affiché dans Configuration portable reste donc valable.
            if action == "ApiLogout" {
                self.studio.forget();
            } else if closed || (reset && previous != self.session.revision) {
                self.studio.change_context();
            }
            if let Some(ticket) = receipt {
                let r = serde_json::from_str::<Value>(&response).unwrap_or_default();
                self.studio
                    .book
                    .finish(ticket, Some(if r["ok"] == true { &r["data"] } else { &r }));
            }
            return response;
        }
        let now = Instant::now();
        let area = phase(&action);
        if !area.is_empty() {
            diagnostics::event(area, "start", 0, None)
        }
        // Un arrêt déjà demandé pour cette opération reste acquis.
        let _ = active.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst);
        let stop = || active.load(Ordering::SeqCst) == 2;
        let mut progress = |p: Value| {
            let _ = gui.send(response("Progress", Ok(p)));
        };
        let receipt = self.studio.book.begin(&v);
        let watch = effects::writes(&v).then(effects::watch);
        let result = self.execute(&action, &mut v, &stop, &mut progress, recovery);
        let effect = watch.and_then(|_running| effects::outcome(&result));
        if let Some(ticket) =
            receipt.filter(|_| !result.as_ref().is_ok_and(|d| d["cancelled"] == true))
        {
            let settled = effect.map(|e| json!({"effect":e.key()}));
            self.studio
                .book
                .finish(ticket, result.as_ref().ok().or(settled.as_ref()));
        }
        if let Some(Value::String(password)) = v.get_mut("password") {
            use zeroize::Zeroize;
            password.zeroize();
        }
        if !area.is_empty() {
            diagnostics::event(
                area,
                if stop() {
                    "stopped"
                } else if let Err(error) = &result {
                    error_status(error)
                } else {
                    "ok"
                },
                now.elapsed().as_millis(),
                None,
            )
        }
        active.store(0, Ordering::SeqCst);
        let reply = match result {
            Err(reason) => self.refuse(&action, reason),
            done => response(&action, done),
        };
        effects::stamp(reply, effect)
    }
    /// Un profil modifié par une autre fenêtre ferme la session, quelle que soit
    /// l’action qui s’en aperçoit. Les autres refus la laissent ouverte.
    fn refuse(&mut self, action: &str, reason: String) -> String {
        if reason != admin::PROFILE_CHANGED {
            return response(action, Err(reason));
        }
        self.rompre(action, reason)
    }
    /// Fermer la session et rendre la réponse qui le dit à la page. Une session
    /// expirée laisse son relevé, un profil modifié ne laisse rien.
    fn rompre(&mut self, action: &str, reason: String) -> String {
        if reason == admin::PROFILE_CHANGED {
            self.session = Default::default();
        } else {
            self.session
                .suspendre(crate::http::cause::Cause::of("session"), &reason);
        }
        if !self.session.perime() {
            self.studio.change_context();
        }
        self.simulation = Default::default();
        self.directory.clear_plans();
        let mut reply =
            json!({"action":action,"ok":false,"error":reason,"closed":true,"next":"connect"});
        self.session.marquer(&mut reply);
        reply.to_string()
    }
    /// Aperçus qu’un changement de compte abandonne, par type, sans nom ni cible.
    fn waiting(&mut self) -> Vec<&'static str> {
        let mut out: Vec<_> = self.directory.waiting().into_iter().collect();
        out.extend(self.studio.waiting());
        out.extend(self.session.waiting());
        out.extend(self.simulation.waiting().then_some("Réparation simulée"));
        out
    }
    /// Un relevé qui devient périmé retire les demandes préparées d’après lui, une
    /// seule fois : l’annuaire peut en préparer d’autres ensuite.
    fn suivre_releve(&mut self) {
        let avant = std::mem::replace(&mut self.perime, self.session.perime());
        if self.perime && !avant {
            self.simulation = Default::default();
            self.directory.clear_plans();
        }
    }
    /// Relevé affiché que le technicien peut vouloir garder sur ce PC.
    fn a_garder(&self) -> Option<crate::releves::Releve> {
        self.session.a_garder().filter(|_| !self.off("keepFleet"))
    }
    fn off(&self, id: &str) -> bool {
        prefs::cut(&self.disabled, id)
    }
    fn execute(
        &mut self,
        action: &str,
        v: &mut Value,
        stop: &(dyn Fn() -> bool + Sync),
        progress: &mut dyn FnMut(Value),
        mut recovery: Option<Value>,
    ) -> Data {
        match action {
            "Init" => self.init(),
            "Detacher" => self.seconde.ouvrir(self, v),
            "RepairHost" => {
                self.session.identity()?;
                self.simulation
                    .run(v, &self.session.hosts, self.session.revision)
            }
            "KeptFleet" if self.off("keepFleet") => {
                Err("Fonction désactivée dans la configuration.".into())
            }
            "KeptFleet" => self.session.veille(),
            "Summaries" => self.session.resumes(v),
            "AppState" => Ok(crate::etat::read(&self.session.hosts, !self.off("certDates"))),
            "OpenMaster" => crate::master::refused_folder()
                .ok_or_else(|| "Aucun fichier maître refusé depuis l’ouverture de WAPTEXT.".to_owned())
                .and_then(open_folder)
                .map(|()| json!({"message":"Ouverture demandée dans l’Explorateur."})),
            "OpenGuide" => crate::aide::open(self.root, string(&v["guide"])),
            "NewsSeen" => crate::aide::seen(),
            "LiveHardware" | "RemoteDesktop" => {
                self.session.identity()?;
                let request = ops::hardware_request(v, &self.session.hosts, self.session.revision)?;
                self.directory.support(&request, false, stop, progress)
            }
            "DirectoryAccount" => {
                crate::domenia::finder::run(v, &mut |req| self.directory.browse(req, stop))
            }
            #[cfg(windows)]
            "CreateHours" => crate::schedule::save(v),
            "Waves" => {
                self.session.identity()?;
                crate::waves::prepare(v, &self.session.hosts, self.session.revision)
            }
            "Link" => crate::lien::handle(
                v,
                &self.session.hosts,
                self.session.revision,
                &|id| self.off(id),
            ),
            "Console" => {
                let owner = if self.session.revision == 0 {
                    None
                } else {
                    Some(self.session.identity()?)
                };
                let mut data = crate::commands::run_with(
                    string(&v["line"]),
                    &self.session.hosts,
                    self.session.revision,
                    owner.as_ref(),
                    false,
                    &|id| self.off(id),
                )?;
                // L’aide ouverte par un clic n’est pas une saisie du technicien.
                if let Some(owner) = owner.filter(|_| v["auto"] != true && !self.off("consoleHistory")) {
                    if let Err(e) = self.console.add(string(&v["line"]), &owner) {
                        data["history"] = json!(format!("Historique non gardé. {e}"));
                    }
                }
                Ok(data)
            }
            "ConsoleHistory" => {
                let owner = self.session.identity()?;
                self.console.run(string(&v["op"]), &owner)
            }
            "Studio" => {
                if matches!(string(&v["module"]), "Reglages" | "Pack") {
                    self.studio.owner = self.session.identity().ok();
                }
                if v["module"] == "Annuaire" && v["form"]["op"] == "open" {
                    self.studio.directory.allow_default =
                        !crate::domenia::desk::blocked("deskBase", |id| self.off(id));
                }
                // Seules les listes qui alimentent les copies privées demandent le responsable.
                let managers = v["module"] == "Annuaire"
                    && !self.off("adCopyManagers")
                    && matches!(
                        string(&v["form"]["op"]),
                        "list" | "find" | "refresh" | "ldapSearch" | "reopenSearch"
                            | "deskScopeRead" | "deskCensusStart" | "deskCensusResume"
                            | "deskCensusSync" | "deskCensusNext"
                    );
                let mut result =
                    self.studio
                        .run(v, &self.session.hosts, self.session.revision, &mut |req| {
                            if matches!(
                                string(&req["action"]),
                                "DirectoryRecover"
                                    | "DirectoryPassword"
                                    | "DirectoryMembership"
                                    | "DirectoryEdit"
                                    | "DirectoryGroup"
                                    | "DirectoryArrival"
                            ) {
                                // Seule la décision native peut armer une écriture sur
                                // la fiche exacte présentée au technicien.
                                if recovery.take().as_ref() != Some(req) {
                                    return Err(
                                        "Confirmation de la fiche absente ou expirée.".into()
                                    );
                                }
                                return self.directory.recorded_recovery(req, stop);
                            }
                            if req["action"] == "DirectoryEditInspect" {
                                return self.directory.inspect_edit(req, stop);
                            }
                            if req["action"] == "DirectoryArrivalInspect" {
                                return self.directory.inspect_arrival(req, stop);
                            }
                            if req["action"] == "DirectoryGroupInspect" {
                                return self.directory.inspect_group(req, stop);
                            }
                            if req["action"] == "DirectoryMembershipCheck" {
                                return self.directory.membership_check(req, stop);
                            }
                            if req["ldap"].is_string()
                                && prefs::cut(&self.disabled, "ldapSearch")
                            {
                                return Err(
                                    "Recherche LDAP désactivée dans la configuration.".into()
                                );
                            }
                            if req["action"] == "DirectoryDelegation" {
                                return self.directory.read_delegation(req, stop);
                            }
                            if req["action"] == "DirectoryField" {
                                return self.directory.read_field(req, stop);
                            }
                            if req["action"] == "DirectoryHealth" {
                                return self.directory.read_health(req, stop);
                            }
                            if req["action"] == "DirectoryRecycle" {
                                return self.directory.read_recycle(req, stop);
                            }
                            if req["action"] == "DirectoryPolicy" {
                                return self.directory.read_policy(req, stop);
                            }
                            if req["action"] == "DirectoryLockouts" {
                                return self.directory.lockouts(req, stop);
                            }
                            if req["action"] == "DirectoryChanges" {
                                return self.directory.changes(req, stop);
                            }
                            if req["action"] == "DirectoryDesk" {
                                let maintenance = !prefs::cut(&self.disabled, "adMaintenance");
                                return self.directory.desk_with_policy(req, maintenance);
                            }
                            if req["action"] == "DirectoryRecords" {
                                return self.directory.records(req);
                            }
                            if req["action"] != "DirectoryBrowse" || stop() {
                                return Err("Consultation interrompue.".into());
                            }
                            self.directory.browse_for_copy(req, stop, managers)
                        })?;
                // Réglages et Configuration portable changent les mêmes
                // interrupteurs que SaveStyle. Rust et la page suivent ensemble.
                if result["prefs"]["style"].is_object() {
                    self.suivre(&mut result["prefs"]["style"]);
                }
                // Le référentiel reste natif. Seuls les champs de site modifiés
                // repartent vers les mêmes lignes, sans remplacer le relevé ou les lots.
                if let Some(cfg) = result.as_object_mut().and_then(|r| r.remove("savedSites")) {
                    result["sitesSaved"] = json!(true);
                    if !self.session.hosts.is_empty() {
                        result["siteChanges"] =
                            crate::studio::locations::refresh(&cfg, &mut self.session.hosts);
                    }
                }
                // Seule la boîte Windows choisit le fichier. Le contenu ne repasse pas par la WebView.
                if let Some(Value::String(text)) =
                    result.as_object_mut().and_then(|r| r.remove("export"))
                {
                    #[cfg(windows)]
                    {
                        let outcome =
                            crate::desktop::run(&json!({"action":"AtelierSave","text":text}), &[])?;
                        result["message"] = outcome["message"].clone();
                    }
                    #[cfg(not(windows))]
                    {
                        drop(text);
                        return Err("Export disponible sous Windows.".into());
                    }
                }
                if v["module"] == "ClientWapt" && !self.off("certDates") {
                    let network = v["form"]["op"] == "dates";
                    result["certificates"] = json!(crate::profile::certificates(network));
                }
                Ok(result)
            }
            "RefreshAdMetrics" => {
                if self.session.revision == 0
                    || v["revision"].as_u64() != Some(self.session.revision)
                {
                    return Err("Le parc a changé. Rechargez la supervision.".into());
                }
                self.session.identity()?;
                let off = |id: &str| prefs::cut(&self.disabled, id);
                self.studio.directory.refresh_metrics(
                    string(&v["family"]),
                    &self.session.hosts,
                    off,
                    &mut |req| {
                        if stop() {
                            return Err("Relevé interrompu.".into());
                        }
                        match string(&req["action"]) {
                            "DirectoryDesk" => {
                                self.directory.desk_with_policy(req, !off("adMaintenance"))
                            }
                            "DirectoryBrowse"
                                if v["family"] == "widgets"
                                    && req["op"] == "list"
                                    && req["ldap"].is_string() =>
                            {
                                self.directory.browse(req, stop)
                            }
                            _ => Err("Lecture de supervision inconnue.".into()),
                        }
                    },
                )
            }
            "SupervisionDemo" if self.session.revision == 0 => {
                Ok(json!({"hosts":crate::terminal::demo()}))
            }
            "SaveSupervision" | "ExportPresentation" => {
                if v["revision"].as_u64() != Some(self.session.revision) {
                    return Err("Le parc a changé. Rouvrez la supervision.".into());
                }
                if self.session.revision == 0 {
                    if action != "ExportPresentation" || v["demo"] != true {
                        return Err("Ouvrez une session pour conserver vos tableaux.".into());
                    }
                    v["report"]
                        .as_object_mut()
                        .ok_or("Présentation absente.")?
                        .insert("source".into(), json!("Démonstration · données fictives"));
                } else {
                    let owner = self.session.identity()?;
                    if action == "SaveSupervision" {
                        let mut saved = prefs::save_supervision(v, &owner)?;
                        if saved["conflict"] != true && !self.off("boardVersions") {
                            // Les tableaux sont enregistrés. Une version non gardée se dit, sans les annoncer perdus.
                            let at = ops::stamp(time::OffsetDateTime::now_utc());
                            if let Err(why) = crate::tableaux::record(&owner, &v["previous"], &v["supervision"], &at) {
                                saved["versionsIssue"] = json!(why);
                            }
                        }
                        return Ok(saved);
                    }
                }
                let format = string(&v["format"]);
                // Le dialogue Windows ne connaît que l’extension du fichier.
                let kind = match format {
                    "html" | "pdf" | "xlsx" | "csv" | "pptx" => format,
                    "boardCsv" => "csv",
                    "boardHtml" => "html",
                    _ => return Err("Format de présentation inconnu.".into()),
                };
                let (report, board) = (&v["report"], kind != format);
                let extra = report["sections"] == true || report["charts"] == true || v["single"] == true;
                if self.off(if board { "boardFiles" } else { "slides" }) || extra && self.off("slideFiles") || v.get("letters").is_some() && self.off("slideAnon") {
                    return Err(OFF.into());
                }
                let bytes = crate::presentation_export::build(format, report)?;
                crate::desktop::export_apres_choix(kind, &bytes, || {
                    if let Some(letters) = v.get("letters").filter(|_| self.session.revision != 0) {
                        let at = ops::stamp(time::OffsetDateTime::now_utc());
                        crate::tableaux::remember(&self.session.identity()?, string(&report["title"]), letters, &at)?;
                    }
                    Ok(())
                })
            }
            "BoardMemory" => crate::tableaux::read(&self.session.identity()?, v),
            "SavePins" => prefs::save_pins(v, &self.session.identity()?),
            "SaveViews" if v.get("postes").is_some() && self.off("hostViews") => {
                Err("Fonction désactivée dans la configuration.".into())
            }
            "Notes" => crate::carnet::note(&self.session.identity()?, v),
            "Warranties" => crate::carnet::warranty(&self.session.identity()?, v),
            "Solutions" => crate::carnet::solutions(&self.session.identity()?, v),
            "SaveViews" => prefs::save_views(v),
            "SaveStyle"
                if [("mask", "mask"), ("density", "comfort"), ("text", "comfort"), ("contrast", "comfort")]
                    .iter()
                    .any(|(key, name)| v["style"].get(key).is_some() && self.off(name)) =>
            {
                Err("Fonction désactivée dans la configuration.".into())
            }
            "SaveStyle" => {
                let mut saved = prefs::save_style(v)?;
                self.suivre(&mut saved["style"]);
                Ok(saved)
            }
            "LastView" if v["forget"] == true => crate::reprise::oublier().map(|()| json!({})),
            "LastView" if self.off("resume") => {
                Err("Fonction désactivée dans la configuration.".into())
            }
            "LastView" => {
                let serveur = match self.session.server.as_str() {
                    "" => &self.serveur,
                    ouvert => ouvert,
                };
                crate::reprise::garder(serveur, &v["view"]).map(|()| json!({}))
            }
            "CopyLaps" | "Laps" | "ResetLaps" | "Names" | "UseAccount" | "DeleteAccount"
            | "TestAccount" | "SaveAccount" | "SessionAccount" | "FindOU" | "FindName" | "Move"
            | "Rename" | "DirectoryCard" => {
                if matches!(
                    action,
                    "CopyLaps"
                        | "Laps"
                        | "FindOU"
                        | "FindName"
                        | "Move"
                        | "Rename"
                        | "DirectoryCard"
                ) {
                    ops::validate(string(&v["target"]))?;
                }
                if matches!(action, "UseAccount" | "SaveAccount" | "SessionAccount" | "DeleteAccount") {
                    let waiting = self.waiting();
                    if v["preview"] == true {
                        let mut seen = match action {
                            "DeleteAccount" => self.directory.delete_preview(v)?,
                            _ => json!({}),
                        };
                        seen["waiting"] = json!(waiting);
                        return Ok(seen);
                    }
                    // Un aperçu préparé entre la question et l’accord doit être nommé lui aussi.
                    if !waiting.is_empty() && v["abandon"] != json!(waiting) {
                        return Err(format!("Des aperçus sont en attente : {}. Le compte n’a pas changé. Recommencez pour les abandonner.", waiting.join(", ")));
                    }
                }
                let mut result = if matches!(action, "Move" | "Rename") {
                    self.directory.recorded_plan(v)?
                } else if action == "FindOU" && v.get("resumeReceipt").is_some() {
                    self.directory.prepare_remaining_move(v)?
                } else {
                    self.directory.run(v)?
                };
                if matches!(
                    action,
                    "UseAccount"
                        | "SaveAccount"
                        | "SessionAccount"
                        | "DeleteAccount"
                        | "TestAccount"
                ) {
                    result["windowsToken"] = self.directory.windows_token();
                    if action != "TestAccount" {
                        self.fleet.clear();
                        self.session.invalidate_deployment();
                        self.simulation = Default::default();
                        self.studio.change_context();
                    }
                }
                Ok(result)
            }
            "BitLocker" | "BitLockerKey" | "CopyBitLocker" => {
                ops::validate(string(&v["target"]))?;
                crate::directory::bitlocker::sole(&self.session.hosts, string(&v["target"]))?;
                self.directory.run(v)
            }
            #[cfg(windows)]
            "PreviewMenu" => crate::menu::preview_profile(self.root),
            #[cfg(windows)]
            "ApplyMenu" => crate::menu::replace(self.root, string(&v["revision"])),
            #[cfg(windows)]
            "RestoreMenu" => {
                crate::menu::apply(self.root, "restore", Some(&crate::native::pick("backup")?))
            }
            "ExportTable" if self.off("tableExport") => {
                Err("Fonction désactivée dans la configuration.".into())
            }
            "ExportTable" => crate::desktop::export_table(v),
            #[cfg(windows)]
            "BuildWapt" | "SignWapt" | "UploadWapt" | "Inspect" => {
                crate::workshop::run(action, &|name, version| self.session.published(name, version))
            }
            #[cfg(windows)]
            "Paste" | "Copy" | "AtelierCopy" | "ImportList" | "ExportFleet" | "SaveList"
            | "AtelierSave" => crate::desktop::run(v, &self.fleet),
            "PingBatch" => self.directory.support(v, false, stop, progress),
            "Network" | "Ping" | "Fleet" | "Share" | "Service" | "StartService"
            | "RestartService" | "Restart" | "Diagnostic" | "Cache" | "OpenCache" | "Journaux"
            | "OpenLogs" | "Services" | "ChangeService"
            | "Sessions" | "SessionMessage" | "CloseSession" | "PlanRestart" | "CancelRestart"
            | "Trust" | "Admins" | "Policies" | "RefreshPolicies" | "Crashes" | "LastStart"
            | "SeriesStates" | "SeriesRestart" | "SeriesSessions" | "QuickCheck"
            | "Protection" | "Profiles" | "PurgeCache" => {
                let local = if action == "Fleet" {
                    self.fleet.clear();
                    ops::only_local(string(&v["text"]))
                } else if ops::many(action) {
                    false
                } else {
                    let (pc, local) = ops::support_target(action, string(&v["target"]))?;
                    diagnostics::event("target", if local { "local" } else { "network" }, 0, None);
                    if action == "RestartService" && v["repair"] == true {
                        self.session.identity()?;
                        let exact = crate::repair::restart_request(
                            v,
                            &self.session.hosts,
                            self.session.revision,
                        )?;
                        // Vérifier de nouveau le service et la file après la décision humaine.
                        let service = self.directory.service_status(Some(&pc))?;
                        if service["state"] != "En cours d’exécution" {
                            return Err("État du service modifié. Contrôlez-le à nouveau.".into());
                        }
                        let inventory = self.session.api(
                            json!({"op":"inventory","arg":exact["uuid"]}),
                            self.root,
                            stop,
                            &mut *progress,
                        )?;
                        crate::repair::verify_activity(&inventory, &exact)?;
                    }
                    if action == "Service" {
                        if stop() {
                            return Err("Contrôle interrompu.".into());
                        }
                        return self
                            .directory
                            .service_status((!local).then_some(pc.as_str()));
                    }
                    v["ip"] = if pc.eq_ignore_ascii_case(&self.initial.0)
                        && (action == "Network" || v["ip"] == true)
                    {
                        json!(self.initial.1)
                    } else {
                        json!("")
                    };
                    v["target"] = json!(pc);
                    local
                };
                let mut data = self.directory.support(v, local, stop, progress)?;
                if action == "Fleet" {
                    self.fleet = data["rows"].as_array().cloned().unwrap_or_default();
                }
                if action == "Restart" {
                    self.directory.clear_plans()
                }
                self.seat(action, string(&v["target"]), &data);
                if action == "Policies" {
                    data["links"] = self.links(string(&v["target"]), &data, stop);
                }
                Ok(data)
            }
            _ => Err("Commande indisponible.".into()),
        }
    }
}
#[cfg(test)]
mod garde;
#[cfg(all(test, not(windows)))]
mod conserve;
#[cfg(all(test, not(windows)))]
mod perime;
#[cfg(test)]
mod poste;
#[cfg(test)]
mod interrupteurs;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_confirmation_is_bound_to_the_native_card() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        let (tx, _) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let row = json!({"kind":"user","name":"Exemple","account":"exemple",
            "id":"a1111111-2222-4333-8444-555555555555",
            "dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),
            "flags":512,"enabled":true,"locked":true,"lockout":"7777"});
        let msg = |form: Value| {
            json!({"action":"Studio","module":"Annuaire","form":form,
            "target":"AUTRE","revision":0,"selected":[]})
        };
        let command = msg(json!({"op":"accountUnlock"}));
        assert!(host.review(&mut command.clone()).is_err());
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
        ] {
            host.studio
                .run(&msg(form), &[], 0, &mut |q| {
                    assert_eq!(q["action"], "DirectoryBrowse");
                    Ok(json!({"op":q["op"],"base":q["base"],"rows":[row]}))
                })
                .unwrap();
        }
        let mut forged = command.clone();
        forged["form"]["dn"] = row["dn"].clone();
        assert!(host.review(&mut forged).is_err());
        let prompt: Value = serde_json::from_str(&host.handle(command, &tx, &flag)).unwrap();
        assert_eq!(prompt["action"], "Confirmation");
        let question = string(&prompt["data"]["question"]);
        assert!(question.contains("exemple") && !question.contains("AUTRE"));
        let p = host.pending.as_ref().unwrap();
        assert_eq!(p.recovery.as_ref().unwrap()["object"], row);
        assert!(p.request.get("target").is_none());
        let decision =
            json!({"action":"Decision","token":prompt["data"]["token"],"approved":false});
        assert!(host
            .handle(decision.clone(), &tx, &flag)
            .contains("annulée"));
        assert!(host
            .handle(decision, &tx, &flag)
            .contains("Aucune opération"));
        assert!(matches!(
            crate::route(r#"{"action":"DirectoryRecover"}"#),
            crate::Route::Local(_)
        ));
    }
    /// La page masque ce qui est coupé. Rust le refuse aussi, d’où que vienne la demande.
    #[test]
    fn directory_search_and_links_follow_the_switches() {
        let mut host = Controller::new(
            Path::new("."),
            Launch {
                link: "poste PC-01".into(),
                ..Launch::default()
            },
        );
        let (tx, _) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let start: Value =
            serde_json::from_str(&host.handle(json!({"action":"Init"}), &tx, &flag)).unwrap();
        assert_eq!(start["data"]["link"], "poste PC-01");
        assert!(host.link.is_empty());
        for (off, allowed) in [
            (&[][..], true),
            (&["quickAccounts"], false),
            (&["Annuaire"], false),
        ] {
            host.disabled = json!(off);
            let got = host
                .review(&mut json!({"action":"DirectoryAccount","op":"find"}))
                .is_ok();
            assert_eq!(got, allowed, "{off:?}");
        }
        for (off, allowed) in [(&[][..], true), (&["links"], false), (&["Depot"], false)] {
            host.disabled = json!(off);
            let answer = host.handle(
                json!({"action":"Link","op":"open","text":"open Depot"}),
                &tx,
                &flag,
            );
            assert_eq!(answer.contains(r#""ok":true"#), allowed, "{off:?} {answer}");
        }
    }
    #[cfg(not(windows))]
    #[test]
    fn changement_de_compte_efface_le_bilan_seulement_si_accepte() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        host.fleet.push(json!({"post":"PC-TEST"}));
        let (tx, _) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let reject = host.handle(json!({"action":"UseAccount","id":"incorrect"}), &tx, &flag);
        assert_eq!(serde_json::from_str::<Value>(&reject).unwrap()["ok"], false);
        assert_eq!(host.fleet.len(), 1);
        let ok = host.handle(
            json!({"action":"UseAccount","id":"",
            "windowsToken":{"elevated":true,"localAdmin":true}}),
            &tx,
            &flag,
        );
        let reply = serde_json::from_str::<Value>(&ok).unwrap();
        assert_eq!(reply["ok"], true);
        assert_eq!(
            reply["data"]["windowsToken"],
            json!({
                "user":"","elevated":null,"localAdmin":null,"adminEnabled":null,
                "bookUnreadable":false,"commonBlocked":false
            })
        );
        assert!(host.fleet.is_empty());
    }
    #[test]
    fn labels_filtered() {
        assert_eq!(error_status("Accès WMI refusé. Exemple PC123"), "denied");
        assert_eq!(
            error_status("Nom ou domaine Windows différent"),
            "name_mismatch"
        );
        assert_eq!(error_status("PC123"), "failed");
        assert_eq!(phase("Inventaire"), "");
        assert_eq!(phase("OpenCache"), "cache");
    }
    #[test]
    fn console_and_direct_calls_respect_the_switches_of_the_pages_they_replace() {
        let (tx, _) = std::sync::mpsc::channel();
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        let line = |line: &str| json!({"action":"Console","line":line});
        let plan = line("waves.plan(5,50,\"sites\")");
        for (off, request) in [
            ("names", line("list.convert(\"PC-01 PC-02\")")),
            ("waves", plan.clone()),
            ("Lots", plan),
            ("waves", json!({"action":"Waves"})),
            // L’interface refuse aussi la planification quand la page Lots est masquée.
            ("Lots", json!({"action":"Waves"})),
            // Un poste par site se coupe seul, d’où que vienne la demande.
            ("wavePreview", json!({"action":"Waves","mode":"one"})),
            ("wavePreview", json!({"action":"Admin","op":"CampaignPreview","mode":"one"})),
            ("wavePreview", line("waves.plan(5,50,\"one\")")),
            ("wavePreview", line("campaign.plan(\"demo-outil\",5,50,\"one\")")),
        ] {
            host.disabled = json!([off]);
            let reply = host.handle(request.clone(), &tx, &AtomicU8::new(0));
            let reply: Value = serde_json::from_str(&reply).unwrap();
            assert_eq!(
                reply["error"], "Fonction désactivée dans la configuration.",
                "{off} {request}"
            );
        }
    }
    #[test]
    fn couper_la_mise_de_cote_rend_les_postes_sans_attendre_une_autre_demande() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        let id = "11111111-2222-4333-a111-123456789012";
        host.session.hosts = vec![json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.example.invalid"})].into();
        host.session.set_aside(&json!({"uuids":[id],"reason":"Direction"})).unwrap();
        host.suivre(&mut json!({"disabled":["waves"]}));
        assert_eq!(host.session.hosts[0]["aside"], "Direction");
        host.suivre(&mut json!({"disabled":["setAside"]}));
        assert!(host.session.hosts[0].get("aside").is_none());
    }
    #[cfg(not(windows))]
    #[test]
    fn only_a_voluntary_logout_empties_the_operation_journal() {
        let (tx, _) = std::sync::mpsc::channel();
        for (request, kept) in [
            (
                json!({"action":"UseAccount","id":"","windowsToken":{"elevated":true,"localAdmin":true}}),
                true,
            ),
            (json!({"action":"Api","op":"connect"}), true),
            (json!({"action":"Api","op":"hosts"}), true),
            (json!({"action":"ApiLogout"}), false),
        ] {
            let mut host = Controller::new(Path::new("."), Launch::default());
            host.started = true;
            host.session.revision = 3;
            let ticket = host
                .studio
                .book
                .begin(&json!({"action":"Rename"}))
                .unwrap();
            host.studio.book.finish(ticket, None);
            host.handle(request.clone(), &tx, &AtomicU8::new(0));
            let view = host.studio.book.run(&json!({"op":"pending"})).unwrap();
            let html = string(&view["html"]);
            assert_eq!(html.contains("Renommage"), kept, "{request}");
        }
    }
    /// Le journal lit les vrais textes du contrôleur. Un libellé changé ici sans
    /// lui rangerait une expiration ou un refus parmi les annulations.
    #[test]
    fn le_journal_date_suit_les_issues_du_controleur() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let ask = |host: &mut Controller, v: Value| {
            serde_json::from_str::<Value>(&host.handle(v, &tx, &AtomicU8::new(0))).unwrap()
        };
        let screen = |form: Value| {
            json!({"action":"Studio","module":"Operations","form":form,"selected":[],"revision":0})
        };
        let restart = |host: &mut Controller, approved: bool, minutes: u64| {
            let prompt = ask(host, json!({"action":"Restart","target":"PC-PRIVE"}));
            crate::clock::avancer(Duration::from_secs(60 * minutes));
            let token = &prompt["data"]["token"];
            ask(host, json!({"action":"Decision","token":token,"approved":approved}));
        };
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        restart(&mut host, false, 0);
        restart(&mut host, true, 3);
        ask(&mut host, json!({"action":"Restart","target":"PC PRIVE"}));
        host.disabled = json!(["operationJournal"]);
        restart(&mut host, false, 0);
        assert!(!ask(&mut host, screen(json!({"op":"open"}))).to_string().contains("interventions ·"));
        assert_eq!(ask(&mut host, screen(json!({"op":"journalExport"})))["ok"], false);
        host.disabled = Value::Null;
        let rows = |host: &mut Controller| {
            let view = ask(host, screen(json!({"op":"open"})));
            let html = string(&view["data"]["html"]).to_owned();
            assert!(!html.contains("PRIVE"));
            ["Annulée par l’utilisateur", "Délai de confirmation dépassé", "Demande non valide"]
                .map(|why| html.matches(why).count())
        };
        assert_eq!(rows(&mut host), [1, 1, 1]);
        let mut p = Pending::new(&json!({"action":"Rename"})).unwrap();
        p.challenge = Some("GROUPE".into());
        let decision = json!({"token":p.token,"approved":true,"challenge":"AUTRE"});
        let refusal = p.decide(&decision).unwrap_err();
        assert!(refusal.1.starts_with("Valeur de confirmation incorrecte"));
        // Une déconnexion garde les lignes enregistrées, pas celles de la session.
        ask(&mut host, json!({"action":"ApiLogout"}));
        assert_eq!(rows(&mut host), [1, 1, 1]);
        ask(&mut host, screen(json!({"op":"journalKeep","days":"0"})));
        ask(&mut host, screen(json!({"op":"journalApply"})));
        restart(&mut host, false, 0);
        assert_eq!(rows(&mut host), [1, 0, 0]);
        ask(&mut host, json!({"action":"ApiLogout"}));
        assert_eq!(rows(&mut host), [0, 0, 0]);
    }
    #[test]
    fn les_reglages_de_l_icone_suivent_chaque_demande() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut host = Controller::new(Path::new("."), Launch::default());
        let mut seen = |disabled: Value| {
            host.disabled = disabled;
            host.handle(json!({"action":"Inconnue"}), &tx, &AtomicU8::new(0));
            crate::taskbar::allowed()
        };
        assert_eq!(crate::taskbar::allowed(), 0);
        assert_eq!(seen(Value::Null), 15);
        assert_eq!(seen(json!(["taskReads", "taskThresholds"])), 5);
        assert_eq!(seen(json!(["taskProgress"])), 14);
    }
    #[test]
    fn obsolete_inventory_command_never_reaches_windows() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        let (tx, _) = std::sync::mpsc::channel();
        let reply = host.handle(
            json!({"action":"Inventaire","target":"localhost"}),
            &tx,
            &AtomicU8::new(0),
        );
        let message: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(message["ok"], false);
        assert_eq!(message["error"], "Commande indisponible.");
    }
    #[test]
    fn studio_requires_the_canonical_module_before_feature_checks() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.disabled = json!(["adDesk"]);
        for module in [" Annuaire", "Annuaire ", "Terrain\t"] {
            let mut input =
                json!({"action":"Studio","module":module,"form":{"op":"adCheckpointStart"}});
            assert_eq!(
                host.review(&mut input).unwrap_err(),
                "Nom de module invalide."
            );
        }
    }
    #[test]
    fn edit_confirmation_rejects_missing_or_redirected_challenge() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        let row = json!({"kind":"user","name":"Exemple","account":"exemple",
            "id":"a1111111-2222-4333-8444-555555555555",
            "dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),
            "flags":512,"enabled":true});
        let msg = |form: Value| {
            json!({"action":"Studio","module":"Annuaire","form":form,
            "target":"AUTRE","revision":0,"selected":[]})
        };
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
            json!({"op":"prepareAccountDisable"}),
        ] {
            host.studio.run(&msg(form), &[], 0, &mut |q| {
                if q["action"] == "DirectoryEditInspect" {
                    return Ok(json!({"id":row["id"],"stamp":"36666666-abcd-4555-8666-111111111111:120",
                        "link":"","linkedId":"","before":"512"}));
                }
                assert_eq!(q["action"], "DirectoryBrowse");
                Ok(json!({"op":q["op"],"base":q["base"],"rows":[row]}))
            }).unwrap();
        }
        assert!(host
            .review(&mut msg(json!({"op":"accountDisable","id":"autre"})))
            .is_err());
        for typed in [Value::Null, json!("AUTRE"), json!("exemple")] {
            let prompt = host
                .review(&mut msg(json!({"op":"accountDisable"})))
                .unwrap()
                .unwrap();
            assert_eq!(prompt["challenge"], "exemple");
            let pending = host.pending.take().unwrap();
            assert!(pending.request.get("target").is_none());
            assert_eq!(
                pending.recovery.as_ref().unwrap()["object"]["id"],
                row["id"]
            );
            let decision = json!({"action":"Decision","approved":true,"token":prompt["token"],"challenge":typed});
            assert_eq!(pending.decide(&decision).is_ok(), typed == "exemple");
        }
    }
    #[test]
    fn le_filtre_par_responsable_suit_les_copies_et_l_equipe() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        let request = |manager: &str, what: &str| json!({"action":"Studio","module":"Annuaire",
            "form":{"op":"deskAuditCompare","manager":manager,"what":what},"revision":0,"selected":[]});
        for key in ["adCopyManagers", "adTeam", "adIndex", "adDesk", "Annuaire"] {
            host.disabled = prefs::switched_off(&json!({"enabled":["adCopyManagers"],"disabled":[key]}));
            for mut req in [request("responsable", ""), request("", "manager")] {
                assert!(host.check_features(&mut req).is_err(), "{key}");
            }
        }
        host.disabled = prefs::switched_off(&json!({}));
        assert!(host.check_features(&mut request("responsable", "")).is_err());
        assert!(host.check_features(&mut request("", "moved")).is_ok());
        host.disabled = prefs::switched_off(&json!({"enabled":["adCopyManagers"]}));
        assert!(host.check_features(&mut request("responsable", "")).is_ok());
    }
    #[test]
    fn technical_switches_stop_reading_preview_and_a_waiting_confirmation() {
        let row = json!({"kind":"user","name":"Exemple","account":"exemple",
            "id":"a1111111-2222-4333-8444-555555555555",
            "dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),
            "flags":512,"enabled":true});
        let msg = |form: Value| {
            json!({"action":"Studio","module":"Annuaire","form":form,"revision":0,"selected":[]})
        };
        let reading = json!({"op":"adFieldRead","field":"info"});
        let edit = |field: &str| json!({"op":"prepareDirectoryEdit","field":field,"value":"Après"});
        let mut host = Controller::new(Path::new("."), Launch::default());
        for (feature, form, refused) in [
            ("adFieldRead", reading.clone(), true),
            ("adFieldRead", edit("info"), false),
            ("technicalEdit", reading.clone(), false),
            ("technicalEdit", edit("info"), true),
            ("technicalEdit", edit("extensionAttribute15"), true),
            ("technicalEdit", edit("title"), false),
            ("directoryEdit", reading, false),
            ("directoryEdit", edit("info"), true),
        ] {
            host.disabled = json!([feature]);
            let answer = host.review(&mut msg(form.clone()));
            assert_eq!(answer.is_err(), refused, "{feature} {form}");
        }
        // Un aperçu armé avant la coupure ne franchit plus la confirmation.
        for (name, refused) in [("info", true), ("title", false)] {
            let mut host = Controller::new(Path::new("."), Launch::default());
            for form in [
                json!({"op":"list","kind":"user"}),
                json!({"op":"peek","key":"0"}),
                json!({"op":"detail"}),
                edit(name),
            ] {
                host.studio.run(&msg(form), &[], 0, &mut |q| {
                    if q["action"] == "DirectoryEditInspect" {
                        assert_eq!(q["field"], name);
                        return Ok(json!({"id":row["id"],"stamp":"36666666-abcd-4555-8666-111111111111:120",
                            "link":"","linkedId":"","before":"Avant"}));
                    }
                    assert_eq!(q["action"], "DirectoryBrowse");
                    Ok(json!({"op":q["op"],"base":q["base"],"rows":[row]}))
                }).unwrap();
            }
            assert_eq!(host.studio.directory.technical_plan(), refused);
            host.disabled = json!(["technicalEdit"]);
            let confirm = host.review(&mut msg(json!({"op":"directoryEdit"})));
            assert_eq!(confirm.is_err(), refused, "{name}");
            assert_eq!(host.pending.is_some(), !refused);
            assert!(host
                .review(&mut msg(json!({"op":"cancelEditPlan"})))
                .unwrap()
                .is_none());
        }
    }
    #[test]
    fn exact_group_identifier_is_mandatory_even_after_approval() {
        for input in [
            Value::Null,
            json!(""),
            json!("G-Lecture"),
            json!("g-lecture "),
            json!("g-lecture"),
        ] {
            let mut p = Pending::new(&json!({"action":"Studio"})).unwrap();
            p.challenge = Some("g-lecture".to_owned());
            let v = json!({"action":"Decision","token":p.token,"approved":true,"challenge":input});
            assert_eq!(p.decide(&v).is_ok(), input == "g-lecture");
        }
        for (feature, actions) in [
            ("userMove", ["prepareUserMove", "userMove"]),
            ("groupMove", ["prepareGroupMove", "groupMove"]),
            ("accountHarden", ["prepareAccountHarden", "accountHarden"]),
            (
                "accountEnforceExpiry",
                ["prepareAccountEnforceExpiry", "accountEnforceExpiry"],
            ),
            ("adCensus", ["deskCensusExport", "deskCensusExportSave"]),
            ("adIndex", ["deskCensusOpen", "deskCensusPlan"]),
            ("adCensus", ["deskCensusPlanApply", "deskCensusNext"]),
            ("adIndex", ["deskCensusStop", "deskCensusStopApply"]),
            ("adMaintenance", ["deskBackupTrim", "deskBackupTrimApply"]),
            ("directoryEdit", ["prepareDirectoryEdit", "directoryEdit"]),
            (
                "accountDisable",
                ["prepareAccountDisable", "accountDisable"],
            ),
            ("accountExpiry", ["prepareAccountExpiry", "accountExpiry"]),
            (
                "accountForceChange",
                ["prepareAccountForceChange", "accountForceChange"],
            ),
            ("ouCreate", ["prepareOuCreate", "ouCreate"]),
            ("ouDelete", ["prepareOuDelete", "ouDelete"]),
            ("groupDelete", ["prepareGroupDelete", "groupDelete"]),
            ("groupCreate", ["prepareGroupCreate", "groupCreate"]),
            ("accountCreate", ["prepareAccountCreate", "accountCreate"]),
            ("accountCreate", ["arrivalField", "arrivalGroups"]),
            ("accountCreate", ["arrivalOpen", "arrivalReport"]),
            ("groupAdd", ["arrivalGroups", "groupAdd"]),
            ("adMembershipBatch", ["arrivalGroups", "adLinkReview"]),
            ("accountDeparture", ["departureRead", "departureDisable"]),
            ("accountDeparture", ["departureGroups", "departureReport"]),
            ("nestedGroups", ["departureRead", "departureDisable"]),
            ("adTeam", ["departureRead", "departureGroups"]),
            ("groupAlign", ["alignOpen", "alignPrepare"]),
            ("nestedGroups", ["alignPair", "alignRead"]),
            ("adMembershipBatch", ["alignPrepare", "adLinkReview"]),
            ("adDesk", ["alignModelKeep", "alignModelDrop"]),
            ("adPaste", ["adListRead", "adListReport"]),
            ("adSelection", ["adListRead", "adListRecall"]),
            ("adDesk", ["adListSave", "adListForget"]),
            ("accountDisable", ["departureDisable", "accountDisable"]),
            ("groupRemove", ["departureGroups", "groupRemove"]),
            ("adMembershipBatch", ["departureGroups", "adLinkReview"]),
            ("adProcedures", ["deskProcedures", "deskProcedureUse"]),
            ("adSupervision", ["deskSupervision", "deskWidgetRefresh"]),
            ("adProbes", ["deskProbes", "deskProbeRun"]),
            ("adColumns", ["adColumnsUse", "adColumnsRestore"]),
            ("adColumns", ["adColumnsSave", "adColumnsDelete"]),
            ("adCensus", ["deskCensusStart", "deskCensusSaveApply"]),
            ("adShare", ["deskShareExport", "deskShareImportApply"]),
            ("adMaintenance", ["deskBundleExport", "deskBundleImport"]),
            ("adColumns", ["deskBundleApply", "deskBundleSave"]),
            ("adMembershipBatch", ["adLinkQueue", "adLinkReview"]),
            ("adRetire", ["adRetireUnit", "adRetireAccount"]),
            ("adRetire", ["adRetireDisable", "adRetireUndo"]),
            ("accountDisable", ["adRetireDisable", "adPlanDisable"]),
            ("ouDelete", ["adRetireUndo", "prepareOuDelete"]),
            ("adPerformance", ["adTimingsClear", "adTimingsExport"]),
            ("objectHistory", ["adTimeline", "adTimeline"]),
            ("adDesk", ["adTimeline", "deskSave"]),
            ("adIndex", ["adTimeline", "deskAudit"]),
            ("adHealth", ["adHealth", "adHealthCompare"]),
            ("adGaps", ["adGaps", "adGapsShow"]),
            ("adGaps", ["adGapsRead", "adGapsHosts"]),
            ("Annuaire", ["adGapsSource", "adGapsHosts"]),
            ("adHealth", ["adHealthLive", "adHealthCompare"]),
            ("leafDelete", ["adRetireLeaf", "leafDelete"]),
            ("adRetire", ["adRetireLeaf", "leafDelete"]),
            ("adPolicy", ["adPolicy", "adPolicyCompare"]),
            ("adTeam", ["adTeam", "adTeam"]),
            ("adGroupUse", ["adGroupUse", "adGroupUse"]),
            ("adDelegation", ["adGroupUse", "adDelegation"]),
            ("privileges", ["adGroupUse", "adDelegation"]),
            ("adUnitPolicy", ["adUnitPolicy", "adUnitCompare"]),
            ("adRecycle", ["adRecycle", "adRecycleRead"]),
            ("adRecycle", ["prepareRecycleRestore", "recycleRestore"]),
            ("recycleRestore", ["prepareRecycleRestore", "recycleRestore"]),
            ("adSeries", ["adPlanExpiry", "adResumeSeries"]),
            ("adSeries", ["adCheckpointStart", "adCheckpointRecall"]),
            ("adDesk", ["adCheckpointReview", "adCheckpointForget"]),
            ("adSelection", ["adCheckpointReview", "adCheckpointRecall"]),
            ("adSelection", ["adPlanDisable", "adPlanForceChange"]),
            ("directoryEdit", ["adPrepareDraft", "adDraftNext"]),
            ("adUndo", ["undoRecord", "undoRecord"]),
            ("records", ["undoRecord", "reviewRecord"]),
            ("ldapSearch", ["ldapPreview", "deskBundleImport"]),
            ("adDefault", ["deskBaseAuto", "deskApplyBase"]),
            ("adDefault", ["deskScopeCopy", "deskScopeCensus"]),
            ("adSummary", ["deskScopeArchive", "deskScopeCopy"]),
            ("adSummary", ["deskScopeRead", "deskScopeApply"]),
            ("adCensus", ["deskScopeCensus", "deskCensusStart"]),
            ("adIndex", ["deskScopeRead", "deskScopeApply"]),
            ("adIndex", ["deskScopeCopy", "deskScopeCensus"]),
            ("adCollect", ["deskCampaignName", "deskCampaignSwitch"]),
            (
                "adCollect",
                ["deskCampaignRemove", "deskCampaignRemoveApply"],
            ),
            ("adCollect", ["deskCampaignPage", "deskCollect"]),
            ("adShare", ["deskBundleCheck", "deskBundleStop"]),
            ("adLibrary", ["deskBundleFollow", "deskBundleFollowApply"]),
            ("adIndex", ["deskAuditCompare", "deskCensusSyncApply"]),
            ("adAssignments", ["deskCandidates", "deskUnassign"]),
            ("adAssignments", ["deskLinksOpen", "deskLinksSave"]),
            ("adAssignments", ["deskLinksExport", "deskImportApply"]),
            ("adLibrary", ["deskShareImport", "deskShareImportApply"]),
            ("adMigration", ["deskMigration", "deskMigrationApply"]),
            ("adIndex", ["deskCensusResume", "deskMigrationApply"]),
            (
                "adMaintenance",
                ["deskBackupSettingsApply", "deskBackupRestoreApply"],
            ),
        ] {
            let mut host = Controller::new(Path::new("."), Launch::default());
            host.disabled = json!([feature]);
            for op in actions {
                let mut v =
                    json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":op}});
                assert!(host.review(&mut v).unwrap_err().contains("désactivée"));
            }
        }
        let mut host = Controller::new(Path::new("."), Launch::default());
        for key in ["privileges", "adDelegation"] {
            host.disabled = json!([key]);
            assert!(host.review(&mut json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":"adDelegation"}})).is_err());
        }
        host.disabled = json!(["adProcedures"]);
        for op in [
            "deskProcedureTemplate",
            "deskProcedureApply",
            "deskProcedureRestore",
            "deskProcedureFocus",
            "deskProcedureStep",
            "deskProcedureNote",
            "deskProcedureBefore",
            "deskProcedureAfter",
            "deskProcedureFinish",
        ] {
            let mut v =
                json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":op}});
            assert!(host.review(&mut v).unwrap_err().contains("désactivée"));
        }
        let mut ticket =
            json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":"deskTicket"}});
        assert!(host.review(&mut ticket).unwrap().is_none());

        host.disabled = json!(["adSupervision"]);
        for op in [
            "deskSupervision",
            "deskWidgetCreate",
            "deskWidgetApply",
            "deskWidgetRefresh",
            "deskWidgetRefreshAll",
            "deskWidgetDelete",
            "deskWidgetDeleteApply",
            "deskWidgetOpen",
            "deskWidgetExport",
        ] {
            let mut v =
                json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":op}});
            assert!(host.review(&mut v).unwrap_err().contains("désactivée"));
        }
        let mut probes =
            json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":"deskProbes"}});
        assert!(host.review(&mut probes).unwrap().is_none());

        host.disabled = json!(["adProbes"]);
        for op in [
            "deskProbes",
            "deskProbeCreate",
            "deskProbePreset",
            "deskProbeApply",
            "deskProbeRun",
            "deskProbeRunAll",
            "deskProbeDelete",
            "deskProbeDeleteApply",
            "deskProbeExport",
        ] {
            let mut v =
                json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":op}});
            assert!(host.review(&mut v).unwrap_err().contains("désactivée"));
        }
        let mut supervision = json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":"deskSupervision"}});
        assert!(host.review(&mut supervision).unwrap().is_none());

        host.disabled = json!(["ldapSearch"]);
        let mut refresh = json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":"deskWidgetRefresh"}});
        assert!(host
            .review(&mut refresh)
            .unwrap_err()
            .contains("désactivée"));
        let mut probe_run = json!({"action":"Studio","module":"Annuaire","revision":0,"form":{"op":"deskProbeRun"}});
        assert!(host.review(&mut probe_run).unwrap().is_none());
    }

    #[test]
    fn disabled_map_never_requests_imagery() {
        for key in ["Terrain", "map", "mapOnline"] {
            let mut host = Controller::new(Path::new("."), Launch::default());
            host.disabled = json!([key]);
            for op in ["background", "pan", "zoom"] {
                let mut v = json!({"action":"Studio","module":"Terrain","form":{"op":op,"background":"photo"}});
                assert!(host.review(&mut v).unwrap_err().contains("désactivée"));
            }
        }
    }
    #[test]
    fn cartes_et_copie_de_correctifs_respectent_les_reglages() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        let terrain = |op: &str| json!({"action":"Studio","module":"Terrain","form":{"op":op,"key":"worse"}});
        // Vérifier la décision seule, sans presse-papiers ni lecture Windows.
        for (mut request, keys) in [
            (terrain("figure"), &["Supervision", "slides", "slidePages", "Terrain", "map"][..]),
            (terrain(" layer "), &["siteHeat"]),
            (terrain("batchGo"), &["Lots", "signalLot"]),
            (json!({"action":"Copy","op":"updateBatch"}), &["Applications", "fleetUpdate", "updateBatch"]),
        ] {
            for key in keys {
                host.disabled = json!([key]);
                assert_eq!(host.review(&mut request).unwrap_err(), OFF, "{key}");
            }
            host.disabled = json!([]);
            assert!(host.review(&mut request).unwrap().is_none());
        }
    }
    #[test]
    fn cause_et_lots_de_site_coupes_refuses_ici_aussi() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        for (key, ops) in [("siteCauses", &["step", "focusCause"][..]), ("siteTouches", &["focusService", "back"]), ("signalLot", &["lotsFlags", "batch", "batchGo"])] {
            for op in ops {
                let mut v = json!({"action":"Studio","module":"Terrain","form":{"op":op,"key":"AA"}});
                host.disabled = json!([]);
                assert!(host.review(&mut v).unwrap().is_none(), "{op}");
                host.disabled = json!([key]);
                assert!(host.review(&mut v).unwrap_err().contains("désactivée"), "{op}");
            }
        }
    }
    #[test]
    fn impression_coupee_refusee_pour_la_fiche_de_site() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        let mut v = json!({"action":"Studio","module":"Terrain","form":{"op":"sheet","key":"VA"}});
        assert!(host.review(&mut v).unwrap().is_none());
        host.disabled = json!(["print"]);
        assert!(host.review(&mut v).unwrap_err().contains("désactivée"));
        v["form"]["op"] = json!("site");
        assert!(host.review(&mut v).unwrap().is_none());
    }

    #[test]
    fn confirmation_bound_to_target() {
        let v = json!({"target":"PC-1","action":"Restart","follow":true,"password":"never"});
        let p = Pending::new(&v).unwrap();
        let user = json!({"target":"PC-2","token":p.token,"approved":true,"follow":false});
        let actual = p.decide(&user).unwrap();
        assert_eq!(
            actual,
            json!({"action":"Restart","target":"PC-1","follow":true})
        );
    }
    #[test]
    fn confirmation_refusals() {
        for n in 0..4 {
            let mut p = Pending::new(&json!({"action":"Move","target":"PC-1"})).unwrap();
            let mut v = json!({"approved":true,"token":p.token});
            match n {
                0 => v["token"] = json!("bad"),
                1 => v["approved"] = json!(false),
                2 => v["approved"] = json!("true"),
                _ => p.created -= LIFE,
            }
            assert!(p.decide(&v).is_err());
        }
    }
    #[test]
    fn cancel_cannot_be_replayed() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        let (tx, _) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let q = json!({"action":"RestartService","target":"WX-TEST"});
        let msg: Value = serde_json::from_str(&host.handle(q, &tx, &flag)).unwrap();
        assert_eq!(msg["action"], "Confirmation");
        let d = json!({"action":"Decision","token":msg["data"]["token"],"approved":false});
        assert!(host.handle(d.clone(), &tx, &flag).contains("annulée"));
        assert!(host.handle(d, &tx, &flag).contains("Aucune opération"));
    }

    #[test]
    fn une_connexion_refusee_garde_l_import_affiche() {
        let Some(dossier) = crate::master::dossier_portable(
            "controller::tests::une_connexion_refusee_garde_l_import_affiche",
            r#"{"format":"WAPTEXT-Master-2","sites":{"format":"WAPTEXT-Sites-1","places":[{"label":"Ancien site","town":"","aliases":[],"code":"ZZ"}]}}"#,
        ) else {
            return;
        };
        let mut host = Controller::new(Path::new("."), Launch::default());
        let (tx, _rx) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let mut envoi =
            |v: Value| serde_json::from_str::<Value>(&host.handle(v, &tx, &flag)).unwrap();
        let pack = |form: Value| json!({"action":"Studio","module":"Pack","form":form,"selected":[],"revision":0});
        envoi(json!({"action":"Init"}));
        let ecran = envoi(pack(json!({"op":"loadMap"})));
        assert!(string(&ecran["data"]["html"]).contains("1 site à exporter"));
        let refus = envoi(json!({"action":"Api","op":"connect","server":"https://demo.invalid","user":"pilote","password":"fictif"}));
        assert_eq!(refus["ok"], false);
        let copie = dossier.join("copie.json");
        crate::directory::banc::fichiers::choisir(Some(copie.clone()));
        // Le contenu est montré d’abord. Aucun fichier n’existe avant l’accord.
        let vu = envoi(pack(json!({"op":"exportPortable","sites":"1"})));
        assert_eq!((&vu["data"]["recap"]["places"], &vu["data"]["recap"]["server"]), (&json!(1), &json!(false)));
        assert!(!copie.exists());
        let export = envoi(pack(json!({"op":"save","key":"1"})));
        assert_eq!(export["ok"], true, "{export}");
        for mot in ["pilote", "fictif", "password", "certificat"] {
            assert!(!std::fs::read_to_string(&copie).unwrap().contains(mot), "{mot}");
        }
        // Le même nom ne se remplace pas, et l’aperçu ne sert qu’une fois.
        envoi(pack(json!({"op":"exportPortable","sites":"1"})));
        let avant = std::fs::read(&copie).unwrap();
        crate::directory::banc::fichiers::choisir(Some(copie.clone()));
        assert_eq!(envoi(pack(json!({"op":"save","key":"2"})))["ok"], false);
        assert_eq!(std::fs::read(&copie).unwrap(), avant);
        let texte = std::fs::read_to_string(copie).unwrap();
        assert!(
            texte.contains("Atelier") && !texte.contains("Ancien site"),
            "{} · {texte}",
            export["data"]["message"]
        );
    }

    #[test]
    fn comparer_reprendre_puis_revenir_au_fichier_maitre() {
        let origine = r#"{"format":"WAPTEXT-Master-2","sites":{"format":"WAPTEXT-Sites-1","places":[{"label":"Ancien site","town":"","aliases":[],"code":"ZZ"}]}}"#;
        let Some(dossier) = crate::master::dossier_portable(
            "controller::tests::comparer_reprendre_puis_revenir_au_fichier_maitre", origine) else {
            return;
        };
        let maitre = dossier.join("WAPTEXT-Master.json");
        let mut host = Controller::new(Path::new("."), Launch::default());
        let (tx, _rx) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let mut envoi =
            |v: Value| serde_json::from_str::<Value>(&host.handle(v, &tx, &flag)).unwrap();
        let pack = |form: Value| json!({"action":"Studio","module":"Pack","form":form,"selected":[],"revision":0});
        let lieux = |v: &Value| v["data"]["proposal"]["rows"][1].clone();
        envoi(json!({"action":"Init"}));
        // Un fichier refusé ne propose rien et dit pourquoi.
        for (texte, cause) in [("{", "invalide"), (r#"{"format":"WAPTEXT-Master-9"}"#, "plus récente"), (r#"{"format":"autre"}"#, "invalide")] {
            crate::settings::pack::choisir(texte);
            let refus = envoi(pack(json!({"op":"compareMaster"})));
            assert!(refus["ok"] == false && string(&refus["error"]).contains(cause), "{refus}");
        }
        crate::settings::pack::choisir(r#"{"format":"WAPTEXT-Master-2","sites":{"format":"WAPTEXT-Sites-1","places":[{"label":"Ancien site","town":"","aliases":[],"code":"YY"},{"label":"Nouveau","town":"","aliases":[],"code":"AA"}]}}"#);
        let vu = envoi(pack(json!({"op":"compareMaster"})));
        let r = lieux(&vu);
        assert_eq!((&r["now"], &r["next"], &r["added"], &r["changed"], &r["removed"]), (&json!(1), &json!(2), &json!(1), &json!(1), &json!(0)));
        assert_eq!(std::fs::read_to_string(&maitre).unwrap(), origine);
        // Une autre clé, puis une demande sans aperçu : rien ne part.
        assert_eq!(envoi(pack(json!({"op":"applyMaster","key":"99"})))["ok"], false);
        assert_eq!(envoi(pack(json!({"op":"applyMaster","key":vu["data"]["proposal"]["id"]})))["ok"], false);
        assert_eq!(std::fs::read_to_string(&maitre).unwrap(), origine);
        let vu = envoi(pack(json!({"op":"compareMaster"})));
        let fait = envoi(pack(json!({"op":"applyMaster","key":vu["data"]["proposal"]["id"]})));
        assert_eq!((&fait["ok"], &fait["data"]["sitesSaved"]), (&json!(true), &json!(true)), "{fait}");
        assert!(std::fs::read_to_string(&maitre).unwrap().contains("Nouveau"));
        let copies = fait["data"]["copies"]["rows"].as_array().unwrap().clone();
        assert_eq!((copies.len(), &copies[0]["places"]), (1, &json!(1)));
        // Une fonction coupée ou la lecture seule arrêtent aussi un appel direct.
        for (style, op) in [(json!({"disabled":["masterCopies"]}), "copyMaster"), (json!({"disabled":["masterCompare"]}), "compareMaster")] {
            assert_eq!(envoi(json!({"action":"SaveStyle","style":style}))["ok"], true);
            assert_eq!(envoi(pack(json!({"op":op,"key":copies[0]["name"]})))["ok"], false, "{op}");
        }
        envoi(json!({"action":"SaveStyle","style":{"disabled":[]}}));
        assert_eq!(envoi(pack(json!({"op":"copyMaster","key":"../WAPTEXT-Master.json"})))["ok"], false);
        let retour = envoi(pack(json!({"op":"copyMaster","key":copies[0]["name"]})));
        assert_eq!(lieux(&retour)["removed"], 1);
        // Un réglage enregistré entre l’aperçu et l’accord périme l’aperçu.
        envoi(json!({"action":"SaveStyle","style":{"theme":"dark"}}));
        let refus = envoi(pack(json!({"op":"applyMaster","key":retour["data"]["proposal"]["id"]})));
        assert!(string(&refus["error"]).contains("ont changé"), "{refus}");
        let annuler = envoi(pack(json!({"op":"undoMaster"})));
        assert_eq!(envoi(pack(json!({"op":"applyMaster","key":annuler["data"]["proposal"]["id"]})))["ok"], true);
        assert!(!std::fs::read_to_string(&maitre).unwrap().contains("dark"));
        assert_eq!(envoi(pack(json!({"op":"undoMaster"})))["ok"], false);
        let retour = envoi(pack(json!({"op":"copyMaster","key":copies[0]["name"]})));
        assert_eq!(envoi(pack(json!({"op":"applyMaster","key":retour["data"]["proposal"]["id"]})))["ok"], true);
        let texte = std::fs::read_to_string(&maitre).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&texte).unwrap(), serde_json::from_str::<Value>(origine).unwrap());
    }

    #[cfg(not(windows))]
    fn demande(host: &mut Controller, v: Value) -> Value {
        let (tx, _rx) = std::sync::mpsc::channel();
        serde_json::from_str(&host.handle(v, &tx, &AtomicU8::new(0))).unwrap()
    }

    /// Une seconde fenêtre enregistre un autre serveur dans le même profil Windows.
    #[cfg(not(windows))]
    #[test]
    fn un_profil_change_ferme_la_session_sur_toute_action() {
        if crate::master::dossier_portable(
            "controller::tests::un_profil_change_ferme_la_session_sur_toute_action",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        )
        .is_none()
        {
            return;
        }
        for action in [
            json!({"action":"Admin","op":"Acl"}),
            json!({"action":"Console","line":"help"}),
            json!({"action":"SavePins","pins":[]}),
            json!({"action":"Waves","indices":[0],"revision":3,"mode":"sites","pilot":1,"size":1}),
            json!({"action":"SaveSupervision","revision":3,"boards":[]}),
            json!({"action":"RefreshAdMetrics","revision":3,"family":"widgets"}),
            json!({"action":"RestartService","target":"PC-1","repair":true}),
        ] {
            crate::profile::save("https://alpha.exemple.invalid", "").unwrap();
            let mut host = Controller::new(Path::new("."), Launch::default());
            demande(&mut host, json!({"action":"Init"}));
            host.session = admin::Session::opened("https://alpha.exemple.invalid", "pilote");
            let ticket = host.studio.book.begin(&json!({"action":"Rename"})).unwrap();
            host.studio.book.finish(ticket, None);
            crate::profile::save("https://beta.exemple.invalid", "").unwrap();
            let r = demande(&mut host, action);
            assert_eq!((&r["closed"], host.session.revision), (&json!(true), 0), "{r}");
            // Le suivi garde les résultats à revoir.
            let suivi = host.studio.book.run(&json!({"op":"pending"})).unwrap();
            assert!(string(&suivi["html"]).contains("Renommage"), "{r}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn un_profil_illisible_un_instant_garde_la_session() {
        use std::os::unix::fs::PermissionsExt;
        if crate::master::dossier_portable(
            "controller::tests::un_profil_illisible_un_instant_garde_la_session",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        )
        .is_none()
        {
            return;
        }
        crate::profile::save("https://alpha.exemple.invalid", "").unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        demande(&mut host, json!({"action":"Init"}));
        host.session = admin::Session::opened("https://alpha.exemple.invalid", "pilote");
        let ini = crate::profile::config().unwrap();
        let droits = |m| std::fs::set_permissions(&ini, std::fs::Permissions::from_mode(m)).unwrap();
        for action in [
            json!({"action":"Admin","op":"Acl"}),
            json!({"action":"SavePins","pins":[]}),
        ] {
            droits(0o000);
            let r = demande(&mut host, action);
            assert_eq!((&r["ok"], host.session.revision), (&json!(false), 3), "{r}");
            assert_ne!(r["closed"], true, "{r}");
            droits(0o600);
        }
        assert_eq!(demande(&mut host, json!({"action":"Admin","op":"Acl"}))["ok"], true);
    }

    /// La case coupée vaut aussi pour une demande qui ne vient pas de l’écran.
    #[cfg(not(windows))]
    #[test]
    fn la_case_des_recus_d_envoi_vaut_aussi_dans_la_session() {
        if crate::master::dossier_portable(
            "controller::tests::la_case_des_recus_d_envoi_vaut_aussi_dans_la_session",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        )
        .is_none()
        {
            return;
        }
        crate::profile::save("https://alpha.exemple.invalid", "").unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        let start = demande(&mut host, json!({"action":"Init"}));
        // Un essai n’a pas la fenêtre Windows : la page n’enverra rien pour l’icône.
        assert_eq!(start["data"]["taskbar"], false);
        host.session = admin::Session::opened("https://alpha.exemple.invalid", "pilote");
        for op in ["SendsRead", "SendsPurge", "SendsPurgeConfirm"] {
            for (disabled, refused) in [(json!(["sendReceipts"]), true), (json!([]), false)] {
                host.disabled = disabled;
                let r = demande(&mut host, json!({"action":"Admin","op":op}));
                let off = r["error"] == "Fonction désactivée dans la configuration.";
                assert_eq!((&r["ok"], off), (&json!(false), refused), "{op} {r}");
            }
        }
    }

    /// Vues de Postes coupées : Rust refuse aussi. Les filtres du tableau de bord passent par la même
    /// action et ne sont pas concernés.
    #[cfg(not(windows))]
    #[test]
    fn les_vues_de_postes_se_coupent_dans_rust() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        let view = json!({"action":"SaveViews","postes":{"put":[{"name":"Agence","query":"site:AA"}]}});
        let filters = json!({"action":"SaveViews","views":[]});
        for (disabled, request, refused) in [
            (json!(["hostViews"]), &view, true),
            (json!([]), &view, false),
            (json!(["hostViews"]), &filters, false),
        ] {
            host.disabled = disabled;
            let r = demande(&mut host, request.clone());
            let off = r["error"] == "Fonction désactivée dans la configuration.";
            assert_eq!((&r["ok"], off), (&json!(false), refused), "{r}");
        }
    }

    /// Notes et rappels : le propriétaire vient de la session, la fonction se coupe ici aussi.
    #[cfg(not(windows))]
    #[test]
    fn les_notes_suivent_la_session_et_les_fonctions_actives() {
        if crate::master::dossier_portable(
            "controller::tests::les_notes_suivent_la_session_et_les_fonctions_actives",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        )
        .is_none()
        {
            return;
        }
        let server = "https://alpha.exemple.invalid";
        crate::profile::save(server, "").unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        assert_eq!(demande(&mut host, json!({"action":"Init"}))["data"]["notes"], true);
        let read = json!({"action":"Api","op":"notes"});
        let row = json!({"kind":"host","id":"00000000-0000-4000-8000-000000000001","name":"PC-LAB-0001",
            "label":"pret","text":"Prêté à l’accueil","reminder":"2030-01-02"});
        let set = json!({"action":"Notes","op":"set","revision":0,"row":row,"server":"autre","user":"autre"});
        // Sans session, rien ne s’ouvre et rien ne s’écrit.
        for v in [&read, &set] {
            assert_eq!(demande(&mut host, v.clone())["ok"], false);
        }
        host.session = admin::Session::opened(server, "pilote");
        host.disabled = json!(["Traiter"]);
        for v in [
            &read,
            &set,
            &json!({"action":"Studio","module":"Annuaire","form":{"op":"noteOpen","key":"computer:x"}}),
        ] {
            let r = demande(&mut host, v.clone());
            assert_eq!(r["error"], "Fonction désactivée dans la configuration.", "{r}");
            assert_ne!(r["closed"], true, "{r}");
        }
        host.disabled = json!([]);
        // La lecture seule protège le parc. Une note reste sur ce PC.
        host.read_only = true;
        let kept = demande(&mut host, set.clone());
        assert_eq!(kept["data"]["revision"], 1, "{kept}");
        assert_eq!(demande(&mut host, read.clone())["data"]["rows"], kept["data"]["rows"]);
        let late = demande(&mut host, set);
        assert!(string(&late["error"]).contains("autre fenêtre"), "{late}");
        assert_eq!(host.session.revision, 3, "Un refus du carnet ne ferme pas la session.");
        for op in ["", "import", "erase"] {
            let r = demande(&mut host, json!({"action":"Notes","op":op,"revision":1}));
            assert_eq!(r["ok"], false, "{r}");
        }
        // Un autre compte ouvre une autre liste, vide.
        host.session = admin::Session::opened(server, "second");
        assert_eq!(demande(&mut host, read)["data"], json!({"revision":0,"rows":[]}));
    }

    /// Versions, tableau entier et version anonyme : chaque case coupée se refuse ici aussi.
    // Le verrou des données gardées est celui du registre sous Windows.
    #[cfg(not(windows))]
    #[test]
    fn les_versions_et_les_exports_de_supervision_suivent_leurs_cases() {
        use crate::directory::banc::fichiers::choisir;
        if crate::master::dossier_portable(
            "controller::tests::les_versions_et_les_exports_de_supervision_suivent_leurs_cases",
            r#"{"format":"WAPTEXT-Master-1","theme":"dark","sites":{"format":"WAPTEXT-Sites-1","places":[]}}"#,
        )
        .is_none()
        {
            return;
        }
        let server = "https://alpha.exemple.invalid";
        crate::profile::save(server, "").unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        demande(&mut host, json!({"action":"Init"}));
        let ask = json!({"action":"BoardMemory","op":"versions","board":"b1"});
        assert_eq!(demande(&mut host, ask.clone())["ok"], false, "aucune session");
        host.session = admin::Session::opened(server, "pilote");
        let revision = host.session.revision;
        let board = |title: &str| json!({"active":"b1","boards":[{"id":"b1","title":title,"widgets":[],"slides":[]}]});
        let save = |before: Value, after: &Value| json!({"action":"SaveSupervision","revision":revision,"previous":before,"supervision":after});
        // Permis en lecture seule : rien ne quitte ce PC.
        host.read_only = true;
        let first = demande(&mut host, save(Value::Null, &board("Un")));
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(demande(&mut host, save(board("Un"), &board("Deux")))["ok"], true);
        let seen = demande(&mut host, ask.clone());
        assert_eq!(seen["data"]["versions"].as_array().unwrap().len(), 2, "{seen}");
        host.disabled = json!(["boardVersions"]);
        assert_eq!(demande(&mut host, save(board("Deux"), &board("Trois")))["ok"], true);
        assert_eq!(demande(&mut host, ask.clone())["error"], OFF);
        host.disabled = json!([]);
        assert_eq!(demande(&mut host, ask)["data"], seen["data"], "rien gardé pendant la coupure");
        // Le fichier maître ne reçoit que les tableaux.
        assert!(!prefs::export_supervision(None).unwrap().to_string().contains("versions"));

        let report = json!({"title":"Bilan","source":"s","date":"d","context":"c","widgets":[
            {"id":"a","title":"Postes","section":"Parc","caption":"","type":"number","color":"#007f87","value":33,"rows":[]}],
            "slides":[{"title":"Page","items":[{"id":"a","x":0,"y":0,"w":50,"h":50}]}]});
        let export = |format: &str, extra: Value| {
            let mut v = json!({"action":"ExportPresentation","revision":revision,"format":format,"report":report});
            for (k, x) in extra.as_object().unwrap() {
                match k.as_str() {
                    "sections" | "charts" => v["report"][k] = x.clone(),
                    _ => v[k] = x.clone(),
                }
            }
            v
        };
        let letters = json!([{"letter":"Site A","code":"VA","name":"Lieu fictif"}]);
        let cases = [
            ("boardFiles", export("boardCsv", json!({}))),
            ("boardFiles", export("boardHtml", json!({}))),
            ("slideFiles", export("pdf", json!({"single":true}))),
            ("slideFiles", export("xlsx", json!({"sections":true}))),
            ("slideFiles", export("pptx", json!({"charts":true}))),
            ("slideAnon", export("html", json!({"letters":letters}))),
            ("slides", export("html", json!({}))),
        ];
        let folder = std::env::temp_dir().join(format!("waptext-presenter-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let anonymous = export("html", json!({"letters":letters}));
        let history = json!({"action":"BoardMemory","op":"letters"});
        choisir(None);
        assert_eq!(demande(&mut host, anonymous.clone())["ok"], false);
        let taken = folder.join("existant.html");
        std::fs::write(&taken, "intact").unwrap();
        choisir(Some(taken.clone()));
        assert_eq!(demande(&mut host, anonymous)["ok"], false);
        assert_eq!(std::fs::read_to_string(taken).unwrap(), "intact");
        assert_eq!(demande(&mut host, history)["data"]["letters"], json!([]));
        let bad = folder.join("invalide.html");
        choisir(Some(bad.clone()));
        assert_eq!(demande(&mut host, export("html", json!({"letters":[{}]})))["ok"], false);
        assert!(!bad.exists());
        for (i, (key, v)) in cases.iter().enumerate() {
            let file = folder.join(format!("essai{i}.{}", string(&v["format"]).trim_start_matches("board").to_lowercase()));
            host.disabled = json!([key]);
            choisir(Some(file.clone()));
            let refused = demande(&mut host, v.clone());
            assert_eq!(refused["error"], OFF, "{key} {refused}");
            assert!(!file.exists());
            host.disabled = json!([]);
            choisir(Some(file.clone()));
            assert_eq!(demande(&mut host, v.clone())["ok"], true, "{key}");
            assert!(file.exists());
        }
        std::fs::remove_dir_all(&folder).unwrap();
        let kept = demande(&mut host, json!({"action":"BoardMemory","op":"letters"}));
        assert_eq!(kept["data"]["letters"][0]["map"], letters);
        host.session = admin::Session::opened(server, "second");
        assert_eq!(demande(&mut host, json!({"action":"BoardMemory","op":"letters"}))["data"], json!({"letters":[]}));
    }

    /// Garanties : gardées sur ce PC par compte, permises en lecture seule, coupées dans Rust.
    #[cfg(not(windows))]
    #[test]
    fn les_garanties_suivent_la_session_et_les_fonctions_actives() {
        if crate::master::dossier_portable(
            "controller::tests::les_garanties_suivent_la_session_et_les_fonctions_actives",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        )
        .is_none()
        {
            return;
        }
        let server = "https://alpha.exemple.invalid";
        crate::profile::save(server, "").unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        demande(&mut host, json!({"action":"Init"}));
        let read = json!({"action":"Api","op":"warranties"});
        let set = json!({"action":"Warranties","op":"set","revision":0,"server":"autre","user":"autre",
            "row":{"serial":"SN-ESSAI-1","end":"2030-01-02","uuid":"00000000-0000-4000-8000-000000000001"}});
        for v in [&read, &set] {
            assert_eq!(demande(&mut host, v.clone())["ok"], false);
        }
        host.session = admin::Session::opened(server, "pilote");
        host.disabled = json!(["Garanties"]);
        for v in [&read, &set, &json!({"action":"Warranties","op":"preview","revision":0})] {
            let r = demande(&mut host, v.clone());
            assert_eq!(r["error"], "Fonction désactivée dans la configuration.", "{r}");
        }
        host.disabled = json!(["Traiter"]);
        host.read_only = true;
        let kept = demande(&mut host, set.clone());
        assert_eq!(kept["data"]["revision"], 1, "{kept}");
        assert_eq!(demande(&mut host, read.clone())["data"]["rows"], kept["data"]["rows"]);
        let late = demande(&mut host, set);
        assert!(string(&late["error"]).contains("autre fenêtre"), "{late}");
        for op in ["", "import", "erase"] {
            assert_eq!(demande(&mut host, json!({"action":"Warranties","op":op,"revision":1}))["ok"], false);
        }
        host.session = admin::Session::opened(server, "second");
        assert_eq!(demande(&mut host, read)["data"], json!({"revision":0,"rows":[]}));
    }

    #[cfg(not(windows))]
    #[test]
    fn le_test_et_la_liste_des_serveurs_se_coupent_dans_rust() {
        if crate::master::dossier_portable(
            "controller::tests::le_test_et_la_liste_des_serveurs_se_coupent_dans_rust",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        )
        .is_none()
        {
            return;
        }
        crate::profile::save("https://alpha.exemple.invalid", "").unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        demande(&mut host, json!({"action":"Init"}));
        let probe = json!({"action":"Api","op":"probe"});
        let search = json!({"action":"Admin","op":"DiscoverTLS"});
        for v in [&probe, &search] {
            let r = demande(&mut host, v.clone());
            assert_eq!(r["servers"]["list"][0]["source"], "Profil WAPTEXT", "{r}");
        }
        // Une page modifiée ne réactive rien en ajoutant elle-même le champ.
        host.disabled = json!(["serverList", "serverTest"]);
        for mut forged in [probe, search] {
            forged["servers"] = json!(true);
            let r = demande(&mut host, forged);
            assert!(r.get("servers").is_none(), "{r}");
        }
        let server = crate::http::recette::Recette::new(vec![]);
        let test = json!({"action":"Admin","op":"TestServer","server":server.origin,"certificate":""});
        let refused = demande(&mut host, test.clone());
        assert_eq!(refused["error"], "Fonction désactivée dans la configuration.");
        assert_eq!(refused["ok"], false);
        host.disabled = json!([]);
        assert_eq!(demande(&mut host, test)["ok"], true);
        // Une seule demande est partie : celle de la fonction active.
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn un_maitre_refuse_est_signale_au_lancement() {
        let coupe = r#"{"format":"WAPTEXT-Master-2","appearance":{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none","disabled":["accountDisable"]}"#;
        if crate::master::dossier_portable(
            "controller::tests::un_maitre_refuse_est_signale_au_lancement",
            coupe,
        )
        .is_none()
        {
            return;
        }
        let mut host = Controller::new(Path::new("."), Launch::default());
        let (tx, _rx) = std::sync::mpsc::channel();
        let depart = host.handle(json!({"action":"Init"}), &tx, &AtomicU8::new(0));
        assert!(crate::master::refused());
        let v: Value = serde_json::from_str(&depart).unwrap();
        assert!(
            depart.contains("Configuration refusée"),
            "ok {} · style {} · message {}",
            v["ok"],
            v["data"]["style"],
            v["data"]["message"]
        );
        // Le dossier vient de Rust, la page n’en désigne aucun.
        let mut dire = |v: Value| -> Value {
            serde_json::from_str(&host.handle(v, &tx, &AtomicU8::new(0))).unwrap()
        };
        assert_eq!(dire(json!({"action":"OpenMaster","path":"C:\\Autre"}))["ok"], true);
        let rows = dire(json!({"action":"AppState"}))["data"]["rows"].clone();
        let row = rows.as_array().unwrap().iter().find(|r| r["id"] == "master").unwrap().clone();
        assert_eq!((&row["state"], &row["brief"]), (&json!("check"), &json!("refusé")));
        // Studio attend les mêmes dates que la carte. Case coupée : ni date, ni lecture.
        let page = json!({"action":"Studio","module":"ClientWapt","form":{"op":"open"},"revision":0,"selected":[]});
        assert!(dire(page.clone())["data"]["certificates"].is_array());
        host.disabled = json!(["certDates"]);
        let mut dire = |v: Value| -> Value {
            serde_json::from_str(&host.handle(v, &tx, &AtomicU8::new(0))).unwrap()
        };
        assert!(dire(page)["data"]["certificates"].is_null());
        assert_eq!(dire(json!({"action":"AppState"}))["data"]["rows"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn les_fonctions_appliquees_par_reglages_valent_dans_rust() {
        let maitre = r#"{"format":"WAPTEXT-Master-2","appearance":{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none","disabled":["ldapSearch"]}}}"#;
        if crate::master::dossier_portable(
            "controller::tests::les_fonctions_appliquees_par_reglages_valent_dans_rust",
            maitre,
        )
        .is_none()
        {
            return;
        }
        let mut host = Controller::new(Path::new("."), Launch::default());
        let (tx, _rx) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let mut envoi =
            |v: Value| serde_json::from_str::<Value>(&host.handle(v, &tx, &flag)).unwrap();
        let studio = |module: &str, form: Value| json!({"action":"Studio","module":module,"form":form,"selected":[],"revision":0});
        envoi(json!({"action":"Init"}));
        envoi(studio("Reglages", json!({"op":"defaults","display":"1"})));
        let fin = envoi(studio("Reglages", json!({"op":"apply","key":"1","confirm":"1"})));
        assert_eq!(fin["data"]["prefs"]["style"]["disabled"], json!([]));
        let lecture = envoi(studio(
            "Annuaire",
            json!({"op":"ldapSearch","ldap":"(objectClass=user)","kind":"user"}),
        ));
        assert_ne!(lecture["error"], "Fonction désactivée dans la configuration.");
    }

    #[cfg(not(windows))]
    #[test]
    fn une_fonction_coupee_par_un_profil_importe_l_est_dans_rust() {
        let Some(dossier) = crate::master::dossier_portable(
            "controller::tests::une_fonction_coupee_par_un_profil_importe_l_est_dans_rust",
            r#"{"format":"WAPTEXT-Master-2","server":"https://demo.invalid"}"#,
        ) else {
            return;
        };
        std::fs::write(dossier.join("import.json"), r#"{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none","disabled":["ldapSearch"]}}"#).unwrap();
        let mut host = Controller::new(Path::new("."), Launch::default());
        let vue = |module: &str, form: Value| json!({"action":"Studio","module":module,"form":form,"selected":[],"revision":0});
        demande(&mut host, json!({"action":"Init"}));
        demande(&mut host, vue("Reglages", json!({"op":"import","display":"1"})));
        let fin = demande(&mut host, vue("Reglages", json!({"op":"apply","key":"1","confirm":"1"})));
        assert_eq!(fin["data"]["prefs"]["style"]["disabled"], json!(["ldapSearch"]));
        let ldap = demande(
            &mut host,
            vue("Annuaire", json!({"op":"ldapSearch","ldap":"(objectClass=user)","kind":"user"})),
        );
        assert_eq!(ldap["error"], "Fonction désactivée dans la configuration.");
    }

    /// Chaque case de la Boîte à outils coupe sa demande, d’où qu’elle vienne. Deux fonctions sont livrées éteintes.
    #[cfg(not(windows))]
    #[test]
    fn les_cases_de_la_boite_a_outils_coupent_leurs_demandes() {
        let api = |op: &str| json!({"action":"Api","op":op,"arg":"x"});
        let admin = |op: &str| json!({"action":"Admin","op":op,"uuid":"x"});
        let act = |name: &str| json!({"action":name,"target":"PC-1"});
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        let mut ask = |off: Value, v: &Value| {
            host.disabled = off;
            demande(&mut host, v.clone())["error"] == OFF
        };
        for (request, page, key) in [
            (act("QuickCheck"), "Toolbox", "quickCheck"),
            (act("Protection"), "Toolbox", "protection"),
            (act("BitLocker"), "Toolbox", "bitlocker"),
            (act("BitLockerKey"), "Toolbox", "bitlocker"),
            (act("CopyBitLocker"), "Toolbox", "bitlocker"),
            (act("Profiles"), "Toolbox", "oldProfiles"),
            (act("RemoteDesktop"), "Toolbox", "remoteDesktop"),
            (act("PingBatch"), "Ping", "pingBatch"),
            (act("PurgeCache"), "Cache", "cachePurge"),
            (act("AppState"), "appState", "appState"),
            (act("OpenMaster"), "appState", "appState"),
            (act("OpenGuide"), "guides", "guides"),
            (act("NewsSeen"), "news", "news"),
            (json!({"action":"Studio","module":"ClientWapt","form":{"op":"dates"}}), "ClientWapt", "certDates"),
            (api("wakeInfo"), "wakeInfo", "wakeInfo"),
            (api("extended"), "extended", "extended"),
            (json!({"action":"SaveStyle","style":{"software":[{}]}}), "Applications", "softwareRules"),
            (json!({"action":"SaveStyle","style":{"thresholds":{"contact":0}}}), "thresholds", "thresholds"),
            (api("fleetRead"), "Applications", "Applications"),
            (api("fleetSoftware"), "Applications", "fleetSoftware"),
            (api("fleetUpdates"), "Applications", "fleetUpdate"),
            (api("fleetUpdate"), "Applications", "fleetUpdate"),
            (api("fleetAudit"), "Applications", "fleetAudit"),
            (api("depot"), "Depot", "repoHealth"),
            (api("packageCard"), "Depot", "packageCard"),
            (json!({"action":"Admin","op":"Deploy","rollback":true}), "packageCard", "rollback"),
            (json!({"action":"Admin","op":"Deploy","operation":"remove","rollback":true}), "deploiement", "deploy.remove"),
            (json!({"action":"Admin","op":"Deploy","operation":"install","rollback":true}), "deploiement", "deploy.install"),
            (api("fleetErrors"), "Operations", "packageErrors"),
            (api("fleetCauses"), "Operations", "packageErrors"),
            (json!({"action":"Solutions","op":"read"}), "Operations", "packageErrors"),
            (admin("cancelTask"), "tracking", "cancelTask"),
            (api("serverCard"), "Serveur", "serverCards"),
            (api("myRights"), "rightsRead", "rightsRead"),
            (api("roles"), "acl", "waptRoles"),
            (admin("wake"), "Toolbox", "wake"),
            (admin("wuaScan"), "Toolbox", "wuaScan"),
            (admin("removeHost"), "Toolbox", "removeHost"),
            (admin("HostCopy"), "Toolbox", "removeHost"),
            (admin("CampaignKeep"), "campaign", "campaignKeep"),
            (admin("CampaignRestore"), "campaign", "campaignKeep"),
            (admin("CampaignDecide"), "campaign", "campaignRule"),
            (admin("CampaignRetry"), "campaign", "campaignRule"),
            (admin("CampaignRead"), "deploiement", "campaign"),
            (admin("CampaignPrepare"), "deploiement", "campaign"),
            (admin("CampaignPrepare"), "send", "deploy.install"),
            (admin("DeployConfirm"), "deploiement", "send"),
            (admin("WadsPrepare"), "wads", "wads"),
            (admin("ImagingList"), "wads", "wads"),
            (admin("ImagingPrepare"), "wads", "imageWrite"),
            (admin("ImagingConfirm"), "wads", "imageWrite"),
            (admin("Permissions"), "acl", "acl"),
            (admin("PermissionsPreview"), "acl", "aclWrite"),
            (admin("PermissionsApply"), "acl", "aclWrite"),
            (json!({"action":"Admin","op":"CampaignPreview","rule":{}}), "campaign", "campaignRule"),
            (json!({"action":"Admin","op":"CampaignPreview","resume":true}), "campaign", "campaignKeep"),
            (json!({"action":"Admin","op":"CampaignPreview","resume":true,"rule":{}}), "campaignKeep", "campaignRule"),
            (json!({"action":"SaveStyle","style":{"campaignModels":[{}]}}), "campaign", "campaignModels"),
            (json!({"action":"SaveStyle","style":{"packageProfiles":[{}]}}), "packageProfiles", "packageProfiles"),
        ] {
            assert!(ask(json!([page]), &request) && ask(json!([key]), &request), "{request}");
            assert!(!ask(json!([]), &request), "{request}");
            let resting = ask(prefs::switched_off(&json!({})), &request);
            assert_eq!(resting, prefs::OPTIONAL.contains(&key), "{request}");
        }
        // Permises, ces deux demandes ouvrent une boîte de fichiers : seule leur case est lue ici.
        assert_eq!(switches(&admin("WadsInspect")), ["wads"]);
        assert_eq!(switches(&admin("WadsSave")), ["wads"]);
        assert!(switches(&admin("ImagingDiscard")).is_empty());
        // Toute action de déploiement connue suit sa propre case, celle que montre la page.
        for op in crate::deploy::known() {
            let request = json!({"action":"Admin","op":"Deploy","operation":op,"uuids":["x"]});
            for key in ["deploiement".to_owned(), "send".to_owned(), format!("deploy.{op}")] {
                assert!(ask(json!([key]), &request), "{op} sans {key}");
            }
            let other = if op == "audit" { "deploy.update" } else { "deploy.audit" };
            assert!(!ask(json!([other]), &request), "{op}");
        }
        // Les événements du poste servent à la chronologie et aux plantages : l’une des deux suffit.
        for (off, refused) in [
            (json!([]), false),
            (json!(["crashes"]), false),
            (json!(["Toolbox"]), false),
            (json!(["history"]), false),
            (json!(["history", "crashes"]), true),
            (json!(["history", "Toolbox"]), true),
        ] {
            assert_eq!(ask(off.clone(), &act("Crashes")), refused, "{off}");
        }
        // La page tient la même liste de fonctions livrées éteintes.
        let page = include_str!("../interface/features.js");
        let list = page.split("/*facultatif*/").nth(1).expect("liste de la page");
        let list = list.trim_end_matches(';');
        assert_eq!(serde_json::from_str::<Vec<String>>(list).unwrap(), prefs::OPTIONAL);
    }

    /// D’une demande à sa relecture, avec un serveur fictif : question, refus d’un mauvais nom, annulation, un seul envoi.
    #[cfg(not(windows))]
    #[test]
    fn un_retrait_passe_par_la_copie_le_nom_recopie_et_un_seul_envoi() {
        use crate::http::essai::{client, Reponse};
        const SERVEUR: &str = "https://alpha.exemple.invalid";
        const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
        let Some(dossier) = crate::master::dossier_portable(
            "controller::tests::un_retrait_passe_par_la_copie_le_nom_recopie_et_un_seul_envoi",
            r#"{"format":"WAPTEXT-Master-2"}"#,
        ) else {
            return;
        };
        crate::profile::save(SERVEUR, "").unwrap();
        let retraits = std::sync::Arc::new(std::sync::Mutex::new(0));
        let compte = retraits.clone();
        let serveur = client(move |chemin, _| {
            let mut n = compte.lock().unwrap();
            if chemin == "/api/v3/hosts_delete" {
                *n += 1;
            }
            Reponse::ok(match chemin.starts_with("/api/v1/hosts?") && *n == 0 {
                true => json!([{"uuid":A,"computer_name":"PC-A","computer_fqdn":"pc-a.wxdemo.local",
                    "reachable":"","last_seen_on":"2020-01-02T08:00:00"}]),
                false => json!([]),
            })
        });
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        host.disabled = json!([]);
        host.session = crate::admin::Session::opened(SERVEUR, "pilote").relier(serveur);
        let parc = demande(&mut host, json!({"action":"Api","op":"hosts"}));
        assert_eq!(parc["ok"], true, "{parc}");
        let v = |op: &str| json!({"action":"Admin","op":op,"uuid":A,"revision":parc["data"]["revision"]});
        let ask = |host: &mut Controller, v: Value| demande(host, v);
        let sent = || *retraits.lock().unwrap();
        // Sans copie, aucune question ne s’affiche.
        assert!(string(&ask(&mut host, v("removeHost"))["error"]).contains("copie de cette fiche"));
        crate::directory::banc::fichiers::choisir(Some(dossier.join("fiche.json")));
        let copy = ask(&mut host, v("HostCopy"));
        assert_eq!(copy["ok"], true, "{copy}");
        let decide = |host: &mut Controller, approved: bool, typed: &str| {
            let q = demande(host, v("removeHost"));
            assert_eq!((&q["action"], &q["data"]["challenge"]), (&json!("Confirmation"), &json!("PC-A")), "{q}");
            assert!(string(&q["data"]["question"]).contains(A) && q["data"]["effects"].as_array().unwrap().len() > 1, "{q}");
            demande(host, json!({"action":"Decision","token":q["data"]["token"],"approved":approved,"challenge":typed}))
        };
        for (approved, typed) in [(false, "PC-A"), (true, "PC-B"), (true, "")] {
            let r = decide(&mut host, approved, typed);
            assert_eq!((&r["ok"], &r["effect"], sent()), (&json!(false), &json!("none"), 0), "{typed} {r}");
        }
        let r = decide(&mut host, true, "PC-A");
        assert_eq!((&r["data"]["verified"], sent()), (&json!(true), 1), "{r}");
        // La copie ne sert qu’une fois : un second retrait n’atteint pas le serveur.
        assert_eq!(ask(&mut host, v("removeHost"))["ok"], false);
        assert_eq!(sent(), 1);
    }

    /// Le vidage du cache nomme l’inventaire affiché. Rien de plus ne part de la page.
    #[cfg(not(windows))]
    #[test]
    fn le_vidage_du_cache_garde_seulement_l_inventaire_confirme() {
        let mut host = Controller::new(Path::new("."), Launch::default());
        host.started = true;
        host.disabled = json!([]);
        let seen = json!({"path":r"\\PC-1\c$\WXDEMOAPP\wapt\private\cache","count":2,"bytes":2097152});
        let ask = |seen: Value| json!({"action":"PurgeCache","target":"PC-1","seen":seen,"autre":"*"});
        let q = demande(&mut host, ask(seen.clone()));
        assert!(string(&q["data"]["question"]).contains("2 paquets, 2,0 Mio"), "{q}");
        let kept = &host.pending.as_ref().unwrap().request;
        assert_eq!(kept, &json!({"action":"PurgeCache","target":"PC-1","seen":seen}));
        let r = demande(&mut host, json!({"action":"Decision","token":q["data"]["token"],"approved":false}));
        assert_eq!((&r["ok"], &r["effect"]), (&json!(false), &json!("none")));
        for bad in [json!(null), json!({"path":r"\\PC-2\c$\WXDEMOAPP\wapt\cache","count":2,"bytes":5})] {
            let r = demande(&mut host, ask(bad));
            assert!(string(&r["error"]).contains("Rien n’a été supprimé"), "{r}");
        }
    }
}
