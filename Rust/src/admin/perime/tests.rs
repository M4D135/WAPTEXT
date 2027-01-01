//! Coupures jouées par un serveur fictif : session expirée, refus, limite de
//! demandes, panne et réseau absent. Le relevé affiché survit à toutes, daté.
use super::*;
use crate::http::essai::{client, Reponse};
use crate::http::recette::{reply, Recette};
use std::sync::{atomic::AtomicU8, Arc, Mutex};

const SERVEUR: &str = "https://alpha.exemple.invalid";

/// Prochaine réponse du serveur et délai qu’il demande, réglables en cours d’essai.
type Reglage = Arc<Mutex<(u16, Option<&'static str>)>>;
struct Banc {
    session: Session,
    reglage: Reglage,
    appels: Arc<Mutex<Vec<String>>>,
}
fn isole(essai: &str) -> Option<std::path::PathBuf> {
    let nom = format!("admin::perime::tests::{essai}");
    crate::master::dossier_portable(&nom, r#"{"format":"WAPTEXT-Master-2"}"#)
}
fn banc() -> Banc {
    profile::save(SERVEUR, "").unwrap();
    let reglage: Reglage = Arc::new(Mutex::new((200, None)));
    let appels = Arc::new(Mutex::new(vec![]));
    let (lu, vus) = (reglage.clone(), appels.clone());
    let serveur = client(move |chemin, _| {
        vus.lock().unwrap().push(chemin.to_owned());
        let (code, attente) = *lu.lock().unwrap();
        let parc = json!([{"uuid":"u-1","computer_name":"PC-1"}]);
        let corps = match chemin {
            _ if chemin.contains("hosts") => parc,
            "/api/v3/get_current_user_acls" => json!({"view":true,"run_report":["PORTEE"]}),
            _ => json!([]),
        };
        Reponse { attente, ..Reponse::code(code, corps) }
    });
    let mut session = Session::opened(SERVEUR, "pilote").relier(serveur);
    session.hosts = vec![json!({"uuid":"u-0","name":"PC-0"})].into();
    Banc { session, reglage, appels }
}
impl Banc {
    fn regler(&self, code: u16, attente: Option<&'static str>) {
        *self.reglage.lock().unwrap() = (code, attente);
    }
    fn appels(&self) -> usize {
        self.appels.lock().unwrap().len()
    }
    fn lire(&mut self, op: &str) -> Value {
        demander(&mut self.session, json!({"action":"Api","op":op}))
    }
}
fn demander(session: &mut Session, v: Value) -> Value {
    let (gui, _suivi) = std::sync::mpsc::channel();
    let r = session.handle(v, Path::new("."), &gui, &AtomicU8::new(0));
    serde_json::from_str(&r).unwrap()
}
/// L’ancien relevé est toujours là, daté et inutilisable pour écrire.
fn garde(s: &Session, ouverte: bool) {
    assert_eq!((s.revision, &s.hosts[0]["name"]), (3, &json!("PC-0")));
    assert!(s.perime() && s.suspendue() != ouverte);
    assert!(s.pending.is_none() && s.campaign.is_none() && s.purge.is_none());
}

#[test]
fn une_relecture_ratee_garde_le_releve_et_dit_sa_cause() {
    if isole("une_relecture_ratee_garde_le_releve_et_dit_sa_cause").is_none() {
        return;
    }
    for (code, demande, cause, delai) in [
        (403, None, "denied", Value::Null),
        (429, Some("30"), "limited", json!(30)),
        (429, None, "limited", Value::Null),
        // Zéro, trop long ou illisible : aucun délai n’est inventé.
        (429, Some("0"), "limited", Value::Null),
        (429, Some("7200"), "limited", Value::Null),
        (429, Some("bientot"), "limited", Value::Null),
        (500, None, "server", Value::Null),
        (503, Some("120"), "server", json!(120)),
        (0, None, "network", Value::Null),
    ] {
        let mut b = banc();
        b.regler(code, demande);
        let r = b.lire("hosts");
        let d = &r["data"];
        assert_eq!((&r["ok"], &r["closed"], &d["closed"]), (&json!(true), &json!(false), &json!(false)), "{r}");
        assert_eq!((&d["cause"], &d["retryAfter"]), (&json!(cause), &delai), "{r}");
        let etat = &d["stale"];
        assert_eq!((&etat["stamp"], &etat["open"]), (&json!("30/12/2026 18:24:00"), &json!(true)), "{r}");
        assert_eq!((&etat["reason"], &etat["cause"], &etat["retryAfter"]), (&d["error"], &json!(cause), &delai), "{r}");
        garde(&b.session, true);
        // Une autre lecture ratée ne parle pas du relevé.
        if delai.is_null() {
            assert_eq!(b.lire("catalog")["data"]["stale"], Value::Null, "{code}");
            // Relire suffit à lever l’état.
            b.regler(200, None);
            let r = b.lire("hosts");
            assert_eq!((&r["data"]["error"], &r["data"]["stale"]), (&Value::Null, &Value::Null), "{r}");
            assert_eq!(b.session.hosts[0]["name"], "PC-1");
            assert!(!b.session.perime());
        }
    }
}

#[test]
fn le_delai_demande_bloque_toute_lecture_jusqu_a_son_terme() {
    if isole("le_delai_demande_bloque_toute_lecture_jusqu_a_son_terme").is_none() {
        return;
    }
    let mut b = banc();
    // Une lecture quelconque suffit : la limite vaut pour tout le serveur.
    b.regler(429, Some("90"));
    assert_eq!(b.lire("catalog")["data"]["retryAfter"], 90);
    assert!(!b.session.perime());
    b.regler(200, None);
    let partis = b.appels();
    for op in ["hosts", "catalog", "reports"] {
        let r = b.lire(op);
        assert_eq!((&r["ok"], &r["data"]["cause"]), (&json!(true), &json!("limited")), "{r}");
        assert!(string(&r["data"]["error"]).starts_with("Le serveur WAPT demande d’attendre encore 1 min "), "{r}");
        assert!((60..=90).contains(&r["data"]["retryAfter"].as_u64().unwrap()), "{r}");
    }
    crate::clock::avancer(Duration::from_secs(60));
    assert!(string(&b.lire("hosts")["data"]["error"]).ends_with(" s."));
    // Rien n’est parti, et le relevé n’est pas devenu périmé pour autant.
    assert_eq!(b.appels(), partis);
    assert!(!b.session.perime());
    crate::clock::avancer(Duration::from_secs(31));
    assert_eq!(b.lire("hosts")["data"]["hosts"][0]["name"], "PC-1");
    crate::clock::remettre();
}

#[test]
fn des_droits_non_relus_laissent_ceux_de_la_connexion() {
    if isole("des_droits_non_relus_laissent_ceux_de_la_connexion").is_none() {
        return;
    }
    let mut b = banc();
    b.session.rights = json!({"roles":["equipe"],"user_acls":{"admin":true}});
    b.session.declared = "2026-12-30T18:24:00Z".into();
    // Refus, route absente, panne : les droits et leur date ne bougent pas.
    for (code, state) in [(403, json!("denied")), (404, json!("absent")), (500, Value::Null)] {
        b.regler(code, None);
        let r = b.lire("myRights");
        assert_eq!((&r["ok"], &r["data"]["state"]), (&json!(true), &state), "{r}");
        assert_eq!(b.session.rights["user_acls"], json!({"admin":true}));
        assert_eq!(b.session.declared, "2026-12-30T18:24:00Z");
        if code != 500 {
            assert_eq!((&r["data"]["sessionCan"]["at"], &r["data"]["sessionCan"]["reread"]), (&json!("2026-12-30T18:24:00Z"), &json!(false)));
        } else {
            assert!(r["data"]["error"].is_string(), "{r}");
        }
        assert!(!b.session.perime());
    }
    b.regler(200, None);
    let r = b.lire("myRights");
    let can = &r["data"]["sessionCan"];
    assert!(can["reread"] == true && can["at"] != "2026-12-30T18:24:00Z", "{r}");
    assert_eq!((&can["rows"][0]["state"], &can["rows"][3]["state"]), (&json!("yes"), &json!("no")));
    // La portée et la réponse du serveur restent ici. Les rôles viennent toujours de la connexion.
    assert!(!r.to_string().contains("PORTEE") && r["data"].get("acls").is_none(), "{r}");
    assert_eq!(b.session.rights["roles"], json!(["equipe"]));
    // Un relevé du parc relu ensuite garde les droits relus et leur date.
    let at = can["at"].clone();
    assert_eq!(b.lire("hosts")["data"]["sessionCan"]["at"], at);
}

#[test]
fn une_session_expiree_garde_le_releve_sans_client_ni_droits() {
    if isole("une_session_expiree_garde_le_releve_sans_client_ni_droits").is_none() {
        return;
    }
    // Une lecture du parc ou toute autre lecture peut apprendre l’expiration.
    for op in ["hosts", "catalog"] {
        let mut b = banc();
        b.session.rights = json!({"user_acls":{"admin":true}});
        b.regler(401, None);
        let r = b.lire(op);
        assert_eq!((&r["ok"], &r["closed"]), (&json!(false), &json!(true)), "{r}");
        let etat = &r["stale"];
        assert_eq!((&etat["cause"], &etat["open"]), (&json!("session"), &json!(false)), "{r}");
        assert_eq!((&etat["stamp"], &etat["reason"]), (&json!("30/12/2026 18:24:00"), &r["error"]));
        garde(&b.session, false);
        assert_eq!(b.session.rights, Value::Null);
        // Le serveur a déjà fermé cette session : aucune déconnexion ne part.
        assert!(b.appels.lock().unwrap().iter().all(|c| !c.contains("logout")));
        let partis = b.appels();
        let r = b.lire("catalog");
        assert_eq!(r["error"], "Connectez-vous au serveur WAPT.", "{r}");
        assert_eq!((&r["closed"], b.appels()), (&json!(false), partis));
        garde(&b.session, false);
    }
}

#[test]
fn la_fonction_coupee_rend_le_comportement_precedent() {
    if isole("la_fonction_coupee_rend_le_comportement_precedent").is_none() {
        return;
    }
    let mut b = banc();
    b.session.ecran_off = true;
    b.regler(429, Some("30"));
    let r = b.lire("hosts");
    assert_eq!((&r["data"]["retryAfter"], &r["data"]["stale"]), (&json!(30), &Value::Null), "{r}");
    assert!(!b.session.perime());
    b.regler(401, None);
    let r = b.lire("hosts");
    assert_eq!((&r["closed"], &r["stale"]), (&json!(true), &Value::Null), "{r}");
    assert_eq!((b.session.revision, b.session.user.as_str()), (0, ""));
}

#[test]
fn une_deconnexion_ou_un_profil_modifie_effacent_le_releve() {
    if isole("une_deconnexion_ou_un_profil_modifie_effacent_le_releve").is_none() {
        return;
    }
    let vide = |s: &Session| assert!(s.revision == 0 && s.user.is_empty() && s.hosts.is_empty());
    let coupee = || {
        let mut b = banc();
        b.regler(401, None);
        b.lire("hosts");
        garde(&b.session, false);
        b
    };
    let mut b = coupee();
    // Chercher de nouveau le même serveur, ou se tromper de profil, garde l’écran.
    let r = demander(&mut b.session, json!({"action":"Api","op":"probe"}));
    assert_eq!((&r["ok"], &r["closed"], &r["stale"]["open"]), (&json!(true), &json!(false), &json!(false)), "{r}");
    garde(&b.session, false);
    let r = demander(&mut b.session, json!({"action":"ApiLogout","forget":false}));
    assert_eq!((&r["ok"], &r["closed"], &r["stale"]), (&json!(true), &json!(false), &Value::Null));
    vide(&b.session);
    // Une autre fenêtre a enregistré un autre serveur, ou d’autres réglages pour celui-ci.
    let autre = "https://beta.exemple.invalid";
    for (op, serveur) in [("probe", autre), ("connect", autre), ("probe", SERVEUR)] {
        let mut b = coupee();
        profile::save(serveur, "").unwrap();
        let ini = profile::config().unwrap();
        let texte = std::fs::read_to_string(&ini).unwrap() + "spn_domain=exemple.invalid\r\n";
        std::fs::write(ini, texte).unwrap();
        let r = demander(
            &mut b.session,
            json!({"action":"Api","op":op,"server":SERVEUR,"user":"pilote","password":"essai-fictif"}),
        );
        assert_eq!((&r["closed"], &r["stale"]), (&json!(true), &Value::Null), "{r}");
        assert!(b.session.revision == 0 && b.session.hosts.is_empty());
    }
}

#[test]
fn un_releve_lu_avant_l_echec_reste_perime() {
    if isole("un_releve_lu_avant_l_echec_reste_perime").is_none() {
        return;
    }
    let mut b = banc();
    let partir = |b: &mut Banc| match b.session.demander(json!({"action":"Api","op":"hosts"})).unwrap() {
        Etape::Lire(l) => l,
        Etape::Faite(v) => panic!("{v}"),
    };
    let premier = partir(&mut b).lire(|| false);
    assert_eq!(b.session.recevoir(1, premier).unwrap()["ready"], true);
    b.regler(500, None);
    let second = partir(&mut b).lire(|| false);
    let r = b.session.recevoir(2, second).unwrap();
    assert_eq!(r["stale"]["open"], true, "{r}");
    // Le relevé préparé est plus récent que l’écran, pas que l’échec.
    let r = b.session.appliquer(&json!({"staged":1})).unwrap();
    assert_eq!((&r["hosts"][0]["name"], &r["stale"]["stamp"]), (&json!("PC-1"), &r["stamp"]), "{r}");
    assert!(b.session.perime());
    b.regler(200, None);
    let lent = partir(&mut b);
    let dernier = partir(&mut b).lire(|| false);
    b.session.recevoir(4, dernier).unwrap();
    let r = b.session.appliquer(&json!({"staged":4})).unwrap();
    assert_eq!(r["stale"], Value::Null, "{r}");
    // Une lecture plus ancienne échoue ensuite. Elle ne dit rien du nouveau relevé.
    b.regler(500, None);
    let r = b.session.recevoir(3, lent.lire(|| false)).unwrap();
    assert_eq!((&r["cause"], &r["stale"]), (&json!("server"), &Value::Null), "{r}");
    assert!(!b.session.perime());
}

#[test]
fn seul_le_meme_compte_reprend_l_ecran() {
    let Some(dir) = isole("seul_le_meme_compte_reprend_l_ecran") else {
        return;
    };
    let compte = |nom: &str| {
        let corps = json!({"success":true,"result":{"auth_result":{"user":nom,"auth_method":"passwd"},
            "version":"2.7.0.19718","edition":"enterprise"}});
        reply(200, "Set-Cookie: session=fictif; Secure\r\n", &corps.to_string())
    };
    let parc = r#"{"success":true,"result":[{"uuid":"u-1","computer_name":"PC-1"}]}"#;
    // Connexion refusée, lecture ratée après la connexion, puis reprise.
    for (nom, reponses) in [
        ("Pilote", vec![reply(401, "", "{}")]),
        ("Pilote", vec![compte("Pilote"), reply(500, "", "")]),
        ("Pilote", vec![compte("Pilote"), reply(200, "", parc)]),
        ("autre", vec![compte("autre"), reply(500, "", "")]),
        ("autre", vec![compte("autre"), reply(200, "", parc)]),
    ] {
        let (reprise, reussie) = (nom == "Pilote", reponses.last().unwrap().contains("PC-1"));
        let serveur = Recette::new(reponses);
        std::fs::write(dir.join("recette.pem"), &serveur.pem).unwrap();
        std::env::set_var("SSL_CERT_FILE", dir.join("recette.pem"));
        profile::save(&serveur.origin, "").unwrap();
        let mut s = Session::opened(&serveur.origin, "pilote");
        s.hosts = vec![json!({"uuid":"u-0","name":"PC-0"})].into();
        s.suspendre(Cause::of("session"), "Session WAPT expirée.");
        garde(&s, false);
        let r = demander(
            &mut s,
            json!({"action":"Api","op":"connect","server":serveur.origin,"user":nom,"password":"essai-fictif"}),
        );
        assert_eq!(r["ok"], reussie, "{r}");
        if reussie {
            assert_eq!((&r["data"]["user"], &r["data"]["stale"]), (&json!(nom), &Value::Null), "{r}");
            assert!(!s.perime() && s.hosts[0]["name"] == "PC-1");
        } else if reprise {
            // Le mot de passe est à revoir, pas l’écran. La première cause reste.
            assert_eq!((&r["closed"], &r["stale"]["cause"]), (&json!(false), &json!("session")), "{r}");
            assert_eq!(r["stale"]["reason"], "Session WAPT expirée.");
            garde(&s, false);
        } else {
            assert_eq!((&r["closed"], &r["stale"]), (&json!(true), &Value::Null), "{r}");
            assert!(s.revision == 0 && s.hosts.is_empty());
        }
        serveur.requests();
    }
}
