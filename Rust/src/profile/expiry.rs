//! Dates de fin des certificats publics du profil enregistré. Lecture seule : ni magasin
//! Windows, ni clé privée. Une date illisible reste inconnue et ne change pas la connexion.
use super::{exact_der, is_cert_path, pem_blocks, personal, read_public, remote, Fields};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use time::OffsetDateTime;

/// En dessous, la ligne passe en orange.
const SOON: i64 = 30 * 86400;

/// Un élément DER, puis ce qui le suit. Une longueur qui déborde rend None.
fn element(der: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = der.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (len, rest) = if first < 128 {
        (first as usize, rest)
    } else {
        let n = (first & 127) as usize;
        if !(1..=3).contains(&n) || rest.len() < n {
            return None;
        }
        let (head, rest) = rest.split_at(n);
        (head.iter().fold(0, |x, b| x << 8 | *b as usize), rest)
    };
    (rest.len() >= len).then(|| (tag, &rest[..len], &rest[len..]))
}
fn moment(tag: u8, raw: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(raw).ok()?.strip_suffix('Z')?;
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let full = match (tag, text.len()) {
        // RFC 5280 : une année sur deux chiffres va de 1950 à 2049.
        (0x17, 12) => format!("{}{text}", if text < "50" { "20" } else { "19" }),
        (0x18, 14) => text.into(),
        _ => return None,
    };
    let n = |a: usize, b: usize| full[a..b].parse::<u8>().ok();
    let month = time::Month::try_from(n(4, 6)?).ok()?;
    let day = time::Date::from_calendar_date(full[..4].parse().ok()?, month, n(6, 8)?).ok()?;
    let at = day.with_hms(n(8, 10)?, n(10, 12)?, n(12, 14)?).ok()?;
    Some(at.assume_utc().unix_timestamp())
}
/// Début et fin de validité d’un certificat X.509.
fn validity(der: &[u8]) -> Option<(i64, i64)> {
    if !exact_der(der) {
        return None;
    }
    let (_, body, _) = element(der)?;
    let (0x30, tbs, _) = element(body)? else { return None };
    let (tag, _, after) = element(tbs)?;
    // La version est facultative, puis viennent numéro, algorithme et émetteur.
    let mut rest = if tag == 0xa0 { after } else { tbs };
    for expected in [0x02, 0x30, 0x30] {
        let (tag, _, after) = element(rest)?;
        if tag != expected {
            return None;
        }
        rest = after;
    }
    let (0x30, dates, _) = element(rest)? else { return None };
    let (tag, from, after) = element(dates)?;
    let start = moment(tag, from)?;
    let (tag, to, _) = element(after)?;
    Some((start, moment(tag, to)?))
}
/// Dates de chaque certificat du fichier, dans l’ordre. Une clé privée invalide tout le fichier.
fn all(raw: &[u8]) -> Vec<Option<(i64, i64)>> {
    if raw.starts_with(&[0x30]) {
        return vec![validity(raw)];
    }
    let decode = |block: &&[u8]| {
        let text: Vec<u8> = block.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
        validity(&STANDARD.decode(text).ok()?)
    };
    pem_blocks(raw).map(|blocks| blocks.iter().map(decode).collect()).unwrap_or_default()
}
fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}
/// Vrai seulement si chaque date du fichier est lue et passée.
pub(super) fn expired(raw: &[u8]) -> bool {
    let list = all(raw);
    !list.is_empty() && list.iter().all(|d| d.is_some_and(|(_, end)| end < now()))
}
/// Vrai si le premier certificat du fichier, celui qui signe, est lu et passé.
pub(super) fn head_expired(raw: &[u8]) -> bool {
    all(raw).first().is_some_and(|d| d.is_some_and(|(_, end)| end < now()))
}
fn day(at: i64) -> Option<String> {
    let d = OffsetDateTime::from_unix_timestamp(at).ok()?;
    Some(format!("{:02}/{:02}/{:04}", d.day(), u8::from(d.month()), d.year()))
}
/// Date de fin du premier certificat, pour une phrase.
pub(super) fn until(raw: &[u8]) -> Option<String> {
    day((*all(raw).first()?)?.1)
}
fn describe(kind: &str, raw: &[u8], now: i64) -> Value {
    let list = all(raw);
    let Some(Some((start, end))) = list.first().copied() else {
        return json!({"kind":kind,"state":"unknown"});
    };
    let state = if end < now {
        "expired"
    } else if start > now {
        "early"
    } else if end - now < SOON {
        "soon"
    } else {
        "ok"
    };
    // Un fichier d’autorités peut garder un certificat périmé en tête : la connexion en accepte un autre.
    let other = list.iter().skip(1).flatten().any(|(a, b)| *a <= now && *b >= now);
    // Le format complet de `time` n’est pas compris dans le programme livré.
    let iso = |at| {
        let d = OffsetDateTime::from_unix_timestamp(at).ok()?;
        let (h, m, s) = d.to_hms();
        Some(format!("{:04}-{:02}-{:02}T{h:02}:{m:02}:{s:02}Z", d.year(), u8::from(d.month()), d.day()))
    };
    json!({"kind":kind,"state":state,"start":iso(start),"end":iso(end),"day":day(end),
        "days":(end - now).div_euclid(86400),"other":other})
}
fn one(kind: &str, path: &str, key: &str, network: bool) -> Value {
    let state = |s: &str| json!({"kind":kind,"state":s});
    if path.is_empty() {
        return state("none");
    }
    // Le fichier déclaré comme clé privée ne s’ouvre pas, même s’il porte aussi un certificat.
    if !is_cert_path(path, true) || key.eq_ignore_ascii_case(path) {
        return state("unknown");
    }
    if remote(path) && !network {
        return state("network");
    }
    match read_public(path, kind == "personal", |raw| Ok(describe(kind, raw, now()))) {
        Ok(found) => found,
        Err(reason) => json!({"kind":kind,"state":"unknown","reason":reason}),
    }
}
fn list(fields: &Fields, network: bool) -> Vec<Value> {
    let text = |k: &str| fields.get(k).map(String::as_str).unwrap_or("");
    let ca = Some(text("verify_cert")).filter(|v| *v != "1").unwrap_or("");
    let key = text("client_private_key");
    vec![one("ca", ca, key, network), one("personal", personal(fields), key, network)]
}
/// Seulement le profil enregistré, donc déjà validé. Un partage réseau attend un clic.
pub(crate) fn certificates(network: bool) -> Vec<Value> {
    match super::servers::saved() {
        Ok(Some(fields)) => list(&fields, network),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{CertificateParams, KeyPair};
    fn cert(from: i64, to: i64) -> (String, Vec<u8>) {
        let mut p = CertificateParams::new(vec!["exemple.invalid".into()]).unwrap();
        let at = |days: i64| OffsetDateTime::now_utc() + time::Duration::days(days);
        (p.not_before, p.not_after) = (at(from), at(to));
        let made = p.self_signed(&KeyPair::generate().unwrap()).unwrap();
        (made.pem(), made.der().to_vec())
    }
    fn state(raw: &[u8]) -> String {
        crate::string(&describe("ca", raw, now())["state"]).into()
    }
    #[test]
    fn les_dates_se_lisent_en_pem_et_en_der() {
        for (from, to, expected) in [(-5, 400, "ok"), (-5, 31, "ok"), (-5, 29, "soon"), (-9, -2, "expired"), (4, 90, "early")] {
            let (pem, der) = cert(from, to);
            assert_eq!(state(pem.as_bytes()), expected);
            assert_eq!(state(&der), expected);
            assert_eq!(state(format!("\u{feff}# Autorité\r\n{}", pem.replace('\n', "\r\n")).as_bytes()), expected);
        }
        assert_eq!(moment(0x17, b"491231235959Z"), Some(2524607999));
        assert_eq!(moment(0x17, b"500101000000Z"), Some(-631152000));
        assert_eq!(moment(0x18, b"20500101000000Z"), Some(2524608000));
        assert_eq!(day(2524608000).unwrap(), "01/01/2050");
        let (pem, der) = cert(-5, 400);
        let end = OffsetDateTime::from_unix_timestamp(validity(&der).unwrap().1).unwrap();
        let read = crate::string(&describe("ca", pem.as_bytes(), now())["end"]).to_owned();
        assert_eq!(read, end.format(&time::format_description::well_known::Rfc3339).unwrap());
    }
    #[test]
    fn une_date_illisible_reste_inconnue() {
        let (pem, der) = cert(-5, 400);
        let mut short = der.clone();
        short.truncate(der.len() - 1);
        let key = KeyPair::generate().unwrap().serialize_pem();
        for raw in [&b""[..], b"texte", &short, &[0x30, 2, 0x30, 0], &[0x30, 0x84, 255, 255, 255, 255], format!("{pem}{key}").as_bytes()] {
            assert_eq!(state(raw), "unknown");
            assert!(!expired(raw) && !head_expired(raw) && until(raw).is_none());
        }
        for (tag, raw) in [(0x17, &b"271301000000Z"[..]), (0x17, b"270101000000"), (0x18, b"270101000000Z"), (0x17, b"27010100000aZ"), (2, b"270101000000Z")] {
            assert_eq!(moment(tag, raw), None);
        }
        // Aucune coupe d’un vrai certificat ne fait paniquer la lecture.
        for n in 0..der.len() {
            let _ = element(&der[..n]).and_then(|_| validity(&der[..n]));
        }
    }
    #[test]
    fn le_premier_certificat_compte_et_un_autre_peut_rester_valable() {
        let (old, _) = cert(-90, -2);
        let (good, _) = cert(-5, 400);
        let chain = format!("{old}{good}");
        let v = describe("ca", chain.as_bytes(), now());
        assert_eq!((&v["state"], &v["other"]), (&json!("expired"), &json!(true)));
        assert!(!expired(chain.as_bytes()) && head_expired(chain.as_bytes()));
        assert!(expired(old.as_bytes()) && expired(format!("{old}{old}").as_bytes()));
        assert_eq!(describe("ca", format!("{good}{old}").as_bytes(), now())["state"], "ok");
    }
    #[test]
    fn ni_cle_privee_ni_partage_sans_clic() {
        assert_eq!(one("ca", "", "", true)["state"], "none");
        assert_eq!(one("personal", r"\\serveur\partage\moi.crt", "", false)["state"], "network");
        let key = one("personal", r"C:\Cles\moi.pem", r"c:\cles\MOI.pem", true);
        assert_eq!(key, json!({"kind":"personal","state":"unknown"}));
        // Le fichier absent garde sa raison, sans son chemin.
        let lost = one("personal", r"C:\Absent\moi.crt", "", true);
        assert_eq!(lost["state"], "unknown");
        assert!(!lost.to_string().contains("Absent") && lost["reason"].is_string());
    }
    // Le magasin X.509 de Windows décide de la connexion, cette lecture en donne la cause.
    #[cfg(windows)]
    #[test]
    fn windows_refuse_un_certificat_expire_avec_sa_cause() {
        use crate::profile::{cause, normalize_cert, validate_personal, EXPIRED, EXPIRED_PERSONAL};
        let ((good, good_der), (old, old_der)) = (cert(-5, 400), cert(-90, -2));
        for raw in [good.as_bytes(), &good_der] {
            assert!(normalize_cert(raw).is_ok() && validate_personal(raw).is_ok());
        }
        for raw in [old.as_bytes(), &old_der] {
            assert_eq!(normalize_cert(raw).unwrap_err(), EXPIRED);
            assert_eq!(validate_personal(raw).unwrap_err(), EXPIRED_PERSONAL);
        }
        assert!(normalize_cert(format!("{old}{good}").as_bytes()).is_ok());
        assert_eq!(cause(EXPIRED), "ca");
    }
    #[test]
    fn un_profil_non_valide_n_ouvre_aucun_certificat() {
        assert!(crate::profile::checked(b"[global]\r\nwapt_server=http://x").is_err());
        assert!(certificates(true).is_empty());
    }
}
