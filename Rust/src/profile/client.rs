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
const DENIED: &str = "Accès refusé";
const REFUSED: &str = "Chemin local non conforme";
const CHANGED: &str =
    "Client modifié ou signature non vérifiable. Sélectionnez de nouveau le fichier.";
type Detection = Result<(PathBuf, &'static str), &'static str>;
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
        return Ok((path, "Sélection de la session"));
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
        Some("open" | "check") => (),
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
    let status = match &found {
        Ok((_, origin)) => format!("Détecté · {origin}"),
        Err(e) => e.to_string(),
    };
    let detail = if input["op"] == "check" {
        let caps = crate::deploy::capabilities(&found.as_ref().map_err(|e| e.to_string())?.0)?;
        let version = caps["version"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("inconnue");
        let reason = if caps["available"] == true {
            "Commandes trigger-action et list-hosts disponibles."
        } else {
            crate::string(&caps["reason"])
        };
        format!(
            r#"<div class="ws-alert">Version {} · {}</div>"#,
            crate::studio::escape(version),
            crate::studio::escape(reason)
        )
    } else {
        String::new()
    };
    let verify = if found.is_ok() {
        r#"<button class="gradient" data-op="check">Vérifier la version et les commandes</button>"#
    } else {
        ""
    };
    let html = format!(
        r#"<section class="card"><h2>wapt-get.exe</h2><p><strong>{status}</strong></p>{detail}<div class="actions">{verify}<button class="outline" data-op="open">Actualiser</button></div><p>La vérification lit la version et l’aide du client local. Elle ne lance aucun déploiement.</p></section>
    <section class="card"><h2>Installation personnalisée</h2><p>La détection consulte le service WAPT, les deux vues du registre Windows puis les dossiers habituels. Si le client manque, choisissez son exécutable local signé. Ce choix vaut pour cette session et sert aussi aux journaux, au cache et à la détection du profil.</p>
    <div class="actions"><button class="gradient" data-op="pick">Choisir wapt-get.exe…</button><button class="outline" data-op="auto">Revenir à la détection</button></div></section>"#
    );
    Ok(json!({"html":html}))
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
