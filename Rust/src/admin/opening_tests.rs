//! Ouverture refusée et test de lecture, du profil enregistré à la réponse reçue
//! par la page. Serveur fictif sur 127.0.0.1. Le profil et les autorités de
//! confiance appartiennent au processus de chaque essai.
use super::*;
use crate::http::recette::{late, reply, Recette};
use std::path::PathBuf;

const ALPHA: &str = "https://alpha.exemple.invalid";
const PING: &str = r#"{"success":true,"result":{"uuid":"essai-01","version":"2.7.0.19718"}}"#;

fn isolated(test: &str) -> Option<PathBuf> {
    crate::master::dossier_portable(
        &format!("admin::opening_tests::{test}"),
        r#"{"format":"WAPTEXT-Master-2","server":"https://depot.exemple.invalid"}"#,
    )
}
fn ask(session: &mut Session, v: Value) -> Value {
    let (gui, _events) = std::sync::mpsc::channel();
    let raw = session.handle(v, Path::new("."), &gui, &AtomicU8::new(0));
    assert!(!raw.contains("essai-fictif") && !raw.contains("004217"), "{raw}");
    serde_json::from_str(&raw).unwrap()
}
/// Le certificat du serveur fictif devient la seule autorité de ce processus.
fn serve(dir: &Path, replies: Vec<String>) -> Recette {
    let server = Recette::new(replies);
    let pem = dir.join("recette.pem");
    std::fs::write(&pem, &server.pem).unwrap();
    std::env::set_var("SSL_CERT_FILE", pem);
    server
}
fn connect(server: &str) -> Value {
    json!({"action":"Api","op":"connect","server":server,"user":"pilote","password":"essai-fictif","otp":"004217"})
}

