//! Une propriété du catalogue sur l’objet de la fiche. Lectures BASE, même
//! session chiffrée et même révision avant et après. Aucune écriture.
use super::super::{
    account_edit::schema,
    active, browse,
    field::{self, Property, STALE},
    membership::Target,
    Data, Result,
};
use super::{
    group_lifecycle::{one, read_descriptor},
    membership, Session, EFFECTIVE,
};
use std::time::{Duration, Instant};
type Check<'a> = dyn Fn() -> Result<()> + 'a;

/// Définition vérifiée d’un champ. Les identifiants manquent si le schéma
/// ne les a pas renvoyés. La saisie reste possible, pas la preuve d’absence.
pub(super) struct Definition {
    pub(super) bounds: schema::Bounds,
    pub(super) property: Option<Property>,
}

#[derive(PartialEq)]
struct Reading {
    /// None quand ce compte ne lit pas la révision.
    version: Option<u64>,
    value: Option<String>,
    write: Option<bool>,
}

fn value(session: &Session, t: &Target<'_>, name: &str, check: &Check) -> Result<Reading> {
    let keys = [
        "distinguishedName",
        "objectGUID",
        "sAMAccountName",
        "name",
        "uSNChanged",
        EFFECTIVE,
        name,
    ];
    one(session, t.dn, t.kind.filter(), &keys, check, |e| {
        if browse::guid(e.guid()?) != t.id
            || e.dn()? != t.dn
            || e.get("sAMAccountName")? != t.account
            || e.get("name")? != t.name
        {
            return Err(STALE.into());
        }
        let version = e
            .get("uSNChanged")?
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0);
        Ok(Reading {
            version,
            value: Some(e.get(name)?).filter(|s| !s.is_empty()),
            write: membership::signalled(e, name)?,
        })
    })
}

/// Identités de cette connexion, données par le contrôleur.
pub(super) struct Connection(Vec<Vec<u8>>);
impl Connection {
    /// None quand la lecture manque. Le droit reste alors indéterminé.
    pub(super) fn read(session: &Session, check: &Check) -> Result<Option<Self>> {
        let sids = one(
            session,
            "",
            "(objectClass=*)",
            &["defaultNamingContext", "tokenGroups"],
            check,
            |e| {
                if !e
                    .get("defaultNamingContext")?
                    .eq_ignore_ascii_case(&active().root)
                {
                    return Err(STALE.into());
                }
                membership::with_token(e, |sids| {
                    Ok(sids.iter().map(|sid| sid.to_vec()).collect::<Vec<_>>())
                })
            },
        );
        check()?;
        Ok(sids.ok().map(Self))
    }
}

/// Liste de contrôle d’un objet, lue une fois pour juger plusieurs attributs.
pub(super) struct Rights<'a> {
    connection: &'a Connection,
    object: Option<Vec<u8>>,
    sd: zeroize::Zeroizing<Vec<u8>>,
}
impl<'a> Rights<'a> {
    pub(super) fn read(
        connection: &'a Connection,
        session: &Session,
        dn: &str,
        id: &str,
        kind: browse::Kind,
        check: &Check,
    ) -> Result<Option<Self>> {
        let sid = one(session, dn, kind.filter(), &["objectSid"], check, |e| {
            e.bytes("objectSid")
        });
        check()?;
        let sd = read_descriptor(session, dn, id, kind, false, check);
        check()?;
        Ok(sd.ok().map(|sd| Self {
            connection,
            object: sid.ok().flatten().map(|v| v.to_vec()),
            sd,
        }))
    }
    pub(super) fn readable(&self, property: &Property) -> Option<bool> {
        field::readable(
            &self.sd,
            &self.connection.0,
            self.object.as_deref(),
            property,
        )
    }
}

pub(super) fn readable(
    session: &Session,
    t: &Target<'_>,
    property: Option<&Property>,
    check: &Check,
) -> Result<Option<bool>> {
    let Some(property) = property else {
        return Ok(None);
    };
    let Some(connection) = Connection::read(session, check)? else {
        return Ok(None);
    };
    Ok(Rights::read(&connection, session, t.dn, t.id, t.kind, check)?
        .and_then(|r| r.readable(property)))
}

/// Un filtre négatif retient aussi un objet dont le lien existe sans être
/// lisible par ce compte. À contrôler avant tout geste fondé sur une absence.
pub(super) fn hidden(
    session: &Session,
    dn: &str,
    id: &str,
    kind: browse::Kind,
    properties: &[Property],
    check: &Check,
) -> Result<bool> {
    let Some(connection) = Connection::read(session, check)? else {
        return Ok(false);
    };
    Ok(Rights::read(&connection, session, dn, id, kind, check)?
        .is_some_and(|r| properties.iter().any(|p| r.readable(p) == Some(false))))
}

pub(in crate::directory) fn read(
    t: &Target<'_>,
    name: &str,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    let started = Instant::now();
    let check = || -> Result<()> {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        if started.elapsed() > Duration::from_secs(20) {
            return Err("Délai de lecture du champ dépassé.".into());
        }
        Ok(())
    };
    check()?;
    let session = Session::open()?;
    let definition = match super::account_edit::technical_schema(&session, name, &check)? {
        Ok(definition) => definition,
        Err(cause) => return Ok(field::refused(t.id, name, cause)),
    };
    let first = value(&session, t, name, &check)?;
    let mut access = None;
    if first.value.is_none() {
        access = readable(&session, t, definition.property.as_ref(), &check)?;
        // La liste de contrôle doit décrire la révision où rien n’a été lu.
        if value(&session, t, name, &check)? != first {
            return Err(STALE.into());
        }
        // Sans révision lisible, une absence n’est pas démontrée.
        access = access.filter(|readable| !readable || first.version.is_some());
    }
    check()?;
    Ok(field::project(
        t.id,
        name,
        &definition.bounds,
        first.value.as_deref(),
        access,
        first.write,
        first.version.is_some(),
    ))
}
