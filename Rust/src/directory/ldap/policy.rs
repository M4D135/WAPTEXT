//! Requêtes BASE exclusivement. Même session chiffrée, même compte
//! relu avant et après. Aucun accès aux fichiers SYSVOL ni calcul de RSoP.
use super::super::{
    active, browse,
    group_lifecycle::safe,
    json,
    membership::Target,
    policy::{self, STALE},
    recovery::{display_utc, filetime},
    Data, Result, Value,
};
use super::{
    super::field::Property,
    field::{Connection, Rights},
    group_lifecycle::one,
    Session,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
type Check<'a> = dyn Fn() -> Result<()> + 'a;

#[derive(PartialEq)]
struct Account {
    version: u64,
    pso: Option<String>,
    password: String,
    account: String,
}

fn account(session: &Session, t: &Target<'_>, check: &Check) -> Result<Account> {
    let mut keys = vec![
        "distinguishedName",
        "objectGUID",
        "sAMAccountName",
        "name",
        "uSNChanged",
        "userAccountControl",
    ];
    if t.kind == browse::Kind::User {
        keys.extend([
            "msDS-ResultantPSO",
            "msDS-UserPasswordExpiryTimeComputed",
            "accountExpires",
            "pwdLastSet",
        ]);
    }
    one(session, t.dn, t.kind.filter(), &keys, check, |e| {
        if browse::guid(e.guid()?) != t.id
            || e.dn()? != t.dn
            || e.get("sAMAccountName")? != t.account
            || e.get("name")? != t.name
            || e.get("userAccountControl")?
                .parse::<u32>()
                .ok()
                .is_none_or(|n| !policy::account_type(t.kind, n))
        {
            return Err(STALE.into());
        }
        let version = e
            .get("uSNChanged")?
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or(STALE)?;
        if t.kind == browse::Kind::Computer {
            return Ok(Account {
                version,
                pso: None,
                password: String::new(),
                account: String::new(),
            });
        }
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
        Ok(Account {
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

/// Ce que la session a déjà lu. Une même stratégie est souvent liée à plusieurs unités.
#[derive(Default)]
struct Known {
    titles: HashMap<String, Option<String>>,
    connection: Option<Option<Connection>>,
}

fn gpos(session: &Session, unit: &str, known: &mut Known, check: &Check) -> Data {
    let (id, name, raw, options) = one(
        session,
        unit,
        "(objectClass=organizationalUnit)",
        &["objectGUID", "distinguishedName", "ou", "gPLink", "gPOptions"],
        check,
        |e| {
            if e.dn()? != unit {
                return Err(STALE.into());
            }
            Ok((browse::guid(e.guid()?), e.get("ou")?, e.get("gPLink")?, e.get("gPOptions")?))
        },
    )?;
    // Active Directory n’écrit ni lien ni blocage par défaut. Une valeur vide ne vaut
    // « aucun » que si les droits de l’unité prouvent que ce compte la verrait.
    let (mut no_link, mut no_block) = (false, false);
    if raw.is_empty() || options.is_empty() {
        if known.connection.is_none() {
            known.connection = Some(Connection::read(session, check)?);
        }
        if let Some(Some(connection)) = &known.connection {
            if let Some(rights) = Rights::read(connection, session, unit, &id, browse::Kind::Branch, check)? {
                no_link = rights.readable(&Property::LINKS) == Some(true);
                no_block = rights.readable(&Property::LINK_OPTIONS) == Some(true);
            }
        }
    }
    let inherit = match options.as_str() {
        "0" => Some(true),
        "1" => Some(false),
        "" if no_block => Some(true),
        _ => None,
    };
    let (links, partial) = policy::links(&raw).ok_or(STALE)?;
    let mut entries = Vec::new();
    for link in links {
        check()?;
        let title = match known.titles.get(&link.id) {
            Some(read) => read.clone(),
            None => {
                let read = title(session, &link.dn, check).ok();
                known.titles.insert(link.id.clone(), read.clone());
                read
            }
        };
        entries.push(
            json!({"id":link.id,"label":title,"enabled":link.enabled,"enforced":link.enforced}),
        );
    }
    Ok(json!({"unit":id,"name":name,"entries":entries,"partial":partial || raw.is_empty() && !no_link,"inherit":inherit}))
}

fn title(session: &Session, dn: &str, check: &Check) -> Result<String> {
    one(session, dn, "(objectClass=groupPolicyContainer)", &["distinguishedName", "displayName"], check, |e| {
        let title = e.get("displayName")?;
        if !e.get("distinguishedName")?.eq_ignore_ascii_case(dn) || !safe(&title, 160) || title.trim().is_empty() {
            return Err(STALE.into());
        }
        Ok(title)
    })
}

/// Liens de l’unité la plus proche jusqu’à la racine gérée. `leaf` est l’objet qu’elle contient.
fn chain(session: &Session, leaf: &str, known: &mut Known, check: &Check) -> Data {
    let (units, limited) = policy::units(leaf);
    let mut levels = Vec::new();
    for unit in units {
        check()?;
        levels.push(gpos(session, unit, known, check).unwrap_or(Value::Null));
    }
    check()?;
    Ok(policy::inheritance(levels, limited))
}

fn deadline<'a>(stop: &'a (dyn Fn() -> bool + Sync)) -> impl Fn() -> Result<()> + 'a {
    let started = Instant::now();
    move || {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        if started.elapsed() > Duration::from_secs(20) {
            return Err("Délai de lecture des stratégies dépassé.".into());
        }
        Ok(())
    }
}

/// Une ou deux unités dans la même session : l’écart ne vient pas de deux contrôleurs.
pub(in crate::directory) fn units(asked: &[(&str, &str)], stop: &(dyn Fn() -> bool + Sync)) -> Result<Vec<Value>> {
    let check = deadline(stop);
    check()?;
    let session = Session::open()?;
    let mut known = Known::default();
    // Le contenant d’un objet fictif de l’unité est l’unité elle-même.
    asked.iter().map(|(_, dn)| chain(&session, &format!("CN=x,{dn}"), &mut known, &check)).collect()
}

/// Même lecture depuis un nom de poste. L’ordinateur est relu ensuite avec la même identité.
pub(in crate::directory) fn machine(name: &str, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let check = || if stop() { Err(browse::CANCELLED.into()) } else { Ok(()) };
    check()?;
    let session = Session::open()?;
    let found = session.machine(name)?;
    found.check_read(name)?;
    let kind = browse::Kind::Computer;
    let id = browse::guid(found.guid);
    let (title, account) = one(&session, &found.dn, kind.filter(), &["distinguishedName", "name", "sAMAccountName"], &check, |e| {
        Ok((e.get("name")?, e.get("sAMAccountName")?))
    })?;
    drop(session);
    read(&Target { id: &id, kind, dn: &found.dn, name: &title, account: &account }, stop)
}

pub(in crate::directory) fn read(t: &Target<'_>, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let check = deadline(stop);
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
    let first = account(&session, t, &check)?;
    let source = if t.kind == browse::Kind::Computer {
        "computer"
    } else {
        policy::source(first.pso.as_deref(), level)
    };
    let data = match source {
        "pso" => settings(&session, first.pso.as_deref().ok_or(STALE)?, true, &check).ok(),
        "domain" | "reference" => settings(&session, &active().root, false, &check).ok(),
        _ => None,
    };
    check()?;
    let links = chain(&session, t.dn, &mut Known::default(), &check)?;
    if account(&session, t, &check)? != first {
        return Err(STALE.into());
    }
    check()?;
    if t.kind == browse::Kind::Computer {
        return Ok(json!({"id":t.id,"source":"computer","gpo":links}));
    }
    Ok(
        json!({"id":t.id,"source":source,"rules":data,"password":first.password,"account":first.account,"gpo":links}),
    )
}
