//! Un groupe vide dans une OU validée. Chaque écriture repart du plan
//! confirmé, sous le verrou des opérations AD, sur une seule connexion.
use super::super::{active, browse, group_lifecycle::Plan, system, Data, Result};
use super::{membership, Entry, Session, Values, INVALID};
use serde_json::json;
use std::ptr::{null, null_mut};
use windows::core::{w, HSTRING, PSTR, PWSTR};
use windows::Win32::Networking::Ldap::*;

const STALE: &str = "Le groupe, son unité ou le contrôleur a changé. Reprenez la vérification.";
const UNSAFE: &str =
    "Groupe protégé, lié à un autre objet, non vide ou impossible à contrôler. Aucune suppression.";
const DENIED: &str = "Droit de créer un groupe non confirmé dans cette unité.";
const COLLISION: &str =
    "Nom déjà présent dans cette unité ou identifiant déjà utilisé dans le périmètre.";
type Check<'a> = dyn Fn() -> Result<()> + 'a;

pub(super) fn cancelled(stop: &dyn Fn() -> bool) -> Result<()> {
    if stop() {
        Err(browse::CANCELLED.into())
    } else {
        Ok(())
    }
}

pub(super) fn one<T>(
    session: &Session,
    dn: &str,
    filter: &str,
    keys: &[&str],
    check: &Check,
    process: impl Fn(&Entry) -> Result<T>,
) -> Result<T> {
    let mut found = None;
    session.visit(dn, filter, keys, LDAP_SCOPE_BASE, check, |entry| {
        if found.is_some() {
            return Err(INVALID.into());
        }
        found = Some(process(entry)?);
        Ok(true)
    })?;
    found.ok_or_else(|| STALE.into())
}

pub(super) fn exists(
    session: &Session,
    base: &str,
    filter: &str,
    scope: u32,
    check: &Check,
) -> Result<bool> {
    let mut seen = false;
    session.visit(base, filter, &["1.1"], scope, check, |_| {
        seen = true;
        Ok(false)
    })?;
    Ok(seen)
}

pub(super) fn can_create(entry: &Entry, class: &str) -> Result<bool> {
    unsafe {
        let ptr = ldap_get_valuesW(entry.0, entry.1, w!("allowedChildClassesEffective"));
        if ptr.is_null() {
            return Ok(false);
        }
        let values = Values(ptr);
        let count = ldap_count_valuesW(Some(values.0.cast())) as usize;
        if !(1..=4096).contains(&count) {
            return Err(INVALID.into());
        }
        let mut allowed = false;
        for i in 0..count {
            let item = *values.0.add(i);
            if item.is_null() || !(1..=256).contains(&item.len()) {
                return Err(INVALID.into());
            }
            allowed |= item
                .to_string()
                .map_err(|_| INVALID)?
                .eq_ignore_ascii_case(class);
        }
        Ok(allowed)
    }
}

fn parent(session: &Session, plan: &Plan, create: bool, check: &Check) -> Result<String> {
    let mut keys = vec!["distinguishedName", "objectGUID"];
    if create {
        keys.push("allowedChildClassesEffective");
    }
    one(
        session,
        &plan.parent,
        "(objectClass=organizationalUnit)",
        &keys,
        check,
        |entry| {
            let id = browse::guid(entry.guid()?);
            if !entry.dn()?.eq_ignore_ascii_case(&plan.parent)
                || (!plan.parent_id.is_empty() && id != plan.parent_id)
            {
                return Err(STALE.into());
            }
            if create && !can_create(entry, "group")? {
                return Err(DENIED.into());
            }
            Ok(id)
        },
    )
}

// L’échappement d’un DN n’est pas celui d’une valeur de filtre LDAP.
pub(super) fn literal(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '(' => out.push_str(r"\28"),
            ')' => out.push_str(r"\29"),
            '*' => out.push_str(r"\2a"),
            '\\' => out.push_str(r"\5c"),
            '\0' => out.push_str(r"\00"),
            _ => out.push(c),
        }
    }
    out
}

fn available(session: &Session, plan: &Plan, check: &Check) -> Result<()> {
    if exists(
        session,
        &active().scope,
        &format!("(sAMAccountName={})", literal(&plan.account)),
        LDAP_SCOPE_SUBTREE,
        check,
    )? || exists(
        session,
        &plan.parent,
        &format!("(name={})", literal(&plan.name)),
        LDAP_SCOPE_ONELEVEL,
        check,
    )? {
        return Err(COLLISION.into());
    }
    Ok(())
}

