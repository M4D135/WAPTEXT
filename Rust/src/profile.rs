//! Profil WAPTEXT indépendant. Les configurations de l’agent et de la console
//! sont des sources en lecture seule. Aucune clé privée n’est ouverte.
//! WAPT 2.6, "Configuration de l’Agent WAPT" §8.4.2.2 et
//! "Présentation des processus cryptographiques" (verify_cert=1).
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

type Fields = BTreeMap<String, String>;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const BAD_URL: &str = "Indiquez un serveur HTTPS, sans identifiant, paramètre ni fragment.";
const BAD_CERT: &str = "Certificat HTTPS invalide. Choisissez une chaîne de certificats publics X.509 au format CRT, CER ou PEM, sans clé privée.";
const BAD_PERSONAL: &str = "Certificat personnel invalide ou expiré. Sélectionnez le certificat public de signature (CRT, CER ou PEM), sans clé privée.";
const SHARE_ERROR: &str = "Certificat inaccessible. Vérifiez le partage réseau, le lecteur mappé, le VPN et les droits de lecture du compte Windows.";
const PICK_REQUIRED: &str =
    "Sélectionnez ce certificat avec le bouton Parcourir, ou relancez la détection WAPT.";
const NO_CERT: &str =
    "Certificat public introuvable ou inaccessible. Vérifiez le chemin et vos droits de lecture.";
const NOT_DIRECT: &str = "Choisissez le certificat public directement, sans lien ni raccourci.";
const NOT_VALID: &str = "Aucun certificat HTTPS actuellement valide dans ce fichier.";
const EXPIRED: &str = "Le certificat de l’autorité a expiré. Choisissez un certificat à jour dans « Serveur et certificat ».";
const EXPIRED_PERSONAL: &str = "Le certificat personnel a expiré. Choisissez le certificat public renouvelé.";
const NO_PROFILE: &str = "Profil Windows local indisponible.";
const NO_FOLDER: &str = "Dossier du profil WAPTEXT inaccessible.";
const NO_READ: &str = "Lecture du fichier de configuration ou du certificat impossible.";
const NOT_SAVED: &str =
    "Impossible d’enregistrer le profil WAPTEXT dans le dossier utilisateur.";
const TO_CONFIRM: &str =
    "Vérifiez et enregistrez l’adresse du serveur fournie par la configuration portable.";
const PERSONAL_KEY: &str = "personal_certificate_path";
// Les chaînes reçues de WebView ne sont jamais des autorisations de lecture.
// Chaque boîte Windows ne valide qu’un fichier, pour un usage précis.
static CHOSEN: Mutex<[Option<String>; 2]> = Mutex::new([None, None]);
const MODIFIED: &str = "Profil WAPTEXT modifié ou invalide. Vérifiez la destination et enregistrez à nouveau le profil.";
const KEYS: &[&str] = &[
    "wapt_server",
    "verify_cert",
    "personal_certificate_path",
    "client_certificate",
    "client_private_key",
    "spn_domain",
    "uuid",
    "private_dir",
    "public_certs_dir",
    "use_fqdn_as_uuid",
];

fn local() -> Result<PathBuf, String> {
    // Les essais ne touchent jamais au profil du technicien. Un essai isolé
    // dans son propre processus fournit son dossier.
    #[cfg(all(test, not(target_os = "linux")))]
    if !crate::master::isolated() {
        return Err(NO_PROFILE.into());
    }
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.to_str().is_some_and(|s| path_ok(s, false)))
        .ok_or_else(|| NO_PROFILE.into())
}

pub fn config() -> Result<PathBuf, String> {
    let mut path = local()?;
    // Ne jamais suivre une jonction du sous-dossier WAPTEXT vers le répertoire
    // waptconsole existant au moment d’une écriture ou d’une lecture.
    for component in ["DEMO00-WaptExternalTools", "Profil", "waptconsole.ini"] {
        path.push(component);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                #[cfg(windows)]
                let redirected = {
                    use std::os::windows::fs::MetadataExt;
                    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
                    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
                };
                #[cfg(not(windows))]
                let redirected = meta.is_symlink();
                if redirected {
                    return Err(MODIFIED.into());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(NO_FOLDER.into()),
        }
    }
    Ok(path)
}

pub(crate) mod client;
mod expiry;
pub(crate) use expiry::certificates;
mod servers;
pub(crate) use servers::servers;

/// Cause d’un refus local, reconnue par les seuls messages constants de ce
/// module. Un message inconnu reste sans cause, donc sans action proposée.
pub(crate) fn cause(error: &str) -> &'static str {
    match error {
        BAD_CERT | SHARE_ERROR | PICK_REQUIRED | NO_CERT | NOT_DIRECT | NOT_VALID | EXPIRED => "ca",
        MODIFIED | NO_PROFILE | NO_FOLDER | NO_READ | NOT_SAVED => "profile",
        TO_CONFIRM => "missing",
        _ => "",
    }
}

pub fn exe() -> Result<PathBuf, String> {
    client::detect()
        .map(|(path, _)| path)
        .map_err(str::to_owned)
}

fn user() -> String {
    let domain = env::var("USERDOMAIN").unwrap_or_default();
    let name = env::var("USERNAME").unwrap_or_default();
    if domain.is_empty() || name.is_empty() {
        name
    } else {
        format!("{domain}\\{name}")
    }
}

