//! Win32. DPAPI par utilisateur, registre HKCU et appels locaux NetAPI.
use super::*;
use std::slice;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::{
    Foundation::{
        CloseHandle, LocalFree, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HANDLE, HLOCAL,
        WAIT_ABANDONED, WAIT_OBJECT_0,
    },
    NetworkManagement::NetManagement::*,
    Security::{Cryptography::*, *},
    System::{
        Com::CoCreateGuid,
        Registry::*,
        Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
    },
};
use zeroize::Zeroize;
const BOOK: PCWSTR = w!("Software\\DEMO00\\WaptExternalTools");
const NAME: PCWSTR = w!("Accounts");
const ERROR: &str = "Profil Windows inaccessible. Aucun compte modifié.";
const PROTECTION: &str =
    "Compte inaccessible dans ce profil Windows. Mettez à jour le mot de passe mémorisé.";
const LIMIT: usize = 1024 * 1024;
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
pub(super) struct Guard(Handle);
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0 .0);
        }
    }
}
pub(super) fn lock(kind: &str) -> Result<Guard> {
    let id = match kind {
        "Desk" => w!("Global\\DEMO00-WAPTEXT-DirectoryDesk"),
        "Accounts" => w!("Local\\DEMO00-WAPTEXT-Accounts"),
        "Rename" => w!("Global\\DEMO00-WAPTEXT-Rename"),
        "Move" => w!("Global\\DEMO00-WAPTEXT-Move"),
        _ => return Err(ERROR.into()),
    };
    unsafe {
        let h = Handle(CreateMutexW(None, false, id).map_err(|_| ERROR)?);
        if matches!(
            WaitForSingleObject(h.0, 3000),
            WAIT_OBJECT_0 | WAIT_ABANDONED
        ) {
            Ok(Guard(h))
        } else {
            Err("Opération déjà en cours. Réessayez.".into())
        }
    }
}
pub(super) fn read_book() -> Result<String> {
    unsafe {
        let mut size = 0u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            BOOK,
            NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        );
        if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            return Ok(String::new());
        }
        status.ok().map_err(|_| ERROR)?;
        if size < 2 || size % 2 != 0 || size as usize > LIMIT {
            return Err(ERROR.into());
        }
        let mut data = vec![0u16; size as usize / 2];
        RegGetValueW(
            HKEY_CURRENT_USER,
            BOOK,
            NAME,
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .map_err(|_| ERROR)?;
        if size < 2 || size % 2 != 0 || size as usize > 2 * data.len() {
            return Err(ERROR.into());
        }
        data.truncate(size as usize / 2);
        if data.pop() != Some(0) || data.contains(&0) {
            return Err(ERROR.into());
        }
        String::from_utf16(&data).map_err(|_| ERROR.into())
    }
}
pub(super) fn write_book(entries: &[Value]) -> Result<()> {
    let data: Vec<_> = json!({"Version":1,"Entries":entries})
        .to_string()
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    if data.len() > LIMIT {
        return Err("Carnet trop volumineux. Aucun changement enregistré.".into());
    }
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            BOOK,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|_| ERROR)?;
        let key = Key(key);
        RegSetValueExW(key.0, NAME, None, REG_SZ, Some(&data))
            .ok()
            .map_err(|_| ERROR.into())
    }
}
pub(super) fn new_id() -> Result<String> {
    Ok(format!(
        "{:032x}",
        unsafe { CoCreateGuid() }.map_err(|_| ERROR)?.to_u128()
    ))
}

