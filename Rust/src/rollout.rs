//! Intégration du pack machine. Les modifications du profil restent confiées
//! au gestionnaire exécuté dans la session interactive au niveau utilisateur.
use std::fs::{self, OpenOptions};
use std::os::windows::{
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{w, Interface, BSTR, HSTRING, PCWSTR, PWSTR};
use windows::Win32::{
    Foundation::{
        HANDLE, SCHED_S_TASK_HAS_NOT_RUN, SCHED_S_TASK_QUEUED, SCHED_S_TASK_RUNNING, VARIANT_FALSE,
        VARIANT_TRUE,
    },
    Storage::FileSystem::{
        GetFileInformationByHandle, MoveFileW, ReplaceFileW, BY_HANDLE_FILE_INFORMATION,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, REPLACE_FILE_FLAGS,
    },
    System::{Com::*, RemoteDesktop::*, TaskScheduler::*, Variant::VARIANT},
    UI::Shell::{
        FOLDERID_CommonPrograms, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
        SLGP_RAWPATH,
    },
};

type Result<T> = std::result::Result<T, String>;
const HOME: &str = r"C:\WXDEMOAPP\WAPTEXT";
const APP: &str = r"C:\WXDEMOAPP\WAPTEXT\WAPTEXT.exe";
const LEGACY: &str = r"C:\WXDEMOAPP\WAPTEXT\Ouvrir-WAPTEXT.cmd";
const MANAGER: &str = r"C:\WXDEMOAPP\WAPTEXT\WAPTEXT-Gestion.exe";
const BAD_PATH: &str = "Chemin de raccourci ou de programme inattendu, redirigé ou indisponible.";
const FOREIGN: &str = "Raccourci WAPTEXT tiers conservé.";
const SCHED: &str = "Planificateur Windows indisponible.";
const COM: &str = "Initialisation COM indisponible.";

struct Apartment;
impl Apartment {
    fn init(kind: COINIT) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, kind).ok().map_err(|_| COM)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn guid() -> Result<String> {
    unsafe { CoCreateGuid() }
        .map(|id| format!("{id:?}"))
        .map_err(|_| COM.into())
}
/// Refuser les redirections des dossiers et les liens physiques avant toute
/// manipulation. La vérification d'intégrité du pack relève du gestionnaire.
fn inspect(path: &Path) -> Result<Option<fs::File>> {
    if !path.is_absolute()
        || !matches!(path.components().next(), Some(std::path::Component::Prefix(d)) if matches!(d.kind(), std::path::Prefix::Disk(_)))
    {
        return Err(BAD_PATH.into());
    }
    for item in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = match fs::symlink_metadata(item) {
            Err(e) if item == path && e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(BAD_PATH.into()),
            Ok(m) => m,
        };
        if m.file_attributes() & 0x400 != 0
            || if item == path {
                !m.is_file()
            } else {
                !m.is_dir()
            }
        {
            return Err(BAD_PATH.into());
        }
    }
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .map_err(|_| BAD_PATH)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)
            .map_err(|_| BAD_PATH)?;
    }
    if info.nNumberOfLinks != 1 || info.dwFileAttributes & 0x410 != 0 {
        return Err(BAD_PATH.into());
    }
    Ok(Some(file))
}
fn known(target: &str, args: &str) -> bool {
    args.is_empty() && (target.eq_ignore_ascii_case(APP) || target.eq_ignore_ascii_case(LEGACY))
}
unsafe fn ours(path: &Path) -> Result<()> {
    let lnk: IShellLinkW =
        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|_| COM)?;
    let file: IPersistFile = lnk.cast().map_err(|_| COM)?;
    file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)
        .map_err(|_| FOREIGN)?;
    let mut target = vec![0u16; 32768];
    let mut args = vec![0u16; 32768];
    lnk.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
        .map_err(|_| FOREIGN)?;
    lnk.GetArguments(&mut args).map_err(|_| FOREIGN)?;
    let text = |v: &[u16]| {
        String::from_utf16(&v[..v.iter().position(|u| *u == 0).unwrap_or(v.len())])
            .map_err(|_| FOREIGN)
    };
    if !known(&text(&target)?, &text(&args)?) {
        return Err(FOREIGN.into());
    }
    Ok(())
}
unsafe fn save(path: &Path) -> windows::core::Result<()> {
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    link.SetPath(&HSTRING::from(APP))?;
    link.SetArguments(w!(""))?;
    link.SetWorkingDirectory(&HSTRING::from(HOME))?;
    link.SetDescription(w!("Tableau de bord, inventaire et rapports WAPT"))?;
    link.SetIconLocation(&HSTRING::from(APP), 0)?;
    let file: IPersistFile = link.cast()?;
    file.Save(&HSTRING::from(path.as_os_str()), true)
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
pub fn shortcut(remove: bool) -> Result<()> {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED)?;
    unsafe {
        let location = SHGetKnownFolderPath(&FOLDERID_CommonPrograms, KF_FLAG_DEFAULT, None)
            .map_err(|_| BAD_PATH)?;
        let value = location.to_string();
        CoTaskMemFree(Some(location.0.cast()));
        let folder = PathBuf::from(value.map_err(|_| BAD_PATH)?);
        let path = folder.join("WAPTEXT.lnk");
        let current = inspect(&path)?;
        if current.is_some() {
            ours(&path)?
        }
        if remove {
            if current.is_some() {
                fs::remove_file(path).map_err(|_| "Impossible de retirer le raccourci WAPTEXT.")?
            }
            return Ok(());
        }
        let _app = inspect(Path::new(APP))?.ok_or(BAD_PATH)?;
        let tmp = folder.join(format!("WAPTEXT-{}.lnk", guid()?));
        if inspect(&tmp)?.is_some() {
            return Err(BAD_PATH.into());
        }
        let tmp = Temporary(tmp);
        save(&tmp.0).map_err(|_| "Échec de préparation du raccourci.")?;
        let hold = inspect(&tmp.0)?.ok_or(BAD_PATH)?;
        ours(&tmp.0)?;
        // ReplaceFileW demande un accès exclusif au fichier de remplacement.
        drop(hold);
        let target = HSTRING::from(path.as_os_str());
        let source = HSTRING::from(tmp.0.as_os_str());
        if current.is_some() {
            let _check = inspect(&path)?.ok_or(BAD_PATH)?;
            ours(&path)?;
            ReplaceFileW(
                &target,
                &source,
                PCWSTR::null(),
                REPLACE_FILE_FLAGS(0),
                None,
                None,
            )
        } else {
            MoveFileW(&source, &target)
        }
        .map_err(|_| "Échec de publication du raccourci WAPTEXT.".into())
    }
}
struct WtsBuffer(*mut std::ffi::c_void);
impl Drop for WtsBuffer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WTSFreeMemory(self.0) }
        }
    }
}
const BAD_SESSION: &str = "Informations de session Windows indisponibles.";
unsafe fn query(id: u32, what: WTS_INFO_CLASS) -> Result<String> {
    let mut value = PWSTR::null();
    let mut size = 0;
    WTSQuerySessionInformationW(None, id, what, &mut value, &mut size).map_err(|_| BAD_SESSION)?;
    let _guard = WtsBuffer(value.0.cast());
    if size == 0 {
        return Ok(String::new());
    }
    if value.is_null() || size % 2 != 0 || size > 65536 {
        return Err(BAD_SESSION.into());
    }
    let wide = std::slice::from_raw_parts(value.0, (size / 2) as usize);
    let s = String::from_utf16(wide.strip_suffix(&[0]).unwrap_or(wide)).map_err(|_| BAD_SESSION)?;
    if s.chars().any(|c| c.is_control() || "\\/".contains(c)) {
        return Err(BAD_SESSION.into());
    }
    Ok(s)
}
unsafe fn sessions_active() -> Result<Vec<u32>> {
    let mut ptr = std::ptr::null_mut();
    let mut count = 0;
    WTSEnumerateSessionsW(None, 0, 1, &mut ptr, &mut count).map_err(|_| BAD_SESSION)?;
    let _guard = WtsBuffer(ptr.cast());
    if count == 0 {
        return Ok(vec![]);
    }
    if ptr.is_null() {
        return Err(BAD_SESSION.into());
    }
    let rows = std::slice::from_raw_parts(ptr, count as usize);
    Ok(rows
        .iter()
        .filter(|s| s.State == WTSActive && s.SessionId > 0 && s.SessionId <= i32::MAX as u32)
        .map(|s| s.SessionId)
        .collect())
}
unsafe fn principal(id: u32) -> Result<Option<String>> {
    let user = query(id, WTSUserName)?;
    // Bureau en cours d'ouverture, sans compte utilisateur établi.
    if user.is_empty() {
        return Ok(None);
    }
    let domain = query(id, WTSDomainName)?;
    account(&domain, &user).map(Some)
}
fn account(domain: &str, user: &str) -> Result<String> {
    if user.is_empty()
        || domain.is_empty()
        || domain.eq_ignore_ascii_case("NT AUTHORITY")
        || domain.eq_ignore_ascii_case("NT SERVICE")
    {
        return Err(BAD_SESSION.into());
    }
    Ok(format!(r"{domain}\{user}"))
}
/// On ne garde que les tâches créées avec TASK_CREATE. Une collision de nom
/// ne donne aucun droit de remplacer ou de supprimer la tâche préexistante.
struct Job {
    folder: ITaskFolder,
    name: BSTR,
    task: IRegisteredTask,
    registered: bool,
}
impl Job {
    fn erase(&mut self) -> bool {
        if self.registered {
            self.registered = unsafe { self.folder.DeleteTask(&self.name, 0) }.is_err();
        }
        !self.registered
    }
    unsafe fn complete(&self) -> windows::core::Result<Option<bool>> {
        let state = self.task.State()?;
        if state == TASK_STATE_RUNNING
            || state == TASK_STATE_QUEUED
            || self.task.LastRunTime()? <= 0.0
        {
            return Ok(None);
        }
        let status = self.task.LastTaskResult()?;
        if [
            SCHED_S_TASK_HAS_NOT_RUN.0,
            SCHED_S_TASK_RUNNING.0,
            SCHED_S_TASK_QUEUED.0,
        ]
        .contains(&status)
        {
            return Ok(None);
        }
        // Le code 10 signifie que l'attente de fermeture est confiée au profil.
        Ok(Some(state == TASK_STATE_READY && matches!(status, 0 | 10)))
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.erase();
    }
}

