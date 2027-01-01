//! Répartiteur des demandes de la page. Chaque lecture part dans son propre fil.
//! Les écritures, les confirmations et les sessions restent dans le fil du
//! contrôleur, une à la fois et dans l’ordre. Ce fil est aussi le seul à prendre
//! en compte ce qu’une lecture rapporte.
use super::*;
use crate::{
    admin::{Etape, Lue, Session},
    domenia, releves,
    voies::{voie, Voie},
    Route, END,
};
use std::{
    collections::VecDeque,
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc::{Receiver, RecvTimeoutError},
        Arc, Mutex, MutexGuard, PoisonError,
    },
};

/// Lectures WAPT simultanées. Au-delà, le serveur et le poste n’y gagnent rien.
const WAPT: usize = 3;
/// Avec celles qu’un arrêt a libérées mais que le serveur n’a pas encore rendues.
const WAPT_AVEC_ARRETS: usize = 6;
const POSTES: usize = 4;
const FILE: usize = 64;
/// Attente d’une lecture arrêtée avant de passer outre. Son résultat est jeté.
const PATIENCE: Duration = Duration::from_secs(5);
/// Nom du fil du contrôleur, puis celui de chaque lecture.
pub(crate) const FIL: &str = "WAPTEXT";
const LECTURE: &str = "WAPTEXT lecture";

const ARRET: &str = "Opération arrêtée.";
const ARRET_AVANT: &str = "Opération arrêtée avant son départ. Rien n’a été envoyé.";
const ABANDON: &str = "Lecture abandonnée. La session ou le compte a changé.";
const INTERNE: &str = "La lecture s’est interrompue sur une erreur interne. Relancez-la.";
const INTERNE_AD: &str =
    "La lecture s’est interrompue sur une erreur interne. Rouvrez l’annuaire.";
const RELEVE: &str =
    "Le relevé WAPT a changé pendant cette lecture. Affichez de nouveau l’annuaire.";
const RELEVE_MESURES: &str =
    "Le relevé WAPT a changé pendant cette lecture. Rechargez la supervision.";
const CONFIRMATION: &str = "Terminez d’abord la confirmation affichée.";
const GARDE: &str = "Le relevé n’a pas pu être gardé sur ce PC à cause d’une erreur interne.";

pub(crate) enum Evenement {
    /// Message de la page, ou signal de fermeture de la fenêtre.
    Message(String),
    /// Fin d’une lecture, envoyée par son propre fil.
    Fini(Box<Fin>),
    /// Le relevé affiché est gardé sur ce PC, ou n’a pas pu l’être.
    Garde(Result<releves::Suite, String>),
    /// Un arrêt vient d’être noté dans le registre.
    Reveil,
}
pub(crate) struct Fin {
    rid: u64,
    generation: u64,
    retour: Retour,
}
/// `None` : la lecture s’est interrompue sur une panique.
enum Retour {
    Wapt(Option<Box<Lue>>),
    Local(Option<Local>),
}
struct Local {
    resultat: Data,
    etat: Option<domenia::State>,
    fleet: Vec<Value>,
    /// Sessions lues par ce fil, à rappeler avant un redémarrage.
    seated: Vec<(String, String)>,
}

/// Registre d’arrêt. La fenêtre y écrit sans attendre le contrôleur.
#[derive(Default)]
pub(crate) struct Arrets {
    /// Opération exclusive : 0 au repos, 1 en cours, 2 arrêt demandé.
    exclusif: AtomicU8,
    table: Mutex<Table>,
}
#[derive(Default)]
struct Table {
    /// Une opération exclusive occupe le contrôleur, avec ou sans numéro.
    occupe: bool,
    exclusif: Option<u64>,
    travaux: Vec<(u64, Arc<AtomicU8>)>,
    /// Arrêts arrivés avant le départ de la demande visée.
    avance: VecDeque<u64>,
    fermeture: bool,
}
impl Arrets {
    fn table(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Sans numéro, l’arrêt vise l’opération exclusive en cours.
    pub(crate) fn demander(&self, rid: Option<u64>) {
        let mut t = self.table();
        let Some(rid) = rid else {
            if t.occupe {
                self.exclusif.store(2, SeqCst);
            }
            return;
        };
        if let Some((_, drapeau)) = t.travaux.iter().find(|(n, _)| *n == rid) {
            drapeau.store(2, SeqCst);
        } else if t.occupe && t.exclusif == Some(rid) {
            self.exclusif.store(2, SeqCst);
        } else {
            if t.avance.len() == FILE {
                t.avance.pop_front();
            }
            t.avance.push_back(rid);
        }
    }
    /// Fermeture de la fenêtre. Plus rien ne démarre ensuite.
    pub(crate) fn tout(&self) {
        let mut t = self.table();
        t.fermeture = true;
        if t.occupe {
            self.exclusif.store(2, SeqCst);
        }
        for (_, drapeau) in &t.travaux {
            drapeau.store(2, SeqCst);
        }
    }
    /// Départ d’une opération exclusive. Faux si son arrêt est déjà demandé.
    fn debut(&self, rid: Option<u64>) -> bool {
        let mut t = self.table();
        (t.occupe, t.exclusif) = (true, rid);
        self.exclusif.store(0, SeqCst);
        !(rid.is_some_and(|n| t.retirer(n)) || t.fermeture)
    }
    fn fin(&self) {
        let mut t = self.table();
        (t.occupe, t.exclusif) = (false, None);
        self.exclusif.store(0, SeqCst);
    }
    /// Départ d’une lecture, avec son propre drapeau.
    fn engager(&self, rid: u64) -> Option<Arc<AtomicU8>> {
        let mut t = self.table();
        if t.fermeture || t.retirer(rid) {
            return None;
        }
        let drapeau = Arc::new(AtomicU8::new(1));
        t.travaux.push((rid, drapeau.clone()));
        Some(drapeau)
    }
    fn liberer(&self, rid: u64) {
        self.table().travaux.retain(|(n, _)| *n != rid);
    }
}
impl Table {
    fn retirer(&mut self, rid: u64) -> bool {
        let rang = self.avance.iter().position(|n| *n == rid);
        rang.is_some_and(|i| self.avance.remove(i).is_some())
    }
}

/// Numéro donné par la page. Sans lui, la demande suit le chemin immédiat.
pub(crate) fn numero(v: &Value) -> Option<u64> {
    v["rid"].as_u64().filter(|n| *n > 0)
}
/// Recopier le numéro. Chaque réponse est un objet JSON qui a au moins un champ.
fn numeroter(mut message: String, rid: Option<u64>) -> String {
    if let Some(n) = rid {
        message.insert_str(1, &format!("\"rid\":{n},"));
    }
    message
}
/// Écran d’une demande. Une lecture arrêtée n’y annonce plus rien.
struct Numerote {
    vue: Sender<String>,
    rid: Option<u64>,
    drapeau: Option<Arc<AtomicU8>>,
}
impl Ecran for Numerote {
    fn send(&self, message: String) -> Result<(), String> {
        if self.drapeau.as_ref().is_some_and(|d| arretee(d)) {
            return Ok(());
        }
        Ecran::send(&self.vue, numeroter(message, self.rid))
    }
}
fn arretee(drapeau: &AtomicU8) -> bool {
    drapeau.load(SeqCst) == 2
}
/// Postes déjà reçus. Le nombre vient de la réponse, sans estimation du total.
fn recus(ecran: Numerote) -> impl FnMut(usize) + 'static {
    move |n| {
        let s = if n > 1 { "s" } else { "" };
        let texte = format!("Lecture des postes · {} ligne{s} reçue{s}", crate::queries::grouped(n));
        let p = json!({"status":texte,"canStop":true,"lines":n});
        let _ = ecran.send(response("Progress", Ok(p)));
    }
}

