//! Serveur WAPT fictif des essais, en mémoire. Il répond au client livré à la
//! place du réseau : connexion, cookies, droits, lectures, écritures, tâches et
//! pannes. Aucun port ouvert, aucune valeur réelle. Les formes suivent WAPT 2.6.1
//! et 2.7.0 (`server.py`, `enterprise.py`, `wads.py`, `auth.py`).
//!
//! Servir une route de plus : une ligne dans `ROUTES` et sa fonction. Une route
//! absente répond 404 et se note dans `inconnues`. Elle ne fait jamais semblant.
use super::{principal, Body, Response};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::Read,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::Duration,
};
use ureq::{
    http::Request,
    middleware::{Middleware, MiddlewareNext},
    SendBody,
};

mod client;
mod comptes;
mod ecritures;
mod flotte;
mod lectures;
pub(crate) mod parc;
pub(crate) mod pilote;
mod taches;
mod tests;
pub(crate) use client::{commande, detecter};
pub(crate) use comptes::{Acces, Compte};
pub(crate) use parc::Poste;

/// Une adresse qui n’existe nulle part.
pub(crate) const SERVEUR: &str = "https://wapt.wxdemo.local";
/// Secret des comptes fictifs. Il n’ouvre rien d’autre.
pub(crate) const SESAME: &str = "valeur-fictive";

type Vue = fn(&mut Etat, &Demande) -> Reponse;
struct Route {
    methodes: &'static str,
    chemin: &'static str,
    /// Un seul de ces droits suffit. Aucun droit : la route est publique.
    droits: &'static [&'static str],
    ecriture: bool,
    vue: Vue,
}
const fn libre(methodes: &'static str, chemin: &'static str, vue: Vue) -> Route {
    Route { methodes, chemin, droits: &[], ecriture: false, vue }
}
const fn lire(
    methodes: &'static str,
    chemin: &'static str,
    droits: &'static [&'static str],
    vue: Vue,
) -> Route {
    Route { methodes, chemin, droits, ecriture: false, vue }
}
const fn ecrire(
    methodes: &'static str,
    chemin: &'static str,
    droits: &'static [&'static str],
    vue: Vue,
) -> Route {
    Route { methodes, chemin, droits, ecriture: true, vue }
}
const VOIR: &[&str] = &["admin", "view"];
const COMPTES: &[&str] = &["admin", "manage_accounts"];
const RAPPORTS: &[&str] = &["admin", "run_report", "edit_report"];
const IMAGES: &[&str] = &["admin", "wads_view", "wads_host_deploy", "wads_admin"];
const AGIR: &[&str] = &["admin", "trigger_host_action"];
#[rustfmt::skip]
const ROUTES: &[Route] = &[
    libre("POST", "/api/v3/login", comptes::ouvrir),
    libre("POST", "/api/v3/logout", comptes::fermer),
    libre("GET", "/api/v3/ping", lectures::ping),
    lire("GET POST", "/api/v1/hosts", VOIR, lectures::postes),
    lire("GET", "/api/v1/host_data", VOIR, lectures::donnees),
    lire("GET POST", "/api/v3/hosts_for_package", VOIR, lectures::installations),
    lire("GET POST", "/api/v3/host_tasks_status", VOIR, lectures::file),
    lire("GET POST", "/api/v3/packages", VOIR, lectures::depot),
    lire("GET POST", "/api/v3/packages_for_hosts", VOIR, lectures::poses),
    lire("GET", "/api/v3/trusted_signers_certificates", &["admin", "manage_accounts"], lectures::approuves),
    lire("GET", "/api/v2/waptagent_version", VOIR, lectures::agent),
    lire("GET", "/api/v3/get_ad_sites", VOIR, lectures::sites),
    lire("GET", "/api/v3/get_ad_ou", VOIR, lectures::unites),
    lire("GET", "/api/v3/global_config", VOIR, lectures::reglages),
    lire("GET", "/api/v3/reporting_list", RAPPORTS, lectures::rapports),
    lire("GET", "/api/v3/reporting_exec", RAPPORTS, lectures::rapport),
    lire("GET", "/api/v3/users_acls", COMPTES, lectures::droits),
    lire("GET", "/api/v3/get_current_user_acls", VOIR, lectures::mes_droits),
    lire("GET", "/api/v3/get_host_deploy", IMAGES, lectures::images_postes),
    lire("GET", "/api/v3/get_deploy_config", IMAGES, lectures::images_reglages),
    lire("GET", "/api/v3/get_iso_config", IMAGES, lectures::images_sources),
    lire("GET", "/api/v3/check_winpe_exist", IMAGES, lectures::images_demarrage),
    lire("GET POST", "/api/v3/hosts_mac_broadcast", &["admin", "view", "trigger_host_action"], lectures::diffusions),
    lire("GET", "/api/v3/connected_wol_relays", AGIR, lectures::relais),
    lire("POST", "/api/v3/normalization_filter", VOIR, flotte::noms),
    lire("GET POST", "/api/v3/hosts_for_normalization", VOIR, flotte::installes),
    lire("GET", "/api/v3/windows_updates", VOIR, flotte::correctifs),
    lire("GET POST", "/api/v3/hosts_for_wua", VOIR, flotte::correctif),
    lire("GET POST", "/api/v3/audit_data", &["admin", "view", "update_audit_data"], flotte::audits),
    lire("GET", "/api/v3/licences", &["admin"], lectures::licences),
    lire("GET", "/api/v3/get_auth_logs", &["admin"], lectures::journal),
    lire("GET", "/api/v3/get_sync_version", VOIR, lectures::synchro),
    lire("GET", "/api/v2/wsusscan2_status", VOIR, lectures::catalogue),
    lire("GET", "/api/v3/show_download_missing_cabs", &["admin", "edit_wsus_package"], lectures::cabs),
    ecrire("POST", "/api/v3/users_acls", COMPTES, ecritures::droits),
    ecrire("POST", "/api/v3/save_host_deploy", &["admin", "wads_host_deploy", "wads_admin"], ecritures::images),
    ecrire("POST", "/api/v3/trigger_wakeonlan", AGIR, ecritures::reveil),
    ecrire("GET POST", "/api/v3/trigger_waptwua_scan", AGIR, ecritures::recherche),
    ecrire("POST", "/api/v3/trigger_host_action", AGIR, ecritures::action),
    ecrire("POST", "/api/v3/hosts_delete", &["admin", "unregister_host"], ecritures::retrait),
];

