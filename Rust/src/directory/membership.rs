//! Une action native ne porte que sur un lien direct entre deux fiches.
//! Les identités et l’état sont relus sur le même contrôleur avant et après.
#![cfg_attr(not(any(windows, test)), allow(dead_code))]

use super::{active, beneath, browse, json, permitted, Data, Directory, Result, Value};
use browse::Kind;

pub(super) const INVALID: &str =
    "Identité, périmètre ou état non confirmé. Relisez le compte et le groupe dans l’annuaire.";
pub(super) const PROTECTED: &str =
    "Compte ou groupe protégé, privilégié, imbriqué ou non vérifiable. Aucun changement.";
pub(crate) const DENIED: &str =
    "L’annuaire ne confirme pas la délégation pour modifier les membres de ce groupe.";

pub(super) const HIDDEN: &str =
    "Liste des membres non accessible au compte connecté. Le lien ne peut pas être vérifié. Aucun changement.";
pub(super) const PARENTS: &str =
    "Groupes parents non accessibles au compte connecté. Une imbrication peut exister. Aucun changement.";

#[derive(Debug, PartialEq)]
pub(super) struct Target<'a> {
    pub(super) id: &'a str,
    pub(super) kind: Kind,
    pub(super) dn: &'a str,
    pub(super) name: &'a str,
    pub(super) account: &'a str,
}

pub(super) struct Plan<'a> {
    pub(super) object: Target<'a>,
    pub(super) group: Target<'a>,
    pub(super) add: bool,
    /// Compte désactivé, annoncé comme tel dans la confirmation.
    pub(super) disabled: bool,
}

pub(super) fn reserved_group(name: &str, account: &str) -> bool {
    [
        "DnsAdmins",
        "Exchange Trusted Subsystem",
        "Exchange Windows Permissions",
        "Organization Management",
        "Enterprise Key Admins",
        "Key Admins",
    ]
    .iter()
    .any(|reserved| name.eq_ignore_ascii_case(reserved) || account.eq_ignore_ascii_case(reserved))
}

pub(super) fn target(v: &Value) -> Result<Target<'_>> {
    let request = browse::Request::parse(&json!({
        "action":"DirectoryBrowse","op":"detail","kind":v["kind"],"dn":v["dn"],"id":v["id"]
    }))?;
    let text = |key: &str| {
        v[key]
            .as_str()
            .filter(|s| {
                !s.trim().is_empty()
                    && (key == "dn" || s.len() <= 512)
                    && !s.chars().any(|c| {
                        c.is_control()
                            || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                    })
            })
            .ok_or(INVALID)
    };
    if v.as_object().map(|o| o.len()) != Some(5)
        || request.kind == Kind::Computer && !beneath(&request.base, &active().parent)
    {
        return Err(INVALID.into());
    }
    let target = Target {
        id: text("id")?,
        kind: request.kind,
        dn: text("dn")?,
        name: text("name")?,
        account: text("account")?,
    };
    if (target.kind == Kind::Computer) != target.account.ends_with('$')
        || target.kind == Kind::Group && reserved_group(target.name, target.account)
    {
        return Err(PROTECTED.into());
    }
    Ok(target)
}

fn pair(req: &Value) -> Result<(Target<'_>, Target<'_>)> {
    let object = target(&req["object"])?;
    let group = target(&req["group"])?;
    permitted(object.kind == Kind::Computer)?;
    if !matches!(object.kind, Kind::User | Kind::Computer)
        || group.kind != Kind::Group
        || object.id.eq_ignore_ascii_case(group.id)
        || object.dn.eq_ignore_ascii_case(group.dn)
        || object.account.eq_ignore_ascii_case(group.account)
    {
        return Err(INVALID.into());
    }
    Ok((object, group))
}

fn probe(req: &Value) -> Result<(Target<'_>, Target<'_>)> {
    if req["action"] != "DirectoryMembershipCheck" || req.as_object().map(|o| o.len()) != Some(3) {
        return Err(INVALID.into());
    }
    pair(req)
}