/// Demande qui ouvre, ferme ou change la session ou le compte.
pub(super) fn rupture(v: &Value) -> bool {
    match string(&v["action"]) {
        "ApiLogout" => true,
        // L’aperçu ne change rien : les lectures en cours continuent.
        "UseAccount" | "SaveAccount" | "SessionAccount" | "DeleteAccount" => v["preview"] != true,
        "Api" => matches!(string(&v["op"]), "probe" | "connect" | "kept"),
        "Admin" => string(&v["op"]) == "SetupTLS",
        _ => false,
    }
}
/// Demande qui a besoin de l’écran Annuaire, ou qui écrit dans l’annuaire.
fn annuaire(v: &Value) -> bool {
    match string(&v["action"]) {
        "Studio" => v["module"] == "Annuaire",
        "RefreshAdMetrics" | "Move" | "Rename" => true,
        _ => false,
    }
}

/// Demande qui lit ou efface les données gardées sur ce PC. L’enregistrement en cours
/// finit d’abord : rien ne se repose après un effacement.
fn conservees(v: &Value) -> bool {
    match string(&v["action"]) {
        "KeptFleet" | "Summaries" => true,
        "Admin" => matches!(string(&v["op"]), "LocalState" | "LocalKeep" | "LocalErase" | "LocalPreview" | "LocalClear"),
        _ => false,
    }
}

/// Demandes qui protègent la fenêtre. Elles n’attendent ni la réponse à une question,
/// ni une écriture arrivée plus tôt et pas encore partie.
fn urgente(action: &str) -> bool {
    matches!(action, "ReadOnly" | "Mask")
}

struct Demande {
    rid: Option<u64>,
    action: String,
    v: Value,
    voie: Voie,
    /// Dernière attente annoncée à la page.
    annonce: &'static str,
    /// Fin de l’attente des lectures arrêtées, pour un changement de session.
    limite: Option<Instant>,
}
/// Lecture partie dans son fil.
struct Cours {
    rid: u64,
    action: String,
    voie: Voie,
    drapeau: Arc<AtomicU8>,
    depuis: Instant,
    /// Phase du diagnostic. Vide si cette action n’y figure pas.
    phase: String,
    revision: u64,
    /// La page a déjà sa réponse. Le résultat sera ignoré.
    repondu: bool,
}

/// Tout ce qu’une lecture d’annuaire ou de poste emporte.
struct Bagage {
    root: PathBuf,
    initial: (String, String),
    directory: directory::Directory,
    session: Session,
    etat: Option<domenia::State>,
    disabled: Value,
    action: String,
    v: Value,
    #[cfg(test)]
    essai: Option<Essai>,
}
/// Travail fictif des essais. Sans réponse, la vraie commande s’exécute.
#[cfg(test)]
type Essai = Arc<
    dyn Fn(&mut Controller, &Value, &(dyn Fn() -> bool + Sync), &mut dyn FnMut(Value)) -> Option<Data>
        + Send
        + Sync,
