//! Test Linux du client HTTPS natif, avec un serveur dédié lié à 127.0.0.1.
//! python3 + cryptography génèrent la PKI éphémère. Aucun profil de production.
#![cfg(target_os = "linux")]
use crate::{http::Client, permissions::Permissions};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};

struct Fixture {
    server: Child,
    reader: BufReader<ChildStdout>,
    info: Value,
}
impl Fixture {
    fn new(mode: &str) -> Self {
        let mut server = Command::new("python3")
            .args([
                "-I",
                "-B",
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/https.py"),
                mode,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 et cryptography nécessaires");
        let mut reader = BufReader::new(server.stdout.take().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let info = serde_json::from_str(&line).expect("Démarrage du serveur HTTPS local");
        Self {
            server,
            reader,
            info,
        }
    }
    fn login(&self, host: &str) -> Result<Client, String> {
        let origin = format!("https://{host}:{}", self.info["port"].as_u64().unwrap());
        let task = json!({"op":"connect","server":origin,"user":"pilote","password":"essai"});
        let profile = format!(
            "[global]\r\nwapt_server={origin}\r\nverify_cert=recette-ca.pem\r\n\0{}",
            self.info["ca"].as_str().unwrap()
        );
        Client::login(&task, profile.as_bytes())
    }
    fn events(mut self, expected: &[&str]) {
        drop(self.server.stdin.take());
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            json!(expected)
        );
        assert!(self.server.wait().unwrap().success());
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

#[test]
fn session_transport() {
    let fixture = Fixture::new("ok");
    {
        let mut client = fixture
            .login("localhost")
            .expect("Connexion TLS avec l’autorité de recette");
        assert!(client.mtls && client.writable);
        assert_eq!(client.user, "pilote");
        assert_eq!(client.rights["user_acls"]["admin"], true);
        let reply = client.raw("/api/v1/hosts?limit=2000", None).unwrap();
        assert_eq!(reply["http_status"], 200);
        assert_eq!(reply["content"]["result"][1999]["computer_name"], "PC-2000");
        // Le serveur a renouvelé le cookie. La lecture suivante et le POST doivent
        // utiliser cette nouvelle valeur avec le même certificat temporaire.
        let mut permissions = Permissions::default();
        let owner = client.user.clone();
        let mut call = |value| permissions.run(&value, &owner, |url, data| client.admin(url, data));
        let list = call(json!({"op":"PermissionsList"})).unwrap();
        assert_eq!(list["accounts"][0]["name"], "lise");
        let preview =
            call(json!({"op":"PermissionsPreview","id":42,"changes":{"run_report":true}})).unwrap();
        let result =
            call(json!({"op":"PermissionsApply","token":preview["token"],"answer":"lise"}))
                .unwrap();
        assert_eq!(result["accounts"][0]["rights"]["run_report"], "allow");
        assert_eq!(
            result["accounts"][0]["rights"]["edit_group_package"],
            "scope"
        );
        let redirect = client.raw("/api/v1/hosts?status=302", None).unwrap_err();
        assert!(redirect.contains("Redirection"), "{redirect}");
        for status in [403, 429] {
            let text = client
                .admin(&format!("/api/v1/hosts?status={status}"), None)
                .unwrap_err();
            assert!(text.contains(&status.to_string()) && !text.contains("MARQUEUR"));
        }
    }
    fixture.events(&[
        "login", "hosts", "acls", "acls", "post", "acls", "302", "403", "429", "logout",
    ]);
}

#[test]
fn refused_initial_and_expired() {
    let fixture = Fixture::new("ok");
    for first in [true, false] {
        let mut client = fixture.login("localhost").unwrap();
        if !first {
            client.raw("/api/v1/hosts?limit=2000", None).unwrap();
        }
        let text = client.raw("/api/v1/hosts?status=401", None).unwrap_err();
        assert!(client.closed && text.contains("401"));
        assert_eq!(text.contains("première lecture"), first);
        assert_eq!(text.contains("expirée"), !first);
        assert!(client.raw("/api/v1/hosts?limit=2000", None).is_err());
    }
    fixture.events(&["login", "401", "login", "hosts", "401"]);
}
#[test]
fn tls_and_login_fail_closed() {
    let fixture = Fixture::new("login401");
    // Certificat valable pour localhost uniquement.
    let tls = fixture
        .login("127.0.0.1")
        .err()
        .expect("SAN incorrect accepté");
    assert!(tls.contains("TLS"), "{tls}");
    let reason = fixture.login("localhost").err().expect("401 accepté");
    assert!(reason.contains("401") && !reason.contains("MARQUEUR") && !reason.contains("essai"));
    fixture.events(&["login"]);
}
#[test]
fn unknown_version_read_only() {
    let fixture = Fixture::new("newer");
    let mut client = fixture.login("localhost").unwrap();
    assert!(!client.writable);
    assert!(client.admin("/api/v3/users_acls", None).is_ok());
    assert!(client.admin("/api/v3/users_acls", Some(json!([]))).is_err());
    drop(client);
    fixture.events(&["login", "acls", "logout"]);
}

// Le test du contrôleur se déroule dans un sous-processus, avec son propre
// profil et son propre magasin de confiance. Seuls la CA publique et les
// fichiers de recette sont écrits, dans un répertoire privé jetable.
#[test]
fn controller() {
    use std::{
        env, fs,
        os::unix::fs::DirBuilderExt,
        path::{Path, PathBuf},
        sync::{
            atomic::{AtomicU8, Ordering},
            mpsc,
        },
        time::{SystemTime, UNIX_EPOCH},
    };
    const CHILD: &str = "WAPTEXT_CONTROLLER_FIXTURE";
    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let Ok(port) = env::var(CHILD) else {
        let fixture = Fixture::new("controller");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = env::temp_dir().join(format!("waptext-local-{}-{now}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
        let dir = Dir(tmp.canonicalize().unwrap());
        let ca = dir.0.join("ca-test.pem");
        fs::write(&ca, fixture.info["ca"].as_str().unwrap()).unwrap();
        let test = std::thread::current().name().unwrap().to_string();
        let result = Command::new(env::current_exe().unwrap())
            .args(["--exact", &test, "--nocapture"])
            .env_clear()
            .current_dir(&dir.0)
            .env("HOME", &dir.0)
            .env("LOCALAPPDATA", &dir.0)
            .env("SSL_CERT_FILE", ca)
            .env("LANG", "C.UTF-8")
            .env(CHILD, fixture.info["port"].as_u64().unwrap().to_string())
            .output()
            .unwrap();
        assert!(
            result.status.success() && dir.0.join("ok").is_file(),
            "Sous-processus du contrôleur WAPT en échec.\n{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        fixture.events(&[
            "login", "hosts", "acls", "hosts", "devices", "configs", "iso", "configs", "iso",
            "devices", "configs", "iso", "devices", "schedule", "devices", "devices", "configs",
            "iso", "devices", "devices", "cancel", "devices", "devices", "configs", "iso",
            "logout",
        ]);
        return;
    };
    let root = env::current_dir().unwrap();
    assert_eq!(Path::new(&env::var("LOCALAPPDATA").unwrap()), root);
    let origin = format!("https://localhost:{}", port.parse::<u16>().unwrap());
    crate::profile::save(&origin, "").unwrap();
    assert_eq!(super::init_info()["server"], origin);
    let mut session = super::Session::default();
    let mut request = |v: Value| {
        let flag = AtomicU8::new(0);
        let (sender, events) = mpsc::channel();
        let reply = session.handle(v, &root, &sender, &flag);
        assert_eq!(flag.load(Ordering::SeqCst), 0);
        for text in events.try_iter().chain(std::iter::once(reply.clone())) {
            for forbidden in [
                "BEGIN CERTIFICATE",
                "PRIVATE KEY",
                "MARQUEUR-INTERNE",
                "session=.fictive",
                "user_acls",
                "client_csr",
            ] {
                assert!(
                    !text.contains(forbidden),
                    "Métadonnée sensible communiquée à la page."
                )
            }
        }
        serde_json::from_str::<Value>(&reply).unwrap()
    };
    let probe = request(json!({"action":"Api","op":"probe"}));
    assert_eq!(probe["data"]["server"], origin, "{}", probe["error"]);
    let first = request(
        json!({"action":"Api","op":"connect","user":"pilote","password":"essai","server":origin}),
    );
    assert_eq!(first["ok"], true, "{}", first["error"]);
    assert_eq!(first["data"]["user"], "pilote");
    assert_eq!(first["data"]["mtls"], true);
    assert_eq!(first["data"]["writable"], true);
    assert_eq!(first["data"]["serverVersion"], "2.6.1");
    let hosts = first["data"]["hosts"].as_array().unwrap();
    assert_eq!(hosts.len(), 2000);
    assert_eq!(hosts[1999]["name"], "PC-2000");
    assert_eq!(hosts[0]["user"], "Équipe recette");
    assert_eq!(first["data"]["delta"]["states"]["OK"], 1999);
    let ids = hosts.iter().map(|h| h["uuid"].clone()).collect::<Vec<_>>();
    let wads = request(json!({"action":"Admin","op":"WadsPrepare","uuids":ids}));
    assert_eq!(wads["data"]["valid"], 2000, "{}", wads["error"]);
    let review = request(json!({"action":"Admin","op":"Acl","profile":"audit"}));
    assert_eq!(review["data"]["rows"][0]["status"], "Autorisé");
    let accounts = request(json!({"action":"Admin","op":"PermissionsList"}));
    assert_eq!(
        accounts["data"]["accounts"][0]["name"], "lise",
        "{}",
        accounts["error"]
    );
    let preview = request(
        json!({"action":"Admin","op":"PermissionsPreview","id":42,"changes":{"run_report":true}}),
    );
    assert_eq!(preview["ok"], true, "{}", preview["error"]);
    let fresh = request(json!({"action":"Api","op":"hosts"}));
    assert_eq!(
        fresh["data"]["delta"]["previous"], 2000,
        "{}",
        fresh["error"]
    );
    assert_eq!(fresh["data"]["delta"]["changed"], 0);
    // Le rafraîchissement doit invalider le jeton avant toute écriture.
    let old = request(
        json!({"action":"Admin","op":"PermissionsApply","token":preview["data"]["token"],"answer":"lise"}),
    );
    assert_eq!(old["ok"], false);
    assert_eq!(old["effect"], "none", "aucune écriture reçue par le serveur");
    // Corps et identifiants contrôlés par le serveur local. La consultation
    // suivant chaque envoi vérifie l'état réellement mémorisé par le serveur.
    let listing = json!({"action":"Admin","op":"ImagingList","uuids":ids});
    for (mode, count, state) in [("schedule", 0, "waiting"), ("cancel", 2000, "idle")] {
        let current = request(listing.clone());
        assert_eq!(current["ok"], true, "{}", current["error"]);
        assert_eq!(current["data"]["waiting"], count);
        assert_eq!(current["data"]["configs"][0]["id"], 7);
        assert_eq!(current["data"]["configs"][0]["iso"], "ISO recette 11");
        if mode == "schedule" {
            assert_eq!(current["data"]["total"], 1);
            assert_eq!(current["data"]["targets"][0]["state"], "idle");
            assert_eq!(current["data"]["targets"][1999]["state"], "new");
        } else {
            assert_eq!(current["data"]["total"], 2000);
            assert_eq!(current["data"]["targets"][1999]["state"], "waiting");
        }
        let mut prepare = json!({"action":"Admin","op":"ImagingPrepare","mode":mode,"uuids":ids});
        if mode == "schedule" {
            prepare["configId"] = json!(7)
        }
        let plan = request(prepare);
        assert_eq!(plan["ok"], true, "{}", plan["error"]);
        assert_eq!(plan["data"]["count"], 2000);
        assert_eq!(plan["data"]["mode"], mode);
        let approve = json!({"action":"Admin","op":"ImagingConfirm","uuids":ids,
            "answer":plan["data"]["answer"],"token":plan["data"]["token"]});
        let done = request(approve.clone());
        assert_eq!(done["ok"], true, "{}", done["error"]);
        assert_eq!(
            done["data"]["confirmed"], true,
            "{}",
            done["data"]["message"]
        );
        assert_eq!(done["data"]["last"]["verified"], 2000);
        let checked = done["data"]["targets"].as_array().unwrap();
        assert_eq!(checked.len(), 2000);
        assert!(checked
            .iter()
            .zip(&ids)
            .all(|(item, uid)| item["uuid"] == *uid
                && item["state"] == state
                && item["config"] == "Profil recette W11"));
        assert!(done.get("effect").is_none(), "réussite relue");
        let again = request(approve);
        assert_eq!(again["ok"], false, "Confirmation WADS réutilisable");
        assert_eq!(again["effect"], "none");
    }
    let after = request(listing);
    assert_eq!(after["data"]["total"], 2000);
    assert_eq!(after["data"]["waiting"], 0);
    assert_eq!(after["data"]["last"]["mode"], "cancel");
    assert_eq!(request(json!({"action":"ApiLogout"}))["ok"], true);
    assert_eq!(
        request(json!({"action":"Admin","op":"PermissionsList"}))["ok"],
        false
    );

    // Simuler une ligne étrangère dans le seul dossier de recette. Ni la
    // lecture ni l'export ne doivent reprendre ce texte hors schéma.
    use std::io::Write;
    let log_dir = root.join("DEMO00-WaptExternalTools/Journaux");
    let log_file = log_dir.join("WAPTEXT.log");
    let raw = fs::read_to_string(&log_file).unwrap();
    writeln!(
        fs::OpenOptions::new().append(true).open(&log_file).unwrap(),
        "MARQUEUR-INTERNE essai pilote session=.fictive"
    )
    .unwrap();
    let read = request(json!({"action":"Admin","op":"LogsRead"}));
    assert_eq!(read["ok"], true, "{}", read["error"]);
    assert_eq!(read["data"]["path"], json!(log_file));
    let journal = read["data"]["text"].as_str().unwrap();
    for phase in ["inventory", "acl_read", "wads_read", "wads_write"] {
        assert!(
            journal
                .lines()
                .any(|line| line.contains(phase) && line.ends_with("code 200")),
            "HTTP 200 absent du diagnostic pour {phase}"
        );
    }
    assert_eq!(
        journal
            .lines()
            .filter(|l| l.contains("wads_write") && l.ends_with("code 200"))
            .count(),
        2
    );
    let export = request(json!({"action":"Admin","op":"LogsExport"}));
    assert_eq!(export["ok"], true, "{}", export["error"]);
    let path = Path::new(export["data"]["path"].as_str().unwrap());
    assert_eq!(path.parent(), Some(log_dir.as_path()));
    assert_eq!(path.extension().unwrap(), "txt");
    let report = fs::read_to_string(path).unwrap();
    let (version, content) = report.split_once("\r\n").unwrap();
    assert!(version.starts_with("WAPTEXT 3.5-24 |"));
    assert_eq!(content, journal);
    for marker in [
        "MARQUEUR-INTERNE",
        "https://",
        "localhost",
        "pilote",
        "essai",
        "lise",
        "session=.fictive",
        "BEGIN CERTIFICATE",
        "PRIVATE KEY",
        "client_csr",
        "PC-0001",
        "Équipe recette",
        "Profil recette W11",
        "ISO recette 11",
        "02:00:11:22",
        ids[0].as_str().unwrap(),
    ] {
        assert!(
            !report.contains(marker) && !raw.contains(marker),
            "Donnée interne dans les journaux"
        );
    }
    fs::write(root.join("ok"), "ok").unwrap();
}
