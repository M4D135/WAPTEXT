//! Signature facultative du seul relevé get_tasks_status. WAPT garde la clé
//! dans son propre processus. Seul l'appelant natif peut recevoir le reçu.
//! Contrat Tranquil IT 2.6.1 : waptcrypto.SSLPrivateKey.sign_claim,
//! waptservice.on_get_tasks_status, POST /api/v3/host_tasks_status.
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const FAILED: &str = "Signature de la lecture indisponible. Vérifiez le client WAPT installé et le certificat personnel local. Aucun déverrouillage interactif n’est effectué.";

// -I -S -B, entrée et erreurs vers NUL, sortie privée. Pas d'initialisation
// de common.Wapt (base locale, découverte réseau, authentification...). Les
// bibliothèques et la recherche du certificat restent celles de WAPT.
// Le seul argument variable est l'UUID validé par le contrôleur et deploy.
const HELPER: &str = r#"
import sys, os
if not (sys.flags.isolated and sys.flags.no_site and sys.flags.dont_write_bytecode):
    raise RuntimeError()
out = os.dup(1)
os.dup2(2, 1)
root = os.path.dirname(sys.executable)
if os.path.basename(sys.executable).lower() != 'waptpython.exe':
    raise RuntimeError()
sys.path[:] = [p for p in sys.path if p and os.path.normcase(os.path.abspath(p)).startswith(os.path.normcase(root) + os.sep)]
import ctypes, json, configparser, stat
drive_type = ctypes.windll.kernel32.GetDriveTypeW
drive_type.argtypes = [ctypes.c_wchar_p]
def local(path):
    path = os.path.abspath(os.fsdecode(path))
    drive, tail = os.path.splitdrive(path)
    if len(drive) != 2 or drive[1] != ':' or ':' in tail or drive_type(drive + os.sep) != 3:
        raise PermissionError()
    item = drive + os.sep
    for part in tail.split(os.sep):
        if part:
            item = os.path.join(item, part)
            try:
                if os.lstat(item).st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
                    raise PermissionError()
            except FileNotFoundError:
                break
    return path
def audit(event, args):
    if event.startswith(('socket.', 'subprocess.', 'os.spawn', 'os.exec', 'os.startfile')) or event in ('os.system', 'os.putenv', 'os.remove', 'os.rename', 'os.mkdir'):
        raise PermissionError()
    if event == 'open':
        if args[2] & (os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_TRUNC | os.O_APPEND):
            raise PermissionError()
        if not isinstance(args[0], int):
            local(args[0])
    if event in ('os.listdir', 'os.scandir') and args[0] is not None and not isinstance(args[0], int):
        local(args[0])
sys.addaudithook(audit)
# waptutils imports pywin32. Use the fixed installation paths without
# executing any .pth file or adding the user's Python package directory.
packages = local(os.path.join(root, 'Lib', 'site-packages'))
sys.path.extend([root, packages])
for part in ('win32', 'win32/lib', 'Pythonwin'):
    path = local(os.path.join(packages, part))
    if os.path.isdir(path):
        sys.path.append(path)
dlls = local(os.path.join(packages, 'pywin32_system32'))
if os.path.isdir(dlls):
    dll_path = os.add_dll_directory(dlls)
from waptcrypto import SSLCABundle
def denied(*args, **kwargs):
    raise PermissionError()
profile = local(os.path.join(os.environ['LOCALAPPDATA'], 'DEMO00-WaptExternalTools', 'Profil', 'waptconsole.ini'))
config = configparser.ConfigParser(interpolation=None)
with open(profile, encoding='utf-8') as file:
    config.read_file(file)
path = local(config['global']['personal_certificate_path'])
bundle = SSLCABundle()
bundle.add_certificates_from_pem(pem_filename=path)
chain = bundle.certificates()
cert = chain[0]
if not cert.is_valid():
    raise RuntimeError()
key = cert.matching_key_in_dirs(directories=[os.path.dirname(path)], password_callback=denied)
if not key or not key.match_cert(cert):
    raise RuntimeError()
request = {'uuid':sys.argv[1], 'action':'get_tasks_status', 'client_tasks_timeout':5}
signed = key.sign_claim(request, signer_certificate_chain=chain, include_certificate_chain=True)
os.write(out, json.dumps(signed, separators=(',',':'), ensure_ascii=True).encode('ascii'))
"#;

// Comparer les certificats publics DER, indépendamment des retours de ligne
// du PEM. Aucune légende ou autre donnée libre dans la chaîne signée.
fn certificates(text: &str) -> Option<Vec<Vec<u8>>> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let mut rest = text.trim_matches(['\r', '\n']);
    let mut certs = Vec::new();
    while !rest.is_empty() {
        let (block, tail) = rest.strip_prefix(BEGIN)?.split_once(END)?;
        let der = STANDARD.decode(block.replace(['\n', '\r'], "")).ok()?;
        if der.is_empty() || certs.len() >= 16 {
            return None;
        }
        certs.push(der);
        rest = tail.trim_matches(['\r', '\n']);
    }
    (!certs.is_empty()).then_some(certs)
}

fn fingerprint(der: &[u8]) -> String {
    use std::fmt::Write;
    let mut value = String::new();
    for b in digest(&SHA256, der).as_ref() {
        let _ = write!(value, "{b:02x}");
    }
    value
}

