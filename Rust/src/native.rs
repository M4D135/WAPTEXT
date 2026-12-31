//! Sélecteurs de fichiers, jeton local et préférences du seul utilisateur courant.
//! Le format du profil API reste compatible avec les versions précédentes.
//! Aucun accès aux valeurs Accounts, Views ou Pins.
// Les essais gardent leur compte mémorisé ailleurs (`admin.rs`).
#![cfg_attr(all(windows, test), allow(dead_code, unused_imports))]
use serde_json::Value;

// Bits de SID_AND_ATTRIBUTES (winnt.h). Le groupe Administrateurs peut
// être présent uniquement pour les refus dans un jeton filtré par UAC.
fn administrator(attributes: Option<u32>) -> (bool, bool) {
    const SE_GROUP_ENABLED: u32 = 0x4;
    const SE_GROUP_USE_FOR_DENY_ONLY: u32 = 0x10;
    let enabled = attributes.is_some_and(|bits| {
        bits & (SE_GROUP_ENABLED | SE_GROUP_USE_FOR_DENY_ONLY) == SE_GROUP_ENABLED
    });
    (attributes.is_some(), enabled)
}

/// Le contrôleur ne s'exécute jamais sous l'identité d'un profil distant.
/// Aucun identifiant de groupe ni autre donnée du jeton ne quitte cette lecture.
pub(crate) fn windows_token() -> Value {
    #[cfg(windows)]
    let (user, (elevated, group)) = (windows_user(), win::process_rights());
    #[cfg(not(windows))]
    let (user, (elevated, group)) = ("", (None::<bool>, None::<(bool, bool)>));
    serde_json::json!({
        "user":user, "elevated":elevated,
        "localAdmin":group.map(|(member, _)| member),
        "adminEnabled":group.map(|(_, enabled)| enabled)
    })
}

const LIMIT: usize = 1024 * 1024;
const INVALID: &str = "Profil WAPT indisponible pour ce serveur et ce compte.";
fn identity(server: &str, user: &str) -> bool {
    let Some(address) = server.strip_prefix("https://") else {
        return false;
    };
    !address.is_empty()
        && !address.starts_with('/')
        && address.len() <= 4096
        && !address.contains(['?', '#', '@', '\\'])
        && !address.chars().any(|c| c.is_control() || c.is_whitespace())
        && !user.trim().is_empty()
        && user.len() <= 1024
        && !user.chars().any(char::is_control)
}
fn parse_profile(text: &str, server: &str, user: Option<&str>) -> Result<Value, String> {
    if text.len() > LIMIT {
        return Err(INVALID.into());
    }
    let data: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
    let login = data["user"].as_str().ok_or(INVALID)?;
    let encrypted = data["secret"].as_str().ok_or(INVALID)?;
    if data["server"].as_str() != Some(server)
        || !identity(server, login)
        || user.is_some_and(|expected| login != expected)
        || encrypted.len() < 40
        || encrypted.len() % 2 != 0
        || !encrypted.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(INVALID.into());
    }
    Ok(data)
}
fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() % 2 != 0 || text.is_empty() || !text.is_ascii() {
        return Err(INVALID.into());
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|_| INVALID.into()))
        .collect()
}
fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}
fn validate_choice(kind: &str, name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e);
    match kind {
        "cert" | "personal" => matches!(ext, Some("pem" | "crt" | "cer")),
        "client" => lower == "wapt-get.exe",
        "masterJson" => lower == "waptext-master.json",
        "masterZip" => lower == "waptext-configuration.zip",
        "sitesJson" | "adJson" | "linksJson" | "indexJson" | "displayJson" | "hostJson" => {
            ext == Some("json") && lower.len() > 5
        }
        "ini" => lower == "waptserver.ini",
        "pack" | "hours" | "folder" | "source" => true,
        "package" => ext == Some("wapt") && lower.len() > 5,
        "backup" => ext == Some("json") && lower.contains(".menu-"),
        "portable" => matches!(ext, Some("txt" | "json" | "csv")),
        "list" | "warranties" => matches!(ext, Some("tsv" | "txt" | "csv")),
        "text" => ext == Some("txt") && lower.len() > 4,
        "fleet" => ext == Some("csv") && lower.len() > 4,
        "save" => ext == Some("csv") && lower.len() > 4,
        "table" => ext == Some("csv") && lower.len() > 4,
        "pptx" | "xlsx" | "csv" | "html" | "pdf" => {
            ext == Some(kind) && lower.len() > kind.len() + 1
        }
        _ => false,
    }
}

