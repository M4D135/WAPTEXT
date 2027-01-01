//! Une fiche utilisateur, un seul Modify, aucune tentative d’authentification
//! avec les valeurs saisies. Seul l’état du compte est relu après l’accusé.
use super::super::{
    browse::{self, Kind},
    membership::ordinary_account,
    password_prompt::Passwords,
    system, Data, Result,
};
use super::{
    api::{
        ldap_modify_sW, LDAPModW, LDAPModW_0, HSTRING, LDAP_BERVAL, LDAP_MOD_ADD, LDAP_MOD_BVALUES,
        LDAP_MOD_DELETE, LDAP_MOD_REPLACE, LDAP_SCOPE_BASE, PSTR, PWSTR,
    },
    membership, Session, INVALID,
};
use serde_json::{json, Value};
use std::ptr::null_mut;
use zeroize::Zeroizing;

const STALE: &str = "Identité ou état du compte modifié. Relisez la fiche avant de confirmer.";
const PROTECTED: &str = "Compte protégé, de service ou non vérifiable. Aucun changement.";

struct State {
    id: String,
    sid: [u8; 28],
    flags: u32,
    stamp: u64,
}

fn read(session: &Session, object: &Value, check: &dyn Fn() -> Result<()>) -> Result<State> {
    let dn = object["dn"].as_str().ok_or(INVALID)?;
    let mut keys = vec![
        "distinguishedName",
        "objectGUID",
        "objectCategory",
        "name",
        "sAMAccountName",
        "userAccountControl",
        "pwdLastSet",
    ];
    keys.extend(membership::GUARDS);
    keys.extend(["tokenGroups", "primaryGroupID"]);
    // Attributs de service et de délégation testés côté serveur. Les valeurs
    // ne sont ni téléchargées ni ajoutées au compte rendu.
    let filter = format!(
        "(&{}{}(!(servicePrincipalName=*))(!(msDS-AllowedToActOnBehalfOfOtherIdentity=*))\
         (!(objectClass=msDS-ManagedServiceAccount))(!(objectClass=msDS-GroupManagedServiceAccount)))",
        Kind::User.filter(),
        membership::ACCOUNT_FILTER
    );
    let mut result = None;
    session.visit(dn, &filter, &keys, LDAP_SCOPE_BASE, check, |entry| {
        let id = browse::guid(entry.guid()?);
        if result.is_some()
            || browse::category(&entry.get("objectCategory")?)?.0 != Kind::User
            || object["id"] != id
            || object["name"] != entry.get("name")?
            || object["account"] != entry.get("sAMAccountName")?
            || entry.dn()? != dn
        {
            return Err(STALE.into());
        }
        let sid = membership::ordinary(entry)?;
        let primary = entry.get("primaryGroupID")?;
        if primary != "513" {
            return Err(PROTECTED.into());
        }
        let flags = entry.get("userAccountControl")?.parse::<u32>().map_err(|_| INVALID)?;
        // Un compte désactivé n’est admis que si la demande confirmée le disait.
        let known = object["flags"].as_u64().unwrap_or_default() as u32 & 2;
        ordinary_account(Kind::User, &(flags & !known).to_string(), &primary)?;
        if object["flags"].as_u64() != Some(u64::from(flags)) {
            return Err(STALE.into());
        }
        membership::check_token(entry, &sid, 513)?;
        let stamp = entry.get("pwdLastSet")?.parse::<u64>().map_err(|_| STALE)?;
        if stamp > i64::MAX as u64 {
            return Err(STALE.into());
        }
        result = Some(State {
            id,
            sid,
            flags,
            stamp,
        });
        Ok(true)
    })?;
    result.ok_or_else(|| PROTECTED.into())
}

// MS-ADTS §3.1.1.3.1.5.1. Guillemets UTF-16LE inclus, sans terminateur.
// La taille finale est réservée avant copie pour éviter une réallocation.
fn quoted(words: &[u16]) -> Zeroizing<Vec<u16>> {
    let mut value = Zeroizing::new(Vec::with_capacity(words.len() + 2));
    value.push(u16::from(b'"'));
    value.extend_from_slice(words);
    value.push(u16::from(b'"'));
    value
}