// Les USN sont locaux à une instance de réplication. Une restauration
// ou un changement de contrôleur invalide la confirmation précédente.
pub(super) fn invocation(session: &Session, check: &Check) -> Result<String> {
    let service = one(
        session,
        "",
        "(objectClass=*)",
        &[
            "dsServiceName",
            "defaultNamingContext",
            "configurationNamingContext",
        ],
        check,
        |e| {
            let service = e.get("dsServiceName")?;
            let config = e.get("configurationNamingContext")?;
            if !e
                .get("defaultNamingContext")?
                .eq_ignore_ascii_case(&active().root)
                || config.is_empty()
                || service.len() > 4096
                || service.chars().any(char::is_control)
                || !super::super::beneath(&service, &config)
            {
                return Err(STALE.into());
            }
            Ok(service)
        },
    )?;
    one(
        session,
        &service,
        "(objectClass=nTDSDSA)",
        &["invocationId"],
        check,
        |entry| {
            let bytes = entry.bytes("invocationId")?.ok_or(INVALID)?;
            let value: [u8; 16] = bytes.as_slice().try_into().map_err(|_| INVALID)?;
            if value == [0; 16] {
                return Err(INVALID.into());
            }
            Ok(browse::guid(value))
        },
    )
}

// MS-DTYP §2.4.6. Filtre conservateur sur la DACL auto-relative renvoyée
// par AD, jamais une attribution de droit. Un refus de suppression ou une
// ACL illisible bloque l’action. Seul le serveur décide des droits effectifs.
fn deletion_allowed(sd: &[u8], child: bool) -> Option<bool> {
    fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
        Some(u16::from_le_bytes(
            data.get(offset..offset + 2)?.try_into().ok()?,
        ))
    }
    fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            data.get(offset..offset + 4)?.try_into().ok()?,
        ))
    }
    if sd.first() != Some(&1) || u16_at(sd, 2)? & 0x8004 != 0x8004 {
        return None;
    }
    let offset = u32_at(sd, 16)? as usize;
    if offset < 20 || offset % 4 != 0 {
        return None;
    }
    let acl = sd.get(offset..)?;
    let count = u16_at(acl, 4)?;
    if !matches!(acl.first(), Some(2 | 4)) || count == 0 {
        return None;
    }
    let mut entries = acl.get(8..usize::from(u16_at(acl, 2)?))?;
    for _ in 0..count {
        let size = usize::from(u16_at(entries, 2)?);
        if size < 16 || size % 4 != 0 {
            return None;
        }
        let ace = entries.get(..size)?;
        let mask = u32_at(ace, 4)?;
        // Une ACE d’objet peut précéder le SID d’un ou deux GUID.
        let sid_start = if matches!(ace[0], 5 | 6 | 11 | 12) {
            let flags = u32_at(ace, 8)?;
            if flags > 3 || acl[0] != 4 {
                return None;
            }
            12 + 16 * flags.count_ones() as usize
        } else {
            8
        };
        let sid = ace.get(sid_start..)?;
        let count = usize::from(*sid.get(1)?);
        if sid[0] != 1 || count > 15 || sid.len() < 8 + 4 * count {
            return None;
        }
        match ace[0] {
            0 | 5 | 9 | 11 => (), // autorisation simple, objet ou rappel
            1 | 6 | 10 | 12 => {
                // DELETE, DELETE_TREE, GENERIC_ALL ou interdiction de lire
                // des propriétés. Ne pas déduire une absence d’un attribut caché.
                // Sur le parent, contrôler DELETE_CHILD. Un refus de
                // supprimer le parent lui-même concerne une autre cible.
                let deletion = if child { 0x2 } else { 0x10000 | 0x40 };
                if ace[1] & 8 == 0 && mask & (deletion | 0x1000_0000 | 0x10 | 0x8000_0000) != 0 {
                    return Some(false);
                }
            }
            _ => return None,
        }
        entries = entries.get(size..)?;
    }
    Some(true)
}

pub(super) fn protection(
    session: &Session,
    dn: &str,
    id: &str,
    kind: browse::Kind,
    check: &Check,
) -> Result<()> {
    check_acl(session, dn, id, kind, false, check)
}

