use super::super::{Queries, EXPIRED};
use crate::clock;
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, Duration};

const SECRET: &str = "NE-DOIT-JAMAIS-SORTIR";

fn good(v: Value) -> Value {
    json!({"http_status":200,"content":{"success":true,"msg":"","result":v}})
}
fn code(n: u16) -> Value {
    json!({"http_status":n,"content":{"success":false,"msg":SECRET}})
}
fn ask(card: &str, mut reply: impl FnMut(&str) -> Value) -> Result<Value, String> {
    let mut seen = vec![];
    let out = Queries::default().run(&json!({"op":"serverCard","card":card}), |uri| {
        seen.push(uri.to_owned());
        Ok(reply(uri))
    });
    assert!(!format!("{out:?}").contains(SECRET), "{card} : {out:?}");
    // Chaque réponse porte aussi un avertissement, vide ici.
    out.map(|mut v| {
        assert_eq!(v["warning"], "");
        v.as_object_mut().unwrap().remove("warning");
        v
    })
}
fn day(n: i64) -> String {
    clock::utc().date().saturating_add(Duration::days(n)).to_string()
}
fn ago(hours: i64) -> String {
    (clock::utc() - Duration::hours(hours)).format(&Rfc3339).unwrap()[..19].to_owned()
}
const CARDS: [&str; 7] = ["clock", "licences", "cabs", "sync", "settings", "logons", "admins"];

#[test]
fn un_refus_une_absence_et_une_panne_restent_distincts() {
    for card in CARDS {
        assert_eq!(ask(card, |_| code(403)).unwrap(), json!({"card":card,"state":"denied"}));
        assert_eq!(ask(card, |_| code(404)).unwrap(), json!({"card":card,"state":"absent"}));
        assert!(ask(card, |_| code(500)).unwrap_err().contains("500"), "{card}");
        assert_eq!(ask(card, |_| code(401)).unwrap_err(), EXPIRED);
    }
    // Une forme inattendue ne vaut jamais une liste vide.
    for card in ["licences", "cabs", "sync", "settings", "logons", "admins"] {
        assert!(ask(card, |_| good(json!("texte"))).is_err(), "{card}");
    }
    assert!(ask("autre", |_| panic!("aucune lecture")).is_err());
}

#[test]
fn les_licences_gardent_leur_numero_et_leur_contact_pour_elles() {
    let ligne = |fin: Value| {
        json!({"product":"WAPT Enterprise","count":100,"valid_from":"2026-01-01","valid_until":fin,
            "server_uuid":SECRET,"licence_nr":SECRET,"contact_email":SECRET,"signature":SECRET})
    };
    let vus = ask("licences", |_| {
        good(json!([ligne(json!(day(60))), ligne(json!(day(59))), ligne(json!(day(0))), ligne(json!(day(-1))),
            ligne(json!("bientôt")), {"licence_nr":SECRET}]))
    })
    .unwrap();
    let niveaux = vus["rows"].as_array().unwrap().iter().map(|r| r["level"].clone()).collect::<Vec<_>>();
    assert_eq!(json!(niveaux), json!(["ok", "soon", "soon", "expired", "unknown", "unknown"]));
    assert_eq!(vus["rows"][0]["left"], 60);
    assert_eq!(vus["rows"][0]["count"], 100);
    assert_eq!(vus["rows"][0]["until"], day(60));
    assert_eq!(vus["rows"][0]["active"], true);
    assert_eq!(
        vus["rows"][5],
        json!({"product":null,"count":null,"from":null,"until":null,"left":null,"level":"unknown","active":false})
    );
    assert_eq!(ask("licences", |_| good(json!([]))).unwrap()["rows"], json!([]));
}