struct Buffer(CRYPT_INTEGER_BLOB);
impl Buffer {
    fn bytes(&self) -> Result<&[u8]> {
        let n = self.0.cbData as usize;
        if self.0.pbData.is_null() || n == 0 || n > LIMIT {
            return Err(PROTECTION.into());
        }
        Ok(unsafe { slice::from_raw_parts(self.0.pbData, n) })
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        if !self.0.pbData.is_null() {
            unsafe {
                slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize).zeroize();
                let _ = LocalFree(Some(HLOCAL(self.0.pbData.cast())));
            }
        }
    }
}
pub(super) fn protect(password: &str) -> Result<String> {
    use std::fmt::Write;
    let mut raw = Zeroizing::new(
        password
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let input = CRYPT_INTEGER_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_mut_ptr(),
    };
    let mut output = Buffer(CRYPT_INTEGER_BLOB::default());
    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output.0,
        )
    }
    .map_err(|_| PROTECTION)?;
    let mut encoded = String::new();
    for b in output.bytes()? {
        let _ = write!(encoded, "{b:02x}");
    }
    Ok(encoded)
}
fn utf16(raw: &[u8]) -> Result<Zeroizing<String>> {
    if raw.len() % 2 != 0 || raw.len() > 65536 {
        return Err(PROTECTION.into());
    }
    let mut data = Zeroizing::new(
        raw.chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect::<Vec<_>>(),
    );
    if data.last() == Some(&0) {
        data.pop();
    }
    if data.is_empty() || data.contains(&0) {
        return Err(PROTECTION.into());
    }
    String::from_utf16(&data)
        .map(Zeroizing::new)
        .map_err(|_| PROTECTION.into())
}
pub(super) fn unprotect(encoded: &str) -> Result<Zeroizing<String>> {
    if !encoded.is_ascii() || encoded.len() % 2 != 0 || encoded.len() > LIMIT {
        return Err(PROTECTION.into());
    }
    let mut raw = (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).map_err(|_| PROTECTION))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_mut_ptr(),
    };
    let mut output = Buffer(CRYPT_INTEGER_BLOB::default());
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output.0,
        )
    }
    .map_err(|_| PROTECTION)?;
    utf16(output.bytes()?)
}
pub(super) fn delegated(raw: &[u8]) -> Result<Zeroizing<String>> {
    // Seule l’API DPAPI-NG de Windows décide si le contexte courant est
    // autorisé. Aucun autre compte, clé ou mode alternatif en cas de refus.
    let mut output = Buffer(CRYPT_INTEGER_BLOB::default());
    unsafe{NCryptUnprotectSecret(None,NCRYPT_SILENT_FLAG,raw,None,None,&mut output.0.pbData,&mut output.0.cbData)}
        .map_err(|_|"Windows a refusé la lecture protégée LAPS. Vérifiez la délégation et la connexion au domaine.")?;
    utf16(output.bytes().map_err(|_| NO_LAPS)?).map_err(|_| NO_LAPS.into())
}
fn wide(c: &Credential) -> Zeroizing<Vec<u16>> {
    Zeroizing::new(c.password.encode_utf16().chain([0]).collect())
}
fn logon(c: &Credential, network_only: bool) -> Result<Handle> {
    let (domain, user) = c.user.split_once('\\').unwrap_or(("", &c.user));
    let domain = HSTRING::from(domain);
    let username = HSTRING::from(user);
    let secret = wide(c);
    let mut token = HANDLE::default();
    let (kind, provider) = if network_only {
        (LOGON32_LOGON_NEW_CREDENTIALS, LOGON32_PROVIDER_WINNT50)
    } else {
        (LOGON32_LOGON_NETWORK, LOGON32_PROVIDER_DEFAULT)
    };
    unsafe {
        LogonUserW(
            &username,
            if domain.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(domain.as_ptr())
            },
            PCWSTR(secret.as_ptr()),
            kind,
            provider,
            &mut token,
        )
    }
    .map_err(|e| {
        format!(
            "Connexion Windows refusée ({}). Vérifiez le compte et l’accès au domaine.",
            e.code().0 & 0xffff
        )
    })?;
    Ok(Handle(token))
}
pub(super) fn check(c: &Credential) -> Result<()> {
    logon(c, false).map(drop)
}
pub(super) fn windows_user() -> String {
    crate::native::windows_user()
}

pub(super) fn with_user<T: Send>(
    credential: Option<&Credential>,
    run: impl FnOnce() -> Result<T> + Send,
) -> Result<T> {
    let Some(c) = credential else { return run() };
    // Fil non réutilisé : aucun appel d’interface ou au registre du technicien
    // ne doit hériter du contexte réseau choisi pour l’opération d’annuaire.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .spawn_scoped(scope, move || {
                let token = logon(c, true)?;
                unsafe { ImpersonateLoggedOnUser(token.0) }
                    .map_err(|_| "Compte Windows non utilisable pour cette opération.")?;
                let result = run();
                unsafe { RevertToSelf() }.map_err(|_| "Contexte temporaire Windows interrompu.")?;
                result
            })
            .map_err(|_| "Session d’annuaire indisponible.")?
            .join()
            .map_err(|_| "Opération d’annuaire interrompue.")?
    })
}
struct NetBuffer(*mut u8);
impl Drop for NetBuffer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = NetApiBufferFree(Some(self.0.cast()));
            }
        }
    }
}
pub(super) fn rename(machine: &Machine, target: &str, new: &str, cred: &Credential) -> Result<()> {
    let mismatch = "Identité ou domaine du poste distant différent du plan. Vérifiez le DNS.";
    if !valid_name(new) || !cred.domain_account() {
        return Err(CREDENTIAL.into());
    }
    permitted(true)?;
    let fqdn = format!("{target}.{}", active().domain);
    if !machine.dns.eq_ignore_ascii_case(&fqdn) {
        return Err(mismatch.into());
    }
    let host = HSTRING::from(format!(r"\\{fqdn}"));
    let mut wksta = NetBuffer(std::ptr::null_mut());
    let mut domain = PWSTR::null();
    let mut status = NETSETUP_JOIN_STATUS::default();
    unsafe {
        let code = NetWkstaGetInfo(&host, 100, Some(&mut wksta.0));
        if code != 0 || wksta.0.is_null() {
            return Err(format!("Identité distante non vérifiée. Vérifiez le réseau et vos droits Windows ({code})."));
        }
        let info = &*wksta.0.cast::<WKSTA_INFO_100>();
        if info.wki100_computername.is_null()
            || !info
                .wki100_computername
                .to_string()
                .map_err(|_| mismatch)?
                .eq_ignore_ascii_case(target)
        {
            return Err(mismatch.into());
        }
        let code = NetGetJoinInformation(&host, &mut domain, &mut status);
        let _owned = NetBuffer(domain.0.cast());
        if code != 0 || status != NetSetupDomainName || domain.is_null() {
            return Err(mismatch.into());
        }
        let name = domain.to_string().map_err(|_| mismatch)?;
        if !domain_matches(&name) {
            return Err(mismatch.into());
        }
        let secret = wide(cred);
        crate::effects::sending();
        let code = NetRenameMachineInDomain(
            &host,
            &HSTRING::from(new),
            &HSTRING::from(&cred.user),
            PCWSTR(secret.as_ptr()),
            NETSETUP_ACCT_CREATE.0,
        );
        if code != 0 {
            return Err(format!("Renommage non confirmé (Windows {code}). Vérifiez le poste et les droits de domaine avant tout nouvel essai."));
        }
    }
    Ok(())
}
