//! Gestionnaire du paquet WAPT. Les seules destinations sont celles du pack.
//! Chaque session applique les changements à son propre profil.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
mod managed;
mod menu;
#[cfg(windows)]
mod rollout;
use ring::digest::{digest, SHA256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
#[cfg(windows)]
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        System::{Registry::*, RemoteDesktop::ProcessIdToSessionId, Threading::*},
    },
};
type Res<T> = Result<T, String>;
type Manifest = BTreeMap<String, String>;
const ROOT: &str = r"C:\WXDEMOAPP\WAPTEXT";
const MANAGER: &str = "WAPTEXT-Gestion.exe";
const MARK: &str = ".waptext-managed.json";
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn hash(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn expected(bytes: &[u8]) -> Res<Manifest> {
    let mut files: Manifest =
        serde_json::from_str(include_str!("../dist-manifest.json")).map_err(err)?;
    if !files.contains_key("WAPTEXT.exe")
        || !files.contains_key("Web/index.html")
        || files.insert(MANAGER.into(), hash(bytes)).is_some()
    {
        return Err("Manifeste de distribution incomplet.".into());
    }
    Ok(files)
}
#[cfg(any(not(windows), test))]
fn protect(_: &Path) -> Res<()> {
    Ok(())
}
#[cfg(all(windows, not(test)))]
fn protect(path: &Path) -> Res<()> {
    use std::os::windows::{ffi::OsStringExt, process::CommandExt};
    let mut dir = [0u16; 32768];
    let n =
        unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut dir)) }
            as usize;
    if n == 0 || n >= dir.len() {
        return Err("Dossier système Windows inaccessible.".into());
    }
    let tool = PathBuf::from(std::ffi::OsString::from_wide(&dir[..n])).join("icacls.exe");
    let s = Command::new(tool)
        .arg(path)
        .args([
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "*S-1-5-32-544:(OI)(CI)F",
            "*S-1-5-32-545:(OI)(CI)RX",
        ])
        .creation_flags(0x08000000)
        .output()
        .map_err(err)?;
    if !s.status.success() {
        return Err("Windows a refusé la protection des fichiers du pack.".into());
    }
    Ok(())
}
#[cfg(windows)]
struct Lock(HANDLE);
#[cfg(windows)]
impl Lock {
    fn take(name: &str, wait: u32) -> Res<Self> {
        unsafe {
            let h = CreateMutexW(None, false, &HSTRING::from(name)).map_err(err)?;
            if matches!(WaitForSingleObject(h, wait), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return Ok(Self(h));
            }
            let _ = CloseHandle(h);
            Err("Une autre opération WAPTEXT est en cours.".into())
        }
    }
}
#[cfg(windows)]
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}
fn version_ok(v: &str) -> bool {
    let a: Vec<_> = v.split('.').collect();
    a.len() == 4
        && a.iter()
            .all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        && a[0].parse::<u32>().unwrap_or_default() > 0
}
#[cfg(windows)]
fn runtime() -> bool {
    let mut b = [0u16; 128];
    let mut len = (b.len() * 2) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"),
            w!("pv"),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY,
            None,
            Some(b.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    code == ERROR_SUCCESS
        && version_ok(&String::from_utf16_lossy(
            &b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())],
        ))
}
fn plain(path: &Path, dir: bool) -> Res<bool> {
    let m = match fs::symlink_metadata(path) {
        Ok(x) => x,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(err(e)),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err("Lien ou jonction inattendu.".into());
        }
    }
    if !(if dir { m.is_dir() } else { m.is_file() }) || m.is_symlink() {
        return Err("Dossier ou fichier incorrect.".into());
    }
    Ok(true)
}
fn dir(base: &Path) -> Res<()> {
    if !plain(base, true)? {
        fs::create_dir(base).map_err(err)?;
        if !plain(base, true)? {
            return Err("Dossier introuvable.".into());
        }
    }
    Ok(())
}
fn identity(root: &Path) -> Res<String> {
    if !plain(root, true)? {
        return Ok(String::new());
    }
    let path = root.join(MARK);
    if !plain(&path, false)? || fs::metadata(&path).map_err(err)?.len() > 4 * 1024 * 1024 {
        return Err("Installation WAPTEXT non reconnue.".into());
    }
    Ok(hash(&fs::read(path).map_err(err)?))
}
fn current(removing: bool, token: &str, now: &str) -> bool {
    if removing {
        now.is_empty() || (!token.is_empty() && now == token)
    } else {
        !token.is_empty() && token == now
    }
}
fn cache(binary: &[u8]) -> Res<PathBuf> {
    let home = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Profil local absent.")?;
    if !plain(&home, true)? {
        return Err("Profil local indisponible.".into());
    }
    let base = home.join("DEMO00-WaptExternalTools");
    dir(&base)?;
    let folder = base.join("Retrait-3.5-16");
    dir(&folder)?;
    let p = folder.join(MANAGER);
    if plain(&p, false)?
        && fs::metadata(&p).map_err(err)?.len() == binary.len() as u64
        && fs::read(&p).map_err(err)? == binary
    {
        return Ok(p);
    }
    let temp = folder.join(format!("installation-{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(err)?;
    let res = f.write_all(binary).and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = res.and_then(|_| fs::rename(&temp, &p)) {
        let _ = fs::remove_file(temp);
        return Err(err(e));
    }
    Ok(p)
}
fn machine_log(line: &str) -> Res<()> {
    let base = Path::new(r"C:\WXQ");
    dir(base)?;
    let logs = base.join("WXLOGS");
    dir(&logs)?;
    let p = logs.join("DEMO00-WaptExternalTools.log");
    if plain(&p, false)? && fs::metadata(&p).map_err(err)?.len() >= 2 * 1024 * 1024 {
        let old = logs.join("DEMO00-WaptExternalTools.log.1");
        plain(&old, false)?;
        fs::rename(&p, old).map_err(err)?
    }
    let mut op = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        op.custom_flags(windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let mut f = op.append(true).create(true).open(p).map_err(err)?;
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut info).map_err(err)?;
        if info.nNumberOfLinks != 1 || info.dwFileAttributes & 0x400 != 0 {
            return Err("Journal non conforme.".into());
        }
    }
    let t = time::OffsetDateTime::now_utc();
    writeln!(f, "[{t}] WAPTEXT 3.5-16 · {line}").map_err(err)
}
fn log(line: &str) {
    println!("{line}");
    let _ = machine_log(line);
}
#[cfg(windows)]
fn notify(remove: bool) {
    if let Err(e) = rollout::shortcut(remove) {
        log(&format!("Raccourci non modifié. {e}"))
    }
    if let Err(e) = rollout::sessions(remove) {
        log(&format!("Menu différé à la session WAPT. {e}"))
    }
}
#[cfg(windows)]
fn machine(action: &str, exe: &Path, manifest: &Manifest) -> Res<i32> {
    let _lock = Lock::take(r"Global\DEMO00-WaptExternalTools-Deployment", 20000)?;
    let target = Path::new(ROOT);
    let parent = target.parent().unwrap();
    match action {
        "--install" => {
            if !runtime() {
                return Err("Installez le runtime Microsoft Edge WebView2 Evergreen machine avant ce paquet.".into());
            }
            dir(parent)?;
            let changed = managed::deploy(
                exe.parent().ok_or("Dossier source absent.")?,
                target,
                manifest,
            )?;
            log(if changed {
                "Remplacement complet du pack vérifié."
            } else {
                "Installation déjà conforme."
            });
            notify(false);
        }
        "--audit" => {
            managed::audit(target, manifest)?;
            if !runtime() {
                println!("Moteur WebView2 machine introuvable.");
                return Ok(11);
            }
            println!("WAPTEXT 3.5-16 · {} fichiers conformes.", manifest.len());
        }
        "--uninstall" => {
            if !plain(parent, true)? || !plain(target, true)? {
                log("Déjà désinstallé.");
                return Ok(0);
            }
            managed::owned(target, manifest)?;
            // Ne jamais lancer un exécutable modifié depuis un contexte privilégié.
            let original = target.join(MANAGER);
            if plain(&original, false)?
                && hash(&fs::read(&original).map_err(err)?) == manifest[MANAGER]
                && plain(&target.join("WAPTEXT.exe"), false)?
                && hash(&fs::read(target.join("WAPTEXT.exe")).map_err(err)?)
                    == manifest["WAPTEXT.exe"]
            {
                notify(true)
            } else {
                let _ = rollout::shortcut(true);
            }
            match managed::remove(target, manifest) {
                Ok(n) => log(&format!(
                    "Retrait terminé. {n} élément(s) préservé(s) séparément."
                )),
                Err(e) => {
                    if managed::audit(target, manifest).is_ok() {
                        notify(false)
                    }
                    return Err(e);
                }
            }
        }
        _ => return Err("Commande machine inconnue.".into()),
    }
    Ok(0)
}
#[cfg(windows)]
fn profile(action: &str, token: Option<&str>, binary: &[u8], manifest: &Manifest) -> Res<i32> {
    let mut sid = 0;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut sid).map_err(err)? }
    if sid == 0 {
        return Err("Une session Windows interactive est nécessaire pour le menu.".into());
    }
    let root = Path::new(ROOT);
    let initial = identity(root)?;
    let remove = matches!(action, "--retire" | "--cleanup" | "--wait-remove");
    if action == "--cleanup" && !initial.is_empty() {
        return Ok(0);
    }
    let waiting = matches!(action, "--wait-sync" | "--wait-remove");
    let owner = token.unwrap_or(&initial);
    if !current(remove, owner, &initial) {
        return Ok(0);
    }
    let _guard = if waiting {
        let name = format!(
            "Local\\WAPTEXT-Menu-{}-{owner}",
            if remove { "remove" } else { "sync" }
        );
        match Lock::take(&name, 0) {
            Ok(l) => Some(l),
            Err(_) => return Ok(0),
        }
    } else {
        None
    };
    if !remove || action == "--retire" {
        managed::owned(root, manifest)?
    }
    let cached = if waiting { None } else { Some(cache(binary)?) };
    let mode = if remove { "remove" } else { "sync" };
    for i in 0..=3600 {
        if waiting {
            std::thread::sleep(Duration::from_secs(if i < 60 { 4 } else { 12 }))
        }
        let now = identity(root)?;
        if !current(remove, owner, &now) {
            return Ok(0);
        }
        if waiting && remove && !now.is_empty() {
            continue;
        }
        if waiting && !remove {
            let Some(home) = env::var_os("LOCALAPPDATA") else {
                return Err("Profil absent.".into());
            };
            if !PathBuf::from(home)
                .join("waptconsole/waptconsole.ini")
                .exists()
            {
                continue;
            }
        }
        let state = menu::apply(root, mode, None)?;
        if state["pending"] != true {
            println!("{}", state["message"].as_str().unwrap_or("Menu traité."));
            return Ok(0);
        }
        if let Some(ref path) = cached {
            let flag = if remove {
                "--wait-remove"
            } else {
                "--wait-sync"
            };
            Command::new(path)
                .arg(flag)
                .arg(owner)
                .current_dir(path.parent().unwrap())
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(err)?;
            println!("Menu en attente de la fermeture ou de la création du profil WAPT.");
            return Ok(10);
        }
    }
    Ok(10)
}
#[cfg(windows)]
fn run() -> Res<i32> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let action = args.first().ok_or("Commande requise.")?.as_str();
    let exe = env::current_exe().map_err(err)?;
    let binary = fs::read(&exe).map_err(err)?;
    let m = expected(&binary)?;
    match action {
        "--install" | "--uninstall" | "--audit" if args.len() == 1 => machine(action, &exe, &m),
        "--session" | "--cleanup" | "--retire" if args.len() == 1 => {
            profile(action, None, &binary, &m)
        }
        "--wait-sync" | "--wait-remove"
            if args.len() == 2
                && (args[1].is_empty() || args[1].len() == 64)
                && args[1].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            profile(action, Some(&args[1]), &binary, &m)
        }
        _ => Err("Commande WAPTEXT invalide.".into()),
    }
}
#[cfg(windows)]
fn main() {
    let result = run().unwrap_or_else(|e| {
        if matches!(
            env::args().nth(1).as_deref(),
            Some("--install" | "--uninstall")
        ) {
            log(&format!("Échec de l’opération. {e}"))
        } else {
            eprintln!("{e}")
        }
        1
    });
    std::process::exit(result)
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Gestionnaire Windows x64.")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reinstallation_prioritaire() {
        assert!(current(true, "A", ""));
        assert!(!current(true, "A", "B"));
        assert!(!current(true, "", "B"));
        assert!(current(false, "A", "A"));
        assert!(!current(false, "A", ""));
        assert!(!current(false, "A", "B"))
    }
    #[test]
    fn moteur_machine() {
        assert!(version_ok("120.0.1.2"));
        for x in ["0.0.0.0", "", "12.2", "1.2.3.4.5", "3.4.5.a"] {
            assert!(!version_ok(x))
        }
    }
}