#[test]
fn le_catalogue_absent_n_est_pas_une_panne() {
    let absent = json!({"http_status":200,"content":{"success":false,"error_code":"filenotfounderror",
        "msg":SECRET,"result":{"tmp_wsus_timestamp":1_790_000_000,"tmp_wsus_size":12}}});
    let vu = ask("cabs", |u| if u.contains("wsusscan2") { absent.clone() } else { code(403) }).unwrap();
    assert_eq!((&vu["catalog"]["at"], &vu["catalog"]["absent"]), (&Value::Null, &json!(true)));
    assert_eq!(vu["catalog"]["partialSize"], 12);
    assert_eq!(vu["missing"], json!({"state":"denied"}));
    let vu = ask("cabs", |u| {
        good(if u.contains("wsusscan2") {
            json!({"wsus_timestamp":1_790_000_000,"wsus_size":734_003_200})
        } else {
            json!([SECRET, SECRET])
        })
    })
    .unwrap();
    assert_eq!(vu["missing"], json!({"state":"ok","count":2}));
    assert_eq!(vu["catalog"]["at"], "2026-09-21T14:13:20Z");
    assert_eq!(vu["catalog"]["absent"], false);
    // Un compte qui ne lit que les fichiers manquants garde cette moitié.
    let vu = ask("cabs", |u| if u.contains("wsusscan2") { code(403) } else { good(json!([])) }).unwrap();
    assert_eq!((&vu["state"], &vu["catalog"]["state"], &vu["missing"]["count"]), (&json!("ok"), &json!("denied"), &json!(0)));
}

#[test]
fn synchronisation_et_reglages_ne_devinent_rien() {
    let vu = ask("sync", |_| good(json!({"version":-1,"id":0,"progression":null,"sync_in_progress":false}))).unwrap();
    assert_eq!((&vu["version"], &vu["file"], &vu["running"]), (&Value::Null, &json!(false), &json!(false)));
    let vu = ask("sync", |_| good(json!({"version":14,"progression":SECRET}))).unwrap();
    assert_eq!((&vu["version"], &vu["running"], &vu["progress"]), (&json!(14), &Value::Null, &Value::Null));
    let vu = ask("settings", |_| {
        good(json!({"use_kerberos":true,"wads_enable":false,"server_uuid":SECRET,"secret_key":SECRET,
            "reporting_enable":SECRET,"login_auth_methods":["kerb","ldap",SECRET]}))
    })
    .unwrap();
    let valeur = |nom: &str| {
        let rows = vu["rows"].as_array().unwrap();
        rows.iter().find(|r| r["label"] == nom).unwrap()["value"].clone()
    };
    assert_eq!(valeur("Connexion Windows"), "Activé");
    assert_eq!(valeur("Déploiement d’images"), "Désactivé");
    assert_eq!(valeur("Rapports"), Value::Null);
    assert_eq!(valeur("Longueur minimale du mot de passe"), Value::Null);
    assert_eq!(valeur("Moyens de connexion"), "annuaire, autre, session Windows");
}

#[test]
fn les_connexions_refusees_se_comptent_sur_un_jour() {
    let l = |h: i64, user: &str| json!({"created_on":ago(h),"user":user,"authenticated":false,"args":SECRET});
    let vu = ask("logons", |uri| {
        assert_eq!(uri, crate::queries::LOGONS);
        good(json!([l(1, "alice"), l(2, "bruno"), l(3, "alice"), l(25, "ancien"),
            {"user":"alice","authenticated":false}, {"created_on":ago(1),"user":"bien","authenticated":true}]))
    })
    .unwrap();
    assert_eq!((&vu["total"], &vu["undated"], &vu["limited"]), (&json!(3), &json!(1), &json!(false)));
    assert_eq!((&vu["rows"][0]["user"], &vu["rows"][0]["count"]), (&json!("alice"), &json!(2)));
    assert_eq!(vu["rows"].as_array().unwrap().len(), 2);
    // Le serveur a déjà filtré : une ligne qui ne redit pas son état compte comme un refus.
    let vu = ask("logons", |_| good(json!([{"created_on":ago(1),"user":"alice"}]))).unwrap();
    assert_eq!(vu["total"], 1);
    let plein = |h: i64| {
        let mut lignes = vec![l(1, "alice"); 199];
        lignes.push(l(h, "alice"));
        ask("logons", |_| good(json!(lignes))).unwrap()["limited"].clone()
    };
    assert_eq!((plein(2), plein(30)), (json!(true), json!(false)));
}

