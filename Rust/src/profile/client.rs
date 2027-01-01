//! Même résolution locale pour la découverte du profil, l’aide et les opérations.
//! Ni recherche dans le PATH, ni exécutable désigné par la page.
use super::{path_ok, remote};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
pub(super) const ABSENT: &str = "Aucun client détecté";
#[cfg_attr(any(not(windows), test), allow(dead_code))]
const SESSION: &str = "Sélection de la session";
const DENIED: &str = "Accès refusé";
const REFUSED: &str = "Chemin local non conforme";
const CHANGED: &str =
    "Client modifié ou signature non vérifiable. Sélectionnez de nouveau le fichier.";
type Detection = Result<(PathBuf, &'static str), &'static str>;
/// Dernier contrôle de cette séance. Un fichier remplacé ensuite ne porte plus ce résultat.
struct Check {
    path: PathBuf,
    mark: Mark,
    caps: Result<Value, String>,
    at: String,
}
type Mark = Option<(u64, Option<std::time::SystemTime>)>;
static LAST: Mutex<Option<Check>> = Mutex::new(None);
static CHOICE: Mutex<Option<(PathBuf, Vec<u8>)>> = Mutex::new(None);

fn service_root(binary: &str) -> Option<&str> {
    if !path_ok(binary, false) {
        return None;
    }
    let (mut dir, name) = binary.rsplit_once('\\')?;
    if ![
        "waptservice.exe",
        "waptservice_win32.exe",
        "waptservice_win64.exe",
        "nssm.exe",
        "waptpython.exe",
        "waptservicew.exe",
    ]
    .iter()
    .any(|n| name.eq_ignore_ascii_case(n))
    {
        return None;
    }
    if let Some((parent, part)) = dir.rsplit_once('\\') {
        if ["win32", "win64", "x86", "x64"]
            .iter()
            .any(|n| part.eq_ignore_ascii_case(n))
        {
            dir = parent
        }
    }
    if let Some((parent, part)) = dir.rsplit_once('\\') {
        if part.eq_ignore_ascii_case("waptservice") {
            dir = parent
        }
    }
    (dir.len() > 3).then_some(dir)
}

#[cfg(windows)]
fn registered() -> Vec<String> {
    use windows::{core::w, Win32::System::Registry::*};
    let mut result = vec![];
    for view in [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY] {
        let mut buf = vec![0u16; 32768];
        let mut len = (buf.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\wapt_is1"),
                w!("InstallLocation"),
                RRF_RT_REG_SZ | view,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        if status.is_ok() && len >= 4 && len % 2 == 0 && (len as usize) <= buf.len() * 2 {
            buf.truncate(len as usize / 2);
            if buf.pop() == Some(0) {
                if let Ok(path) = String::from_utf16(&buf) {
                    result.push(path)
                }
            }
        }
    }
    result
}
fn probe(path: &Path) -> Result<(), &'static str> {
    if !path.is_absolute()
        || !path
            .to_str()
            .is_some_and(|s| path_ok(s, false) && !remote(s))
    {
        return Err(REFUSED);
    }
    for parent in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let meta = fs::symlink_metadata(parent).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ABSENT
            } else {
                DENIED
            }
        })?;
        #[cfg(windows)]
        let link = {
            use std::os::windows::fs::MetadataExt;
            meta.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let link = meta.is_symlink();
        if link || (parent == path && !meta.is_file()) {
            return Err(REFUSED);
        }
    }
    use std::io::Read;
    let mut header = [0; 2];
    fs::File::open(path)
        .map_err(|_| DENIED)?
        .read_exact(&mut header)
        .map_err(|_| REFUSED)?;
    if header != *b"MZ" {
        return Err(REFUSED);
    }
    Ok(())
}
fn search(list: Vec<(PathBuf, &'static str)>) -> Detection {
    let mut issue = ABSENT;
    for (folder, origin) in list {
        let path = folder.join("wapt-get.exe");
        match probe(&path) {
            Ok(()) => {
                // Une racine de disque découverte sans inscription machine
                // n'est pas une preuve de provenance du client.
                #[cfg(all(windows, not(test)))]
                if origin == "Dossier local" && !crate::native::trusted(&path) {
                    issue = "Signature du client local non vérifiable";
                    continue;
                }
                return Ok((path, origin));
            }
            Err(e) if issue == ABSENT || e == DENIED => issue = e,
            _ => (),
        }
    }
    Err(issue)
}

#[cfg(windows)]
fn fingerprint(path: &Path) -> Result<Vec<u8>, &'static str> {
    use ring::digest::{Context, SHA256};
    use std::io::Read;
    let mut f = crate::native::lock_file(path).ok_or(DENIED)?;
    if !crate::native::trusted(path) || f.metadata().map_err(|_| DENIED)?.len() > 256 * 1024 * 1024
    {
        return Err(CHANGED);
    }
    let mut context = Context::new(&SHA256);
    let mut buffer = [0; 16384];
    loop {
        let n = f.read(&mut buffer).map_err(|_| DENIED)?;
        if n == 0 {
            break;
        }
        context.update(&buffer[..n])
    }
    Ok(context.finish().as_ref().to_vec())
}

