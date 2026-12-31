//! Signature du relevé get_tasks_status et de l’annulation d’une tâche. WAPT garde la clé
//! dans son propre processus. Seul l'appelant natif peut recevoir le reçu.
//! Contrat Tranquil IT 2.6.1 : waptcrypto.SSLPrivateKey.sign_claim,
//! waptservice.on_get_tasks_status, POST /api/v3/host_tasks_status.
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const FAILED: &str = "Signature de la lecture indisponible. Vérifiez le client WAPT installé et le certificat personnel local. Aucun déverrouillage interactif n’est effectué.";
const UNSIGNED: &str = "L’annulation demande la signature de votre certificat personnel. Vérifiez-le dans Client WAPT. Une clé protégée par mot de passe ne peut pas servir ici. Rien n’a été envoyé.";

// -I -S -B, entrée et erreurs vers NUL, sortie privée. Pas d'initialisation
// de common.Wapt (base locale, découverte réseau, authentification...). Les
// bibliothèques et la recherche du certificat restent celles de WAPT.
// Les seuls arguments variables sont l'UUID et le numéro de tâche, validés avant l’appel.
#[cfg_attr(not(windows), allow(unused_macros))]
macro_rules! helper {
    ($request:literal) => {
        concat!(r#"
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
"#, $request, r#"
signed = key.sign_claim(request, signer_certificate_chain=chain, include_certificate_chain=True)
os.write(out, json.dumps(signed, separators=(',',':'), ensure_ascii=True).encode('ascii'))
"#)
    };
}
const READ: &str = helper!("request = {'uuid':sys.argv[1], 'action':'get_tasks_status', 'client_tasks_timeout':5}");
const CANCEL: &str = helper!("request = {'uuid':sys.argv[1], 'action':'trigger_cancel_tasks', 'id':[int(sys.argv[2])], 'notify_server':True}");

/// Ce que le client signe : la lecture d’une file, ou l’annulation d’une seule tâche.
#[derive(Clone, Copy)]
enum Ask {
    Read,
    Cancel(u64),
}
impl Ask {
    fn request(self, uuid: &str) -> (Value, &'static [&'static str]) {
        match self {
            Self::Read => (json!({"uuid":uuid,"action":"get_tasks_status","client_tasks_timeout":5}), &["uuid", "action", "client_tasks_timeout"]),
            Self::Cancel(id) => (crate::gestures::cancel(uuid, id), &["uuid", "action", "id", "notify_server"]),
        }
    }
    #[cfg(windows)]
    fn program(self) -> (&'static str, Option<u64>) {
        match self {
            Self::Read => (READ, None),
            Self::Cancel(id) => (CANCEL, Some(id)),
        }
    }
}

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

