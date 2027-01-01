//! Deux gestes de dépannage sur la fiche native. La page ne choisit ni
//! l'identité LDAP, ni l'attribut à modifier, ni sa nouvelle valeur.
use super::{active, beneath, browse, field, json, permitted, Data, Directory, Result, Value};

const DISABLED: u32 = 0x0002;
const NORMAL: u32 = 0x0200;
const WORKSTATION: u32 = 0x1000;
const ACCOUNT_TYPES: u32 = 0x3b00;
const PARTIAL_SECRETS: u32 = 0x0400_0000;
const STALE: &str = "Compte modifié ou état indisponible. Relisez la fiche dans l’annuaire.";

pub(super) struct Expected {
    operation: String,
    object: Value,
}
#[derive(Debug, PartialEq)]
pub(super) enum Change {
    Enable { previous: u32 },
    Unlock { previous: u64 },
}

fn flags(o: &Value) -> Option<u32> {
    u32::try_from(o["flags"].as_u64()?).ok()
}

fn change(op: &str, o: &Value) -> Option<Change> {
    let account = field(o, "account");
    let value = flags(o)?;
    if account.is_empty()
        || value & PARTIAL_SECRETS != 0
        || o["enabled"].as_bool()? != (value & DISABLED == 0)
    {
        return None;
    }
    // Ni groupes, ni relations interdomaines, ni contrôleurs de domaine.
    let user = match (field(o, "kind"), value & ACCOUNT_TYPES) {
        ("user", NORMAL) if !account.ends_with('$') => true,
        ("computer", WORKSTATION) if account.ends_with('$') => false,
        _ => return None,
    };
    match op {
        "accountEnable" if value & DISABLED != 0 => Some(Change::Enable { previous: value }),
        // MS-ADTS 3.1.1.4.5.17 exclut les comptes d'ordinateurs du bit LOCKOUT.
        "accountUnlock" if user && o["locked"] == true => {
            let previous = field(o, "lockout").parse::<u64>().ok()?;
            (previous > 0).then_some(Change::Unlock { previous })
        }
        _ => None,
    }
}

pub(crate) fn eligible(op: &str, o: &Value) -> bool {
    change(op, o).is_some()
        && (o["kind"] != "computer" || beneath(field(o, "dn"), &active().parent))
}

pub(crate) fn locked_since(o: &Value) -> Option<String> {
    if o["locked"] != true {
        return None;
    }
    filetime(field(o, "lockout")).map(display_utc)
}

/// Jours écoulés depuis une date AD brute. Une date future ne dit rien.
pub(crate) fn age(raw: &str) -> Option<i64> {
    // Le contrôleur peut avancer de quelques minutes sur ce PC. Kerberos en tolère cinq.
    let since = crate::clock::utc() - filetime(raw)? + time::Duration::minutes(5);
    (!since.is_negative()).then(|| (since - time::Duration::minutes(5)).whole_days())
}

pub(super) fn filetime(raw: &str) -> Option<time::OffsetDateTime> {
    let ticks = raw.parse::<u64>().ok()?;
    if ticks == 0 || ticks >= i64::MAX as u64 {
        return None;
    }
    let nanos = (i128::from(ticks) - 116_444_736_000_000_000) * 100;
    time::OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()
}

pub(super) fn display_utc(utc: time::OffsetDateTime) -> String {
    format!(
        "{:02}/{:02}/{} à {:02} h {:02} UTC",
        utc.day(),
        utc.month() as u8,
        utc.year(),
        utc.hour(),
        utc.minute()
    )
}

fn prepare(req: &Value) -> Result<(browse::Request, Expected)> {
    let op = field(req, "operation");
    let object = &req["object"];
    if req["action"] != "DirectoryRecover" || change(op, object).is_none() {
        return Err(STALE.into());
    }
    let workstation = object["kind"] == "computer";
    permitted(workstation)?;
    let target = browse::Request::parse(&json!({
        "action":"DirectoryBrowse","op":"detail","kind":object["kind"],
        "id":object["id"],"dn":object["dn"]
    }))?;
    if workstation && !beneath(&target.base, &active().parent) {
        return Err("Ce poste est hors de l’unité de gestion configurée.".into());
    }
    Ok((
        target,
        Expected {
            operation: op.to_owned(),
            object: object.clone(),
        },
    ))
}

pub(crate) fn question(req: &Value) -> Result<String> {
    let (target, e) = prepare(req)?;
    let verb = if e.operation == "accountUnlock" {
        "Déverrouiller le compte utilisateur"
    } else if e.object["kind"] == "computer" {
        "Réactiver le compte ordinateur"
    } else {
        "Réactiver le compte utilisateur"
    };
    Ok(format!("{verb} « {} » dans Active Directory ?\n{}\nSeul ce compte sera modifié. Le mot de passe reste inchangé.",
        field(&e.object, "account"),target.base))
}

pub(super) fn plan(expected: &Expected, before: &Value) -> Result<Change> {
    let op = &expected.operation;
    if [
        "id", "kind", "dn", "account", "name", "flags", "enabled", "locked", "lockout",
    ]
    .iter()
    .any(|k| expected.object[*k] != before[*k])
    {
        return Err(STALE.into());
    }
    change(op, before).ok_or_else(|| STALE.into())
}

