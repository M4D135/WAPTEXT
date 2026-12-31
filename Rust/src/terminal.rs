//! Frontale de lecture. Seul --sso ouvre le profil WAPT Windows.
//! Les requêtes reçues ne sont jamais passées à un interpréteur système.
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::process::ExitCode;

const LIMIT: usize = 8192;
const USAGE: &str = "waptext-cli [--json] [--demo | --sso] commande [arguments…]
waptext-cli [--json] [--demo | --sso] --eval 'let champ = \"site\"; hosts.stats(champ);'
waptext-cli [--json] [--demo | --sso] --stdin
waptext-cli [--json] --config  Vérifier la configuration locale sans afficher son contenu.
waptext-cli [--json] open poste|recherche|fiche …   Ouvrir dans WAPTEXT un lien copié.
waptext-cli [--json] --bench   Banc local sur 2 844 postes fictifs, sans accès au réseau.
Sans option de source, la console reste locale. --demo utilise 2 844 postes fictifs.
--sso lit le parc via la session Windows et le serveur configuré. Lecture seule.
--stdin accepte une saisie UTF-8 de 8 192 octets maximum.
Codes de sortie  0 succès · 1 entrée/sortie · 2 syntaxe · 3 connexion · 4 commande.";
const TOO_LONG: &str = "Saisie trop longue. Maximum 8 192 octets.";
const BAD_UTF8: &str = "La commande doit être du texte UTF-8 valide.";
const MIX: &str = "Choisissez une seule saisie parmi commande, --eval et --stdin.";
type Failure = (u8, String);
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
}
fn usage(msg: &str) -> Failure {
    (2, msg.into())
}
fn options(args: &[String], reader: impl Read) -> Result<Request, Failure> {
    let mut source = Source::Local;
    let mut stdin = false;
    let mut eval = None;
    let mut words = vec![];
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--json" => (),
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
            .map_err(|_| (1, "Lecture de l’entrée impossible.".into()))?;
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
    Ok(Request { source, line })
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

fn run(
    line: &str,
    hosts: &[Value],
    revision: u64,
    owner: Option<&Value>,
) -> Result<Value, Failure> {
    crate::commands::run(line, hosts, revision, owner, true).map_err(|msg| (4, msg))
}
#[cfg(windows)]
fn sso(line: &str) -> Result<Value, Failure> {
    use std::sync::{atomic::AtomicU8, mpsc};
    let mut session = crate::admin::Session::default();
    let (tx, _rx) = mpsc::channel();
    let flag = AtomicU8::new(0);
    let mut request = |v: Value| -> Result<Value, Failure> {
        let raw = session.handle(v, std::path::Path::new("."), &tx, &flag);
        let mut reply: Value =
            serde_json::from_str(&raw).map_err(|_| (3, "Réponse WAPT illisible.".to_owned()))?;
        if reply["ok"] != true || reply["closed"] == true || !reply["data"]["error"].is_null() {
            return Err((
                3,
                reply["error"]
                    .as_str()
                    .unwrap_or("Connexion SSO ou lecture du parc refusée.")
                    .into(),
            ));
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
        return Err((3, "Serveur HTTPS ou identité Windows indisponible.".into()));
    }
    request(
        json!({"action":"Api","op":"connect","sso":true,"server":probe["server"],"user":probe["windowsUser"]}),
    )?;
    let owner = session.identity().map_err(|s| (3, s))?;
    if owner["server"] != probe["server"] || session.revision == 0 {
        return Err((3, "Le serveur ou la session a changé.".into()));
    }
    run(line, &session.hosts, session.revision, Some(&owner))
}

// Mesures comparables sans SSO, journal, disque ni poste réel.
fn benchmark() -> Result<Value, Failure> {
    use std::time::Instant;
    let hosts = demo();
    let owner = json!({"server":"https://demo.example.invalid","user":"demo"});
    let mut measurements = vec![];
    let mut outputs = vec![];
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
            let data = run(line, &hosts, 1, Some(&owner))?;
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
                return Err((4, format!("Données inattendues pour {name}.")));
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

/// Seule commande qui ouvre la fenêtre. Le lien se vérifie ici, sa cible dans WAPTEXT,
/// avec la session et les droits de la personne qui l’ouvre.
fn window(args: &[String], source: Source) -> Result<Value, Failure> {
    if source != Source::Local {
        return Err(usage("open utilise la session de la fenêtre WAPTEXT. Retirez --demo ou --sso."));
    }
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    let link = crate::lien::target(&words).map_err(|e| (2, e))?;
    launch(&link.to_string())?;
    Ok(json!({"commands":[],"outputs":[{"name":"open","kind":"text","text":"WAPTEXT s’ouvre et relit la cible du lien."}],"revision":0}))
}
#[cfg(windows)]
fn launch(link: &str) -> Result<(), Failure> {
    use std::process::{Command, Stdio};
    let program = std::env::current_exe()
        .ok()
        .map(|path| path.with_file_name("WAPTEXT.exe"))
        .filter(|path| path.is_file())
        .ok_or((1, "WAPTEXT.exe est introuvable à côté de waptext-cli.exe.".to_owned()))?;
    // La fenêtre n’hérite pas des sorties, sinon l’appelant attendrait sa fermeture.
    Command::new(program)
        .arg("--open")
        .args(link.split(' '))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|_| (1, "WAPTEXT n’a pas pu s’ouvrir.".into()))
}
#[cfg(not(windows))]
fn launch(_: &str) -> Result<(), Failure> {
    Err((4, "WAPTEXT nécessite Windows x64 et Edge WebView2.".into()))
}

fn execute(req: Request) -> Result<Value, Failure> {
    if req.line == "--config" {
        use crate::master;
        if req.source != Source::Local {
            return Err(usage("--config se vérifie en local, sans --sso ni --demo."));
        }
        if master::refused() {
            return Err((4, master::summary().into()));
        }
        let sites = master::sites();
        let rows = sites
            .as_ref()
            .and_then(|v| v["places"].as_array())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let preprod = rows
            .iter()
            .filter(|v| crate::studio::locations::is_preprod(v))
            .count();
        let widgets = master::widget_source()
            .as_ref()
            .and_then(|v| v["widgets"].as_array())
            .map_or(0, Vec::len);
        let text = format!(
            "{} · Sites ({}) · Préproduction ({preprod}) · Widgets ({widgets})",
            master::summary(),
            rows.len()
        );
        return Ok(
            json!({"portable":master::portable_active(),"sites":rows.len(),"preprod":preprod,"widgets":widgets,"outputs":[{"text":text}]}),
        );
    }
    if req.line == "--bench" {
        if req.source != Source::Local {
            return Err(usage("--bench ne nécessite ni --sso ni --demo."));
        }
        return benchmark();
    }
    if req.line == "--help" {
        return Ok(json!({"commands":[],"outputs":[{"text":USAGE}],"revision":0}));
    }
    let calls = crate::command_lang::parse(&req.line).map_err(|e| (2, e))?;
    if let [call] = &calls[..] {
        if call.name.eq_ignore_ascii_case("open") {
            return window(&call.args, req.source);
        }
    }
    match req.source {
        Source::Local => run(&req.line, &[], 0, None),
        Source::Demo => run(
            &req.line,
            &demo(),
            1,
            Some(&json!({"server":"https://demo.example.invalid","user":"demo"})),
        ),
        Source::Sso => {
            #[cfg(windows)]
            {
                sso(&req.line)
            }
            #[cfg(not(windows))]
            {
                Err((
                    3,
                    "La connexion SSO nécessite Windows. Utilisez --demo pour le parc fictif."
                        .into(),
                ))
            }
        }
    }
}
fn plain(s: &str) -> String {
    s.chars().filter(|c|matches!(c,'\n'|'\t') || (!c.is_control()&&!matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200b}'..='\u{200f}'|'\u{feff}'))).collect()
}
fn render(result: Result<Value, Failure>, json_mode: bool) -> (u8, String) {
    match result {
        Ok(data) if json_mode => (0, json!({"ok":true,"data":data,"error":null}).to_string()),
        Err((code, error)) if json_mode => (
            code,
            json!({"ok":false,"data":null,"error":plain(&error)}).to_string(),
        ),
        Err((code, error)) => (code, plain(&error)),
        Ok(data) => {
            let lines = data["outputs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| row["text"].as_str())
                .map(plain)
                .collect::<Vec<_>>();
            (0, lines.join("\n"))
        }
    }
}
pub fn run_cli() -> ExitCode {
    let raw = std::env::args_os().skip(1).collect::<Vec<_>>();
    let machine = raw.iter().any(|a| a == "--json");
    let result = raw
        .into_iter()
        .map(|a| a.into_string().map_err(|_| usage(BAD_UTF8)))
        .collect::<Result<Vec<_>, _>>()
        .and_then(|args| options(&args, io::stdin().lock()))
        .and_then(execute);
    let (code, text) = render(result, machine);
    let sent = if code != 0 && !machine {
        writeln!(io::stderr().lock(), "{text}")
    } else {
        writeln!(io::stdout().lock(), "{text}")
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
            assert_eq!(input(a, &[]).unwrap_err().0, 2);
        }
    }
    #[test]
    fn stdin_is_bounded_and_utf8() {
        assert_eq!(input(&["--stdin"], b"help").unwrap().line, "help");
        assert!(input(&["--stdin"], &[b'a'; LIMIT]).is_ok());
        assert_eq!(input(&["--stdin"], &[b'a'; LIMIT + 1]).unwrap_err().0, 2);
        assert!(input(&["--stdin"], &[0xff]).is_err());
        let expr = "let col = \"site\"; hosts.stats(col);";
        assert_eq!(input(&["--demo", "--eval", expr], &[]).unwrap().line, expr);
    }
    #[test]
    fn safe_terminal_output_and_json_error() {
        let payload = json!({"outputs":[{"text":"A\u{1b}\r\u{9b}\u{202e}B"},{"text":"C\tD"}]});
        assert_eq!(
            render(Ok(payload.clone()), false),
            (0, "AB\nC\tD".to_string())
        );
        let (code, s) = render(Ok(payload), true);
        assert_eq!(code, 0);
        assert!(!s.contains('\u{1b}'));
        assert_eq!(serde_json::from_str::<Value>(&s).unwrap()["ok"], true);
        let (code, s) = render(Err((4, "Erreur".into())), true);
        assert_eq!(code, 4);
        assert_eq!(
            serde_json::from_str::<Value>(&s).unwrap(),
            json!({"ok":false,"error":"Erreur","data":null})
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
    #[test]
    fn open_checks_the_link_before_the_window() {
        let code = |args: &[&str]| execute(input(args, &[]).unwrap()).unwrap_err().0;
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
        // Aucun WAPTEXT.exe à côté des essais. Un lien juste s’arrête à cette dernière étape.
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
        assert_eq!(execute(opts).unwrap_err().0, 3);
    }
}
