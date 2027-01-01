//! Journal daté des interventions, chiffré dans le profil Windows. Une ligne ne
//! tient que des codes et des nombres : heure, opération, postes comptés,
//! décision, résultat, motif. Aucun texte d’une demande ou d’une réponse n’y
//! entre, donc ni nom, ni paquet, ni secret, ni erreur brute.
//! Le contrôleur lui montre chaque demande et chaque réponse. Le journal
//! n’autorise, ne refuse, ne relance et ne retarde rien.
use super::{classify, select, Operation, Outcome};
use crate::prefs::{sealed, Change, Sealed, Stored, SEALED_MAX};
use crate::{clock, deploy, feuille, string};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt::Write;

const SECOND: u64 = 1_000_000;
const DAY: u64 = 24 * 3600 * SECOND;
const MAX: usize = 1_500;
/// Retrait de reçus d’envoi. `Operation` ne le connaît pas.
const PURGE: &str = "SendsPurgeConfirm";
/// Étape d’une campagne, suivie de l’action WAPT.
const STEP: &str = "campaign/";
const UNREADABLE: &str = "Le journal de ce profil Windows est illisible. Effacez-le pour reprendre. Les lignes de cette session restent en mémoire.";
const REFUSED: &str = "Le profil Windows refuse le journal. Les lignes de cette session restent en mémoire et s’écriront dès que possible.";
const KEPT: &str = "Le profil Windows a refusé la demande. Le journal n’a pas changé.";
const DAYS: &[(u16, &str)] = &[
    (0, "Cette session seulement"),
    (7, "7 jours"),
    (30, "30 jours"),
    (90, "90 jours"),
    (365, "Un an"),
];
const FAMILIES: &[(&str, &str)] = &[
    ("", "Toutes"),
    ("directory", "Annuaire"),
    ("server", "WAPT"),
    ("windows", "Windows"),
];

const HEADS: [&str; 7] = [
    "Heure de la demande",
    "Famille",
    "Opération",
    "Postes",
    "Décision",
    "Résultat",
    "Motif",
];
fn count(n: usize) -> String {
    format!("{n} {}", if n > 1 { "lignes" } else { "ligne" })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Decision {
    #[serde(rename = "p")]
    Prepared,
    #[serde(rename = "c")]
    Confirmed,
    #[serde(rename = "a")]
    Cancelled,
    #[serde(rename = "r")]
    Refused,
    #[serde(rename = "e")]
    Expired,
}
impl Decision {
    const ALL: [Self; 5] =
        [Self::Prepared, Self::Confirmed, Self::Cancelled, Self::Refused, Self::Expired];
    fn label(self) -> &'static str {
        match self {
            Self::Prepared => "Préparée",
            Self::Confirmed => "Confirmée",
            Self::Cancelled => "Annulée",
            Self::Refused => "Refusée",
            Self::Expired => "Expirée",
        }
    }
}

/// Seuls motifs possibles. Un message d’erreur choisit l’un d’eux, puis disparaît.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Why {
    User,
    Closed,
    Late,
    Session,
    Off,
    Reading,
    Answer,
    Receipt,
    Stopped,
    Changed,
    Timeout,
    Denied,
    Rights,
    Identity,
    Missing,
    Unavailable,
    Invalid,
    Lost,
    Unsure,
    Other,
}
impl Why {
    fn label(self) -> &'static str {
        match self {
            Self::User => "Annulée par l’utilisateur",
            Self::Closed => "Fermée sans confirmation",
            Self::Late => "Délai de confirmation dépassé",
            Self::Session => "Session WAPT fermée",
            Self::Off => "Fonction désactivée",
            Self::Reading => "Lecture seule activée",
            Self::Answer => "Confirmation incorrecte",
            Self::Receipt => "Envoi précédent à vérifier",
            Self::Stopped => "Arrêt demandé",
            Self::Changed => "Changé depuis la préparation",
            Self::Timeout => "Délai de réponse dépassé",
            Self::Denied => "Accès refusé",
            Self::Rights => "Droit non confirmé",
            Self::Identity => "Identité du poste non confirmée",
            Self::Missing => "Poste ou objet introuvable",
            Self::Unavailable => "Poste ou service indisponible",
            Self::Invalid => "Demande non valide",
            Self::Lost => "Réponse perdue ou incomplète",
            Self::Unsure => "Relecture non concluante",
            Self::Other => "Autre motif",
        }
    }
    /// `status` rend le même état fermé que les diagnostics.
    fn of(error: &str, status: fn(&str) -> &'static str) -> Self {
        let e = error.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| e.contains(w));
        if has(&["lecture seule activée"]) {
            Self::Reading
        } else if has(&["désactivée dans la configuration"]) {
            Self::Off
        } else if has(&["une relecture", "reçus d’envoi", "autre fenêtre waptext"]) {
            Self::Receipt
        } else if has(&["session wapt expirée", "connectez-vous"]) {
            Self::Session
        } else if has(&["opération arrêtée", "lecture interrompue", "contrôle interrompu"]) {
            // Seuls textes d’un arrêt demandé. Une réponse interrompue n’en est pas un.
            Self::Stopped
        } else if has(&[
            "a changé", "ont changé", "périmé", "modifié. relisez", "modifiés. relisez",
            "modifiée. relisez", "compte modifié ou", "service modifié",
        ]) {
            // Avant l’état des diagnostics : « les droits ont changé » n’est pas un refus.
            Self::Changed
        } else {
            match status(error) {
                "timeout" => Self::Timeout,
                "denied" => Self::Denied,
                "name_mismatch" => Self::Identity,
                "missing" => Self::Missing,
                "unavailable" => Self::Unavailable,
                "invalid" | "refused" => Self::Invalid,
                _ if has(&["délégation", "droit de "]) => Self::Rights,
                _ if has(&["réponse", "interrompu"]) => Self::Lost,
                _ if has(&["relecture", "résultat"]) => Self::Unsure,
                _ => Self::Other,
            }
        }
    }
}

type Row = (u64, String, Option<u64>, Decision, Option<Outcome>, Option<Why>);
#[derive(Clone, Serialize, Deserialize)]
#[serde(from = "Row", into = "Row")]
struct Line {
    /// Heure de la demande en microsecondes. Elle sert aussi d’identifiant.
    id: u64,
    what: String,
    /// Absent quand l’opération ne vise pas des postes comptés.
    posts: Option<u64>,
    decision: Decision,
    result: Option<Outcome>,
    why: Option<Why>,
}
impl From<Row> for Line {
    fn from((id, what, posts, decision, result, why): Row) -> Self {
        Self { id, what, posts, decision, result, why }
    }
}
impl From<Line> for Row {
    fn from(l: Line) -> Self {
        (l.id, l.what, l.posts, l.decision, l.result, l.why)
    }
}