/// Demande reçue, session et droits déjà contrôlés.
pub(crate) struct Demande {
    methode: String,
    route: String,
    champs: Vec<(String, String)>,
    corps: Value,
    cookie: String,
    session: u32,
    /// Compte de la session, vide avant une connexion.
    compte: String,
    acces: Acces,
}
fn decoder(s: &str) -> String {
    let octets = s.as_bytes();
    let mut out = Vec::with_capacity(octets.len());
    let mut i = 0;
    while i < octets.len() {
        let code = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (octets[i], code) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 2;
            }
            (b'+', _) => out.push(b' '),
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
impl Demande {
    fn lire(demande: Request<SendBody>) -> Self {
        let (tete, corps) = demande.into_parts();
        let champs = tete
            .uri
            .query()
            .unwrap_or("")
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| p.split_once('=').unwrap_or((p, "")))
            .map(|(k, v)| (decoder(k), decoder(v)))
            .collect();
        let mut texte = String::new();
        let _ = corps.into_reader().read_to_string(&mut texte);
        let cookie = tete.headers.get("cookie").and_then(|c| c.to_str().ok());
        Self {
            methode: tete.method.to_string(),
            route: tete.uri.path().to_owned(),
            champs,
            corps: serde_json::from_str(&texte).unwrap_or(Value::Null),
            cookie: cookie.unwrap_or("").to_owned(),
            session: 0,
            compte: String::new(),
            acces: Acces::Aucun,
        }
    }
    /// Paramètre d’adresse, sinon champ du corps, comme le serveur les réunit.
    fn champ(&self, nom: &str) -> Option<String> {
        let adresse = self.champs.iter().find(|(k, _)| k == nom).map(|(_, v)| v.clone());
        adresse.or_else(|| match &self.corps[nom] {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            v => Some(v.to_string()),
        })
    }
    /// Liste JSON ou séparée par des virgules. WAPT accepte les deux.
    fn liste(&self, nom: &str) -> Vec<String> {
        let Some(texte) = self.champ(nom) else {
            return vec![];
        };
        if let Ok(liste) = serde_json::from_str::<Vec<String>>(&texte) {
            return liste;
        }
        let morceaux = texte.split(',').map(str::trim).filter(|s| !s.is_empty());
        morceaux.map(str::to_owned).collect()
    }
    fn nombre(&self, nom: &str) -> Option<usize> {
        self.champ(nom)?.parse().ok()
    }
    fn oui(&self, nom: &str) -> bool {
        self.champ(nom).is_some_and(|v| matches!(v.to_lowercase().as_str(), "1" | "true"))
    }
    fn adresse(&self) -> String {
        let champs = self.champs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>();
        let suite = if champs.is_empty() { String::new() } else { format!("?{}", champs.join("&")) };
        format!("{} {}{suite}", self.methode, self.route)
    }
}