#[cfg(all(windows, not(test)))]
pub(crate) fn detect() -> Detection {
    if let Some((path, hash)) = CHOICE.lock().map_err(|_| CHANGED)?.clone() {
        probe(&path)?;
        if fingerprint(&path)? != hash {
            return Err(CHANGED);
        }
        return Ok((path, SESSION));
    }
    let mut list = vec![];
    if let Some(binary) = crate::ops::local_wapt_binary() {
        if let Some(root) = service_root(&binary) {
            list.push((PathBuf::from(root), "Service Windows"))
        }
    }
    for path in registered() {
        if path_ok(&path, false) {
            list.push((PathBuf::from(path), "Registre Windows"))
        }
    }
    for root in [r"C:\wapt", r"C:\WXDEMOAPP\wapt"] {
        list.push((root.into(), "Dossier local"))
    }
    for key in ["ProgramFiles(x86)", "ProgramW6432", "ProgramFiles"] {
        if let Some(dir) = std::env::var_os(key) {
            list.push((PathBuf::from(dir).join("wapt"), "Program Files"))
        }
    }
    search(list)
}
#[cfg(any(not(windows), test))]
pub(crate) fn detect() -> Detection {
    #[cfg(test)]
    if let Some(exe) = crate::http::banc::detecter() {
        return Ok((exe, "Dossier local"));
    }
    Err(ABSENT)
}

pub(crate) fn run(input: &Value) -> Result<Value, String> {
    match input["op"].as_str() {
        Some("open" | "check" | "dates") => (),
        Some("auto") => *CHOICE.lock().map_err(|_| CHANGED)? = None,
        #[cfg(all(windows, not(test)))]
        Some("pick") => {
            let path = crate::native::pick("client")?;
            probe(&path)?;
            let digest = fingerprint(&path)?;
            *CHOICE.lock().map_err(|_| CHANGED)? = Some((path, digest))
        }
        _ => return Err("Choix de client invalide.".into()),
    }
    let found = detect();
    if input["op"] == "check" {
        let path = found.as_ref().map_err(|e| e.to_string())?.0.clone();
        let mark = mark(&path);
        let caps = crate::deploy::capabilities(&path);
        let at = crate::ops::stamp(crate::clock::utc());
        *LAST.lock().map_err(|_| CHANGED)? = Some(Check { path, mark, caps, at });
    }
    let last = LAST.lock().map_err(|_| CHANGED)?;
    let client = describe(&found, last.as_ref());
    let verify = if found.is_ok() {
        r#"<button class="gradient" data-op="check">Vérifier la version et les commandes</button>"#
    } else {
        ""
    };
    let html = format!(
        r#"<section class="card client-card"><h2>wapt-get.exe</h2><div class="actions">{verify}<button class="outline" data-op="open">Actualiser</button></div><p>La vérification lit la version et l’aide du client local. Elle ne lance aucun déploiement.</p></section>
    <section class="card"><h2>Installation personnalisée</h2><p>La détection consulte le service WAPT, les deux vues du registre Windows puis les dossiers habituels. Si le client manque, choisissez son exécutable local signé. Ce choix vaut pour cette session et sert aussi aux journaux, au cache et à la détection du profil.</p>
    <div class="actions"><button class="gradient" data-op="pick">Choisir wapt-get.exe…</button><button class="outline" data-op="auto">Revenir à la détection</button></div></section>"#
    );
    Ok(json!({"html":html,"client":client}))
}
fn mark(path: &Path) -> Mark {
    let meta = fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}
