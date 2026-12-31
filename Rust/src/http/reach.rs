//! Test de lecture, sans compte ni session. Une seule demande publique,
//! `GET /api/v3/ping?with_version=1`, sans cookie ni en-tête d’identité. Rien
//! n’est conservé. Une réponse complète ne vaut pas une connexion : WAPT répond
//! aussi à un inconnu, et seule l’ouverture de session vérifie le compte.
use super::{agent, cause, classified, observed, result, roots, string, Result, Value, TLS};
use serde_json::json;
use std::time::{Duration, Instant};

const NO_SESSION: &str = "Aucune session n’est ouverte.";

/// Numéro de version, ou rien si le serveur ne le donne pas à un inconnu.
fn version(ping: &Value) -> &str {
    let s = string(&ping["version"]);
    let plain = (1..=40).contains(&s.len())
        && s.as_bytes()[0].is_ascii_digit()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+_".contains(&b));
    if plain {
        s
    } else {
        ""
    }
}

pub(crate) fn reach(server: &str, pem: &[u8]) -> Result<Value> {
    let uri = server.parse::<ureq::http::Uri>().map_err(|_| TLS)?;
    let name = uri.host().ok_or(TLS)?;
    let http = agent(roots(pem)?, None);
    let start = Instant::now();
    let reply = http
        .get(format!("{server}/api/v3/ping?with_version=1"))
        .config()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .call();
    let seen = cause::last();
    let mut facts = json!({"name":name,"status":null,"version":"","certificate":"unknown"});
    let (code, message) = match reply {
        Err(e) => {
            // Le certificat n’est dit refusé que si c’est bien lui qui a bloqué.
            if cause::certificate(&e).is_some() {
                facts["certificate"] = json!("refused");
            }
            (seen.code, classified(e))
        }
        Ok(mut reply) => {
            let status = reply.status().as_u16();
            observed("server_test", start, status);
            facts["status"] = json!(status);
            facts["certificate"] = json!("accepted");
            let ping = (status == 200)
                .then(|| {
                    let mut body: Value = reply
                        .body_mut()
                        .with_config()
                        .limit(64 * 1024)
                        .read_json()
                        .ok()?;
                    result(&mut body).ok().filter(Value::is_object)
                })
                .flatten();
            if let Some(ping) = &ping {
                facts["version"] = json!(version(ping));
            }
            let (code, text) = match status {
                200 if ping.is_some() => ("", "Le serveur WAPT répond et son certificat est accepté.".to_owned()),
                200 => ("address", "Ce serveur répond, mais pas comme un serveur WAPT. Vérifiez l’adresse.".to_owned()),
                300..=399 => ("address", "Ce serveur renvoie vers une autre adresse. Indiquez l’adresse finale du serveur WAPT.".to_owned()),
                // Certains réglages réservent cette lecture aux comptes connectés.
                400 | 401 | 403 => ("", format!("Le serveur répond et son certificat est accepté. Il refuse cette lecture sans session (HTTP {status}).")),
                404 => ("address", "Ce serveur répond, mais la lecture publique de WAPT n’y existe pas (HTTP 404). Vérifiez l’adresse.".to_owned()),
                429 => ("limited", "Le serveur limite les demandes (HTTP 429). Attendez avant de recommencer.".to_owned()),
                _ => ("server", format!("Le serveur répond, mais WAPT n’est pas disponible (HTTP {status}).")),
            };
            (code, format!("{text} {NO_SESSION}"))
        }
    };
    facts["ms"] = json!(start.elapsed().as_millis() as u64);
    facts["cause"] = json!(code);
    facts["issue"] = json!(seen.issue);
    facts["retryAfter"] = json!(seen.wait);
    // La barre d’état ne présente en réussite que la réponse attendue de WAPT.
    facts["failed"] = json!(!code.is_empty());
    facts["message"] = json!(format!("Test de lecture. {message}"));
    Ok(facts)
}