fn read_bounded(file: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    let file = fs::File::open(file)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    file.take(MAX_BYTES + 1).read_to_end(&mut data)?;
    if data.is_empty() || data.len() as u64 > MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

fn read_local(file: &Path) -> Result<Vec<u8>, String> {
    read_bounded(file).map_err(|_| NO_READ.into())
}

fn valid_domain(host: &str) -> bool {
    if host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return host.parse::<std::net::Ipv4Addr>().is_ok();
    }
    host.len() <= 253
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

pub(crate) fn https(raw: &str) -> Result<String, String> {
    if raw.chars().any(|c| c.is_control()) || raw.len() > 2048 {
        return Err(BAD_URL.into());
    }
    let s = raw.trim();
    if !s
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
    {
        return Err(BAD_URL.into());
    }
    let mut parts = s[8..].trim_end_matches('/').split('/');
    let authority = parts.next().ok_or(BAD_URL)?;
    let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
        let (address, suffix) = inner.split_once(']').ok_or(BAD_URL)?;
        let ip = address.parse::<std::net::Ipv6Addr>().map_err(|_| BAD_URL)?;
        (
            format!("[{ip}]"),
            if suffix.is_empty() {
                None
            } else {
                Some(suffix.strip_prefix(':').ok_or(BAD_URL)?)
            },
        )
    } else {
        let (name, port) = authority
            .split_once(':')
            .map_or((authority, None), |(n, p)| (n, Some(p)));
        if !valid_domain(name) {
            return Err(BAD_URL.into());
        }
        (name.to_ascii_lowercase(), port)
    };
    let mut result = format!("https://{host}");
    if let Some(value) = port {
        let p = value
            .parse::<u16>()
            .ok()
            .filter(|v| *v != 0 && value.bytes().all(|c| c.is_ascii_digit()))
            .ok_or(BAD_URL)?;
        if p != 443 {
            result.push_str(&format!(":{p}"))
        }
    }
    for segment in parts {
        if matches!(segment, "" | "." | "..")
            || !segment
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err(BAD_URL.into());
        }
        result.push('/');
        result.push_str(segment);
    }
    Ok(result)
}

// N’importer que les paramètres connus de la section globale, jamais une section
// de dépôt tierce, un mot de passe, un jeton ni une clé représentée en texte.
fn parse(data: &[u8]) -> Result<Fields, String> {
    let body = if let Some(bytes) = data.strip_prefix(&[0xff, 0xfe]) {
        if bytes.len() % 2 != 0 {
            return Err(MODIFIED.into());
        }
        String::from_utf16(
            &bytes
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )
        .map_err(|_| MODIFIED)?
    } else {
        match std::str::from_utf8(data) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_owned(),
            Err(_) => {
                // Une console Windows antérieure peut avoir enregistré l'INI en CP1252.
                const CP: &[u16] = &[
                    8364, 129, 8218, 402, 8222, 8230, 8224, 8225, 710, 8240, 352, 8249, 338, 141,
                    381, 143, 144, 8216, 8217, 8220, 8221, 8226, 8211, 8212, 732, 8482, 353, 8250,
                    339, 157, 382, 376,
                ];
                data.iter()
                    .map(|&b| {
                        if (128..160).contains(&b) {
                            char::from_u32(CP[(b - 128) as usize] as u32).unwrap()
                        } else {
                            char::from(b)
                        }
                    })
                    .collect()
            }
        }
    };
    let (mut global, mut seen) = (false, false);
    let mut fields = Fields::new();
    for line in body.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if line.starts_with('[') {
            global = line.eq_ignore_ascii_case("[global]");
            if global && seen {
                return Err(MODIFIED.into());
            }
            seen |= global;
        } else if global {
            let Some((key, value)) = line.split_once(['=', ':']) else {
                continue;
            };
            let k = key.trim().to_ascii_lowercase();
            if !KEYS.contains(&k.as_str()) {
                continue;
            }
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            if value.chars().any(|c| c.is_control()) || fields.insert(k, value.into()).is_some() {
                return Err(MODIFIED.into());
            }
        }
    }
    let url = https(fields.get("wapt_server").ok_or(BAD_URL)?)?;
    fields.insert("wapt_server".into(), url);
    Ok(fields)
}