>;
impl Bagage {
    /// La commande passe par le contrôleur ordinaire, monté sur ces copies.
    fn executer(
        self,
        stop: &(dyn Fn() -> bool + Sync),
        progress: &mut dyn FnMut(Value),
    ) -> Option<Local> {
        let annuaire = self.etat.is_some();
        let mut console = Controller::new(&self.root, Launch::default());
        console.initial = self.initial;
        console.directory = self.directory;
        console.session = self.session;
        console.studio.directory = self.etat.unwrap_or_default();
        console.started = true;
        console.disabled = self.disabled;
        let (action, mut v) = (self.action, self.v);
        #[cfg(test)]
        let essai = self.essai;
        // Une panique laisse l’état emprunté dans un doute. Il est alors perdu, et
        // le contrôleur repart d’un écran Annuaire neuf.
        catch_unwind(AssertUnwindSafe(|| {
            #[cfg(test)]
            if let Some(r) = essai.and_then(|run| run(&mut console, &v, stop, progress)) {
                return r;
            }
            console.execute(&action, &mut v, stop, progress, None)
        }))
        .ok()
        .map(|resultat| Local {
            resultat,
            etat: annuaire.then(|| std::mem::take(&mut console.studio.directory)),
            fleet: std::mem::take(&mut console.fleet),
            seated: std::mem::take(&mut console.seated),
        })
    }
}

type Travail = Box<dyn FnOnce() + Send>;
type Lanceur = fn(Travail) -> std::io::Result<()>;
fn dans_un_fil(travail: Travail) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name(LECTURE.into())
        .spawn(travail)
        .map(drop)
}

pub(crate) struct Moteur<'a> {
    console: Controller<'a>,
    arrets: Arc<Arrets>,
    vue: Sender<String>,
    retour: Sender<Evenement>,
    file: VecDeque<Demande>,
    liaison: Option<super::relais::Canal>,
    cours: Vec<Cours>,
    /// Change avec la session ou le compte. Un résultat antérieur est jeté.
    generation: u64,
    repere: (usize, bool),
    /// Demande qui a ouvert la confirmation affichée.
    confirmation: Option<u64>,
    /// Une protection demandée pendant une lecture d’annuaire attend le retour de l’écran.
    desarmer: bool,
    /// Dernier relevé confié au coffre, enregistrements en cours et dernier échec.
    confiee: u64,
    gardes: usize,
    garde_ratee: bool,
    fermee: bool,
    // Après une rupture, une lecture peut encore attendre sa réponse dans un fil.
    // La démonstration reste interdite jusqu’à la fin effective de ce travail.
    oubliees: usize,
    exercice: Option<demonstration::Options>,
    patience: Duration,
    lancer: Lanceur,
    #[cfg(test)]
    essai: Option<Essai>,
}
impl<'a> Moteur<'a> {
    pub(crate) fn new(
        console: Controller<'a>,
        arrets: Arc<Arrets>,
        vue: Sender<String>,
        retour: Sender<Evenement>,
    ) -> Self {
        Self {
            repere: console.session.repere(),
            console,
            arrets,
            vue,
            retour,
            file: VecDeque::new(),
            liaison: None,
            cours: vec![],
            generation: 0,
            confirmation: None,
            desarmer: false,
            confiee: 0,
            gardes: 0,
            garde_ratee: false,
            fermee: false,
            oubliees: 0,
            exercice: None,
            patience: PATIENCE,
            lancer: dans_un_fil,
            #[cfg(test)]
            essai: None,
        }
    }
    #[cfg(windows)]
    pub(crate) fn lier(&mut self, bureau:Option<super::relais::navigation::Bureau>) {
        self.liaison = super::relais::Canal::open(bureau).ok();
    }

    /// Boucle du contrôleur, jusqu’à la fermeture de la fenêtre.
    pub(crate) fn tourner(
        mut self,
        demandes: &Receiver<Evenement>,
    ) -> Option<demonstration::Options> {
        while !self.fermee {
            let suite = match demandes.recv_timeout(Duration::from_millis(500)) {
                Ok(e) => self.traiter(e),
                Err(RecvTimeoutError::Timeout) => {
                    self.console.expire();
                    self.avancer();
                    true
                }
                Err(RecvTimeoutError::Disconnected) => false,
            };
            if !suite {
                break;
            }
        }
        self.liaison = None;
        let exercice = self.exercice.take();
        self.fermer(demandes);
        exercice
    }
    /// Faux demande la fermeture.
    pub(crate) fn traiter(&mut self, e: Evenement) -> bool {
        match e {
            Evenement::Message(raw) => return self.recevoir(raw),
            Evenement::Fini(fin) => self.finir(*fin),
            Evenement::Garde(suite) => self.garde(suite),
            Evenement::Reveil => (),
        }
        self.avancer();
        true
    }
    /// Tout arrêter et attendre les lectures, sans jamais bloquer la fermeture.
    /// Une demande qui attendait son tour n’est pas envoyée.
    fn fermer(mut self, demandes: &Receiver<Evenement>) {
        self.arrets.tout();
        self.file.clear();
        for c in &self.cours {
            c.noter("stopped");
        }
        let limite = std::time::Instant::now() + self.patience;
        while !self.cours.is_empty() || self.gardes > 0 {
            let reste = limite.saturating_duration_since(std::time::Instant::now());
            match demandes.recv_timeout(reste) {
                Ok(Evenement::Fini(fin)) => self.cours.retain(|c| c.rid != fin.rid),
                Ok(Evenement::Garde(_)) => self.gardes -= 1,
                Ok(_) => (),
                Err(_) => break,
            }
        }
        let Self { console, vue, .. } = self;
        // La session WAPT se ferme ici, une seule fois.
        drop(console);
        let _ = vue.send(END.to_owned());
    }