/// État du client pour l’écran. Une valeur non lue reste vide : la page affiche « – ».
fn describe(found: &Detection, last: Option<&Check>) -> Value {
    let (path, origin) = match found {
        Ok((path, origin)) => (path, *origin),
        Err(e) => return json!({"found":false,"state":"unknown","reason":e}),
    };
    let mut out = json!({"found":true,"path":path.to_string_lossy(),"origin":origin,
        "session":origin == SESSION,"state":"unknown"});
    let Some(last) = last.filter(|c| c.path == *path && c.mark.is_some() && c.mark == mark(path)) else {
        return out;
    };
    out["at"] = json!(last.at);
    match &last.caps {
        Err(e) => out["reason"] = json!(e),
        Ok(caps) => {
            let version = crate::string(&caps["version"]);
            let commands = &caps["commands"];
            let whole = commands.as_array().is_some_and(|c| !c.is_empty() && c.iter().all(|c| c["found"] == true));
            out["version"] = json!(version);
            out["commands"] = commands.clone();
            out["reason"] = caps["reason"].clone();
            out["state"] = json!(match (version.is_empty(), whole, caps["available"] == true) {
                (true, ..) => "version",
                (_, false, _) => "commands",
                (.., true) => "ready",
                _ => "unknown",
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_from_windows_service() {
        for name in [
            r"D:\Outils divers\Agent\waptservice\win64\nssm.exe",
            r"D:\Outils divers\Agent\WAPTSERVICE.EXE",
            r"D:\Outils divers\Agent\waptservice\waptservice.exe",
        ] {
            assert_eq!(service_root(name), Some(r"D:\Outils divers\Agent"))
        }
        for bad in [
            r"\\server\app\waptservice.exe",
            r"D:\a\..\waptservice.exe",
            r"D:\bin\bad.exe",
            r"D:\a\nssm.exe -x",
        ] {
            assert_eq!(service_root(bad), None)
        }
    }
    #[test]
    fn l_etat_du_client_dit_ce_qui_a_ete_lu() {
        let dir = std::env::temp_dir().join(format!("wx etat client {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("wapt-get.exe");
        fs::write(&exe, b"MZfixture").unwrap();
        let found: Detection = Ok((exe.clone(), "Dossier local"));
        let check = |caps| Some(Check { path: exe.clone(), mark: mark(&exe), caps, at: "31/12/2026 08:00:00".into() });
        let caps = |version: &str, list: bool, available: bool| Ok(json!({"version":version,"available":available,"reason":"",
            "commands":[{"name":"trigger-action","found":true},{"name":"list-hosts","found":list}]}));
        let state = |c: Option<Check>| describe(&found, c.as_ref());
        let never = state(None);
        assert_eq!((&never["state"], never.get("at"), never.get("version")), (&json!("unknown"), None, None));
        for (c, expected) in [
            (caps("2.7.0.19718", true, true), "ready"),
            (caps("", true, false), "version"),
            (caps("2.7.0.19718", false, false), "commands"),
            (caps("2.4.0.1", true, false), "unknown"),
            (Err("Lecture impossible".into()), "unknown"),
        ] {
            let seen = state(check(c));
            assert_eq!((&seen["state"], &seen["at"]), (&json!(expected), &json!("31/12/2026 08:00:00")));
        }
        assert_eq!(describe(&Ok((exe.clone(), SESSION)), None)["session"], true);
        assert_eq!(never["session"], false);
        // Le même chemin, un autre fichier : l’ancien contrôle ne dit plus rien.
        let old = check(caps("2.7.0.19718", true, true));
        fs::write(&exe, b"MZfixture remplacee").unwrap();
        assert_eq!((&state(old)["state"], state(None).get("at")), (&json!("unknown"), None));
        let absent = describe(&Err(ABSENT), check(caps("2.7.0.19718", true, true)).as_ref());
        assert_eq!((&absent["found"], &absent["state"], &absent["reason"]), (&json!(false), &json!("unknown"), &json!(ABSENT)));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn custom_directory_fallback_and_priority() {
        let dir = std::env::temp_dir().join(format!("wx client {}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let other = dir.join("42");
        fs::create_dir(&other).unwrap();
        let candidates = || vec![(dir.clone(), "service"), (other.clone(), "registre")];
        assert_eq!(search(candidates()), Err(ABSENT));
        fs::write(other.join("wapt-get.exe"), b"MZfixture").unwrap();
        fs::write(dir.join("wapt-get.exe"), b"fichier incorrect").unwrap();
        assert_eq!(search(candidates()).unwrap().1, "registre");
        fs::write(dir.join("wapt-get.exe"), b"MZfixture").unwrap();
        assert_eq!(search(candidates()).unwrap().1, "service");
        fs::remove_dir_all(dir).unwrap();
        assert!(run(&json!({"op":"execute","path":"invalid"})).is_err())
    }
}