fn path_ok(s: &str, network: bool) -> bool {
    if s.is_empty()
        || s.len() > 32767
        || s.chars().any(|c| {
            c.is_control()
                || "<>\"|?*%".contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        || s.split(['\\', '/'])
            .any(|segment| segment.ends_with([' ', '.']) || reserved(segment))
    {
        return false;
    }
    if s.starts_with(r"\\") || s.starts_with("//") {
        let mut parts = s[2..].split(['\\', '/']);
        return network
            && parts.next().is_some_and(valid_domain)
            && parts.next().is_some_and(|p| {
                !p.is_empty()
                    && !matches!(
                        p.to_ascii_uppercase().as_str(),
                        "IPC$" | "PIPE" | "MAILSLOT"
                    )
            })
            && parts.next().is_some()
            && !s.contains(':');
    }
    let b = s.as_bytes();
    if b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\') {
        return !s[2..].contains(':');
    }
    cfg!(not(windows)) && s.starts_with('/') && !s.contains(':')
}

fn reserved(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "CONIN$" | "CONOUT$" | "PRN" | "AUX" | "NUL"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|s| {
            matches!(
                s,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

pub(crate) fn is_cert_path(s: &str, network: bool) -> bool {
    let lower = s
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let stem = lower.rsplit_once('.').map(|(a, _)| a).unwrap_or("");
    path_ok(s, network)
        && !stem.is_empty()
        && !matches!(
            stem,
            "key" | "private" | "private_key" | "private-key" | "privkey"
        )
        && ![".key", "-key", "_key", ".pfx", ".p12", "privkey"]
            .iter()
            .any(|end| stem.ends_with(end))
        && Path::new(s)
            .extension()
            .and_then(|a| a.to_str())
            .is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "crt" | "cer" | "pem"))
}

fn unc(path: &str) -> bool {
    path.starts_with(r"\\") || path.starts_with("//")
}

// Réservé aux chemins connus, jamais appelé pour un chemin arbitraire de la page.
// Tout lecteur autre qu’un volume local certain est traité comme un partage.
pub(crate) fn remote(path: &str) -> bool {
    if unc(path) {
        return true;
    }
    #[cfg(windows)]
    {
        use windows::{
            core::HSTRING,
            Win32::{
                Storage::FileSystem::GetDriveTypeW,
                System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
            },
        };
        let Some(drive) = path.get(..2) else {
            return true;
        };
        let root = HSTRING::from(format!("{drive}\\"));
        !matches!(
            unsafe { GetDriveTypeW(&root) },
            DRIVE_FIXED | DRIVE_REMOVABLE
        )
    }
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
pub(crate) fn remember_choice(kind: &str, path: &Path) -> Result<(), String> {
    let index = match kind {
        "cert" => 0,
        "personal" => 1,
        _ => return Err(PICK_REQUIRED.into()),
    };
    let s = path
        .to_str()
        .filter(|s| is_cert_path(s, true))
        .ok_or(PICK_REQUIRED)?;
    CHOSEN.lock().map_err(|_| PICK_REQUIRED)?[index] = Some(s.into());
    Ok(())
}

/// Les deux fichiers de WAPT, dans leur ordre de priorité.
fn files(bin: Option<&Path>) -> [(&'static str, Option<PathBuf>); 2] {
    let console = local().ok();
    [
        (
            "Console WAPT",
            console.map(|base| base.join("waptconsole").join("waptconsole.ini")),
        ),
        ("Agent WAPT", bin.map(|b| b.with_file_name("wapt-get.ini"))),
    ]
}
fn read_source(title: &str, path: &Path) -> Result<Fields, String> {
    let mut fields = parse(&read_local(path)?)?;
    fields.insert("source".into(), title.into());
    Ok(fields)
}
fn sources() -> Vec<Fields> {
    let mut sources: Vec<_> = files(exe().ok().as_deref())
        .into_iter()
        .filter_map(|(title, path)| read_source(title, &path?).ok())
        .collect();
    if sources.is_empty() {
        if let Some(server) = crate::master::server() {
            sources.push(Fields::from([
                ("source".into(), "Configuration externe".into()),
                ("wapt_server".into(), server),
                ("verify_cert".into(), "1".into()),
            ]));
        }
    }
    sources
}

// Relire les sources du poste sans écrire avant la validation explicite.
pub fn discover() -> Result<Value, String> {
    let sources = sources();
    let (server, certificate, source) =
        detected(&sources).ok_or("Aucune adresse HTTPS trouvée. Saisissez celle du serveur.")?;
    Ok(info(
        server,
        certificate,
        source,
        &supplemental(server, &sources),
    ))
}

fn supplemental(server: &str, options: &[Fields]) -> Fields {
    let mut out = Fields::new();
    for src in options
        .iter()
        .filter(|src| src.get("wapt_server").is_some_and(|s| s == server))
    {
        for (k, v) in src {
            let allow = match k.as_str() {
                "spn_domain" => valid_domain(v),
                PERSONAL_KEY => is_cert_path(
                    v,
                    !matches!(src.get("source").map(String::as_str), Some("Agent WAPT")),
                ),
                "client_certificate" => is_cert_path(v, false),
                "client_private_key" => {
                    path_ok(v, false)
                        && [".pem", ".key"]
                            .iter()
                            .any(|suffix| v.to_ascii_lowercase().ends_with(suffix))
                }
                "uuid" => {
                    (1..=255).contains(&v.len())
                        && v.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                }
                "private_dir" | "public_certs_dir" => path_ok(v, false),
                "use_fqdn_as_uuid" => {
                    matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes")
                }
                _ => false,
            };
            if allow {
                out.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }
    out
}

fn detected(fields: &[Fields]) -> Option<(&str, &str, &str)> {
    let first = fields.first()?;
    let server = first.get("wapt_server")?.as_str();
    let mut certificate = "";
    for item in fields.iter().filter(|v| v["wapt_server"] == server) {
        let verify = item.get("verify_cert").map(String::as_str).unwrap_or("");
        match verify.to_ascii_lowercase().as_str() {
            "" | "no" | "false" | "disabled" | "off" | "none" | "0" => continue,
            "yes" | "true" | "1" | "on" => break,
            _ => {
                certificate = verify;
                break;
            }
        }
    }
    Some((server, certificate, first.get("source")?))
}

// Le certificat de confiance peut être un bundle. Seuls des blocs CERTIFICATE
// complets sont acceptés. Même un seul bloc de clé privée invalide le fichier.
fn pem_blocks(raw: &[u8]) -> Result<Vec<&[u8]>, String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let mut input = std::str::from_utf8(raw)
        .map_err(|_| BAD_CERT)?
        .trim_start_matches('\u{feff}')
        .trim();
    let mut blocks = Vec::new();
    while !input.is_empty() {
        // Les bundles d’autorités peuvent contenir des légendes de certificats.
        if input.starts_with('#') {
            let (line, rest) = input.split_once('\n').unwrap_or((input, ""));
            if line.contains("-----") {
                return Err(BAD_CERT.into());
            }
            input = rest.trim_start();
            continue;
        }
        let (base64, rest) = input
            .strip_prefix(BEGIN)
            .and_then(|s| s.split_once(END))
            .ok_or(BAD_CERT)?;
        let body = base64.trim();
        if body.is_empty()
            || !body.bytes().all(|c| {
                c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || b"+/=".contains(&c)
            })
        {
            return Err(BAD_CERT.into());
        }
        blocks.push(body.as_bytes());
        input = rest.trim_start();
    }
    if blocks.is_empty() {
        return Err(BAD_CERT.into());
    }
    Ok(blocks)
}

// Refuser des octets ajoutés à un certificat DER avant le décodage X.509.
fn exact_der(der: &[u8]) -> bool {
    if !der.starts_with(&[0x30]) || der.len() < 4 {
        return false;
    }
    let marker = der[1] as usize;
    let (header, len) = if marker < 128 {
        (2, marker)
    } else {
        let digits = marker & 127;
        if !(1..=3).contains(&digits) || 2 + digits >= der.len() || der[2] == 0 {
            return false;
        }
        (
            2 + digits,
            der[2..2 + digits]
                .iter()
                .fold(0usize, |x, b| (x << 8) | (*b as usize)),
        )
    };
    header + len == der.len() && der.get(header) == Some(&0x30)
}

#[cfg(windows)]
fn normalize_cert(raw: &[u8]) -> Result<Vec<u8>, String> {
    use windows::core::PSTR;
    use windows::Win32::Security::Cryptography::*;
    let mut normalized = Vec::new();
    let mut valid = false;
    let binary = raw.starts_with(&[0x30]);
    let blocks = if binary { vec![raw] } else { pem_blocks(raw)? };
    for block in blocks {
        let der = if binary {
            block.to_owned()
        } else {
            let mut buf = vec![0u8; block.len()];
            let mut size = buf.len() as u32;
            unsafe {
                CryptStringToBinaryA(
                    block,
                    CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_STRICT.0),
                    Some(buf.as_mut_ptr()),
                    &mut size,
                    None,
                    None,
                )
            }
            .map_err(|_| BAD_CERT)?;
            buf.truncate(size as usize);
            buf
        };
        if !exact_der(&der) {
            return Err(BAD_CERT.into());
        }
        unsafe {
            let context = CertCreateCertificateContext(X509_ASN_ENCODING, &der);
            if context.is_null() {
                return Err(BAD_CERT.into());
            }
            valid |= CertVerifyTimeValidity(None, (*context).pCertInfo) == 0;
            let _ = CertFreeCertificateContext(Some(context));
            let mut n = 0;
            CryptBinaryToStringA(&der, CRYPT_STRING_BASE64HEADER, None, &mut n)
                .ok()
                .map_err(|_| BAD_CERT)?;
            let mut output = vec![0u8; n as usize];
            CryptBinaryToStringA(
                &der,
                CRYPT_STRING_BASE64HEADER,
                Some(PSTR(output.as_mut_ptr())),
                &mut n,
            )
            .ok()
            .map_err(|_| BAD_CERT)?;
            normalized.extend_from_slice(&output[..n as usize]);
        }
    }
    if !valid {
        return Err(if expiry::expired(raw) { EXPIRED } else { NOT_VALID }.into());
    }
    Ok(normalized)
}

#[cfg(not(windows))]
fn normalize_cert(_raw: &[u8]) -> Result<Vec<u8>, String> {
    Err("L’analyse X.509 nécessite le magasin de certificats de Windows.".into())
}

// Certains codes Win32 liés à SMB sont regroupés sous NotFound ou Uncategorized.
// Les distinguer avant le repli sur ErrorKind, sans journaliser le message système.
fn certificate_state(kind: io::ErrorKind, win32: Option<i32>) -> &'static str {
    use io::ErrorKind;
    match win32 {
        Some(2 | 3) => "missing", // fichier ou chemin introuvable
        // Accès, informations de connexion et restrictions du compte.
        Some(5 | 65 | 86 | 1219 | 1244 | 1245 | 1314 | 1317) => "denied",
        Some(1326..=1331 | 1380 | 1385 | 1793 | 1907 | 1909 | 2202) => "denied",
        Some(123 | 161 | 206) => "invalid",
        // Lecteur absent, partage indisponible, verrouillage, réseau ou délai dépassé.
        Some(15 | 32 | 33 | 53 | 55 | 58 | 59 | 64 | 67 | 121) => "unavailable",
        Some(1201 | 1203 | 1222 | 1231 | 1232 | 2250) => "unavailable",
        _ => match kind {
            ErrorKind::NotFound => "missing",
            ErrorKind::PermissionDenied => "denied",
            ErrorKind::InvalidData | ErrorKind::InvalidInput => "invalid",
            _ => "unavailable",
        },
    }
}

fn read_public<T>(
    path: &str,
    signer: bool,
    validate: impl FnOnce(&[u8]) -> Result<T, String>,
) -> Result<T, String> {
    let start = Instant::now();
    let network = remote(path);
    let phase = match (signer, network) {
        (false, false) => "ca",
        (false, true) => "ca_network",
        (true, false) => "signature",
        (true, true) => "signature_network",
    };
    if network {
        crate::diagnostics::event(phase, "start", 0, None);
    }
    let record =
        |status| crate::diagnostics::event(phase, status, start.elapsed().as_millis(), None);
    let bad = if network { SHARE_ERROR } else { NO_CERT };
    let failure = |e: io::Error| {
        let win32 = cfg!(windows).then(|| e.raw_os_error()).flatten();
        crate::diagnostics::event(
            phase,
            certificate_state(e.kind(), win32),
            start.elapsed().as_millis(),
            win32.and_then(|v| u16::try_from(v).ok()),
        );
        bad
    };
    // Exclure les liens symboliques et points d’analyse du fichier lui-même.
    let info = fs::symlink_metadata(path).map_err(failure)?;
    #[cfg(windows)]
    let redirected = {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    };
    #[cfg(not(windows))]
    let redirected = info.is_symlink();
    if redirected || !info.is_file() {
        record("invalid");
        return Err(NOT_DIRECT.into());
    }
    let raw = read_bounded(Path::new(path)).map_err(failure)?;
    let result = validate(&raw);
    record(if result.is_ok() { "ok" } else { "invalid" });
    result
}

fn cert(path: &str) -> Result<Vec<u8>, String> {
    if path.is_empty() {
        return Ok(Vec::new());
    }
    if !is_cert_path(path, false) {
        return Err(BAD_CERT.into());
    }
    read_public(path, false, normalize_cert)
}

fn render(server: &str, certificate: &str, extra: &Fields) -> String {
    let verify = if certificate.is_empty() {
        "1"
    } else {
        certificate
    };
    let mut text = format!("[global]\r\nwapt_server={server}\r\nverify_cert={verify}\r\nuse_kerberos=True\r\nservice_auth_type=waptserver-ldap\r\n");
    for (key, value) in extra {
        text.push_str(key);
        text.push('=');
        text.push_str(value);
        text.push_str("\r\n");
    }
    text
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let msg = NOT_SAVED;
    let dir = path.parent().ok_or(msg)?;
    fs::create_dir_all(dir).map_err(|_| msg)?;
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| msg)?
        .as_nanos();
    let temp = dir.join(format!(".profil-{}-{id}.tmp", std::process::id()));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp).map_err(|_| msg)?;
    let written = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if written.and_then(|_| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(temp);
        return Err(msg.into());
    }
    Ok(())
}

fn personal(extra: &Fields) -> &str {
    extra.get(PERSONAL_KEY).map(String::as_str).unwrap_or("")
}

fn info(server: &str, certificate: &str, source: &str, extra: &Fields) -> Value {
    let signer = personal(extra);
    let imported = Path::new(certificate)
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|s| s.strip_prefix("serveur-"))
        .and_then(|s| s.strip_suffix(".pem"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|n| n.is_ascii_digit()))
        && local().is_ok_and(|base| {
            Path::new(certificate).parent()
                == Some(
                    base.join("DEMO00-WaptExternalTools")
                        .join("Profil")
                        .as_path(),
                )
        });
    json!({"server":server,"certificate":certificate,"source":source,"windowsUser":user(),
        "personal":signer,"personalRemote":!signer.is_empty() && remote(signer),
        "certificateRemote":!certificate.is_empty() && remote(certificate),"certificateImported":imported})
}

