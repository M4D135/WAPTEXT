//! Identifiants binaires. Une recherche exacte reste limitée à la branche
//! et au type demandés. Aucun chemin LDAP ni octet brut ne vient de la saisie.
use super::{object_guid, Result};
use std::fmt::Write;

const BAD_ID: &str =
    "Utilisez guid: suivi du GUID ou sid: suivi du SID complet en correspondance exacte.";

fn sid(value: &str) -> Option<Vec<u8>> {
    let mut parts = value.split('-');
    if !parts.next()?.eq_ignore_ascii_case("S") || parts.next()? != "1" || parts.next()? != "5" {
        return None;
    }
    let mut bytes = vec![1, 0, 0, 0, 0, 0, 0, 5];
    for token in parts {
        if bytes[1] >= 15 || !token.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let value = token.parse::<u32>().ok()?;
        bytes.extend(value.to_le_bytes());
        bytes[1] += 1;
    }
    (bytes[1] > 0).then_some(bytes)
}

pub(in super::super) fn escaped(bytes: &[u8]) -> String {
    let mut value = String::with_capacity(bytes.len() * 3);
    for b in bytes {
        let _ = write!(value, "\\{b:02x}");
    }
    value
}

pub(super) fn lookup(query: &str, prefix: bool) -> Result<Option<String>> {
    let Some((tag, value)) = query.split_once(':') else {
        return Ok(None);
    };
    let value = value.trim();
    let filter = if tag.eq_ignore_ascii_case("guid") {
        format!(
            "(objectGUID={})",
            escaped(&object_guid(value).map_err(|_| BAD_ID)?)
        )
    } else if tag.eq_ignore_ascii_case("sid") {
        format!("(objectSid={})", escaped(&sid(value).ok_or(BAD_ID)?))
    } else {
        return Ok(None);
    };
    if prefix {
        return Err(BAD_ID.into());
    }
    Ok(Some(filter))
}

#[cfg(any(test, windows))]
fn domain_rid(sid: &[u8]) -> Option<u32> {
    if sid.len() != 28 || !sid.starts_with(&[1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0]) {
        return None;
    }
    Some(u32::from_le_bytes(sid[24..].try_into().ok()?))
}

#[cfg(any(test, windows))]
pub(in super::super) fn primary_sid(account: &[u8], rid: &str) -> Option<[u8; 28]> {
    domain_rid(account)?;
    let rid = rid.parse::<u32>().ok().filter(|v| *v > 0)?;
    let mut group: [u8; 28] = account.try_into().ok()?;
    group[24..].copy_from_slice(&rid.to_le_bytes());
    (group.as_slice() != account).then_some(group)
}

// Indication positive limitée aux SID de groupes d’administration connus.
// Les noms affichés, adminCount et l’absence de marqueur ne prouvent aucun droit.
#[cfg(any(test, windows))]
pub(in super::super) fn privileged(sid: &[u8]) -> bool {
    if let [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, a, b, c, d] = sid {
        return matches!(u32::from_le_bytes([*a, *b, *c, *d]), 544 | 548..=551);
    }
    matches!(domain_rid(sid), Some(512 | 518 | 519))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_and_admin_groups_require_the_full_sid() {
        let user = sid("S-1-5-21-1-2-3-1200").unwrap();
        let standard = primary_sid(&user, "513").unwrap();
        assert_eq!(standard.as_slice(), sid("S-1-5-21-1-2-3-513").unwrap());
        assert!(!privileged(&standard));
        assert!(privileged(&primary_sid(&user, "512").unwrap()));
        assert!(privileged(&sid("S-1-5-32-544").unwrap()));
        assert!(!privileged(&sid("S-1-5-33-544").unwrap()));
        assert!(!privileged(&sid("S-1-5-21-512").unwrap()));
        assert!(primary_sid(&user, "").is_none());
        assert!(primary_sid(&user, "1200").is_none());
        assert!(primary_sid(&user[..24], "513").is_none());
    }
}
