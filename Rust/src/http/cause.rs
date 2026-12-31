//! Cause d’un refus, tirée du code HTTP ou de l’erreur de transport, jamais du
//! texte envoyé par le serveur. Il n’en sort qu’une catégorie constante et, pour
//! une limite de demandes, l’attente annoncée. Aucune adresse, aucune identité.
use super::{Body, HeaderMap, Response, NO_ROOT};
use std::cell::Cell;
use time::{format_description::well_known::Rfc2822, OffsetDateTime};
use ureq::{http::Request, middleware::MiddlewareNext, SendBody};

/// Au-delà d’une heure, un compte à rebours n’aide plus personne.
const LONGEST: u32 = 3600;
/// Début du message de `Client` quand le serveur réclame le second facteur.
const TOTP: &str = "Un code temporaire est requis";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Cause {
    pub code: &'static str,
    /// Ce que le certificat a de refusé, vide pour les autres causes.
    pub issue: &'static str,
    pub wait: Option<u32>,
}
impl Cause {
    pub(crate) fn of(code: &'static str) -> Self {
        Self {
            code,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy)]
enum Seen {
    Fault(&'static str, &'static str),
    Reply {
        status: u16,
        opening: bool,
        wait: Option<u32>,
    },
}
thread_local! {
    // Un échange appartient au fil qui l’a demandé. Deux lectures simultanées
    // ne mélangent donc pas leurs refus.
    static SEEN: Cell<Option<Seen>> = const { Cell::new(None) };
}

/// À appeler avant une ouverture : une ancienne réponse n’explique pas un refus local.
pub(crate) fn forget() {
    SEEN.set(None)
}

/// Refus local dont l’appelant connaît la cause, avant tout échange.
pub(crate) fn mark(code: &'static str) {
    SEEN.set(Some(Seen::Fault(code, "")))
}

/// Rien n’est parti vers le serveur depuis `forget`. Il n’a donc rien refusé.
pub(crate) fn unsent() -> bool {
    SEEN.get().is_none()
}

/// Observe chaque échange sans le modifier ni en lire le contenu.
pub(super) fn watch(
    request: Request<SendBody>,
    next: MiddlewareNext,
) -> Result<Response<Body>, ureq::Error> {
    // Pendant l’ouverture, un 401 vise le compte. Ensuite, il vise la session.
    let path = request.uri().path();
    let opening = [
        "/login",
        "/login_kerberos",
        "/ping",
        "/user_infos",
        "/get_temp_client_cert",
    ]
    .iter()
    .any(|end| path.ends_with(end));
    // La fermeture d’une session n’explique jamais le refus qui la précède.
    let closing = path.ends_with("/logout");
    let reply = next.handle(request);
    if closing {
        return reply;
    }
    SEEN.set(Some(match &reply {
        Ok(reply) => Seen::Reply {
            status: reply.status().as_u16(),
            opening,
            wait: delay(reply.headers()),
        },
        Err(e) => {
            let (code, issue) = fault(e);
            Seen::Fault(code, issue)
        }
    }));
    reply
}

/// Certificat du serveur refusé pendant la poignée de main TLS.
pub(super) fn certificate(err: &ureq::Error) -> Option<&rustls::CertificateError> {
    let tls = match err {
        ureq::Error::Rustls(e) => e,
        ureq::Error::Io(e) => e.get_ref()?.downcast_ref::<rustls::Error>()?,
        _ => return None,
    };
    match tls {
        rustls::Error::InvalidCertificate(issue) => Some(issue),
        _ => None,
    }
}

pub(super) fn fault(err: &ureq::Error) -> (&'static str, &'static str) {
    if let Some(issue) = certificate(err) {
        use rustls::CertificateError::*;
        return (
            "tls",
            match issue {
                NotValidForName | NotValidForNameContext { .. } => "name",
                // Un certificat renouvelé garde souvent son nom et change de clef.
                UnknownIssuer | BadSignature => "issuer",
                Expired | ExpiredContext { .. } | NotValidYet | NotValidYetContext { .. } => "date",
                _ => "certificate",
            },
        );
    }
    let code = match err {
        ureq::Error::Timeout(_) => "timeout",
        ureq::Error::HostNotFound => "dns",
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => "tls",
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => "tls",
        _ => "network",
    };
    (code, "")
}

/// Attente demandée, en secondes ou en date HTTP comparée à l’heure du serveur.
/// Une valeur illisible, nulle ou démesurée ne donne aucun compte à rebours.
fn delay(headers: &HeaderMap) -> Option<u32> {
    let text = |name: &str| headers.get(name)?.to_str().ok().map(str::trim);
    let date = |s: &str| OffsetDateTime::parse(s, &Rfc2822).ok();
    let raw = text("retry-after")?;
    let seconds = if raw.bytes().all(|b| b.is_ascii_digit()) {
        raw.parse::<i64>().ok()?
    } else {
        let now = text("date")
            .and_then(date)
            .unwrap_or_else(OffsetDateTime::now_utc);
        (date(raw)? - now).whole_seconds()
    };
    u32::try_from(seconds)
        .ok()
        .filter(|n| (1..=LONGEST).contains(n))
}

/// Attente et faute de la dernière demande de ce fil, lues une seule fois.
pub(super) fn last() -> Cause {
    match SEEN.take() {
        Some(Seen::Fault(code, issue)) => Cause {
            code,
            issue,
            wait: None,
        },
        Some(Seen::Reply { wait, .. }) => Cause {
            wait,
            ..Cause::default()
        },
        None => Cause::default(),
    }
}

/// Cause d’une lecture refusée, session ouverte. La version du serveur se lit au
/// chemin de l’ouverture : un refus y vise pourtant la session, pas le compte.
pub(crate) fn reading() -> Cause {
    if let Some(Seen::Reply { status, wait, .. }) = SEEN.get() {
        SEEN.set(Some(Seen::Reply { status, opening: false, wait }));
    }
    opening("", false)
}

/// Cause d’une ouverture de session refusée. Une cause inconnue reste vide :
/// la page affiche alors le message seul, sans proposer d’action.
pub(crate) fn opening(error: &str, sso: bool) -> Cause {
    match SEEN.take() {
        Some(Seen::Fault(code, issue)) => Cause {
            code,
            issue,
            wait: None,
        },
        Some(Seen::Reply { status, wait, .. }) if status == 429 || status >= 500 => Cause {
            wait,
            ..Cause::of(if status == 429 { "limited" } else { "server" })
        },
        Some(Seen::Reply {
            status,
            opening: false,
            ..
        }) => Cause::of(match status {
            401 => "session",
            403 => "denied",
            // La demande a abouti, mais son contenu n’est pas exploitable.
            200 => "unreadable",
            _ => "server",
        }),
        Some(Seen::Reply { status, .. }) => Cause::of(match status {
            401 if error.starts_with(TOTP) => "otp",
            300..=399 => "address",
            403 => "denied",
            // Le ticket est en cause, y compris quand la session n’est pas confirmée.
            _ if sso => "kerberos",
            401 => "password",
            404 => "address",
            200 => "session",
            _ => "server",
        }),
        None if error == NO_ROOT => Cause::of("ca"),
        // Windows refuse le ticket avant tout échange avec le serveur.
        None if sso => Cause::of("kerberos"),
        None => Cause::default(),
    }
}