// Autoriser exactement les chemins du profil correspondant au serveur, ou du
// dernier choix Windows du même type. Aucun accès au chemin fourni par la page
// avant ce test, y compris pour déterminer s’il s’agit d’un lecteur mappé.
fn approved(server: &str, path: &str, key: &str, sources: &[Fields], picked: Option<&str>) -> bool {
    path.is_empty()
        || (is_cert_path(path, true)
            && (picked == Some(path)
                || sources.iter().any(|src| {
                    src.get("wapt_server").is_some_and(|s| s == server)
                        && src.get(key).is_some_and(|s| s == path)
                        && !(unc(path) && src.get("source").is_some_and(|s| s == "Agent WAPT"))
                })))
}

fn store(server: &str, certificate: &str, source: &str, extra: &Fields) -> Result<Value, String> {
    let destination = config()?;
    let server = https(server)?;
    let mut certificate = certificate.to_owned();
    if !certificate.is_empty() {
        if !is_cert_path(&certificate, true) {
            return Err(BAD_CERT.into());
        }
        let (normalized, binary) = read_public(&certificate, false, |raw| {
            Ok((normalize_cert(raw)?, raw.starts_with(&[0x30])))
        })?;
        if remote(&certificate) || binary {
            // WAPT attend du PEM. Un CA distant est importé une fois pour que
            // le profil fonctionne encore si le lecteur réseau est déconnecté.
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| MODIFIED)?
                .as_nanos();
            let pem = destination.with_file_name(format!("serveur-{stamp}.pem"));
            certificate = pem.to_str().ok_or(BAD_CERT)?.into();
            if !is_cert_path(&certificate, false) {
                return Err(BAD_CERT.into());
            }
            atomic_write(&pem, &normalized)?;
        }
    }
    let text = render(&server, &certificate, extra);
    atomic_write(&destination, text.as_bytes())?;
    Ok(info(&server, &certificate, source, extra))
}

