//! Contrôles du serveur WAPT, lus un par un à la demande. Noms de champs relevés dans les
//! sources 2.7.0.19718. Aucune de ces routes ne lance une synchronisation ni un téléchargement.
//! Un numéro de licence, une adresse de fichier ou le contenu d’une demande ne sortent jamais d’ici.
use super::{decode, users::moment, Data, Reader, INVALID, LOGONS, LOGONS_MAX};
use crate::clock;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const DAY: i64 = 86_400;
/// Au-delà, l’aller-retour est trop long pour situer l’heure du serveur.
const ROUND: i128 = 30_000;
/// Durée au-dessous de laquelle une licence est signalée, en jours.
const SOON: i64 = 60;

/// Réponse utile, ou la raison pour laquelle le serveur ne la donne pas.
type Part = Result<Value, &'static str>;

fn part(r: &mut Reader, uri: &str) -> Result<Part, String> {
    let (status, content) = r.fetch(uri)?;
    Ok(match status {
        403 => Err("denied"),
        404 => Err("absent"),
        _ => Ok(decode(status, content)?.data),
    })
}
fn iso(seconds: i64) -> Option<String> {
    OffsetDateTime::from_unix_timestamp(seconds).ok().map(clock::iso)
}
fn stamp(v: &Value) -> Option<String> {
    v.as_i64().filter(|n| *n > 0).and_then(iso)
}
fn short(v: &Value) -> Option<&str> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= 200 && !s.chars().any(char::is_control))
}
fn rows(v: &Value) -> Result<&Vec<Value>, String> {
    v.as_array().filter(|l| l.iter().all(Value::is_object)).ok_or_else(|| INVALID.into())
}

pub(super) fn load(r: &mut Reader, card: &str) -> Data {
    let uri = match card {
        "clock" => "/api/v3/ping?with_version=1",
        "licences" => "/api/v3/licences",
        "sync" => "/api/v3/get_sync_version",
        "settings" => "/api/v3/global_config",
        "logons" => LOGONS,
        "admins" => "/api/v3/users_acls",
        "cabs" => return cabs(r),
        _ => return Err("Contrôle du serveur inconnu.".into()),
    };
    let sent = clock::utc();
    let read = part(r, uri)?;
    let received = clock::utc();
    let now = received.unix_timestamp();
    let mut data = match read {
        Err(state) => json!({"state":state}),
        Ok(v) => match card {
            "clock" => offset(&v, sent, received),
            "licences" => licences(&v, now)?,
            "sync" => sync(&v)?,
            "settings" => settings(&v)?,
            "logons" => logons(&v, now)?,
            _ => crate::permissions::admins(rows(&v)?, now),
        },
    };
    if data["state"].is_null() {
        data["state"] = json!("ok");
    }
    data["card"] = json!(card);
    Ok(data)
}

/// Droits que WAPT déclare maintenant pour le compte de la session. Le serveur les recalcule et
/// les applique à cette session : aucun compte n’est modifié. La session garde les siens sinon.
pub(super) fn rights(r: &mut Reader) -> Data {
    Ok(match part(r, "/api/v3/get_current_user_acls")? {
        Err(state) => json!({"state":state}),
        Ok(acls) if crate::acl::readable(&acls) => json!({"state":"ok","acls":acls}),
        Ok(_) => json!({"state":"unreadable"}),
    })
}
/// Rôles de WAPT 2.7. Ceux de la session viennent de la connexion, les autres de la liste des comptes.
pub(super) fn roles(r: &mut Reader, task: &Value) -> Data {
    let mut data = match part(r, "/api/v3/users_acls")? {
        Err(state) => json!({"state":state}),
        Ok(v) => crate::permissions::roles(rows(&v)?, &task["mine"], clock::utc().unix_timestamp()),
    };
    // Rien reçu à la connexion reste inconnu. Une liste vide dit qu’il n’y en a aucun.
    data["mine"] = task["mine"].as_array().map_or(Value::Null, |l| l.iter().filter_map(short).collect());
    data["entire"] = json!(task["entire"] == true);
    Ok(data)
}