pub(super) fn confirm(change: &Change, after: &Value) -> Result<()> {
    let verified = match *change {
        Change::Enable { previous } => {
            flags(after) == Some(previous & !DISABLED) && after["enabled"] == true
        }
        Change::Unlock { .. } => after["locked"] == false && after["lockout"] == "0",
    };
    if verified {
        Ok(())
    } else {
        Err(STALE.into())
    }
}

impl Directory {
    pub(crate) fn recover(&mut self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.clear_plans();
        let (target, expected) = prepare(req)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            self.with_account(super::Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                super::system::with_user(credential, || {
                    super::journal::classify_change(super::ldap::recover(&target, &expected, stop))
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (target, expected);
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_controller_slightly_ahead_still_gives_an_age() {
        let at = |minutes: i64| {
            let t = crate::clock::utc() + time::Duration::minutes(minutes);
            age(&(t.unix_timestamp_nanos() / 100 + 116_444_736_000_000_000).to_string())
        };
        assert_eq!(at(2), Some(0));
        assert_eq!(at(10), None);
        assert_eq!(at(-60 * 24 * 3 - 1), Some(3));
        assert_eq!(age("0"), None);
    }
    fn sample(pc: bool) -> Value {
        let mut o = json!({"name":"Exemple","account":"exemple","kind":"user",
            "dn":format!("CN=Exemple,OU=Test,{}",active().scope),
            "id":"01010101-0101-0101-0101-010101010101","flags":NORMAL|DISABLED|0x10000,
            "enabled":false,"locked":true,"lockout":"7777"});
        if pc {
            o["kind"] = json!("computer");
            o["account"] = json!("EXEMPLE$");
            o["dn"] = json!(format!("CN=Exemple,{}", active().parent));
            o["flags"] = json!(WORKSTATION | DISABLED);
            o["locked"] = Value::Null;
            o["lockout"] = Value::Null;
        }
        json!({"action":"DirectoryRecover","operation":"accountEnable","object":o})
    }
    #[test]
    fn only_disable_bit_is_cleared_on_the_same_account() {
        for pc in [false, true] {
            let r = sample(pc);
            let (_, e) = prepare(&r).unwrap();
            let o = &r["object"];
            assert!(question(&r).unwrap().contains(field(o, "account")));
            let action = plan(&e, o).unwrap();
            let old = flags(o).unwrap();
            assert_eq!(action, Change::Enable { previous: old });
            for key in ["id", "dn", "kind", "name", "account", "flags", "enabled"] {
                let mut other = o.clone();
                other[key] = json!("changed");
                assert!(plan(&e, &other).is_err());
            }
            assert!(confirm(&action, o).is_err());
            let mut after = o.clone();
            after["enabled"] = json!(true);
            after["flags"] = json!(old & !DISABLED);
            assert!(confirm(&action, &after).is_ok());
            assert!(!eligible("accountEnable", &after));
            after["flags"] = json!((old & !DISABLED) ^ 0x10000);
            assert!(confirm(&action, &after).is_err());
            assert!(Directory::default().recover(&r, &|| true).is_err());
        }
    }
    #[test]
    fn unlock_requires_current_user_lock_and_exact_observation() {
        let mut r = sample(false);
        r["operation"] = json!("accountUnlock");
        let (_, e) = prepare(&r).unwrap();
        let o = &mut r["object"];
        let action = plan(&e, o).unwrap();
        assert_eq!(action, Change::Unlock { previous: 7777 });
        o["lockout"] = json!("8888");
        assert!(plan(&e, o).is_err());
        o["locked"] = json!(false);
        assert!(!eligible("accountUnlock", o));
        assert!(confirm(&action, o).is_err());
        o["lockout"] = json!("0");
        assert!(confirm(&action, o).is_ok());
        o["locked"] = json!(true);
        assert!(!eligible("accountUnlock", o));
        let mut pc = sample(true);
        pc["object"]["locked"] = json!(true);
        pc["object"]["lockout"] = json!("1111");
        assert!(!eligible("accountUnlock", &pc["object"]));
    }
    #[test]
    fn no_other_types_targets_or_operations() {
        for bits in [
            0,
            0x100,
            0x800,
            0x2000,
            0x2000 | 0x1000,
            0x1000 | PARTIAL_SECRETS,
        ] {
            let mut r = sample(true);
            r["object"]["flags"] = json!(bits | DISABLED);
            assert!(prepare(&r).is_err())
        }
        let mut r = sample(true);
        r["object"]["dn"] = json!(format!("CN=Exemple,OU=Autre,{}", active().scope));
        assert!(prepare(&r).is_err());
        let mut r = sample(false);
        r["operation"] = json!("other");
        assert!(prepare(&r).is_err());
        r["operation"] = json!("accountEnable");
        r["object"]["kind"] = json!("group");
        assert!(prepare(&r).is_err());
        r["object"]["kind"] = json!("user");
        r["object"]["dn"] = json!("CN=Exemple,DC=autre,DC=test");
        assert!(prepare(&r).is_err());
    }
}