pub(super) fn parent_protection(
    session: &Session,
    dn: &str,
    id: &str,
    check: &Check,
) -> Result<()> {
    check_acl(session, dn, id, browse::Kind::Branch, true, check)
}

fn check_acl(
    session: &Session,
    dn: &str,
    id: &str,
    kind: browse::Kind,
    child: bool,
    check: &Check,
) -> Result<()> {
    // SD_FLAGS critique, DACL_SECURITY_INFORMATION uniquement. Aucun
    // droit de lecture de la SACL ni droit d’écriture des ACL requis.
    check()?;
    let mut ber = [0x30u8, 3, 2, 1, 4];
    let flag = LDAPControlW {
        ldctl_oid: PWSTR(LDAP_SERVER_SD_FLAGS_OID_W.0.cast_mut()),
        ldctl_iscritical: true,
        ldctl_value: LDAP_BERVAL {
            bv_len: ber.len() as u32,
            bv_val: PSTR(ber.as_mut_ptr()),
        },
    };
    let controls = [&flag as *const _, null()];
    let attrs = [
        w!("objectGUID").as_ptr(),
        w!("nTSecurityDescriptor").as_ptr(),
        null(),
    ];
    let mut timeout = LDAP_TIMEVAL {
        tv_sec: 15,
        tv_usec: 0,
    };
    let mut result = null_mut();
    unsafe {
        let code = ldap_search_ext_sW(
            session.0,
            &HSTRING::from(dn),
            LDAP_SCOPE_BASE,
            &HSTRING::from(kind.filter()),
            attrs.as_ptr(),
            0,
            Some(controls.as_ptr()),
            None,
            &mut timeout,
            1,
            &mut result,
        );
        if result.is_null() {
            return Err(UNSAFE.into());
        }
        let allowed = (|| -> Result<bool> {
            if code != 0 || ldap_count_entries(session.0, result) != 1 {
                return Err(UNSAFE.into());
            }
            let raw = ldap_first_entry(session.0, result);
            if raw.is_null() {
                return Err(UNSAFE.into());
            }
            let e = Entry(session.0, raw);
            if browse::guid(e.guid()?) != id {
                return Err(STALE.into());
            }
            let sd = e.bytes("nTSecurityDescriptor")?.ok_or(UNSAFE)?;
            Ok(deletion_allowed(&sd, child) == Some(true))
        })();
        ldap_msgfree(result);
        if !allowed? {
            return Err(UNSAFE.into());
        }
    }
    Ok(())
}

struct Group {
    id: String,
    rid: u32,
    stamp: String,
    group_type: i32,
    description: String,
}

fn empty_group(session: &Session, plan: &Plan, check: &Check) -> Result<Group> {
    let mut keys = vec![
        "objectGUID",
        "distinguishedName",
        "name",
        "sAMAccountName",
        "groupType",
        "description",
        "uSNChanged",
        "systemFlags",
        "member",
        "memberOf",
    ];
    keys.extend(membership::GUARDS);
    let filter=format!("(&(objectCategory=group){}(!(member=*))(!(memberOf=*))(!(msDS-AllowedToActOnBehalfOfOtherIdentity=*)))",membership::ACCOUNT_FILTER);
    one(session, &plan.dn, &filter, &keys, check, |entry| {
        let id = browse::guid(entry.guid()?);
        if (!plan.create && id != plan.id)
            || !entry.dn()?.eq_ignore_ascii_case(&plan.dn)
            || entry.get("name")? != plan.name
            || entry.get("sAMAccountName")? != plan.account
        {
            return Err(STALE.into());
        }
        let sid = membership::ordinary(entry)?;
        if !plan.create {
            // FLAG_DISALLOW_DELETE est le bit de poids fort de systemFlags.
            let flags = entry.get("systemFlags")?;
            if !flags.is_empty() && flags.parse::<i32>().map_err(|_| UNSAFE)? < 0 {
                return Err(UNSAFE.into());
            }
        }
        let rid = u32::from_le_bytes(sid[24..].try_into().map_err(|_| INVALID)?);
        let group_type = entry
            .get("groupType")?
            .parse::<i32>()
            .map_err(|_| INVALID)?;
        if !matches!(group_type as u32 & 0x7fff_ffff, 2 | 4 | 8)
            || entry.bytes("member")?.is_some()
            || entry.bytes("memberOf")?.is_some()
        {
            return Err(UNSAFE.into());
        }
        let usn = entry
            .get("uSNChanged")?
            .parse::<u64>()
            .map_err(|_| INVALID)?;
        if usn == 0 {
            return Err(INVALID.into());
        }
        let description = entry.get("description")?;
        if (plan.create || !plan.stamp.is_empty())
            && (plan.group_type != group_type || plan.description != description)
        {
            return Err(STALE.into());
        }
        Ok(Group {
            id,
            rid,
            stamp: usn.to_string(),
            group_type,
            description,
        })
    })
    .map_err(|e| {
        if e == browse::CANCELLED {
            e
        } else {
            UNSAFE.into()
        }
    })
}

