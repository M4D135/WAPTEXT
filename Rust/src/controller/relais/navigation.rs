//! Navigation de la seule fenêtre ayant accepté le pilotage. Jamais de texte
//! de l'appelant dans le script exécuté par WebView2, ni de commande différée.
use super::rapprochement::{self, Fiche};
use super::{json, Call, Controller, Session, Value};
use crate::lectures;
pub(super) const BY_USER: &str = "inventory.by_user";
pub(super) const INVENTORY_OPEN: &str = "inventory.open";
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{sync_channel, Receiver, SyncSender, TryRecvError},
    Arc,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(super) const OPEN: &str = "workspace.open";
pub(super) const FOCUS: &str = "workspace.focus";
const DELAI: Duration = Duration::from_secs(4);
// Seules les pages consultables de l'espace de travail sont proposées.
// Une page avec des secrets ou un outil de maintenance reste locale.
pub(crate) const PAGES: &[&str] = &[
    "Postes",
    "Parc",
    "Supervision",
    "Depot",
    "Applications",
    "Operations",
    "Lots",
    "Accueil",
    "Terrain",
    "Annuaire",
    "Analyse",
    "Requetes",
    "Garanties",
    "Traiter",
    "Inventaire",
];

pub(super) fn catalogue(commands: &mut Vec<Value>, c: &Controller<'_>) {
    if rapprochement::permis(c) {
        commands.push(
            json!({"name":BY_USER,"effect":"read","params":{"user":"text"},
            "description":"Après accord local, chercher un compte exact dans le relevé"}),
        );
        commands.push(
            json!({"name":INVENTORY_OPEN,"effect":"navigate","params":{"id":"text"},
            "description":"Afficher la fiche choisie dans le dernier rapprochement autorisé"}),
        );
    }
    commands.push(
        json!({"name":OPEN,"effect":"navigate","params":{"section":"text"},
        "description":"Ouvrir une section de consultation autorisée dans la fenêtre liée"}),
    );
    commands.push(json!({"name":FOCUS,"effect":"navigate","params":{},
        "description":"Demander le premier plan pour la fenêtre liée"}));
}

enum Geste {
    Ouvrir(&'static str),
    Focus,
    Recherche(String),
    Fiche(Fiche),
}

impl Geste {
    fn lire(c: &Controller<'_>, q: &Call) -> Option<Self> {
        match q.name.as_str() {
            OPEN if q.args.len() == 1 => {
                let key = q.args.get("section")?.as_str()?;
                let page = PAGES.iter().copied().find(|&id| id == key)?;
                (!c.off(page) && lectures::PAGES.contains(&page)).then_some(Self::Ouvrir(page))
            }
            FOCUS if q.args.is_empty() => Some(Self::Focus),
            _ => None,
        }
    }
    fn nom(&self) -> &'static str {
        match self {
            Self::Ouvrir(_) => OPEN,
            Self::Focus => FOCUS,
            Self::Recherche(_) => BY_USER,
            Self::Fiche(_) => INVENTORY_OPEN,
        }
    }
    fn autorise(&self, c: &Controller<'_>) -> bool {
        match self {
            Self::Ouvrir(id) => !c.off(id),
            Self::Focus => true,
            Self::Recherche(_) => rapprochement::permis(c),
            Self::Fiche(f) => f.valide(c),
        }
    }
}

pub(crate) struct Requete {
    section: Option<&'static str>,
    index: Option<usize>,
    pub(crate) confirmation: Option<String>,
    focus: bool,
    revision: u64,
    limite: Instant,
    fin_ms: u128,
    actif: Arc<AtomicBool>,
    retour: SyncSender<bool>,
}
fn maintenant_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

impl Requete {
    pub(crate) fn valide(&self) -> bool {
        self.actif.load(Ordering::Acquire)
            && Instant::now() < self.limite
            && maintenant_ms() < self.fin_ms
    }
    pub(crate) fn focus(&self) -> bool {
        self.focus
    }
    pub(crate) fn script(&self) -> String {
        // La clé provient de la table statique, la révision du relevé Rust.
        let args = json!([
            self.section,
            self.revision.to_string(),
            self.fin_ms,
            self.index
        ]);
        format!("window.wxBureauLie?.(...{args}) === true")
    }
    pub(crate) fn finir(&self, ok: bool) {
        let _ = self.retour.try_send(ok && self.valide());
    }
}