pub(crate) struct Reponse {
    code: u16,
    corps: String,
    cookie: Option<String>,
    attente: Option<String>,
}
impl Reponse {
    fn json(code: u16, corps: Value) -> Self {
        Self { code, corps: corps.to_string(), cookie: None, attente: None }
    }
    fn ok(resultat: Value) -> Self {
        Self::dire(resultat, "")
    }
    fn dire(resultat: Value, msg: &str) -> Self {
        Self::json(200, json!({"success":true,"msg":msg,"result":resultat,"request_time":0.012}))
    }
    /// Une exception du serveur garde le code 200 et n’a pas de résultat.
    fn exception(classe: &str, msg: &str) -> Self {
        let msg = format!("Error on server:\n{msg}");
        Self::json(200, json!({"success":false,"error_code":classe,"msg":msg}))
    }
}

/// Ce que devient une demande au lieu d’aboutir.
#[derive(Clone)]
pub(crate) enum Genre {
    /// Code HTTP posé avant tout traitement, avec l’attente demandée.
    Code(u16, Option<String>),
    /// Réponse 200 coupée en route. La demande a été traitée.
    Illisible,
    /// Rien n’atteint le serveur.
    Coupee,
    /// Le serveur a traité la demande et sa réponse se perd.
    Perdue,
    /// Exception du serveur : code 200 et `success` à faux.
    Refus(String),
    Lente(Duration),
    /// La session n’existe plus au moment de cette demande.
    Expiree,
}
pub(crate) struct Panne {
    /// Fin du chemin, avec un paramètre si besoin : `host_data?field=wsusupdates`.
    pub(crate) route: String,
    pub(crate) reste: u32,
    pub(crate) genre: Genre,
}
impl Panne {
    fn vise(&self, route: &str, champs: &[(String, String)]) -> bool {
        let (chemin, filtre) = self.route.split_once('?').unwrap_or((&self.route, ""));
        let vus = |p: &str| champs.iter().any(|(k, v)| p == format!("{k}={v}"));
        self.reste > 0
            && (chemin.is_empty() || route.rsplit('/').next() == Some(chemin))
            && filtre.split('&').filter(|p| !p.is_empty()).all(vus)
    }
}

pub(crate) struct Etat {
    /// « 2.6.1 » ou « 2.7.0 », comme le serveur l’écrit à la connexion.
    pub(crate) version: String,
    pub(crate) comptes: Vec<Compte>,
    /// Compte dont le client `wapt-get` présente le certificat.
    pub(crate) signataire: String,
    /// Compte enregistré sur ce poste, jamais dans le profil Windows.
    pub(crate) memorise: Option<(String, String, String)>,
    pub(crate) postes: Vec<Poste>,
    pub(crate) depot: Vec<Value>,
    pub(crate) droits: Vec<Value>,
    pub(crate) images: lectures::Images,
    pub(crate) pannes: Vec<Panne>,
    /// Écritures reçues, avec leur corps utile.
    pub(crate) journal: Vec<Value>,
    /// Toutes les demandes, dans l’ordre.
    pub(crate) demandes: Vec<String>,
    pub(crate) inconnues: Vec<String>,
    sessions: BTreeMap<u32, String>,
    tours: u32,
    numero: u64,
    certificat: String,
}
impl Etat {
    fn nouveau(n: usize) -> Self {
        let depot = parc::depot();
        Self {
            version: "2.6.1".into(),
            comptes: comptes::tous(),
            signataire: "pilote".into(),
            memorise: None,
            postes: parc::postes(n, &depot),
            depot,
            droits: comptes::table(),
            images: Default::default(),
            pannes: vec![],
            journal: vec![],
            demandes: vec![],
            inconnues: vec![],
            sessions: BTreeMap::new(),
            tours: 0,
            numero: 100,
            certificat: rcgen::generate_simple_self_signed(vec!["poste.wxdemo.local".into()])
                .expect("certificat fictif")
                .cert
                .pem(),
        }
    }
    /// WAPT 2.7 et suivants.
    pub(crate) fn recente(&self) -> bool {
        !self.version.starts_with("2.6")
    }
    pub(crate) fn poste(&self, cle: &str) -> Option<usize> {
        self.postes.iter().position(|p| p.uuid() == cle || p.nom() == cle)
    }
    fn numero(&mut self) -> u64 {
        self.numero += 1;
        self.numero
    }
    fn panne(&mut self, route: &str, champs: &[(String, String)]) -> Option<Genre> {
        let panne = self.pannes.iter_mut().find(|p| p.vise(route, champs))?;
        panne.reste -= 1;
        Some(panne.genre.clone())
    }
    /// Réponse et délai. Aucune réponse : la liaison est tombée.
    fn traiter(&mut self, mut d: Demande) -> (Result<Reponse, ureq::Error>, Duration) {
        self.demandes.push(d.adresse());
        let panne = self.panne(&d.route, &d.champs);
        let mut delai = Duration::ZERO;
        match &panne {
            Some(Genre::Coupee) => return (Err(ureq::Error::ConnectionFailed), delai),
            Some(Genre::Code(code, attente)) => {
                let mut r = Reponse::json(*code, json!({"success":false,"msg":"Erreur fictive"}));
                r.attente = attente.clone();
                return (Ok(r), delai);
            }
            Some(Genre::Refus(msg)) => return (Ok(Reponse::exception("exception", msg)), delai),
            Some(Genre::Expiree) => self.sessions.clear(),
            Some(Genre::Lente(duree)) => delai = *duree,
            _ => (),
        }
        let mut r = self.servir(&mut d);
        match panne {
            Some(Genre::Perdue) => return (Err(ureq::Error::Timeout(ureq::Timeout::Global)), delai),
            Some(Genre::Illisible) => {
                let mut fin = r.corps.len() / 2;
                while !r.corps.is_char_boundary(fin) {
                    fin -= 1;
                }
                r.corps.truncate(fin);
            }
            _ => (),
        }
        (Ok(r), delai)
    }
    fn servir(&mut self, d: &mut Demande) -> Reponse {
        let route = ROUTES
            .iter()
            .find(|r| r.chemin == d.route && r.methodes.split(' ').any(|m| m == d.methode));
        let Some(route) = route else {
            self.inconnues.push(d.adresse());
            return Reponse::json(404, json!({"success":false,"msg":"Not found"}));
        };
        self.reconnaitre(d);
        if !route.droits.is_empty() {
            if d.compte.is_empty() {
                let msg = "You have to login with proper credentials";
                return Reponse::json(401, json!({"success":false,"msg":msg}));
            }
            d.acces = self.acces(&d.compte, route.droits);
        }
        let refuse = !route.droits.is_empty() && matches!(d.acces, Acces::Aucun);
        if route.ecriture {
            // Une demande refusée est partie elle aussi : le journal le dit.
            self.journal.push(json!({"route":d.route.rsplit('/').next(),"compte":d.compte,
                "corps":d.corps,"champs":d.champs,"refus":refuse}));
        }
        if refuse {
            return Reponse::json(403, json!({"success":false,"msg":"forbidden"}));
        }
        let mut r = (route.vue)(self, d);
        if d.session > 0 && r.cookie.is_none() {
            // Le serveur renouvelle le cookie à chaque réponse. L’ancien reste valable.
            self.tours += 1;
            r.cookie = Some(comptes::jeton(d.session, self.tours));
        }
        r
    }
}