fn prepare(req: &Value) -> Result<Plan<'_>> {
    let disabled = req["disabled"] == true && req["object"]["kind"] == "user";
    if req["action"] != "DirectoryMembership"
        || req.as_object().map(|o| o.len()) != Some(4 + usize::from(disabled))
    {
        return Err(INVALID.into());
    }
    let add = match req["operation"].as_str() {
        Some("groupAdd") => true,
        Some("groupRemove") => false,
        _ => return Err(INVALID.into()),
    };
    let (object, group) = pair(req)?;
    Ok(Plan { object, group, add, disabled })
}

pub(crate) fn question(req: &Value) -> Result<String> {
    let Plan { object, group, add, disabled } = prepare(req)?;
    let (verb, link, effect) = if add {
        ("Ajouter", "au", "accorder des accès")
    } else {
        ("Retirer", "du", "retirer des accès")
    };
    let kind = if object.kind == Kind::User {
        "l’utilisateur"
    } else {
        "le poste"
    };
    let state = if disabled { " Le compte est désactivé et le restera." } else { "" };
    Ok(format!(
        "{verb} {kind} « {} » ({}) {link} groupe « {} » ({}) ?\n\nCompte\n{}\nGroupe\n{}\n\nSeule cette appartenance directe sera modifiée. Ce changement peut {effect} au compte.{state} Les autres membres et les autorisations du groupe restent inchangés.",
        object.name, object.account, group.name, group.account, object.dn, group.dn
    ))
}

// S-1-5-21-D1-D2-D3-RID. Les RID réservés restent exclus après renommage.
fn domain_rid(sid: &[u8]) -> Option<u32> {
    if sid.len() != 28 || sid[..12] != [1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0] {
        return None;
    }
    Some(u32::from_le_bytes(sid[24..].try_into().ok()?))
}

pub(super) fn ordinary_sid(
    sid: &[u8],
    admin: &str,
    critical: &str,
    history: bool,
) -> Result<[u8; 28]> {
    if !matches!(admin, "" | "0")
        || !(critical.is_empty() || critical.eq_ignore_ascii_case("FALSE"))
        || history
        || domain_rid(sid).is_none_or(|rid| rid < 1000)
    {
        return Err(PROTECTED.into());
    }
    sid.try_into().map_err(|_| PROTECTED.into())
}

// Une modification récente d’un groupe protégé peut précéder la mise à
// jour d’adminCount. Exclure aussi les SID réservés du jeton, hors groupes
// principaux ordinaires et groupe Utilisateurs intégré.
pub(super) fn ordinary_token<'a>(
    account: &[u8; 28],
    primary: u32,
    groups: impl Iterator<Item = &'a [u8]>,
) -> Result<()> {
    let mut found = false;
    for sid in groups {
        if sid == [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 33, 2, 0, 0] {
            continue;
        }
        let rid = domain_rid(sid).ok_or(PROTECTED)?;
        if sid[..24] != account[..24] || (rid < 1000 && rid != primary) {
            return Err(PROTECTED.into());
        }
        found |= rid == primary;
    }
    if !found {
        return Err(PROTECTED.into());
    }
    Ok(())
}

pub(super) fn ordinary_account(kind: Kind, flags: &str, primary: &str) -> Result<u32> {
    let flags = flags.parse::<u32>().map_err(|_| INVALID)?;
    // Compte actif ordinaire. Exclure DC, RODC, trusts et délégation Kerberos.
    let expected = match (kind, primary) {
        (Kind::User, "513") => 0x0200,
        (Kind::Computer, "515") => 0x1000,
        _ => return Err(PROTECTED.into()),
    };
    if flags & (0x3b00 | 2 | 0x0008_0000 | 0x0100_0000 | 0x0400_0000) != expected {
        return Err(PROTECTED.into());
    }
    Ok(flags)
}

