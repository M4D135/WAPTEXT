//! Installation. Aucun chemin personnalisable depuis la ligne de commande.
//! La copie déployée par l'agent WAPT et les préférences ne font pas partie du périmètre.
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
pub const VERSION: &str = "3.5-20";
const OWNER: &str = ".waptext-personnel";
const ID: &str = "WAPTEXT/Windows/User/v1\n";
pub const APP: &str = "WAPTEXT.exe";
pub const UNINSTALL: &str = "Uninstall.exe";
type Payload<'a> = &'a [(&'a str, &'a [u8])];
fn fail(reason: &str) -> io::Error {
    io::Error::other(reason)
}
pub fn unique(label: &str) -> String {
    unique_at(label, SystemTime::now())
}
fn unique_at(label: &str, now: SystemTime) -> String {
    // Windows peut fournir le même instant à deux appels simultanés.
    // Le numéro de séquence distingue aussi deux dossiers du même processus.
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "WAPTEXT-{}-{}-{}-{}",
        label,
        std::process::id(),
        now.duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
fn link(md: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        md.file_type().is_symlink()
    }
}
pub fn exists(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
        Ok(m) if link(&m) => Err(fail("Lien ou jonction refusé.")),
        Ok(_) => Ok(true),
    }
}
pub fn check_parent(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(fail("Dossier absolu requis."));
    }
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if exists(p)? && !p.is_dir() {
            return Err(fail("Un fichier remplace le dossier demandé."));
        }
    }
    Ok(())
}
pub fn create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

fn validate(payload: Payload) -> io::Result<()> {
    let mut seen = HashSet::from([OWNER.to_lowercase(), UNINSTALL.to_lowercase()]);
    for (name, _) in payload {
        if name.contains(['\\', ':', '\0'])
            || name.split('/').any(|p| {
                p.is_empty() || p.ends_with(['.', ' ']) || p.chars().any(|c| c.is_control())
            })
            || !seen.insert(name.to_lowercase())
        {
            return Err(fail("Chemin de distribution invalide ou dupliqué."));
        }
    }
    for mandatory in [APP, "Web/index.html"] {
        if !payload
            .iter()
            .any(|(n, b)| *n == mandatory && !b.is_empty())
        {
            return Err(fail("Distribution WAPTEXT incomplète."));
        }
    }
    Ok(())
}
fn release(version: &str) -> io::Result<[u32; 3]> {
    let invalid = || fail("Version de WAPTEXT inconnue.");
    let (a, b) = version.split_once('-').ok_or_else(invalid)?;
    let (a, m) = a.split_once('.').ok_or_else(invalid)?;
    Ok([
        a.parse().map_err(|_| invalid())?,
        m.parse().map_err(|_| invalid())?,
        b.parse().map_err(|_| invalid())?,
    ])
}
fn owned(root: &Path) -> io::Result<bool> {
    if !exists(root)? {
        return Ok(false);
    }
    let marker = root.join(OWNER);
    if !root.is_dir() || !exists(&marker)? || !marker.is_file() || marker.metadata()?.len() > 128 {
        return Err(fail(
            "Le dossier existe sans marqueur WAPTEXT valide. Aucun remplacement.",
        ));
    }
    let text = fs::read_to_string(marker)?;
    let version = text
        .strip_prefix(ID)
        .ok_or_else(|| fail("Installation étrangère. Arrêt."))?;
    if release(version)? > release(VERSION)? {
        return Err(fail(
            "Version plus récente détectée. Utilisez son propre programme de désinstallation.",
        ));
    }
    // Ne jamais suivre une jonction, même dans un ancien dossier.
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for e in fs::read_dir(dir)? {
            let p = e?.path();
            if exists(&p)? && p.is_dir() {
                dirs.push(p)
            }
        }
    }
    Ok(true)
}
fn matches(path: &Path, b: &[u8]) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.len() == b.len() as u64)
        && fs::read(path).is_ok_and(|data| data == b)
}
fn retired(previous: &Path, files: Payload) -> Option<PathBuf> {
    // Conservation des fichiers ajoutés ou modifiés. Seule une égalité octet
    // par octet autorise la suppression, y compris pour le désinstalleur.
    for (name, b) in files {
        let p = previous.join(name);
        if matches(&p, b) {
            let _ = fs::remove_file(&p);
        }
        for parent in p.ancestors().skip(1).take_while(|d| *d != previous) {
            let _ = fs::remove_dir(parent);
        }
    }
    let _ = fs::remove_file(previous.join(OWNER));
    fs::remove_dir(previous)
        .err()
        .map(|_| previous.to_path_buf())
}

