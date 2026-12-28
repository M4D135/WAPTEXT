//! Lecture locale bornée et remplacement dans le même répertoire.
//! Les noms de chemins sensibles ne viennent pas du contenu du menu.
use super::Result;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use time::OffsetDateTime;
const UNSAFE: &str = "Fichier ou dossier de profil redirigé ou invalide. Aucune modification.";
const IO: &str = "Fichier inaccessible. Vérifiez le profil et les droits en écriture.";
const WRITE: &str =
    "Échec du remplacement du fichier. Fermez la console WAPT et vérifiez les droits.";
pub const CHANGED: &str =
    "Le fichier INI a changé pendant la préparation. Relancez la mise à jour.";

fn link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}
fn path(p: &Path) -> Result<()> {
    if !p.is_absolute()
        || p.components().any(|c| matches!(c, Component::ParentDir))
        || p.to_str().is_none()
    {
        return Err(UNSAFE.into());
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(p.components().next(),Some(Component::Prefix(d)) if matches!(d.kind(),Prefix::Disk(_)))
            || p.components().any(
                |c| matches!(c,Component::Normal(part) if part.to_string_lossy().contains(':')),
            )
        {
            return Err(UNSAFE.into());
        }
    }
    Ok(())
}
pub fn exists(p: &Path) -> Result<bool> {
    path(p)?;
    for item in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = match fs::symlink_metadata(item) {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            Err(_) => return Err(IO.into()),
        };
        if link(&m) || (p != item && !m.is_dir()) {
            return Err(UNSAFE.into());
        }
    }
    Ok(true)
}
pub fn folder(p: &Path) -> Result<()> {
    if !exists(p)? {
        fs::create_dir(p).map_err(|_| IO)?
    }
    if !exists(p)? || !p.is_dir() {
        return Err(UNSAFE.into());
    }
    Ok(())
}
fn check(file: &File) -> Result<()> {
    let m = file.metadata().map_err(|_| IO)?;
    if !m.is_file() || link(&m) {
        return Err(UNSAFE.into());
    }
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info).map_err(|_| IO)?;
        if info.nNumberOfLinks != 1 {
            return Err(UNSAFE.into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(UNSAFE.into());
        }
    }
    Ok(())
}
fn options() -> OpenOptions {
    let mut op = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ,
        };
        op.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        op.mode(0o600);
        #[cfg(target_os = "linux")]
        op.custom_flags(0o400000);
    }
    op
}
fn open(p: &Path) -> Result<File> {
    if !exists(p)? || !p.is_file() {
        return Err(IO.into());
    }
    let file = options().read(true).open(p).map_err(|_| IO)?;
    check(&file)?;
    Ok(file)
}
pub fn read(p: &Path, limit: usize) -> Result<Vec<u8>> {
    let f = open(p)?;
    let mut data = Vec::new();
    f.take((limit + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| IO)?;
    if data.len() > limit {
        return Err("Fichier de menu trop volumineux.".into());
    }
    Ok(data)
}
pub fn lock(p: &Path) -> Result<File> {
    let mut options = options();
    if !exists(p)? {
        options.create_new(true);
    }
    let f = options
        .read(true)
        .write(true)
        .open(p)
        .map_err(|_| "Synchronisation de profil déjà active ou inaccessible.")?;
    check(&f)?;
    f.try_lock()
        .map_err(|_| "Synchronisation de profil déjà active.")?;
    Ok(f)
}
pub fn suffix() -> String {
    let t = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let nonce = RandomState::new().hash_one(t.unix_timestamp_nanos());
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}-{nonce:016x}",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        t.millisecond()
    )
}
pub fn create(p: &Path, data: &[u8]) -> Result<()> {
    if exists(p)? {
        return Err("Le fichier de sauvegarde existe déjà.".into());
    }
    let mut f = options()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|_| IO)?;
    let written = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    if written.is_err() || !read(p, data.len()).is_ok_and(|v| v == data) {
        let _ = fs::remove_file(p);
        return Err(
            "Échec du contrôle de l’écriture de la sauvegarde ou du fichier temporaire.".into(),
        );
    }
    Ok(())
}
fn replace(p: &Path, temp: &Path) -> Result<()> {
    #[cfg(windows)]
    unsafe {
        use windows::{
            core::{HSTRING, PCWSTR},
            Win32::Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS},
        };
        ReplaceFileW(
            &HSTRING::from(p.as_os_str()),
            &HSTRING::from(temp.as_os_str()),
            PCWSTR::null(),
            REPLACE_FILE_FLAGS(0),
            None,
            None,
        )
        .map_err(|_| WRITE.to_owned())
    }
    #[cfg(not(windows))]
    {
        fs::rename(temp, p).map_err(|_| WRITE.to_owned())
    }
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
pub fn atomic(
    p: &Path,
    old: &[u8],
    new: &[u8],
    before: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let tmp = p.with_file_name(format!(".waptext-{}.tmp", suffix()));
    create(&tmp, new)?;
    let tmp = Scratch(tmp);
    let hold = open(p)?;
    #[cfg(unix)]
    {
        hold.try_lock().map_err(|_| CHANGED)?;
        fs::set_permissions(&tmp.0, hold.metadata().map_err(|_| IO)?.permissions())
            .map_err(|_| IO)?;
    }
    if read(p, old.len()).as_deref() != Ok(old) {
        return Err(CHANGED.into());
    }
    before(&tmp.0)?;
    if read(p, old.len()).as_deref() != Ok(old) || read(&tmp.0, new.len()).as_deref() != Ok(new) {
        return Err(CHANGED.into());
    }
    let result = replace(p, &tmp.0);
    drop(hold);
    result
}
pub fn save(p: &Path, bytes: &[u8]) -> Result<()> {
    if !exists(p)? {
        return create(p, bytes);
    }
    let old = read(p, 1024 * 1024)?;
    if old != bytes {
        atomic(p, &old, bytes, |_| Ok(()))?
    }
    Ok(())
}
pub fn log(dir: &Path, status: &str) -> Result<()> {
    let path = dir.join("Menu.log");
    let mut old = if exists(&path)? {
        read(&path, 1024 * 1024)?
    } else {
        vec![]
    };
    if old.len() > 256 * 1024 {
        save(&dir.join("Menu.log.1"), &old)?;
        old.clear()
    }
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    old.extend(
        format!(
            "[{} {:02}:{:02}:{:02}] {status}\r\n",
            now.date(),
            now.hour(),
            now.minute(),
            now.second()
        )
        .as_bytes(),
    );
    save(&path, &old)
}