fn checked(data: &[u8]) -> Result<(String, String), String> {
    let settings = parse(data)?;
    let server = settings.get("wapt_server").ok_or(MODIFIED)?.clone();
    let certificate = match settings.get("verify_cert").map(String::as_str) {
        Some("1") => String::new(),
        Some(path) if is_cert_path(path, false) => path.to_owned(),
        _ => return Err(MODIFIED.into()),
    };
    let extra = supplemental(&server, &[settings]);
    if render(&server, &certificate, &extra).as_bytes() != data {
        return Err(MODIFIED.into());
    }
    Ok((server, certificate))
}

/// Valeur à conserver en mémoire et à comparer après connexion, avant toute
/// confirmation et juste avant l’appel à wapt-get. Ne jamais l’envoyer à la page.
pub fn snapshot() -> Result<Vec<u8>, String> {
    let mut data = read_local(&config()?)?;
    let (_, certificate) = checked(&data)?;
    data.push(0);
    data.extend(cert(&certificate)?);
    Ok(data)
}

pub fn init() -> Result<Value, String> {
    let path = config()?;
    if path.exists() {
        let raw = read_local(&path)?;
        let (server, certificate) = checked(&raw)?;
        let settings = parse(&raw)?;
        if !certificate.is_empty() && remote(&certificate) {
            return store(
                &server,
                &certificate,
                "Profil WAPTEXT",
                &supplemental(&server, &[settings]),
            );
        }
        cert(&certificate)?;
        return Ok(info(&server, &certificate, "Profil WAPTEXT", &settings));
    }
    let options = sources();
    match detected(&options) {
        Some((server, certificate, source)) => {
            if source == "Configuration externe" && crate::master::portable_active() {
                return Err(TO_CONFIRM.into());
            }
            if !approved(server, certificate, "verify_cert", &options, None) {
                return Err(PICK_REQUIRED.into());
            }
            store(server, certificate, source, &supplemental(server, &options))
        }
        None => Ok(info("", "", "Configuration HTTPS requise", &Fields::new())),
    }
}

/// Profil tel qu’il servirait à la connexion. Rien n’est enregistré ni copié.
pub(crate) fn reading() -> Result<Value, String> {
    let path = config()?;
    if path.exists() {
        let raw = read_local(&path)?;
        let (server, certificate) = checked(&raw)?;
        return Ok(info(&server, &certificate, "Profil WAPTEXT", &parse(&raw)?));
    }
    let options = sources();
    Ok(match detected(&options) {
        Some((server, certificate, source)) => info(server, certificate, source, &Fields::new()),
        None => info("", "", "", &Fields::new()),
    })
}

