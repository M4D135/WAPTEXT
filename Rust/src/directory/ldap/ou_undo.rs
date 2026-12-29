//! Suppression de feuille par le seul GUID confirmé. Aucun contrôle de
//! suppression d’arbre, aucune écriture préalable, aucune modification d’ACL.
use super::super::{
    active,
    browse::{self, Kind},
    card, field, json,
    ou_undo::{recent, Target, BLOCKED},
    system, Data, Result, Value,
};
use super::{
    group_lifecycle::{cancelled, exists, invocation, literal, one, protection},
    Session,
};
use time::OffsetDateTime;
use windows::core::HSTRING;
use windows::Win32::Networking::Ldap::{ldap_delete_sW, LDAP_SCOPE_ONELEVEL, LDAP_SCOPE_SUBTREE};

type Check<'a> = dyn Fn() -> Result<()> + 'a;
fn parent(session: &Session, t: &Target<'_>, proof: &Value, check: &Check) -> Result<()> {
    one(
        session,
        t.parent,
        "(objectClass=organizationalUnit)",
        &["distinguishedName", "objectGUID"],
        check,
        |e| {
            if e.dn()? != t.parent || browse::guid(e.guid()?) != proof["parentId"] {
                return Err(BLOCKED.into());
            }
            Ok(())
        },
    )
}

fn eligible(session: &Session, t: &Target<'_>, proof: &Value, check: &Check) -> Result<()> {
    let controller = invocation(session, check)?;
    parent(session, t, proof, check)?;
    if exists(session, t.dn, "(objectClass=*)", LDAP_SCOPE_ONELEVEL, check)? {
        return Err(BLOCKED.into());
    }
    super::group_lifecycle::parent_protection(session, t.parent, field(proof, "parentId"), check)?;
    protection(session, t.dn, t.id, Kind::Branch, check)?;
    let filter="(&(objectClass=organizationalUnit)(!(isDeleted=TRUE))(!(isCriticalSystemObject=TRUE))(!(adminCount=1))(!(gPLink=*))(!(managedBy=*))(!(memberOf=*)))";
    let keys = [
        "objectGUID",
        "distinguishedName",
        "ou",
        "uSNCreated",
        "uSNChanged",
        "whenCreated",
        "gPLink",
        "gPOptions",
        "systemFlags",
        "adminCount",
        "isCriticalSystemObject",
    ];
    one(session, t.dn, filter, &keys, check, |e| {
        let created = e.get("uSNCreated")?.parse::<u64>().map_err(|_| BLOCKED)?;
        let (_, date) = card::changed(&e.get("whenCreated")?).ok_or(BLOCKED)?;
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let flags = e.get("systemFlags")?;
        if t.id != browse::guid(e.guid()?)
            || e.dn()? != t.dn
            || e.get("ou")? != t.name
            || created == 0
            || e.get("uSNChanged")? != created.to_string()
            || field(proof, "stamp") != format!("{controller}:{created}")
            || !recent(date.unix_timestamp(), now)
            || !proof["createdAt"].as_i64().is_some_and(|n| recent(n, now))
            || !e.get("gPLink")?.is_empty()
            || !matches!(e.get("gPOptions")?.as_str(), "" | "0")
            || !matches!(e.get("adminCount")?.as_str(), "" | "0")
            || !matches!(
                e.get("isCriticalSystemObject")?
                    .to_ascii_uppercase()
                    .as_str(),
                "" | "FALSE"
            )
            || !flags.is_empty() && flags.parse::<i32>().map_err(|_| BLOCKED)? < 0
        {
            return Err(BLOCKED.into());
        }
        Ok(())
    })
}
fn preflight(
    session: &Session,
    t: &Target<'_>,
    proof: &Value,
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<()> {
    eligible(session, t, proof, &|| cancelled(stop)).map_err(|err| {
        if err == browse::CANCELLED {
            err
        } else {
            BLOCKED.into()
        }
    })
}
pub(in crate::directory) fn inspect(
    t: &Target<'_>,
    proof: &Value,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    cancelled(stop)?;
    let session = Session::open()?;
    preflight(&session, t, proof, stop)?;
    Ok(proof.clone())
}

fn absent(session: &Session, t: &Target<'_>, proof: &Value) -> Result<bool> {
    let check = || Ok(());
    parent(session, t, proof, &check)?;
    let id = browse::identifiers::escaped(&browse::object_guid(t.id)?);
    Ok(!exists(
        session,
        &active().scope,
        &format!("(objectGUID={id})"),
        LDAP_SCOPE_SUBTREE,
        &check,
    )? && !exists(
        session,
        t.parent,
        &format!("(name={})", literal(t.name)),
        LDAP_SCOPE_ONELEVEL,
        &check,
    )?)
}

pub(in crate::directory) fn run(
    t: &Target<'_>,
    proof: &Value,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    cancelled(stop)?;
    let _guard = system::lock("Move")?;
    let session = Session::open()?;
    preflight(&session, t, proof, stop)?;
    cancelled(stop)?;
    let target = HSTRING::from(format!("<GUID={}>", t.id).as_str());
    match unsafe { ldap_delete_sW(session.0, &target) } {
        0 if matches!(absent(&session, t, proof), Ok(true)) => Ok(
            json!({"verified":true,"id":t.id,"message":"Suppression de l’unité vide vérifiée. Le parent conserve son identité."}),
        ),
        16 | 17 | 19 | 20 | 21 | 32 | 34 | 49 | 50 | 53 | 64 | 65 | 66 | 67 | 68 | 69 => {
            Err(BLOCKED.into())
        }
        _ => Ok(
            json!({"verified":false,"message":"Résultat non confirmé. Contrôlez l’unité parente sans relancer la suppression."}),
        ),
    }
}
