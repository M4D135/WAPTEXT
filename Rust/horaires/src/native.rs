//! La seule action Windows autorisée est la demande normale de démarrage
//! ou d'arrêt de waptservice. Pas de modification de la configuration SCM.
use super::{activity, policy, Activity, Value, MAX};
use std::{
    fs::{self, File, OpenOptions},
    io::{Seek, SeekFrom, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        NetworkManagement::IpHelper::{
            GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
        },
        Networking::WinSock::AF_INET,
        System::{Com::CoTaskMemFree, Services::*, SystemInformation::GetLocalTime},
        UI::Shell::{FOLDERID_ProgramFilesX64, SHGetKnownFolderPath, KF_FLAG_DEFAULT},
    },
};

fn folder() -> Option<PathBuf> {
    let pf = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_ProgramFilesX64, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        PathBuf::from(dir.ok()?)
    };
    let root = pf.join("WAPTEXT-Horaires");
    let exe = root.join("Waptext-Horaires.exe");
    for path in [&root, &exe] {
        if fs::symlink_metadata(path).ok()?.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    let here = std::env::current_exe().ok()?.canonicalize().ok()?;
    if !here
        .as_os_str()
        .eq_ignore_ascii_case(exe.canonicalize().ok()?.as_os_str())
    {
        return None;
    }
    Some(root)
}

fn stamp() -> String {
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn due(policy: &Value) -> Result<bool, &'static str> {
    let t = unsafe { GetLocalTime() };
    policy::due(
        policy,
        if t.wDayOfWeek == 0 { 7 } else { t.wDayOfWeek },
        t.wHour,
        t.wMinute,
    )
    .map_err(|_| "horloge_indisponible")
}

fn record(log: &mut File, event: &'static str) -> std::io::Result<()> {
    let line = format!("{} {}\r\n", stamp(), event);
    if log.seek(SeekFrom::End(0))? + line.len() as u64 > MAX {
        log.set_len(0)?;
        log.rewind()?;
    }
    log.write_all(line.as_bytes())?;
    log.flush()
}

struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn status(service: &Handle) -> Result<SERVICE_STATUS_PROCESS, &'static str> {
    let mut result = SERVICE_STATUS_PROCESS::default();
    let mut needed = 0;
    unsafe {
        let buf = std::slice::from_raw_parts_mut(
            (&mut result as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
            std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
        );
        QueryServiceStatusEx(service.0, SC_STATUS_PROCESS_INFO, Some(buf), &mut needed)
            .map_err(|_| "etat_indisponible")?;
    }
    Ok(result)
}

// Vérifier que le port local appartient bien au service attendu avant toute lecture.
// Refus si la table a changé de taille ou si plusieurs sockets peuvent répondre.
fn listener() -> Option<u32> {
    let mut bytes = 0;
    unsafe {
        GetExtendedTcpTable(
            None,
            &mut bytes,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        );
    }
    if !(4..=1024 * 1024).contains(&bytes) {
        return None;
    }
    let mut table = vec![0u32; (bytes as usize).div_ceil(4)];
    if unsafe {
        GetExtendedTcpTable(
            Some(table.as_mut_ptr().cast()),
            &mut bytes,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    } != 0
    {
        return None;
    }
    let count = table[0] as usize;
    let size = std::mem::size_of::<MIB_TCPROW_OWNER_PID>() / 4;
    if count > (table.len() - 1) / size {
        return None;
    }
    let mut owner = None;
    for row in table[1..].chunks_exact(size).take(count) {
        // MIB_TCPROW_OWNER_PID a uniquement des champs DWORD.
        let entry = unsafe { row.as_ptr().cast::<MIB_TCPROW_OWNER_PID>().read_unaligned() };
        if u16::from_be(entry.dwLocalPort as u16) == 8088
            && matches!(
                entry.dwLocalAddr.to_ne_bytes(),
                [127, 0, 0, 1] | [0, 0, 0, 0]
            )
        {
            if owner.is_some() || entry.dwOwningPid == 0 {
                return None;
            }
            owner = Some(entry.dwOwningPid);
        }
    }
    owner
}

// Les distributions historiques placent l'agent directement sous NSSM.
// Accepter uniquement le service lui-même ou son fils direct, avec vérification
// des dates de création pour écarter un ancien PID réattribué.
fn child_of(owner: u32, service: u32) -> Option<u64> {
    use windows::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::{Diagnostics::ToolHelp::*, Threading::*},
    };
    fn created(pid: u32) -> Option<u64> {
        let mut start = FILETIME::default();
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let result = GetProcessTimes(
                process,
                &mut start,
                &mut FILETIME::default(),
                &mut FILETIME::default(),
                &mut FILETIME::default(),
            );
            let _ = CloseHandle(process);
            result.ok()?;
        }
        Some(((start.dwHighDateTime as u64) << 32) | start.dwLowDateTime as u64)
    }
    let stamp = created(owner)?;
    if owner == service {
        return Some(stamp);
    }
    if stamp < created(service)? {
        return None;
    }
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut entry);
        let mut valid = false;
        while more.is_ok() {
            if entry.th32ProcessID == owner {
                valid = entry.th32ParentProcessID == service;
                break;
            }
            more = Process32NextW(snap, &mut entry);
        }
        let _ = CloseHandle(snap);
        valid.then_some(stamp)
    }
}
fn source(pid: u32) -> Option<(u32, u64)> {
    let owner = listener()?;
    Some((owner, child_of(owner, pid)?))
}
// Schéma historique Tranquil IT, WAPT-archives, waptservice/waptservice.py,
// route /tasks.json et WaptTaskManager.tasks_status. Tout écart suspend l'arrêt.
fn probe() -> Option<Activity> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .into();
    let mut response = agent
        .get("http://127.0.0.1:8088/tasks.json")
        .header("Accept", "application/json")
        .header("Cache-Control", "no-cache")
        .call()
        .ok()?;
    if response.status() != 200
        || !response
            .headers()
            .get("content-type")?
            .to_str()
            .ok()?
            .split(';')
            .next()?
            .trim()
            .eq_ignore_ascii_case("application/json")
    {
        return None;
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_vec()
        .ok()?;
    Some(activity(&bytes))
}