pub fn save(server: &str, certificate: &str) -> Result<Value, String> {
    save_manual(server, certificate, None)
}

pub fn save_with_personal(
    server: &str,
    certificate: &str,
    personal: &str,
) -> Result<Value, String> {
    save_manual(server, certificate, Some(personal))
}

/// Adresse et autorités d’un test de lecture. Mêmes autorisations de fichier que
/// l’enregistrement, mais rien n’est copié ni écrit.
pub(crate) fn trust(server: &str, certificate: &str) -> Result<(String, Vec<u8>), String> {
    let server = https(server)?;
    let mut trusted = sources();
    if let Ok(raw) = config().and_then(|path| read_local(&path)) {
        if checked(&raw).is_ok() {
            trusted.push(parse(&raw)?);
        }
    }
    let choice = CHOSEN.lock().map_err(|_| PICK_REQUIRED)?[0].clone();
    if !approved(
        &server,
        certificate,
        "verify_cert",
        &trusted,
        choice.as_deref(),
    ) {
        return Err(PICK_REQUIRED.into());
    }
    let pem = if certificate.is_empty() {
        vec![]
    } else {
        read_public(certificate, false, normalize_cert)?
    };
    Ok((server, pem))
}

fn save_manual(server: &str, certificate: &str, signer: Option<&str>) -> Result<Value, String> {
    let server = https(server)?;
    let mut trusted = sources();
    let mut extra = supplemental(&server, &trusted);
    if let Ok(raw) = read_local(&config()?) {
        if checked(&raw).is_ok_and(|(saved, _)| saved == server) {
            let previous = parse(&raw)?;
            extra.remove(PERSONAL_KEY);
            if let Some(value) = previous.get(PERSONAL_KEY) {
                extra.insert(PERSONAL_KEY.into(), value.clone());
            }
            trusted.push(previous);
        }
    }
    let choices = CHOSEN.lock().map_err(|_| PICK_REQUIRED)?.clone();
    if !approved(
        &server,
        certificate,
        "verify_cert",
        &trusted,
        choices[0].as_deref(),
    ) {
        return Err(PICK_REQUIRED.into());
    }
    if let Some(signer) = signer {
        if !approved(
            &server,
            signer,
            PERSONAL_KEY,
            &trusted,
            choices[1].as_deref(),
        ) {
            return Err(PICK_REQUIRED.into());
        }
        extra.remove(PERSONAL_KEY);
        if !signer.is_empty() {
            extra.insert(PERSONAL_KEY.into(), signer.into());
        }
    }
    store(&server, certificate, "Profil WAPTEXT", &extra)
}

/// Seul contrôle explicite du certificat personnel. Aucune recherche de clé
/// voisine, aucune copie du certificat de signature ni ouverture de session.
pub fn check_personal(selection: &str) -> Result<Value, String> {
    // Un contrôle est possible avant la première sauvegarde, à condition
    // que le fichier provienne du dialogue de sélection Windows.
    if !selection.is_empty()
        && CHOSEN.lock().map_err(|_| PICK_REQUIRED)?[1].as_deref() == Some(selection)
    {
        return inspect_personal(selection);
    }
    let raw = read_local(&config()?)?;
    checked(&raw)?;
    let settings = parse(&raw)?;
    let path = personal(&settings);
    if path.is_empty() {
        return Err("Enregistrez d’abord le certificat public personnel de signature WAPT.".into());
    }
    if !selection.is_empty() && selection != path {
        return Err(PICK_REQUIRED.into());
    }
    if settings
        .get("client_private_key")
        .is_some_and(|key| key.eq_ignore_ascii_case(path))
    {
        return Err(BAD_PERSONAL.into());
    }
    inspect_personal(path)
}
fn inspect_personal(path: &str) -> Result<Value, String> {
    let until = read_public(path, true, |raw| validate_personal(raw).map(|()| expiry::until(raw)))?;
    let until = until.map(|day| format!(" jusqu’au {day}")).unwrap_or_default();
    Ok(
        json!({"message":format!("Certificat public personnel accessible et en cours de validité{until}. La clé privée n’a pas été vérifiée."),"personal":path,"personalRemote":remote(path)}),
    )
}

