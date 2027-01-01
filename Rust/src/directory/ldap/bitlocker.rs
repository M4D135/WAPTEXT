//! Objets de récupération BitLocker placés sous le compte du poste.
use super::super::{active, bitlocker, browse, json, Data, Machine, Result, Zeroizing};
use super::{
    api::{LDAP_SCOPE_BASE, LDAP_SCOPE_ONELEVEL},
    reader::{Entry, INVALID},
    Session,
};

const CLASS: &str = "(objectClass=msFVE-RecoveryInformation)";
/// Au-delà, le poste n’est pas dans un état normal et la liste le dit.
const READ: usize = 200;

fn owned(entry: &Entry, machine: &Machine) -> Result<(String, String)> {
    let dn = entry.dn()?;
    // Le nom de l’objet contient une date et des accolades : seul son parent est vérifié.
    let suffix = format!(",{}", machine.dn);
    if !dn.is_char_boundary(dn.len().saturating_sub(suffix.len()))
        || !dn[dn.len().saturating_sub(suffix.len())..].eq_ignore_ascii_case(&suffix)
    {
        return Err(INVALID.into());
    }
    Ok((browse::guid(entry.guid()?), dn))
}
fn open(target: &str) -> Result<(Session, Machine)> {
    let session = Session::open()?;
    let machine = session.machine(target)?;
    if !active().lab0 {
        machine.check_read(target)?;
    }
    Ok((session, machine))
}

/// Identifiants et dates. La clé n’est pas demandée ici.
pub(in crate::directory) fn list(target: &str) -> Data {
    let (session, machine) = open(target)?;
    let mut rows = Vec::new();
    let mut more = false;
    let keys = [
        "objectGUID",
        "distinguishedName",
        "msFVE-RecoveryGuid",
        "whenCreated",
    ];
    session.visit(
        &machine.dn,
        CLASS,
        &keys,
        LDAP_SCOPE_ONELEVEL,
        &|| Ok(()),
        |e| {
            if rows.len() == READ {
                more = true;
                return Ok(false);
            }
            let label = bitlocker::label(
                e.bytes("msFVE-RecoveryGuid")?
                    .as_ref()
                    .map(|b| b.as_slice()),
            );
            let created = super::super::card::changed(&e.get("whenCreated")?).map(|(iso, _)| iso);
            rows.push((created, owned(e, &machine)?.0, label));
            Ok(true)
        },
    )?;
    // La plus récente d’abord : c’est presque toujours celle que Windows demande.
    rows.sort_by(|a, b| b.cmp(a));
    more |= rows.len() > bitlocker::LIMIT;
    rows.truncate(bitlocker::LIMIT);
    Ok(json!({"more":more,"keys":rows.into_iter()
        .map(|(created, id, label)| json!({"id":id,"label":label,"created":created})).collect::<Vec<_>>()}))
}

/// Une seule clé, lue sur son objet exact et jamais dans une liste.
pub(in crate::directory) fn key(target: &str, id: &str) -> Result<Option<Zeroizing<String>>> {
    let (session, machine) = open(target)?;
    let mut found = None;
    let keys = ["objectGUID", "distinguishedName"];
    session.visit(
        &machine.dn,
        CLASS,
        &keys,
        LDAP_SCOPE_ONELEVEL,
        &|| Ok(()),
        |e| {
            let (guid, dn) = owned(e, &machine)?;
            if guid.eq_ignore_ascii_case(id) {
                found = Some(dn);
            }
            Ok(found.is_none())
        },
    )?;
    let dn = found.ok_or("Cette clé n’est plus sous ce poste. Relisez la liste.")?;
    let mut password = None;
    let keys = ["objectGUID", "distinguishedName", "msFVE-RecoveryPassword"];
    session.visit(&dn, CLASS, &keys, LDAP_SCOPE_BASE, &|| Ok(()), |e| {
        if !owned(e, &machine)?.0.eq_ignore_ascii_case(id) {
            return Err(INVALID.into());
        }
        password = e.text("msFVE-RecoveryPassword")?.filter(|s| !s.is_empty());
        Ok(true)
    })?;
    Ok(password)
}