#[cfg(windows)]
pub use win::{forget, password, pick, remember, saved_user, windows_user};
#[cfg(windows)]
pub(crate) use win::{recheck_library, reveal_export};
#[cfg(windows)]
pub(crate) use win::{seal_bytes, unseal_bytes};
#[cfg(windows)]
pub(crate) use win::{seal_directory, unseal_directory};
#[cfg(all(windows, not(test)))]
pub(crate) use win::{seal_receipts, seal_text, unseal_receipts, unseal_text, Presence};
#[cfg(windows)]
mod win {
    use super::*;
    use std::{
        fs,
        os::windows::fs::MetadataExt,
        path::{Component, PathBuf, Prefix},
        slice,
    };
    use windows::core::{w, PCWSTR, PWSTR};
    use windows::Win32::{
        Foundation::{LocalFree, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, HLOCAL},
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
        System::{Com::*, Registry::*, WindowsProgramming::GetUserNameW},
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    };
    const BASE: PCWSTR = w!("Software\\DEMO00\\WaptExternalTools");
    const NAME: PCWSTR = w!("ApiProfile");
    const REG_ERR: &str = "Préférence de connexion WAPT inaccessible dans ce profil Windows.";
    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
    fn read_profile(server: &str, user: Option<&str>) -> Result<Value, String> {
        let mut size = 0u32;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                BASE,
                NAME,
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
            .ok()
            .map_err(|_| INVALID)?;
            if size < 4 || size as usize > LIMIT || size % 2 != 0 {
                return Err(INVALID.into());
            }
            let mut buf = vec![0u16; size as usize / 2];
            RegGetValueW(
                HKEY_CURRENT_USER,
                BASE,
                NAME,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
            .ok()
            .map_err(|_| INVALID)?;
            if size < 4 || size % 2 != 0 {
                return Err(INVALID.into());
            }
            buf.truncate(size as usize / 2);
            if buf.pop() != Some(0) {
                return Err(INVALID.into());
            }
            parse_profile(
                &String::from_utf16(&buf).map_err(|_| INVALID)?,
                server,
                user,
            )
        }
    }

