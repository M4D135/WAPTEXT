//! Relecture de l’utilisateur et du contrôleur sur la même session signée.
//! Aucune recherche par nom, aucun nouvel aiguillage vers un autre domaine.
use super::super::{
    active, browse,
    lockouts::{controller, health::Root},
    Result,
};
use super::{api::LDAP_SCOPE_BASE, Session, INVALID};

pub(in crate::directory) struct CheckedUser {
    pub(in crate::directory) dc: String,
    pub(in crate::directory) sid: Vec<u8>,
    pub(in crate::directory) last_logon: String,
    pub(in crate::directory) bad_time: String,
    pub(in crate::directory) bad_count: Option<u32>,
}

fn root_dse(
    pdc: Option<&str>,
    health: bool,
    check: &dyn Fn() -> Result<()>,
) -> Result<(Session, Root)> {
    check()?;
    let session = match pdc {
        Some(host) if controller(host, &active().domain) => Session::connect(host)?,
        Some(_) => return Err(INVALID.into()),
        None => Session::open()?,
    };
    let mut reading = None;
    let mut keys = vec!["dnsHostName", "defaultNamingContext"];
    if health {
        keys.extend(["isSynchronized", "isGlobalCatalogReady", "currentTime"]);
    }
    session.visit(
        "",
        "(objectClass=*)",
        &keys,
        LDAP_SCOPE_BASE,
        check,
        |root| {
            if reading.is_some()
                || !root
                    .get("defaultNamingContext")?
                    .eq_ignore_ascii_case(&active().root)
            {
                return Err(INVALID.into());
            }
            let dc = root.get("dnsHostName")?;
            if !controller(&dc, &active().domain)
                || pdc.is_some_and(|expected| !dc.eq_ignore_ascii_case(expected))
            {
                return Err(INVALID.into());
            }
            let optional = |key| {
                if health {
                    root.get(key).unwrap_or_default()
                } else {
                    String::new()
                }
            };
            reading = Some(Root {
                dc,
                sync: optional("isSynchronized"),
                catalog: optional("isGlobalCatalogReady"),
                clock: optional("currentTime"),
            });
            Ok(true)
        },
    )?;
    check()?;
    Ok((session, reading.ok_or(INVALID)?))
}

pub(in crate::directory) fn health_root(
    pdc: Option<&str>,
    check: &dyn Fn() -> Result<()>,
) -> Result<Root> {
    root_dse(pdc, true, check).map(|(_, root)| root)
}

pub(in crate::directory) fn lockout_target(
    request: &browse::Request,
    account: &str,
    logon: bool,
    pdc: Option<&str>,
    check: &dyn Fn() -> Result<()>,
) -> Result<CheckedUser> {
    // Seuls les verrouillages et les connexions se limitent aux utilisateurs.
    if (logon && request.kind != browse::Kind::User)
        || request.id.is_none()
        || (pdc.is_some() && !logon)
    {
        return Err(INVALID.into());
    }
    let (session, root) = root_dse(pdc, false, check)?;
    let dc = root.dc;
    let mut rows = browse::Rows::new(request);
    let mut sid = None;
    let mut last_logon = String::new();
    let mut bad_time = String::new();
    let mut bad_count = None;
    let mut keys = vec![
        "badPasswordTime",
        "badPwdCount",
        "distinguishedName",
        "objectGUID",
        "objectCategory",
        "name",
        "sAMAccountName",
        "objectSid",
    ];
    if logon {
        keys.push("lastLogon");
    }
    session.visit(
        &request.base,
        &request.filter(),
        &keys,
        LDAP_SCOPE_BASE,
        check,
        |entry| {
            // Le projecteur commun vérifie la catégorie, le DN, le GUID et
            // le périmètre. Le SID binaire ne rejoint jamais la projection.
            rows.push(browse::Object {
                guid: entry.guid()?,
                dn: entry.dn()?,
                category: entry.get("objectCategory")?,
                name: entry.get("name")?,
                account: entry.get("sAMAccountName")?,
                ..Default::default()
            })?;
            sid = entry.bytes("objectSid")?;
            bad_time = entry.get("badPasswordTime").unwrap_or_default();
            bad_count = entry.get("badPwdCount").ok().and_then(|v| v.parse().ok());
            if logon {
                last_logon = entry.get("lastLogon").unwrap_or_default();
            }
            Ok(true)
        },
    )?;
    let detail = rows.finish()?;
    if detail["rows"][0]["account"] != account {
        return Err("Le compte a changé. Relisez la fiche.".into());
    }
    let sid = sid.ok_or(
        "Identifiant de sécurité illisible. Vérifiez les droits sur la fiche.",
    )?;
    Ok(CheckedUser {
        dc,
        sid: sid.to_vec(),
        last_logon,
        bad_count,
        bad_time,
    })
}
