//! Service WAPT et dossiers de support. Aucun fichier distant n’est lu.
use super::*;

pub(super) fn agent(c: &dyn Cim) -> Res<Option<Row>> {
    services::find(c, services::WAPT)
}

fn service_change(c: &dyn Cim, service: &Row, action: &str) -> Res<Value> {
    let running = service.is("State", "Running");
    if running && action == "StartService" {
        return Ok(json!({"message":"Le service WAPT est déjà démarré."}));
    }
    if service.is("StartMode", "Disabled") {
        return Err("Service WAPT désactivé. Son mode de démarrage est conservé.".into());
    }
    if !running && !service.is("State", "Stopped") {
        return Err("Service en transition ou suspendu. Réessayez plus tard.".into());
    }
    if running {
        services::restart(c, services::WAPT)?
    } else {
        services::change(c, services::WAPT, true)?
    }
    Ok(
        json!({"message":if running{"Service WAPT redémarré. Fonctionnement confirmé."}else{"Service WAPT démarré. Fonctionnement confirmé."}}),
    )
}

// Le chemin de service est une donnée non fiable, jamais une commande.
// Extraire seulement le fichier, sans conserver ni afficher les arguments.
pub(super) fn executable(raw: &str) -> Option<&str> {
    let raw = raw.trim();
    let exe = if let Some(s) = raw.strip_prefix('"') {
        let (p, tail) = s.split_once('"')?;
        if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
            return None;
        }
        p
    } else {
        let end = raw
            .as_bytes()
            .windows(4)
            .enumerate()
            .find(|(i, b)| {
                b.eq_ignore_ascii_case(b".exe")
                    && raw
                        .as_bytes()
                        .get(i + 4)
                        .is_none_or(u8::is_ascii_whitespace)
            })?
            .0
            + 4;
        &raw[..end]
    };
    if !exe.to_ascii_lowercase().ends_with(".exe")
        || exe.len() > 1024
        || !exe.as_bytes()[0].is_ascii_alphabetic()
        || !exe[1..].starts_with(":\\")
    {
        return None;
    }
    for part in exe[3..].split('\\') {
        let stem = part.split('.').next()?.trim().to_ascii_uppercase();
        if part.is_empty()
            || part.ends_with([' ', '.'])
            || part.contains(['/', ':', '*', '?', '"', '<', '>', '|', '%', ','])
            || part.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            || matches!(
                stem.as_str(),
                "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
            )
            || stem
                .strip_prefix("COM")
                .or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        {
            return None;
        }
    }
    Some(exe)
}
// Les dossiers du parc sont prédéfinis. Aucune racine, unité ou chaîne de
// commande provenant de la page ou de l’agent ne sert à construire une UNC.
fn folders(cache: bool, wxq: bool) -> Vec<String> {
    if wxq && !cache {
        return vec![r"C:\WXQ\WXLOGS".into()];
    }
    let parts = if cache {
        [r"private\cache", "cache"]
    } else {
        ["log", "logs"]
    };
    [
        r"C:\WXDEMOAPP\wapt",
        r"C:\Program Files (x86)\wapt",
        r"C:\Program Files\wapt",
    ]
    .into_iter()
    .flat_map(|root| parts.map(|part| format!("{root}\\{part}")))
    .collect()
}

#[cfg(any(windows, test))]
fn smb_error(code: u32) -> String {
    let detail = match code {
        5 | 65 => "Accès refusé. Vérifiez les droits du compte actif sur le partage administratif.",
        53 | 64 | 1231 | 1232 => "Chemin réseau inaccessible. Vérifiez le nom du poste, le réseau et la disponibilité de SMB.",
        67 => "Partage administratif introuvable. Vérifiez sa disponibilité sur le poste.",
        86 | 1326 => "Authentification refusée. Vérifiez le domaine, l’identifiant et le mot de passe dans Comptes.",
        1219 => "Une connexion SMB utilise déjà un autre compte sur ce poste. Aucune connexion supprimée.",
        121 | 1460 => "Délai réseau dépassé. Vérifiez la disponibilité du poste.",
        _ => "Partage inaccessible. Vérifiez le réseau et les droits du compte actif.",
    };
    format!("SMB · code {code} · {detail}")
}

