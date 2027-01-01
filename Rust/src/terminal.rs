//! Frontale de lecture. Seul --sso ouvre le profil WAPT Windows.
//! Les requêtes reçues ne sont jamais passées à un interpréteur système.
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::process::ExitCode;
mod session;

const LIMIT: usize = 8192;
const USAGE: &str = "waptext-cli [--json | --csv] [--limit N] [--demo | --sso] commande [arguments…]
waptext-cli [--json | --csv] [--demo | --sso] --eval 'let champ = \"site\"; hosts.stats(champ);'
waptext-cli [--json | --csv] [--demo | --sso] --stdin
waptext-cli --demo --session   Lectures structurées sur un relevé fictif, une ligne JSON par appel.
waptext-cli [--json | --csv] [--sso] --check  Contrôler le client WAPT, le certificat et le serveur.
waptext-cli [--json | --csv] --config  Contrôler le fichier maître et les sites sans afficher leur contenu.
waptext-cli [--json | --csv] open poste|recherche|fiche …   Ouvrir dans WAPTEXT un lien copié.
waptext-cli [--json | --csv] --bench   Banc local sur 2 844 postes fictifs, sans accès au réseau.
Sans option de source, la console reste locale. --demo utilise 2 844 postes fictifs.
--sso lit le parc via la session Windows et le serveur configuré. Lecture seule.
--csv rend un tableau UTF-8 séparé par des points-virgules, avec toutes les fiches trouvées.
--limit fixe le nombre de fiches détaillées, 50 au départ, 20 000 au plus.
--stdin accepte une saisie UTF-8 de 8 192 octets maximum.
Codes de sortie, repris dans code avec --json
  0  réussite
  1  lecture de l’entrée ou écriture de la sortie impossible
  2  option ou syntaxe incorrecte
  3  serveur, certificat ou session refusés
  4  commande refusée ou sans réponse possible";
const TOO_LONG: &str = "Saisie trop longue. Maximum 8 192 octets.";
const BAD_UTF8: &str = "La commande doit être du texte UTF-8 valide.";
const MIX: &str = "Choisissez une seule saisie parmi commande, --eval et --stdin.";
const ROWS: usize = 20_000;
/// Un échec garde le même code d’une version à l’autre. `cause` vient du code HTTP
/// ou du transport, jamais d’un texte envoyé par le serveur.
#[derive(Debug, Default, PartialEq)]
struct Failure {
    code: u8,
    text: String,
    cause: String,
}
fn fail(code: u8, text: impl Into<String>) -> Failure {
    Failure {
        code,
        text: text.into(),
        cause: String::new(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sortie {
    Texte,
    Json,
    Csv,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Local,
    Demo,
    Sso,
}
#[derive(Debug)]
struct Request {
    source: Source,
    line: String,
    rows: usize,
}
fn usage(msg: &str) -> Failure {
    fail(2, msg)
}
fn options(args: &[String], reader: impl Read) -> Result<Request, Failure> {
    let mut source = Source::Local;
    let mut stdin = false;
    let mut eval = None;
    let mut rows = None;
    let (json, csv) = ["--json", "--csv"].map(|o| args.iter().any(|a| a == o)).into();
    if json && csv {
        return Err(usage("Choisissez une seule sortie, --json ou --csv."));
    }
    let mut words = vec![];
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--json" | "--csv" => (),
            "--limit" if rows.is_none() => {
                let n = args.next().and_then(|n| n.parse::<usize>().ok());
                rows = Some(
                    n.filter(|n| (1..=ROWS).contains(n))
                        .ok_or_else(|| usage("Nombre de fiches attendu après --limit, de 1 à 20000."))?,
                );
            }
            "--demo" | "--sso" => {
                if source != Source::Local {
                    return Err(usage("Choisissez une seule source, --demo ou --sso."));
                }
                source = if a == "--demo" {
                    Source::Demo
                } else {
                    Source::Sso
                };
            }
            "--stdin" if !stdin => stdin = true,
            "--eval" if eval.is_none() => {
                eval = Some(
                    args.next()
                        .ok_or_else(|| usage("Une expression est attendue après --eval."))?
                        .clone(),
                );
            }
            "--help" | "-h" => words.push("--help"),
            "--check" => words.push("--check"),
            "--config" => words.push("--config"),
            "--bench" => words.push("--bench"),
            _ if a.starts_with("--") || a == "-" => {
                return Err(usage("Option inconnue ou répétée. Consultez --help."))
            }
            _ => words.push(a.as_str()),
        }
    }
    if usize::from(stdin) + usize::from(eval.is_some()) + usize::from(!words.is_empty()) > 1 {
        return Err(usage(MIX));
    }
    let line = if stdin {
        let mut bytes = Vec::new();
        reader
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| fail(1, "Lecture de l’entrée impossible."))?;
        if bytes.len() > LIMIT {
            return Err(usage(TOO_LONG));
        }
        String::from_utf8(bytes).map_err(|_| usage(BAD_UTF8))?
    } else if let Some(line) = eval {
        line
    } else if words.is_empty() {
        if source == Source::Sso {
            return Err(usage("Indiquez une commande à lire avec --sso."));
        }
        "--help".into()
    } else if words.len() == 1 {
        words[0].to_owned()
    } else {
        // Chaque argument du processus conserve ses limites. Une virgule ou
        // un point-virgule dans une recherche ne crée pas un deuxième appel.
        if !words[0]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_'))
            || words[0].is_empty()
        {
            return Err(usage(
                "Nom de commande invalide. Utilisez --eval pour une expression.",
            ));
        }
        let mut line = words[0].to_owned();
        for arg in &words[1..] {
            if arg.len() > LIMIT {
                return Err(usage(TOO_LONG));
            }
            line.push_str(" \"");
            line.push_str(&arg.replace('\\', "\\\\").replace('"', "\\\""));
            line.push('"');
            if line.len() > LIMIT {
                return Err(usage(TOO_LONG));
            }
        }
        line
    };
    if line.len() > LIMIT {
        return Err(usage(TOO_LONG));
    }
    // Un tableau coupé sans le dire tromperait un script : --csv rend tout.
    let rows = rows.unwrap_or(if csv { ROWS } else { crate::commands::PREVIEW });
    Ok(Request { source, line, rows })
}

