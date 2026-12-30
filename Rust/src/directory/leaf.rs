//! Retrait unitaire après diagnostic. Aucun chemin d'écriture par nom,
//! aucun effacement récursif, aucune modification préalable de protection.
use super::{
    active, browse, field,
    group_lifecycle::{guid, safe},
    json, membership, permitted, split_dn, Data, Directory, Result, Value,
};
#[cfg(any(windows, test))]
pub(super) const HIDDEN: &str = "Groupes de ce compte non accessibles au compte connecté. Une appartenance peut exister. Aucun retrait.";
#[cfg(any(windows, test))]
pub(super) const DENIED: &str = "Active Directory a refusé cette suppression au compte actif. Aucun retrait.";
#[cfg(any(windows, test))]
pub(super) const OCCUPIED: &str = "Cet objet contient encore d’autres objets, peut-être invisibles pour votre compte. Aucun retrait.";
pub(super) const BLOCK: &str = "Retrait refusé. Relisez le périmètre, la protection, les dépendances et l’identité de cet objet.";
pub(super) struct Leaf<'a> {
    pub(super) object: &'a Value,
    pub(super) parent: &'a str,
    pub(super) expected: &'a Value,
}

fn parse(v: &Value, inspect: bool) -> Result<Leaf<'_>> {
    let o = &v["object"];
    let text = |key: &str| {
        o[key]
            .as_str()
            .filter(|s| *s == s.trim() && safe(s, 4096))
            .ok_or(BLOCK)
    };
    let dn = text("dn")?;
    let name = text("name")?;
    let id = text("id")?;
    let kind = text("kind")?;
    let account = text("account")?;
    let (rdn, parent) = split_dn(dn).ok_or(BLOCK)?;
    permitted(kind == "computer")?;
    let p = &v["snapshot"];
    if v.as_object().map(|m| m.len()) != Some(4)
        || v["operation"] != "leafDelete"
        || v["action"]
            != if inspect {
                "DirectoryEditInspect"
            } else {
                "DirectoryEdit"
            }
        || o.as_object().map(|m| m.len()) != Some(5)
        || !guid(id)
        || name.is_empty()
        || !safe(name, 256)
        || !parent
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("OU="))
        || !browse::in_scope(parent, false)
        || [active().scope.as_str(), active().parent.as_str()]
            .iter()
            .any(|d| super::beneath(d, dn))
        || if inspect {
            !p.is_null() || v.get("snapshot").is_none()
        } else {
            p.as_object().map(|m| m.len()) != Some(4)
                || p["id"] != id
                || !guid(field(p, "parentId"))
                || p["parentId"] == id
                || !guid(field(p, "controller"))
                || !p["revision"].as_u64().is_some_and(|n| n > 0)
        }
    {
        return Err(BLOCK.into());
    }
    match kind {
        "ou" if account.is_empty() && rdn.starts_with("OU=") && browse::in_scope(dn, false) => {}
        "computer" | "user" if rdn.starts_with("CN=") => {
            membership::target(o)?;
        }
        _ => return Err(BLOCK.into()),
    }
    Ok(Leaf {
        object: o,
        parent,
        expected: p,
    })
}

pub(super) fn preview(mut v: Value, read: &mut dyn FnMut(&Value) -> Data) -> Data {
    parse(&v, true)?;
    v["snapshot"] = read(&v)?;
    v["action"] = json!("DirectoryEdit");
    parse(&v, false)?;
    Ok(v)
}
pub(super) fn question(v: &Value) -> Result<String> {
    let o = parse(v, false)?.object;
    let ty = match field(o, "kind") {
        "ou" => "l’unité vide",
        "computer" => "le compte du poste",
        _ => "le compte utilisateur",
    };
    Ok(format!("Supprimer définitivement {ty} « {} » ?\n{}\nGUID · {}\n\nUne seule fiche sera supprimée. Seuls les objets et les liens visibles par le compte actif ont été contrôlés. Perte de l’identité et des droits associés. Recréer le même nom ne restaure aucun droit. La restauration éventuelle relève de l’administrateur de sauvegarde. Aucun poste WAPT ne sera supprimé.",field(o,"name"),field(o,"dn"),field(o,"id")))
}
impl Directory {
    pub(super) fn leaf_operation(
        &self,
        v: &Value,
        inspect: bool,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        let leaf = parse(v, inspect)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            self.with_account(super::Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                let current = super::system::windows_user();
                let operator = credential.map(|c| c.user.as_str()).unwrap_or("");
                super::system::with_user(credential, || {
                    let result = super::ldap::leaf::run(&leaf, inspect, stop, &current, operator);
                    if inspect {
                        result
                    } else {
                        super::journal::classify_change(result)
                    }
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (leaf.parent, leaf.expected);
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "12345678-4321-4abc-8123-123456789abc";
    const B: &str = "12345678-4321-4abc-8123-123456789abd";
    #[test]
    fn withdrawal_is_bound_to_child_guid_controller_and_revision() {
        let parent = format!("OU=Bureau,{}", active().scope);
        let v = json!({"action":"DirectoryEditInspect","operation":"leafDelete","snapshot":null,"object":{"id":A,"kind":"ou","dn":format!("OU=Annexe,{parent}"),"name":"Annexe","account":""}});
        let proof = json!({"parentId":B,"id":A,"controller":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","revision":2});
        let plan = preview(v.clone(), &mut |_| Ok(proof.clone())).unwrap();
        assert!(question(&plan).unwrap().contains(A));
        for (k, x) in [
            ("id", json!(B)),
            ("revision", json!(0)),
            ("controller", json!("")),
            ("parentId", json!(A)),
            ("recursive", json!(true)),
        ] {
            let mut bad = proof.clone();
            bad[k] = x;
            assert!(preview(v.clone(), &mut |_| Ok(bad.clone())).is_err());
        }
        for dn in [
            active().scope.clone(),
            active().parent.clone(),
            "OU=Annexe,CN=Users,DC=invalid".to_owned(),
        ] {
            let mut bad = v.clone();
            bad["object"]["dn"] = json!(dn);
            assert!(preview(bad, &mut |_| panic!("hors périmètre")).is_err());
        }
    }
}