fn operation(what: &str) -> Option<Operation> {
    if !deploy::label(what.strip_prefix(STEP).unwrap_or(what)).is_empty() {
        return Some(Operation::Deploy);
    }
    [
        json!({"action":what}),
        json!({"action":"Studio","module":"Annuaire","form":{"op":what}}),
        json!({"action":"Admin","op":what}),
    ]
    .iter()
    .find_map(Operation::new)
}
/// Famille et libellé. Un code inconnu ne s’affiche jamais tel quel.
fn describe(what: &str) -> (&'static str, String) {
    if let Some(op) = what.strip_prefix(STEP) {
        return match deploy::label(op) {
            "" if op == "go" => ("server", "Campagne · Poursuivre malgré des échecs".into()),
            "" if op == "stop" => ("server", "Campagne · S’arrêter après des échecs".into()),
            "" => ("server", "Étape de campagne".into()),
            label => ("server", format!("Campagne · {label}")),
        };
    }
    match (deploy::label(what), operation(what)) {
        ("", None) if what == PURGE => ("server", "Retrait de reçus d’envoi".into()),
        ("", None) => ("", "Autre opération".into()),
        ("", Some(op)) => {
            let family = match op.group() {
                "remote" | "local" => "windows",
                group => group,
            };
            (family, op.label().into())
        }
        (label, _) => ("server", label.into()),
    }
}
/// Durée de la confirmation, celle du module qui la vérifie.
fn life(what: &str) -> u64 {
    let long = matches!(what, PURGE | "PermissionsApply") || operation(what) == Some(Operation::Deploy);
    SECOND * if long { 180 } else { 120 }
}
fn now() -> u64 {
    (clock::utc().unix_timestamp_nanos() / 1_000) as u64
}
fn when(id: u64) -> String {
    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(id) * 1_000)
        .map_or_else(|_| "–".into(), crate::ops::stamp)
}

impl Line {
    /// Une demande jamais confirmée n’est plus en attente une fois son délai passé.
    fn seen(&self, now: u64) -> (Decision, Option<Why>) {
        if self.decision == Decision::Prepared && now.saturating_sub(self.id) > life(&self.what) {
            (Decision::Expired, Some(Why::Late))
        } else {
            (self.decision, self.why)
        }
    }
    fn result(&self) -> &'static str {
        match (self.decision, self.result) {
            (_, Some(outcome)) => outcome.describe().1,
            // Programme fermé pendant l’opération, ou autre fenêtre encore au travail.
            (Decision::Confirmed, None) => "Fin inconnue",
            _ => "–",
        }
    }
}