pub(crate) fn demo() -> Vec<Value> {
    (1..=2844).map(|i|{
        let site=["VA","AM","CE","NO"][((i-1)%4) as usize];
        let svc=format!("{:03}",100+i%17);
        let name=format!("P990001{site}{svc}{i:03}",i=(i-1)%999+1);
        json!({"uuid":format!("00000000-0000-4000-8000-{i:012}"),"name":name,
        "fqdn":format!("{name}.example.invalid"),"site":site,"businessSite":site,"serviceCode":svc,
        "siteOrigin":"Démonstration","siteIssue":"","ouSite":site,"ou":format!("OU={site},OU=SITES,DC=example,DC=invalid"),
        "reachable":i%3!=0,"status":if i%17==0{"ERROR"}else if i%7==0{"TO-UPGRADE"}else{"OK"},
        "audit":if i%19==0{"ERROR"}else{"OK"},"version":if i%8==0{"2.6.0"}else{"2.6.1"},
        "model":if i%3==0{"Station démo"}else{"Portable démo"},"os":"Windows 11 Pro",
        "contact":"2026-01-15T10:00:00","inventory":"2026-01-15T09:30:00",
        "user":format!("demo-{i:04}"),"ip":format!("192.0.2.{}",i%254+1)})
    }).collect()
}