    fn repondre(&mut self, rid: Option<u64>, texte: String) {
        self.fermee |= self.vue.send(numeroter(texte, rid)).is_err();
    }
    /// Refus d’une demande de la file. Une écriture arrêtée ici n’a rien envoyé.
    fn renvoyer(&mut self, rid: Option<u64>, v: &Value, message: &str, motif: &str) {
        let effet = effects::writes(v).then_some(effects::Effect::None);
        let texte = Self::refus(string(&v["action"]), message, motif);
        self.repondre(rid, effects::stamp(texte, effet));
    }
    /// Refus qui ne ferme rien : la page garde sa session et ce qu’elle affiche.
    fn refuser(&mut self, rid: Option<u64>, action: &str, message: &str, motif: &str) {
        self.repondre(rid, Self::refus(action, message, motif));
    }
    fn refus(action: &str, message: &str, motif: &str) -> String {
        let mut r = json!({"action":action,"ok":false,"error":message});
        if action == "Api" {
            // Dans la page, une réponse « Api » en échec ferme la session affichée.
            r = json!({"action":action,"ok":true,"closed":false,"data":{"error":message,"closed":false}});
        }
        if !motif.is_empty() {
            let porteur = if action == "Api" { &mut r["data"] } else { &mut r };
            porteur[motif] = json!(true);
        }
        r.to_string()
    }
    fn annoncer(&mut self, rid: Option<u64>, statut: &str, attente: bool) {
        let p = json!({"status":statut,"waiting":attente,"canStop":rid.is_some()});
        self.repondre(rid, response("Progress", Ok(p)));
    }

    /// Un message de la page. Faux demande la fermeture.
    fn recevoir(&mut self, raw: String) -> bool {
        let raw = zeroize::Zeroizing::new(raw);
        let v = match crate::route(&raw) {
            Route::Close => return false,
            Route::Local(texte) => {
                let rid = serde_json::from_str(&raw).ok().and_then(|v| numero(&v));
                self.repondre(rid, texte);
                return true;
            }
            Route::Native(v) => v,
        };
        drop(raw);
        if matches!(string(&v["action"]), "Mask" | "ReadOnly" | "Demonstration")
            || self.liaison.as_ref().is_some_and(|l| l.linked())
                && (rupture(&v) || v["action"] == "SaveStyle")
        {
            self.liaison = None;
        }
        if v["action"] == "Demonstration" {
            return self.essayer(v);
        }
        self.ranger(v);
        true
    }
    /// Entrée volontaire. Contrairement à la fermeture ordinaire, aucune attente
    /// écourtée : un travail encore vivant impose de réessayer après sa fin.
    fn essayer(&mut self, v: Value) -> bool {
        let refus = if !self.console.started || v["approved"] != true {
            Some("Confirmez d’abord la fermeture de cette session.")
        } else if switches(&v).iter().any(|id| self.console.off(id)) {
            Some(OFF)
        } else if self.console.pending.is_some() {
            Some(CONFIRMATION)
        } else if !self.file.is_empty() || !self.cours.is_empty() || self.oubliees != 0
            || self.gardes != 0 || self.arrets.table().fermeture
        {
            Some("Attendez la fin des opérations et des lectures avant de lancer la démonstration.")
        } else {
            None
        };
        if let Some(reason) = refus {
            self.refuser(numero(&v), "Demonstration", reason, "");
            return true;
        }
        self.exercice = Some(demonstration::Options::depuis(&self.console));
        false
    }

    /// Mettre une demande contrôlée à sa place dans la file.
    fn ranger(&mut self, mut v: Value) {
        let rid = numero(&v);
        if let Some(champs) = v.as_object_mut() {
            champs.remove("rid");
        }
        // Une demande répétée ne part pas deux fois. La première donnera la réponse.
        if rid.is_some_and(|n| {
            self.cours.iter().any(|c| c.rid == n) || self.file.iter().any(|d| d.rid == rid)
        }) {
            return;
        }
        let fond = rid.is_some() && self.console.started && !self.console.off("backgroundReads");
        let d = Demande {
            rid,
            action: string(&v["action"]).to_owned(),
            voie: if fond { voie(&v) } else { Voie::Exclusive },
            v,
            annonce: "",
            limite: None,
        };
        let urgente = urgente(&d.action);
        let passe = urgente || d.action == "Decision";
        if self.console.pending.is_some() && !passe && d.voie != Voie::Wapt {
            self.renvoyer(rid, &d.v, CONFIRMATION, "");
        } else if self.file.len() >= FILE && !passe {
            self.renvoyer(rid, &d.v, "Trop de demandes en attente. Patientez.", "");
        } else if urgente {
            self.file.push_front(d);
        } else {
            self.file.push_back(d);
        }
        self.avancer();
    }

