//! Codes simulés sur 127.0.0.1. Chaque cause passe par le vrai transport, pour
//! qu’un message ou un contrôle modifié fasse échouer l’essai correspondant.
use super::cause::{self, Cause};
use super::recette::{reply, Cert, Recette};
use super::*;

fn password(server: Recette) -> (String, Cause, Vec<String>) {
    let task = json!({"server":server.origin,"user":"pilote","password":"essai-fictif"});
    let profile = format!("wapt_server={}\n\0{}", server.origin, server.pem);
    cause::forget();
    let error = Client::login(&task, profile.as_bytes()).err().unwrap();
    let why = cause::opening(&error, false);
    (error, why, server.requests())
}

#[test]
fn chaque_code_http_de_la_connexion_donne_sa_cause() {
    for (status, headers, body, code, wait) in [
        (401, "", r#"{"success":false,"msg":"Missing TOTP"}"#, "otp", None),
        (401, "", r#"{"success":false}"#, "password", None),
        (403, "", "{}", "denied", None),
        (404, "", "", "address", None),
        (302, "Location: https://ailleurs.exemple.invalid/\r\n", "", "address", None),
        (429, "Retry-After: 30\r\n", "", "limited", Some(30)),
        (429, "", "", "limited", None),
        (503, "Retry-After: 15\r\n", "", "server", Some(15)),
        (500, "", "", "server", None),
        (418, "", "", "server", None),
        // Réponses 200 sans session exploitable.
        (200, "", r#"{"success":false,"result":null}"#, "session", None),
        (200, "", r#"{"success":true,"result":{}}"#, "session", None),
    ] {
        let (error, why, requests) = password(Recette::new(vec![reply(status, headers, body)]));
        assert_eq!((why.code, why.wait), (code, wait), "{status} · {error}");
        // Un refus n’est jamais rejoué, et une redirection n’est pas suivie.
        assert_eq!(requests.len(), 1, "{status} · {requests:?}");
        assert!(requests[0].starts_with("POST /api/v3/login "), "{status}");
        // Lue une fois : un refus suivant ne reprend pas cette cause.
        assert_eq!(cause::opening("", false), Cause::default());
    }
}

#[test]
fn le_certificat_refuse_dit_pourquoi() {
    for (kind, issue) in [
        (Cert::OtherName, "name"),
        (Cert::Expired, "date"),
        (Cert::Future, "date"),
    ] {
        let (error, why, requests) = password(Recette::with(kind, vec![reply(200, "", "{}")]));
        assert_eq!((why.code, why.issue), ("tls", issue), "{error}");
        // Le mot de passe ne part pas vers un serveur dont le certificat est refusé.
        assert!(requests.iter().all(|r| r == "refus TLS"), "{requests:?}");
    }
    // Certificat de confiance d’un autre serveur, puis du même serveur avant
    // le renouvellement de sa clef.
    for other in [Cert::OtherName, Cert::Valid] {
        let other = Recette::with(other, vec![]);
        let mut server = Recette::new(vec![reply(200, "", "{}")]);
        server.pem.clone_from(&other.pem);
        let (error, why, requests) = password(server);
        assert_eq!((why.code, why.issue), ("tls", "issuer"), "{error}");
        assert!(requests.iter().all(|r| r == "refus TLS"), "{requests:?}");
        assert!(other.requests().is_empty());
    }
}

#[test]
fn un_serveur_injoignable_n_est_ni_un_mot_de_passe_ni_un_certificat() {
    // Port libéré avant la demande : personne n’écoute.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("https://{}", closed.local_addr().unwrap());
    drop(closed);
    let pem = Recette::new(vec![]).pem;
    let task = json!({"server":origin,"user":"pilote","password":"essai-fictif"});
    cause::forget();
    let error = Client::login(&task, format!("wapt_server={origin}\n\0{pem}").as_bytes())
        .err()
        .unwrap();
    assert_eq!(cause::opening(&error, false), Cause::of("network"), "{error}");
    for (err, code) in [
        (ureq::Error::HostNotFound, "dns"),
        (ureq::Error::Timeout(ureq::Timeout::Connect), "timeout"),
        (ureq::Error::ConnectionFailed, "network"),
        (ureq::Error::Tls("fictif"), "tls"),
    ] {
        assert_eq!(cause::fault(&err), (code, ""));
    }
}

#[test]
fn les_refus_kerberos_gardent_leur_cause() {
    let sso = |replies: Vec<String>| {
        let server = Recette::new(replies);
        let task = json!({"sso":true,"user":"PILOTE","server":server.origin});
        let profile = format!("wapt_server={}\n\0{}", server.origin, server.pem);
        cause::forget();
        // Même suite que `kerberos` sous Windows, sans ticket réel.
        let error = Client::open(&task, profile.as_bytes(), |agent, origin, _, body| {
            let (reply, challenge) = negotiate(agent, origin, body, "ZmljdGlm", 0)?;
            assert!(matches!(challenge, Challenge::Rejected));
            Ok((reply, Login::Rejected))
        })
        .err()
        .unwrap();
        // Le serveur a répondu à ce ticket : son refus n’est pas un silence.
        assert!(!cause::unsent());
        (cause::opening(&error, true), error, server.requests().len())
    };
    for (status, headers, body, code, wait) in [
        (401, "", "{}", "kerberos", None),
        (401, "", r#"{"msg":"Missing TOTP"}"#, "otp", None),
        (404, "", "", "kerberos", None),
        (431, "", "", "kerberos", None),
        (403, "", "", "denied", None),
        (429, "Retry-After: 12\r\n", "", "limited", Some(12)),
        (502, "", "", "server", None),
    ] {
        let (why, error, count) = sso(vec![reply(status, headers, body)]);
        assert_eq!((why.code, why.wait), (code, wait), "{status} · {error}");
        assert_eq!(count, 1, "{status}");
    }
    // Aucun ticket : rien ne part, la cause reste Kerberos.
    cause::forget();
    let server = Recette::new(vec![]);
    let task = json!({"sso":true,"user":"pilote","server":server.origin});
    let profile = format!("wapt_server={}\n\0{}", server.origin, server.pem);
    let error = Client::open(&task, profile.as_bytes(), |_, _, _, _| {
        Err("Windows refuse le ticket.".into())
    })
    .err()
    .unwrap();
    assert!(cause::unsent());
    assert_eq!(cause::opening(&error, true), Cause::of("kerberos"));
    assert!(server.requests().is_empty());
}

#[test]
fn un_refus_apres_la_connexion_vise_la_session() {
    let login = r#"{"success":true,"result":{"auth_result":{"user":"pilote","auth_method":"passwd"},"version":"2.7.0.19718","edition":"enterprise"}}"#;
    for (status, code) in [(401, "session"), (500, "server")] {
        let server = Recette::new(vec![
            reply(200, "Set-Cookie: session=fictif; Secure\r\n", login),
            reply(status, "", ""),
            reply(200, "", "{}"),
        ]);
        let task = json!({"server":server.origin,"user":"pilote","password":"essai-fictif"});
        let profile = format!("wapt_server={}\n\0{}", server.origin, server.pem);
        cause::forget();
        let client = Client::login(&task, profile.as_bytes()).ok().unwrap();
        let error = client.raw("/api/v1/hosts?limit=1", None).err().unwrap();
        // Comme en production : la session est fermée avant de lire la cause. La
        // déconnexion est aussi une demande, mais elle n’explique pas le refus.
        drop(client);
        assert_eq!(cause::opening(&error, false), Cause::of(code), "{error}");
        server.requests();
    }
}

#[test]
fn l_attente_vient_du_serveur_et_reste_bornee() {
    let wait = |headers: &str| {
        password(Recette::new(vec![reply(429, headers, "")])).1.wait
    };
    for (headers, expected) in [
        ("Retry-After: 1\r\n", Some(1)),
        ("Retry-After: 3600\r\n", Some(3600)),
        // Date HTTP comparée à l’heure du serveur, pas à celle du poste.
        ("Date: Thu, 31 Dec 2026 23:59:00 GMT\r\nRetry-After: Fri, 01 Jan 2027 00:00:30 GMT\r\n", Some(90)),
        ("Date: Thu, 31 Dec 2026 23:59:00 GMT\r\nRetry-After: Thu, 31 Dec 2026 23:58:00 GMT\r\n", None),
        ("Retry-After: 0\r\n", None),
        ("Retry-After: -5\r\n", None),
        ("Retry-After: 3601\r\n", None),
        ("Retry-After: 99999999999999999999\r\n", None),
        ("Retry-After: bientôt\r\n", None),
        ("Retry-After:\r\n", None),
    ] {
        assert_eq!(wait(headers), expected, "{headers}");
    }
}

#[test]
fn chaque_fil_garde_ses_propres_refus() {
    let server = Recette::new(vec![reply(429, "Retry-After: 9\r\n", "")]);
    let task = json!({"server":server.origin,"user":"pilote","password":"essai-fictif"});
    let profile = format!("wapt_server={}\n\0{}", server.origin, server.pem);
    let (refused, seen) = std::sync::mpsc::channel();
    let (read, turn) = std::sync::mpsc::channel::<()>();
    cause::forget();
    let other = std::thread::spawn(move || {
        cause::forget();
        let error = Client::login(&task, profile.as_bytes()).err().unwrap();
        refused.send(()).unwrap();
        turn.recv().unwrap();
        cause::opening(&error, false)
    });
    seen.recv().unwrap();
    // L’autre fil n’a pas encore lu son refus. Ce fil ne le reprend pas pour lui.
    let here = cause::opening("", false);
    read.send(()).unwrap();
    let there = other.join().unwrap();
    assert_eq!(here, Cause::default());
    assert_eq!((there.code, there.wait), ("limited", Some(9)));
    server.requests();
}

const PING: &str = r#"{"success":true,"msg":"","result":{"uuid":"essai-01","version":"2.7.0.19718","api_version":"v3"}}"#;

#[test]
fn le_test_de_lecture_n_ouvre_aucune_session() {
    let server = Recette::new(vec![reply(
        200,
        "Set-Cookie: session=anonyme; Secure\r\n",
        PING,
    )]);
    let data = reach(&server.origin, server.pem.as_bytes()).unwrap();
    assert_eq!(data["name"], "127.0.0.1");
    assert_eq!(data["status"], 200);
    assert_eq!(data["certificate"], "accepted");
    assert_eq!(data["version"], "2.7.0.19718");
    assert_eq!((&data["failed"], &data["cause"]), (&json!(false), &json!("")));
    let message = string(&data["message"]);
    assert!(message.contains("Aucune session n’est ouverte."), "{message}");
    assert!(!message.to_lowercase().contains("connecté"), "{message}");
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(requests[0].starts_with("GET /api/v3/ping?with_version=1 "));
    let sent = requests[0].to_ascii_lowercase();
    for secret in ["cookie:", "authorization:", "client_csr", "password"] {
        assert!(!sent.contains(secret), "{secret} · {sent}");
    }
}

#[test]
fn le_test_de_lecture_dit_ce_que_vaut_chaque_reponse() {
    for (status, headers, body, cause, version) in [
        // Un ping anonyme peut taire la version : rien n’est inventé.
        (200, "", r#"{"success":true,"result":{"uuid":"essai-01"}}"#, "", ""),
        (200, "", r#"{"success":true,"result":{"version":"<b>2.7</b>"}}"#, "", ""),
        (200, "", r#"{"success":false,"result":{"version":"2.7.0"}}"#, "address", ""),
        (200, "", "<html>Portail</html>", "address", ""),
        (301, "Location: https://ailleurs.exemple.invalid/\r\n", "", "address", ""),
        (401, "", "", "", ""),
        (403, "", "", "", ""),
        (404, "", "", "address", ""),
        (429, "Retry-After: 20\r\n", "", "limited", ""),
        (502, "", "", "server", ""),
    ] {
        let server = Recette::new(vec![reply(status, headers, body)]);
        let data = reach(&server.origin, server.pem.as_bytes()).unwrap();
        let title = format!("{status} {body} · {data}");
        assert_eq!(data["cause"], cause, "{title}");
        assert_eq!(data["version"], version, "{title}");
        assert_eq!(data["failed"], !cause.is_empty(), "{title}");
        // Le serveur a répondu : la poignée de main TLS a donc abouti.
        assert_eq!(data["certificate"], "accepted", "{title}");
        assert_eq!(data["status"], status, "{title}");
        assert_eq!(
            data["retryAfter"],
            if status == 429 { json!(20) } else { Value::Null },
            "{title}"
        );
        assert!(string(&data["message"]).ends_with("Aucune session n’est ouverte."));
        assert_eq!(server.requests().len(), 1, "{title}");
    }
}

#[test]
fn le_test_de_lecture_distingue_certificat_et_reseau() {
    for (kind, issue) in [
        (Cert::OtherName, "name"),
        (Cert::Expired, "date"),
        (Cert::Future, "date"),
    ] {
        let server = Recette::with(kind, vec![reply(200, "", PING)]);
        let data = reach(&server.origin, server.pem.as_bytes()).unwrap();
        assert_eq!((&data["cause"], &data["issue"]), (&json!("tls"), &json!(issue)));
        assert_eq!(data["certificate"], "refused");
        assert_eq!((&data["status"], &data["version"]), (&Value::Null, &json!("")));
        assert_eq!(data["failed"], true);
        server.requests();
    }
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("https://{}", closed.local_addr().unwrap());
    drop(closed);
    let data = reach(&origin, Recette::new(vec![]).pem.as_bytes()).unwrap();
    assert_eq!(data["cause"], "network");
    assert_eq!(data["certificate"], "unknown", "Certificat jamais présenté");
}