fn run(req: &Request, hosts: &[Value], revision: u64, owner: Option<&Value>) -> Result<Value, Failure> {
    let l = crate::commands::Lecture {
        hosts,
        revision,
        owner,
        cli: true,
        rows: req.rows,
    };
    let disabled = if req.source == Source::Sso {
        crate::prefs::switched_off(&crate::prefs::appearance())
    } else {
        Value::Null
    };
    crate::commands::read(&req.line, &l, &|id| crate::prefs::cut(&disabled, id)).map_err(|msg| fail(4, msg))
}
#[cfg(windows)]
fn sso(req: &Request) -> Result<Value, Failure> {
    use std::sync::{atomic::AtomicU8, mpsc};
    let mut session = crate::admin::Session::default();
    let (tx, _rx) = mpsc::channel();
    let flag = AtomicU8::new(0);
    let mut request = |v: Value| -> Result<Value, Failure> {
        let raw = session.handle(v, std::path::Path::new("."), &tx, &flag);
        let mut reply: Value =
            serde_json::from_str(&raw).map_err(|_| fail(3, "Réponse WAPT illisible."))?;
        if reply["ok"] != true || reply["closed"] == true || !reply["data"]["error"].is_null() {
            return Err(Failure {
                code: 3,
                text: reply["error"]
                    .as_str()
                    .unwrap_or("Connexion SSO ou lecture du parc refusée.")
                    .into(),
                cause: crate::string(&reply["cause"]).into(),
            });
        }
        Ok(reply["data"].take())
    };
    let probe = request(json!({"action":"Api","op":"probe"}))?;
    if probe["ssoSupported"] != true
        || !probe["server"]
            .as_str()
            .is_some_and(|s| s.starts_with("https://"))
        || !probe["windowsUser"]
            .as_str()
            .is_some_and(|u| !u.trim().is_empty())
    {
        return Err(fail(3, "Serveur HTTPS ou identité Windows indisponible."));
    }
    request(
        json!({"action":"Api","op":"connect","sso":true,"server":probe["server"],"user":probe["windowsUser"]}),
    )?;
    let owner = session.identity().map_err(|s| fail(3, s))?;
    if owner["server"] != probe["server"] || session.revision == 0 {
        return Err(fail(3, "Le serveur ou la session a changé."));
    }
    run(req, &session.hosts, session.revision, Some(&owner))
}
#[cfg(not(windows))]
fn sso(_: &Request) -> Result<Value, Failure> {
    Err(fail(3, "La connexion SSO nécessite Windows. Utilisez --demo pour le parc fictif."))
}

