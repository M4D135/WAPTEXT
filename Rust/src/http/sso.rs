//! Deux échanges distincts. Un jeton Negotiate doit être validé par SSPI.
//! WAPT 2.7 traite aussi Kerberos lui-même. Dans ce cas auth.py n'émet
//! WWW-Authenticate qu'en cas d'échec. Le serveur est authentifié par TLS,
//! et la session WAPT doit être confirmée avant de la confier au contrôleur.
use super::{
    classified, event, observed, result, session, string, Agent, HeaderMap, Result, Value,
    Zeroizing,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::time::{Duration, Instant};

const PROOF: &str =
    "Kerberos · Échange SPNEGO incomplet ou invalide. La session Windows a été refusée.";
const VERSION: &str = "Kerberos · Preuve SPNEGO absente. La connexion native sans cet en-tête nécessite WAPT Enterprise 2.7.0.";
const SESSION: &str = "Kerberos · WAPT n’a pas confirmé la session Windows. Vérifiez la session du serveur et les cookies HTTPS.";

#[derive(PartialEq)]
pub(super) enum Login {
    Password,
    Mutual,
    NativeSession,
    Rejected,
}

pub(super) enum Challenge {
    Token(Zeroizing<Vec<u8>>),
    CheckSession,
    Rejected,
}

pub(super) fn challenge(headers: &HeaderMap, code: u16, round: usize) -> Result<Challenge> {
    if code != 200 && code != 401 {
        return Ok(Challenge::Rejected);
    }
    // Une absence complète au premier 200 est la seule réponse candidate.
    // Ne jamais réinterpréter un échec SSPI ou un en-tête illisible.
    if code == 200 && round == 0 && !headers.contains_key("www-authenticate") {
        return Ok(Challenge::CheckSession);
    }
    let mut proof = None;
    for header in headers.get_all("www-authenticate") {
        for part in header.to_str().map_err(|_| PROOF)?.split(',') {
            let mut fields = part.split_ascii_whitespace();
            if !fields
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case("Negotiate"))
            {
                continue;
            }
            let Some(token) = fields.next() else {
                if code == 401 && proof.is_none() {
                    return Ok(Challenge::Rejected);
                }
                return Err(PROOF.into());
            };
            if proof.is_some() || fields.next().is_some() {
                return Err(PROOF.into());
            }
            let bytes = Zeroizing::new(STANDARD.decode(token).map_err(|_| PROOF)?);
            if bytes.is_empty() {
                return Err(PROOF.into());
            }
            proof = Some(bytes);
        }
    }
    match proof {
        Some(bytes) => Ok(Challenge::Token(bytes)),
        None if code == 401 => Ok(Challenge::Rejected),
        None => Err(PROOF.into()),
    }
}

fn native_version(value: &str) -> bool {
    value == "2.7.0"
        || value.strip_prefix("2.7.0.").is_some_and(|build| {
            build.bytes().all(|b| b.is_ascii_digit())
                && build.parse::<u32>().is_ok_and(|n| n >= 19593)
        })
}

// Ces deux routes de confirmation sont privées. Ni l'URL ni le cookie
// ne sont fournis par la WebView. Le même agent impose HTTPS, le certificat
// du profil, l'origine fixe et l'absence de redirection.
pub(super) fn confirm(
    agent: &Agent,
    server: &str,
    cookie: &mut Zeroizing<String>,
    login: &Value,
) -> Result<()> {
    let auth = &login["auth_result"];
    if !native_version(string(&login["version"]))
        || !string(&login["edition"]).eq_ignore_ascii_case("enterprise")
    {
        return Err(VERSION.into());
    }
    if string(&login["server_uuid"]).is_empty()
        || string(&auth["auth_date"]).is_empty()
        || auth["auth_method"] != "kerb"
        || string(&auth["user"]).is_empty()
    {
        return Err(SESSION.into());
    }
    let mut read = |path: &str| -> Result<Value> {
        let start = Instant::now();
        let mut response = agent
            .get(format!("{server}{path}"))
            .header("Cookie", cookie.as_str())
            .config()
            .timeout_global(Some(Duration::from_secs(12)))
            .build()
            .call()
            .map_err(classified)?;
        let code = response.status().as_u16();
        observed("session", start, code);
        if code != 200 {
            return Err(format!(
                "Kerberos · Vérification de session WAPT refusée (HTTP {code})."
            ));
        }
        let renewed = session(response.headers())?;
        let mut body: Value = response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_json()
            .map_err(|_| SESSION)?;
        let data = result(&mut body).map_err(|_| SESSION)?;
        if let Some(new) = renewed {
            *cookie = new;
        }
        Ok(data)
    };
    // Le ping anonyme peut répondre 200, mais ne contient pas la version.
    let ping = read("/api/v3/ping?with_version=1")?;
    if ping["version"] != login["version"] || ping["uuid"] != login["server_uuid"] {
        return Err(SESSION.into());
    }
    let current = read("/api/v3/user_infos")?;
    if ["user", "auth_method", "auth_date"]
        .iter()
        .any(|key| current[*key] != auth[*key])
    {
        return Err(
            "Kerberos · L’identité ou la date de la session WAPT a changé. Reconnectez-vous."
                .into(),
        );
    }
    event("kerberos", "native_wapt", 0, None);
    Ok(())
}
