//! Serveur WAPT fictif des essais. Il répond à la place du réseau : les cookies,
//! le refus 401 et la déconnexion passent par le client livré.
use super::*;
use ureq::{http::Request, middleware::MiddlewareNext, SendBody};

/// Réponse du serveur fictif, avec un cookie renouvelé si besoin.
pub(crate) struct Reponse {
    pub(crate) code: u16,
    pub(crate) corps: Value,
    pub(crate) cookie: Option<String>,
}
impl Reponse {
    pub(crate) fn ok(resultat: Value) -> Self {
        Self::code(200, resultat)
    }
    pub(crate) fn code(code: u16, resultat: Value) -> Self {
        Self {
            code,
            corps: json!({"success":code==200,"result":resultat}),
            cookie: None,
        }
    }
}
/// Client déjà connecté. `serveur` reçoit le chemin demandé et le cookie présenté.
pub(crate) fn client(
    serveur: impl Fn(&str, &str) -> Reponse + Send + Sync + 'static,
) -> Client {
    let agent = Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .middleware(move |demande: Request<SendBody>, _: MiddlewareNext| {
            let chemin = demande.uri().path_and_query().map_or("", |p| p.as_str());
            let cookie = demande.headers()["cookie"].to_str().unwrap();
            let r = serveur(chemin, cookie);
            let mut reponse = Response::builder().status(r.code);
            if let Some(c) = r.cookie {
                reponse = reponse.header("set-cookie", format!("session={c}; HttpOnly"));
            }
            let corps = Body::builder().mime_type("application/json");
            Ok(reponse.body(corps.data(r.corps.to_string())).unwrap())
        })
        .build()
        .into();
    Client {
        origin: "https://alpha.exemple.invalid".into(),
        agent,
        cookie: Mutex::new(Zeroizing::new("session=un".into())),
        user: "pilote".into(),
        rights: json!({"user_acls":{}}),
        version: "2.6.1".into(),
        method: "essai".into(),
        mtls: true,
        writable: true,
        closed: AtomicBool::new(false),
        first: AtomicBool::new(true),
    }
}

const PARC: &str = "/api/v1/hosts?limit=2";
const SORTIE: &str = "/api/v3/logout";

#[test]
fn une_seule_deconnexion_meme_avec_des_lectures_en_cours() {
    let vus = Arc::new(Mutex::new(Vec::new()));
    let journal = vus.clone();
    let liaison = Liaison::new(client(move |chemin, cookie| {
        journal.lock().unwrap().push(format!("{chemin} {cookie}"));
        Reponse::ok(json!([]))
    }));
    let (a, b) = (liaison.partager(), liaison.partager());
    assert!(a.raw(PARC, None).is_ok() && !b.closed());
    // Le contrôleur abandonne la session pendant qu’une lecture tient le client.
    drop(liaison);
    assert_eq!(vus.lock().unwrap().last().unwrap(), &format!("{SORTIE} session=un"));
    assert!(a.closed() && b.raw(PARC, None).unwrap_err().contains("Session fermée"));
    drop((a, b));
    let sorties = vus.lock().unwrap().iter().filter(|l| l.starts_with(SORTIE)).count();
    assert_eq!(sorties, 1);
}

#[test]
fn un_refus_401_ferme_la_session_pour_toutes_les_lectures() {
    let sorties = Arc::new(Mutex::new(0));
    let compte = sorties.clone();
    let liaison = Liaison::new(client(move |chemin, _| {
        if chemin == SORTIE {
            *compte.lock().unwrap() += 1;
        }
        Reponse::code(if chemin.contains("refus") { 401 } else { 200 }, json!([]))
    }));
    let autre = liaison.partager();
    assert!(autre.raw(PARC, None).is_ok());
    let refus = liaison.partager().raw("/api/v1/hosts?refus", None).unwrap_err();
    assert!(refus.contains("expirée"), "{refus}");
    assert!(autre.closed() && autre.raw(PARC, None).is_err());
    drop((liaison, autre));
    // Le serveur a déjà fermé cette session.
    assert_eq!(*sorties.lock().unwrap(), 0);
}

#[test]
fn une_reponse_lente_ne_remplace_pas_un_cookie_plus_recent() {
    use std::sync::mpsc::sync_channel;
    let (partie, attente) = sync_channel::<()>(0);
    let (suite, feu) = sync_channel::<()>(0);
    let feu = Mutex::new(feu);
    let c = Arc::new(client(move |chemin, cookie| {
        let lente = chemin.contains("lente");
        if lente {
            partie.send(()).unwrap();
            feu.lock().unwrap().recv().unwrap();
        }
        Reponse {
            cookie: Some(if lente { "vieux" } else { "neuf" }.into()),
            ..Reponse::ok(json!(cookie))
        }
    }));
    let lent = c.clone();
    let fil = std::thread::spawn(move || lent.raw("/api/v1/hosts?lente", None).unwrap());
    attente.recv().unwrap();
    // La lecture rapide passe pendant l’attente de l’autre et renouvelle le cookie.
    c.raw(PARC, None).unwrap();
    suite.send(()).unwrap();
    assert_eq!(fil.join().unwrap()["content"]["result"], "session=un");
    assert_eq!(c.cookie().as_str(), "session=neuf");
    c.closed.store(true, SeqCst);
}