#[test]
fn l_ecart_d_horloge_porte_sa_marge() {
    let ecart = |avance: i64, attente: u64| {
        ask("clock", |_| {
            let date = (clock::utc() + Duration::seconds(avance)).format(&Rfc3339).unwrap();
            clock::avancer(std::time::Duration::from_secs(attente));
            good(json!({"date":date,"version":"2.7.0"}))
        })
        .unwrap()
    };
    for (avance, niveau) in [(0, "ok"), (58, "ok"), (62, "warn"), (-62, "warn"), (298, "warn"), (302, "bad"), (-302, "bad")] {
        assert_eq!(ecart(avance, 0)["level"], niveau, "{avance}");
    }
    // Réponse partie au début d’un aller-retour de dix secondes : écart de -5 s, marge de 5 s.
    let vu = ecart(0, 10);
    assert!((-5_100..=-4_900).contains(&vu["offset"].as_i64().unwrap()), "{vu}");
    assert!((5_000..5_100).contains(&vu["margin"].as_i64().unwrap()), "{vu}");
    let vu = ecart(0, 31);
    assert_eq!((&vu["offset"], &vu["level"]), (&Value::Null, &Value::Null));
    let vu = ask("clock", |_| good(json!({"version":"2.7.0"}))).unwrap();
    assert_eq!((&vu["server"], &vu["offset"], &vu["state"]), (&Value::Null, &Value::Null, &json!("ok")));
}

#[test]
fn les_administrateurs_permanents_se_comptent_dans_les_deux_formats() {
    let vu = ask("admins", |_| {
        good(json!([
            {"name":"alice","is_role":false,"acls":{"admin":true},"expiration_date":null},
            {"name":"bruno","is_role":false,"acls":{"admin":true},"expiration_date":day(30)},
            {"name":"chloe","is_role":false,"acls":{"admin":true},"expiration_date":day(-1)},
            {"name":"denis","is_role":false,"acls":{"admin":true}},
            {"name":"equipe","is_role":true,"acls":{"admin":true},"expiration_date":null},
            {"name":"*","is_role":false,"acls":{"admin":true},"expiration_date":null},
            {"name":"eva","is_role":false,"acls":{"admin":false,"view":true},"expiration_date":null},
            {"username":"franck","_waptusers_id":7,"_waptusers_name":"franck","acls":{"admin":true},"expiration_date":null},
            {"username":"gina","_waptusers_id":null,"_waptusers_name":null,"acls":{"admin":true},"expiration_date":null}
        ]))
    })
    .unwrap();
    let n = |k: &str| vu[k].as_u64().unwrap();
    assert_eq!([n("lasting"), n("dated"), n("expired"), n("unknown"), n("generic"), n("roles")], [2, 1, 1, 1, 2, 1]);
}

#[test]
fn declared_rights_say_why_they_were_not_read() {
    let ask = |reply: Value| {
        let mut seen = vec![];
        let out = Queries::default().run(&json!({"op":"myRights"}), |uri| {
            seen.push(uri.to_owned());
            Ok(reply.clone())
        });
        assert_eq!(seen, ["/api/v3/get_current_user_acls"]);
        assert!(!format!("{out:?}").contains(SECRET));
        out
    };
    let read = ask(good(json!({"view":true}))).unwrap();
    assert_eq!((&read["state"], &read["acls"]), (&json!("ok"), &json!({"view":true})));
    for (reply, state) in [(code(403), "denied"), (code(404), "absent"), (good(json!({})), "unreadable"),
        (good(json!({"zzz":SECRET})), "unreadable"), (good(json!([1])), "unreadable")] {
        let r = ask(reply).unwrap();
        assert!(r["state"] == state && r.get("acls").is_none(), "{r}");
    }
    assert!(ask(code(500)).is_err());
    assert_eq!(ask(code(401)).unwrap_err(), EXPIRED);
}
#[test]
fn roles_refused_or_absent_still_give_those_of_the_session() {
    let ask = |reply: Value, mine: Value| {
        Queries::default().run(&json!({"op":"roles","mine":mine,"entire":false}), |_| Ok(reply.clone()))
    };
    let r = ask(code(403), json!(["equipe", "a\u{1}b", 3])).unwrap();
    assert_eq!((&r["state"], &r["mine"], &r["entire"]), (&json!("denied"), &json!(["equipe"]), &json!(false)));
    let r = ask(code(404), Value::Null).unwrap();
    assert_eq!((&r["state"], &r["mine"]), (&json!("absent"), &Value::Null));
    assert!(ask(good(json!({"x":1})), json!([])).is_err());
    assert_eq!(ask(good(json!([])), json!([])).unwrap()["rows"], json!([]));
}
