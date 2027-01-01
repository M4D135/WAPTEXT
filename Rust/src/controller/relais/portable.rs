//! Essai dédié à la copie DEV, sans changer l’application ou sa distribution.
//! L’unique serveur de test ne vit que sur la boucle locale du processus.
use crate::http::recette::{reply, Recette};
use serde_json::{json, Value};

fn parc() -> Recette {
    let account = json!({
        "auth_result":{"user":"pilote","auth_method":"passwd"},
        "version":"2.7.0.19718","edition":"enterprise","user_acls":{"view":true}
    });
    let rows = ["OK", "ERROR", "TO-UPGRADE", "OK"]
        .iter()
        .enumerate()
        .map(|(i, etat)| {
            json!({
                "computer_name":format!("PC-ESSAI-{i}"),
                "computer_fqdn":format!("pc-essai-{i}.example.invalid"),
                "uuid":format!("00000000-0000-4000-8000-{i:012}"),
                "host_status":etat, "connected_users":[if i < 2 {r"PARC\essai"} else {r"AUTRE\essai"}]
            })
        })
        .collect::<Vec<_>>();
    let ok = |value: Value, headers: &str| {
        reply(
            200,
            headers,
            &json!({"success":true,"result":value}).to_string(),
        )
    };
    Recette::new(vec![
        ok(account, "Set-Cookie: session=fictif; Secure\r\n"),
        ok(json!(rows), ""),
        ok(json!({}), ""),
    ])
}

fn resultat(name: &str, value: &Value) {
    match name {
        "inventory.count" => assert_eq!(value, 4),
        "inventory.summary" => assert_eq!(
            value,
            &json!({"total":4,"ok":2,"error":1,"upgrade":1,"other":0})
        ),
        "workspace.sections" => {
            let allowed = value.as_array().unwrap();
            assert!(allowed.contains(&json!("Postes")) && allowed.contains(&json!("Console")));
            assert!(allowed
                .iter()
                .all(|v| crate::lectures::PAGES.contains(&v.as_str().unwrap())));
        }
        _ => panic!("Commande imprévue"),
    }
}

// Sur le Mac, contrôler aussi le profil et les réponses HTTP du banc avec
// le vrai client, puis vérifier que les trois lectures ne font aucun accès.
#[cfg(not(windows))]
#[test]
fn profil_et_trois_lectures() {
    use crate::{controller::Controller, Launch};
    use std::{path::Path, sync::atomic::AtomicU8};
    let Some(dir) = crate::master::dossier_portable(
        "controller::relais::portable::profil_et_trois_lectures",
        r#"{"format":"WAPTEXT-Master-2"}"#,
    ) else {
        return;
    };
    let srv = parc();
    let ca = dir.join("recette.pem");
    std::fs::write(&ca, &srv.pem).unwrap();
    std::env::set_var("SSL_CERT_FILE", &ca);
    crate::profile::save(&srv.origin, "").unwrap();
    let mut c = Controller::new(Path::new("."), Launch::default());
    c.started = true;
    let (writer, _events) = std::sync::mpsc::channel();
    let data = json!({"action":"Api","op":"connect","server":srv.origin,
                      "user":"pilote","password":"fictif"});
    let res = c.session.handle(data, &dir, &writer, &AtomicU8::new(0));
    let msg: Value = serde_json::from_str(&res).unwrap();
    assert!(msg["ok"] == true && c.session.identity().is_ok());
    let rev = c.session.revision;
    assert!(rev > 0);
    let mut s = super::Session::new(rev);
    for (i, (name, _)) in crate::lectures::COMMANDS.iter().enumerate() {
        let q = super::Call {
            v: 1,
            op: "call".into(),
            id: i as u64 + 1,
            revision: rev,
            name: name.to_string(),
            args: Default::default(),
        };
        let r = s.answer(&c, q).unwrap();
        resultat(name, &r["value"]);
    }
    crate::profile::save("https://autre.example.invalid", "").unwrap();
    assert!(c.session.identity().is_err());
    drop(c);
    let requests = srv.requests();
    assert!(requests.len() == 2 || requests.len() == 3);
    assert!(requests[0].starts_with("POST /api/v3/login "));
    assert!(requests[1].starts_with("GET /api/v1/hosts?"));
    if requests.len() == 3 {
        assert!(requests[2].contains("logout"));
    }
}

#[cfg(windows)]
mod bureau;