pub(super) fn ordinary_group(group_type: &str, parent: bool, delegated: bool) -> Result<u32> {
    let flags = group_type.parse::<i32>().map_err(|_| INVALID)? as u32;
    // Portée globale, locale au domaine ou universelle, avec ou sans le
    // bit de sécurité. Exclure les alias intégrés et les groupes applicatifs.
    if !matches!(flags & 0x7fff_ffff, 2 | 4 | 8) || parent {
        return Err(PROTECTED.into());
    }
    if !delegated {
        return Err(DENIED.into());
    }
    Ok(flags)
}

#[derive(PartialEq)]
pub(super) struct State {
    pub(super) object: [u8; 28],
    pub(super) group: [u8; 28],
    pub(super) flags: u32,
    pub(super) group_type: u32,
    pub(super) member: bool,
}

pub(super) fn same_domain(object: &[u8; 28], group: &[u8; 28]) -> Result<()> {
    if object[..24] != group[..24] || object == group {
        return Err(PROTECTED.into());
    }
    Ok(())
}

pub(super) fn execute(
    add: bool,
    stop: &dyn Fn() -> bool,
    mut inspect: impl FnMut(&dyn Fn() -> Result<()>) -> Result<State>,
    modify: impl FnOnce() -> u32,
) -> Data {
    let check = || {
        if stop() {
            Err(browse::CANCELLED.to_owned())
        } else {
            Ok(())
        }
    };
    check()?;
    let mut before = inspect(&check)?;
    same_domain(&before.object, &before.group)?;
    if before.member == add {
        return Err(if add {
            "Ce compte est déjà membre direct du groupe."
        } else {
            "Ce compte n’est pas membre direct du groupe."
        }
        .into());
    }
    check()?;
    // Après l’envoi, ne plus annuler la vérification, ne jamais rejouer.
    let uncertain = || {
        Ok(json!({"verified":false,
        "message":"Résultat à contrôler. Relisez les deux fiches avant toute autre intervention."}))
    };
    match modify() {
        0 => (),
        // 68 : le lien demandé vient d’être ajouté par ailleurs.
        16 | 20 | 32 | 68 => return Err(INVALID.into()),
        19 | 49 | 50 | 53 | 65 => {
            return Err("Active Directory a refusé la modification du groupe.".into())
        }
        _ => return uncertain(),
    }
    before.member = add;
    if !inspect(&|| Ok(())).is_ok_and(|after| after == before) {
        return uncertain();
    }
    let message = if add {
        "Ajout vérifié dans Active Directory. Le compte est membre direct du groupe."
    } else {
        "Retrait vérifié dans Active Directory. Le compte n’est plus membre direct du groupe."
    };
    Ok(json!({"verified":true,"message":message}))
}