pub(crate) struct Banc(Mutex<Etat>);
impl Banc {
    pub(crate) fn etat(&self) -> MutexGuard<'_, Etat> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn repondre(&self, demande: Request<SendBody>) -> Result<Response<Body>, ureq::Error> {
        let demande = Demande::lire(demande);
        // Le verrou est rendu avant une réponse lente : les autres lectures avancent.
        let (reponse, delai) = self.etat().traiter(demande);
        std::thread::sleep(delai);
        let r = reponse?;
        let mut tete = Response::builder().status(r.code);
        if let Some(attente) = r.attente {
            tete = tete.header("retry-after", attente);
        }
        if let Some(c) = r.cookie {
            tete = tete.header("set-cookie", format!("session={c}; Secure; HttpOnly; Path=/"));
        }
        let corps = Body::builder().mime_type("application/json").data(r.corps);
        Ok(tete.body(corps).expect("réponse fictive"))
    }
}
thread_local! {
    // Un serveur par fil : deux essais simultanés ne se voient jamais.
    static BANC: RefCell<Option<Arc<Banc>>> = const { RefCell::new(None) };
}
/// Installer un parc de `n` postes sur le fil courant. Un client garde le serveur
/// présent à son ouverture, même quand une lecture change de fil.
pub(crate) fn installer(n: usize) -> Arc<Banc> {
    let banc = Arc::new(Banc(Mutex::new(Etat::nouveau(n))));
    BANC.set(Some(banc.clone()));
    banc
}
pub(crate) fn courant() -> Option<Arc<Banc>> {
    BANC.with_borrow(Clone::clone)
}
/// Les recettes au clic ont leur propre processus. Aucun nom de poste et aucun fond
/// de carte n’y part vers le réseau, quel que soit le fil qui le demande.
static ISOLE: AtomicBool = AtomicBool::new(false);
pub(crate) fn isoler() {
    ISOLE.store(true, Relaxed);
}
pub(crate) fn isole() -> bool {
    ISOLE.load(Relaxed)
}
/// Placé entre le client livré et le réseau. Sans serveur fictif, il laisse passer.
pub(super) fn relais() -> impl Middleware {
    let banc = courant();
    move |demande: Request<SendBody>, suite: MiddlewareNext| match &banc {
        Some(banc) => banc.repondre(demande),
        None => suite.handle(demande),
    }
}
