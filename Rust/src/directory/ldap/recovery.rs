//! Une fiche, une connexion signée, une seule requête de modification.
use super::super::{
    browse,
    recovery::{confirm, plan, Change, Expected},
    system, Data,
};
use super::{read, Session, INVALID};
use serde_json::json;
use std::ptr::null_mut;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Networking::Ldap::{
    ldap_modify_sW, LDAPModW, LDAPModW_0, LDAP_MOD_ADD, LDAP_MOD_DELETE,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn modify(session: &Session, id: &str, change: &Change) -> u32 {
    // MS-ADTS §3.1.1.3.1.2.4. Le GUID relu sur le DN validé évite de
    // modifier un autre objet qui reprendrait le même nom entre les appels.
    let (attribute, old, new) = match *change {
        Change::Enable { previous } => (
            "userAccountControl",
            previous.to_string(),
            (previous & !2).to_string(),
        ),
        Change::Unlock { previous } => ("lockoutTime", previous.to_string(), "0".into()),
    };
    modify_value(session, id, attribute, &old, &new)
}

pub(super) fn modify_value(
    session: &Session,
    id: &str,
    attribute: &str,
    old: &str,
    new: &str,
) -> u32 {
    let target = HSTRING::from(format!("<GUID={id}>").as_str());
    // RFC 4511 §4.6. Suppression de la valeur exacte puis ajout dans le
    // même Modify. Une valeur modifiée entre-temps doit faire échouer le
    // tout. Ne jamais utiliser de contrôle permissif ni de remplacement.
    let mut name = wide(attribute);
    let mut old = wide(old);
    let mut new = wide(new);
    let mut before = [PWSTR(old.as_mut_ptr()), PWSTR::null()];
    let mut after = [PWSTR(new.as_mut_ptr()), PWSTR::null()];
    let key = PWSTR(name.as_mut_ptr());
    let mut remove = LDAPModW {
        mod_op: LDAP_MOD_DELETE,
        mod_type: key,
        mod_vals: LDAPModW_0 {
            modv_strvals: before.as_mut_ptr(),
        },
    };
    let mut add = LDAPModW {
        mod_op: LDAP_MOD_ADD,
        mod_type: key,
        mod_vals: LDAPModW_0 {
            modv_strvals: after.as_mut_ptr(),
        },
    };
    // Une absence signifie ADD seul ou DELETE de la valeur connue.
    let mut operations: [*mut LDAPModW; 3] = match (old.len(), new.len()) {
        (1, 1) => return 16,
        (1, _) => [&mut add, null_mut(), null_mut()],
        (_, 1) => [&mut remove, null_mut(), null_mut()],
        _ => [&mut remove, &mut add, null_mut()],
    };
    // Les chaînes UTF-16 et les trois tableaux de pointeurs terminés par
    // un pointeur nul restent vivants pendant l'appel synchrone.
    unsafe { ldap_modify_sW(session.0, &target, operations.as_mut_ptr()) }
}

fn uncertain() -> Data {
    Ok(json!({
        "message":"Résultat indéterminé, état à vérifier. Relisez la fiche dans Active Directory avant toute nouvelle action.",
        "verified":false
    }))
}

pub(super) fn run(
    request: &browse::Request,
    expected: &Expected,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    if request.id.is_none() || !matches!(request.kind, browse::Kind::User | browse::Kind::Computer)
    {
        return Err(INVALID.into());
    }
    if stop() {
        return Err(browse::CANCELLED.into());
    }
    // Sérialiser aussi avec les déplacements et renommages WAPTEXT locaux.
    // Les droits délégués dans AD bornent les écritures en cas de déplacement
    // simultané par un autre outil.
    let _guard = system::lock("Move")?;
    let session = Session::open()?;
    let detail = read(&session, request, stop)?;
    let before = &detail["rows"][0];
    let id = before["id"].as_str().ok_or(INVALID)?;
    let change = plan(expected, before)?;
    if stop() {
        return Err(browse::CANCELLED.into());
    }
    match modify(&session, id, &change) {
        0 => (),
        16 | 20 | 32 => {
            return Err("Objet ou valeur modifiés. Relisez la fiche avant de confirmer.".into())
        }
        19 | 53 | 65 => return Err(
            "Le contrôleur de domaine a refusé la modification. Vérifiez la stratégie du compte."
                .into(),
        ),
        49 | 50 => return Err("Active Directory a refusé cette opération au compte actif.".into()),
        _ => return uncertain(),
    }
    // Une annulation tardive ne doit pas masquer le résultat. La seule
    // opération autorisée après écriture est la relecture du même DN.
    let Ok(detail) = read(&session, request, &|| false) else {
        return uncertain();
    };
    let after = &detail["rows"][0];
    if after["account"] != before["account"] || confirm(&change, after).is_err() {
        return uncertain();
    }
    let message = match change {
        Change::Enable { .. } => "Compte réactivé. Activation vérifiée dans Active Directory.",
        Change::Unlock { .. } => {
            "Compte déverrouillé. Déverrouillage vérifié dans Active Directory."
        }
    };
    Ok(json!({"message":message,"verified":true}))
}
