//! Requêtes BASE exclusivement. Même session chiffrée, même utilisateur
//! relu avant et après. Aucun accès aux fichiers SYSVOL ni calcul de RSoP.
use super::super::{
    active, browse,
    group_lifecycle::safe,
    json,
    membership::Target,
    policy::{self, STALE},
    recovery::{display_utc, filetime},
    split_dn, Data, Result, Value,
};
use super::{group_lifecycle::one, Session};
use std::time::{Duration, Instant};
type Check<'a> = dyn Fn() -> Result<()> + 'a;

#[derive(PartialEq)]
struct User {
    version: u64,
    pso: Option<String>,
    password: String,
    account: String,
}

fn user(session: &Session, t: &Target<'_>, check: &Check) -> Result<User> {
    let keys = [
        "distinguishedName",
        "objectGUID",
        "sAMAccountName",
        "name",
        "uSNChanged",
        "userAccountControl",
        "msDS-ResultantPSO",
        "msDS-UserPasswordExpiryTimeComputed",
        "accountExpires",
        "pwdLastSet",
    ];
    one(session, t.dn, t.kind.filter(), &keys, check, |e| {
        if browse::guid(e.guid()?) != t.id
            || e.dn()? != t.dn
            || e.get("sAMAccountName")? != t.account
            || e.get("name")? != t.name
            || e.get("userAccountControl")?
                .parse::<u32>()
                .ok()
                .is_none_or(|n| n & 0x3b00 != 0x200)
        {
            return Err(STALE.into());
        }
        let version = e
            .get("uSNChanged")?
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or(STALE)?;
        let deadline = |raw: &str| {
            filetime(raw)
                .map(display_utc)
                .unwrap_or_else(|| "Indéterminée".into())
        };
        let password = match e
            .get("msDS-UserPasswordExpiryTimeComputed")
            .unwrap_or_default()
            .as_str()
        {
            "9223372036854775807" => "Sans échéance".into(),
            "0" if e.get("pwdLastSet").is_ok_and(|s| s == "0") => "Changement requis".into(),
            raw => deadline(raw),
        };
        let account = match e.get("accountExpires").unwrap_or_default().as_str() {
            "0" | "9223372036854775807" => "Sans échéance".into(),
            raw => deadline(raw),
        };
        Ok(User {
            version,
            pso: e.get("msDS-ResultantPSO").ok(),
            password,
            account,
        })
    })
}

fn settings(session: &Session, dn: &str, pso: bool, check: &Check) -> Data {
    let (class, fields) = if pso {
        (
            "(objectClass=msDS-PasswordSettings)",
            [
                "msDS-MinimumPasswordLength",
                "msDS-PasswordHistoryLength",
                "msDS-MinimumPasswordAge",
                "msDS-MaximumPasswordAge",
                "msDS-PasswordComplexityEnabled",
            ],
        )
    } else {
        (
            "(objectClass=domainDNS)",
            [
                "minPwdLength",
                "pwdHistoryLength",
                "minPwdAge",
                "maxPwdAge",
                "pwdProperties",
            ],
        )
    };
    let mut keys = vec!["distinguishedName"];
    keys.extend(fields);
    one(session, dn, class, &keys, check, |e| {
        if !e.get("distinguishedName")?.eq_ignore_ascii_case(dn) {
            return Err(STALE.into());
        }
        let values = fields.map(|key| e.get(key).unwrap_or_default());
        Ok(policy::rules(pso, &values))
    })
}

fn gpos(session: &Session, t: &Target<'_>, check: &Check) -> Data {
    let (_, unit) = split_dn(t.dn).ok_or(STALE)?;
    if !unit.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
        || !browse::in_scope(unit, false)
    {
        return Err(STALE.into());
    }
    let (raw, inherit) = one(
        session,
        unit,
        "(objectClass=organizationalUnit)",
        &["distinguishedName", "gPLink", "gPOptions"],
        check,
        |e| {
            if e.dn()? != unit {
                return Err(STALE.into());
            }
            let inherit = match e.get("gPOptions").as_deref() {
                Ok("0") => Some(true),
                Ok("1") => Some(false),
                _ => None,
            };
            Ok((e.get("gPLink")?, inherit))
        },
    )?;
    let (links, partial) = policy::links(&raw).ok_or(STALE)?;
    let mut entries = Vec::new();
    for link in links {
        check()?;
        let title = one(
            session,
            &link.dn,
            "(objectClass=groupPolicyContainer)",
            &["distinguishedName", "displayName"],
            check,
            |e| {
                let title = e.get("displayName")?;
                if !e.get("distinguishedName")?.eq_ignore_ascii_case(&link.dn)
                    || !safe(&title, 160)
                    || title.trim().is_empty()
                {
                    return Err(STALE.into());
                }
                Ok(title)
            },
        )
        .ok();
        entries.push(json!({"label":title,"enabled":link.enabled,"enforced":link.enforced}));
    }
    Ok(json!({"entries":entries,"partial":partial,"inherit":inherit}))
}

pub(in crate::directory) fn read(t: &Target<'_>, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let started = Instant::now();
    let check = || -> Result<()> {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        if started.elapsed() > Duration::from_secs(20) {
            return Err("Délai de lecture des stratégies dépassé.".into());
        }
        Ok(())
    };
    check()?;
    let session = Session::open()?;
    let level = one(
        &session,
        "",
        "(objectClass=*)",
        &["defaultNamingContext", "domainFunctionality"],
        &check,
        |e| {
            if !e
                .get("defaultNamingContext")?
                .eq_ignore_ascii_case(&active().root)
            {
                return Err(STALE.into());
            }
            Ok(e.get("domainFunctionality")
                .ok()
                .and_then(|s| s.parse::<u32>().ok()))
        },
    )?;
    let first = user(&session, t, &check)?;
    let source = policy::source(first.pso.as_deref(), level);
    let data = match source {
        "pso" => settings(&session, first.pso.as_deref().ok_or(STALE)?, true, &check).ok(),
        "domain" | "reference" => settings(&session, &active().root, false, &check).ok(),
        _ => None,
    };
    check()?;
    let links = gpos(&session, t, &check).ok();
    check()?;
    if user(&session, t, &check)? != first {
        return Err(STALE.into());
    }
    check()?;
    Ok(
        json!({"id":t.id,"source":source,"rules":data,"password":first.password,"account":first.account,"gpo":links}),
    )
}