/// Heure du serveur comparée au milieu de l’aller-retour. La moitié de celui-ci est la marge.
fn offset(v: &Value, sent: OffsetDateTime, received: OffsetDateTime) -> Value {
    let server: Option<OffsetDateTime> = short(&v["date"]).filter(|s| s.is_ascii()).and_then(|s| {
        let s = s.replacen(' ', "T", 1);
        OffsetDateTime::parse(&s, &Rfc3339)
            .or_else(|_| OffsetDateTime::parse(&format!("{s}Z"), &Rfc3339))
            .ok()
    });
    let trip: time::Duration = received - sent;
    let round = trip.whole_milliseconds();
    let middle: OffsetDateTime = sent + trip / 2i32;
    let known = server.filter(|_| (0..=ROUND).contains(&round)).map(|s| {
        let ahead: time::Duration = s - middle;
        let gap = ahead.whole_milliseconds() as i64;
        let level = match gap.abs() {
            0..60_000 => "ok",
            60_000..300_000 => "warn",
            _ => "bad",
        };
        (gap, level)
    });
    json!({"server":server.and_then(|s| iso(s.unix_timestamp())),"console":iso(middle.unix_timestamp()),
        "offset":known.map(|k| k.0),"margin":known.map(|_| (round / 2) as i64),"level":known.map(|k| k.1)})
}

fn licences(v: &Value, now: i64) -> Data {
    let list = rows(v)?.iter().map(|l| {
        let day = |k: &str| short(&l[k]).and_then(moment);
        let left = day("valid_until").map(|end| end.div_euclid(DAY) - now.div_euclid(DAY));
        let level = match left {
            None => "unknown",
            Some(n) if n < 0 => "expired",
            Some(n) if n < SOON => "soon",
            _ => "ok",
        };
        let count = l["count"].as_u64().or_else(|| short(&l["count"])?.parse().ok());
        // Une licence finit un jour, sans heure.
        let date = |k: &str| day(k).and_then(iso).map(|s| s[..10].to_owned());
        json!({"product":short(&l["product"]),"count":count,"from":date("valid_from"),
            "until":date("valid_until"),"left":left,"level":level,
            "active":short(&l["server_uuid"]).is_some()})
    });
    Ok(json!({"rows":list.collect::<Vec<_>>()}))
}

/// Fichier de synchronisation du serveur principal. L’état des dépôts secondaires n’y figure pas.
fn sync(v: &Value) -> Data {
    if !v.is_object() {
        return Err(INVALID.into());
    }
    let version = v["version"].as_i64();
    Ok(json!({"version":version.filter(|n| *n >= 0),"file":version.map(|n| n >= 0),
        "running":v["sync_in_progress"].as_bool(),
        "progress":v["progression"].as_f64().filter(|n| (0.0..=100.0).contains(n))}))
}

/// Catalogue Windows Update du serveur, puis nombre de fichiers que WAPT n’a pas encore.
fn cabs(r: &mut Reader) -> Data {
    let (status, content) = r.fetch("/api/v2/wsusscan2_status")?;
    let absent = content["success"] == false;
    let catalog = match status {
        403 => Err("denied"),
        404 => Err("absent"),
        // Un catalogue absent est annoncé par `success:false`, avec un résultat vide. Ce n’est pas une panne.
        200 if content["success"] == false && content["result"].is_object() => {
            Ok(content["result"].clone())
        }
        _ => Ok(decode(status, content)?.data),
    };
    let missing = part(r, "/api/v3/show_download_missing_cabs")?;
    if let (Err(a), Err(b)) = (&catalog, &missing) {
        return Ok(json!({"card":"cabs","state":if a == b { a } else { "denied" }}));
    }
    let catalog = match catalog {
        Err(state) => json!({"state":state}),
        Ok(v) if v.is_object() => json!({"state":"ok","absent":absent,"at":stamp(&v["wsus_timestamp"]),
            "size":v["wsus_size"].as_u64(),"partial":stamp(&v["tmp_wsus_timestamp"]),
            "partialSize":v["tmp_wsus_size"].as_u64()}),
        Ok(_) => return Err(INVALID.into()),
    };
    let missing = match missing {
        Err(state) => json!({"state":state}),
        Ok(Value::Array(l)) => json!({"state":"ok","count":l.len()}),
        Ok(_) => return Err(INVALID.into()),
    };
    Ok(json!({"card":"cabs","state":"ok","catalog":catalog,"missing":missing}))
}

