//! Session WAPT native, liée à une seule origine HTTPS.
//! Schémas de référence WAPT 2.6.1.17765 et 2.7.0.19718 (auth.py et server.py).
//! Les informations d'authentification ne traversent jamais la WebView en retour.
use crate::{diagnostics::event, string};
use rcgen::{
    CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, KeyPair, KeyUsagePurpose,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering::SeqCst},
    Arc, Mutex, MutexGuard, PoisonError,
};
use std::time::Duration;
use std::time::Instant;
use ureq::{
    http::{HeaderMap, Response},
    tls::{parse_pem, Certificate, ClientCert, PemItem, PrivateKey, RootCerts, TlsConfig},
    Agent, Body,
};
use zeroize::Zeroizing;
pub(crate) mod cause;
mod lignes;
mod reach;
mod sso;
pub(crate) use lignes::suivre;
pub(crate) use reach::reach;
use sso::{Challenge, Login};
type Result<T> = std::result::Result<T, String>;
const TLS:&str="HTTPS · Échec de validation TLS. Vérifiez le nom du serveur, sa chaîne de confiance, les certificats et l’heure du poste.";
const CERT:&str="HTTPS · Certificat de session WAPT non utilisable. Vérifiez la signature des certificats clients sur le serveur.";
const COOKIE:&str="Connexion acceptée, mais aucun cookie de session exploitable. Vérifiez les sessions WAPT et le proxy HTTPS.";
const LOGIN: &str = "Connexion · Réponse d’authentification WAPT incomplète ou refusée.";
const VERSION: &str =
    "Écriture bloquée. Le serveur doit confirmer la version Enterprise 2.6.1 compatible.";
pub(crate) const GESTURES: &str =
    "Demande bloquée. Le serveur doit confirmer la version Enterprise 2.6.1 ou 2.7.0.";
