//! Journal technique du profil Windows. Ni texte libre, ni URL, ni identité,
//! ni contenu de requête. Seuls des événements de schéma connu sont restitués.
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use time::{Date, OffsetDateTime, Time, UtcOffset};

const PHASES: &[&str] = &[
    "init",
    "profile",
    "kerberos",
    "sspi",
    "spnego",
    "password",
    "tls",
    "login",
    "inventory",
    "equipment",
    "hosts",
    "extended",
    "host",
    "package",
    "catalog",
    "software",
    "updates",
    "server",
    "server_test",
    "report",
    "logout",
    "session",
    "acl_read",
    "acl_write",
    "wads_read",
    "wads_write",
    "deployment",
    "ca",
    "signature",
    "signature_network",
    "ca_network",
    "client_cert",
    "session_server",
    "session_account",
    "session_cert",
    "cookie",
    "agent",
    "setup",
    "discover",
    "target",
    "cache",
    "logs",
    "share",
    "system",
    "cim",
    "diagnostic",
    "windows",
    "menu",
    "accounts",
    "files",
    "service",
    "directory",
    "restart",
    "fleet",
    "ping",
    "support",
    "inspector",
    "studio",
    "readonly",
];
const STATES: &[&str] = &[
    "start",
    "ok",
    "failed",
    "missing",
    "denied",
    "timeout",
    "tls",
    "name_mismatch",
    "unknown_issuer",
    "not_yet_valid",
    "revoked",
    "dns",
    "unavailable",
    "invalid",
    "stopped",
    "expired",
    "unknown",
    "refused",
    "local",
    "network",
    "configured",
    "unconfigured",
    "not_supported",
    "sso",
    "native_wapt",
    "manual",
    "on",
    "off",
];
const ACTIVE: &str = "WAPTEXT.log";
const OLD: &str = "WAPTEXT.1.log";
const MAGIC: &[u8] = b"WAPTEXT EVENTS 1\n";
const LIMIT: u64 = 256 * 1024;
const LINES: usize = 500;
const ERROR: &str =
    "Journal local inaccessible ou format incorrect. Vérifiez le dossier du profil Windows.";
static LOCK: Mutex<()> = Mutex::new(());