    /// Ne fait ni déchiffrement ni ouverture de session.
    pub fn saved_user(server: &str) -> Option<String> {
        Some(
            read_profile(server, None).ok()?["user"]
                .as_str()?
                .to_owned(),
        )
    }
    // DPAPI du profil, sans entropie facultative, comme ConvertFrom-SecureString
    // des profils Windows existants. Effacer les copies temporaires avant libération.
    struct Blob(CRYPT_INTEGER_BLOB);
    impl Drop for Blob {
        fn drop(&mut self) {
            unsafe {
                if !self.0.pbData.is_null() {
                    for i in 0..self.0.cbData as usize {
                        std::ptr::write_volatile(self.0.pbData.add(i), 0)
                    }
                    let _ = LocalFree(Some(HLOCAL(self.0.pbData.cast())));
                }
            }
        }
    }
    pub fn password(server: &str, user: &str) -> Result<String, String> {
        let data = read_profile(server, Some(user))?;
        unprotect(data["secret"].as_str().ok_or(INVALID)?)
    }
    fn unprotect(encoded: &str) -> Result<String, String> {
        let mut encrypted = from_hex(encoded)?;
        let input = CRYPT_INTEGER_BLOB {
            pbData: encrypted.as_mut_ptr(),
            cbData: encrypted.len() as u32,
        };
        let mut out = Blob(CRYPT_INTEGER_BLOB::default());
        unsafe {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out.0,
            )
            .map_err(|_| "Mot de passe inaccessible. Saisissez-le à nouveau.")?;
            let n = out.0.cbData as usize;
            if n == 0
                || n % 2 != 0
                || n > LIMIT
                || out.0.pbData.is_null()
                || !out.0.pbData.cast::<u16>().is_aligned()
            {
                return Err(INVALID.into());
            }
            let units = slice::from_raw_parts(out.0.pbData.cast::<u16>(), n / 2);
            if units.contains(&0) {
                return Err(INVALID.into());
            }
            String::from_utf16(units).map_err(|_| INVALID.into())
        }
    }
    /// Données volumineuses, sans passer par du texte hexadécimal.
    pub(crate) fn seal_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
        blob(data, |input, out| unsafe {
            CryptProtectData(input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, out)
        })
    }
    pub(crate) fn unseal_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
        blob(data, |input, out| unsafe {
            CryptUnprotectData(input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, out)
        })
    }
    fn blob(
        data: &[u8],
        call: impl FnOnce(
            *const CRYPT_INTEGER_BLOB,
            *mut CRYPT_INTEGER_BLOB,
        ) -> windows::core::Result<()>,
    ) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB {
            // Windows ne modifie pas cette entrée.
            pbData: data.as_ptr().cast_mut(),
            cbData: u32::try_from(data.len())
                .ok()
                .filter(|n| *n > 0)
                .ok_or(INVALID)?,
        };
        let mut out = Blob(CRYPT_INTEGER_BLOB::default());
        call(&input, &mut out.0).map_err(|_| INVALID)?;
        if out.0.pbData.is_null() || out.0.cbData == 0 {
            return Err(INVALID.into());
        }
        Ok(unsafe { slice::from_raw_parts(out.0.pbData, out.0.cbData as usize) }.to_vec())
    }
    pub(crate) fn seal_directory(data: &str) -> Result<String, String> {
        protect_with_limit(&format!("WAPTEXT-Directory-1\n{data}"), 120_000)
    }
    pub(crate) fn unseal_directory(data: &str) -> Result<String, String> {
        unprotect(data)?
            .strip_prefix("WAPTEXT-Directory-1\n")
            .map(str::to_owned)
            .ok_or_else(|| INVALID.into())
    }
    pub(crate) fn seal_receipts(data: &str) -> Result<String, String> {
        protect_with_limit(&format!("WAPTEXT-Campaign-1\n{data}"), 120_000)
    }
    pub(crate) fn unseal_receipts(data: &str) -> Result<String, String> {
        unprotect(data)?
            .strip_prefix("WAPTEXT-Campaign-1\n")
            .map(str::to_owned)
            .ok_or_else(|| INVALID.into())
    }
    /// Envois directs et journal. L’étiquette empêche de relire un texte à la
    /// place d’un autre.
    pub(crate) fn seal_text(label: &str, data: &str) -> Result<String, String> {
        protect_with_limit(&format!("WAPTEXT-{label}-1\n{data}"), 120_000)
    }
    pub(crate) fn unseal_text(label: &str, data: &str) -> Result<String, String> {
        unprotect(data)?
            .strip_prefix(&format!("WAPTEXT-{label}-1\n"))
            .map(str::to_owned)
            .ok_or_else(|| INVALID.into())
    }
    /// Verrou nommé tenu pendant un envoi. Windows le ferme avec le programme,
    /// même après un arrêt brutal. Il ne bloque personne.
    pub(crate) struct Presence(windows::Win32::Foundation::HANDLE);
    impl Presence {
        pub(crate) fn hold(name: &str) -> Option<Self> {
            use windows::Win32::System::Threading::CreateMutexW;
            let name = windows::core::HSTRING::from(name);
            unsafe { CreateMutexW(None, false, &name) }.ok().map(Self)
        }
        /// Seule une absence certaine vaut fin du programme.
        pub(crate) fn exists(name: &str) -> bool {
            use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
            let name = windows::core::HSTRING::from(name);
            match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name) } {
                Ok(handle) => {
                    drop(Self(handle));
                    true
                }
                Err(e) => e.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
            }
        }
    }
    impl Drop for Presence {
        fn drop(&mut self) {
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
        }
    }
    fn protect(password: &str) -> Result<String, String> {
        protect_with_limit(password, 65536)
    }
    fn protect_with_limit(password: &str, max: usize) -> Result<String, String> {
        if password.is_empty() || password.contains('\0') || password.len() > max {
            return Err("Mot de passe invalide.".into());
        }
        let mut units = Vec::with_capacity(password.encode_utf16().count());
        units.extend(password.encode_utf16());
        let input = CRYPT_INTEGER_BLOB {
            pbData: units.as_mut_ptr().cast(),
            cbData: (units.len() * 2) as u32,
        };
        let mut out = Blob(CRYPT_INTEGER_BLOB::default());
        unsafe {
            let result = CryptProtectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out.0,
            );
            for u in &mut units {
                std::ptr::write_volatile(u, 0)
            }
            result.map_err(|_| REG_ERR)?;
            if out.0.pbData.is_null() || out.0.cbData == 0 {
                return Err(REG_ERR.into());
            }
            Ok(to_hex(slice::from_raw_parts(
                out.0.pbData,
                out.0.cbData as usize,
            )))
        }
    }
    pub fn remember(server: &str, user: &str, password: &str) -> Result<(), String> {
        if !identity(server, user) {
            return Err(INVALID.into());
        }
        let cipher = protect(password)?;
        let value = serde_json::json!({"server":server,"user":user,"secret":cipher}).to_string();
        let data: Vec<_> = value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        if data.len() > LIMIT {
            return Err(REG_ERR.into());
        }
        unsafe {
            let mut h = HKEY::default();
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                BASE,
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut h,
                None,
            )
            .ok()
            .map_err(|_| REG_ERR)?;
            let key = Key(h);
            RegSetValueExW(key.0, NAME, None, REG_SZ, Some(&data))
                .ok()
                .map_err(|_| REG_ERR.into())
        }
    }
    pub fn forget() -> Result<(), String> {
        unsafe {
            let mut h = HKEY::default();
            let status = RegOpenKeyExW(HKEY_CURRENT_USER, BASE, None, KEY_SET_VALUE, &mut h);
            if status == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            status.ok().map_err(|_| REG_ERR)?;
            let key = Key(h);
            let status = RegDeleteValueW(key.0, NAME);
            if status == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            status.ok().map_err(|_| REG_ERR.into())
        }
    }
    pub fn windows_user() -> String {
        let mut buf = [0u16; 257];
        let mut len = buf.len() as u32;
        unsafe {
            if GetUserNameW(Some(PWSTR(buf.as_mut_ptr())), &mut len).is_err() {
                return String::new();
            }
        }
        String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize])
    }

    pub(super) fn process_rights() -> (Option<bool>, Option<(bool, bool)>) {
        use std::mem::{offset_of, size_of};
        use windows::Win32::{
            Foundation::HANDLE,
            Security::{
                GetTokenInformation, IsWellKnownSid, TokenElevation, TokenGroups,
                WinBuiltinAdministratorsSid, SID_AND_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_GROUPS,
                TOKEN_QUERY,
            },
            System::Threading::{GetCurrentProcess, OpenProcessToken},
        };
        // Les SID renvoyés font partie du tampon. Le conserver aligné et
        // vivant pendant le seul contrôle du groupe local intégré.
        fn group(token: HANDLE) -> Option<(bool, bool)> {
            let mut required = 0;
            unsafe {
                let _ = GetTokenInformation(token, TokenGroups, None, 0, &mut required);
            }
            if required == 0 || required > 1024 * 1024 {
                return None;
            }
            let mut buffer = vec![0usize; (required as usize).div_ceil(size_of::<usize>())];
            let mut written = 0;
            unsafe {
                GetTokenInformation(
                    token,
                    TokenGroups,
                    Some(buffer.as_mut_ptr().cast()),
                    required,
                    &mut written,
                )
                .ok()?;
                let offset = offset_of!(TOKEN_GROUPS, Groups);
                let body = (written as usize).checked_sub(offset)?;
                let count = buffer.as_ptr().cast::<u32>().read() as usize;
                if written > required || count > body / size_of::<SID_AND_ATTRIBUTES>() {
                    return None;
                }
                let groups = slice::from_raw_parts(
                    buffer
                        .as_ptr()
                        .byte_add(offset)
                        .cast::<SID_AND_ATTRIBUTES>(),
                    count,
                );
                let entry = groups
                    .iter()
                    .find(|g| IsWellKnownSid(g.Sid, WinBuiltinAdministratorsSid).as_bool());
                Some(administrator(entry.map(|g| g.Attributes)))
            }
        }
        unsafe {
            let mut handle = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle).is_err() {
                return (None, None);
            }
            let token = windows::core::Owned::new(handle);
            let mut info = TOKEN_ELEVATION::default();
            let mut written = 0;
            let size = size_of::<TOKEN_ELEVATION>() as u32;
            let elevated = GetTokenInformation(
                *token,
                TokenElevation,
                Some(std::ptr::addr_of_mut!(info).cast()),
                size,
                &mut written,
            )
            .ok()
            .filter(|_| written == size)
            .map(|_| info.TokenIsElevated != 0);
            (elevated, group(*token))
        }
    }

    // Le dialogue tourne sur un STA dédié, y compris si l'appelant emploie
    // déjà un appartement COM multithread.
    unsafe fn dialog(kind: &str) -> windows::core::Result<PathBuf> {
        let save = matches!(
            kind,
            "save"
                | "text"
                | "fleet"
                | "table"
                | "masterJson"
                | "masterZip"
                | "sitesJson"
                | "adJson"
                | "linksJson"
                | "indexJson"
                | "displayJson"
                | "hostJson"
                | "pptx"
                | "xlsx"
                | "csv"
                | "html"
                | "pdf"
        );
        let cls = if save { FileSaveDialog } else { FileOpenDialog };
        let dlg: IFileDialog = CoCreateInstance(&cls, None, CLSCTX_INPROC_SERVER)?;
        let mut opts = FOS_FORCEFILESYSTEM
            | FOS_NOCHANGEDIR
            | FOS_NODEREFERENCELINKS
            | FOS_PATHMUSTEXIST
            | FOS_DONTADDTORECENT;
        let (title, mask) = match kind {
            "cert" => (
                w!("Certificat public de confiance HTTPS WAPT"),
                w!("*.pem;*.crt;*.cer"),
            ),
            "personal" => (
                w!("Certificat public personnel de signature WAPT"),
                w!("*.pem;*.crt;*.cer"),
            ),
            "portable" => (
                w!("Importer des réglages ou des lieux"),
                w!("*.txt;*.json;*.csv"),
            ),
            "list" => (w!("Importer une liste de postes"), w!("*.txt;*.csv;*.tsv")),
            "warranties" => (w!("Choisir un fichier de garanties"), w!("*.csv;*.txt;*.tsv")),
            "client" => (
                w!("Sélectionner le client WAPT signé sur ce poste"),
                w!("wapt-get.exe"),
            ),
            "masterJson" => (w!("Enregistrer WAPTEXT-Master.json"), w!("*.json")),
            "masterZip" => (w!("Enregistrer WAPTEXT-Configuration.zip"), w!("*.zip")),
            "sitesJson" => (w!("Exporter les sites"), w!("*.json")),
            "pptx" => (w!("Exporter la présentation · PPTX"), w!("*.pptx")),
            "pdf" => (w!("Exporter la présentation · PDF"), w!("*.pdf")),
            "html" => (w!("Exporter la présentation · HTML"), w!("*.html")),
            "xlsx" => (w!("Exporter la présentation · XLSX"), w!("*.xlsx")),
            "csv" => (w!("Exporter la présentation · CSV"), w!("*.csv")),
            "table" => (w!("Enregistrer le tableau au format CSV"), w!("*.csv")),
            "indexJson" => (w!("Exporter les empreintes des unités"), w!("*.json")),
            "linksJson" => (w!("Exporter les affectations privées"), w!("*.json")),
            "adJson" => (w!("Exporter la bibliothèque d’annuaire"), w!("*.json")),
            "displayJson" => (w!("Exporter les réglages"), w!("*.json")),
            "hostJson" => (w!("Enregistrer la copie de la fiche"), w!("*.json")),
            "pack" => (w!("Choisissez le dossier de destination"), w!("*")),
            "hours" => (
                w!("Dossier de création du paquet horaire WAPT non signé"),
                w!("*"),
            ),
            "source" => (
                w!("Sources du paquet WAPT contenant WAPT\\control et setup.py"),
                w!("*"),
            ),
            "package" => (w!("Sélectionner un paquet WAPT"), w!("*.wapt")),
            "backup" => (w!("Rétablir une sauvegarde du menu"), w!("*.menu-*.json")),
            "text" => (w!("Enregistrer le résultat"), w!("*.txt")),
            "fleet" => (w!("Bilan du parc au format CSV"), w!("*.csv")),
            "ini" => (w!("Configuration du serveur WAPT"), w!("waptserver.ini")),
            "save" => (
                w!("Créer une liste WADS dans un nouveau fichier"),
                w!("*.csv"),
            ),
            _ => (w!("Choisir le dossier WADS autorisé"), w!("*")),
        };
        if matches!(kind, "pack" | "hours" | "folder" | "source") {
            opts |= FOS_PICKFOLDERS
        } else if save {
            opts |= FOS_NOTESTFILECREATE | FOS_STRICTFILETYPES
        } else {
            opts |= FOS_FILEMUSTEXIST
        }
        dlg.SetOptions(opts)?;
        dlg.SetTitle(title)?;
        if !matches!(kind, "pack" | "hours" | "folder" | "source") {
            dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: title,
                pszSpec: mask,
            }])?;
        }
        if save {
            let (suffix, name) = match kind {
                "masterJson" => (w!("json"), w!("WAPTEXT-Master.json")),
                "masterZip" => (w!("zip"), w!("WAPTEXT-Configuration.zip")),
                "sitesJson" => (w!("json"), w!("WAPTEXT-Sites.json")),
                "pptx" => (w!("pptx"), w!("WAPTEXT-Supervision.pptx")),
                "pdf" => (w!("pdf"), w!("WAPTEXT-Supervision.pdf")),
                "html" => (w!("html"), w!("WAPTEXT-Supervision.html")),
                "xlsx" => (w!("xlsx"), w!("WAPTEXT-Supervision.xlsx")),
                "csv" => (w!("csv"), w!("WAPTEXT-Supervision.csv")),
                "table" => (w!("csv"), w!("WAPTEXT-Tableau.csv")),
                "indexJson" => (w!("json"), w!("WAPTEXT-Index-AD.json")),
                "linksJson" => (w!("json"), w!("WAPTEXT-Affectations.json")),
                "adJson" => (w!("json"), w!("WAPTEXT-Annuaire.json")),
                "displayJson" => (w!("json"), w!("WAPTEXT-Affichage.json")),
                "hostJson" => (w!("json"), w!("WAPTEXT-Fiche.json")),
                "text" => (w!("txt"), w!("WAPTEXT.txt")),
                "fleet" => (w!("csv"), w!("Parc-WAPTEXT.csv")),
                _ => (w!("csv"), w!("Postes-WADS.csv")),
            };
            dlg.SetDefaultExtension(suffix)?;
            dlg.SetFileName(name)?;
        }
        dlg.Show(None)?;
        let chosen = dlg.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = chosen.to_string();
        CoTaskMemFree(Some(chosen.0.cast()));
        Ok(PathBuf::from(text?))
    }
    fn checked(kind: &str, path: PathBuf) -> Result<PathBuf, String> {
        let invalid =
            "Choisissez un chemin complet sur un lecteur autorisé, sans lien ni jonction.";
        if !path.is_absolute() {
            return Err(invalid.into());
        }
        if matches!(
            kind,
            "client"
                | "pack"
                | "masterJson"
                | "masterZip"
                | "sitesJson"
                | "adJson"
                | "linksJson"
                | "indexJson"
                | "displayJson"
                | "hostJson"
                | "pptx"
                | "xlsx"
                | "csv"
                | "html"
                | "pdf"
        ) && path.to_str().is_none_or(crate::profile::remote)
        {
            return Err(invalid.into());
        }
        let public_cert = matches!(kind, "cert" | "personal");
        if public_cert
            && !path
                .to_str()
                .is_some_and(|s| crate::profile::is_cert_path(s, true))
        {
            return Err("Choisissez un certificat public CRT, CER ou PEM, sans clé privée.".into());
        }
        for c in path.components() {
            match c {
                Component::Prefix(prefix)
                    if public_cert && matches!(prefix.kind(), Prefix::UNC(_, _)) => {}
                Component::Prefix(prefix)
                    if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) => {}
                Component::RootDir => {}
                Component::Normal(s)
                    if s.to_str().is_some_and(|s| {
                        !s.contains(':')
                            && !s.ends_with(['.', ' '])
                            && !s.chars().any(|c| {
                                c.is_control()
                                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                            })
                    }) => {}
                _ => return Err(invalid.into()),
            }
        }
        if !validate_choice(
            kind,
            path.file_name().and_then(|n| n.to_str()).ok_or(invalid)?,
        ) {
            return Err(match kind {
                "masterJson" => "Conservez le nom WAPTEXT-Master.json pour la lecture automatique.",
                "masterZip" => {
                    "Conservez le nom WAPTEXT-Configuration.zip pour la lecture automatique."
                }
                _ => "Le fichier ne correspond pas au format demandé.",
            }
            .into());
        }
        // Un partage peut autoriser l’ouverture du fichier sans autoriser
        // l’énumération des dossiers parents. Le sélecteur a validé le chemin.
        let shared = public_cert && path.to_str().is_some_and(crate::profile::remote);
        for item in path
            .ancestors()
            .filter(|item| !shared || item == &path)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            let found = fs::symlink_metadata(item);
            if item == path
                && matches!(
                    kind,
                    "save"
                        | "text"
                        | "fleet"
                        | "table"
                        | "masterJson"
                        | "masterZip"
                        | "sitesJson"
                        | "adJson"
                        | "linksJson"
                        | "indexJson"
                        | "displayJson"
                        | "hostJson"
                        | "pptx"
                        | "xlsx"
                        | "csv"
                        | "html"
                        | "pdf"
                )
            {
                match found {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    _ => {
                        return Err(
                            "Fichier déjà présent ou inaccessible. Choisissez un autre nom.".into(),
                        )
                    }
                }
            }
            let md = found.map_err(|_| {
                if shared {
                    "Certificat inaccessible. Vérifiez le partage réseau et vos droits de lecture."
                } else {
                    invalid
                }
            })?;
            if md.file_attributes() & 0x400 != 0
                || if item != path || matches!(kind, "pack" | "hours" | "folder" | "source") {
                    !md.is_dir()
                } else {
                    !md.is_file()
                }
            {
                return Err(invalid.into());
            }
        }
        if public_cert {
            crate::profile::remember_choice(kind, &path)?;
        }
        Ok(path)
    }
    pub(crate) fn recheck_library(path: &std::path::Path) -> Result<(), String> {
        checked("portable", path.to_owned()).map(|_| ())
    }
    pub(crate) fn reveal_export(path: &std::path::Path) -> Result<(), String> {
        let dir = checked(
            "pack",
            path.parent().ok_or("Dossier introuvable.")?.to_owned(),
        )?;
        if !path.is_file() {
            return Err("Le fichier a été déplacé ou supprimé.".into());
        }
        crate::desktop::open_directory(&dir)
    }
    pub fn pick(kind: &str) -> Result<PathBuf, String> {
        if !matches!(
            kind,
            "cert"
                | "personal"
                | "ini"
                | "folder"
                | "client"
                | "pack"
                | "masterJson"
                | "masterZip"
                | "sitesJson"
                | "adJson"
                | "linksJson"
                | "indexJson"
                | "displayJson"
                | "hostJson"
                | "pptx"
                | "xlsx"
                | "csv"
                | "html"
                | "pdf"
                | "hours"
                | "save"
                | "list"
                | "warranties"
                | "portable"
                | "source"
                | "package"
                | "backup"
                | "text"
                | "fleet"
                | "table"
        ) {
            return Err("Sélection inconnue.".into());
        }
        let k = kind.to_string();
        let path = std::thread::Builder::new()
            .spawn(move || unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                    .ok()
                    .map_err(|_| "Initialisation du dialogue Windows impossible.")?;
                let result = dialog(&k);
                CoUninitialize();
                result.map_err(|e| {
                    if e.code() == ERROR_CANCELLED.to_hresult() {
                        "Sélection annulée."
                    } else {
                        "Dialogue Windows indisponible."
                    }
                })
            })
            .map_err(|_| "Sélecteur indisponible.")?
            .join()
            .map_err(|_| "Sélecteur interrompu.")??;
        checked(kind, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn administrators_may_be_present_without_effective_rights() {
        assert_eq!(administrator(None), (false, false));
        assert_eq!(administrator(Some(0)), (true, false));
        assert_eq!(administrator(Some(0x10)), (true, false));
        assert_eq!(administrator(Some(0x14)), (true, false));
        assert_eq!(administrator(Some(0x07)), (true, true));
    }
    #[cfg(windows)]
    #[test]
    fn reads_own_process_without_requiring_elevation() {
        let token = windows_token();
        assert!(token["elevated"].is_boolean());
        assert!(token["localAdmin"].is_boolean());
        assert!(token["adminEnabled"].is_boolean());
        assert!(token["adminEnabled"] != true || token["localAdmin"] == true);
    }
    #[cfg(windows)]
    #[test]
    fn protected_campaign_roundtrip_without_registry() {
        let marker = "DONNEE-FICTIVE".repeat(7800);
        let sealed = win::seal_receipts(&marker).unwrap();
        assert!(!sealed.contains("DONNEE-FICTIVE"));
        assert!((sealed.len() + 1) * 2 <= LIMIT);
        assert!(win::unseal_receipts(&sealed).is_ok_and(|s| s == marker));
        assert!(win::unseal_receipts("not-a-receipt").is_err());
        let full = "x".repeat(crate::prefs::SEALED_MAX);
        let sealed = win::seal_text("Interventions", &full).unwrap();
        assert!((sealed.len() + 1) * 2 <= LIMIT);
        assert!(win::unseal_text("Interventions", &sealed).is_ok_and(|s| s == full));
        assert!(win::unseal_text("Sends", &sealed).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn un_envoi_n_est_present_que_pendant_la_vie_du_programme() {
        let name = format!("Local\\WAPTEXT-essai-{}", std::process::id());
        assert!(!win::Presence::exists(&name));
        let held = win::Presence::hold(&name).unwrap();
        assert!(win::Presence::exists(&name) && win::Presence::exists(&name));
        drop(held);
        assert!(!win::Presence::exists(&name));
    }
    #[test]
    fn profile_scope() {
        let s = "https://wapt.invalid";
        let data = serde_json::json!({"server":s,"user":"opérateur","secret":"01".repeat(128)})
            .to_string();
        assert_eq!(parse_profile(&data, s, None).unwrap()["user"], "opérateur");
        assert!(parse_profile(&data, s, Some("opérateur")).is_ok());
        assert!(parse_profile(&data, s, Some("autre")).is_err());
        assert!(parse_profile(&data, "https://autre.invalid", None).is_err());
        assert!(parse_profile("{}", s, None).is_err());
        assert!(!identity("https://u@wapt.invalid", "x"));
        assert!(!identity("http://wapt.invalid", "x"));
    }
    #[test]
    fn hex_binary() {
        let bytes: Vec<_> = (0..=255).collect();
        assert_eq!(from_hex(&to_hex(&bytes)).unwrap(), bytes);
        for bad in ["", "11ç", "000", "g4"] {
            assert!(from_hex(bad).is_err())
        }
    }
    #[test]
    fn choice() {
        for ext in ["pptx", "pdf", "html", "xlsx", "csv"] {
            assert!(validate_choice(ext, &format!("WAPTEXT-Supervision.{ext}")));
            assert!(!validate_choice(ext, &format!("WAPTEXT.{ext}.exe")));
            assert!(!validate_choice(ext, &format!(".{ext}")));
        }
        assert!(validate_choice("masterJson", "WAPTEXT-Master.json"));
        assert!(!validate_choice("masterJson", "WAPTEXT-Master.json.txt"));
        assert!(validate_choice("masterZip", "WAPTEXT-Configuration.zip"));
        assert!(!validate_choice("masterZip", "WAPTEXT-Master.json"));
        assert!(validate_choice("sitesJson", "sites.JSON"));
        assert!(!validate_choice("displayJson", "fichier.json.exe"));
        assert!(validate_choice("portable", "test.JSON"));
        assert!(!validate_choice("portable", "test.json.exe"));
        assert!(validate_choice("cert", "exemple.CRT"));
        assert!(validate_choice("personal", "opérateur.cer"));
        assert!(!validate_choice("personal", "opérateur.pfx"));
        assert!(!validate_choice("cert", "cle.key"));
        assert!(validate_choice("client", "WAPT-get.exe"));
        assert!(!validate_choice("client", "wapt-get.exe.lnk"));
        assert!(!validate_choice("client", "other.exe"));
        assert!(validate_choice("ini", "WaptServer.ini"));
        assert!(!validate_choice("ini", "waptconsole.ini"));
        assert!(validate_choice("warranties", "Garanties.CSV"));
        assert!(!validate_choice("warranties", "garanties.csv.lnk"));
        assert!(validate_choice("save", "liste.csv"));
        assert!(!validate_choice("save", "liste.csv.exe"));
    }
}

#[cfg(windows)]
pub(crate) fn trusted(exe: &std::path::Path) -> bool {
    use std::mem::size_of;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::{Foundation::HWND, Security::WinTrust::*};

    let name = HSTRING::from(exe.as_os_str());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_IGNORE,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE | WTD_DISABLE_MD2_MD4,
        ..Default::default()
    };
    let mut policy = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // Le fichier reste ouvert sans partage en écriture jusqu'à la fin du calcul.
    unsafe { WinVerifyTrustEx(HWND(-1isize as _), &mut policy, &mut data) == 0 }
}

#[cfg(windows)]
pub(crate) fn lock_file(path: &std::path::Path) -> Option<std::fs::File> {
    use std::fs::{symlink_metadata, OpenOptions};
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_SHARE_READ};
    if !path.is_absolute() || crate::profile::remote(path.to_str()?) {
        return None;
    }
    let mut checked = std::path::PathBuf::new();
    for component in path.components() {
        checked.push(component);
        if checked.has_root()
            && symlink_metadata(&checked).ok()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0
                != 0
        {
            return None;
        }
    }
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
        .ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}