/// L'intégration native est effectuée avant la suppression de l'ancienne copie.
/// En cas d'échec, remettre l'ancienne arborescence à son emplacement initial.
pub fn apply(
    base: &Path,
    payload: Payload,
    installer: &[u8],
    remove: bool,
    integrate: impl FnOnce() -> io::Result<()>,
) -> io::Result<Option<PathBuf>> {
    validate(payload)?;
    if installer.is_empty() {
        return Err(fail("Installeur vide."));
    }
    check_parent(base)?;
    let root = base.join("WAPTEXT");
    let had = owned(&root)?;
    if !had && remove {
        integrate()?;
        return Ok(None);
    }
    let mut files = payload.to_vec();
    files.push((UNINSTALL, installer));
    let mark = format!("{ID}{VERSION}");
    if !remove
        && had
        && matches(&root.join(OWNER), mark.as_bytes())
        && files.iter().all(|(n, b)| matches(&root.join(n), b))
    {
        integrate()?;
        return Ok(None);
    }
    fs::create_dir_all(base)?;
    let stage = base.join(unique("preparation"));
    let previous = base.join(unique("sauvegarde"));
    if !remove {
        fs::create_dir(&stage)?;
        let result = (|| -> io::Result<()> {
            for (name, data) in &files {
                let target = stage.join(name);
                fs::create_dir_all(target.parent().unwrap())?;
                create(&target, data)?;
                if !matches(&target, data) {
                    return Err(fail("Copie incomplète."));
                }
            }
            create(&stage.join(OWNER), mark.as_bytes())
        })();
        if let Err(e) = result {
            let _ = fs::remove_dir_all(&stage);
            return Err(e);
        }
    }
    if had {
        if let Err(e) = fs::rename(&root, &previous) {
            if !remove {
                let _ = fs::remove_dir_all(&stage);
            }
            return Err(e);
        }
    }
    let mut activated = false;
    let result = (|| -> io::Result<()> {
        if !remove {
            fs::rename(&stage, &root)?;
            activated = true;
        }
        integrate()
    })();
    if let Err(e) = result {
        if activated {
            fs::rename(&root, &stage)?
        }
        if had {
            fs::rename(&previous, &root)?
        }
        if !remove {
            let _ = fs::remove_dir_all(&stage);
        }
        return Err(e);
    }
    Ok(if had {
        retired(&previous, &files)
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: Payload = &[(APP, b"app"), ("Web/index.html", b"page")];
    #[test]
    fn meme_processus_meme_instant() {
        let ids: HashSet<_> = (0..128).map(|_| unique_at("test", UNIX_EPOCH)).collect();
        assert_eq!(ids.len(), 128);
    }
    #[test]
    fn cycle() {
        let base = std::env::temp_dir().join(unique("test"));
        let root = base.join("WAPTEXT");
        let run = |remove| apply(&base, SAMPLE, b"fake", remove, || Ok(()));
        assert!(run(false).unwrap().is_none());
        assert!(run(false).unwrap().is_none());
        fs::write(root.join(APP), b"ancienne version").unwrap();
        fs::write(root.join("note"), b"conserver").unwrap();
        assert!(apply(&base, SAMPLE, b"fake", false, || Err(fail("registre"))).is_err());
        assert!(matches(&root.join(APP), b"ancienne version"));
        let archive = run(false).unwrap().unwrap();
        assert!(matches(&archive.join("note"), b"conserver"));
        assert!(matches(&archive.join(APP), b"ancienne version"));
        assert!(matches(&root.join(APP), b"app"));
        assert!(run(true).unwrap().is_none());
        assert!(!root.exists());
        assert!(run(true).unwrap().is_none());
        fs::remove_dir_all(base).unwrap()
    }
    #[test]
    fn conflicts() {
        let base = std::env::temp_dir().join(unique("test"));
        let root = base.join("WAPTEXT");
        fs::create_dir_all(&root).unwrap();
        let run = || apply(&base, SAMPLE, b"fake", false, || Ok(()));
        assert!(run().is_err());
        fs::write(root.join(OWNER), format!("{ID}4.1-9")).unwrap();
        assert!(run().is_err());
        #[cfg(unix)]
        {
            fs::write(root.join(OWNER), format!("{ID}3.5-20")).unwrap();
            std::os::unix::fs::symlink(&base, root.join("link")).unwrap();
            assert!(run().is_err());
        }
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn paths() {
        for bad in [
            "../bad",
            "Web//file",
            "AUX:stream",
            "Uninstall.EXE",
            "Web/../other",
            "WAPTEXT.EXE",
            "/root",
            "c:\\abc",
        ] {
            let mut list = SAMPLE.to_vec();
            list.push((bad, b"x"));
            assert!(validate(&list).is_err());
        }
        assert!(validate(&[]).is_err())
    }
}