fn binary(value: &mut [u16]) -> LDAP_BERVAL {
    LDAP_BERVAL {
        bv_len: std::mem::size_of_val(value) as u32,
        bv_val: PSTR(value.as_mut_ptr().cast()),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn modify(session: &Session, id: &str, change: bool, secrets: &Passwords) -> u32 {
    // Utiliser exclusivement le GUID relu sur le DN validé, même si ce DN
    // est réattribué à un autre compte entre la lecture et la modification.
    let target = HSTRING::from(format!("<GUID={id}>").as_str());
    let mut key = wide("unicodePwd");
    let mut old = quoted(&secrets.old);
    let mut new = quoted(&secrets.new);
    let mut before = binary(&mut old);
    let mut after = binary(&mut new);
    let mut previous: [*mut LDAP_BERVAL; 2] = [&mut before, null_mut()];
    let mut replacement: [*mut LDAP_BERVAL; 2] = [&mut after, null_mut()];
    let mut remove = LDAPModW {
        mod_op: LDAP_MOD_DELETE | LDAP_MOD_BVALUES,
        mod_type: PWSTR(key.as_mut_ptr()),
        mod_vals: LDAPModW_0 {
            modv_bvals: previous.as_mut_ptr(),
        },
    };
    let mut set = LDAPModW {
        mod_op: LDAP_MOD_BVALUES
            | if change {
                LDAP_MOD_ADD
            } else {
                LDAP_MOD_REPLACE
            },
        mod_type: PWSTR(key.as_mut_ptr()),
        mod_vals: LDAPModW_0 {
            modv_bvals: replacement.as_mut_ptr(),
        },
    };
    let mut stamp = wide("pwdLastSet");
    let mut zero = wide("0");
    let mut values = [PWSTR(zero.as_mut_ptr()), PWSTR::null()];
    let mut expire = LDAPModW {
        mod_op: LDAP_MOD_REPLACE,
        mod_type: PWSTR(stamp.as_mut_ptr()),
        mod_vals: LDAPModW_0 {
            modv_strvals: values.as_mut_ptr(),
        },
    };
    // L’obligation de changement fait partie du même Modify atomique.
    let mut operations: [*mut LDAPModW; 3] = if change {
        [&mut remove, &mut set, null_mut()]
    } else if secrets.must_change {
        [&mut set, &mut expire, null_mut()]
    } else {
        [&mut set, null_mut(), null_mut()]
    };
    // Tous les tampons restent vivants jusqu’au retour synchrone de WinLDAP.
    crate::effects::sending();
    unsafe { ldap_modify_sW(session.0, &target, operations.as_mut_ptr()) }
}

fn outcome(
    status: u32,
    before: &State,
    change: bool,
    must_change: bool,
    reread: impl FnOnce() -> Result<State>,
) -> Data {
    match status {
        0 => (),
        16 | 20 | 32 => return Err(STALE.into()),
        19 | 53 | 65 => return Err(
            "L’annuaire a refusé la modification. Vérifiez la stratégie du compte et les conditions du changement."
                .into(),
        ),
        49 | 50 => return Err("Active Directory a refusé cette opération au compte actif.".into()),
        _ => return Ok(json!({
            "verified":false,
            "message":"Réponse de l’annuaire indéterminée, état à vérifier. Aucune nouvelle tentative automatique."
        })),
    }
    let verified = reread().is_ok_and(|after| {
        after.id == before.id
            && after.sid == before.sid
            && after.flags == before.flags
            && if must_change {
                after.stamp == 0
            } else {
                after.stamp > before.stamp
            }
    });
    let message = if !verified {
        "Modification acceptée par l’annuaire, état à vérifier. Relisez la fiche avant toute autre action."
    } else if must_change && before.stamp == 0 {
        "Réinitialisation acceptée. Changement obligatoire à la prochaine connexion confirmé. Cette obligation était déjà active, sans nouvelle date observable."
    } else if must_change {
        "Réinitialisation acceptée. Changement obligatoire à la prochaine connexion confirmé."
    } else if change {
        "Changement accepté. Nouvelle date du mot de passe vérifiée dans l’annuaire."
    } else {
        "Réinitialisation acceptée. Nouvelle date du mot de passe vérifiée dans l’annuaire."
    };
    Ok(json!({"verified":verified,"message":message}))
}

pub(in crate::directory) fn run(
    req: &Value,
    secrets: &Passwords,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    crate::directory::password::question(req)?;
    let change = match req["operation"].as_str() {
        Some("passwordChange") => true,
        Some("passwordReset") => false,
        _ => return Err(INVALID.into()),
    };
    if secrets.old.is_empty() == change
        || secrets.new.is_empty()
        || (change && secrets.must_change)
        || [&secrets.old, &secrets.new]
            .iter()
            .any(|v| v.len() > 256 || v.contains(&0))
    {
        return Err("Saisie Windows incomplète ou incohérente. Aucun changement.".into());
    }
    let check = || -> Result<()> {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        Ok(())
    };
    check()?;
    let _guard = system::lock("Move")?;
    let session = Session::open()?;
    let object = &req["object"];
    let before = read(&session, object, &check)?;
    if object["pwdStamp"] != before.stamp.to_string() {
        return Err(STALE.into());
    }
    if secrets.must_change && before.flags & 0x0001_0000 != 0 {
        return Err("Le mot de passe de ce compte n’expire jamais. Impossible d’imposer son changement à la prochaine connexion. Aucun changement.".into());
    }
    check()?;
    let status = modify(&session, &before.id, change, secrets);
    // Aucune relance. En cas d’accusé positif, terminer la relecture même
    // si une annulation a été demandée entre-temps.
    outcome(status, &before, change, secrets.must_change, || {
        read(&session, object, &|| Ok(()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(stamp: u64) -> State {
        State {
            id: "fixture".into(),
            sid: [0; 28],
            flags: 512,
            stamp,
        }
    }

    #[test]
    fn rejection_or_missing_ack_does_not_reread() {
        let unexpected = || -> Result<State> { panic!("relecture inattendue") };
        assert!(outcome(50, &state(8), false, true, unexpected).is_err());
        let lost = outcome(85, &state(8), true, false, unexpected).unwrap();
        assert_eq!(lost["verified"], false);
    }

    #[test]
    fn acknowledgement_requires_the_expected_account_and_state() {
        let verified = |old, force, current| {
            outcome(0, &state(old), false, force, || current).unwrap()["verified"] == true
        };
        assert!(verified(8, false, Ok(state(9))));
        assert!(!verified(8, false, Ok(state(8))));
        assert!(!verified(8, false, Ok(state(7))));
        assert!(!verified(8, true, Ok(state(9))));
        assert!(verified(8, true, Ok(state(0))));
        assert!(verified(0, true, Ok(state(0))));
        assert!(!verified(8, true, Err(INVALID.into())));
        let mut other = state(9);
        other.sid[0] = 1;
        assert!(!verified(8, false, Ok(other)));
    }
}