fn preflight(session: &Session, plan: &Plan, check: &Check) -> Data {
    if plan.create {
        available(session, plan, check)?;
        let parent_id = parent(session, plan, true, check)?;
        return Ok(
            json!({"parentId":parent_id,"id":"","stamp":"","groupType":plan.group_type,"description":plan.description}),
        );
    }
    let instance = invocation(session, check)?;
    let parent_id = parent(session, plan, false, check)?;
    let before = empty_group(session, plan, check)?;
    protection(session, &plan.dn, &plan.id, browse::Kind::Group, check)?;
    // Le groupe principal n’apparaît pas dans member ou memberOf.
    if exists(
        session,
        &active().scope,
        &format!("(primaryGroupID={})", before.rid),
        LDAP_SCOPE_SUBTREE,
        check,
    )? {
        return Err(UNSAFE.into());
    }
    let current = empty_group(session, plan, check)?;
    let stamp = format!("{instance}:{}", current.stamp);
    if before.stamp != current.stamp
        || before.rid != current.rid
        || (!plan.stamp.is_empty() && plan.stamp != stamp)
    {
        return Err(STALE.into());
    }
    Ok(
        json!({"parentId":parent_id,"id":current.id,"stamp":stamp,"groupType":current.group_type,"description":current.description}),
    )
}

