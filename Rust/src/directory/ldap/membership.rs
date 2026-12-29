//! WinLDAP. Deux lectures BASE et une comparaison du lien, sans télécharger
//! la liste des membres, y compris pour un groupe dépassant 1 500 membres.
use super::super::{
    browse,
    membership::{
        execute, ordinary_account, ordinary_group, ordinary_sid, ordinary_token, same_domain, Plan,
        State, Target, DENIED, INVALID, PROTECTED,
    },
    system, Data, Result,
};
use super::{Binary, Entry, Session, Values, EFFECTIVE};
use std::ptr::null_mut;
use windows::core::{w, HSTRING, PWSTR};
use windows::Win32::Networking::Ldap::*;

pub(super) const GUARDS: [&str; 4] = [
    "objectSid",
    "adminCount",
    "isCriticalSystemObject",
    "sIDHistory",
];
pub(super) const ACCOUNT_FILTER: &str = "(!(sIDHistory=*))(!(isDeleted=TRUE))(!(isCriticalSystemObject=TRUE))(!(adminCount=1))(!(msDS-AllowedToDelegateTo=*))";

pub(super) fn ordinary(entry: &Entry) -> Result<[u8; 28]> {
    let sid = entry.bytes("objectSid")?.ok_or(INVALID)?;
    ordinary_sid(
        &sid,
        &entry.get("adminCount")?,
        &entry.get("isCriticalSystemObject")?,
        entry.bytes("sIDHistory")?.is_some(),
    )
}

// Lecture ponctuelle uniquement. Refuser les attributs tronqués (;range),
// non renvoyés, vides ou malformés. Aucune valeur n’est transmise à la vue.
pub(super) fn check_token(entry: &Entry, sid: &[u8; 28], primary: u32) -> Result<()> {
    unsafe {
        let ptr = ldap_get_values_lenW(entry.0, entry.1, w!("tokenGroups"));
        if ptr.is_null() {
            return Err(INVALID.into());
        }
        let data = Binary(ptr);
        let count = ldap_count_values_len(data.0) as usize;
        if !(1..=4096).contains(&count) {
            return Err(INVALID.into());
        }
        let mut values = Vec::with_capacity(count);
        for i in 0..count {
            let item = (*data.0.add(i)).as_ref().ok_or(INVALID)?;
            if item.bv_val.is_null() || !(1..=256).contains(&item.bv_len) {
                return Err(INVALID.into());
            }
            values.push(std::slice::from_raw_parts(
                item.bv_val.0,
                item.bv_len as usize,
            ));
        }
        ordinary_token(sid, primary, values.into_iter())
    }
}

pub(super) fn delegated(entry: &Entry, attribute: &str) -> Result<bool> {
    let mut member = false;
    unsafe {
        let ptr = ldap_get_valuesW(entry.0, entry.1, &HSTRING::from(EFFECTIVE));
        if ptr.is_null() {
            return Ok(false);
        }
        let data = Values(ptr);
        let count = ldap_count_valuesW(Some(data.0.cast())) as usize;
        if !(1..=4096).contains(&count) {
            return Err(INVALID.into());
        }
        for i in 0..count {
            let value = *data.0.add(i);
            if value.is_null() || !(1..=256).contains(&value.len()) {
                return Err(INVALID.into());
            }
            let name = value.to_string().map_err(|_| INVALID)?;
            if !name.as_bytes()[0].is_ascii_alphabetic()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return Err(INVALID.into());
            }
            member |= name.eq_ignore_ascii_case(attribute);
        }
    }
    Ok(member)
}

pub(super) fn read<T>(
    session: &Session,
    target: &Target<'_>,
    check: &dyn Fn() -> Result<()>,
    extra: &[&str],
    scope: &str,
    mut process: impl FnMut(&Entry, [u8; 28]) -> Result<T>,
) -> Result<T> {
    let mut keys = vec![
        "distinguishedName",
        "objectGUID",
        "objectCategory",
        "name",
        "sAMAccountName",
    ];
    keys.extend(GUARDS);
    keys.extend_from_slice(extra);
    let filter = format!("(&{}{}{ACCOUNT_FILTER})", target.kind.filter(), scope);
    let mut result = None;
    session.visit(target.dn, &filter, &keys, LDAP_SCOPE_BASE, check, |entry| {
        let id = browse::guid(entry.guid()?);
        let name = entry.get("name")?;
        let dn = entry.dn()?;
        let account = entry.get("sAMAccountName")?;
        let received = Target {
            id: &id,
            kind: browse::category(&entry.get("objectCategory")?)?.0,
            name: &name,
            dn: &dn,
            account: &account,
        };
        if result.is_some() || received != *target {
            return Err(INVALID.into());
        }
        result = Some(process(entry, ordinary(entry)?)?);
        Ok(true)
    })?;
    result.ok_or_else(|| PROTECTED.into())
}