fn invalid() -> io::Error {
    io::Error::other(ERROR)
}
fn local() -> io::Result<PathBuf> {
    // Même règle que `profile::local`. Un essai n’écrit pas dans le journal
    // du technicien.
    #[cfg(all(test, not(target_os = "linux")))]
    if !crate::master::isolated() {
        return Err(invalid());
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(invalid)
}
pub(crate) fn reparse(md: &fs::Metadata) -> bool {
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
fn directory(base: &Path, create: bool) -> io::Result<PathBuf> {
    if !base.is_absolute()
        || base.parent().is_none()
        || base.to_string_lossy().starts_with("//")
        || base
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(invalid());
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        use windows::{
            core::HSTRING,
            Win32::{Storage::FileSystem::GetDriveTypeW, System::WindowsProgramming::DRIVE_FIXED},
        };
        let Some(Component::Prefix(disk)) = base.components().next() else {
            return Err(invalid());
        };
        let root = base.ancestors().last().ok_or_else(invalid)?;
        if !matches!(disk.kind(), Prefix::Disk(_))
            || unsafe { GetDriveTypeW(&HSTRING::from(root.as_os_str())) } != DRIVE_FIXED
            || base
                .components()
                .any(|c| matches!(c,Component::Normal(p) if p.to_string_lossy().contains(':')))
        {
            return Err(invalid());
        }
    }
    let dir = base.join("DEMO00-WaptExternalTools").join("Journaux");
    for p in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let meta = match p.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound && p != base && p.starts_with(base) => {
                if !create {
                    continue;
                }
                let options = fs::DirBuilder::new();
                #[cfg(unix)]
                let options = {
                    use std::os::unix::fs::DirBuilderExt;
                    let mut builder = options;
                    builder.mode(0o700);
                    builder
                };
                match options.create(p) {
                    Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                    _ => p.symlink_metadata()?,
                }
            }
            Err(e) => return Err(e),
        };
        if !meta.is_dir() || reparse(&meta) {
            return Err(invalid());
        }
    }
    Ok(dir)
}
fn regular(file: &File) -> io::Result<u64> {
    let md = file.metadata()?;
    if !md.is_file() || reparse(&md) || md.len() > LIMIT {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if md.nlink() != 1 {
            return Err(invalid());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
            .map_err(|_| invalid())?;
        if info.nNumberOfLinks != 1 {
            return Err(invalid());
        }
    }
    Ok(md.len())
}
fn fresh(path: &Path) -> io::Result<File> {
    let mut op = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        op.mode(0o600);
    }
    op.read(true).write(true).create_new(true).open(path)
}
fn existing(path: &Path, write: bool) -> io::Result<Option<File>> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && !reparse(&m) => (),
        _ => return Err(invalid()),
    }
    let mut op = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        op.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        op.custom_flags(0o400000); // O_NOFOLLOW
    }
    let mut file = op.read(true).append(write).open(path)?;
    if write {
        file.try_lock().map_err(|_| invalid())?
    }
    regular(&file)?;
    let mut head = [0; MAGIC.len()];
    file.read_exact(&mut head)?;
    if head != MAGIC {
        return Err(invalid());
    }
    Ok(Some(file))
}
fn timestamp(t: OffsetDateTime) -> String {
    let seconds = t.offset().whole_seconds();
    let m = seconds.unsigned_abs() / 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}{:02}:{:02}",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        if seconds < 0 { '-' } else { '+' },
        m / 60,
        m % 60
    )
}
fn valid_time(s: &str) -> bool {
    if s.len() != 25 || !s.is_ascii() {
        return false;
    }
    let parsed = (|| -> Option<OffsetDateTime> {
        let day = Date::from_calendar_date(
            s[..4].parse().ok()?,
            s[5..7].parse::<u8>().ok()?.try_into().ok()?,
            s[8..10].parse().ok()?,
        )
        .ok()?;
        let clock = Time::from_hms(
            s[11..13].parse().ok()?,
            s[14..16].parse().ok()?,
            s[17..19].parse().ok()?,
        )
        .ok()?;
        let sign = if s.as_bytes()[19] == b'-' { -1 } else { 1 };
        let zone = UtcOffset::from_hms(
            sign * s[20..22].parse::<i8>().ok()?,
            sign * s[23..25].parse::<i8>().ok()?,
            0,
        )
        .ok()?;
        Some(day.with_time(clock).assume_offset(zone))
    })();
    parsed.is_some_and(|t| t.year() >= 1970 && timestamp(t) == s)
}
// Code de contrôle des erreurs d'écriture. La confidentialité repose sur le
// schéma fermé et la reconstruction des champs, jamais sur cette somme.
fn checksum(text: &str) -> u16 {
    let (mut a, mut b) = (0u16, 0u16);
    for c in text.bytes() {
        a = (a + c as u16) % 255;
        b = (b + a) % 255;
    }
    b * 256 + a
}
fn number(code: Option<u16>) -> String {
    code.map_or_else(|| "-".into(), |n| n.to_string())
}
fn line(date: &str, phase: &str, status: &str, ms: u128, code: Option<u16>) -> Option<String> {
    if !PHASES.contains(&phase) || !STATES.contains(&status) || !valid_time(date) {
        return None;
    }
    let base = format!("{date}|{phase}|{status}|{ms}|{}", number(code));
    Some(format!("{base}|{:04x}\n", checksum(&base)))
}
fn display(bytes: &[u8]) -> Option<String> {
    if bytes.len() > 128 || !bytes.ends_with(b"\n") {
        return None;
    }
    let s = std::str::from_utf8(bytes).ok()?;
    let mut parts = s.split('|');
    let (date, phase, status) = (parts.next()?, parts.next()?, parts.next()?);
    let ms = parts.next()?.parse::<u128>().ok()?;
    let code = match parts.next()? {
        "-" => None,
        n => Some(n.parse::<u16>().ok()?),
    };
    if line(date, phase, status, ms, code)? != s {
        return None;
    }
    Some(format!(
        "{date}  {phase}  {status}  {ms} ms  {}",
        code.map_or_else(|| "–".into(), |c| format!("code {c}"))
    ))
}
fn append(base: &Path, text: &str, limit: u64) -> io::Result<()> {
    let dir = directory(base, true)?;
    let path = dir.join(ACTIVE);
    if let Some(mut log) = existing(&path, true)? {
        if log.metadata()?.len() + text.len() as u64 <= limit {
            return log.write_all(text.as_bytes());
        }
        let old = dir.join(OLD);
        let _previous = existing(&old, false)?;
        fs::rename(&path, old)?;
    }
    let mut log = fresh(&path)?;
    log.write_all(MAGIC)?;
    log.write_all(text.as_bytes())
}
/// Ne jamais interrompre une opération WAPT en cas d'échec du journal local.
pub fn event(phase: &str, status: &str, ms: u128, code: Option<u16>) {
    if std::env::var("WAPTEXT_NO_LOG")
        .is_ok_and(|s| matches!(s.to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes"))
    {
        return;
    }
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    if let (Ok(base), Some(text), Ok(_guard)) = (
        local(),
        line(&timestamp(now), phase, status, ms, code),
        LOCK.lock(),
    ) {
        let _ = append(&base, &text, LIMIT);
    }
}

fn recent(dir: &Path) -> io::Result<String> {
    let mut lines = Vec::new();
    for file in [ACTIVE, OLD] {
        if let Some(log) = existing(&dir.join(file), false)? {
            let mut raw = Vec::new();
            log.take(LIMIT).read_to_end(&mut raw)?;
            lines.extend(
                raw.split_inclusive(|b| *b == b'\n')
                    .rev()
                    .filter_map(display)
                    .take(LINES - lines.len()),
            );
        }
        if lines.len() == LINES {
            break;
        }
    }
    lines.reverse();
    Ok(lines.join("\r\n"))
}
pub fn read() -> Result<Value, String> {
    let _guard = LOCK.lock().map_err(|_| ERROR)?;
    let dir = local()
        .and_then(|b| directory(&b, false))
        .map_err(|_| ERROR)?;
    let text = recent(&dir).map_err(|_| ERROR)?;
    Ok(json!({"text":text,"path":dir.join(ACTIVE)}))
}
fn copy_text(dir: &Path, now: OffsetDateTime) -> io::Result<PathBuf> {
    let text = recent(dir)?;
    let prefix = format!(
        "WAPTEXT-{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year(),
        now.month() as u8,
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    for i in 0..10000 {
        let path = dir.join(format!("{prefix}-{i:03}.txt"));
        match fresh(&path) {
            Ok(mut file) => {
                file.write_all(b"WAPTEXT 3.5-33 | Windows x64 | Heure locale et decalage UTC, etape, statut, duree, code\r\n")?;
                file.write_all(text.as_bytes())?;
                file.sync_all()?;
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(invalid())
}
pub fn export() -> Result<Value, String> {
    let _guard = LOCK.lock().map_err(|_| ERROR)?;
    let dir = local()
        .and_then(|b| directory(&b, true))
        .map_err(|_| ERROR)?;
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let path = copy_text(&dir, now).map_err(|_| ERROR)?;
    Ok(json!({"path":path,"message":"Copie du journal technique enregistrée."}))
}
#[cfg(windows)]
pub fn reveal() -> Result<Value, String> {
    let dir = local()
        .and_then(|b| directory(&b, true))
        .map_err(|_| ERROR)?;
    crate::desktop::open_directory(&dir)?;
    Ok(json!({"message":"Ouverture du dossier des journaux demandée."}))
}
#[cfg(not(windows))]
pub fn reveal() -> Result<Value, String> {
    Err("L’Explorateur Windows est requis.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const DATE: &str = "2026-12-28T15:22:05+01:00";
    fn scratch() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "wx-diag-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&d).unwrap();
        d
    }
    #[test]
    fn allowlist_roundtrip() {
        for p in PHASES {
            for s in STATES {
                let raw = line(DATE, p, s, 127, Some(401)).unwrap();
                assert!(display(raw.as_bytes())
                    .unwrap()
                    .contains("127 ms  code 401"));
            }
        }
        for bad in [
            "nom réel",
            "LOGIN",
            "tls|secret",
            "https://secret",
            "login\nmot_de_passe",
            "",
        ] {
            assert!(line(DATE, bad, "ok", 1, None).is_none());
            assert!(line(DATE, "login", bad, 1, None).is_none());
        }
        let raw = line(DATE, "login", "ok", 1, None).unwrap();
        for bad in [
            raw.replace("ok", "denied"),
            raw.replace("2026", "2025"),
            raw.replace("login", "autre"),
            raw.trim_end().into(),
            "contenu privé\n".into(),
        ] {
            assert!(display(bad.as_bytes()).is_none())
        }
        assert!(!valid_time("2026-02-31T12:00:00+02:00"));
        assert!(!valid_time("2026-01-31T12:00:00+99:99"));
    }
    /// Un programme lancé au même moment par un autre essai hérite un instant du
    /// journal ouvert et de son verrou. L’ajout refusé n’a rien écrit : il se refait.
    fn add(base: &Path, text: &str, limit: u64) {
        for _ in 0..200 {
            if append(base, text, limit).is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        append(base, text, limit).unwrap()
    }
    #[test]
    fn rotation_and_export() {
        let base = scratch();
        let dir = directory(&base, false).unwrap();
        assert_eq!(recent(&dir).unwrap(), "");
        assert!(!dir.exists());
        let raw = line(DATE, "init", "start", 0, None).unwrap();
        let cap = (MAGIC.len() + raw.len() + 4) as u64;
        for i in 0..3 {
            add(&base, &line(DATE, "init", "start", i, None).unwrap(), cap)
        }
        let text = recent(&dir).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(!text.contains("0 ms"));
        assert!(text.contains("1 ms"));
        let mut f = OpenOptions::new()
            .append(true)
            .open(dir.join(ACTIVE))
            .unwrap();
        f.write_all(b"INTERDIT\nx|login|ok|0|123|bad\n").unwrap();
        drop(f);
        assert_eq!(recent(&dir).unwrap(), text);
        for n in 0..520 {
            add(&base, &line(DATE, "hosts", "ok", n, None).unwrap(), LIMIT)
        }
        let now = OffsetDateTime::now_utc();
        let first = copy_text(&dir, now).unwrap();
        let next = copy_text(&dir, now).unwrap();
        assert_ne!(first, next);
        let text = fs::read_to_string(first).unwrap();
        assert_eq!(text.lines().count(), 501);
        assert!(text.lines().nth(1).unwrap().contains("20 ms"));
        assert!(text.lines().last().unwrap().contains("519 ms"));
        assert!(!text.contains("INTERDIT"));
        fs::remove_dir_all(base).unwrap()
    }
    #[test]
    fn no_foreign_file() {
        let base = scratch();
        let dir = directory(&base, true).unwrap();
        let path = dir.join(ACTIVE);
        fs::write(&path, "NE PAS TOUCHER").unwrap();
        assert!(recent(&dir).is_err());
        assert!(append(&base, "", LIMIT).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "NE PAS TOUCHER");
        fs::remove_file(&path).unwrap();
        let other = base.join("hors-journal");
        fs::write(&other, MAGIC).unwrap();
        fs::hard_link(&other, &path).unwrap();
        assert!(recent(&dir).is_err());
        assert!(append(&base, "texte", LIMIT).is_err());
        fs::remove_file(path).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&other, dir.join(ACTIVE)).unwrap();
            assert!(recent(&dir).is_err());
            assert!(append(&base, "texte", LIMIT).is_err());
            fs::remove_dir_all(&dir).unwrap();
            std::os::unix::fs::symlink(&base, &dir).unwrap();
            assert!(directory(&base, true).is_err())
        }
        fs::remove_dir_all(base).unwrap();
    }
}
