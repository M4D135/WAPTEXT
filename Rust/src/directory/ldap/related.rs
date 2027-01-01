//! Une recherche bornée à la branche choisie, encadrée par deux lectures de la
//! fiche de départ sur la même session signée. Aucune écriture.
use super::super::{
    browse::{
        self,
        related::{Found, Scan, Subject, KEYS},
        Related,
    },
    Data,
};
use super::{api::LDAP_SCOPE_SUBTREE, group_lifecycle, Session, INVALID};
use std::time::{Duration, Instant};

pub(super) fn read(
    session: &Session,
    request: &browse::Request,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    let start = Instant::now();
    let check = || {
        group_lifecycle::cancelled(stop)?;
        if start.elapsed() >= Duration::from_secs(30) {
            return Err("Lecture trop longue. Choisissez une unité plus petite. Aucun résultat conservé.".into());
        }
        Ok(())
    };
    let subject = || {
        group_lifecycle::one(
            session,
            &request.base,
            request.kind.filter(),
            &["distinguishedName", "objectGUID", "objectSid", "uSNChanged"],
            &check,
            |entry| {
                Ok(Subject {
                    dn: entry.dn()?,
                    guid: entry.guid()?,
                    sid: entry.bytes("objectSid")?.map(|sid| sid.to_vec()),
                    version: entry.get("uSNChanged")?.parse().map_err(|_| INVALID)?,
                })
            },
        )
    };
    let link = if request.related == Some(Related::Team) {
        "manager"
    } else {
        "managedBy"
    };
    let mut scan = Scan::start(request, subject()?)?;
    session.visit(
        &request.branch,
        &scan.filter(),
        &KEYS,
        LDAP_SCOPE_SUBTREE,
        &check,
        |entry| {
            scan.push(Found {
                guid: entry.guid()?,
                dn: entry.dn()?,
                category: entry.get("objectCategory")?,
                name: entry.get("name")?,
                account: entry.get("sAMAccountName")?,
                flags: entry.get("userAccountControl")?,
                title: entry.get("title")?,
                link: entry.get(link)?,
            })
        },
    )?;
    for (dn, id) in &request.units {
        let kind = browse::Kind::Branch;
        let acl = group_lifecycle::read_descriptor(session, dn, id, kind, false, &check);
        // Un arrêt demandé n’est pas une unité illisible.
        check()?;
        scan.unit(dn, id, acl.ok().as_ref().map(|raw| raw.as_slice()));
    }
    let confirmed = subject()?;
    check()?;
    scan.finish(confirmed)
}
