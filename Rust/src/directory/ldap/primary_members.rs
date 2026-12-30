//! Une seule lecture paginée dans la portée du technicien, encadrée par
//! deux contrôles du groupe sur la même session signée.
use super::super::{
    active,
    browse::{
        self,
        primary::{Group, Scan},
    },
    Data,
};
use super::{group_lifecycle, Session, INVALID};
use std::time::{Duration, Instant};
use windows::Win32::Networking::Ldap::LDAP_SCOPE_SUBTREE;

pub(super) fn read(
    session: &Session,
    request: &browse::Request,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    let start = Instant::now();
    let check = || {
        group_lifecycle::cancelled(stop)?;
        if start.elapsed() >= Duration::from_secs(30) {
            return Err("Lecture du groupe principal trop longue. Aucun résultat conservé.".into());
        }
        Ok(())
    };
    let group = || {
        group_lifecycle::one(
            session,
            &request.base,
            browse::Kind::Group.filter(),
            &["distinguishedName", "objectGUID", "objectSid", "uSNChanged"],
            &check,
            |entry| {
                Ok(Group {
                    dn: entry.dn()?,
                    guid: entry.guid()?,
                    sid: entry
                        .bytes("objectSid")?
                        .ok_or(INVALID)?
                        .as_slice()
                        .try_into()
                        .map_err(|_| {
                            "Le groupe principal requiert un groupe de domaine avec SID lisible."
                        })?,
                    version: entry.get("uSNChanged")?.parse().map_err(|_| INVALID)?,
                })
            },
        )
    };
    let mut scan = Scan::start(request, group()?)?;
    session.visit(
        &active().scope,
        &scan.filter(),
        &[
            "distinguishedName",
            "objectGUID",
            "objectCategory",
            "objectSid",
            "primaryGroupID",
        ],
        LDAP_SCOPE_SUBTREE,
        &check,
        |entry| {
            let sid = entry.bytes("objectSid")?;
            scan.push(
                entry.dn()?,
                entry.guid()?,
                &entry.get("objectCategory")?,
                sid.as_ref().map(|s| s.as_slice()),
                &entry.get("primaryGroupID")?,
            )
        },
    )?;
    let confirmed = group()?;
    check()?;
    scan.finish(confirmed)
}