/// Ligne telle qu’elle se lit, à l’écran comme dans le fichier.
struct Shown {
    line: Line,
    family: &'static str,
    cells: [String; 7],
    warn: bool,
}
impl Shown {
    fn new(line: Line, now: u64) -> Self {
        let ((family, label), (decision, why)) = (describe(&line.what), line.seen(now));
        let title = FAMILIES[1..].iter().find(|f| f.0 == family).map_or("–", |f| f.1);
        let cells = [
            when(line.id),
            title.into(),
            label,
            line.posts.map_or("–".into(), |n| n.to_string()),
            decision.label().into(),
            line.result().into(),
            why.map_or("–", Why::label).into(),
        ];
        let warn = matches!(decision, Decision::Refused | Decision::Expired);
        Self { line, family, cells, warn }
    }
    fn tone(&self) -> &'static str {
        match self.line.result {
            Some(Outcome::Verified) => " ok",
            Some(Outcome::Sent | Outcome::Unchanged) => " blue",
            _ => " warn",
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shelf {
    /// 0 : rien n’est écrit, les lignes s’effacent avec la session.
    days: u16,
    lines: Vec<Line>,
}
impl Default for Shelf {
    fn default() -> Self {
        Self { days: 30, lines: vec![] }
    }
}
impl Shelf {
    fn open(stored: Stored) -> Result<Self, String> {
        match stored {
            Stored::Empty => Ok(Self::default()),
            Stored::Text(text) => serde_json::from_str::<Self>(&text)
                .ok()
                .filter(|s| DAYS.iter().any(|d| d.0 == s.days))
                .ok_or_else(|| UNREADABLE.into()),
            Stored::Unreadable => Err(UNREADABLE.into()),
        }
    }
    fn put(&mut self, line: &Line) {
        match self.lines.iter_mut().rev().find(|l| l.id == line.id) {
            Some(old) => *old = line.clone(),
            None => self.lines.push(line.clone()),
        }
    }
    fn old(&self, days: u16, now: u64) -> usize {
        let limit = now.saturating_sub(u64::from(days) * DAY);
        self.lines.iter().filter(|l| days == 0 || l.id < limit).count()
    }
    fn trim(&mut self, now: u64) {
        self.lines.sort_by_key(|l| l.id);
        let extra = self.lines.len().saturating_sub(MAX);
        self.lines.drain(..extra.max(self.old(self.days, now)));
    }
    fn text(&mut self) -> Result<String, String> {
        loop {
            let text = serde_json::to_string(self).map_err(|_| REFUSED)?;
            if text.len() <= SEALED_MAX {
                return Ok(text);
            }
            self.lines.drain(..self.lines.len().div_ceil(8));
        }
    }
}

/// Contenu pour les données locales. La durée choisie reste après l’effacement.
#[cfg(any(windows, test))]
pub(crate) fn stock(text: &str) -> Option<crate::local::Stock> {
    let shelf = Shelf::open(Stored::Text(text.into())).ok()?;
    Some(crate::local::Stock {
        count: shelf.lines.len(),
        last: shelf.lines.iter().map(|l| l.id / SECOND).max(),
        rest: Shelf { days: shelf.days, lines: vec![] }.text().ok()?,
        ..Default::default()
    })
}

struct Waiting {
    line: Line,
    /// Confirmation tenue par le contrôleur. Seule une décision la ferme.
    native: bool,
    end: u64,
}
impl Waiting {
    /// À une seconde près : le compte à rebours de la page referme la question
    /// avant la fin de la validation.
    fn over(&self) -> bool {
        now() + SECOND > self.end
    }
}
enum Ask {
    Erase(usize),
    Keep(u16, usize),
}
/// Ce que la réponse doit compléter.
pub enum Watch {
    Nothing,
    Ask(String, Option<u64>),
    Run(Box<Run>),
}
pub struct Run {
    line: Line,
    approved: bool,
}
enum Step<'a> {
    Prepare(&'a str, Option<u64>),
    Confirm(&'a str),
    /// Choix fait dans la page, sans préparation ni demande au serveur.
    Decide(&'a str),
    /// La boîte de confirmation de la page ne peut plus être ouverte.
    Leave,
    Other,
}
fn step(v: &Value) -> Step<'_> {
    let action = string(&v["action"]);
    let posts = || v["uuids"].as_array().map(|a| a.len() as u64);
    match (action, string(&v["op"])) {
        ("Decision", _) => Step::Confirm(""),
        (
            "Move" | "Rename" | "Restart" | "StartService" | "RestartService" | "ChangeService"
            | "SessionMessage" | "CloseSession" | "PlanRestart" | "CancelRestart"
            | "RefreshPolicies" | "PurgeCache",
            _,
        ) => Step::Prepare(action, Some(1)),
        ("SeriesRestart", _) => Step::Prepare(action, v["targets"].as_array().map(|a| a.len() as u64)),
        ("Admin", op @ ("wake" | "wuaScan" | "removeHost" | "cancelTask")) => Step::Prepare(op, Some(1)),
        ("ApplyMenu" | "RestoreMenu" | "UploadWapt", _) => Step::Confirm(action),
        ("Studio", _) if v["module"] == "Operations" => Step::Leave,
        ("ApiLogout", _) => Step::Leave,
        ("Studio", _) if v["module"] == "Annuaire" => {
            let op = string(&v["form"]["op"]);
            let known = json!({"action":"Studio","module":"Annuaire","form":{"op":op}});
            match Operation::new(&known) {
                Some(_) => Step::Prepare(op, None),
                None => Step::Other,
            }
        }
        ("Admin", "Deploy") if !deploy::label(string(&v["operation"])).is_empty() => {
            Step::Prepare(string(&v["operation"]), posts())
        }
        ("Admin", "CampaignPrepare") => Step::Prepare(STEP, None),
        ("Admin", "CampaignDecide") => {
            Step::Decide(if v["choice"] == "go" { "campaign/go" } else { "campaign/stop" })
        }
        ("Admin", "PermissionsPreview") => Step::Prepare("PermissionsApply", None),
        ("Admin", "ImagingPrepare") => Step::Prepare("ImagingConfirm", posts()),
        ("Admin", "SendsPurge") => Step::Prepare(PURGE, None),
        ("Admin", op @ ("DeployConfirm" | "PermissionsApply" | "ImagingConfirm" | PURGE)) => {
            Step::Confirm(op)
        }
        _ => Step::Other,
    }
}

#[derive(Default)]
pub struct Journal {
    /// Fonction coupée dans les réglages. Le contrôleur le réécrit à chaque message.
    pub off: bool,
    /// Lignes pas encore écrites : durée limitée à la session ou profil refusé.
    memory: Vec<Line>,
    trouble: String,
    waiting: Option<Waiting>,
    last: u64,
    family: String,
    ask: Option<Ask>,
    // Les sept colonnes déjà affichées, sans nouvelle lecture du profil.
    pub(crate) detache: Option<(u64, Vec<Vec<String>>)>,
}

impl Journal {
    pub(crate) fn suivre(&mut self, actif: bool) {
        if actif {
            self.detache.get_or_insert_with(Default::default);
        } else {
            self.detache = None;
        }
    }
    fn afficher_aussi(&mut self, lignes: &[Shown]) {
        if let Some((revision, donnees)) = &mut self.detache {
            *revision = revision.saturating_add(1);
            *donnees = lignes.iter().filter(|l| self.family.is_empty() || self.family == l.family)
                .map(|l| l.cells.to_vec()).collect();
        }
    }
    fn line(&mut self, what: &str, posts: Option<u64>, decision: Decision) -> Line {
        self.last = now().max(self.last + 1);
        Line { id: self.last, what: what.into(), posts, decision, result: None, why: None }
    }
    fn keep(&mut self, line: &Line) {
        self.memory.retain(|l| l.id != line.id);
        self.memory.push(line.clone());
        let extra = self.memory.len().saturating_sub(MAX);
        self.memory.drain(..extra);
        // Une seule synchronisation, y compris si le journal est détaché.
        if self.detache.is_some() {
            let (_, lignes) = self.lines();
            self.afficher_aussi(&lignes);
        } else {
            self.sync(None);
        }
    }
    /// Écrire les lignes en attente, retirer les anciennes et relire le profil,
    /// sous un seul verrou. Un refus laisse les lignes en mémoire.
    fn sync(&mut self, days: Option<u16>) -> Shelf {
        let memory = &self.memory;
        let saved = sealed(Sealed::Interventions, |stored| {
            let before = match &stored {
                Stored::Text(text) => text.clone(),
                _ => String::new(),
            };
            let mut shelf = Shelf::open(stored)?;
            shelf.days = days.unwrap_or(shelf.days);
            if shelf.days > 0 {
                memory.iter().for_each(|l| shelf.put(l));
            }
            shelf.trim(now());
            let text = shelf.text()?;
            // Ouvrir l’écran d’un journal vide n’écrit rien.
            let same = text == before
                || before.is_empty() && days.is_none() && shelf.lines.is_empty();
            Ok((if same { Change::Keep } else { Change::Write(text) }, shelf))
        });
        match saved {
            Ok(shelf) => {
                self.trouble.clear();
                if shelf.days > 0 {
                    self.memory.clear();
                }
                shelf
            }
            Err(e) => {
                self.trouble = if e == UNREADABLE { e } else { REFUSED.into() };
                Shelf::default()
            }
        }
    }

    /// Fermer la préparation restée sans réponse.
    fn leave(&mut self, why: Why) {
        if let Some(mut w) = self.waiting.take() {
            (w.line.decision, w.line.why) = if w.over() {
                (Decision::Expired, Some(Why::Late))
            } else {
                (Decision::Cancelled, Some(why))
            };
            self.keep(&w.line);
        }
    }

    /// Avant l’exécution. L’accord s’écrit avant l’opération : une fermeture
    /// brutale laisse une ligne sans fin connue, jamais un oubli.
    pub fn watch(&mut self, v: &Value) -> Watch {
        if self.off {
            self.waiting = None;
            return Watch::Nothing;
        }
        let next = step(v);
        // La page n’annonce pas une boîte refermée. Une autre préparation, cet
        // écran ou la déconnexion prouvent qu’elle l’est.
        let page = self.waiting.as_ref().is_some_and(|w| !w.native);
        if page && matches!(next, Step::Prepare(..) | Step::Decide(_) | Step::Leave) {
            let logout = v["action"] == "ApiLogout";
            self.leave(if logout { Why::Session } else { Why::Closed });
        }
        match next {
            Step::Prepare(what, posts) => Watch::Ask(what.into(), posts),
            Step::Decide(code) => {
                let line = self.line(code, None, Decision::Confirmed);
                self.keep(&line);
                Watch::Run(Box::new(Run { line, approved: true }))
            }
            Step::Confirm(code) => {
                let native = v["action"] == "Decision";
                let approved = !native || v["approved"] == true;
                // Au bout du délai, la page refuse toute seule. Personne n’a annulé.
                if !approved && self.waiting.as_ref().is_some_and(|w| w.native && w.over()) {
                    self.leave(Why::Late);
                    return Watch::Nothing;
                }
                let held = self.waiting.take_if(|w| w.native == native).map(|w| w.line);
                let line = match held {
                    Some(line) => line,
                    None if native => return Watch::Nothing,
                    None => self.line(code, None, Decision::Confirmed),
                };
                let mut run = Run { line, approved };
                if run.approved {
                    run.line.decision = Decision::Confirmed;
                    self.keep(&run.line);
                }
                Watch::Run(Box::new(run))
            }
            _ => Watch::Nothing,
        }
    }

    /// Après l’exécution. La réponse ne donne qu’un compte, un état et un motif.
    pub fn settle(&mut self, watch: Watch, reply: &str, status: fn(&str) -> &'static str) {
        if matches!(watch, Watch::Nothing) {
            return;
        }
        let r = serde_json::from_str::<Value>(reply).unwrap_or_default();
        let (ok, data, error) = (r["ok"] == true, &r["data"], string(&r["error"]));
        let why = |text: &Value| {
            if r["closed"] == true {
                Why::Session
            } else {
                Why::of(string(text), status)
            }
        };
        match watch {
            Watch::Nothing => {}
            // Une confirmation native est encore ouverte : rien n’a été préparé.
            Watch::Ask(..) if error.starts_with("Terminez d’abord la confirmation") => {}
            Watch::Ask(what, posts) => {
                let blocked = data["blocked"] == true;
                let what = match string(&data["op"]) {
                    op if what == STEP && !deploy::label(op).is_empty() => format!("{STEP}{op}"),
                    _ => what,
                };
                // Un refus compte les postes bloqués, pas ceux de la demande.
                let posts = data["count"].as_u64().filter(|_| !blocked).or(posts);
                let mut line = self.line(&what, posts, Decision::Prepared);
                if !ok || blocked {
                    line.decision = Decision::Refused;
                    line.why = Some(if blocked { Why::Receipt } else { why(&r["error"]) });
                }
                self.keep(&line);
                if line.decision == Decision::Prepared {
                    self.leave(Why::Closed);
                    // La durée annoncée à la page peut être plus courte, jamais plus longue.
                    let own = life(&line.what);
                    let left = data["expires"].as_u64().map_or(own, |s| own.min(s.saturating_mul(SECOND)));
                    let (end, native) = (line.id + left, r["action"] == "Confirmation");
                    self.waiting = Some(Waiting { line, native, end });
                }
            }
            Watch::Run(run) => {
                let Run { mut line, approved } = *run;
                // Le contrôleur donne le motif fermé d’une question restée sans suite.
                let closed = string(&r["decision"]);
                let bad = closed == "invalid" || error.starts_with("Confirmation incorrecte");
                let over = now().saturating_sub(line.id) > life(&line.what);
                let op = operation(&line.what);
                (line.decision, line.result, line.why) = if closed == "expired" || bad && over {
                    (Decision::Expired, None, Some(Why::Late))
                } else if approved && error.starts_with("Aucune opération en attente") {
                    // Le masquage ou la lecture seule ont retiré la question juste avant l’accord.
                    (Decision::Cancelled, None, Some(Why::Closed))
                } else if !approved
                    || error == "Sélection annulée."
                    || ok && data["cancelled"] == true && data["sent"].is_null()
                {
                    (Decision::Cancelled, None, Some(Why::User))
                } else if bad {
                    (Decision::Refused, None, Some(Why::Answer))
                } else if ok {
                    let result = op.map_or(Outcome::Verified, |op| classify(op, Some(data)).0);
                    let doubt = matches!(result, Outcome::Failed | Outcome::Unknown | Outcome::Partial);
                    let reason = if data["cancelled"] == true {
                        Some(Why::Stopped)
                    } else {
                        // Un message sans motif reconnu n’en invente pas un.
                        Some(why(&data["message"])).filter(|w| doubt && *w != Why::Other)
                    };
                    (Decision::Confirmed, Some(result), reason)
                } else {
                    let reason = why(&r["error"]);
                    // Ces deux modules ne rendent une erreur qu’avant le premier envoi.
                    // Ailleurs, l’état de l’écriture dit si une demande est partie.
                    match string(&r["effect"]) {
                        "none" => (Decision::Refused, None, Some(reason)),
                        _ if op == Some(Operation::Deploy)
                            || line.what == PURGE
                            || matches!(reason, Why::Off | Why::Reading) =>
                        {
                            (Decision::Refused, None, Some(reason))
                        }
                        "refused" => (Decision::Confirmed, Some(Outcome::Failed), Some(reason)),
                        "partial" => (Decision::Confirmed, Some(Outcome::Partial), Some(reason)),
                        _ => (Decision::Confirmed, Some(Outcome::Unknown), Some(reason)),
                    }
                };
                if line.posts.is_none() {
                    line.posts = data["count"].as_u64().filter(|_| op == Some(Operation::Deploy) || line.what.starts_with(STEP));
                }
                self.keep(&line);
            }
        }
    }

    pub fn run(&mut self, input: &Value) -> Result<Option<String>, String> {
        if self.off {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        let ask = self.ask.take();
        match string(&input["op"]) {
            "cancelJournal" => {}
            "journalFamily" => {
                let key = string(&input["key"]);
                if !FAMILIES.iter().any(|f| f.0 == key) {
                    return Err("Filtre inconnu.".into());
                }
                self.family = key.into();
            }
            "journalKeep" => {
                let days = string(&input["days"]).parse::<u16>().ok();
                let days = days.filter(|d| DAYS.iter().any(|x| x.0 == *d)).ok_or("Durée inconnue.")?;
                let shelf = self.sync(None);
                match shelf.old(days, now()) {
                    0 => self.sync(Some(days)),
                    // Raccourcir la durée retire des lignes : le dire avant.
                    lost => {
                        self.ask = Some(Ask::Keep(days, lost));
                        return Ok(None);
                    }
                };
                self.saved()?;
            }
            "journalErase" => self.ask = Some(Ask::Erase(self.lines().1.len())),
            "journalApply" => match ask.ok_or("Aucune demande en attente.")? {
                Ask::Keep(days, _) => {
                    self.sync(Some(days));
                    self.saved()?;
                }
                Ask::Erase(_) => {
                    sealed(Sealed::Interventions, |stored| {
                        let days = Shelf::open(stored).unwrap_or_default().days;
                        let text = Shelf { days, lines: vec![] }.text()?;
                        Ok((Change::Write(text), ()))
                    })
                    .map_err(|_| KEPT)?;
                    self.memory.clear();
                }
            },
            "journalExport" => return self.export().map(Some),
            _ => return Err("Commande du journal inconnue.".into()),
        }
        Ok(None)
    }
    fn saved(&self) -> Result<(), String> {
        if self.trouble.is_empty() {
            Ok(())
        } else {
            Err(KEPT.into())
        }
    }
    /// Durée et lignes, de la plus récente à la plus ancienne.
    fn lines(&mut self) -> (u16, Vec<Shown>) {
        let mut shelf = self.sync(None);
        self.memory.iter().for_each(|l| shelf.put(l));
        shelf.lines.sort_by_key(|l| std::cmp::Reverse(l.id));
        let now = now();
        (shelf.days, shelf.lines.into_iter().map(|l| Shown::new(l, now)).collect())
    }
    fn export(&mut self) -> Result<String, String> {
        let (days, mut lines) = self.lines();
        lines.retain(|l| self.family.is_empty() || l.family == self.family);
        let (Some(new), Some(old)) = (lines.first(), lines.last()) else {
            return Err("Aucune ligne dans ce filtre.".into());
        };
        let mut out = format!(
            "WAPTEXT · Journal des interventions · {}\r\nDu {} au {} · {} · Conservation : {}\r\nAucun nom de poste, de compte ni de paquet. Un résultat transmis reste à vérifier dans WAPT.\r\n\r\n",
            FAMILIES.iter().find(|f| f.0 == self.family).map_or("", |f| f.1),
            old.cells[0],
            new.cells[0],
            count(lines.len()),
            DAYS.iter().find(|d| d.0 == days).map_or("", |d| d.1),
        );
        for decision in Decision::ALL {
            let n = lines.iter().filter(|l| l.cells[4] == decision.label()).count();
            let _ = write!(out, "{}\t{n}\r\n", decision.label());
        }
        let _ = write!(out, "\r\n{}\r\n", HEADS.join("\t"));
        for l in &lines {
            let _ = write!(out, "{}\r\n", l.cells.join("\t"));
        }
        Ok(out)
    }

    /// Soixante lignes fictives pour les vues d’essai de la page.
    #[cfg(test)]
    pub(crate) fn sample(&mut self) {
        use {Decision::*, Outcome::*};
        let kinds = [
            ("install", Some(24), Confirmed, Some(Sent), None),
            ("accountUnlock", None, Confirmed, Some(Verified), None),
            ("campaign/remove", Some(120), Confirmed, Some(Partial), Some(Why::Stopped)),
            ("Restart", Some(1), Cancelled, None, Some(Why::User)),
            ("accountEnforceExpiry", None, Refused, None, Some(Why::Denied)),
            ("ImagingConfirm", Some(8), Confirmed, None, None),
        ];
        for (i, (what, posts, decision, result, why)) in (0..).zip(kinds.iter().cycle().take(60)) {
            let mut line = self.line(what, *posts, *decision);
            line.id -= i * 3_700 * SECOND;
            (line.result, line.why) = (*result, *why);
            self.memory.push(line);
        }
    }
    pub fn render(&mut self) -> String {
        if self.off {
            return String::new();
        }
        let (days, all) = self.lines();
        self.afficher_aussi(&all);
        let of = |key: &'static str| all.iter().filter(move |l| key.is_empty() || l.family == key);
        let key = FAMILIES.iter().find(|f| f.0 == self.family).map_or("", |f| f.0);
        let total = of(key).count();
        let mut h = format!(
            r#"<section class="card op-journal"><div class="between"><h3>Journal des interventions · {}</h3>"#,
            all.len()
        );
        if total > 0 {
            h.push_str(r#"<button type="button" class="outline" data-op="journalExport">Enregistrer le journal</button>"#);
        }
        let _ = write!(
            h,
            r#"</div><p>Chaque intervention, même annulée ou refusée, avec son heure et le nombre de postes. Aucun nom de poste, de compte ni de paquet. {}</p>"#,
            if days == 0 {
                "Ces lignes s’effacent à la déconnexion et à la fermeture."
            } else {
                "Le journal est chiffré dans votre profil Windows."
            }
        );
        if !self.trouble.is_empty() {
            let _ = write!(h, r#"<p class="ws-alert">{}</p>"#, self.trouble);
        }
        if let Some(ask) = &self.ask {
            let (question, verb) = match ask {
                Ask::Erase(n) => (format!("Effacer définitivement {} ?", count(*n)), "Effacer"),
                Ask::Keep(_, n) => (
                    format!("Cette durée efface définitivement {} du journal.", count(*n)),
                    "Appliquer la durée",
                ),
            };
            let _ = write!(
                h,
                r#"<div class="ws-alert"><p>{question} Les opérations déjà faites ne changent pas.</p><div class="actions"><button type="button" class="danger" data-op="journalApply">{verb}</button><button type="button" class="outline" data-op="cancelJournal">Annuler</button></div></div>"#
            );
        }
        h.push_str(r#"<div class="ws-row" role="group" aria-label="Famille d’opérations">"#);
        for &(id, label) in FAMILIES {
            let _ = write!(
                h,
                r#"<button type="button" class="{}" data-op="journalFamily" data-key="{id}" aria-pressed="{}">{label} · {}</button>"#,
                if id == key { "gradient" } else { "outline" },
                id == key,
                of(id).count()
            );
        }
        h.push_str("</div>");
        if total == 0 {
            h.push_str(r#"<p class="note">Aucune ligne pour l’instant. Les lectures n’y figurent pas.</p>"#);
        } else {
            let keys = ["at", "family", "label", "posts", "decision", "result", "why"];
            let titles: Vec<_> = keys.into_iter().zip(HEADS.iter().copied()).collect();
            let mut sheet = feuille::Sheet::new("journal", "Journal des interventions", &titles);
            for l in of(key) {
                let [_, family, label, posts, decision, result, why] = &l.cells;
                let said = |t: &String| if t == "–" { Value::Null } else { json!(t) };
                let posts = posts.parse::<u64>().map_or(Value::Null, |n| json!({"t":n.to_string(),"n":n}));
                let result = if result == "–" { Value::Null } else { feuille::tag(result, l.tone().trim()) };
                let decision = feuille::tag(decision, if l.warn { "warn" } else { "" });
                let cells = vec![feuille::at((l.line.id / SECOND) as i64), said(family), said(label), posts, decision, result, said(why)];
                sheet.row(l.line.id, Value::Null, false, cells);
            }
            sheet.write(&mut h);
        }
        h.push_str(r#"<form class="ws-row">"#);
        let choices = DAYS.iter().map(|d| (d.0.to_string(), d.1)).collect::<Vec<_>>();
        let choices = choices.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>();
        select(&mut h, "days", "Durée de conservation", &choices, &days.to_string());
        let _ = write!(
            h,
            r#"<button type="button" class="soft" data-op="journalKeep">Appliquer</button><button type="button" class="link" data-op="journalErase"{}>Effacer le journal</button></form><p>Les 1 500 dernières lignes au plus.</p></section>"#,
            if all.is_empty() && self.trouble != UNREADABLE { " disabled" } else { "" }
        );
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::memory::{self, Refusal};
    use std::time::Duration;
    const PRIVATE: &str = "poste-prive-<script>";

    fn status(e: &str) -> &'static str {
        if e.contains("refusé") {
            "denied"
        } else {
            "failed"
        }
    }
    fn shown(html: &str) -> Vec<Value> {
        feuille::sheets(html).pop().map_or(vec![], |s| s["rows"].as_array().unwrap().clone())
    }
    /// Demande et réponse telles que le contrôleur les échange avec la page.
    fn play(j: &mut Journal, v: Value, reply: Value) {
        let watch = j.watch(&v);
        j.settle(watch, &reply.to_string(), status);
    }
    fn yes(action: &str, data: Value) -> Value {
        json!({"action":action,"ok":true,"data":data})
    }
    fn no(action: &str, error: &str) -> Value {
        json!({"action":action,"ok":false,"error":error})
    }
    fn deploy(op: &str, uuids: &[&str]) -> Value {
        json!({"action":"Admin","op":"Deploy","operation":op,"package":PRIVATE,"uuids":uuids})
    }
    fn plan(op: &str, count: usize) -> Value {
        yes("Admin", json!({"op":op,"count":count,"question":PRIVATE,"token":PRIVATE,"package":PRIVATE,"targets":[{"name":PRIVATE}]}))
    }
    fn prompt() -> Value {
        yes("Confirmation", json!({"operation":"Restart","token":PRIVATE,"question":PRIVATE}))
    }
    /// Colonnes affichées, de la ligne la plus récente à la plus ancienne, sans l’heure.
    fn cells(j: &mut Journal) -> Vec<String> {
        j.lines().1.iter().map(|l| l.cells[1..].join(" | ")).collect()
    }
    fn op(j: &mut Journal, v: Value) -> Result<Option<String>, String> {
        j.run(&v)
    }

    #[test]
    fn une_session_mixte_ne_garde_que_des_codes() {
        let j = &mut Journal::default();
        let unlock = json!({"action":"Studio","module":"Annuaire","target":PRIVATE,
            "form":{"op":"accountUnlock","dn":PRIVATE}});
        play(j, unlock, prompt());
        play(j, json!({"action":"Decision","token":PRIVATE,"approved":false}), no("Studio", "Opération annulée."));
        play(j, json!({"action":"Restart","target":PRIVATE}), prompt());
        play(
            j,
            json!({"action":"Decision","token":PRIVATE,"approved":true}),
            yes("Restart", json!({"message":format!("Demande de redémarrage envoyée. {PRIVATE}")})),
        );
        play(j, deploy("install", &["a", "b", "c"]), plan("install", 3));
        play(
            j,
            json!({"action":"Admin","op":"DeployConfirm","token":PRIVATE,"answer":PRIVATE}),
            yes("Admin", json!({"op":"install","count":3,"sent":2,"failed":0,"unknown":1,"skipped":0,"cancelled":true,"rows":[{"name":PRIVATE}],"message":PRIVATE})),
        );
        play(
            j,
            deploy("remove", &["a", "b"]),
            yes("Admin", json!({"blocked":true,"count":1,"uuids":["a"],"message":PRIVATE})),
        );
        play(
            j,
            json!({"action":"Admin","op":"PermissionsPreview","id":4,"changes":{"admin":true}}),
            no("Admin", &format!("Accès refusé par WAPT à {PRIVATE}")),
        );
        assert_eq!(
            cells(j),
            [
                "WAPT | Droits et ACL | – | Refusée | – | Accès refusé",
                "WAPT | Désinstaller le paquet | 2 | Refusée | – | Envoi précédent à vérifier",
                "WAPT | Installer le paquet | 3 | Confirmée | Partiel | Arrêt demandé",
                "Windows | Redémarrage du poste | 1 | Confirmée | Transmis | –",
                "Annuaire | Déverrouillage de compte utilisateur AD | – | Annulée | – | Annulée par l’utilisateur",
            ]
        );
        for (key, total) in [("directory", 1), ("server", 3), ("windows", 1), ("", 5)] {
            op(j, json!({"op":"journalFamily","key":key})).unwrap();
            let export = op(j, json!({"op":"journalExport"})).unwrap().unwrap();
            let html = j.render();
            assert_eq!(export.lines().skip_while(|l| !l.starts_with("Heure")).count(), total + 1);
            assert_eq!(shown(&html).len(), total, "{key}");
            assert!(html.contains(&format!(r#"data-key="{key}" aria-pressed="true""#)));
            for text in [&export, &html, &memory::text(Sealed::Interventions).unwrap().unwrap()] {
                assert!(!text.contains("prive") && !text.contains("script"), "{text}");
            }
        }
        assert!(op(j, json!({"op":"journalFamily","key":PRIVATE})).is_err());
        assert!(op(j, json!({"op":"journalInconnu"})).is_err());
    }

    #[test]
    fn l_accord_s_ecrit_avant_l_operation() {
        let j = &mut Journal::default();
        play(j, deploy("audit", &["a"]), plan("audit", 1));
        let run = j.watch(&json!({"action":"Admin","op":"DeployConfirm"}));
        assert!(matches!(run, Watch::Run(_)));
        // Le programme s’arrête ici. La fenêtre suivante lit une fin inconnue.
        let mut next = Journal::default();
        let line = "WAPT | Lancer un audit WAPT | 1 | Confirmée | Fin inconnue | –";
        assert_eq!(cells(&mut next), [line]);
        assert_eq!(shown(&next.render())[0]["c"][5], json!({"t":"Fin inconnue","g":"warn"}));
        // Sans arrêt, la même ligne reçoit son résultat.
        let sent = json!({"count":1,"sent":1,"failed":0,"unknown":0,"skipped":0});
        j.settle(run, &yes("Admin", sent).to_string(), status);
        assert_eq!(cells(&mut next), ["WAPT | Lancer un audit WAPT | 1 | Confirmée | Transmis | –"]);
    }

    #[test]
    fn une_boite_refermee_est_annulee_ou_expiree() {
        let screen = json!({"action":"Studio","module":"Operations","form":{"op":"open"}});
        for (minutes, next, decision) in [
            (0, screen.clone(), "Annulée | – | Fermée sans confirmation"),
            (0, json!({"action":"ApiLogout"}), "Annulée | – | Session WAPT fermée"),
            (4, screen.clone(), "Expirée | – | Délai de confirmation dépassé"),
            // Une lecture en arrière-plan ne prouve pas que la boîte est fermée.
            (0, json!({"action":"Api","op":"hosts"}), "Préparée | – | –"),
            (4, json!({"action":"Api","op":"hosts"}), "Expirée | – | Délai de confirmation dépassé"),
        ] {
            memory::put(Sealed::Interventions, None);
            let j = &mut Journal::default();
            play(j, deploy("update", &["a", "b"]), plan("update", 2));
            clock::avancer(Duration::from_secs(60 * minutes));
            play(j, next.clone(), yes("Api", json!({})));
            assert_eq!(cells(j), [format!("WAPT | Actualiser l’index WAPT | 2 | {decision}")], "{next}");
        }
        // Une confirmation native attend sa décision, même si l’écran est demandé.
        memory::put(Sealed::Interventions, None);
        let j = &mut Journal::default();
        play(j, json!({"action":"Rename","target":PRIVATE}), prompt());
        play(j, screen, no("Studio", "Terminez d’abord la confirmation affichée."));
        play(j, json!({"action":"Move","target":PRIVATE}), no("Move", "Terminez d’abord la confirmation affichée."));
        assert_eq!(cells(j), ["Annuaire | Renommage | 1 | Préparée | – | –"]);
        // Question retirée par le masquage de l’écran, sans attendre le délai.
        let lost = "Aucune opération en attente de confirmation. Relisez l’état avant de recommencer.";
        for (approved, decision, effect, error, expected) in [
            (true, "expired", "none", "Confirmation expirée.", "Expirée | – | Délai de confirmation dépassé"),
            (false, "expired", "none", "Confirmation expirée.", "Expirée | – | Délai de confirmation dépassé"),
            (true, "invalid", "none", "Valeur de confirmation incorrecte.", "Refusée | – | Confirmation incorrecte"),
            (false, "cancelled", "none", "Opération annulée.", "Annulée | – | Annulée par l’utilisateur"),
            (false, "", "", lost, "Annulée | – | Annulée par l’utilisateur"),
            (true, "", "", lost, "Annulée | – | Fermée sans confirmation"),
            // L’état de l’écriture tranche entre refus, échec et doute.
            (true, "", "none", "Accès refusé au contrôleur", "Refusée | – | Accès refusé"),
            (true, "", "refused", "Accès refusé au contrôleur", "Confirmée | Échec | Accès refusé"),
            (true, "", "partial", "Accès refusé au contrôleur", "Confirmée | Partiel | Accès refusé"),
            (true, "", "uncertain", "Accès refusé au contrôleur", "Confirmée | Non confirmé | Accès refusé"),
            (true, "", "", "Accès refusé au contrôleur", "Confirmée | Non confirmé | Accès refusé"),
            (true, "", "", "Lecture seule activée. Rien n’a été envoyé.", "Refusée | – | Lecture seule activée"),
            (true, "", "", "Fonction désactivée dans la configuration.", "Refusée | – | Fonction désactivée"),
        ] {
            let mut reply = no("Rename", error);
            for (key, value) in [("decision", decision), ("effect", effect)] {
                if !value.is_empty() {
                    reply[key] = json!(value);
                }
            }
            play(j, json!({"action":"Rename","target":PRIVATE}), prompt());
            play(j, json!({"action":"Decision","approved":approved}), reply);
            let expected = format!("Annuaire | Renommage | 1 | {expected}");
            assert_eq!(cells(j)[0], expected, "{approved} {decision} {effect} {error}");
        }
    }

    #[test]
    fn une_decision_de_campagne_s_ecrit_sans_confirmer_la_preparation_ouverte() {
        let j = &mut Journal::default();
        let step = json!({"op":"install","count":3,"expires":180});
        play(j, json!({"action":"Admin","op":"CampaignPrepare","id":"x"}), yes("Admin", step));
        for (choice, label) in [("go", "Poursuivre malgré des échecs"), ("stop", "S’arrêter après des échecs")] {
            play(j, json!({"action":"Admin","op":"CampaignDecide","choice":choice}), yes("Admin", json!({"count":2})));
            let (_, lines) = j.lines();
            let cells = lines.iter().map(|l| l.cells.join("|")).collect::<Vec<_>>().join("\n");
            assert!(cells.contains(&format!("Campagne · {label}|2|Confirmée")), "{cells}");
            assert!(cells.contains("Annulée"), "La préparation ouverte n’est pas confirmée : {cells}");
        }
    }
    #[test]
    fn un_refus_avant_envoi_n_est_pas_un_doute() {
        let j = &mut Journal::default();
        let confirm = json!({"action":"Admin","op":"DeployConfirm"});
        let step = yes("Admin", json!({"op":"install","count":7,"token":"x"}));
        play(j, json!({"action":"Admin","op":"CampaignPrepare","id":"x"}), step.clone());
        play(j, confirm.clone(), no("Admin", "Le plan de campagne a changé. Relisez les états."));
        assert_eq!(cells(j)[0], "WAPT | Campagne · Installer le paquet | 7 | Refusée | – | Changé depuis la préparation");
        play(j, json!({"action":"Admin","op":"CampaignPrepare","id":"x"}), step);
        clock::avancer(Duration::from_secs(181));
        play(j, confirm, no("Admin", "Confirmation incorrecte ou expirée. Préparez à nouveau la sélection."));
        assert_eq!(cells(j)[0], "WAPT | Campagne · Installer le paquet | 7 | Expirée | – | Délai de confirmation dépassé");
        // Une écriture sans aperçu, choisie puis abandonnée dans la boîte Windows.
        play(j, json!({"action":"RestoreMenu"}), no("RestoreMenu", "Sélection annulée."));
        assert_eq!(cells(j)[0], "Windows | Restauration du menu | – | Annulée | – | Annulée par l’utilisateur");
        let done = yes("ApplyMenu", json!({"applied":true,"changed":true,"message":PRIVATE}));
        play(j, json!({"action":"ApplyMenu"}), done);
        assert_eq!(cells(j)[0], "Windows | Mise à jour du menu | – | Confirmée | Vérifié | –");
        // Après l’accord, une erreur WADS peut suivre une écriture partielle.
        play(j, json!({"action":"Admin","op":"ImagingPrepare","uuids":["a"]}), plan("", 1));
        play(j, json!({"action":"Admin","op":"ImagingConfirm"}), no("Admin", "Opération arrêtée."));
        assert_eq!(cells(j)[0], "WAPT | Attente WADS | 1 | Confirmée | Non confirmé | Arrêt demandé");
    }

    /// La page referme une question d’elle-même. Ce refus n’est celui de personne.
    #[test]
    fn un_compte_a_rebours_ecoule_n_est_pas_une_annulation() {
        let after = |expires: Value, millis: u64, approved: bool| {
            memory::put(Sealed::Interventions, None);
            let j = &mut Journal::default();
            let mut question = prompt();
            question["data"]["expires"] = expires;
            play(j, json!({"action":"Rename","target":PRIVATE}), question);
            clock::avancer(Duration::from_millis(millis));
            let reply = if approved { yes("Rename", json!({})) } else { no("Rename", "Opération annulée.") };
            play(j, json!({"action":"Decision","approved":approved}), reply);
            cells(j)[0].split(" | ").nth(3).unwrap().to_owned()
        };
        assert_eq!(after(json!(60), 50_000, false), "Annulée");
        assert_eq!(after(json!(60), 59_500, false), "Expirée");
        // Un accord de la dernière seconde reste un accord.
        assert_eq!(after(json!(60), 59_500, true), "Confirmée");
        // Sans durée annoncée, ou trop longue, celle du contrôleur compte.
        for expires in [Value::Null, json!(900)] {
            assert_eq!(after(expires.clone(), 110_000, false), "Annulée", "{expires}");
            assert_eq!(after(expires.clone(), 119_500, false), "Expirée", "{expires}");
        }
        // Même règle pour une boîte tenue par la page.
        for (millis, decision) in [(50_000, "Annulée"), (59_500, "Expirée")] {
            memory::put(Sealed::Interventions, None);
            let j = &mut Journal::default();
            let mut question = plan("update", 2);
            question["data"]["expires"] = json!(60);
            play(j, deploy("update", &["a", "b"]), question);
            clock::avancer(Duration::from_millis(millis));
            play(j, json!({"action":"ApiLogout"}), yes("ApiLogout", json!({})));
            assert!(cells(j)[0].contains(decision), "{millis} ms");
        }
    }

    #[test]
    fn chaque_motif_vient_de_la_liste_fermee() {
        for (error, why) in [
            ("Lecture seule activée. Rien n’a été envoyé.", Why::Reading),
            ("Fonction désactivée dans la configuration.", Why::Off),
            ("Le compte est déjà désactivé.", Why::Other),
            ("Un envoi du même paquet attend une relecture sur 2 postes : a, b.", Why::Receipt),
            ("Session WAPT expirée (HTTP 401). Reconnectez-vous.", Why::Session),
            ("Lecture interrompue.", Why::Stopped),
            ("Opération arrêtée.", Why::Stopped),
            ("Session interrompue. Reconnectez-vous.", Why::Session),
            ("Réponse interrompue ou inconnue. Vérifiez dans l’annuaire.", Why::Lost),
            ("Communication HTTPS interrompue. Vérifiez le serveur.", Why::Lost),
            ("Opération acceptée, relecture non concluante.", Why::Unsure),
            ("Résultat non confirmé. Contrôlez l’unité parente.", Why::Unsure),
            ("Délégation non confirmée pour cette modification.", Why::Rights),
            ("Droit de créer un groupe non confirmé dans cette unité.", Why::Rights),
            ("Accès refusé à poste-prive", Why::Denied),
            ("Accès refusé. Aucun compte modifié.", Why::Denied),
            ("Les droits ou l’identité ont changé. Rechargez les comptes.", Why::Changed),
            ("Objet, valeur ou contrôleur modifié. Relisez la fiche.", Why::Changed),
            ("Compte modifié ou état indisponible. Relisez la fiche.", Why::Changed),
            ("Relevé périmé. Relisez le parc avant d’agir.", Why::Changed),
            ("poste-prive en panne", Why::Other),
        ] {
            assert_eq!(Why::of(error, status), why, "{error}");
            assert!(!why.label().contains("prive"));
        }
    }

    #[test]
    fn la_duree_choisie_purge_sans_toucher_aux_lignes_recentes() {
        const DAY: Duration = Duration::from_secs(24 * 3600);
        let j = &mut Journal::default();
        let restart = |j: &mut Journal| {
            play(j, json!({"action":"StartService","target":PRIVATE}), prompt());
            play(j, json!({"action":"Decision","approved":false}), no("StartService", "Opération annulée."));
        };
        restart(j);
        clock::avancer(DAY * 10);
        restart(j);
        assert_eq!(j.lines().1.len(), 2);
        // Raccourcir prévient avant d’effacer. Annuler ne change rien.
        op(j, json!({"op":"journalKeep","days":"7"})).unwrap();
        assert!(j.render().contains("efface définitivement 1 ligne du journal"));
        op(j, json!({"op":"cancelJournal"})).unwrap();
        assert!(op(j, json!({"op":"journalApply"})).is_err());
        assert_eq!((j.lines().0, j.lines().1.len()), (30, 2));
        op(j, json!({"op":"journalKeep","days":"7"})).unwrap();
        op(j, json!({"op":"journalApply"})).unwrap();
        assert_eq!((j.lines().0, j.lines().1.len()), (7, 1));
        // Allonger s’applique tout de suite. La durée passée, la lecture suffit à purger.
        op(j, json!({"op":"journalKeep","days":"30"})).unwrap();
        assert_eq!((j.lines().0, j.lines().1.len()), (30, 1));
        clock::avancer(DAY * 31);
        assert_eq!(Journal::default().lines().1.len(), 0);
        assert!(!memory::text(Sealed::Interventions).unwrap().unwrap().contains("StartService"));
        for days in ["", "8", "-1", "3000"] {
            assert!(op(j, json!({"op":"journalKeep","days":days})).is_err());
        }
        // Session seulement : rien n’est écrit et une autre fenêtre ne lit rien.
        op(j, json!({"op":"journalKeep","days":"0"})).unwrap();
        restart(j);
        assert_eq!((j.lines().1.len(), Journal::default().lines().1.len()), (1, 0));
        assert_eq!(memory::text(Sealed::Interventions).unwrap().unwrap(), r#"{"days":0,"lines":[]}"#);
        assert!(j.render().contains("s’effacent à la déconnexion"));
        op(j, json!({"op":"journalKeep","days":"30"})).unwrap();
        assert_eq!(Journal::default().lines().1.len(), 1);
    }

    #[test]
    fn un_profil_refuse_ne_perd_ni_ligne_ni_operation() {
        let j = &mut Journal::default();
        let done = |j: &mut Journal| play(j, json!({"action":"ApplyMenu"}), yes("ApplyMenu", json!({"applied":false,"changed":false})));
        for refusal in [Refusal::Writes, Refusal::All] {
            memory::refuse(Sealed::Interventions, refusal);
            done(j);
            assert!(j.render().contains("refuse le journal"));
            assert!(op(j, json!({"op":"journalKeep","days":"90"})).is_err());
        }
        assert_eq!((j.lines().1.len(), memory::text(Sealed::Interventions)), (2, None));
        memory::refuse(Sealed::Interventions, Refusal::None);
        assert!(!j.render().contains("refuse le journal"));
        assert_eq!((Journal::default().lines().1.len(), j.memory.len()), (2, 0));
        // Un contenu illisible n’est jamais écrasé sans demande.
        for damaged in [None, Some("{\"days\":30"), Some("{\"days\":31,\"lines\":[]}")] {
            memory::put(Sealed::Interventions, Some(damaged));
            done(j);
            assert!(j.render().contains("illisible"));
            assert_eq!(memory::text(Sealed::Interventions), Some(damaged.map(str::to_owned)));
            op(j, json!({"op":"journalErase"})).unwrap();
            assert!(op(j, json!({"op":"journalApply"})).is_ok());
            assert_eq!((j.lines().0, j.lines().1.len()), (30, 0));
        }
    }

    #[test]
    fn effacer_demande_un_accord_et_garde_la_duree() {
        let j = &mut Journal::default();
        op(j, json!({"op":"journalKeep","days":"90"})).unwrap();
        for _ in 0..26 {
            play(j, json!({"action":"ApplyMenu"}), no("ApplyMenu", "Accès refusé"));
        }
        assert_eq!(shown(&j.render()).len(), 26);
        op(j, json!({"op":"journalErase"})).unwrap();
        assert!(j.render().contains("Effacer définitivement 26 lignes ?"));
        op(j, json!({"op":"journalFamily","key":""})).unwrap();
        assert!(!j.render().contains("journalApply"));
        op(j, json!({"op":"journalErase"})).unwrap();
        op(j, json!({"op":"journalApply"})).unwrap();
        assert_eq!((j.lines().0, j.lines().1.len()), (90, 0));
        assert!(op(j, json!({"op":"journalExport"})).is_err());
        assert!(j.render().contains(r#"data-op="journalErase" disabled"#));
    }

    #[test]
    fn le_journal_reste_borne_et_se_coupe() {
        let mut shelf = Shelf::default();
        let start = now();
        for i in 0..(MAX as u64 + 40) {
            shelf.put(&Line {
                id: start + i,
                what: "accountEnforceExpiry".into(),
                posts: Some(100_000),
                decision: Decision::Confirmed,
                result: Some(Outcome::Unchanged),
                why: Some(Why::Unavailable),
            });
        }
        shelf.trim(start);
        assert_eq!((shelf.lines.len(), shelf.lines[0].id), (MAX, start + 40));
        // Même au plus long, une ligne tient : le profil n’en écarte aucune autre.
        assert!(shelf.text().unwrap().len() <= SEALED_MAX);
        assert_eq!(shelf.lines.len(), MAX);
        let full = shelf.text().ok();
        memory::put(Sealed::Interventions, Some(full.as_deref()));
        let j = &mut Journal { off: true, ..Default::default() };
        play(j, json!({"action":"ApplyMenu"}), no("ApplyMenu", "Accès refusé"));
        assert!(j.render().is_empty() && j.memory.is_empty());
        assert!(memory::text(Sealed::Interventions).flatten() == full, "Ligne écrite, journal coupé");
        assert!(op(j, json!({"op":"journalExport"})).is_err());
        j.off = false;
        assert_eq!(j.lines().1.len(), MAX);
        assert!(MAX == 1_500 && j.render().contains("Les 1 500 dernières lignes au plus."));
        // Une opération retirée d’une version suivante ne montre pas son code.
        let odd = r#"{"days":30,"lines":[[ID,"poste-prive",null,"c",null,null]]}"#;
        memory::put(Sealed::Interventions, Some(Some(&odd.replace("ID", &start.to_string()))));
        assert_eq!(cells(j), ["– | Autre opération | – | Confirmée | Fin inconnue | –"]);
    }
}