fn compare(
    session: &Session,
    object: &Target<'_>,
    group: &Target<'_>,
    check: &dyn Fn() -> Result<()>,
) -> Result<bool> {
    check()?;
    let code = unsafe {
        ldap_compare_sW(
            session.0,
            &HSTRING::from(group.dn),
            w!("member"),
            &HSTRING::from(object.dn),
        )
    };
    check()?;
    match LDAP_RETCODE(code as i32) {
        LDAP_COMPARE_TRUE => Ok(true),
        LDAP_COMPARE_FALSE => Ok(false),
        _ => Err(INVALID.into()),
    }
}

fn safe(error: String) -> String {
    match error.as_str() {
        browse::CANCELLED | PROTECTED | DENIED => error,
        _ => INVALID.to_owned(),
    }
}

// Ni ticket d’écriture ni autorisation de modifier le groupe. Une liste
// absente, tronquée ou filtrée sur les fiches ne sert jamais de preuve.
pub(in super::super) fn probe(
    object: &Target<'_>,
    group: &Target<'_>,
    stop: &dyn Fn() -> bool,
) -> Result<bool> {
    let check = || {
        if stop() {
            Err(browse::CANCELLED.to_owned())
        } else {
            Ok(())
        }
    };
    check()?;
    let session = Session::open().map_err(|_| "Connexion sécurisée à l’annuaire indisponible.")?;
    let sid = |target: &Target<'_>| {
        read(&session, target, &check, &[], "", |_, sid| Ok(sid)).map_err(safe)
    };
    same_domain(&sid(object)?, &sid(group)?)?;
    compare(&session, object, group, &check)
}

fn inspect(session: &Session, plan: &Plan<'_>, check: &dyn Fn() -> Result<()>) -> Result<State> {
    let (object, flags) = read(
        session,
        &plan.object,
        check,
        &["userAccountControl", "primaryGroupID", "tokenGroups"],
        "",
        |entry, sid| {
            let primary = entry.get("primaryGroupID")?;
            let flags = ordinary_account(
                plan.object.kind,
                &entry.get("userAccountControl")?,
                &primary,
            )?;
            check_token(entry, &sid, primary.parse().map_err(|_| INVALID)?)?;
            Ok((sid, flags))
        },
    )?;
    let (group, group_type) = read(
        session,
        &plan.group,
        check,
        &["groupType", "memberOf", EFFECTIVE],
        "(!(memberOf=*))",
        |entry, sid| {
            let flags = ordinary_group(
                &entry.get("groupType")?,
                entry.bytes("memberOf")?.is_some(),
                delegated(entry, "member")?,
            )?;
            Ok((sid, flags))
        },
    )?;
    let member = compare(session, &plan.object, &plan.group, check)?;
    Ok(State {
        object,
        group,
        flags,
        group_type,
        member,
    })
}

fn modify(session: &Session, plan: &Plan<'_>) -> u32 {
    // MS-ADTS §3.1.1.3.1.2.4. Les deux GUID sont ceux relus sur les DN
    // confirmés. Un changement de nom ne doit jamais rediriger la demande.
    let group = HSTRING::from(format!("<GUID={}>", plan.group.id).as_str());
    let mut name: Vec<_> = "member".encode_utf16().chain([0]).collect();
    let mut member: Vec<_> = format!("<GUID={}>", plan.object.id)
        .encode_utf16()
        .chain([0])
        .collect();
    let mut values = [PWSTR(member.as_mut_ptr()), PWSTR::null()];
    let mut change = LDAPModW {
        mod_op: if plan.add {
            LDAP_MOD_ADD
        } else {
            LDAP_MOD_DELETE
        },
        mod_type: PWSTR(name.as_mut_ptr()),
        mod_vals: LDAPModW_0 {
            modv_strvals: values.as_mut_ptr(),
        },
    };
    // Une seule valeur explicite, jamais DELETE sans valeur ni REPLACE.
    let mut operations: [*mut LDAPModW; 2] = [&mut change, null_mut()];
    unsafe { ldap_modify_sW(session.0, &group, operations.as_mut_ptr()) }
}

pub(in super::super) fn run(plan: &Plan<'_>, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let _guard = system::lock("Move")?;
    let session = Session::open().map_err(|_| "Connexion sécurisée à l’annuaire indisponible.")?;
    execute(
        plan.add,
        stop,
        |check| inspect(&session, plan, check).map_err(safe),
        || modify(&session, plan),
    )
}