fn validated(ask: Ask, text: &str, uuid: &str, chain: &[Vec<u8>], now: OffsetDateTime) -> Option<Value> {
    let claim: Value = serde_json::from_str(text).ok()?;
    let (request, keys) = ask.request(uuid);
    let attributes: Vec<_> = keys.iter().chain(&crate::gestures::SIGNED[..4]).collect();
    let date = claim["signature_date"].as_str()?;
    if claim.as_object()?.len() != keys.len() + crate::gestures::SIGNED.len()
        || keys.iter().any(|k| claim[k] != request[k])
        || claim["signed_attributes"] != json!(attributes)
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
use crate::native::{lock_file, trusted};

#[cfg(windows)]
fn sign(ask: Ask, uuid: &str, stop: &impl Fn() -> bool) -> Option<Value> {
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
    let (program, task) = ask.program();
    let raw = deploy::invoke_task_signer(&exe, program, uuid, task, stop).ok()?;
    validated(ask, &raw, uuid, &chain, OffsetDateTime::now_utc())
}

pub(super) fn claim(uuid: &str, stop: &impl Fn() -> bool) -> Result<Value, String> {
    obtain(Ask::Read, uuid, stop).ok_or_else(|| FAILED.into())
}
/// Une demande signée par tâche. L’appelant l’envoie une fois, juste après.
pub(super) fn cancel(uuid: &str, id: u64, stop: &impl Fn() -> bool) -> Result<Value, String> {
    #[cfg(test)]
    if crate::http::banc::courant().is_some() || FICTIF.get() {
        return Ok(fictive(Ask::Cancel(id), uuid, &clock_text()));
    }
    obtain(Ask::Cancel(id), uuid, stop).ok_or_else(|| UNSIGNED.into())
}
fn obtain(ask: Ask, uuid: &str, stop: &impl Fn() -> bool) -> Option<Value> {
    if stop() {
        return None;
    }
    #[cfg(windows)]
    if let Some(value) = sign(ask, uuid, stop).filter(|_| !stop()) {
        return Some(value);
    }
    #[cfg(not(windows))]
    let _ = (ask, uuid);
    None
}
#[cfg(test)]
thread_local! {
    /// Un essai signe avec un certificat fictif, sans client WAPT ni clé.
    pub(super) static FICTIF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
fn clock_text() -> String {
    OffsetDateTime::now_utc().format(&Rfc3339).unwrap()
}
#[cfg(test)]
fn fictive(ask: Ask, uuid: &str, date: &str) -> Value {
    let (mut request, keys) = ask.request(uuid);
    request["signed_attributes"] = json!(keys.iter().chain(&crate::gestures::SIGNED[..4]).collect::<Vec<_>>());
    request["signer"] = json!(fingerprint(&[1, 2, 3]));
    request["signature_date"] = json!(date);
    request["signer_certificate"] = json!("-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n");
    request["signature"] = json!(STANDARD.encode([0; 256]));
    request
}

#[cfg(test)]
mod tests {
    use super::*;
    const UID: &str = "01234567-89ab-cdef-0123-456789abcdef";
    const DATE: &str = "2026-01-02T03:04:05.123456+00:00";
    // Blocs synthétiques, sans X.509, sans clé ni signature réelle.
    const PUBLIC: &str = "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n";
    fn example() -> Value {
        fictive(Ask::Read, UID, DATE)
    }

    fn accepts(text: &str) -> bool {
        validated(
            Ask::Read,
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
    fn une_annulation_signee_ne_vaut_que_pour_sa_tache() {
        let now = OffsetDateTime::parse(DATE, &Rfc3339).unwrap();
        let ok = |ask, v: &Value| validated(ask, &v.to_string(), UID, &[vec![1, 2, 3]], now).is_some();
        let v = fictive(Ask::Cancel(7), UID, DATE);
        assert_eq!(v["signed_attributes"], json!(["uuid","action","id","notify_server","signed_attributes","signer","signature_date","signer_certificate"]));
        assert!(ok(Ask::Cancel(7), &v) && crate::gestures::permitted("/api/v3/trigger_host_action", &v));
        assert!(!ok(Ask::Cancel(8), &v) && !ok(Ask::Read, &v) && !ok(Ask::Cancel(7), &example()));
    }

    #[test]
    fn helper_only_signs_two_fixed_requests() {
        // Le programme signe une seule fois. Hors de sa ligne « request », rien ne distingue les deux.
        let base = |s: &str| s.lines().filter(|l| !l.starts_with("request = ")).collect::<Vec<_>>().join("\n");
        assert_eq!(base(READ), base(CANCEL));
        assert!(CANCEL.contains("'action':'trigger_cancel_tasks', 'id':[int(sys.argv[2])]"));
        assert_eq!((CANCEL.matches("sys.argv").count(), CANCEL.matches("trigger_").count()), (2, 1));
        assert_eq!(READ.matches(".sign_claim(").count(), 1);
        assert!(READ.contains("sys.flags.isolated"));
        assert!(READ.contains("sys.addaudithook(audit)"));
        assert!(READ.contains("password_callback=denied"));
        assert_eq!(READ.matches("sys.argv").count(), 1);
        for other in [
            "waptserver",
            "trigger_host",
            "requests.",
            "input(",
            "getpass(",
            "print(",
        ] {
            assert!(!READ.contains(other));
        }
        // Annulation avant tout accès au disque, même sur le banc Windows.
        assert_eq!(claim(UID, &|| true).unwrap_err(), FAILED);
        #[cfg(not(windows))]
        assert_eq!(claim(UID, &|| false).unwrap_err(), FAILED);
        #[cfg(not(windows))]
        assert_eq!(cancel(UID, 7, &|| false).unwrap_err(), UNSIGNED);
    }
}
