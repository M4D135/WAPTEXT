//! Deux échanges distincts. Un jeton Negotiate doit être validé par SSPI.
//! WAPT 2.7 traite aussi Kerberos lui-même. Dans ce cas auth.py n'émet
//! WWW-Authenticate qu'en cas d'échec. Le serveur est authentifié par TLS,
//! et la session WAPT doit être confirmée avant de la confier au contrôleur.
use super::{
    agent, classified, client_identity, csr, event, observed, result, session, string, Agent, Body,
    HeaderMap, Response, Result, RootCerts, Value, Zeroizing,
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

pub(super) fn native_version(value: &str) -> bool {
    value == "2.7.0"
        || value.strip_prefix("2.7.0.").is_some_and(|build| {
            build.bytes().all(|b| b.is_ascii_digit())
                && build.parse::<u32>().is_ok_and(|n| n >= 19593)
        })
}

// Seul le transport peut appeler ces routes. Le compte du certificat vient
// de la réponse Kerberos validée, jamais d'un champ fourni par la WebView.
const TEMP_CERT: &str = "Kerberos · WAPT n’a pas délivré de certificat temporaire valide pour la session. Vérifiez la signature des certificats clients sur le serveur.";

struct Session<'a> {
    server: &'a str,
    cookie: &'a mut Zeroizing<String>,
}

impl Session<'_> {
    fn get(&self, http: &Agent, path: &str, phase: &str) -> Result<Response<Body>> {
        let start = Instant::now();
        let reply = http
            .get(format!("{}{path}", self.server))
            .header("Cookie", self.cookie.as_str())
            .config()
            .timeout_global(Some(Duration::from_secs(12)))
            .build()
            .call()
            .map_err(classified)?;
        observed(phase, start, reply.status().as_u16());
        Ok(reply)
    }

    fn validated(&mut self, mut reply: Response<Body>, error: &str) -> Result<Value> {
        let code = reply.status().as_u16();
        if code != 200 {
            return Err(format!("{error} (HTTP {code})"));
        }
        let renewed = session(reply.headers())?;
        let mut body: Value = reply
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_json()
            .map_err(|_| error)?;
        let data = result(&mut body).map_err(|_| error)?;
        if let Some(new) = renewed {
            *self.cookie = new;
        }
        Ok(data)
    }

    fn check_server(&mut self, http: &Agent, login: &Value) -> Result<()> {
        // Un ping anonyme peut répondre 200, mais ne contient pas la version.
        let reply = self.get(http, "/api/v3/ping?with_version=1", "session_server")?;
        let ping = self.validated(reply, SESSION)?;
        if ping["version"] != login["version"] || ping["uuid"] != login["server_uuid"] {
            return Err(SESSION.into());
        }
        Ok(())
    }

    fn with_certificate(&mut self, http: &Agent, root: RootCerts, user: &str) -> Result<Agent> {
        // WAPT 2.7 exige que le CN soit le nom exact de la session, y compris
        // le domaine éventuel. Le CSR du login ne connaît que le nom court.
        let (key, request) = csr(user)?;
        let body = serde_json::to_vec(&serde_json::json!({"client_csr":request}))
            .map_err(|_| TEMP_CERT)?;
        let start = Instant::now();
        let reply = http
            .post(format!("{}/api/v3/get_temp_client_cert", self.server))
            .header("Cookie", self.cookie.as_str())
            .header("Content-Type", "application/json")
            .config()
            .timeout_global(Some(Duration::from_secs(12)))
            .build()
            .send(&body[..])
            .map_err(classified)?;
        observed("session_cert", start, reply.status().as_u16());
        let signed = self.validated(reply, TEMP_CERT)?;
        let identity =
            client_identity(&signed["client_certificate"], &key).map_err(|_| TEMP_CERT)?;
        // Nouvelle connexion TLS pour présenter le certificat dès la négociation.
        Ok(agent(root, Some(identity)))
    }
}

pub(super) fn confirm(
    http: &Agent,
    server: &str,
    cookie: &mut Zeroizing<String>,
    login: &Value,
    root: RootCerts,
    mtls: bool,
) -> Result<Option<Agent>> {
    let auth = &login["auth_result"];
    if !native_version(string(&login["version"]))
        || !string(&login["edition"]).eq_ignore_ascii_case("enterprise")
    {
        return Err(VERSION.into());
    }
    let user = auth["user"].as_str().ok_or(SESSION)?;
    if string(&login["server_uuid"]).is_empty()
        || string(&auth["auth_date"]).is_empty()
        || auth["auth_method"] != "kerb"
        || user.is_empty()
        || user != user.trim()
        || user.len() > 512
        || user.chars().any(char::is_control)
    {
        return Err(SESSION.into());
    }
    let mut session = Session { server, cookie };
    session.check_server(http, login)?;
    let account =
        |s: &Session<'_>, client: &Agent| s.get(client, "/api/v3/user_infos", "session_account");
    let mut reply = account(&session, http)?;
    // Le ping accepte la session seule. Le relais HTTPS peut exiger en plus
    // un certificat sur user_infos. Une seule demande, aucune action rejouée.
    let mut upgraded = None;
    if !mtls && matches!(reply.status().as_u16(), 401 | 403) {
        drop(reply);
        event("client_cert", "missing", 0, None);
        let client = session
            .with_certificate(http, root, user)
            .inspect_err(|_| event("client_cert", "refused", 0, None))?;
        session.check_server(&client, login)?;
        reply = account(&session, &client)?;
        upgraded = Some(client);
    }
    let current = session.validated(
        reply,
        "Kerberos · WAPT a refusé la vérification du compte de session.",
    )?;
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
    Ok(upgraded)
}
