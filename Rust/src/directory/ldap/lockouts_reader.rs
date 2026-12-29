//! Relecture de l’utilisateur et du contrôleur sur la même session signée.
//! Aucune recherche par nom, aucun nouvel aiguillage vers un autre domaine.
use super::super::{active, browse, Result};
use super::{Session, INVALID};
use windows::Win32::Networking::Ldap::LDAP_SCOPE_BASE;

pub(in crate::directory) fn lockout_target(
    request: &browse::Request,
    account: &str,
    check: &dyn Fn() -> Result<()>,
) -> Result<(String, Vec<u8>)> {
    if request.kind != browse::Kind::User || request.id.is_none() {
        return Err(INVALID.into());
    }
    check()?;
    let session = Session::open()?;
    let mut dc = None;
    session.visit(
        "",
        "(objectClass=*)",
        &["dnsHostName", "defaultNamingContext"],
        LDAP_SCOPE_BASE,
        check,
        |root| {
            if dc.is_some()
                || !root
                    .get("defaultNamingContext")?
                    .eq_ignore_ascii_case(&active().root)
            {
                return Err(INVALID.into());
            }
            dc = Some(root.get("dnsHostName")?);
            Ok(true)
        },
    )?;
    let mut rows = browse::Rows::new(request);
    let mut sid = None;
    session.visit(
        &request.base,
        &request.filter(),
        &[
            "distinguishedName",
            "objectGUID",
            "objectCategory",
            "name",
            "sAMAccountName",
            "objectSid",
        ],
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
            Ok(true)
        },
    )?;
    let detail = rows.finish()?;
    if detail["rows"][0]["account"] != account {
        return Err("Le compte a changé. Relisez la fiche utilisateur.".into());
    }
    let sid = sid.ok_or(
        "Identifiant de sécurité illisible. Vérifiez les droits sur la fiche utilisateur.",
    )?;
    Ok((dc.ok_or(INVALID)?, sid.to_vec()))
}