impl Directory {
    pub(crate) fn membership_check(
        &mut self,
        req: &Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        self.expire();
        let (object, group) = probe(req)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            self.with_account(super::Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                super::system::with_user(credential, || {
                    let member = super::ldap::membership::probe(&object, &group, stop)?;
                    // Une absence non prouvée permet un premier ajout, pas un constat.
                    Ok(json!({"member":member == Some(true),"proven":member.is_some()}))
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (object, group);
            Err(super::WINDOWS.into())
        }
    }

    pub(crate) fn membership(&mut self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.clear_plans();
        let plan = prepare(req)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            self.with_account(super::Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                super::system::with_user(credential, || {
                    super::journal::classify_change(super::ldap::membership::run(&plan, stop))
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = plan;
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Value {
        json!({
            "action":"DirectoryMembership","operation":"groupAdd",
            "object":{
                "id":"01010101-0101-0101-0101-010101010101","kind":"user",
                "dn":format!("CN=Exemple,OU=Test,{}",active().scope),
                "name":"Exemple","account":"exemple01"
            },
            "group":{
                "id":"02020202-0202-0202-0202-020202020202","kind":"group",
                "dn":format!("CN=Lecture,OU=Groupes,{}",active().scope),
                "name":"Lecture","account":"g-lecture"
            }
        })
    }

    #[test]
    fn a_read_only_check_cannot_authorize_an_operation() {
        let mut r = request();
        assert!(probe(&r).is_err());
        r["action"] = json!("DirectoryMembershipCheck");
        assert!(probe(&r).is_err());
        r.as_object_mut().unwrap().remove("operation");
        assert!(probe(&r).is_ok());
        assert!(question(&r).is_err());
        assert_eq!(
            Directory::default()
                .membership_check(&r, &|| true)
                .unwrap_err(),
            browse::CANCELLED
        );
        for side in ["object", "group"] {
            for key in ["id", "kind", "dn", "account", "name"] {
                let mut malformed = r.clone();
                malformed[side][key] = Value::Null;
                assert!(probe(&malformed).is_err());
            }
        }
        r["object"]["dn"] = json!("CN=Personne,DC=ailleurs,DC=invalid");
        assert!(probe(&r).is_err());
    }

    #[test]
    fn confirmation_names_both_sides_and_exact_effect() {
        let mut req = request();
        for pc in [false, true] {
            if pc {
                req["object"]["kind"] = json!("computer");
                req["object"]["account"] = json!("EXEMPLE$");
                req["object"]["dn"] = json!(format!("CN=Exemple,{}", active().parent));
            }
            for (op, effect) in [
                ("groupAdd", "accorder des accès"),
                ("groupRemove", "retirer des accès"),
            ] {
                req["operation"] = json!(op);
                let prompt = question(&req).unwrap();
                for side in ["object", "group"] {
                    for key in ["name", "dn", "account"] {
                        assert!(prompt.contains(req[side][key].as_str().unwrap()));
                    }
                }
                assert!(prompt.contains(effect));
                assert!(Directory::default().membership(&req, &|| true).is_err());
            }
        }
    }

    #[test]
    fn rejects_bulk_forged_nested_and_out_of_scope_requests() {
        for (path, value) in [
            ("/action", json!("DirectoryRecover")),
            ("/operation", json!("groupReplace")),
            ("/object", json!([])),
            ("/object/kind", json!("group")),
            ("/group/kind", json!("user")),
            ("/group/account", json!("DnsAdmins")),
            ("/object/account", json!("service$")),
            ("/object/name", json!("a\nb")),
            ("/object/id", json!("incorrect")),
            ("/group/id", json!("00000000-0000-0000-0000-000000000000")),
            ("/group/id", request()["object"]["id"].clone()),
            ("/group/dn", request()["object"]["dn"].clone()),
            ("/object/dn", json!("CN=Nom,DC=ailleurs,DC=invalid")),
            ("/group/dn", json!("CN=Nom,DC=ailleurs,DC=invalid")),
        ] {
            let mut r = request();
            *r.pointer_mut(path).unwrap() = value;
            assert!(question(&r).is_err(), "{path}");
        }
        let mut r = request();
        r["group"]["member"] = json!([]);
        assert!(question(&r).is_err());
        let mut r = request();
        r["target"] = json!("autre");
        assert!(question(&r).is_err());
        let mut r = request();
        r["object"]["kind"] = json!("computer");
        r["object"]["account"] = json!("TEST$");
        assert!(question(&r).is_err());
    }

    fn sid(rid: u32) -> [u8; 28] {
        let mut result = [1; 28];
        result[..12].copy_from_slice(&[1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0]);
        result[24..].copy_from_slice(&rid.to_le_bytes());
        result
    }

    #[test]
    fn reserved_or_ambiguous_security_identifiers_are_never_ordinary() {
        let account = sid(1101);
        assert!(ordinary_sid(&account, "", "", false).is_ok());
        assert!(ordinary_sid(&account, "0", "FALSE", false).is_ok());
        for (admin, critical, history) in [
            ("1", "", false),
            ("", "TRUE", false),
            ("", "", true),
            ("?", "", false),
            ("", "?", false),
        ] {
            assert!(ordinary_sid(&account, admin, critical, history).is_err());
        }
        assert!(ordinary_sid(&account[..16], "", "", false).is_err());
        assert!(ordinary_sid(&sid(512), "", "", false).is_err());
        let primary = sid(513);
        let mut other = sid(1900);
        other[13] ^= 1;
        assert!(ordinary_token(&account, 513, [primary.as_slice()].into_iter()).is_ok());
        assert!(ordinary_token(&account, 513, std::iter::empty()).is_err());
        for blocked in [sid(512), sid(519), other] {
            assert!(
                ordinary_token(&account, 513, [primary.as_slice(), &blocked].into_iter()).is_err()
            );
        }
    }

    #[test]
    fn only_ordinary_accounts_and_delegated_groups() {
        assert!(ordinary_account(Kind::User, "512", "513").is_ok());
        assert!(ordinary_account(Kind::Computer, "4096", "515").is_ok());
        for flags in ["", "514", "8192", "2048", "524800", "16777728"] {
            assert!(ordinary_account(Kind::User, flags, "513").is_err());
        }
        assert!(ordinary_account(Kind::Computer, "4096", "516").is_err());
        for flags in ["2", "4", "8", "-2147483646", "-2147483644", "-2147483640"] {
            assert!(ordinary_group(flags, false, true).is_ok());
            assert!(ordinary_group(flags, true, true).is_err());
            assert!(ordinary_group(flags, false, false).is_err());
        }
        for flags in ["", "0", "1", "3", "16", "-2147483643"] {
            assert!(ordinary_group(flags, false, true).is_err());
        }
    }

    fn state(member: bool) -> State {
        State {
            object: sid(1101),
            group: sid(1111),
            flags: 512,
            group_type: 2,
            member,
        }
    }
    #[test]
    fn one_write_only_on_opposite_state_and_same_domain() {
        for add in [false, true] {
            let mut reads = [Ok(state(!add)), Ok(state(add))].into_iter();
            assert_eq!(
                execute(add, &|| false, |_| reads.next().unwrap(), || 0).unwrap()["verified"],
                true
            );
            assert!(reads.next().is_none());
            assert!(execute(add, &|| false, |_| Ok(state(add)), || panic!()).is_err());
            let mut foreign = state(!add);
            foreign.group[12] ^= 1;
            assert!(execute(add, &|| false, |_| Ok(State { ..foreign }), || panic!()).is_err());
            assert!(execute(add, &|| false, |_| Err(INVALID.into()), || panic!()).is_err());
            let stop = std::cell::Cell::new(false);
            assert!(execute(
                add,
                &|| stop.get(),
                |_| {
                    stop.set(true);
                    Ok(state(!add))
                },
                || panic!()
            )
            .is_err());
        }
    }
    #[test]
    fn refusal_lost_reply_and_mismatched_reread_never_claim_success() {
        assert!(execute(true, &|| false, |_| Ok(state(false)), || 50).is_err());
        let reply = execute(true, &|| false, |_| Ok(state(false)), || 81).unwrap();
        assert_eq!(reply["verified"], false);
        for after in [
            Err("détail non publiable".to_owned()),
            Ok(state(false)),
            Ok(State {
                group: sid(1234),
                ..state(true)
            }),
            Ok(State {
                flags: 514,
                ..state(true)
            }),
            Ok(State {
                group_type: 4,
                ..state(true)
            }),
        ] {
            let mut reads = [Ok(state(false)), after].into_iter();
            let reply = execute(true, &|| false, |_| reads.next().unwrap(), || 0).unwrap();
            assert_eq!(reply["verified"], false);
            assert!(!reply.to_string().contains("non publiable"));
        }
    }
}