unsafe fn create_task(
    service: &ITaskService,
    folder: &ITaskFolder,
    name: &str,
    account: &str,
    retire: bool,
) -> windows::core::Result<Job> {
    let def = service.NewTask(0)?;
    let info = def.RegistrationInfo()?;
    info.SetDescription(&BSTR::from("WAPTEXT · Synchronisation ponctuelle du menu"))?;
    let owner = def.Principal()?;
    owner.SetUserId(&BSTR::from(account))?;
    owner.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
    owner.SetRunLevel(TASK_RUNLEVEL_LUA)?;
    let settings = def.Settings()?;
    settings.SetEnabled(VARIANT_TRUE)?;
    settings.SetAllowDemandStart(VARIANT_TRUE)?;
    settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
    settings.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;
    settings.SetExecutionTimeLimit(&BSTR::from("PT2M"))?;
    let exec: IExecAction = def.Actions()?.Create(TASK_ACTION_EXEC)?.cast()?;
    exec.SetPath(&BSTR::from(MANAGER))?;
    exec.SetWorkingDirectory(&BSTR::from(HOME))?;
    exec.SetArguments(&BSTR::from(if retire { "--retire" } else { "--session" }))?;
    let empty = VARIANT::default();
    let name = BSTR::from(name);
    let task = folder.RegisterTaskDefinition(
        &name,
        &def,
        TASK_CREATE.0,
        &VARIANT::from(account),
        &empty,
        TASK_LOGON_INTERACTIVE_TOKEN,
        &empty,
    )?;
    Ok(Job {
        folder: folder.clone(),
        name,
        task,
        registered: true,
    })
}
pub fn sessions(retire: bool) -> Result<()> {
    let _com = Apartment::init(COINIT_MULTITHREADED)?;
    unsafe {
        let ids = sessions_active()?;
        if ids.is_empty() {
            return Ok(());
        }
        let _program = inspect(Path::new(MANAGER))?.ok_or(BAD_PATH)?;
        let service: ITaskService =
            CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(|_| SCHED)?;
        let empty = VARIANT::default();
        service
            .Connect(&empty, &empty, &empty, &empty)
            .map_err(|_| SCHED)?;
        let folder = service.GetFolder(&BSTR::from(r"\")).map_err(|_| SCHED)?;
        let mut jobs = Vec::new();
        let mut failed = 0;
        let mut cleanup = 0;
        let deadline = Instant::now() + Duration::from_secs(20);
        for id in ids {
            if Instant::now() >= deadline {
                failed += 1;
                continue;
            }
            let account = match principal(id) {
                Ok(Some(user)) => user,
                Ok(None) => continue,
                Err(_) => {
                    failed += 1;
                    continue;
                }
            };
            let name = format!("DEMO00-WAPTEXT-{}", guid()?);
            let mut job = match create_task(&service, &folder, &name, &account, retire) {
                Ok(job) => job,
                Err(_) => {
                    failed += 1;
                    continue;
                }
            };
            if job
                .task
                .RunEx(
                    &empty,
                    TASK_RUN_USE_SESSION_ID.0,
                    id as i32,
                    &BSTR::from(account.as_str()),
                )
                .is_err()
            {
                failed += 1;
                if !job.erase() {
                    cleanup += 1
                }
            } else {
                jobs.push(job)
            }
        }
        // Un seul délai pour tous les bureaux, sans attente séquentielle.
        while !jobs.is_empty() && Instant::now() < deadline {
            std::thread::sleep(
                Duration::from_millis(250).min(deadline.saturating_duration_since(Instant::now())),
            );
            jobs.retain_mut(|j| {
                match j.complete() {
                    Ok(None) => return true,
                    Ok(Some(true)) => {}
                    _ => failed += 1,
                }
                if !j.erase() {
                    cleanup += 1
                }
                false
            });
        }
        let delayed = jobs.len();
        for j in &mut jobs {
            if !j.erase() {
                cleanup += 1
            }
        }
        if failed + delayed + cleanup > 0 {
            return Err(format!("Synchronisation partielle. {failed} échec(s), {delayed} délai(s) dépassé(s), {cleanup} retrait(s) de tâche à vérifier."));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn interactive_principals() {
        use super::*;
        assert_eq!(
            account("EXEMPLE", "utilisateur").unwrap(),
            r"EXEMPLE\utilisateur"
        );
        assert!(account("", "").is_err());
        assert!(account("NT AUTHORITY", "SYSTEM").is_err());
        assert!(account("NT SERVICE", "service").is_err());
    }
    #[test]
    fn only_known_empty_launchers() {
        use super::*;
        assert!(known(APP, ""));
        assert!(known(&LEGACY.to_lowercase(), ""));
        assert!(!known(APP, "--poste exemple"));
        assert!(!known(r"C:\Autre\WAPTEXT.exe", ""));
        assert!(!known(r"C:\WXDEMOAPP\WAPTEXT\WAPTEXT.exe.bak", ""));
    }
}
