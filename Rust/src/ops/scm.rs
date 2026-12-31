//! Consultation seule de waptservice. Ce module n’ouvre aucun droit de commande
//! et ne réessaie jamais une lecture avec un autre compte.
use super::*;

fn state(code: u32) -> &'static str {
    match code {
        1 => "Arrêté",
        2 => "Démarrage en cours",
        3 => "Arrêt en cours",
        4 => "En cours d’exécution",
        5 => "Reprise en cours",
        6 => "Mise en pause",
        7 => "En pause",
        _ => "État non renseigné",
    }
}

fn mode(code: u32) -> &'static str {
    match code {
        0 => "Au démarrage initial",
        1 => "Au démarrage du système",
        2 => "Automatique",
        3 => "Manuel",
        4 => "Désactivé",
        _ => "Mode non renseigné",
    }
}

fn failure(stage: &str, code: u32) -> String {
    let detail = match code {
        5 | 65 => "Accès refusé. Vérifiez les droits du compte actif sur ce poste.",
        53 | 67 | 1722 | 1726 => {
            "Poste ou service RPC inaccessible. Vérifiez le réseau, le nom et le pare-feu."
        }
        1060 => "Service waptservice introuvable sur ce poste.",
        1219 => "Une connexion existe déjà sous un autre compte. Aucune connexion supprimée.",
        1326 => "Authentification refusée. Vérifiez le profil dans Comptes.",
        _ => "Lecture de l’état du service impossible.",
    };
    format!("{stage} · code {code} · {detail}")
}

fn same_machine(target: &str, reported: &str, domain: &str) -> bool {
    let profile = crate::enterprise::active();
    let domain = if !profile.netbios.is_empty() && domain.eq_ignore_ascii_case(&profile.netbios) {
        profile.domain.as_str()
    } else {
        domain
    };
    short(target).eq_ignore_ascii_case(reported)
        && domain_ok(domain)
        && target
            .split_once('.')
            .is_none_or(|(_, d)| d.eq_ignore_ascii_case(domain))
}

// Les bornes et la terminaison doivent rester dans le tampon fourni à Windows.
// Le résultat ne contient que le chemin validé, jamais les arguments de service.
fn binary_path(buffer: &[u16], offset: usize) -> Option<String> {
    let part = buffer.get(offset..)?;
    let len = part.iter().position(|v| *v == 0)?;
    let value = zeroize::Zeroizing::new(String::from_utf16(&part[..len]).ok()?);
    support::executable(&value).map(str::to_owned)
}

