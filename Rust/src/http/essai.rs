//! Serveur WAPT fictif des essais. Il répond à la place du réseau : les cookies,
//! le refus 401 et la déconnexion passent par le client livré.
use super::*;
use ureq::{http::Request, middleware::MiddlewareNext, SendBody};

/// Réponse du serveur fictif, avec un cookie renouvelé si besoin.
pub(crate) struct Reponse {
    pub(crate) code: u16,
    pub(crate) corps: Value,
    pub(crate) cookie: Option<String>,
    /// Délai demandé avant un nouvel essai, tel que le serveur l’écrit.
    pub(crate) attente: Option<&'static str>,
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
            attente: None,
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
        // Le même témoin que le client livré, pour que chaque refus ait sa cause.
        .middleware(cause::watch)
        .middleware(move |demande: Request<SendBody>, _: MiddlewareNext| {
            let chemin = demande.uri().path_and_query().map_or("", |p| p.as_str());
            let cookie = demande.headers()["cookie"].to_str().unwrap();
            let r = serveur(chemin, cookie);
            // Un code nul joue un serveur injoignable.
            if r.code == 0 {
                return Err(ureq::Error::ConnectionFailed);
            }
            let mut reponse = Response::builder().status(r.code);
            if let Some(delai) = r.attente {
                reponse = reponse.header("retry-after", delai);
            }
            if let Some(c) = r.cookie {
                reponse = reponse.header("set-cookie", format!("session={c}; HttpOnly"));
            }
            let corps = Body::builder().mime_type("application/json");
            Ok(reponse.body(corps.data(r.corps.to_string())).unwrap())
        })
        .build()
        .into();
    ouvert("https://alpha.exemple.invalid", agent, true)
}
/// Une session déjà ouverte, avec ou sans droit d’écriture.
fn ouvert(origine: &str, agent: Agent, writable: bool) -> Client {
    Client {
        origin: origine.into(),
        agent,
        cookie: Mutex::new(Zeroizing::new("session=un".into())),
        user: "pilote".into(),
        rights: json!({"user_acls":{}}),
        version: "2.6.1".into(),
        method: "essai".into(),
        mtls: true,
        writable,
        gestures: true,
        closed: AtomicBool::new(false),
        first: AtomicBool::new(true),
        by_post: AtomicBool::new(false),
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

const POSE: &str = "/api/v3/hosts_for_package?limit=10000&package=outil%2Bc";

#[test]
fn les_installations_d_un_paquet_se_relisent_en_post_sur_wapt_2_7() {
    use super::recette::{reply, Recette};
    let ligne = json!([{"host":"A0000000-0000-4000-8000-000000000001","package":"outil+c","install_status":"OK"}]);
    let corps = json!({"success":true,"result":ligne}).to_string();
    let bon = || reply(200, "", &corps);
    let serveur = Recette::new(vec![reply(500, "", "<h1>Erreur</h1>"), bon(), bon(), bon()]);
    let racine = roots(serveur.pem.as_bytes()).unwrap();
    // Une session sans droit d’écriture : cette demande reste une lecture.
    let c = ouvert(&serveur.origin, agent(racine, None), false);
    for _ in 0..2 {
        assert_eq!(c.raw(POSE, None).unwrap()["content"]["result"], ligne);
    }
    // Aucun autre appel ne peut choisir ce POST ni son contenu.
    for corps in [json!({"package":["outil"]}), Value::Null] {
        assert!(c.raw(INSTALLED, Some(corps)).unwrap_err().contains("périmètre"));
    }
    drop(c);
    let vues = serveur.requests();
    let debuts = vues.iter().map(|v| v.split(" HTTP").next().unwrap()).collect::<Vec<_>>();
    // Le GET n’est essayé qu’une fois par session.
    let post = format!("POST {INSTALLED}");
    assert_eq!(debuts, [&format!("GET {POSE}"), &post, &post, &format!("POST {SORTIE}")]);
    for vue in &vues[1..3] {
        let corps: Value = serde_json::from_str(&vue[vue.find('{').unwrap()..]).unwrap();
        assert_eq!((&corps["package"], &corps["limit"]), (&json!(["outil+c"]), &json!(10000)));
        assert!(corps["columns"].as_array().unwrap().contains(&json!("host")));
    }
}

#[test]
fn la_relecture_en_post_attend_une_erreur_500() {
    for (code, chemin, attendues) in [
        (500, POSE, 2),
        (200, POSE, 1),
        (403, POSE, 1),
        (404, POSE, 1),
        (502, POSE, 1),
        (500, "/api/v1/hosts?limit=2", 1),
        (500, "/api/v3/hosts_for_package?limit=10&package=a%20b", 1),
        (500, "/api/v3/hosts_for_package?package=outil", 1),
    ] {
        let vues = Arc::new(Mutex::new(0));
        let compte = vues.clone();
        let c = client(move |chemin, _| {
            *compte.lock().unwrap() += usize::from(chemin != SORTIE);
            Reponse::code(code, json!([]))
        });
        // Deux erreurs de suite rendent l’erreur du serveur, sans rien retenir.
        for tour in 1..=2 {
            let reponse = c.raw(chemin, None);
            assert_eq!(*vues.lock().unwrap(), attendues * tour, "{code} {chemin}");
            if code >= 500 {
                assert!(reponse.unwrap_err().contains(&code.to_string()), "{chemin}");
            }
        }
    }
}

/// Trois demandes sur une fiche passent, avec leur corps exact et vers une seule fiche. Rien d’autre n’atteint le serveur.
#[test]
fn une_demande_sur_une_fiche_garde_son_corps_exact() {
    const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
    let vus = Arc::new(Mutex::new(Vec::new()));
    let journal = vus.clone();
    let mut c = client(move |chemin, _| {
        journal.lock().unwrap().push(chemin.to_owned());
        Reponse::ok(json!([]))
    });
    let (wake, scan, remove) = ("/api/v3/trigger_wakeonlan", "/api/v3/trigger_waptwua_scan", "/api/v3/hosts_delete");
    let retrait = json!({"uuids":[A],"delete_inventory":true,"delete_packages":false});
    let bons = [(wake, json!({"uuids":[A]})), (scan, json!({"uuid":[A]})), (remove, retrait.clone())];
    for (chemin, corps) in [
        (wake, json!({"uuids":[A, A]})),
        (wake, json!({"uuids":[A],"port":9})),
        (wake, json!({"uuid":[A]})),
        (scan, json!({"uuids":[A]})),
        (scan, json!({"uuid":["PC-A"]})),
        (remove, json!({"uuids":[A],"delete_inventory":true,"delete_packages":true})),
        (remove, json!({"uuids":[A]})),
        ("/api/v3/trigger_host_action", json!({"uuids":[A]})),
        ("/api/v3/hosts_mac_broadcast", json!({"uuids":[A]})),
        ("/api/v3/hosts_delete?x=1", retrait),
    ] {
        assert!(c.raw(chemin, Some(corps.clone())).unwrap_err().contains("périmètre"), "{chemin} {corps}");
        // En lecture, aucune de ces trois routes n’existe.
        assert!(!bons.iter().any(|(b, _)| *b == chemin) || c.raw(chemin, None).is_err(), "{chemin}");
    }
    assert!(vus.lock().unwrap().is_empty());
    for (chemin, corps) in &bons {
        assert!(c.raw(chemin, Some(corps.clone())).is_ok(), "{chemin}");
    }
    assert_eq!(vus.lock().unwrap().len(), 3);
    for lecture in ["/api/v3/hosts_mac_broadcast?uuids=4C4C4544-0042-3010-8051-B4C04F4A3132", "/api/v3/connected_wol_relays"] {
        assert!(c.raw(lecture, None).is_ok(), "{lecture}");
    }
    // Un serveur dont la version n’est pas reconnue garde les lectures, jamais ces demandes.
    c.gestures = false;
    for (chemin, corps) in &bons {
        assert_eq!(c.raw(chemin, Some(corps.clone())).unwrap_err(), GESTURES);
    }
    assert_eq!(vus.lock().unwrap().iter().filter(|c| !c.contains("logout")).count(), 5);
}