    /// Lancer tout ce qui peut l’être, dans l’ordre d’arrivée.
    fn avancer(&mut self) {
        self.arreter();
        while let Some(rang) = self.prochaine() {
            let Some(d) = self.file.remove(rang) else {
                break;
            };
            if d.voie == Voie::Exclusive {
                self.executer(d);
            } else {
                self.demarrer(d);
            }
        }
        self.console.seconde.actualiser(&self.console);
        if let Some(lien) = &mut self.liaison {
            if !lien.tick(&self.console, || self.console.session.identity().is_ok()) {
                self.liaison = None;
            }
        }
    }
    /// Répondre tout de suite aux arrêts qui n’ont rien à attendre.
    fn arreter(&mut self) {
        let mut arretees = vec![];
        let arrets = self.arrets.clone();
        let (retirees, file) = std::mem::take(&mut self.file)
            .into_iter()
            .partition::<VecDeque<_>, _>(|d| d.rid.is_some_and(|n| arrets.table().retirer(n)));
        self.file = file;
        for d in retirees {
            let texte = if d.voie == Voie::Exclusive { ARRET_AVANT } else { ARRET };
            self.renvoyer(d.rid, &d.v, texte, "stopped");
        }
        // Le serveur WAPT peut tarder à rendre une lecture arrêtée, et elle n’a
        // aucun résultat partiel. Les autres voies répondent à leur propre rythme.
        for c in &mut self.cours {
            if c.voie == Voie::Wapt && !c.repondu && arretee(&c.drapeau) {
                c.repondu = true;
                arretees.push((Some(c.rid), c.action.clone()));
            }
        }
        for (rid, action) in arretees {
            self.refuser(rid, &action, ARRET, "stopped");
        }
    }
    /// Rang de la première demande qui peut partir. Les autres disent leur attente.
    fn prochaine(&mut self) -> Option<usize> {
        let (mut exclusive, mut session) = (false, false);
        let mut rang = 0;
        while rang < self.file.len() {
            let (voie, rompt, ad, local) = {
                let d = &self.file[rang];
                (d.voie, rupture(&d.v), annuaire(&d.v), conservees(&d.v))
            };
            let attente = if session {
                "En attente du changement de session ou de compte."
            } else if local && self.gardes > 0 {
                "En attente de l’enregistrement du relevé sur ce PC."
            } else if voie == Voie::Exclusive {
                if self.console.pending.is_some() {
                    // Seule la décision passe. Le reste est refusé sans rien arrêter.
                    return Some(rang);
                } else if exclusive {
                    "En attente de l’opération précédente."
                } else if rompt {
                    rang = self.rompre_les_lectures(rang);
                    let limite = self.file[rang].limite;
                    // Une lecture WAPT arrêtée n’a plus rien à rendre. Les autres tiennent
                    // encore le compte ou l’écran.
                    let tenus = self.cours.iter().any(|c| c.voie != Voie::Wapt);
                    if !tenus || limite.is_some_and(|l| Instant::now() >= l) {
                        return Some(rang);
                    }
                    "Arrêt des lectures en cours…"
                } else if ad && self.console.prete {
                    "En attente de la fin de la lecture de l’annuaire."
                } else {
                    return Some(rang);
                }
            } else {
                match self.attente(voie) {
                    Some(texte) => texte,
                    None => return Some(rang),
                }
            };
            if voie == Voie::Exclusive {
                exclusive = true;
                session |= rompt;
            }
            if self.file[rang].annonce != attente {
                self.file[rang].annonce = attente;
                self.annoncer(self.file[rang].rid, attente, true);
            }
            rang += 1;
        }
        None
    }
    /// Ce qu’une lecture attend avant de partir.
    fn attente(&self, voie: Voie) -> Option<&'static str> {
        let actives = |v: Voie| self.cours.iter().filter(|c| c.voie == v && !c.repondu).count();
        if self.console.off("parallelReads") && self.cours.iter().any(|c| !c.repondu) {
            return Some("En attente de la lecture précédente.");
        }
        match voie {
            Voie::Wapt if actives(voie) >= WAPT => {
                Some("En attente. Trois lectures WAPT sont déjà en cours.")
            }
            Voie::Wapt => (self.cours.iter().filter(|c| c.voie == voie).count()
                >= WAPT_AVEC_ARRETS)
                .then_some("En attente du serveur WAPT après un arrêt."),
            Voie::Annuaire if self.console.prete => {
                Some("En attente de la fin de la lecture de l’annuaire.")
            }
            Voie::Poste if actives(voie) >= POSTES => {
                Some("En attente. Quatre contrôles de postes sont déjà en cours.")
            }
            _ => self
                .console
                .pending
                .is_some()
                .then_some("En attente de votre confirmation."),
        }
    }

    /// Opération exclusive, dans ce fil. Rend la main quand elle est finie.
    fn executer(&mut self, mut d: Demande) {
        let (rompt, decision) = (rupture(&d.v), d.action == "Decision");
        self.desarmer |= self.console.prete && urgente(&d.action);
        // Une décision sans numéro répond à la demande qui a ouvert la question.
        let rid = d.rid.or(if decision { self.confirmation } else { None });
        if self.console.pending.is_some() && !decision && !urgente(&d.action) {
            return self.renvoyer(rid, &d.v, CONFIRMATION, "");
        }
        if !self.arrets.debut(rid) {
            if !decision {
                self.arrets.fin();
                return self.renvoyer(rid, &d.v, ARRET_AVANT, "stopped");
            }
            // Un arrêt vaut refus de la question. Elle se ferme, rien ne part.
            d.v["approved"] = json!(false);
        }
        let numerote = || Numerote { vue: self.vue.clone(), rid, drapeau: None };
        let (ecran, suivi) = (numerote(), numerote());
        // Seule la connexion lit le parc pour l’afficher. Un contrôle le relit sans le dire.
        let parc = d.action == "Api" && d.v["op"] == "connect";
        EXCLUSIVE.store(true, SeqCst);
        let traiter = || self.console.handle(d.v, &ecran, &self.arrets.exclusif);
        let texte = if parc { crate::http::suivre(recus(suivi), traiter) } else { traiter() };
        EXCLUSIVE.store(false, SeqCst);
        self.arrets.fin();
        self.confirmation = rid.filter(|_| self.console.pending.is_some());
        self.repondre(rid, texte);
        if rompt {
            self.oublier();
        }
        self.surveiller();
        self.confier();
    }
    /// Garder sur ce PC le relevé qui vient de s’afficher. La page n’attend pas.
    fn confier(&mut self) {
        let revision = self.console.session.revision;
        if std::mem::replace(&mut self.confiee, revision) == revision {
            return;
        }
        let Some(releve) = self.console.a_garder() else {
            return;
        };
        let retour = self.retour.clone();
        self.gardes += 1;
        let parti = (self.lancer)(Box::new(move || {
            let suite = catch_unwind(AssertUnwindSafe(|| releves::garder(&releve)));
            let _ = retour.send(Evenement::Garde(suite.unwrap_or_else(|_| Err(GARDE.into()))));
        }));
        if parti.is_err() {
            self.garde(Err(GARDE.into()));
        }
    }
    /// La page apprend la question à poser, ou un échec, une seule fois de suite.
    fn garde(&mut self, suite: Result<releves::Suite, String>) {
        self.gardes = self.gardes.saturating_sub(1);
        let deja = std::mem::replace(&mut self.garde_ratee, suite.is_err());
        match suite {
            Ok(releves::Suite::Demander) => {
                self.repondre(None, response("Kept", Ok(json!({"ask":true}))));
            }
            Err(e) if !deja => self.repondre(None, response("Kept", Err(e))),
            _ => (),
        }
    }

    /// Lecture en tâche de fond, après les mêmes contrôles qu’une demande immédiate.
    fn demarrer(&mut self, mut d: Demande) {
        let Some(rid) = d.rid else { return };
        self.console.expire();
        if let Err(texte) = self.console.admettre(&d.action, &mut d.v) {
            self.repondre(Some(rid), texte);
            return self.surveiller();
        }
        let Some(drapeau) = self.arrets.engager(rid) else {
            return self.refuser(Some(rid), &d.action, ARRET, "stopped");
        };
        let phase = if d.voie == Voie::Wapt {
            Session::phase(&d.v)
        } else {
            phase(&d.action).to_owned()
        };
        if !phase.is_empty() {
            diagnostics::event(&phase, "start", 0, None);
        }
        if !d.annonce.is_empty() {
            self.annoncer(Some(rid), "Lecture en cours…", false);
        }
        self.cours.push(Cours {
            rid,
            action: d.action.clone(),
            voie: d.voie,
            drapeau: drapeau.clone(),
            depuis: Instant::now(),
            phase,
            revision: self.console.session.revision,
            repondu: false,
        });
        if d.voie == Voie::Wapt {
            self.lire_wapt(rid, d.v, drapeau);
        } else {
            self.lire_local(rid, d, drapeau);
        }
    }
    fn lire_wapt(&mut self, rid: u64, v: Value, drapeau: Arc<AtomicU8>) {
        let lecture = match self.console.session.demander(v) {
            Ok(Etape::Lire(lecture)) => lecture,
            Ok(Etape::Faite(data)) => return self.livrer_wapt(rid, Ok(data)),
            Err(e) => return self.livrer_wapt(rid, Err(e)),
        };
        let (retour, generation) = (self.retour.clone(), self.generation);
        let suivi = Numerote {
            vue: self.vue.clone(),
            rid: Some(rid),
            drapeau: Some(drapeau.clone()),
        };
        let parti = (self.lancer)(Box::new(move || {
            let lire = || lecture.lire(|| arretee(&drapeau));
            let lue = catch_unwind(AssertUnwindSafe(|| crate::http::suivre(recus(suivi), lire)));
            let retour_wapt = Retour::Wapt(lue.ok().map(Box::new));
            let fin = Fin { rid, generation, retour: retour_wapt };
            let _ = retour.send(Evenement::Fini(Box::new(fin)));
        }));
        if parti.is_err() {
            self.livrer_wapt(rid, Err("Lecture impossible à démarrer sur ce poste.".into()));
        }
    }
    fn lire_local(&mut self, rid: u64, d: Demande, drapeau: Arc<AtomicU8>) {
        let etat = (d.voie == Voie::Annuaire).then(|| {
            self.console.prete = true;
            self.console.studio.preter()
        });
        let bagage = Bagage {
            root: self.console.root.to_path_buf(),
            initial: self.console.initial.clone(),
            directory: self.console.directory.lecture(),
            session: self.console.session.apercu(),
            etat,
            disabled: self.console.disabled.clone(),
            action: d.action,
            v: d.v,
            #[cfg(test)]
            essai: self.essai.clone(),
        };
        // Si le fil ne démarre pas, le bagage est encore là pour être rendu.
        let colis = Arc::new(Mutex::new(Some(bagage)));
        let prendre = |c: &Mutex<Option<Bagage>>| {
            c.lock().unwrap_or_else(PoisonError::into_inner).take()
        };
        let (retour, generation, depot) = (self.retour.clone(), self.generation, colis.clone());
        let ecran = Numerote {
            vue: self.vue.clone(),
            rid: Some(rid),
            drapeau: Some(drapeau.clone()),
        };
        let parti = (self.lancer)(Box::new(move || {
            let Some(bagage) = prendre(&depot) else {
                return;
            };
            let mut progress = |p: Value| {
                let _ = ecran.send(response("Progress", Ok(p)));
            };
            let local = bagage.executer(&|| arretee(&drapeau), &mut progress);
            let fin = Fin { rid, generation, retour: Retour::Local(local) };
            let _ = retour.send(Evenement::Fini(Box::new(fin)));
        }));
        if parti.is_err() {
            let local = prendre(&colis).map(|b| Local {
                resultat: Err("Lecture impossible à démarrer sur ce poste.".into()),
                etat: b.etat,
                fleet: vec![],
                seated: vec![],
            });
            self.livrer_local(rid, local);
        }
    }

    /// Fin d’un fil de lecture. Rien d’une session précédente n’est gardé.
    fn finir(&mut self, fin: Fin) {
        if fin.generation != self.generation {
            self.oubliees = self.oubliees.saturating_sub(1);
            return;
        }
        match fin.retour {
            Retour::Wapt(lue) => {
                let retenue = self.cours.iter().any(|c| c.rid == fin.rid && !arretee(&c.drapeau));
                let resultat = match lue {
                    // Un arrêt accepté l’emporte sur une réponse arrivée juste après.
                    _ if !retenue => Err(ARRET.to_owned()),
                    Some(lue) => self.console.session.recevoir(fin.rid, *lue),
                    None => Err(INTERNE.into()),
                };
                self.livrer_wapt(fin.rid, resultat);
            }
            Retour::Local(local) => self.livrer_local(fin.rid, local),
        }
    }
    fn retirer(&mut self, rid: u64) -> Option<Cours> {
        self.arrets.liberer(rid);
        let rang = self.cours.iter().position(|c| c.rid == rid)?;
        Some(self.cours.remove(rang))
    }
    fn livrer_wapt(&mut self, rid: u64, resultat: Data) {
        let Some(c) = self.retirer(rid) else { return };
        let etat = match &resultat {
            _ if arretee(&c.drapeau) => "stopped",
            Ok(d) if d["error"].is_null() => "ok",
            _ => "failed",
        };
        c.noter(etat);
        if !c.repondu {
            match resultat {
                Ok(data) => {
                    let r = json!({"ok":true,"action":"Api","data":data,"closed":false});
                    self.repondre(Some(rid), r.to_string());
                }
                Err(_) if etat == "stopped" => {
                    self.refuser(Some(rid), "Api", ARRET, "stopped");
                }
                Err(e) if self.console.session.rompue(&e) => {
                    let texte = self.console.rompre("Api", e);
                    self.repondre(Some(rid), texte);
                }
                Err(e) if self.console.session.repere().1 => {
                    // Aucune session ouverte. La page peut proposer la connexion.
                    self.repondre(Some(rid), response("Api", Err(e)));
                }
                Err(e) if c.phase == "hosts" => {
                    // Le parc n’a pas été relu. Ses fiches restent, marquées périmées.
                    let data = self.console.session.interrompre(&e);
                    let r = json!({"action":"Api","ok":true,"closed":false,"data":data});
                    self.repondre(Some(rid), r.to_string());
                }
                Err(e) => self.refuser(Some(rid), "Api", &e, ""),
            }
        }
        self.console.suivre_releve();
        self.surveiller();
    }
    fn livrer_local(&mut self, rid: u64, local: Option<Local>) {
        let Some(c) = self.retirer(rid) else { return };
        let ad = c.voie == Voie::Annuaire;
        let mut annule = false;
        let (resultat, etat, fleet, seated) = match local {
            Some(l) => (l.resultat, l.etat, l.fleet, l.seated),
            None => (Err(if ad { INTERNE_AD } else { INTERNE }.into()), None, vec![], vec![]),
        };
        if ad {
            // L’écran revient avant toute réponse. Après une panique, il repart de
            // zéro et aucun plan préparé sur l’ancien n’est gardé.
            self.console.prete = false;
            if etat.is_none() {
                self.console.directory.clear_plans();
            }
            self.console.studio.directory = etat.unwrap_or_default();
            if std::mem::take(&mut self.desarmer) {
                annule = self.console.studio.directory.cancel_plans();
            }
        }
        c.noter(match &resultat {
            _ if arretee(&c.drapeau) => "stopped",
            Err(e) => error_status(e),
            Ok(_) => "ok",
        });
        if !c.repondu {
            let resultat = resultat.and_then(|data| {
                if !ad || c.revision == self.console.session.revision {
                    return Ok(data);
                }
                // Les rangs de postes du résultat visent l’ancien relevé.
                Err(if c.action == "Studio" { RELEVE } else { RELEVE_MESURES }.into())
            });
            if c.action == "Fleet" && resultat.is_ok() {
                self.console.fleet = fleet;
            }
            for (host, text) in seated {
                self.console.seated.retain(|(name, _)| !name.eq_ignore_ascii_case(&host));
                self.console.seated.push((host, text));
            }
            let texte = match resultat {
                Err(e) => self.console.refuse(&c.action, e),
                fait => response(&c.action, fait),
            };
            self.repondre(Some(rid), texte);
        }
        if annule {
            // Le résultat rendu montre encore l’aperçu. La page efface et relit l’écran.
            self.repondre(None, response("Mask", Ok(json!({"refresh":["Annuaire"]}))));
        }
        self.surveiller();
    }

    /// Avant un changement de session ou de compte : arrêter les lectures en cours
    /// et retirer celles qui attendaient. Rend le nouveau rang de la demande.
    fn rompre_les_lectures(&mut self, rang: usize) -> usize {
        if self.file[rang].limite.is_some() {
            return rang;
        }
        self.file[rang].limite = Some(Instant::now() + self.patience);
        rang - self.abandonner(rang)
    }
    /// Répondre à toutes les lectures lancées, ou en attente avant ce rang.
    fn abandonner(&mut self, rang: usize) -> usize {
        let mut perdues = vec![];
        for c in &mut self.cours {
            c.drapeau.store(2, SeqCst);
            if !std::mem::replace(&mut c.repondu, true) {
                perdues.push((Some(c.rid), c.action.clone()));
            }
        }
        let mut retirees = 0;
        for (i, d) in std::mem::take(&mut self.file).into_iter().enumerate() {
            if i < rang && d.voie != Voie::Exclusive {
                retirees += 1;
                perdues.push((d.rid, d.action));
            } else {
                self.file.push_back(d);
            }
        }
        for (rid, action) in perdues {
            self.refuser(rid, &action, ABANDON, "dropped");
        }
        retirees
    }
    /// Une lecture qui finit après ce point ne trouve plus personne.
    fn oublier(&mut self) {
        self.console.seconde.fermer();
        self.generation += 1;
        self.oubliees += self.cours.len();
        for c in std::mem::take(&mut self.cours) {
            c.noter("stopped");
            self.arrets.liberer(c.rid);
        }
        self.console.prete = false;
        self.console.seated.clear();
        self.desarmer = false;
        self.repere = self.console.session.repere();
    }
    /// Un refus 401 ou un profil modifié ferme la session en dehors de toute
    /// demande de connexion. Les autres lectures ne valent plus rien.
    fn surveiller(&mut self) {
        let repere = self.console.session.repere();
        if self.repere == repere {
            return;
        }
        if self.console.session.suspendue() && !self.repere.1 {
            // Le relevé et le compte restent. Seules les lectures du serveur sont perdues.
            self.repere = repere;
            return self.ecarter_wapt();
        }
        self.abandonner(self.file.len());
        self.oublier();
    }
    /// Répondre aux lectures WAPT d’une session expirée. L’annuaire et les postes
    /// ne passent pas par elle et continuent.
    fn ecarter_wapt(&mut self) {
        let mut perdues = vec![];
        for c in self.cours.iter_mut().filter(|c| c.voie == Voie::Wapt) {
            c.drapeau.store(2, SeqCst);
            if !std::mem::replace(&mut c.repondu, true) {
                perdues.push((Some(c.rid), c.action.clone()));
            }
        }
        let (wapt, reste) = std::mem::take(&mut self.file)
            .into_iter()
            .partition::<VecDeque<_>, _>(|d| d.voie == Voie::Wapt);
        self.file = reste;
        perdues.extend(wapt.into_iter().map(|d| (d.rid, d.action)));
        for (rid, action) in perdues {
            self.refuser(rid, &action, ABANDON, "dropped");
        }
    }
}
#[cfg(test)]
thread_local! {
    static RETENUES: std::cell::RefCell<Vec<Travail>> = const { std::cell::RefCell::new(vec![]) };
}
/// Contrôleur des recettes. Chaque lecture s’exécute dans le fil de l’essai, où
/// vivent l’annuaire et Windows fictifs. Le reste du chemin est celui de la livraison.
#[cfg(test)]
impl<'a> Moteur<'a> {
    const EN_LIGNE: Lanceur = |travail| {
        travail();
        Ok(())
    };
    pub(crate) fn en_ligne(
        console: Controller<'a>,
        arrets: Arc<Arrets>,
        vue: Sender<String>,
    ) -> (Self, Receiver<Evenement>) {
        let (retour, demandes) = std::sync::mpsc::channel();
        let mut moteur = Self::new(console, arrets, vue, retour);
        moteur.lancer = Self::EN_LIGNE;
        (moteur, demandes)
    }
    /// Garder les prochaines lectures en vol, comme un contrôleur de domaine lent.
    pub(crate) fn retenir(&mut self) {
        self.lancer = |travail| {
            RETENUES.with_borrow_mut(|r| r.push(travail));
            Ok(())
        };
    }
    /// Laisser finir les lectures retenues. Les suivantes ne le seront plus.
    pub(crate) fn reprendre(&mut self) {
        self.lancer = Self::EN_LIGNE;
        for travail in RETENUES.take() {
            travail();
        }
    }
    pub(crate) fn console(&mut self) -> &mut Controller<'a> {
        &mut self.console
    }
    /// Relevé WAPT fictif, comme après une connexion au serveur.
    pub(crate) fn parc(&mut self, postes: Vec<Value>, revision: u64) {
        let session = &mut self.console.session;
        (session.hosts, session.revision) = (postes.into(), revision);
    }
    /// Commande d’annuaire lancée comme une lecture, sans aucun contrôle d’entrée.
    /// C’est ce qui arriverait à une écriture oubliée dans la liste des voies.
    pub(crate) fn forcer(&mut self, rid: u64, v: Value) {
        let action = string(&v["action"]).to_owned();
        let (voie, drapeau) = (Voie::Annuaire, self.arrets.engager(rid).expect("numéro neuf"));
        self.cours.push(Cours {
            rid,
            action: action.clone(),
            voie,
            drapeau: drapeau.clone(),
            depuis: Instant::now(),
            phase: String::new(),
            revision: self.console.session.revision,
            repondu: false,
        });
        let d = Demande { rid: Some(rid), action, v, voie, annonce: "", limite: None };
        self.lire_local(rid, d, drapeau);
    }
}
impl Cours {
    fn noter(&self, etat: &str) {
        if !self.phase.is_empty() {
            let duree = self.depuis.elapsed().as_millis();
            diagnostics::event(&self.phase, etat, duree, None);
        }
    }
}

/// Une opération exclusive est en cours dans le fil du contrôleur.
static EXCLUSIVE: AtomicBool = AtomicBool::new(false);
/// Une panique du contrôleur ou de la fenêtre arrête WAPTEXT aussitôt : l’issue
/// d’une écriture interrompue ne se devine pas. Seule une lecture en tâche de fond
/// échoue sans emporter la console. Un fil auxiliaire sans nom (autre identité
/// Windows, contrôle d’un poste) suit la même règle tant qu’une opération
/// exclusive est en cours, car il peut lui appartenir.
fn fatale(fil: Option<&str>, exclusive: bool) -> bool {
    match fil {
        Some(LECTURE) => false,
        Some(FIL | "main") => true,
        _ => exclusive,
    }
}
#[cfg(windows)]
pub(crate) fn garder_les_paniques() {
    let avant = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        avant(info);
        if fatale(std::thread::current().name(), EXCLUSIVE.load(SeqCst)) {
            std::process::abort();
        }
    }));
}

#[cfg(test)]
mod tests;