#[cfg(windows)]
mod native {
    use super::*;
    use windows::{
        core::{w, HSTRING, PCWSTR, PWSTR},
        Win32::{NetworkManagement::NetManagement::*, System::Services::*},
    };
    struct Handle(SC_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
        }
    }
    struct Buffer(*mut u8);
    impl Drop for Buffer {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = NetApiBufferFree(Some(self.0.cast()));
                }
            }
        }
    }
    fn check_host(host: &HSTRING, target: &str) -> Res<String> {
        let mut info = Buffer(std::ptr::null_mut());
        let mut domain = PWSTR::null();
        let mut status = NETSETUP_JOIN_STATUS::default();
        unsafe {
            let code = NetWkstaGetInfo(host, 100, Some(&mut info.0));
            if code != 0 {
                return Err(failure("Identité Windows", code));
            }
            if info.0.is_null() {
                return Err(MISMATCH.into());
            }
            let pc = (*info.0.cast::<WKSTA_INFO_100>()).wki100_computername;
            let code = NetGetJoinInformation(host, &mut domain, &mut status);
            let _domain = Buffer(domain.0.cast());
            if code != 0 {
                return Err(failure("Domaine Windows", code));
            }
            if status != NetSetupDomainName
                || pc.is_null()
                || domain.is_null()
            {
                return Err(MISMATCH.into());
            }
            let domain = domain.to_string().map_err(|_| MISMATCH)?;
            if !same_machine(target, &pc.to_string().map_err(|_| MISMATCH)?, &domain) {
                return Err(MISMATCH.into());
            }
            Ok(domain)
        }
    }
    /// Domaine du poste, rendu seulement quand son nom et son domaine sont ceux attendus.
    pub(in super::super) fn joined(target: &str) -> Res<String> {
        check_host(&HSTRING::from(format!(r"\\{target}")), target)
    }
    fn error(e: windows::core::Error) -> String {
        failure("SCM", e.code().0 as u32 & 0xffff)
    }
    fn config(manager: &Handle) -> Res<(&'static str, String)> {
        let service = Handle(
            unsafe { OpenServiceW(manager.0, w!("waptservice"), SERVICE_QUERY_CONFIG) }
                .map_err(error)?,
        );
        // QUERY_SERVICE_CONFIGW impose un tampon aligné, de 8 Kio au maximum.
        let mut bytes = zeroize::Zeroizing::new(vec![0usize; 8192 / std::mem::size_of::<usize>()]);
        let config = bytes.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        let mut required = 0;
        unsafe { QueryServiceConfigW(service.0, Some(config), 8192, &mut required) }
            .map_err(error)?;
        let config = unsafe { &*config };
        let base = bytes.as_ptr() as usize;
        let path = (config.lpBinaryPathName.0 as usize)
            .checked_sub(base)
            .filter(|offset| {
                *offset >= std::mem::size_of::<QUERY_SERVICE_CONFIGW>()
                    && *offset < 8192
                    && *offset % 2 == 0
            })
            .and_then(|offset| {
                let units =
                    unsafe { std::slice::from_raw_parts(bytes.as_ptr().cast::<u16>(), 4096) };
                binary_path(units, offset / 2)
            })
            .unwrap_or_else(|| "Chemin indisponible".into());
        Ok((mode(config.dwStartType.0), path))
    }
    pub(super) fn local_binary() -> Option<String> {
        let manager = Handle(
            unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }.ok()?,
        );
        config(&manager).ok().map(|(_, path)| path)
    }
    pub(super) fn read(remote: Option<&str>) -> Res<Value> {
        let host = if let Some(target) = remote {
            let host = HSTRING::from(format!(r"\\{target}"));
            check_host(&host, target)?;
            Some(host)
        } else {
            None
        };
        let machine = host.as_ref().map_or(PCWSTR::null(), |h| PCWSTR(h.as_ptr()));
        let manager = Handle(
            unsafe { OpenSCManagerW(machine, PCWSTR::null(), SC_MANAGER_CONNECT) }
                .map_err(error)?,
        );
        let service = Handle(
            unsafe { OpenServiceW(manager.0, w!("waptservice"), SERVICE_QUERY_STATUS) }
                .map_err(error)?,
        );
        let mut status = SERVICE_STATUS::default();
        unsafe { QueryServiceStatus(service.0, &mut status) }.map_err(error)?;
        let current = state(status.dwCurrentState.0);
        match config(&manager) {
            Ok((kind, path)) => Ok(json!({"state":current,"mode":kind,"path":path})),
            Err(reason) => Ok(
                json!({"state":current,"mode":"Configuration inaccessible","path":reason,"warning":reason}),
            ),
        }
    }
}

pub(super) fn read(remote: Option<&str>) -> Res<Value> {
    #[cfg(windows)]
    {
        native::read(remote)
    }
    #[cfg(not(windows))]
    {
        let _ = remote;
        Err(WINDOWS.into())
    }
}

#[cfg(windows)]
pub(super) use native::joined;
#[cfg(windows)]
pub(super) fn local_binary() -> Option<String> {
    native::local_binary()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn etat_mode_et_droits_distincts() {
        assert_eq!(state(4), "En cours d’exécution");
        assert_eq!(state(1), "Arrêté");
        assert_eq!(mode(2), "Automatique");
        assert_eq!(mode(3), "Manuel");
        assert_eq!(mode(4), "Désactivé");
        assert!(failure("SCM", 5).contains("refusé"));
        assert!(failure("SCM", 1722).contains("RPC"));
        assert!(failure("SCM", 1060).contains("introuvable"));
    }
    #[test]
    fn poste_distant_et_domaine_concordants() {
        assert!(same_machine("PC-A.wxdemo.local", "pc-a", "WXDEMO"));
        assert!(same_machine("PC-A", "pc-a", "site.wxdemo.local"));
        assert!(!same_machine("PC-A.wxdemo.local", "pc-b", "WXDEMO"));
        assert!(!same_machine("PC-A.site.wxdemo.local", "pc-a", "WXDEMO"));
        assert!(!same_machine("PC-A", "pc-a", "autre.invalid"));
    }
    #[test]
    fn arguments_et_tampon_borne() {
        let mut b: Vec<_> = r#""C:\Program Files\wapt\waptservice.exe" --secret NE_PAS_RENDRE"#
            .encode_utf16()
            .collect();
        assert_eq!(binary_path(&b, 0), None);
        b.push(0);
        assert_eq!(
            binary_path(&b, 0),
            Some(r"C:\Program Files\wapt\waptservice.exe".into())
        );
        assert_eq!(binary_path(&b, usize::MAX), None);
        assert_eq!(binary_path(&b, b.len() - 1), None);
    }
}