// Tester chaque segment avant de le traverser. Un segment absent autorise
// l’essai du dossier suivant, une jonction ou une erreur interrompt la lecture.
#[cfg(any(windows, test))]
fn remote_folder(
    root: &str,
    cache: bool,
    wxq: bool,
    mut available: impl FnMut(&str) -> Res<bool>,
) -> Res<String> {
    let mut known = BTreeMap::new();
    for folder in folders(cache, wxq) {
        let mut path = root.to_owned();
        let mut found = true;
        for part in folder[3..].split('\\') {
            path.push('\\');
            path.push_str(part);
            if !known.contains_key(&path) {
                known.insert(path.clone(), available(&path)?);
            }
            if !known[&path] {
                found = false;
                break;
            }
        }
        if found {
            return Ok(path);
        }
    }
    Err(if wxq && !cache {
        "Dossier WXQ introuvable sur le poste."
    } else {
        "Dossier WAPT introuvable sous WXDEMOAPP, Program Files (x86) ou Program Files sur C:."
    }
    .into())
}

/// Fichiers d’un dossier de l’agent, les plus récents d’abord. Une taille ou une date non lue reste absente,
/// jamais zéro : `bytes` est alors un minimum et `unread` dit combien de fichiers manquent.
#[cfg(any(windows, test))]
fn listing(path: &std::path::Path, cache: bool, stop: Stop<'_>, fail: &dyn Fn(std::io::Error) -> String) -> Res<Value> {
    const SHOWN: usize = 200;
    let (mut bytes, mut unread, mut rows) = (0u64, 0u64, vec![]);
    for entry in std::fs::read_dir(path).map_err(fail)? {
        check(stop)?;
        let entry = entry.map_err(fail)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if cache && !cache::package(&name) {
            continue;
        }
        let meta = entry.metadata().ok();
        if meta.as_ref().is_some_and(|m| !m.is_file() || cache::redirected(m)) {
            continue;
        }
        match &meta {
            Some(m) => bytes += m.len(),
            None => unread += 1,
        }
        let at = cache::ms(meta.as_ref().and_then(|m| m.modified().ok()));
        rows.push((std::cmp::Reverse(at), name, meta.map(|m| m.len())));
    }
    rows.sort();
    let (count, oldest) = (rows.len(), rows.iter().filter_map(|r| r.0 .0).min());
    let rows = rows.into_iter().take(SHOWN).map(|(at, name, size)| json!({"name":safe(&name),"size":size,"at":at.0})).collect::<Vec<_>>();
    Ok(json!({"path":path.to_string_lossy(),"rows":rows,"count":count,"bytes":bytes,"oldest":oldest,"unread":unread}))
}