pub(in crate::directory) fn inspect(plan: &Plan, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    cancelled(stop)?;
    let session = Session::open()?;
    preflight(&session, plan, &|| cancelled(stop))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

// Chaque attribut est mono-valué. Les chaînes et tableaux de pointeurs
// restent en vie jusqu’au retour de l’appel synchrone.
fn add(session: &Session, plan: &Plan) -> u32 {
    let kind = plan.group_type.to_string();
    let mut fields = vec![
        ("objectClass", "group"),
        ("cn", plan.name.as_str()),
        ("sAMAccountName", plan.account.as_str()),
        ("groupType", kind.as_str()),
    ];
    if !plan.description.is_empty() {
        fields.push(("description", plan.description.as_str()));
    }
    add_fields(session, &plan.dn, &fields)
}

pub(super) fn add_fields(session: &Session, dn: &str, fields: &[(&str, &str)]) -> u32 {
    let mut words: Vec<_> = fields
        .iter()
        .map(|(key, value)| (wide(key), wide(value)))
        .collect();
    let mut values: Vec<_> = words
        .iter_mut()
        .map(|(_, value)| [PWSTR(value.as_mut_ptr()), PWSTR::null()])
        .collect();
    let mut attributes: Vec<_> = words
        .iter_mut()
        .zip(values.iter_mut())
        .map(|((key, _), v)| LDAPModW {
            mod_op: LDAP_MOD_ADD,
            mod_type: PWSTR(key.as_mut_ptr()),
            mod_vals: LDAPModW_0 {
                modv_strvals: v.as_mut_ptr(),
            },
        })
        .collect();
    let mut pointers: Vec<*mut LDAPModW> = attributes
        .iter_mut()
        .map(|a| a as *mut _)
        .chain([null_mut()])
        .collect();
    unsafe { ldap_add_sW(session.0, &HSTRING::from(dn), pointers.as_mut_ptr()) }
}

fn absent(session: &Session, plan: &Plan) -> Result<bool> {
    let identity = browse::Request::parse(
        &json!({"action":"DirectoryBrowse","op":"identity","id":plan.id,"kind":"group"}),
    )?;
    let check = || Ok(());
    Ok(!exists(
        session,
        &identity.base,
        &identity.filter(),
        LDAP_SCOPE_SUBTREE,
        &check,
    )? && !exists(
        session,
        &plan.parent,
        &format!("(name={})", literal(&plan.name)),
        LDAP_SCOPE_ONELEVEL,
        &check,
    )?)
}

// Au-delà de la demande d’écriture, seule une réponse explicite de refus
// permet de conclure à l’absence de modification. Aucun deuxième envoi.
fn outcome(create: bool, status: u32, verify: impl FnOnce() -> Result<String>) -> Data {
    match status {
        0=>(),
        68=>return Err(COLLISION.into()),
        32=>return Err(STALE.into()),
        49|50=>return Err("Active Directory a refusé cette opération au compte actif.".into()),
        16|17|19|20|21|34|53|64|65|66|67|69=>return Err("Active Directory a refusé l’opération. Vérifiez le nom, les liens, les protections et les règles du domaine.".into()),
        _=>return Ok(json!({"verified":false,"message":"Réponse indéterminée. Contrôlez le groupe avant toute autre intervention."})),
    }
    let Ok(id) = verify() else {
        return Ok(
            json!({"verified":false,"message":"Opération acceptée par l’annuaire, relecture non concluante. Vérifiez le groupe sans relancer la commande."}),
        );
    };
    let message = if create {
        "Création vérifiée. Le groupe est vide et son identité a été relue."
    } else {
        "Suppression vérifiée. Le groupe n’est plus visible dans le périmètre géré."
    };
    Ok(json!({"verified":true,"message":message,"id":id}))
}

pub(in crate::directory) fn run(plan: &Plan, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    cancelled(stop)?;
    if plan.parent_id.is_empty() || (!plan.create && (plan.stamp.is_empty() || plan.id.is_empty()))
    {
        return Err(STALE.into());
    }
    let _guard = system::lock("Move")?;
    let session = Session::open()?;
    preflight(&session, plan, &|| cancelled(stop))?;
    cancelled(stop)?;
    let status = if plan.create {
        add(&session, plan)
    } else {
        // Suppression de feuille par le seul GUID confirmé. Aucun contrôle
        // d’effacement d’arborescence et aucune modification préalable de l’ACL.
        let target = HSTRING::from(format!("<GUID={}>", plan.id).as_str());
        unsafe { ldap_delete_sW(session.0, &target) }
    };
    outcome(plan.create, status, || {
        parent(&session, plan, false, &|| Ok(()))?;
        if plan.create {
            return Ok(empty_group(&session, plan, &|| Ok(()))?.id);
        }
        if !absent(&session, plan)? {
            return Err(STALE.into());
        }
        Ok(plan.id.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped_filter_values_are_literal() {
        assert_eq!(literal("abc(*)\\\0"), r"abc\28\2a\29\5c\00");
    }
    #[test]
    fn unreadable_or_denying_dacls_never_allow_deletion() {
        // DACL à une ACE de 20 octets, SID S-1-1-0.
        let mut sd = [0u8; 48];
        sd[0] = 1;
        sd[2..4].copy_from_slice(&0x8004u16.to_le_bytes());
        sd[16] = 20;
        sd[20] = 4;
        sd[22] = 28;
        sd[24] = 1;
        sd[30] = 20;
        sd[32..36].copy_from_slice(&0x10040u32.to_le_bytes());
        sd[36] = 1;
        sd[37] = 1;
        sd[43] = 1;
        assert_eq!(deletion_allowed(&sd, false), Some(true));
        for n in 0..sd.len() {
            assert_eq!(deletion_allowed(&sd[..n], false), None);
        }
        sd[28] = 1;
        assert_eq!(deletion_allowed(&sd, false), Some(false));
        assert_eq!(deletion_allowed(&sd, true), Some(true));
        sd[32..36].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(deletion_allowed(&sd, true), Some(false));
        sd[37] = 2;
        assert_eq!(deletion_allowed(&sd, false), None);
        sd[37] = 1;
        sd[30] = 0;
        assert_eq!(deletion_allowed(&sd, false), None);
    }
    #[test]
    fn write_outcome_requires_confirmation_and_never_retries() {
        for create in [true, false] {
            for status in [19, 32, 50, 53, 66, 68] {
                assert!(outcome(create, status, || panic!()).is_err());
            }
            assert_eq!(outcome(create, 81, || panic!()).unwrap()["verified"], false);
            assert_eq!(
                outcome(create, 0, || Err(STALE.into())).unwrap()["verified"],
                false
            );
            assert_eq!(
                outcome(create, 0, || Ok("contrôlé".into())).unwrap()["verified"],
                true
            );
        }
    }
}