/// Liste fermée. Un réglage que le serveur ne dit pas reste sans valeur.
fn settings(v: &Value) -> Data {
    if !v.is_object() {
        return Err(INVALID.into());
    }
    let mut list = [
        ("use_kerberos", "Connexion Windows"),
        ("require_totp_for_admin", "Code temporaire pour les administrateurs"),
        ("waptwua_enable", "Windows Update"),
        ("wads_enable", "Déploiement d’images"),
        ("reporting_enable", "Rapports"),
        ("repo_rules_enable", "Règles des dépôts"),
        ("repo_sync_enable", "Synchronisation des dépôts"),
        ("check_password_complexity", "Mots de passe complexes"),
    ]
    .iter()
    .map(|(key, label)| {
        let value = v[*key].as_bool().map(|on| if on { "Activé" } else { "Désactivé" });
        json!({"label":label,"value":value})
    })
    .collect::<Vec<_>>();
    let length = v["min_password_length"].as_u64().map(|n| format!("{n} caractères"));
    list.push(json!({"label":"Longueur minimale du mot de passe","value":length}));
    let methods = v["login_auth_methods"].as_array().map(|l| {
        let mut names = l
            .iter()
            .map(|m| match m.as_str().unwrap_or("") {
                "passwd" => "mot de passe WAPT",
                "ldap" => "annuaire",
                "kerb" => "session Windows",
                "ssl" => "certificat",
                "token" => "jeton",
                "admin" => "compte principal",
                _ => "autre",
            })
            .collect::<Vec<_>>();
        names.sort_unstable();
        names.dedup();
        names.join(", ")
    });
    list.push(json!({"label":"Moyens de connexion","value":methods.filter(|s| !s.is_empty())}));
    Ok(json!({"rows":list}))
}

/// Demandes non authentifiées des dernières 24 heures, réunies par compte.
fn logons(v: &Value, now: i64) -> Data {
    let list = rows(v)?;
    let (mut by, mut total, mut undated) = (BTreeMap::<String, (u64, i64)>::new(), 0, 0);
    let mut oldest = i64::MAX;
    for l in list.iter().filter(|l| l["authenticated"] != true && l["authenticated"] != 1) {
        let Some(at) = short(&l["created_on"]).and_then(moment) else {
            undated += 1;
            continue;
        };
        oldest = oldest.min(at);
        if at <= now - DAY {
            continue;
        }
        total += 1;
        let who = short(&l["user"]).unwrap_or("").to_owned();
        let seen = by.entry(who).or_insert((0, at));
        *seen = (seen.0 + 1, seen.1.max(at));
    }
    let mut found = by.into_iter().collect::<Vec<_>>();
    found.sort_by_key(|(_, (n, at))| (std::cmp::Reverse(*n), std::cmp::Reverse(*at)));
    let found = found
        .into_iter()
        .map(|(user, (count, at))| json!({"user":user,"count":count,"last":iso(at)}))
        .collect::<Vec<_>>();
    // Le serveur rend les plus récentes. Une page pleine qui ne remonte pas à 24 heures est incomplète.
    let limited = list.len() >= LOGONS_MAX && oldest > now - DAY;
    Ok(json!({"rows":found,"total":total,"undated":undated,"limited":limited}))
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