fn validate_personal(bytes: &[u8]) -> Result<(), String> {
    if expiry::head_expired(bytes) {
        return Err(EXPIRED_PERSONAL.into());
    }
    normalize_cert(bytes).map_err(|_| BAD_PERSONAL)?;
    // Dans un bundle, contrôler la date du certificat de tête indépendamment
    // des autorités éventuellement encore valides qui le suivent.
    if !bytes.starts_with(&[0x30]) {
        let blocks = pem_blocks(bytes).map_err(|_| BAD_PERSONAL)?;
        if blocks.len() > 1 {
            let first = [
                b"-----BEGIN CERTIFICATE-----\n".as_slice(),
                blocks[0],
                b"\n-----END CERTIFICATE-----\n",
            ]
            .concat();
            normalize_cert(&first).map_err(|_| BAD_PERSONAL)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SERVER: &str = "https://wapt.example.invalid";
    const BUNDLE: &str = r"C:\Users\Exemple\AppData\Local\waptconsole\ssl\deux autorités.crt";
    const PERSONAL: &str = r"X:\Signatures\Opérateur.crt";

    #[test]
    fn certificate_errors_distinguish_missing_file_denied_share_and_bad_contents() {
        use io::ErrorKind::*;
        assert_eq!(certificate_state(NotFound, None), "missing");
        assert_eq!(certificate_state(PermissionDenied, None), "denied");
        assert_eq!(certificate_state(InvalidData, None), "invalid");
        assert_eq!(certificate_state(TimedOut, None), "unavailable");
        for code in [2, 3] {
            assert_eq!(certificate_state(Other, Some(code)), "missing");
        }
        for code in [5, 65, 1219, 1326, 1909] {
            assert_eq!(certificate_state(Other, Some(code)), "denied");
        }
        for code in [15, 32, 53, 67, 121, 1201, 1231, 2250] {
            assert_eq!(certificate_state(NotFound, Some(code)), "unavailable");
        }
    }

    fn source(title: &str, server: &str, verify: &str) -> Fields {
        let mut v =
            parse(format!("[global]\nwapt_server={server}\nverify_cert={verify}\n").as_bytes())
                .unwrap();
        v.insert("source".into(), title.into());
        v
    }

    #[test]
    fn legacy_french_ini() {
        let x=parse(b"[global]\r\nwapt_server=https://wapt.invalid\r\nverify_cert=C:\\r\xe9seau\\ca.crt\r\n").unwrap();
        assert_eq!(x["verify_cert"], r"C:\réseau\ca.crt")
    }
    #[test]
    fn console_priority_same_server_agent_identity() {
        let mut console = source("Console WAPT", "HTTPS://WAPT.example.invalid:443/", BUNDLE);
        console.insert("personal_certificate_path".into(), PERSONAL.into());
        let mut agent = source("Agent WAPT", SERVER, "False");
        agent.insert("uuid".into(), "HOTE-1".into());
        agent.insert("spn_domain".into(), "example.invalid".into());
        agent.insert(
            "client_certificate".into(),
            r"C:\wapt\private\HOTE-1.crt".into(),
        );
        agent.insert(
            "client_private_key".into(),
            r"C:\wapt\private\HOTE-1.pem".into(),
        );
        let list = [console, agent];
        assert_eq!(detected(&list), Some((SERVER, BUNDLE, "Console WAPT")));
        let extra = supplemental(SERVER, &list);
        assert_eq!(extra["personal_certificate_path"], PERSONAL);
        assert_eq!(extra["uuid"], "HOTE-1");
        assert_eq!(extra["spn_domain"], "example.invalid");
        assert_eq!(extra["client_certificate"], r"C:\wapt\private\HOTE-1.crt");
        assert_eq!(extra["client_private_key"], r"C:\wapt\private\HOTE-1.pem");
        let body = render(SERVER, BUNDLE, &extra);
        assert!(body.contains("use_kerberos=True\r\nservice_auth_type=waptserver-ldap"));
        assert_eq!(
            checked(body.as_bytes()).unwrap(),
            (SERVER.into(), BUNDLE.into())
        );
    }

    #[test]
    fn no_cross_server_identity_leak() {
        let mut c = source("Console", SERVER, BUNDLE);
        c.insert("personal_certificate_path".into(), PERSONAL.into());
        let mut a = source("Agent", "https://other.invalid", "True");
        a.insert(
            "client_private_key".into(),
            r"C:\agent\private\host.pem".into(),
        );
        let list = [c, a];
        assert!(!supplemental(SERVER, &list).contains_key("client_private_key"));
        assert!(supplemental("https://third.invalid", &list).is_empty());
        assert!(
            !supplemental("https://other.invalid", &list).contains_key("personal_certificate_path")
        );
        assert_eq!(detected(&[]), None);
    }

    #[test]
    fn legacy_disabled_becomes_standard_tls() {
        for value in ["False", "No", "OFF", "0", "", "True", "Yes", "1"] {
            let list = [source("Agent WAPT", SERVER, value)];
            let (srv, path, _) = detected(&list).unwrap();
            let body = render(srv, path, &supplemental(srv, &list));
            assert!(body.contains("verify_cert=1\r\n"));
            assert!(checked(body.as_bytes()).is_ok());
        }
        let list = [
            source("Console", SERVER, "0"),
            source("Agent", SERVER, BUNDLE),
        ];
        assert_eq!(detected(&list), Some((SERVER, BUNDLE, "Console")));
    }

    #[test]
    fn explicit_https_destinations() {
        for url in [
            "https://service",
            "https://server.example.invalid:8443/WAPT",
            "https://[2001:db8::1]:444",
            "https://192.0.2.1",
        ] {
            assert_eq!(https(url).unwrap(), url)
        }
        for url in [
            "http://server.invalid",
            "https://user:pw@example.invalid",
            "https://x?y",
            "https://x#y",
            "https://x/..",
            "https://x/%2e%2e",
            "https://x//y",
            "https://x:0",
            "https://x:65536",
            "https://x\nverify_cert=0",
            "https://256.1.1.1",
            "https://1",
            "https://a..b",
            "https://[x]",
            "https:///",
        ] {
            assert!(https(url).is_err(), "URL acceptée {url}");
        }
    }

    #[test]
    fn secrets_and_other_sections_omitted() {
        let raw=format!("[global]\nWAPT_SERVER={SERVER}\nverify_cert=0\nuser=NE-PAS-COPIER\npassword=NE-PAS-COPIER\nclient_private_key=NE-PAS-COPIER\ntoken=NE-PAS-COPIER\n[repository]\nwapt_server=https://other.invalid\nspn_domain=NE-PAS-COPIER\n");
        let parsed = parse(raw.as_bytes()).unwrap();
        let body = render(SERVER, "", &supplemental(SERVER, &[parsed]));
        assert!(!body.contains("NE-PAS-COPIER"));
        assert!(!body.contains("other.invalid"));
        let bom = [&[0xef, 0xbb, 0xbf][..], raw.as_bytes()].concat();
        assert_eq!(parse(&bom).unwrap()["wapt_server"], SERVER);
        let utf16 = std::iter::once(0xfeff)
            .chain(raw.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        assert_eq!(parse(&utf16).unwrap()["wapt_server"], SERVER);
    }

    #[test]
    fn refuse_ambiguous_ini() {
        let prefix = format!("[global]\nwapt_server={SERVER}\nverify_cert=1\n");
        for tail in [
            "[global]\n",
            "wapt_server=https://evil.invalid",
            "VERIFY_CERT=0",
            "verify_cert:0",
        ] {
            assert!(parse(format!("{prefix}{tail}").as_bytes()).is_err());
        }
    }

    #[test]
    fn private_profile_rejects_noncanonical_edits() {
        let raw = render(SERVER, "", &Fields::new());
        assert!(checked(raw.as_bytes()).is_ok());
        for v in [
            raw.replace("verify_cert=1", "verify_cert=0"),
            raw.replace("use_kerberos=True", "use_kerberos=False"),
            raw.replace("https://", "http://"),
            format!("{raw}wapt_upload_url=https://other.invalid\r\n"),
            format!("{raw}[repository]\r\nrepo_url=https://other.invalid\r\n"),
        ] {
            assert!(checked(v.as_bytes()).is_err());
        }
    }

    #[test]
    fn certificate_paths_only() {
        for path in [
            r"D:\Document\certif.CER",
            BUNDLE,
            PERSONAL,
            r"C:\certs\ca.PEM",
        ] {
            assert!(is_cert_path(path, false));
        }
        let share = r"\\server.example.invalid\certificates\tech.crt";
        assert!(is_cert_path(share, true));
        assert!(!is_cert_path(share, false));
        for path in [
            r"..\ca.crt",
            r"C:\X\..\cert.crt",
            r"\\?\C:\ca.pem",
            r"C:\ca.pem:extra.crt",
            r"C:\private.key",
            r"C:\cert.key.pem",
            r"\\partage\cert\private.pem",
            r"\\?\UNC\partage\cert\public.crt",
            r"\\.\pipe\cert.pem",
            r"\\partage\IPC$\nom.crt",
            r"\\partage\cert\NUL.crt",
            r"Z:\certs\AUX.pem",
            r"Z:\certs\..\foo.crt",
            r"Z:\certs\.. \foo.crt",
            r"Z:\certs\foo.crt:bar.cer",
            r"Z:\certs\foo.p12",
            "C:\\test.crt\nverify_cert=0",
            "https://example.invalid/ca.pem",
        ] {
            assert!(!is_cert_path(path, true));
        }
    }

    #[test]
    fn public_path_requires_native_selection_or_matching_source() {
        let public = r"\\fichiers.exemple.invalid\Déploiement\Équipe\autorités.pem";
        let signer = r"\\fichiers.exemple.invalid\Déploiement\Équipe\technicien.crt";
        let mut console = source("Console WAPT", SERVER, public);
        console.insert(PERSONAL_KEY.into(), signer.into());
        let sources = [console];
        assert!(approved(SERVER, public, "verify_cert", &sources, None));
        assert!(approved(SERVER, signer, PERSONAL_KEY, &sources, None));
        assert!(!approved(SERVER, signer, "verify_cert", &sources, None));
        assert!(!approved(SERVER, public, PERSONAL_KEY, &sources, None));
        assert!(!approved(
            "https://autre.invalid",
            signer,
            PERSONAL_KEY,
            &sources,
            None
        ));
        assert!(!approved(SERVER, public, "verify_cert", &[], None));
        assert!(!approved(SERVER, PERSONAL, PERSONAL_KEY, &[], None));
        assert!(!approved(SERVER, public, "verify_cert", &[], Some(signer)));
        assert!(approved(SERVER, public, "verify_cert", &[], Some(public)));
        assert!(approved(
            SERVER,
            PERSONAL,
            PERSONAL_KEY,
            &[],
            Some(PERSONAL)
        ));
        assert!(!approved(
            SERVER,
            public,
            "verify_cert",
            &[source("Agent WAPT", SERVER, public)],
            None
        ));
    }

    #[test]
    fn offline_personal_certificate_path_is_never_a_tls_fallback() {
        let public = r"\\fichiers.example.invalid\CA\chaîne.pem";
        let signer = r"\\fichiers.example.invalid\Signatures\opérateur.crt";
        let mut console = source("Console WAPT", SERVER, public);
        console.insert(PERSONAL_KEY.into(), signer.into());
        let extra = supplemental(SERVER, &[console]);
        let discovered = info(SERVER, public, "Console WAPT", &extra);
        assert_eq!(discovered["personal"], signer);
        assert_eq!(discovered["personalRemote"], true);
        assert_eq!(discovered["certificateRemote"], true);
        assert_eq!(discovered["certificateImported"], false);
        let url = render(SERVER, "", &extra);
        assert!(url.contains("verify_cert=1\r\n"));
        assert!(url.contains(&format!("personal_certificate_path={signer}\r\n")));
        assert!(checked(url.as_bytes()).is_ok());
        assert!(checked(render(SERVER, public, &extra).as_bytes()).is_err());
        assert!(checked(render(SERVER, BUNDLE, &extra).as_bytes()).is_ok());
    }

    #[test]
    fn public_chain_without_private_material() {
        let block = "-----BEGIN CERTIFICATE-----\r\nYWJj\r\n-----END CERTIFICATE-----\r\n";
        let chain = format!("\u{feff}{block}\n{block}");
        assert_eq!(pem_blocks(chain.as_bytes()).unwrap().len(), 2);
        for bad in [
            "",
            "-----BEGIN CERTIFICATE-----\na",
            "-----BEGIN PRIVATE KEY-----\nPRIVATE\n-----END PRIVATE KEY-----",
            &format!("{block}-----BEGIN RSA PRIVATE KEY-----\nYWJj\n-----END RSA PRIVATE KEY-----"),
            &format!("{block}log"),
        ] {
            assert!(pem_blocks(bad.as_bytes()).is_err());
        }
    }

    #[test]
    fn no_trailing_data_or_unbounded_der() {
        assert!(exact_der(&[0x30, 2, 0x30, 0]));
        for bad in [
            &[][..],
            &[0x30, 2, 0x30],
            &[0x30, 2, 0x30, 0, 1],
            &[0x30, 0x80, 0x30, 0],
            &[0x30, 0x84, 0xff, 0xff, 0xff, 0xff],
            &[0x30, 2, 2, 0],
        ] {
            assert!(!exact_der(bad));
        }
    }
}