#[test]
fn chaque_refus_porte_sa_cause_jusqu_a_la_page() {
    let Some(dir) = isolated("chaque_refus_porte_sa_cause_jusqu_a_la_page") else {
        return;
    };
    for (status, headers, body, cause, wait) in [
        (401, "", r#"{"msg":"Missing TOTP"}"#, "otp", Value::Null),
        (401, "", "{}", "password", Value::Null),
        (403, "", "", "denied", Value::Null),
        (404, "", "", "address", Value::Null),
        (429, "Retry-After: 30\r\n", "", "limited", json!(30)),
        (429, "", "", "limited", Value::Null),
        (503, "", "", "server", Value::Null),
    ] {
        let server = serve(&dir, vec![reply(status, headers, body)]);
        profile::save(&server.origin, "").unwrap();
        let mut session = Session::default();
        let probe = ask(&mut session, json!({"action":"Api","op":"probe"}));
        assert_eq!((&probe["ok"], &probe["cause"]), (&json!(true), &Value::Null));
        assert_eq!(probe["op"], "probe");
        let refused = ask(&mut session, connect(&server.origin));
        assert_eq!((&refused["ok"], &refused["op"]), (&json!(false), &json!("connect")), "{status}");
        assert_eq!((&refused["cause"], &refused["retryAfter"]), (&json!(cause), &wait), "{refused}");
        assert_eq!((session.revision, session.user.as_str()), (0, ""));
        // Un seul envoi : ni second essai, ni autre mode de connexion.
        assert_eq!(server.requests().len(), 1, "{status}");
    }
    // Certificat d’un autre serveur : le mot de passe ne part pas.
    let server = Recette::new(vec![reply(200, "", "{}")]);
    profile::save(&server.origin, "").unwrap();
    let refused = ask(&mut Session::default(), connect(&server.origin));
    assert_eq!((&refused["cause"], &refused["issue"]), (&json!("tls"), &json!("issuer")));
    assert!(server.requests().iter().all(|r| r == "refus TLS"));
}

#[test]
fn un_arret_demande_ne_propose_aucune_action() {
    let Some(dir) = isolated("un_arret_demande_ne_propose_aucune_action") else {
        return;
    };
    let server = serve(&dir, vec![late(400, reply(401, "", "{}"))]);
    profile::save(&server.origin, "").unwrap();
    let flag = std::sync::Arc::new(AtomicU8::new(0));
    let (gui, events) = std::sync::mpsc::channel::<String>();
    let stop = flag.clone();
    // Le bouton Arrêter, pressé dès que l’ouverture commence.
    let button = std::thread::spawn(move || {
        assert!(events.recv().unwrap().contains("Ouverture de la session"));
        stop.store(2, Ordering::SeqCst);
    });
    let raw = Session::default().handle(connect(&server.origin), Path::new("."), &gui, &flag);
    button.join().unwrap();
    let refused: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!((&refused["ok"], &refused["cause"]), (&json!(false), &Value::Null), "{raw}");
    server.requests();
}

#[test]
fn un_refus_du_profil_n_accuse_pas_le_serveur() {
    let Some(dir) = isolated("un_refus_du_profil_n_accuse_pas_le_serveur") else {
        return;
    };
    let probe = json!({"action":"Api","op":"probe","servers":true});
    // Adresse fournie avec WAPTEXT, pas encore confirmée par le technicien.
    let missing = ask(&mut Session::default(), probe.clone());
    assert_eq!((&missing["ok"], &missing["cause"]), (&json!(false), &json!("missing")));
    // Les réglages trouvés accompagnent aussi un échec.
    assert_eq!(missing["servers"]["list"][0]["source"], "Configuration portable");
    profile::save(ALPHA, "").unwrap();
    let ready = ask(&mut Session::default(), probe.clone());
    assert_eq!((&ready["ok"], &ready["cause"]), (&json!(true), &Value::Null));
    assert_eq!(ready["servers"]["list"][0]["used"], true);
    // Sans demande du contrôleur, rien n’est relu ni ajouté.
    let quiet = ask(&mut Session::default(), json!({"action":"Api","op":"probe"}));
    assert_eq!(quiet["servers"], Value::Null);
    let ini = profile::config().unwrap();
    std::fs::write(&ini, "[global]\r\nwapt_server=https://alpha.exemple.invalid\r\nverify_cert=0\r\n").unwrap();
    for request in [probe, connect(ALPHA)] {
        let refused = ask(&mut Session::default(), request);
        assert_eq!((&refused["ok"], &refused["cause"]), (&json!(false), &json!("profile")), "{refused}");
    }
    // Une autre fenêtre change le profil pendant la connexion. Le serveur a accepté le compte.
    std::fs::remove_file(&ini).unwrap();
    let login = r#"{"success":true,"result":{"auth_result":{"user":"pilote","auth_method":"passwd"},"version":"2.7.0.19718","edition":"enterprise"}}"#;
    let server = serve(&dir, vec![late(400, reply(200, "Set-Cookie: session=fictif; Secure\r\n", login)), reply(200, "", "{}")]);
    profile::save(&server.origin, "").unwrap();
    let (gui, events) = std::sync::mpsc::channel::<String>();
    let other = std::thread::spawn(move || {
        assert!(events.recv().unwrap().contains("Ouverture de la session"));
        profile::save(ALPHA, "").unwrap();
        events
    });
    let raw = Session::default().handle(connect(&server.origin), Path::new("."), &gui, &AtomicU8::new(0));
    let changed: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!((&changed["error"], &changed["cause"]), (&json!(PROFILE_CHANGED), &json!("profile")), "{raw}");
    other.join().unwrap();
    server.requests();
}

#[test]
fn une_ancienne_reponse_n_explique_pas_un_refus_local() {
    let Some(_dir) = isolated("une_ancienne_reponse_n_explique_pas_un_refus_local") else {
        return;
    };
    profile::save(ALPHA, "").unwrap();
    // Une lecture précédente a échoué sur ce fil. La demande suivante ne part même pas.
    crate::http::cause::mark("tls");
    let refused = ask(&mut Session::default(), connect("https://beta.exemple.invalid"));
    assert_eq!((&refused["ok"], &refused["cause"]), (&json!(false), &Value::Null), "{refused}");
}

#[test]
fn le_test_de_lecture_laisse_la_session_intacte() {
    let Some(dir) = isolated("le_test_de_lecture_laisse_la_session_intacte") else {
        return;
    };
    let server = serve(&dir, vec![reply(200, "", PING), reply(404, "", "")]);
    profile::save(ALPHA, "").unwrap();
    let ini = profile::config().unwrap();
    let before = std::fs::read(&ini).unwrap();
    let mut session = Session::opened(ALPHA, "pilote");
    let test = json!({"action":"Admin","op":"TestServer","server":server.origin,"certificate":""});
    let good = ask(&mut session, test.clone());
    assert_eq!((&good["ok"], &good["closed"]), (&json!(true), &json!(false)), "{good}");
    // Ni ce test ni une autre lecture ne se présentent comme une ouverture.
    assert_eq!(good["op"], Value::Null);
    let other = ask(&mut Session::default(), json!({"action":"Api","op":"hosts"}));
    assert_eq!((&other["ok"], &other["op"], &other["cause"]), (&json!(false), &Value::Null, &Value::Null));
    assert_eq!((&good["data"]["failed"], &good["data"]["version"]), (&json!(false), &json!("2.7.0.19718")));
    let bad = ask(&mut session, test);
    assert_eq!((&bad["ok"], &bad["data"]["failed"], &bad["data"]["cause"]), (&json!(true), &json!(true), &json!("address")));
    let refused = ask(&mut session, json!({"action":"Admin","op":"TestServer","server":"http://alpha.exemple.invalid"}));
    assert_eq!((&refused["ok"], &refused["closed"]), (&json!(false), &json!(false)));
    // Session, profil et droits de lecture inchangés après trois tests.
    assert_eq!((session.revision, session.user.as_str(), session.server.as_str()), (3, "pilote", ALPHA));
    assert_eq!(ask(&mut session, json!({"action":"Admin","op":"Acl"}))["ok"], true);
    assert_eq!(std::fs::read(ini).unwrap(), before);
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    for r in requests {
        let sent = r.to_ascii_lowercase();
        assert!(sent.starts_with("get /api/v3/ping?with_version=1 "), "{sent}");
        assert!(!sent.contains("cookie:") && !sent.contains("authorization:"), "{sent}");
    }
}
