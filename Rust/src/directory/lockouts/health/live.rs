//! Diagnostic manuel. Les noms sont ceux du localisateur validés par RootDSE.
//! Jamais de démarrage de service ni de demande de réplication.
use super::*;
use std::ffi::c_void;
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::{FILETIME, HANDLE},
        Networking::ActiveDirectory::*,
        System::Services::*,
    },
};

struct Service(SC_HANDLE);
impl Drop for Service {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}
struct Bind(HANDLE);
impl Drop for Bind {
    fn drop(&mut self) {
        unsafe {
            let _ = DsUnBindW(&self.0);
        }
    }
}
struct Neighbors(*mut c_void);
impl Drop for Neighbors {
    fn drop(&mut self) {
        unsafe {
            DsReplicaFreeInfo(DS_REPL_INFO_NEIGHBORS, self.0);
        }
    }
}

fn services(target: &HSTRING, check: &dyn Fn() -> Result<()>) -> Result<Vec<Value>> {
    let manager =
        unsafe { OpenSCManagerW(target, PCWSTR::null(), SC_MANAGER_CONNECT) }.map(Service);
    let mut list = Vec::new();
    for key in ["NTDS", "Netlogon", "Kdc", "DNS", "DFSR", "W32Time"] {
        check()?;
        let read = || -> windows::core::Result<u32> {
            let handle = manager.as_ref().map_err(Clone::clone)?;
            let name = HSTRING::from(key);
            let svc = Service(unsafe { OpenServiceW(handle.0, &name, SERVICE_QUERY_STATUS) }?);
            let mut status = SERVICE_STATUS::default();
            unsafe { QueryServiceStatus(svc.0, &mut status) }?;
            Ok(status.dwCurrentState.0)
        };
        let state = match read() {
            Ok(4) => "En cours",
            Ok(1) => "Arrêté",
            Ok(7) => "En pause",
            Ok(2 | 3 | 5 | 6) => "En transition",
            Err(e) if e.code().0 as u32 == 0x80070005 => "Accès refusé",
            Err(e) if e.code().0 as u32 == 0x80070424 => "Non installé",
            _ => "Inconnu",
        };
        list.push(json!({"name":key,"status":state}));
    }
    Ok(list)
}

fn date(t: FILETIME) -> Option<String> {
    let ticks = ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    let seconds = (ticks / 10_000_000).checked_sub(11_644_473_600)?;
    time::OffsetDateTime::from_unix_timestamp(seconds.try_into().ok()?)
        .ok()
        .map(precise_utc)
}
fn replication(dc: &str) -> Value {
    let mut binding = HANDLE::default();
    let name = HSTRING::from(dc);
    if unsafe { DsBindW(&name, PCWSTR::null(), &mut binding) } != 0 || binding.is_invalid() {
        return Value::Null;
    }
    let binding = Bind(binding);
    let partition = HSTRING::from(active().root.as_str());
    let mut raw = std::ptr::null_mut();
    if unsafe {
        DsReplicaGetInfoW(
            binding.0,
            DS_REPL_INFO_NEIGHBORS,
            &partition,
            None,
            &mut raw,
        )
    } != 0
        || raw.is_null()
    {
        return Value::Null;
    }
    let owner = Neighbors(raw);
    let header = owner.0.cast::<DS_REPL_NEIGHBORSW>();
    // La structure Windows porte un tableau de longueur variable. Aucune
    // référence au premier élément quand le nombre de voisins est nul.
    let count = unsafe { (*header).cNumNeighbors } as usize;
    if count > 256 {
        return Value::Null;
    }
    let entries = unsafe { std::ptr::addr_of!((*header).rgNeighbor).cast::<DS_REPL_NEIGHBORW>() };
    let mut links = Vec::new();
    for i in 0..count {
        let n = unsafe { &*entries.add(i) };
        let name = if n.pszSourceDsaAddress.is_null() {
            None
        } else {
            unsafe { n.pszSourceDsaAddress.to_string() }.ok()
        };
        links.push(
            json!({"partner":name.filter(|s|s.len()<=255&&!s.chars().any(char::is_control)),
          "failures":n.cNumConsecutiveSyncFailures,"code":n.dwLastSyncResult,
          "success":date(n.ftimeLastSyncSuccess),"attempt":date(n.ftimeLastSyncAttempt)}),
        );
    }
    Value::Array(links)
}

pub(super) fn diagnose(
    snapshot: &mut Value,
    requested: &[Value],
    check: &dyn Fn() -> Result<()>,
) -> Result<()> {
    let available = snapshot["rows"].as_array_mut().ok_or(REFUSED)?;
    for v in requested {
        let name = v.as_str().ok_or(REFUSED)?;
        if !controller(name, &active().domain)
            || !available
                .iter()
                .any(|r| r["available"] == true && r["source"] == name)
        {
            return Err(REFUSED.into());
        }
    }
    for row in available {
        if !requested.contains(&row["source"]) {
            continue;
        }
        check()?;
        let dc = row["source"].as_str().ok_or(REFUSED)?.to_owned();
        row["services"] = Value::Array(services(&HSTRING::from(format!(r"\\{dc}")), check)?);
        check()?;
        row["neighbors"] = replication(&dc);
        check()?;
    }
    Ok(())
}