type Event = Result<&'static str, &'static str>;

fn run(v: &Value, log: &mut File) -> Event {
    let desired = due(v)?;
    let manager = Handle(
        unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
            .map_err(|_| "scm_inaccessible")?,
    );
    let access = SERVICE_QUERY_STATUS | if desired { SERVICE_START } else { SERVICE_STOP };
    let svc = Handle(
        unsafe { OpenServiceW(manager.0, w!("waptservice"), access) }
            .map_err(|_| "service_inaccessible")?,
    );
    let initial = status(&svc)?;
    match (initial.dwCurrentState, desired) {
        (SERVICE_STOPPED, false) => return Ok("deja_arrete"),
        (SERVICE_RUNNING, true) => return Ok("deja_demarre"),
        (SERVICE_STOPPED, true) => {
            if !due(v)? {
                return Ok("creneau_change");
            }
            record(log, "demarrage_demande").map_err(|_| "journal_indisponible")?;
            unsafe { StartServiceW(svc.0, None) }.map_err(|_| "demarrage_refuse")?;
        }
        (SERVICE_RUNNING, false) => {
            let pid = initial.dwProcessId;
            if pid == 0 || initial.dwControlsAccepted & SERVICE_ACCEPT_STOP == 0 {
                return Ok("arret_non_accepte");
            }
            let endpoint = source(pid);
            if endpoint.is_none() {
                return Ok("port_agent_non_confirme");
            }
            for attempt in 0..2 {
                if attempt > 0 {
                    std::thread::sleep(Duration::from_secs(2));
                }
                if source(pid) != endpoint {
                    return Ok("port_agent_non_confirme");
                }
                let activity = probe();
                // Un changement de propriétaire durant une requête invalide les deux preuves.
                if source(pid) != endpoint {
                    return Ok("agent_change");
                }
                match activity {
                    Some(Activity::Idle) => {}
                    Some(Activity::Busy) => return Ok("arret_differe_taches"),
                    Some(Activity::Unknown) => return Ok("arret_differe_schema_inconnu"),
                    None => return Ok("arret_differe_agent_indisponible"),
                }
            }
            let check = status(&svc)?;
            if check.dwCurrentState != SERVICE_RUNNING
                || check.dwProcessId != pid
                || source(pid) != endpoint
                || check.dwControlsAccepted & SERVICE_ACCEPT_STOP == 0
            {
                return Ok("agent_change");
            }
            if due(v)? {
                return Ok("creneau_change");
            }
            record(log, "arret_demande").map_err(|_| "journal_indisponible")?;
            let mut out = SERVICE_STATUS::default();
            unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut out) }
                .map_err(|_| "arret_refuse")?;
        }
        _ => return Ok("transition_ou_pause"),
    }
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(250));
        match (status(&svc)?.dwCurrentState, desired) {
            (SERVICE_STOPPED, false) => return Ok("arret_confirme"),
            (SERVICE_RUNNING, true) => return Ok("demarrage_confirme"),
            _ => {}
        }
    }
    Ok("demande_acceptee_etat_a_revoir")
}

pub(super) fn tick() -> ExitCode {
    let Some(dir) = folder() else {
        return ExitCode::from(3);
    };
    // Un seul écrivain, y compris durant les vérifications et la demande SCM.
    let Ok(mut log) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .share_mode(1)
        .custom_flags(0x00200000)
        .open(dir.join("horaires.log"))
    else {
        return ExitCode::from(4);
    };
    if !log
        .metadata()
        .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0)
    {
        return ExitCode::from(4);
    }
    let result = super::open(&dir.join("horaires.json"))
        .map_err(|_| "strategie_inaccessible")
        .and_then(|file| {
            let v = super::read(&file).map_err(|_| "strategie_invalide")?;
            let res = run(&v, &mut log);
            drop(file);
            res
        });
    let (msg, exit) = match result {
        Ok(msg) => (msg, ExitCode::SUCCESS),
        Err(msg) => (msg, ExitCode::from(5)),
    };
    if record(&mut log, msg).is_err() {
        return ExitCode::from(4);
    }
    exit
}
