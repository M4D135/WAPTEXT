//! Recette HTTPS locale. Seul le ticket SSPI est simulé. Le certificat du
//! serveur de test et sa clé éphémère ne quittent jamais la mémoire.
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

#[test]
fn no_spnego_downgrade_on_invalid_or_incomplete_reply() {
    let mut headers = HeaderMap::new();
    assert!(matches!(
        sso::challenge(&headers, 200, 0),
        Ok(Challenge::CheckSession)
    ));
    assert!(sso::challenge(&headers, 200, 1).is_err());
    for code in [201, 302, 401, 403, 404, 500] {
        assert!(matches!(
            sso::challenge(&headers, code, 0),
            Ok(Challenge::Rejected)
        ));
    }
    for value in [
        "",
        "Basic",
        "Negotiate",
        "Negotiate invalid!",
        "Negotiate YQ== extra",
        "Negotiate YQ==, Negotiate YQ==",
    ] {
        headers.insert("www-authenticate", value.parse().unwrap());
        assert!(sso::challenge(&headers, 200, 0).is_err());
    }
    headers.insert(
        "www-authenticate",
        "Basic realm=\"test\", nEgOtIaTe YQ==".parse().unwrap(),
    );
    assert!(matches!(sso::challenge(&headers, 200, 0), Ok(Challenge::Token(b)) if *b == b"a"));
    headers.append("www-authenticate", "Negotiate Yg==".parse().unwrap());
    assert!(sso::challenge(&headers, 200, 0).is_err());
}

fn serve(listener: TcpListener, tls: rustls::ServerConfig, responses: Vec<Value>) {
    let config = std::sync::Arc::new(tls);
    let paths = [
        "POST /api/v3/login_kerberos ",
        "GET /api/v3/ping?with_version=1 ",
        "GET /api/v3/user_infos ",
    ];
    for (i, body) in responses.into_iter().enumerate() {
        let until = Instant::now() + Duration::from_secs(8);
        let socket = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                _ => panic!("Requête de session manquante"),
            }
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let conn = rustls::ServerConnection::new(config.clone()).unwrap();
        let mut io = rustls::StreamOwned::new(conn, socket);
        let mut reader = BufReader::new(&mut io);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.starts_with(paths[i]));
        let mut headers = HeaderMap::new();
        loop {
            line.clear();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            let (k, v) = line.split_once(':').unwrap();
            headers.insert(
                ureq::http::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                v.trim().parse().unwrap(),
            );
        }
        if i == 0 {
            assert_eq!(headers["authorization"], "Negotiate ZmljdGlm");
            assert!(!headers.contains_key("cookie"));
            let mut payload = vec![0; headers["content-length"].to_str().unwrap().parse().unwrap()];
            reader.read_exact(&mut payload).unwrap();
            let request: Value = serde_json::from_slice(&payload).unwrap();
            assert_eq!(request["password"], "");
            assert_eq!(request["user"], "pilote");
            assert_eq!(request["get_token"], false);
        } else {
            assert!(!headers.contains_key("authorization"));
            assert_eq!(headers["cookie"], format!("session=fictive{i}"));
        }
        let data = json!({"success": true, "result":body}).to_string();
        write!(io, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: session=fictive{}; HttpOnly; Secure\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", i+1, data.len(), data).unwrap();
        io.flush().unwrap();
    }
}

fn connect(replies: Vec<Value>) -> Result<Client> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let origin = format!("https://{}", listener.local_addr().unwrap());
    let key = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec!["127.0.0.1".into()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let config = rustls::ServerConfig::builder_with_provider(
        rustls::crypto::aws_lc_rs::default_provider().into(),
    )
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(
        vec![cert.der().clone()],
        rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
    )
    .unwrap();
    let server = std::thread::spawn(move || serve(listener, config, replies));
    let task = json!({"sso":true, "user":"PILOTE", "server":origin});
    let profile = format!("wapt_server={origin}\n\0{}", cert.pem());
    let result = Client::open(&task, profile.as_bytes(), |agent, origin, _, body| {
        let (reply, challenge) = negotiate(agent, origin, body, "ZmljdGlm", 0)?;
        assert!(matches!(challenge, Challenge::CheckSession));
        Ok((reply, Login::NativeSession))
    });
    server.join().unwrap();
    result
}

fn native() -> Vec<Value> {
    let auth = json!({"auth_method":"kerb", "user":"pilote@example.test","auth_date":"2026-01-02T03:04:05+00:00"});
    vec![
        json!({"edition":"enterprise","version":"2.7.0.19718","server_uuid":"test-01","auth_result":auth}),
        json!({"version":"2.7.0.19718","full_version":"2.7.0.19718-49874e91","uuid":"test-01"}),
        auth,
    ]
}

#[test]
fn kerberos_native_session_confirmed_before_inventory() {
    let mut c = connect(native()).unwrap();
    c.closed = true;
    assert_eq!(c.method, "kerb");
    assert_eq!(c.user, "pilote@example.test");
    assert!(c.first && !c.writable);
    assert_eq!(c.cookie.as_str(), "session=fictive3");
    assert!(!allowed("/api/v3/user_infos", false));
}

#[test]
fn kerberos_rejects_unconfirmed_login_without_querying_inventory() {
    for version in ["2.6.1", "2.7.0.1", "2.7.0.19718.invalid", "2.8.0", ""] {
        let mut replies = native();
        replies[0]["version"] = json!(version);
        replies.truncate(1);
        assert!(connect(replies).is_err());
    }
    for (key, value) in [
        ("auth_method", "ldap"),
        ("user", "autre"),
        ("auth_date", ""),
    ] {
        let mut replies = native();
        replies[0]["auth_result"][key] = json!(value);
        replies.truncate(1);
        assert!(connect(replies).is_err());
    }
}

#[test]
fn kerberos_rejects_anonymous_ping_or_changed_session() {
    for key in ["version", "uuid"] {
        let mut replies = native();
        replies[1][key] = Value::Null;
        replies.truncate(2);
        assert!(connect(replies).is_err());
    }
    for (key, value) in [
        ("auth_method", "passwd"),
        ("user", "pilote@other.test"),
        ("auth_date", "autre"),
    ] {
        let mut replies = native();
        replies[2][key] = json!(value);
        assert!(connect(replies).is_err());
    }
}