#[cfg(windows)]
pub fn busy() -> Result<bool> {
    use windows::Win32::{
        Foundation::{CloseHandle, ERROR_NO_MORE_FILES},
        Security::{
            CheckTokenMembership, CreateWellKnownSid, WinLocalServiceSid, WinLocalSystemSid,
            WinNetworkServiceSid, PSID,
        },
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
            RemoteDesktop::ProcessIdToSessionId,
            Threading::GetCurrentProcessId,
        },
    };
    const WHO: &str = "Session Windows interactive requise.";
    const SNAP: &str = "Impossible de vérifier si la console WAPT est fermée.";
    unsafe {
        let mut sid = 0;
        ProcessIdToSessionId(GetCurrentProcessId(), &mut sid).map_err(|_| WHO)?;
        if sid == 0 {
            return Err(WHO.into());
        }
        for account in [WinLocalSystemSid, WinLocalServiceSid, WinNetworkServiceSid] {
            let mut buf = [0u32; 32];
            let mut size = std::mem::size_of_val(&buf) as u32;
            let ptr = PSID(buf.as_mut_ptr().cast());
            let mut member = windows::core::BOOL::default();
            CreateWellKnownSid(account, None, Some(ptr), &mut size).map_err(|_| WHO)?;
            CheckTokenMembership(None, ptr, &mut member).map_err(|_| WHO)?;
            if member.as_bool() {
                return Err(WHO.into());
            }
        }
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|_| SNAP)?;
        let result = (|| -> Result<bool> {
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            Process32FirstW(snap, &mut e).map_err(|_| SNAP)?;
            loop {
                let len = e
                    .szExeFile
                    .iter()
                    .position(|v| *v == 0)
                    .unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..len])
                    .eq_ignore_ascii_case("waptconsole.exe")
                {
                    let mut process_sid = 0;
                    ProcessIdToSessionId(e.th32ProcessID, &mut process_sid).map_err(|_| SNAP)?;
                    if process_sid == sid {
                        return Ok(true);
                    }
                }
                if let Err(e) = Process32NextW(snap, &mut e) {
                    if e.code() != ERROR_NO_MORE_FILES.to_hresult() {
                        return Err(SNAP.into());
                    }
                    return Ok(false);
                }
            }
        })();
        let _ = CloseHandle(snap);
        result
    }
}
#[cfg(not(windows))]
pub fn busy() -> Result<bool> {
    Ok(false)
}