struct Attente {
    id: u64,
    revision: u64,
    geste: Geste,
    actif: Arc<AtomicBool>,
    limite: Instant,
    reponse: Receiver<bool>,
}
impl Attente {
    fn noter(&self, status: &'static str) {
        lectures::log(
            self.geste.nom(),
            lectures::Origin::Relais,
            self.revision,
            self.id,
            status,
        )
    }
}
impl Drop for Attente {
    fn drop(&mut self) {
        if self.actif.swap(false, Ordering::AcqRel) {
            self.noter("cancelled");
        }
    }
}
pub(crate) struct Bureau {
    vers_fenetre: SyncSender<Requete>,
    en_cours: Option<Attente>,
    fiches: Vec<Fiche>,
}
pub(crate) fn paire() -> (Bureau, Receiver<Requete>) {
    let (vers_fenetre, lecture) = sync_channel(1);
    (
        Bureau {
            vers_fenetre,
            en_cours: None,
            fiches: Vec::new(),
        },
        lecture,
    )
}
impl Bureau {
    pub(super) fn attend(&self) -> bool {
        self.en_cours.is_some()
    }
    pub(super) fn demander(&mut self, s: &mut Session, c: &Controller<'_>, q: &Call) -> bool {
        if self.attend()
            || !s.active(c)
            || q.v != 1
            || q.op != "call"
            || q.id <= s.last
            || q.revision != s.revision
        {
            return false;
        }
        let (geste, confirmation) = match q.name.as_str() {
            BY_USER if q.args.len() == 1 && rapprochement::permis(c) => {
                self.fiches.clear();
                let Some(user) = q
                    .args
                    .get("user")
                    .and_then(Value::as_str)
                    .filter(|u| rapprochement::compte(u))
                else {
                    return false;
                };
                (Geste::Recherche(user.to_owned()),Some(format!("Rechercher le compte exact « {user} » dans les sessions connectées ou les derniers comptes observés du relevé ? Les noms et identifiants des postes correspondants seront transmis au programme lié. Aucun accès à l’annuaire.")))
            }
            INVENTORY_OPEN if q.args.len() == 1 => {
                let choix = q.args.get("id").and_then(Value::as_str);
                let Some(fiche) = self
                    .fiches
                    .iter()
                    .find(|f| Some(f.id.as_str()) == choix && f.valide(c))
                    .cloned()
                else {
                    return false;
                };
                let question=(self.fiches.len()>1).then(||format!("Plusieurs postes correspondent. Ouvrir la fiche de « {} » dans la console liée ?",fiche.nom));
                self.fiches.clear();
                (Geste::Fiche(fiche), question)
            }
            _ => {
                let Some(g) = Geste::lire(c, q) else {
                    return false;
                };
                (g, None)
            }
        };
        let delai = if confirmation.is_some() {
            Duration::from_secs(90)
        } else {
            DELAI
        };
        let limite = (Instant::now() + delai).min(s.deadline);
        let fin_ms = (maintenant_ms() + delai.as_millis()).min(s.expires as u128 * 1000);
        let actif = Arc::new(AtomicBool::new(true));
        let (retour, reponse) = sync_channel(1);
        let (section, index) = match &geste {
            Geste::Ouvrir(id) => (Some(*id), None),
            Geste::Fiche(f) => (Some("Accueil"), Some(f.index)),
            _ => (None, None),
        };
        let requete = Requete {
            section,
            index,
            confirmation,
            focus: matches!(geste, Geste::Focus),
            revision: s.revision,
            limite,
            fin_ms,
            actif: actif.clone(),
            retour,
        };
        if !requete.valide() || self.vers_fenetre.try_send(requete).is_err() {
            return false;
        }
        s.last = q.id;
        let attente = Attente {
            id: q.id,
            revision: s.revision,
            geste,
            actif,
            limite,
            reponse,
        };
        attente.noter("started");
        self.en_cours = Some(attente);
        true
    }
    pub(super) fn verifier(&mut self, c: &Controller<'_>, sortie: &SyncSender<Value>) -> bool {
        let Some(attente) = &self.en_cours else {
            return false;
        };
        if !attente.geste.autorise(c) || c.session.revision != attente.revision {
            return false;
        }
        let ok = match attente.reponse.try_recv() {
            Ok(v) => v && Instant::now() < attente.limite,
            Err(TryRecvError::Empty) if Instant::now() < attente.limite => return true,
            _ => false,
        };
        let resultat = if !ok {
            None
        } else {
            match &attente.geste {
                Geste::Recherche(user) => rapprochement::chercher(c, user).map(|fiches| {
                    self.fiches = fiches;
                    json!({"machines":self.fiches.iter().map(Fiche::resume).collect::<Vec<_>>()})
                }),
                Geste::Focus => Some(json!({"focused":true})),
                _ => Some(json!({"opened":true})),
            }
        };
        let msg = json!({"v":1,"op":"result","id":attente.id,"revision":attente.revision,"ok":resultat.is_some(),"value":resultat});
        attente.actif.store(false, Ordering::Release);
        attente.noter(if resultat.is_some() { "ok" } else { "denied" });
        self.en_cours = None;
        sortie.try_send(msg).is_ok()
    }
}