#[cfg(windows)]
mod smb {
    use super::*;
    use super::cache::redirected;
    use std::fs;
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::{
            NetworkManagement::WNet::*, System::SystemInformation::GetSystemWindowsDirectoryW,
        },
    };
    use zeroize::Zeroizing;
    const BAD: &str = "Partage SMB inaccessible. Vérifiez le réseau et vos droits.";
    fn connect(share: &str, cred: Cred<'_>) -> Res<()> {
        if let Some((login, password)) = cred {
            let wide = |s: &str| Zeroizing::new(s.encode_utf16().chain([0]).collect::<Vec<_>>());
            let (mut path, user, password) = (wide(share), wide(login), wide(password));
            let resource = NETRESOURCEW {
                dwType: RESOURCETYPE_DISK,
                lpRemoteName: PWSTR(path.as_mut_ptr()),
                ..Default::default()
            };
            match unsafe {
                WNetAddConnection2W(
                    &resource,
                    PCWSTR(password.as_ptr()),
                    PCWSTR(user.as_ptr()),
                    CONNECT_TEMPORARY,
                )
            }
            .0
            {
                0 => (),
                code => return Err(smb_error(code)),
            }
        }
        Ok(())
    }
    fn io_error(path: &str, e: std::io::Error) -> String {
        if path.starts_with(r"\\") {
            if let Some(code) = e.raw_os_error() {
                return smb_error(code as u32);
            }
        }
        BAD.into()
    }
    fn available(path: &str) -> Res<bool> {
        match fs::symlink_metadata(path) {
            Ok(m) if redirected(&m) => {
                Err("Le chemin traverse un lien ou une jonction. Accès annulé.".into())
            }
            Ok(m) => Ok(m.is_dir()),
            Err(e) if matches!(e.raw_os_error(), Some(2 | 3)) => Ok(false),
            Err(e) => Err(io_error(path, e)),
        }
    }
    fn open(path: &str) -> Res<Value> {
        let mut buf = [0u16; 32768];
        let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut buf)) } as usize;
        let err = "Ouverture de l’Explorateur Windows impossible.";
        if len == 0 || len >= buf.len() {
            return Err(err.into());
        }
        let win = std::path::PathBuf::from(String::from_utf16(&buf[..len]).map_err(|_| err)?);
        if !win.is_absolute() {
            return Err(err.into());
        }
        std::process::Command::new(win.join("explorer.exe"))
            .current_dir(win)
            .arg(path)
            .spawn()
            .map_err(|_| err)?;
        Ok(json!({"message":format!("Ouverture demandée dans l’Explorateur. {path}")}))
    }
    pub(super) fn local(action: &str, wxq: bool, stop: Stop<'_>) -> Res<Value> {
        // Le poste du technicien n’utilise ni c$, ni compte de support, ni WMI.
        // Un service absent ou un pare-feu RPC fermé n’empêche pas la lecture.
        if action == "Share" {
            return open(r"C:\");
        }
        let cache = matches!(action, "Cache" | "OpenCache");
        let mut denied = false;
        let mut candidates = folders(cache, wxq);
        if cache || !wxq {
            if let Ok(client) = crate::profile::exe() {
                if let Some(base) = client.parent() {
                    let parts = if cache {
                        [r"private\cache", "cache"]
                    } else {
                        ["log", "logs"]
                    };
                    for part in parts.into_iter().rev() {
                        let folder = base.join(part).to_string_lossy().to_string();
                        candidates.retain(|p| !p.eq_ignore_ascii_case(&folder));
                        candidates.insert(0, folder);
                    }
                }
            }
        }
        for folder in candidates {
            check(stop)?;
            let mut path = folder[..3].to_owned();
            let mut found = true;
            for part in folder[3..].split('\\') {
                if !path.ends_with('\\') {
                    path.push('\\')
                }
                path.push_str(part);
                match available(&path) {
                    Ok(true) => (),
                    Ok(false) => {
                        found = false;
                        break;
                    }
                    Err(e) if e == BAD => {
                        denied = true;
                        found = false;
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
            if found {
                return if matches!(action, "OpenCache" | "OpenLogs") {
                    open(&path)
                } else {
                    read(&path, cache, stop).map_err(|e| {
                        if e == BAD {
                            "Lecture du dossier local refusée. Vérifiez vos droits Windows.".into()
                        } else {
                            e
                        }
                    })
                };
            }
        }
        Err(if denied {
            "Dossier local inaccessible. Vérifiez vos droits Windows."
        } else {
            "Dossier local introuvable. Vérifiez l’installation de WAPT ou le dossier WXQ."
        }
        .into())
    }
    fn share_root(name: &str, cred: Cred<'_>) -> Res<String> {
        let path = format!(r"\\{name}\c$");
        connect(&path, cred)?;
        if !available(&path)? {
            return Err("Partage administratif C$ introuvable sur le poste.".into());
        }
        Ok(path)
    }
    pub(super) fn share(name: &str, cred: Cred<'_>) -> Res<Value> {
        open(&share_root(name, cred)?)
    }
    fn read(path: &str, cache: bool, stop: Stop<'_>) -> Res<Value> {
        listing(std::path::Path::new(path), cache, stop, &|e| io_error(path, e))
    }
    /// Le dossier est retrouvé segment par segment avant la lecture, puis avant chaque vidage.
    pub(super) fn purge(name: &str, cred: Cred<'_>, seen: &Value, stop: Stop<'_>) -> Res<Value> {
        check(stop)?;
        let root = share_root(name, cred)?;
        let path = remote_folder(&root, true, false, |p| {
            check(stop)?;
            available(p)
        })?;
        super::cache::purge(std::path::Path::new(&path), seen, stop)
    }
    pub(super) fn directory(
        name: &str,
        cred: Cred<'_>,
        cache: bool,
        wxq: bool,
        explorer: bool,
        stop: Stop<'_>,
    ) -> Res<Value> {
        check(stop)?;
        let root = share_root(name, cred)?;
        let path = remote_folder(&root, cache, wxq, |p| {
            check(stop)?;
            available(p)
        })?;
        check(stop)?;
        if explorer {
            open(&path)
        } else {
            read(&path, cache, stop)
        }
    }
}
pub(super) fn local(action: &str, wxq: bool, stop: Stop<'_>) -> Res<Value> {
    #[cfg(windows)]
    {
        smb::local(action, wxq, stop)
    }
    #[cfg(not(windows))]
    {
        let _ = (action, wxq, stop);
        Err(WINDOWS.into())
    }
}
pub(super) fn share(name: &str, cred: Cred<'_>) -> Res<Value> {
    #[cfg(windows)]
    {
        smb::share(name, cred)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, cred);
        Err(WINDOWS.into())
    }
}
pub(super) fn remote_files(
    name: &str,
    cred: Cred<'_>,
    action: &str,
    wxq: bool,
    stop: Stop<'_>,
) -> Res<Value> {
    #[cfg(windows)]
    {
        smb::directory(
            name,
            cred,
            matches!(action, "Cache" | "OpenCache"),
            wxq,
            matches!(action, "OpenCache" | "OpenLogs"),
            stop,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (name, cred, action, wxq, stop);
        Err(WINDOWS.into())
    }
}
pub(super) fn purge(name: &str, cred: Cred<'_>, seen: &Value, stop: Stop<'_>) -> Res<Value> {
    #[cfg(windows)]
    {
        smb::purge(name, cred, seen, stop)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, cred, seen, stop);
        Err(WINDOWS.into())
    }
}
pub(super) fn modify(c: &dyn Cim, action: &str, stop: Stop<'_>) -> Res<Value> {
    if !matches!(action, "StartService" | "RestartService") {
        return Err("Outil inconnu.".into());
    }
    let service = agent(c)?.ok_or("Service waptservice introuvable.")?;
    check(stop)?;
    service_change(c, &service, action)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Dossier jetable : un lien, un sous-dossier et un fichier d’un autre genre s’y trouvent aussi.
    #[cfg(unix)]
    #[test]
    fn un_dossier_se_lit_sans_suivre_de_lien_ni_inventer_de_taille() {
        let dir = std::env::temp_dir().join(format!("wx-lecture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dossier.wapt")).unwrap();
        for (name, size) in [("a.wapt", 10), ("b.wapt", 0), ("notes.txt", 5)] {
            std::fs::write(dir.join(name), vec![0; size]).unwrap();
        }
        std::os::unix::fs::symlink(dir.join("a.wapt"), dir.join("lien.wapt")).unwrap();
        let read = |cache| listing(&dir, cache, &|| false, &|e| e.to_string()).unwrap();
        let v = read(true);
        assert_eq!((v["count"].clone(), v["bytes"].clone(), v["unread"].clone()), (json!(2), json!(10), json!(0)));
        let size = |n: &str| v["rows"].as_array().unwrap().iter().find(|r| r["name"] == n).map(|r| r["size"].clone());
        assert_eq!((size("a.wapt"), size("b.wapt"), size("lien.wapt")), (Some(json!(10)), Some(json!(0)), None));
        assert!(v["oldest"].as_u64().unwrap() > 1_600_000_000_000 && v["rows"][0]["at"].is_u64());
        assert_eq!(read(false)["count"], 3);
        assert!(listing(&dir, true, &|| true, &|e| e.to_string()).is_err());
        for i in 0..205 {
            std::fs::write(dir.join(format!("p{i}.wapt")), b"x").unwrap();
        }
        let v = read(true);
        assert_eq!((v["count"].clone(), v["rows"].as_array().unwrap().len(), v["bytes"].clone()), (json!(207), 200, json!(215)));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(listing(&dir, true, &|| false, &|_| "Dossier absent.".into()).unwrap_err() == "Dossier absent.");
    }
    #[test]
    fn local_paths_do_not_require_service_or_share() {
        let cache = folders(true, false);
        assert!(cache.contains(&r"C:\WXDEMOAPP\wapt\private\cache".to_owned()));
        assert!(cache.contains(&r"C:\Program Files (x86)\wapt\cache".to_owned()));
        assert!(folders(false, false).contains(&r"C:\WXDEMOAPP\wapt\log".to_owned()));
        assert_eq!(folders(false, true), [r"C:\WXQ\WXLOGS"]);
        assert!(cache.iter().all(|s| s.starts_with(r"C:\")));
    }
    #[test]
    fn smb_erreurs_distinctes_sans_identifiants() {
        for (code, detail) in [
            (5, "Accès refusé"),
            (53, "réseau"),
            (67, "introuvable"),
            (1326, "Authentification"),
            (1219, "Aucune connexion supprimée"),
        ] {
            let msg = smb_error(code);
            assert!(msg.contains(&code.to_string()) && msg.contains(detail));
        }
    }
    #[test]
    fn smb_racines_connues_et_controle_de_chaque_segment() {
        let root = r"\\PC-EXEMPLE\c$";
        let mut visited = Vec::new();
        let path = remote_folder(root, true, true, |p| {
            visited.push(p.to_owned());
            Ok(!p.ends_with(r"\WXDEMOAPP"))
        })
        .unwrap();
        assert_eq!(
            path,
            r"\\PC-EXEMPLE\c$\Program Files (x86)\wapt\private\cache"
        );
        assert_eq!(visited.len(), 5);
        assert!(visited.iter().all(|p| p.starts_with(root)));
        assert_eq!(
            remote_folder(root, false, false, |_| Ok(true)).unwrap(),
            r"\\PC-EXEMPLE\c$\WXDEMOAPP\wapt\log"
        );
        assert_eq!(
            remote_folder(root, false, true, |_| Ok(true)).unwrap(),
            r"\\PC-EXEMPLE\c$\WXQ\WXLOGS"
        );
        assert_eq!(
            remote_folder(root, false, false, |_| Err("jonction".into())).unwrap_err(),
            "jonction"
        );
        assert!(remote_folder(root, true, false, |_| Ok(false)).is_err());
    }
    #[test]
    fn paths() {
        let path = executable(r#""D:\Apps\WAPT\waptservice\win64\agent.exe" --secret NEVER"#);
        assert_eq!(path, Some(r"D:\Apps\WAPT\waptservice\win64\agent.exe"));
        assert_eq!(path, Some(r"D:\Apps\WAPT\waptservice\win64\agent.exe"));
        assert_eq!(
            executable(r"C:\Program Files\wapt\agent.exe -arg"),
            Some(r"C:\Program Files\wapt\agent.exe")
        );
        for bad in [
            r"\\other\c$\agent.exe",
            r"C:\..\agent.exe",
            r"C:\NUL\agent.exe",
            r"C:\dir\a.bat",
            r"C:\folder\%TMP%\a.exe",
            r#""C:\Agent.exe"extra"#,
        ] {
            assert!(executable(bad).is_none(), "{bad}")
        }
    }
    #[test]
    fn service_transitions() {
        struct Fake(std::cell::RefCell<Vec<bool>>);
        impl Cim for Fake {
            fn query(&self, _: &str, _: usize) -> Res<Vec<Row>> {
                Ok(vec![row(&[
                    ("Name", "waptservice"),
                    (
                        "State",
                        if *self.0.borrow().last().unwrap() {
                            "Running"
                        } else {
                            "Stopped"
                        },
                    ),
                ])])
            }
            fn invoke(&self, m: Method<'_>) -> Res<u32> {
                self.0.borrow_mut().push(m == Method::Start);
                Ok(0)
            }
        }
        let c = Fake(Default::default());
        let running = row(&[("State", "Running"), ("StartMode", "Auto")]);
        service_change(&c, &running, "StartService").unwrap();
        assert!(service_change(
            &c,
            &row(&[("State", "Stopped"), ("StartMode", "Disabled")]),
            "RestartService"
        )
        .is_err());
        assert!(c.0.borrow().is_empty());
        service_change(&c, &running, "RestartService").unwrap();
        assert_eq!(*c.0.borrow(), [false, true]);
    }
    /// Un service dont Windows rend les codes prévus, un par demande.
    struct Codes(std::cell::RefCell<Vec<u32>>);
    impl Cim for Codes {
        fn query(&self, _: &str, _: usize) -> Res<Vec<Row>> {
            Ok(vec![row(&[("Name", "waptservice"), ("State", "Stopped")])])
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            crate::effects::sending();
            Ok(self.0.borrow_mut().remove(0))
        }
    }
    #[test]
    fn un_service_en_echec_dit_ce_qui_a_change() {
        use crate::effects::{left, watch, Effect};
        let running = row(&[("State", "Running"), ("StartMode", "Auto")]);
        let stopped = row(&[("State", "Stopped"), ("StartMode", "Auto")]);
        for (service, action, codes, effect, text) in [
            // Refus certain de Windows, rien n’a bougé.
            (&stopped, "StartService", vec![2], Effect::Refused, "Demande refusée par Windows (code 2)."),
            (&running, "RestartService", vec![3], Effect::Refused, "Demande refusée par Windows (code 3)."),
            (&stopped, "StartService", vec![14], Effect::Refused, "Demande refusée par Windows (code 14)."),
            // Un délai dépassé ne prouve ni l’arrêt ni le démarrage.
            (&stopped, "StartService", vec![7], Effect::Uncertain, "Démarrage non confirmé par Windows (code 7)."),
            (&running, "RestartService", vec![7], Effect::Uncertain, "Arrêt non confirmé par Windows (code 7)."),
            // Le service est arrêté et ne repart pas.
            (&running, "RestartService", vec![0, 2], Effect::Partial, "Service arrêté, redémarrage non confirmé."),
            (&running, "RestartService", vec![0, 7], Effect::Partial, "Service arrêté, redémarrage non confirmé."),
        ] {
            let c = Codes(codes.clone().into());
            let _run = watch();
            let error = service_change(&c, service, action).unwrap_err();
            assert!(error.starts_with(text), "{codes:?} · {error}");
            assert_eq!(left(), effect, "{codes:?}");
            assert!(c.0.borrow().is_empty(), "{codes:?}");
        }
    }
}