const NO_ROOT: &str = "Aucune autorité de confiance. Indiquez le fichier CA du serveur.";
const MAX: u64 = 128 * 1024 * 1024;
#[cfg(windows)]
const KERB:&str="Kerberos · Windows ne peut pas authentifier le service HTTP de ce serveur. Vérifiez la session du domaine, le VPN et le nom DNS complet.";
fn observed(phase: &str, start: Instant, code: u16) {
    let status = match code {
        200 => "ok",
        401 | 403 => "denied",
        404 => "missing",
        429 => "refused",
        _ => "failed",
    };
    event(phase, status, start.elapsed().as_millis(), Some(code));
}
fn classified(err: ureq::Error) -> String {
    // Seules des catégories constantes sortent du transport. Aucun message
    // de la pile TLS, du serveur, de SSPI ou du partage n'est enregistré.
    if let Some(issue) = cause::certificate(&err) {
        use rustls::CertificateError::*;
        let (state,reason)=match issue{
            NotValidForName|NotValidForNameContext{..}=>("name_mismatch","HTTPS · Le certificat TLS ne couvre pas le nom DNS demandé. Vérifiez le nom complet du serveur."),
            UnknownIssuer=>("unknown_issuer","HTTPS · Autorité TLS inconnue. Vérifiez le fichier CA et les certificats intermédiaires du serveur."),
            Expired|ExpiredContext{..}=>("expired","HTTPS · Certificat TLS expiré. Vérifiez la date du poste et la validité de la chaîne."),
            NotValidYet|NotValidYetContext{..}=>("not_yet_valid","HTTPS · Certificat TLS pas encore valide. Vérifiez l’heure du poste."),
            Revoked=>("revoked","HTTPS · Certificat TLS révoqué. Contactez l’administrateur du serveur."),
            _=>("invalid",TLS),
        };
        event("tls", state, 0, None);
        return reason.into();
    }
    let state = match &err {
        ureq::Error::Timeout(_) => "timeout",
        ureq::Error::HostNotFound => "dns",
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => "tls",
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => "tls",
        _ => "unavailable",
    };
    event("tls", state, 0, None);
    match err {
        ureq::Error::Timeout(_) => "Délai HTTP dépassé. Vérifiez le réseau et le VPN.",
        ureq::Error::HostNotFound => {
            "DNS · Serveur WAPT introuvable. Vérifiez le nom complet et le VPN."
        }
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => TLS,
        ureq::Error::ConnectionFailed => {
            "Serveur HTTPS inaccessible. Vérifiez le réseau et le VPN."
        }
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => TLS,
        _ => "Communication HTTPS interrompue. Vérifiez le serveur et son certificat.",
    }
    .into()
}
fn chain(bytes: &[u8]) -> Result<Vec<Certificate<'static>>> {
    let mut list = vec![];
    for item in parse_pem(bytes) {
        match item {
            Ok(PemItem::Certificate(c)) => list.push(c),
            _ => return Err(CERT.into()),
        }
    }
    if list.is_empty() {
        return Err(CERT.into());
    }
    Ok(list)
}
fn roots(pem: &[u8]) -> Result<RootCerts> {
    let list = if pem.is_empty() {
        rustls_native_certs::load_native_certs()
            .certs
            .into_iter()
            .map(|cert| Certificate::from_der(&cert).to_owned())
            .collect()
    } else {
        chain(pem)?
    };
    if list.is_empty() {
        return Err(NO_ROOT.into());
    }
    Ok(RootCerts::new_with_certs(&list))
}
fn agent(roots: RootCerts, identity: Option<ClientCert>) -> Agent {
    let tls = TlsConfig::builder()
        .root_certs(roots)
        .client_cert(identity)
        .build();
    let config = Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .proxy(None)
        .user_agent("WAPTEXT/3.1")
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_global(Some(Duration::from_secs(105)))
        .middleware(cause::watch);
    // Pendant un essai, le serveur fictif répond à la place du réseau.
    #[cfg(test)]
    let config = config.middleware(banc::relais());
    config.build().into()
}
fn csr(login: &str) -> Result<(KeyPair, String)> {
    let key = KeyPair::generate().map_err(|_| CERT)?;
    let mut params = CertificateParams::default();
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, login);
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    let request = params
        .serialize_request(&key)
        .map_err(|_| CERT)?
        .pem()
        .map_err(|_| CERT)?;
    Ok((key, request))
}
fn client_identity(value: &Value, key: &KeyPair) -> Result<ClientCert> {
    let certificates = chain(value.as_str().ok_or(CERT)?.as_bytes())?;
    let pem = Zeroizing::new(key.serialize_pem());
    let private = PrivateKey::from_pem(pem.as_bytes()).map_err(|_| CERT)?;
    Ok(ClientCert::new_with_certs(&certificates, private))
}
fn session(headers: &HeaderMap) -> Result<Option<Zeroizing<String>>> {
    let mut found = None;
    for value in headers.get_all("set-cookie") {
        let raw = value.to_str().map_err(|_| COOKIE)?;
        let Some((name, part)) = raw.split(';').next().unwrap_or("").trim().split_once('=') else {
            continue;
        };
        if name != "session" {
            continue;
        }
        if part.is_empty()
            || part.len() > 32768
            || !part
                .bytes()
                .all(|c| c.is_ascii_graphic() && !matches!(c, b';' | b',' | b'\\'))
        {
            return Err(COOKIE.into());
        }
        let val = format!("session={part}");
        if found.as_deref().is_some_and(|s| s != &val) {
            return Err(COOKIE.into());
        }
        found = Some(Zeroizing::new(val));
    }
    Ok(found)
}
fn version_ok(version: &str, edition: &str) -> bool {
    // 2.6.1.17765 : server.py renvoie waptutils.__version__ sans le numéro de build.
    if version == "2.6.1" {
        return edition.eq_ignore_ascii_case("enterprise");
    }
    let numbers: Vec<_> = version.split('.').collect();
    edition.eq_ignore_ascii_case("enterprise")
        && numbers.len() == 4
        && numbers[..3] == ["2", "6", "1"]
        && numbers[3]
            .parse::<u32>()
            .is_ok_and(|n| (17765..=17901).contains(&n))
}
fn result(body: &mut Value) -> Result<Value> {
    if body["success"] != true
        || body
            .get("error")
            .is_some_and(|v| !v.is_null() && v != false && v != "")
        || body.get("result").is_none()
    {
        return Err("Le serveur WAPT n’a pas confirmé le succès de la demande.".into());
    }
    Ok(body["result"].take())
}
fn spn(server: &str, domain: &str) -> Result<String> {
    let uri = server.parse::<ureq::http::Uri>().map_err(|_| TLS)?;
    let host = uri.host().ok_or(TLS)?;
    if uri.scheme_str() != Some("https")
        || host.parse::<std::net::IpAddr>().is_ok()
        || host.contains(':')
        || host.is_empty()
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
    {
        return Err("Kerberos nécessite le nom DNS du serveur WAPT.".into());
    }
    let realm = if domain.is_empty() {
        String::new()
    } else {
        format!("@{}", domain.to_ascii_uppercase())
    };
    Ok(format!("HTTP/{host}{realm}"))
}
#[cfg(any(windows, test))]
fn negotiate(
    agent: &Agent,
    server: &str,
    body: &[u8],
    token: &str,
    round: usize,
) -> Result<(Response<Body>, Challenge)> {
    let started = Instant::now();
    let reply = agent
        .post(format!("{server}/api/v3/login_kerberos"))
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Negotiate {}", token))
        .send(body)
        .map_err(classified)?;
    observed("kerberos", started, reply.status().as_u16());
    let challenge = sso::challenge(reply.headers(), reply.status().as_u16(), round)
        .inspect_err(|_| event("spnego", "refused", 0, None))?;
    Ok((reply, challenge))
}
#[cfg(windows)]
fn kerberos(
    agent: &Agent,
    server: &str,
    domain: &str,
    body: &[u8],
) -> Result<(Response<Body>, Login)> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use cross_krb5::{ClientCtx, InitiateFlags, Step};
    let principal = spn(server, domain).inspect_err(|_| event("kerberos", "invalid", 0, None))?;
    event("kerberos", "sso", 0, None);
    // SSPI du compte courant, aucune délégation. Conserver l'authentification mutuelle.
    let (mut client, initial) =
        ClientCtx::new(InitiateFlags::NEGOTIATE_TOKEN, None, &principal, None).map_err(|_| {
            event("sspi", "unavailable", 0, None);
            KERB
        })?;
    event("sspi", "ok", 0, None);
    let mut token = Zeroizing::new(STANDARD.encode(&*initial));
    for round in 0..3 {
        let (mut reply, challenge) = negotiate(agent, server, body, &token, round)?;
        let proof = match challenge {
            Challenge::Token(proof) => proof,
            Challenge::Rejected => return Ok((reply, Login::Rejected)),
            Challenge::CheckSession => return Ok((reply, Login::NativeSession)),
        };
        match client.step(&proof).map_err(|_| {
            event("spnego", "refused", 0, None);
            KERB
        })? {
            Step::Finished((_, extra)) => {
                if extra.is_some_and(|x| !x.is_empty()) {
                    return Err(KERB.into());
                }
                event("spnego", "ok", 0, None);
                return Ok((reply, Login::Mutual));
            }
            Step::Continue((next, t)) if reply.status().as_u16() == 401 => {
                let _ = reply.body_mut().with_config().limit(65536).read_to_vec();
                token = Zeroizing::new(STANDARD.encode(&*t));
                client = next;
            }
            _ => return Err(KERB.into()),
        }
    }
    Err(KERB.into())
}
#[cfg(not(windows))]
fn kerberos(_: &Agent, _: &str, _: &str, _: &[u8]) -> Result<(Response<Body>, Login)> {
    Err("La session Kerberos nécessite Windows.".into())
}
fn access_code(status: u16, first: bool, mtls: bool) -> String {
    match status{
        401 if first&&mtls=>"Inventaire · HTTP 401 dès la première lecture malgré le certificat client. Vérifiez la session WAPT, le relais HTTPS et les droits de lecture.",
        401 if first=>"Inventaire · HTTP 401 dès la première lecture. Le serveur n’a pas délivré de certificat client temporaire. Vérifiez la configuration des sessions WAPT.",
        401=>"Session WAPT expirée (HTTP 401). Reconnectez-vous.",
        431=>"HTTP 431 · En-tête trop volumineux. Vérifiez la taille des tickets Kerberos et les limites du proxy.",
        403=>"HTTP 403 · WAPT a refusé la demande. Vérifiez les droits du compte et le certificat client.",
        404=>"HTTP 404 · Cette fonction est absente sur ce serveur WAPT.",
        429=>"HTTP 429 · Limite de requêtes WAPT atteinte. Réessayez plus tard.",
        300..=399=>"Redirection HTTPS refusée. Utilisez l’adresse finale du serveur WAPT.",
        _=>return format!("Le serveur WAPT a répondu HTTP {status}.")
    }.into()
}
fn allowed(path: &str, post: bool) -> bool {
    if path
        .chars()
        .any(|c| c.is_control() || matches!(c, '#' | '\\' | ' '))
        || path.len() > 8192
    {
        return false;
    }
    if post {
        return matches!(
            path,
            "/api/v3/save_host_deploy" | "/api/v3/users_acls" | "/api/v3/host_tasks_status"
        );
    }
    matches!(
        path.split('?').next().unwrap_or(""),
        "/api/v1/hosts"
            | "/api/v1/host_data"
            | "/api/v3/host_tasks_status"
            | "/api/v2/waptagent_version"
            | "/api/v3/packages"
            | "/api/v3/hosts_for_package"
            | "/api/v3/reporting_exec"
            | "/api/v3/reporting_list"
            | "/api/v3/ping"
            | "/api/v3/get_ad_sites"
            | "/api/v3/get_ad_ou"
            | "/api/v3/global_config"
            | "/api/v3/users_acls"
            | "/api/v3/get_host_deploy"
            | "/api/v3/get_deploy_config"
            | "/api/v3/get_iso_config"
            | "/api/v3/check_winpe_exist"
            | "/api/v3/hosts_mac_broadcast"
            | "/api/v3/connected_wol_relays"
            | "/api/v3/windows_updates"
            | "/api/v3/hosts_for_wua"
            | "/api/v3/audit_data"
            | "/api/v3/packages_for_hosts"
            | "/api/v3/trusted_signers_certificates"
            | "/api/v3/get_current_user_acls"
            | "/api/v3/licences"
            | "/api/v3/get_sync_version"
            | "/api/v2/wsusscan2_status"
            | "/api/v3/show_download_missing_cabs"
    ) || path == crate::queries::LOGONS
        || posted(path).is_some()
}
/// Un texte codé dans un chemin par `queries::encoded`. Toute autre écriture est refusée.
fn plain(raw: &str) -> Option<String> {
    let mut out = Vec::with_capacity(raw.len());
    let mut rest = raw.bytes();
    while let Some(b) = rest.next() {
        out.push(if b == b'%' {
            let pair = [rest.next()?, rest.next()?];
            u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
        } else {
            b
        })
    }
    String::from_utf8(out)
        .ok()
        .filter(|s| (1..=300).contains(&s.chars().count()) && !s.chars().any(char::is_control))
}
/// Deux lectures que WAPT ne rend qu’en POST, ou dont le GET coupe les noms à la virgule. Le corps
/// est écrit ici, d’après un chemin de lecture déjà borné. Ce ne sont jamais des écritures.
fn posted(path: &str) -> Option<(&'static str, Value)> {
    let (route, query) = path.split_once('?')?;
    let mut limit = None;
    let mut texts = vec![];
    let (route, field) = match route {
        "/api/v3/normalization_filter" => ("/api/v3/normalization_filter", "filter_string"),
        "/api/v3/hosts_for_normalization" => ("/api/v3/hosts_for_normalization", "name"),
        _ => return None,
    };
    for part in query.split('&') {
        match part.split_once('=')? {
            ("limit", n) if limit.is_none() => limit = Some(n.parse::<u32>().ok().filter(|n| *n > 0)?),
            (key, raw) if key == field => texts.push(plain(raw)?),
            _ => return None,
        }
    }
    let limit = limit?;
    let body = if field == "name" {
        (!texts.is_empty()).then(|| json!({"limit":limit,"normalizations_original_names":texts}))?
    } else {
        let [text] = <[String; 1]>::try_from(texts).ok()?;
        json!({"limit":limit,"filter_string":text})
    };
    Some((route, body))
}
const INSTALLED: &str = "/api/v3/hosts_for_package";
/// La même lecture, en POST. WAPT 2.7.0 répond 500 à tout GET sur ce chemin.
/// Seule une demande déjà faite en GET peut la produire : la page n’y a pas accès.
fn installed(path: &str) -> Option<Value> {
    let query = path.strip_prefix(INSTALLED)?.strip_prefix('?')?;
    let field = |key: &str| query.split('&').find_map(|p| p.strip_prefix(key));
    let package = field("package=")?.replace("%2B", "+");
    let limit = field("limit=")?.parse::<u32>().ok()?;
    crate::deploy::valid_package(&package).then(|| {
        json!({"package":[package],"limit":limit,"columns":["package","version","install_status",
            "last_audit_status","install_date","last_audit_on","host","host_computer_name","host_computer_fqdn"]})
    })
}
/// Échec d’un échange, avec le code HTTP quand le serveur a répondu.
struct Refused {
    code: u16,
    text: String,
}
impl From<String> for Refused {
    fn from(text: String) -> Self {
        Self { code: 0, text }
    }
}
impl From<&str> for Refused {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}
/// Nom du compte sans son domaine ni sa casse, comme le serveur le confirme.
pub(crate) fn principal(s: &str) -> String {
    s.rsplit('\\')
        .next()
        .unwrap_or("")
        .split('@')
        .next()
        .unwrap_or("")
        .to_lowercase()
}
fn validate_identity(result: &Value, login: &str, sso: bool) -> Result<()> {
    let auth = &result["auth_result"];
    let name = string(&auth["user"]);
    if name.is_empty() || principal(login) != principal(name) {
        return Err("L’identité confirmée par le serveur diffère du compte demandé.".into());
    }
    if sso && !matches!(string(&auth["auth_method"]), "kerb" | "kerberos") {
        return Err("Le serveur n’a pas confirmé une authentification Kerberos.".into());
    }
    Ok(())
}
/// Une session WAPT ouverte. Plusieurs lectures la partagent : le cookie est sous
/// verrou et une fermeture vaut aussitôt pour toutes.
pub struct Client {
    origin: String,
    agent: Agent,
    cookie: Mutex<Zeroizing<String>>,
    pub user: String,
    pub rights: Value,
    pub version: String,
    pub method: String,
    pub mtls: bool,
    pub writable: bool,
    /// Réveil, recherche Windows Update et retrait d’une fiche. Leur contrat a été
    /// lu dans WAPT 2.6.1 et 2.7.0, celui des autres écritures dans 2.6.1 seulement.
    pub gestures: bool,
    closed: AtomicBool,
    first: AtomicBool,
    /// Ce serveur ne rend les installations d’un paquet qu’en POST.
    by_post: AtomicBool,
}
/// Détention de la session WAPT par la console. L’abandonner ferme la session tout
/// de suite, même si une lecture arrêtée tient encore le client.
pub struct Liaison(Arc<Client>);
impl Liaison {
    pub fn new(client: Client) -> Self {
        Self(Arc::new(client))
    }
    /// Le même client, pour une lecture en tâche de fond.
    pub fn partager(&self) -> Arc<Client> {
        self.0.clone()
    }
}
impl std::ops::Deref for Liaison {
    type Target = Client;
    fn deref(&self) -> &Client {
        &self.0
    }
}
impl Drop for Liaison {
    fn drop(&mut self) {
        self.0.close()
    }
}
impl Client {
    pub fn login(task: &Value, profile: &[u8]) -> Result<Self> {
        Self::open(task, profile, kerberos)
    }
    fn open(
        task: &Value,
        profile: &[u8],
        windows: impl FnOnce(&Agent, &str, &str, &[u8]) -> Result<(Response<Body>, Login)>,
    ) -> Result<Self> {
        let (config, pem) = profile.split_at(profile.iter().position(|b| *b == 0).ok_or(TLS)?);
        let config = std::str::from_utf8(config).map_err(|_| TLS)?;
        let field = |key: &str| {
            config
                .lines()
                .find_map(|s| s.strip_prefix(key))
                .unwrap_or("")
        };
        let server = field("wapt_server=");
        if server.is_empty() || !server.starts_with("https://") || task["server"] != server {
            return Err("Le serveur a changé. Vérifiez le profil HTTPS.".into());
        }
        let root = roots(&pem[1..]).inspect_err(|_| event("ca", "invalid", 0, None))?;
        event(
            "ca",
            if pem.len() > 1 { "configured" } else { "local" },
            0,
            None,
        );
        let initial = agent(root.clone(), None);
        let login = string(&task["user"]);
        let sso = task["sso"] == true;
        let account = if sso {
            principal(login)
        } else {
            login.to_owned()
        };
        let login = account.as_str();
        let (key, request) = csr(login)?;
        let mut data = json!({"user":login,"password":"","client_csr":request,"get_token":false});
        if !sso {
            data["password"] = task["password"].clone();
            if !string(&task["otp"]).is_empty() {
                data["otp_code"] = task["otp"].clone();
            }
        }
        let bytes = Zeroizing::new(serde_json::to_vec(&data).map_err(|_| LOGIN)?);
        drop(data);
        let start = Instant::now();
        let (mut response, route) = if sso {
            windows(&initial, server, field("spn_domain="), &bytes)?
        } else {
            let reply = initial
                .post(format!("{server}/api/v3/login"))
                .header("Content-Type", "application/json")
                .send(&bytes[..])
                .map_err(classified)?;
            (reply, Login::Password)
        };
        let status = response.status().as_u16();
        observed("login", start, status);
        if status != 200 {
            if status == 401 {
                let b = response
                    .body_mut()
                    .with_config()
                    .limit(16384)
                    .read_to_string()
                    .unwrap_or_default();
                if b.contains("Missing TOTP") {
                    return Err("Un code temporaire est requis. Utilisez le mode Mot de passe avec votre code WAPT.".into());
                }
                if sso {
                    return Err("Kerberos · HTTP 401 à l’ouverture de session. Vérifiez le VPN et l’identité Windows. Aucun essai par mot de passe.".into());
                }
                return Err("Connexion · HTTP 401. Vérifiez l’identifiant, le mot de passe et le code temporaire.".into());
            }
            if sso && status == 404 {
                return Err("Kerberos · Le point de connexion SSO est indisponible sur ce serveur (HTTP 404).".into());
            }
            return Err(access_code(status, false, false));
        }
        if route == Login::Rejected {
            return Err(LOGIN.into());
        }
        let mut cookie = session(response.headers())
            .inspect_err(|_| event("cookie", "invalid", 0, None))?
            .ok_or_else(|| {
                event("cookie", "missing", 0, None);
                COOKIE
            })?;
        event("cookie", "ok", 0, None);
        let mut reply: Value = response
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_json()
            .map_err(|_| LOGIN)?;
        let mut res = result(&mut reply).map_err(|_| {
            event("login", "invalid", 0, None);
            LOGIN
        })?;
        validate_identity(&res, login, sso)
            .inspect_err(|_| event("session", "refused", 0, None))?;
        let method = string(&res["auth_result"]["auth_method"]).to_owned();
        let version = string(&res["version"]).to_owned();
        let edition = string(&res["edition"]);
        let writable = version_ok(&version, edition);
        let gestures =
            writable || edition.eq_ignore_ascii_case("enterprise") && sso::native_version(&version);
        if !writable {
            event("acl_write", "not_supported", 0, None);
            event("wads_write", "not_supported", 0, None);
        }
        let identity = match res.get("client_certificate") {
            None | Some(Value::Null) => None,
            Some(c) => Some(
                client_identity(c, &key)
                    .inspect_err(|_| event("client_cert", "invalid", 0, None))?,
            ),
        };
        let mut mtls = identity.is_some();
        let mut client = agent(root.clone(), identity);
        if route == Login::NativeSession {
            let upgraded = sso::confirm(&client, server, &mut cookie, &res, root, mtls)
                .inspect_err(|_| event("session", "refused", 0, None))?;
            if let Some(authenticated) = upgraded {
                client = authenticated;
                mtls = true;
            }
            event("session", "ok", 0, None);
        }
        event(
            "client_cert",
            if mtls { "configured" } else { "missing" },
            0,
            None,
        );
        Ok(Self {
            origin: server.into(),
            agent: client,
            cookie: Mutex::new(cookie),
            user: string(&res["auth_result"]["user"]).to_owned(),
            rights: json!({"roles":res["auth_result"]["roles"].take(),"user_acls":res["user_acls"].take()}),
            version,
            method,
            mtls,
            writable,
            gestures,
            closed: AtomicBool::new(false),
            first: AtomicBool::new(true),
            by_post: AtomicBool::new(false),
        })
    }
    pub fn closed(&self) -> bool {
        self.closed.load(SeqCst)
    }
    fn cookie(&self) -> MutexGuard<'_, Zeroizing<String>> {
        self.cookie.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Une seule déconnexion par session, quel que soit le nombre de lectures.
    pub fn close(&self) {
        if self.closed.swap(true, SeqCst) {
            return;
        }
        let cookie = self.cookie().clone();
        let _ = self
            .agent
            .post(format!("{}/api/v3/logout", self.origin))
            .header("Cookie", cookie.as_str())
            .config()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .send_empty();
    }
    pub fn raw(&self, path: &str, data: Option<Value>) -> Result<Value> {
        if self.closed() {
            return Err("Session fermée. Reconnectez-vous.".into());
        }
        // Les gestes sur une fiche ne passent qu’avec leur corps exact.
        let gesture = data
            .as_ref()
            .is_some_and(|body| crate::gestures::permitted(path, body));
        if !gesture && !allowed(path, data.is_some()) {
            return Err("Opération extérieure au périmètre de WAPTEXT.".into());
        }
        if gesture && !self.gestures {
            return Err(GESTURES.into());
        }
        if data.is_some() && !gesture && !self.writable {
            return Err(VERSION.into());
        }
        if let (None, Some((route, body))) = (&data, posted(path)) {
            return self.exchange(route, Some(body)).map_err(|e| e.text);
        }
        let again = if data.is_none() { installed(path) } else { None };
        if again.is_some() && self.by_post.load(SeqCst) {
            return self.exchange(INSTALLED, again).map_err(|e| e.text);
        }
        match self.exchange(path, data) {
            Err(e) if e.code == 500 && again.is_some() => {
                let reply = self.exchange(INSTALLED, again).map_err(|e| e.text)?;
                // Un refus ne dit pas que cette voie convient.
                self.by_post.store(reply["http_status"] == 200, SeqCst);
                Ok(reply)
            }
            reply => reply.map_err(|e| e.text),
        }
    }
    fn exchange(&self, path: &str, data: Option<Value>) -> std::result::Result<Value, Refused> {
        let phase = match path.split('?').next().unwrap_or_default() {
            "/api/v3/users_acls" if data.is_some() => "acl_write",
            "/api/v3/users_acls" => "acl_read",
            "/api/v3/save_host_deploy" => "wads_write",
            "/api/v3/get_host_deploy" | "/api/v3/get_deploy_config" | "/api/v3/get_iso_config"
            | "/api/v3/check_winpe_exist" => {
                "wads_read"
            }
            "/api/v1/hosts" => "inventory",
            "/api/v1/host_data"
            | "/api/v3/host_tasks_status"
            | "/api/v3/hosts_mac_broadcast"
            | "/api/v3/connected_wol_relays"
            | "/api/v3/trigger_wakeonlan"
            | "/api/v3/trigger_waptwua_scan"
            | "/api/v3/hosts_delete"
            | "/api/v3/trigger_host_action" => "host",
            "/api/v3/reporting_exec" | "/api/v3/reporting_list" => "report",
            "/api/v3/normalization_filter" | "/api/v3/hosts_for_normalization" | "/api/v3/windows_updates"
            | "/api/v3/hosts_for_wua" | "/api/v3/audit_data" | "/api/v3/packages_for_hosts" => "fleet",
            "/api/v3/packages" => "catalog",
            INSTALLED => "package",
            _ => "server",
        };
        let start = Instant::now();
        let url = format!("{}{path}", self.origin);
        // Le verrou ne dure pas pendant l’échange : les lectures avancent ensemble.
        let cookie = self.cookie().clone();
        let mut response = if let Some(body) = data {
            self.agent
                .post(url)
                .header("Cookie", cookie.as_str())
                .header("Content-Type", "application/json")
                .send_json(body)
                .map_err(classified)?
        } else {
            self.agent
                .get(url)
                .header("Cookie", cookie.as_str())
                .call()
                .map_err(classified)?
        };
        let code = response.status().as_u16();
        observed(phase, start, code);
        let first = self.first.load(SeqCst);
        if code == 401 {
            event(
                "session",
                if first { "refused" } else { "expired" },
                0,
                Some(401),
            );
            self.closed.store(true, SeqCst);
            return Err(access_code(code, first, self.mtls).into());
        }
        if let Some(new) = session(response.headers()).inspect_err(|_| {
            self.closed.store(true, SeqCst);
            event("cookie", "invalid", 0, None)
        })? {
            event("cookie", "ok", 0, None);
            // Une réponse lente ne remplace pas un cookie renouvelé entre-temps.
            let mut current = self.cookie();
            if *current == cookie {
                *current = new
            }
        }
        if code == 200 {
            self.first.store(false, SeqCst)
        }
        let mut data = Value::Null;
        if code == 200 {
            let corps = response.body_mut().with_config().limit(MAX);
            let lu = if phase == "inventory" && lignes::suivi() {
                let mut octets = Vec::new();
                std::io::Read::read_to_end(&mut lignes::Compte::new(corps.reader()), &mut octets)
                    .ok()
                    .and_then(|_| serde_json::from_slice(&octets).ok())
            } else {
                corps.read_json().ok()
            };
            data = lu.ok_or_else(|| {
                event(phase, "invalid", start.elapsed().as_millis(), Some(code));
                "Réponse WAPT invalide ou trop volumineuse."
            })?;
            if data["success"] == false {
                event(phase, "refused", start.elapsed().as_millis(), Some(code));
            }
        } else if !matches!(code, 400 | 422 | 404 | 403 | 429) {
            return Err(Refused { code, text: access_code(code, first, self.mtls) });
        }
        Ok(json!({"http_status":code,"content":data}))
    }
    pub fn admin(&self, path: &str, body: Option<Value>) -> Result<Value> {
        let mut reply = self.raw(path, body)?;
        let status = reply["http_status"].as_u64().unwrap_or(0) as u16;
        if status != 200 {
            return Err(access_code(status, false, self.mtls));
        }
        // Cette route répond par son seul succès. « false » est une réponse, pas un échec.
        if path == "/api/v3/check_winpe_exist" {
            let found = reply["content"]["success"].as_bool().filter(|_| reply["content"]["error_code"].is_null());
            return found.map(Value::Bool).ok_or_else(|| "Présence de WinPE inconnue.".into());
        }
        result(&mut reply["content"])
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.close()
    }
}
#[cfg(test)]
pub(crate) mod banc;
#[cfg(test)]
mod cause_tests;
#[cfg(test)]
pub(crate) mod essai;
#[cfg(test)]
pub(crate) mod recette;
#[cfg(test)]
mod sso_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_server_and_paths() {
        for u in [
            "/api/v3/get_wads_config",
            "/api/v3/users_acls?cmd=x#test",
            "//external.example",
            "https://bad.example",
            "/api/v3/users_acls/../other",
        ] {
            assert!(!allowed(u, false));
            assert!(!allowed(u, true))
        }
        // Des lectures en GET, voisines par leur nom, qui modifient pourtant le serveur.
        for u in [
            "/api/v3/download_missing_cabs",
            "/api/v3/download_wsusscan",
            "/api/v2/download_wsusscan",
            "/api/v3/clear_auth_logs",
            "/api/v3/createupdatefilesync",
            "/api/v3/launch_sync_on_remotes_repos",
            "/api/v3/broadcast_sync_on_remotes_repo",
            "/api/v3/get_auth_logs",
            "/api/v3/get_auth_logs?columns=args",
        ] {
            assert!(!allowed(u, false) && !allowed(u, true), "{u}");
        }
        assert!(allowed(crate::queries::LOGONS, false));
        for u in ["/api/v3/licences", "/api/v3/get_current_user_acls", "/api/v3/get_sync_version", crate::queries::LOGONS] {
            assert!(!allowed(u, true), "{u}");
        }
        assert!(!allowed("/api/v3/users_acls?cmd=x", true));
        assert!(allowed("/api/v3/users_acls", true));
        assert!(allowed("/api/v3/get_host_deploy?limit=10000", false));
        let queue = "/api/v3/host_tasks_status?uuid=H%3A1&client_tasks_timeout=5";
        assert!(allowed(queue, false));
        assert!(!allowed(queue, true));
        assert!(allowed("/api/v3/host_tasks_status", true));
        assert!(allowed("/api/v3/reporting_list", false));
        assert!(!allowed("/api/v3/reporting_list", true));
        assert!(!allowed("/api/v3/trigger_host_action", false));
        assert!(!allowed("/api/v3/trigger_host_action", true));
        assert!(allowed("/api/v3/save_host_deploy", true));
        assert!(!allowed("/api/v3/hosts_delete", true))
    }
    #[test]
    fn deux_lectures_du_parc_partent_en_post_avec_un_corps_ecrit_ici() {
        let names = "/api/v3/normalization_filter?limit=1000&filter_string=caf%C3%A9%2C%20x";
        assert!(allowed(names, false) && !allowed(names, true));
        assert_eq!(posted(names).unwrap(), ("/api/v3/normalization_filter", json!({"limit":1000,"filter_string":"café, x"})));
        let owners = "/api/v3/hosts_for_normalization?limit=5&name=A%2C%20Inc.&name=B";
        assert!(allowed(owners, false) && !allowed(owners, true));
        assert_eq!(posted(owners).unwrap(), ("/api/v3/hosts_for_normalization", json!({"limit":5,"normalizations_original_names":["A, Inc.","B"]})));
        for bad in [
            "/api/v3/normalization_filter",
            "/api/v3/normalization_filter?limit=0&filter_string=x",
            "/api/v3/normalization_filter?limit=5",
            "/api/v3/normalization_filter?limit=5&filter_string=x&filter_string=y",
            "/api/v3/normalization_filter?limit=5&filter_string=%0A",
            "/api/v3/normalization_filter?limit=5&filter_string=%F",
            "/api/v3/normalization_filter?limit=5&filter_string=x&only_kbs=1",
            "/api/v3/normalization_write?limit=5&filter_string=x",
            "/api/v3/hosts_for_normalization?limit=5",
            "/api/v3/hosts_for_normalization?limit=5&name=",
        ] {
            assert!(!allowed(bad, false) && !allowed(bad, true), "{bad}");
        }
        for read in ["/api/v3/windows_updates?columns=x", "/api/v3/hosts_for_wua?limit=1&wua_uuids=a", "/api/v3/audit_data?limit=1"] {
            assert!(allowed(read, false) && !allowed(read, true), "{read}");
        }
        assert!(!allowed("/api/v3/windows_updates_delete", false) && !allowed("/api/v3/update_audit_data", false));
    }
    #[test]
    fn cookies_are_private() {
        let mut h = HeaderMap::new();
        h.append("set-cookie", "other=discard; Secure".parse().unwrap());
        h.append(
            "set-cookie",
            "session=.opaque.sig; Path=/; HttpOnly".parse().unwrap(),
        );
        assert_eq!(&**session(&h).unwrap().unwrap(), "session=.opaque.sig");
        h.append("set-cookie", "session=different".parse().unwrap());
        assert!(session(&h).is_err());
    }
    #[test]
    fn ident() {
        assert_eq!(
            spn("https://wapt.example:8443", "domain.example").unwrap(),
            "HTTP/wapt.example@DOMAIN.EXAMPLE"
        );
        assert!(spn("https://127.0.0.1", "").is_err());
        assert!(version_ok("2.6.1", "Enterprise"));
        assert!(!version_ok("2.6.1", "community"));
        assert!(version_ok("2.6.1.17765", "enterprise"));
        assert!(!version_ok("2.7.0.17765", "enterprise"));
        assert!(!version_ok("2.6.1.17765", "community"));
        assert!(validate_identity(
            &json!({"auth_result":{"user":"TEST","auth_method":"kerb"}}),
            "test",
            true
        )
        .is_ok());
        assert!(validate_identity(
            &json!({"auth_result":{"user":"other","auth_method":"kerb"}}),
            "test",
            true
        )
        .is_err());
        assert!(validate_identity(
            &json!({"auth_result":{"user":"test","auth_method":"ldap"}}),
            "test",
            true
        )
        .is_err());
        assert!(!access_code(401, true, true).contains("expirée"))
    }
}
