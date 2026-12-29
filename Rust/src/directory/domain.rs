//! Domaine de la machine, indépendant des fichiers importés.
#[cfg(all(windows, not(test)))]
pub(crate) fn detected() -> (String, String) {
    use windows::{core::PCWSTR, Win32::Networking::ActiveDirectory::*};
    unsafe {
        let mut buffer = std::ptr::null_mut();
        if DsRoleGetPrimaryDomainInformation(
            PCWSTR::null(),
            DsRolePrimaryDomainInfoBasic,
            &mut buffer,
        ) != 0
            || buffer.is_null()
        {
            return Default::default();
        }
        let info = &*(buffer as *const DSROLE_PRIMARY_DOMAIN_INFO_BASIC);
        let read = |s: windows::core::PWSTR| {
            if s.is_null() {
                String::new()
            } else {
                s.to_string().unwrap_or_default()
            }
        };
        let result = (
            read(info.DomainNameDns).to_ascii_lowercase(),
            read(info.DomainNameFlat).to_ascii_uppercase(),
        );
        DsRoleFreeMemory(buffer.cast());
        result
    }
}
pub(crate) fn trusted_dns(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.split('.').all(|t| {
            !t.is_empty()
                && t.len() <= 63
                && !t.starts_with('-')
                && !t.ends_with('-')
                && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}