fn validated(text: &str, uuid: &str, chain: &[Vec<u8>], now: OffsetDateTime) -> Option<Value> {
    let claim: Value = serde_json::from_str(text).ok()?;
    let attributes = json!([
        "uuid",
        "action",
        "client_tasks_timeout",
        "signed_attributes",
        "signer",
        "signature_date",
        "signer_certificate"
    ]);
    let date = claim["signature_date"].as_str()?;
    if claim.as_object()?.len() != 8
        || claim["uuid"] != uuid
        || claim["action"] != "get_tasks_status"
        || claim["client_tasks_timeout"].as_u64() != Some(5)
        || claim["signed_attributes"] != attributes
        || claim["signer"] != fingerprint(chain.first()?)
        || date.len() > 35
        || (now - OffsetDateTime::parse(date, &Rfc3339).ok()?)
            .abs()
            .whole_seconds()
            > 30
        || certificates(claim["signer_certificate"].as_str()?)? != chain
        || !matches!(
            STANDARD.decode(claim["signature"].as_str()?).ok()?.len(),
            256 | 384 | 512 | 1024
        )
    {
        return None;
    }
    Some(claim)
}

#[cfg(windows)]
fn trusted(exe: &std::path::Path) -> bool {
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
fn lock_file(path: &std::path::Path) -> Option<std::fs::File> {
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

#[cfg(windows)]
fn sign(uuid: &str, stop: &impl Fn() -> bool) -> Option<Value> {
    use crate::{deploy, profile};
    use std::io::Read;
    use std::path::Path;

    let client = profile::exe().ok()?;
    let exe = client.with_file_name("waptpython.exe");
    let _client = lock_file(&client)?;
    let _runtime = lock_file(&exe)?;
    if !trusted(&exe) || stop() {
        return None;
    }
    let _profile = lock_file(&profile::config().ok()?)?;
    let snapshot = profile::snapshot().ok()?;
    let ini = std::str::from_utf8(snapshot.split(|&b| b == 0).next()?).ok()?;
    let path = ini
        .lines()
        .find_map(|s| s.strip_prefix("personal_certificate_path="))?;
    if !profile::is_cert_path(path, false) {
        return None;
    }
    let cert = lock_file(Path::new(path))?;
    profile::check_personal("").ok()?;
    let mut pem = String::new();
    (&cert).take(128 * 1024 + 1).read_to_string(&mut pem).ok()?;
    if pem.len() > 128 * 1024 {
        return None;
    }
    let chain = certificates(&pem)?;
    let raw = deploy::invoke_task_signer(&exe, HELPER, uuid, stop).ok()?;
    validated(&raw, uuid, &chain, OffsetDateTime::now_utc())
}

pub(super) fn claim(uuid: &str, stop: &impl Fn() -> bool) -> Result<Value, String> {
    if !stop() {
        #[cfg(windows)]
        if let Some(value) = sign(uuid, stop) {
            if !stop() {
                return Ok(value);
            }
        }
        #[cfg(not(windows))]
        let _ = uuid;
    }
    Err(FAILED.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const UID: &str = "01234567-89ab-cdef-0123-456789abcdef";
    const DATE: &str = "2026-01-02T03:04:05.123456+00:00";
    // Blocs synthétiques, sans X.509, sans clé ni signature réelle.
    const PUBLIC: &str = "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n";
    fn example() -> Value {
        json!({
            "uuid":UID, "action":"get_tasks_status", "client_tasks_timeout":5,
            "signed_attributes":["uuid","action","client_tasks_timeout","signed_attributes","signer","signature_date","signer_certificate"],
            "signer":fingerprint(&[1,2,3]), "signature_date":DATE,
            "signer_certificate":PUBLIC, "signature":STANDARD.encode([0;256])
        })
    }

    fn accepts(text: &str) -> bool {
        validated(
            text,
            UID,
            &[vec![1, 2, 3]],
            OffsetDateTime::parse(DATE, &Rfc3339).unwrap(),
        )
        .is_some()
    }

    #[test]
    fn exact_public_envelope_only() {
        let mut v = example();
        assert!(accepts(&v.to_string()));
        assert!(!accepts(&format!("sortie libre\n{v}")));
        v["signer_certificate"] = json!(PUBLIC.replace('\n', "\r\n"));
        assert!(accepts(&v.to_string()));
        for (k, wrong) in [
            ("uuid", json!("autre")),
            ("action", json!("install")),
            ("client_tasks_timeout", json!(6)),
            ("signed_attributes", json!(["uuid"])),
            ("signer", json!("0".repeat(64))),
            ("signature_date", json!("2026-01-02T03:03:00Z")),
            ("signature_date", json!("2026-01-02T03:05:00Z")),
            ("signature", json!("texte libre")),
            ("signer_certificate", json!(format!("{PUBLIC}autre"))),
            ("signer_certificate", json!(format!("{PUBLIC}{PUBLIC}"))),
            ("signer_certificate", json!(PUBLIC.replace("AQID", "AQIE"))),
            ("logs", json!("non autorisé")),
        ] {
            let mut item = example();
            item[k] = wrong;
            assert!(!accepts(&item.to_string()), "{k}");
        }
    }

    #[test]
    fn helper_only_signs_the_local_read_request() {
        assert_eq!(HELPER.matches(".sign_claim(").count(), 1);
        assert!(HELPER.contains("sys.flags.isolated"));
        assert!(HELPER.contains("sys.addaudithook(audit)"));
        assert!(HELPER.contains("password_callback=denied"));
        assert_eq!(HELPER.matches("sys.argv").count(), 1);
        for other in [
            "waptserver",
            "trigger_host",
            "requests.",
            "input(",
            "getpass(",
            "print(",
        ] {
            assert!(!HELPER.contains(other));
        }
        // Annulation avant tout accès au disque, même sur le banc Windows.
        assert_eq!(claim(UID, &|| true).unwrap_err(), FAILED);
        #[cfg(not(windows))]
        assert_eq!(claim(UID, &|| false).unwrap_err(), FAILED);
    }
}