// Mesures comparables sans SSO, journal, disque ni poste réel.
fn benchmark() -> Result<Value, Failure> {
    use std::time::Instant;
    let hosts = demo();
    let owner = json!({"server":"https://demo.example.invalid","user":"demo"});
    let mut measurements = vec![];
    let mut outputs = vec![];
    let request = |line: &str| Request {
        source: Source::Demo,
        line: line.into(),
        rows: crate::commands::PREVIEW,
    };
    for (name, line) in [
        (
            "Filtre cumulatif",
            r#"hosts.count("status","ERROR","site","VA");"#,
        ),
        ("Répartition des sites", "hosts.stats site"),
        ("Plan de vagues", "waves.plan 5 50 sites"),
    ] {
        let mut times = vec![];
        for i in 0..55 {
            let start = Instant::now();
            let data = run(&request(line), &hosts, 1, Some(&owner))?;
            let micros = start.elapsed().as_micros() as u64;
            let row = &data["outputs"][0];
            let valid = match name {
                "Filtre cumulatif" => row["count"] == 42,
                "Répartition des sites" => {
                    row["totalGroups"] == 4
                        && row["count"] == 2844
                        && row["groups"]
                            .as_array()
                            .is_some_and(|g| g.iter().all(|s| s["count"] == 711))
                }
                _ => {
                    row["offline"] == 948
                        && row["excluded"] == 0
                        && row["waves"].as_array().is_some_and(|w| {
                            w.len() == 39
                                && w[0]["size"] == 5
                                && w.iter()
                                    .map(|x| x["size"].as_u64().unwrap_or_default())
                                    .sum::<u64>()
                                    == 1896
                        })
                }
            };
            if !valid {
                return Err(fail(4, format!("Données inattendues pour {name}.")));
            }
            if i >= 5 {
                times.push(micros)
            }
        }
        times.sort_unstable();
        let median = (times[24] + times[25]) as f64 / 2.;
        let p95 = times[47];
        outputs.push(json!({"text":format!("{name} · médiane {:.3} ms · p95 {:.3} ms",median/1000.,p95 as f64/1000.)}));
        measurements.push(
            json!({"label":name,"command":line,"median_us":median,"p95_us":p95,"samples_us":times}),
        );
    }
    Ok(
        json!({"version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "debug":cfg!(debug_assertions),"rows":2844,"source":"demo","warmups":5,"runs":50,"measures":measurements,"outputs":outputs}),
    )
}

/// Contrôle avant une première lecture. Rien n’est enregistré et aucun compte n’est envoyé,
/// sauf si --sso demande d’ouvrir la session Windows.
fn check(req: &Request) -> Result<Value, Failure> {
    use crate::{deploy, http, profile};
    if req.source == Source::Demo {
        return Err(usage("--check contrôle le serveur configuré, sans --demo."));
    }
    let mut steps = vec![];
    match profile::exe().and_then(|exe| deploy::capabilities(&exe)) {
        Ok(c) if c["available"] == true => {
            steps.push(("client", "ok", format!("Version {}.", crate::string(&c["version"]))))
        }
        Ok(c) => steps.push(("client", "warn", crate::string(&c["reason"]).to_owned())),
        // Une lecture du parc se passe du client. Seul un déploiement en a besoin.
        Err(e) => steps.push(("client", "warn", format!("{e} Les lectures restent possibles."))),
    }
    let mut cause = String::new();
    match profile::reading() {
        Err(e) => steps.push(("profile", "fail", e)),
        Ok(p) if crate::string(&p["server"]).is_empty() => {
            steps.push(("profile", "fail", "Aucun serveur WAPT configuré.".into()))
        }
        Ok(p) => {
            steps.push(("profile", "ok", format!("{}.", crate::string(&p["source"]))));
            let own = crate::string(&p["certificate"]);
            match profile::trust(crate::string(&p["server"]), own).and_then(|(server, pem)| http::reach(&server, &pem)) {
                Err(e) => steps.push(("certificate", "fail", e)),
                Ok(seen) => {
                    let store = if own.is_empty() { "Magasin de Windows" } else { "Fichier du profil" };
                    let (state, said) = match crate::string(&seen["certificate"]) {
                        "accepted" => ("ok", "accepté"),
                        "refused" => ("fail", "refusé"),
                        _ => ("warn", "non contrôlé, le serveur n’a pas répondu"),
                    };
                    steps.push(("certificate", state, format!("{store}, certificat {said}.")));
                    let state = if seen["failed"] == true { "fail" } else { "ok" };
                    let version = Some(crate::string(&seen["version"])).filter(|v| !v.is_empty());
                    let version = version.map(|v| format!(" Version {v}.")).unwrap_or_default();
                    steps.push(("server", state, format!("{}{version} {} ms.", crate::string(&seen["message"]), seen["ms"])));
                    cause = crate::string(&seen["cause"]).into();
                }
            }
        }
    }
    if req.source == Source::Sso && steps.iter().all(|s| s.1 != "fail") {
        let asked = Request {
            source: Source::Sso,
            line: "hosts.count".into(),
            rows: 1,
        };
        match sso(&asked) {
            Ok(d) => steps.push(("session", "ok", format!("Session Windows ouverte, {} fiches lues.", d["outputs"][0]["count"]))),
            Err(e) => {
                cause = e.cause;
                steps.push(("session", "fail", e.text))
            }
        }
    }
    Ok(checked(steps, cause))
}
fn checked(steps: Vec<(&str, &str, String)>, cause: String) -> Value {
    let failed = steps.iter().any(|s| s.1 == "fail");
    let name = |step: &str| match step {
        "client" => "Client WAPT",
        "profile" => "Profil",
        "certificate" => "Certificat",
        "server" => "Serveur",
        _ => "Session",
    };
    let word = |state: &str| match state {
        "ok" => "bon",
        "warn" => "à vérifier",
        _ => "refusé",
    };
    let text = steps
        .iter()
        .map(|(step, state, detail)| format!("{:<12} {:<11} {detail}", name(step), word(state)))
        .collect::<Vec<_>>()
        .join("\n");
    let rows: Vec<_> = steps
        .iter()
        .map(|(step, state, detail)| json!({"step":step,"state":state,"detail":detail}))
        .collect();
    json!({"code":if failed {3} else {0},"cause":cause,"outputs":[{"name":"check","rows":rows,"text":text}]})
}
/// Seule commande qui ouvre la fenêtre. Le lien se vérifie ici, sa cible dans WAPTEXT,
/// avec la session et les droits de la personne qui l’ouvre.
fn window(args: &[String], source: Source) -> Result<Value, Failure> {
    if source != Source::Local {
        return Err(usage("open utilise la session de la fenêtre WAPTEXT. Retirez --demo ou --sso."));
    }
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let link = crate::lien::target(&words).map_err(|e| fail(2, e))?;
    launch(&link.to_string())?;
    Ok(json!({"commands":[],"outputs":[{"name":"open","kind":"text","text":"WAPTEXT s’ouvre et relit la cible du lien."}],"revision":0}))
}
#[cfg(windows)]
fn launch(link: &str) -> Result<(), Failure> {
    use std::process::{Command, Stdio};
    let program = std::env::current_exe()
        .ok()
        .map(|path| path.with_file_name("WAPTEXT.exe"))
        // Cargo pose aussi un waptext.exe à côté des essais. Aucun essai n’ouvre la fenêtre.
        .filter(|path| !cfg!(test) && path.is_file())
        .ok_or_else(|| fail(1, "WAPTEXT.exe est introuvable à côté de waptext-cli.exe."))?;
    // La fenêtre n’hérite pas des sorties, sinon l’appelant attendrait sa fermeture.
    Command::new(program)
        .arg("--open")
        .args(link.split(' '))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|_| fail(1, "WAPTEXT n’a pas pu s’ouvrir."))
}
#[cfg(not(windows))]
fn launch(_: &str) -> Result<(), Failure> {
    Err(fail(4, "WAPTEXT nécessite Windows x64 et Edge WebView2."))
}

fn execute(req: Request) -> Result<Value, Failure> {
    match req.line.as_str() {
        "--check" => return check(&req),
        "--config" => {
            if req.source != Source::Local {
                return Err(usage("--config se vérifie en local, sans --sso ni --demo."));
            }
            let seen = crate::commands::config().map_err(|e| fail(4, e))?;
            let mut data = seen["facts"].clone();
            data["outputs"] = json!([seen]);
            return Ok(data);
        }
        "--bench" => {
            if req.source != Source::Local {
                return Err(usage("--bench ne nécessite ni --sso ni --demo."));
            }
            return benchmark();
        }
        "--help" => return Ok(json!({"commands":[],"outputs":[{"text":USAGE}],"revision":0})),
        _ => (),
    }
    let calls = crate::command_lang::parse(&req.line).map_err(|e| fail(2, e))?;
    if let [call] = &calls[..] {
        if call.name.eq_ignore_ascii_case("open") {
            return window(&call.args, req.source);
        }
    }
    match req.source {
        Source::Local => run(&req, &[], 0, None),
        Source::Demo => run(
            &req,
            &demo(),
            1,
            Some(&json!({"server":"https://demo.example.invalid","user":"demo"})),
        ),
        Source::Sso => sso(&req),
    }
}
pub(crate) fn plain(s: &str) -> String {
    s.chars().filter(|c|matches!(c,'\n'|'\t') || (!c.is_control()&&!matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200b}'..='\u{200f}'|'\u{feff}'))).collect()
}
fn text(data: &Value) -> String {
    let lines: Vec<_> = data["outputs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["text"].as_str())
        .map(plain)
        .collect();
    lines.join("\n")
}
fn render(result: Result<Value, Failure>, sortie: Sortie) -> (u8, String) {
    let refused = |e: Failure, data: Value| {
        if sortie != Sortie::Json {
            return (e.code, plain(&e.text));
        }
        let mut out = json!({"ok":false,"data":data,"error":plain(&e.text),"code":e.code});
        if !e.cause.is_empty() {
            out["cause"] = json!(e.cause);
        }
        (e.code, out.to_string())
    };
    let mut data = match result {
        Ok(data) => data,
        Err(e) => return refused(e, Value::Null),
    };
    // Un contrôle terminé sur un refus garde ses étapes : elles disent quoi corriger.
    if let Some(code) = data["code"].as_u64().filter(|n| *n > 0) {
        let e = Failure {
            code: code as u8,
            text: text(&data),
            cause: crate::string(&data["cause"]).into(),
        };
        return refused(e, data["outputs"][0].take());
    }
    match sortie {
        Sortie::Json => (0, json!({"ok":true,"data":data,"error":null}).to_string()),
        Sortie::Texte => (0, text(&data)),
        Sortie::Csv => match crate::commands::sortie::csv(&data) {
            Ok(table) => (0, table),
            Err(e) => refused(usage(&e), Value::Null),
        },
    }
}
/// De la ligne reçue au texte rendu. Le reste du programme ne fait qu’écrire.
fn answer(raw: Vec<std::ffi::OsString>, reader: impl Read) -> (u8, String, Sortie) {
    let sortie = if raw.iter().any(|a| a == "--json") {
        Sortie::Json
    } else if raw.iter().any(|a| a == "--csv") {
        Sortie::Csv
    } else {
        Sortie::Texte
    };
    let result = raw
        .into_iter()
        .map(|a| a.into_string().map_err(|_| usage(BAD_UTF8)))
        .collect::<Result<Vec<_>, _>>()
        .and_then(|args| options(&args, reader))
        .and_then(execute);
    let (code, text) = render(result, sortie);
    (code, text, sortie)
}
pub fn run_cli() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 2 && args.iter().any(|a| a == "--demo") && args.iter().any(|a| a == "--session") {
        return ExitCode::from(session::run(&mut io::stdin().lock(), &mut io::stdout().lock()).unwrap_or(1));
    }
    let (code, text, sortie) = answer(args, io::stdin().lock());
    let sent = if code != 0 && sortie != Sortie::Json {
        writeln!(io::stderr().lock(), "{text}")
    } else {
        let end = if sortie == Sortie::Csv { "\r\n" } else { "\n" };
        write!(io::stdout().lock(), "{text}{end}")
    };
    ExitCode::from(if sent.is_err() { 1 } else { code })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(args: &[&str], bytes: &[u8]) -> Result<Request, Failure> {
        options(
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            bytes,
        )
    }
    #[test]
    fn arguments_preserve_spaces_without_injection() {
        let r = input(&["--json", "hosts.find", "ABC\"; clear(); \"démo"], &[]).unwrap();
        assert_eq!(r.source, Source::Local);
        let calls = crate::command_lang::parse(&r.line).unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].args, ["ABC\"; clear(); \"démo"]);
        let r = input(&["--demo", "hosts.stats", "site"], &[]).unwrap();
        assert_eq!(r.source, Source::Demo);
        assert_eq!(
            crate::command_lang::parse(&r.line).unwrap()[0].args,
            ["site"]
        );
    }
    #[test]
    fn no_server_or_credential_arguments() {
        for a in [
            &["--demo", "--sso"][..],
            &["--user", "x"],
            &["--password", "x"],
            &["--server", "https://example.invalid"],
            &["--sso"],
            &["--stdin", "help"],
            &["--eval", "help", "extra"],
            &["--eval"],
        ] {
            assert_eq!(input(a, &[]).unwrap_err().code, 2);
        }
    }
    #[test]
    fn stdin_is_bounded_and_utf8() {
        assert_eq!(input(&["--stdin"], b"help").unwrap().line, "help");
        assert!(input(&["--stdin"], &[b'a'; LIMIT]).is_ok());
        assert_eq!(input(&["--stdin"], &[b'a'; LIMIT + 1]).unwrap_err().code, 2);
        assert!(input(&["--stdin"], &[0xff]).is_err());
        let expr = "let col = \"site\"; hosts.stats(col);";
        assert_eq!(input(&["--demo", "--eval", expr], &[]).unwrap().line, expr);
    }
    #[test]
    fn safe_terminal_output_and_json_error() {
        let payload = json!({"outputs":[{"text":"A\u{1b}\r\u{9b}\u{202e}B"},{"text":"C\tD"}]});
        assert_eq!(
            render(Ok(payload.clone()), Sortie::Texte),
            (0, "AB\nC\tD".to_string())
        );
        let (code, s) = render(Ok(payload), Sortie::Json);
        assert_eq!(code, 0);
        assert!(!s.contains('\u{1b}'));
        assert_eq!(serde_json::from_str::<Value>(&s).unwrap()["ok"], true);
        let (code, s) = render(Err(fail(4, "Erreur")), Sortie::Json);
        assert_eq!(code, 4);
        assert_eq!(
            serde_json::from_str::<Value>(&s).unwrap(),
            json!({"ok":false,"error":"Erreur","data":null,"code":4})
        );
    }
    #[test]
    fn demo_contains_distinct_hosts() {
        let hosts = demo();
        assert_eq!(hosts.len(), 2844);
        for k in ["name", "uuid"] {
            let ids = hosts
                .iter()
                .map(|h| h[k].as_str().unwrap())
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(ids.len(), hosts.len());
        }
        for site in ["AM", "VA"] {
            assert!(hosts.iter().any(|h| h["businessSite"] == site))
        }
    }
    /// Ce que rend le programme pour une ligne tapée dans un script.
    fn call(args: &[&str]) -> (u8, String) {
        let (code, text, _) = answer(args.iter().map(Into::into).collect(), io::empty());
        (code, text)
    }
    fn json(args: &[&str]) -> (u8, Value) {
        let (code, text) = call(&[&["--json"], args].concat());
        (code, serde_json::from_str(&text).unwrap())
    }
    fn cells(line: &str) -> Vec<String> {
        let line = line.strip_prefix('"').unwrap().strip_suffix('"').unwrap();
        line.split("\";\"").map(str::to_owned).collect()
    }
    /// Un script s’appuie sur les colonnes : elles sont fixes, même quand un champ manque partout.
    #[test]
    fn chaque_lecture_rend_une_phrase_un_json_et_un_tableau() {
        const HOST: &str = "name fqdn uuid site ad origin issue ou service town place agent os model status audit online contact inventory";
        let host = |first: &str| format!("{first} {HOST}").trim().to_owned();
        const A: &str = "P990001VA101001";
        const B: &str = "P990001AM102002";
        let cases: Vec<(&[&str], String, usize)> = vec![
            (&["hosts.count", "site", "VA"], "count total".into(), 1),
            (&["hosts.find", "site", "VA"], host(""), 711),
            (&["hosts.show", A], "field value".into(), 16),
            (&["hosts.stats", "status"], "value count".into(), 3),
            (&["sites.list"], "value count".into(), 4),
            (&["sites.errors"], "site error upgrade total".into(), 4),
            (&["hosts.compare", A, B], "field left right state".into(), 19),
            (&["hosts.duplicates"], host("shared value"), 0),
            (&["hosts.silent", "30"], host("days"), 2844),
            (&["hosts.empty", "contact"], host(""), 0),
            (&["fields.empty"], "field missing total".into(), 19),
            (&["selection.audit"], "state count".into(), 5),
            (&["waves.plan", "5", "50", "sites"], "title size sites".into(), 39),
            (&["campaign.plan", "demo-agent,demo-outil", "5", "50", "sites"], "title size sites actions".into(), 39),
            (&["commands"], "command usage summary example".into(), 30),
            (&["inventory.count"], "count".into(), 1),
            (&["inventory.summary"], "state count".into(), 5),
            (&["workspace.sections"], "page".into(), 39),
            (&["help", "hosts.find"], "command usage summary example".into(), 1),
            (&["fields"], "field".into(), 19),
            (&["pages"], "page".into(), crate::TOOLS.len()),
            (&["list.convert", "PC-01 PC-02 PC-01"], "name".into(), 2),
            (&["whoami"], "text".into(), 1),
        ];
        for (args, columns, rows) in cases {
            let demo = [&["--demo"], args].concat();
            let (code, text) = call(&demo);
            assert!(code == 0 && !text.trim().is_empty(), "{args:?} {text}");
            let (code, reply) = json(&demo);
            assert_eq!((code, &reply["ok"], &reply["error"]), (0, &json!(true), &Value::Null), "{args:?}");
            let (code, table) = call(&[&["--csv"], &demo[..]].concat());
            assert_eq!(code, 0, "{args:?} {table}");
            let lines: Vec<_> = table.split("\r\n").collect();
            assert_eq!(cells(lines[0]).join(" "), columns, "{args:?}");
            assert_eq!(lines.len() - 1, rows, "{args:?}");
            let width = cells(lines[0]).len();
            assert!(lines.iter().all(|l| cells(l).len() == width), "{args:?}");
        }
    }
    #[test]
    fn limite_et_sorties_exclusives() {
        let count = |args: &[&str]| json(args).1["data"]["outputs"][0]["rows"].as_array().unwrap().len();
        let find = ["--demo", "hosts.find", "site", "VA"];
        assert_eq!(count(&find), 50);
        assert_eq!(count(&[&["--limit", "3"], &find[..]].concat()), 3);
        assert_eq!(count(&[&["--limit", "20000"], &find[..]].concat()), 711);
        let (_, seen) = call(&find);
        assert!(seen.contains("Aperçu de 50 fiches. Affinez ou ajoutez --limit."), "{seen}");
        let (_, whole) = call(&[&["--limit", "711"], &find[..]].concat());
        assert!(!whole.contains("Aperçu"));
        // Un tableau coupé à la demande garde ses colonnes.
        let (_, table) = call(&[&["--csv", "--limit", "2"], &find[..]].concat());
        assert_eq!(table.split("\r\n").count(), 3);
        for bad in [&["--limit"][..], &["--limit", "0"], &["--limit", "20001"], &["--limit", "x"], &["--limit", "2", "--limit", "3"]] {
            let (code, text) = call(&[bad, &find[..]].concat());
            // « --limit » seul avale l’option suivante : elle n’est pas un nombre.
            assert_eq!(code, 2, "{bad:?} {text}");
        }
        assert_eq!(call(&["--json", "--csv", "help"]).0, 2);
        let two = ["--csv", "--demo", "--eval", "hosts.count(); sites.list();"];
        let (code, text) = call(&two);
        assert_eq!((code, text.contains("Gardez une seule commande")), (2, true));
    }
    #[test]
    fn codes_de_sortie_stables() {
        for (args, code) in [
            (&["--demo", "hosts.count"][..], 0),
            (&["--demo", "hosts.find", "("], 0),
            (&["--demo", "--eval", "hosts.find("], 2),
            (&["--inconnu"], 2),
            (&["--demo", "--check"], 2),
            (&["--demo", "--config"], 2),
            (&["--demo", "inconnue"], 4),
            (&["--demo", "open", "Postes"], 2),
            (&["--demo", "hosts.empty", "issue"], 4),
            (&["--demo", "campaign.plan", "demo-agent=1.0", "5", "50", "sites"], 4),
            (&["hosts.count"], 4),
        ] {
            let (got, reply) = json(args);
            assert_eq!(got, code, "{args:?} {reply}");
            assert_eq!(reply["ok"], code == 0, "{args:?}");
            assert_eq!(reply["code"], if code == 0 { Value::Null } else { json!(code) }, "{args:?}");
        }
        assert_eq!(answer(vec!["--stdin".into()], &[0xff][..]).0, 2);
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("lecture"))
            }
        }
        assert_eq!(answer(vec!["--stdin".into()], Broken).0, 1);
    }
    /// Un contrôle refusé rend ses étapes : le script sait laquelle corriger.
    #[test]
    fn controle_refuse_garde_ses_etapes() {
        let steps = |state| vec![("client", "warn", "Client absent.".into()), ("server", state, "Délai dépassé.".into())];
        let (code, text) = render(Ok(checked(steps("ok"), String::new())), Sortie::Texte);
        assert_eq!((code, text.lines().count()), (0, 2));
        assert!(text.starts_with("Client WAPT  à vérifier  Client absent."), "{text}");
        let (code, text) = render(Ok(checked(steps("fail"), "timeout".into())), Sortie::Json);
        let reply: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((code, &reply["ok"], &reply["code"], &reply["cause"]), (3, &json!(false), &json!(3), &json!("timeout")));
        assert_eq!(reply["data"]["rows"][1], json!({"step":"server","state":"fail","detail":"Délai dépassé."}));
        let (code, table) = render(Ok(checked(steps("ok"), String::new())), Sortie::Csv);
        assert_eq!((code, table.lines().next()), (0, Some("\"step\";\"state\";\"detail\"")));
    }
    #[test]
    fn open_checks_the_link_before_the_window() {
        let code = |args: &[&str]| json(args).0;
        for args in [
            &["open", "poste"][..],
            &["open", "poste", "PC-01;calc"],
            &["open", "restart", "PC-01"],
            &["open", "System"],
            &["--demo", "open", "poste", "PC-01"],
            &["--sso", "open", "Postes"],
        ] {
            assert_eq!(code(args), 2, "{args:?}");
        }
        // Un lien juste s’arrête à cette dernière étape : pendant un essai, WAPTEXT.exe n’est pas cherché.
        let expected = if cfg!(windows) { 1 } else { 4 };
        assert_eq!(code(&["open", "poste", "PC-01"]), expected);
        assert_eq!(code(&["--eval", "open(\"poste\", \"PC-01\");"]), expected);
        // Placé après une autre commande, il reste refusé comme les autres navigations.
        assert_eq!(code(&["--eval", "version(); open(\"Postes\");"]), 4);
    }
    #[cfg(not(windows))]
    #[test]
    fn sso_requires_windows() {
        let opts = input(&["--sso", "hosts.count"], &[]).unwrap();
        assert_eq!(execute(opts).unwrap_err().code, 3);
    }
}
