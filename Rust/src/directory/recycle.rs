//! Corbeille de l’annuaire. La lecture ne prépare rien. La restauration porte sur un
//! seul objet, désigné par son identité, après un aperçu et une confirmation.
use super::{
    account_edit::unit_dn,
    active, beneath, browse, field,
    group_lifecycle::{guid, safe},
    json, permitted, Data, Directory, Result, Value,
};
pub(super) const BLOCK: &str = "Restauration refusée. L’objet, son ancienne unité ou la destination ont changé, ou leur contrôle reste incomplet. Relisez la corbeille.";
#[cfg(any(windows, test))]
pub(super) const OFF: &str = "La corbeille Active Directory n’est pas activée, ou son état n’est pas lisible avec ce compte. Aucune restauration.";
#[cfg(any(windows, test))]
pub(super) const TAKEN: &str = "Un autre objet du domaine utilise déjà ce nom de connexion. Restauration ambiguë, rien n’est envoyé.";
#[cfg(any(windows, test))]
pub(super) const TWINS: &str = "Plusieurs objets supprimés portent ce compte. Restauration ambiguë, rien n’est envoyé.";
#[cfg(any(windows, test))]
pub(super) const NAMED: &str = "La destination contient déjà un objet de ce nom. Rien n’est envoyé.";
#[cfg(any(windows, test))]
pub(super) const GUARDED: &str = "Compte ou groupe protégé par Active Directory. Il ne se restaure pas depuis cette console.";
#[cfg(any(windows, test))]
pub(super) const DENIED: &str = "Active Directory a refusé cette restauration au compte actif. L’objet reste dans la corbeille.";
pub(super) const KINDS: [&str; 4] = ["user", "computer", "group", "ou"];

pub(super) struct Search<'a> {
    pub(super) kind: &'a str,
    pub(super) text: &'a str,
}
pub(super) struct Restore<'a> {
    pub(super) object: &'a Value,
    pub(super) destination: &'a Value,
    pub(super) expected: &'a Value,
}
impl Restore<'_> {
    pub(super) fn path(&self) -> String {
        path(field(self.object, "kind"), field(self.object, "name"), field(self.destination, "dn"))
    }
}

/// Chemin que l’objet reprend. Une unité garde son préfixe OU, le reste CN.
pub(crate) fn path(kind: &str, name: &str, parent: &str) -> String {
    let dn = unit_dn(name, parent);
    if kind == "ou" { dn } else { format!("CN={}", &dn[3..]) }
}

fn parse(v: &Value, inspect: bool) -> Result<Restore<'_>> {
    let (o, d, p) = (&v["object"], &v["destination"], &v["snapshot"]);
    let kind = field(o, "kind");
    permitted(kind == "computer")?;
    let exact = |value: &Value, keys: &[&str]| {
        value.as_object().is_some_and(|m| m.len() == keys.len())
            && keys.iter().all(|k| value[*k].as_str().is_some_and(|s| s == s.trim() && safe(s, 4096)))
    };
    let (name, account, dn) = (field(o, "name"), field(o, "account"), field(d, "dn"));
    if v.as_object().map(|m| m.len()) != Some(5)
        || v["operation"] != "recycleRestore"
        || v["action"] != if inspect { "DirectoryEditInspect" } else { "DirectoryEdit" }
        || !exact(o, &["id", "kind", "name", "account", "state"])
        || !exact(d, &["id", "dn"])
        || !KINDS.contains(&kind)
        || !guid(field(o, "id"))
        || !guid(field(d, "id"))
        || name.is_empty()
        || !safe(name, 64)
        || name.starts_with('#')
        || account.is_empty() != (kind == "ou")
        || !dn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
        || !browse::in_scope(dn, false)
        || kind == "computer" && !beneath(dn, &active().parent)
        || if inspect {
            !p.is_null()
        } else {
            p.as_object().map(|m| m.len()) != Some(4)
                || p["id"] != o["id"]
                || p["parentId"] != d["id"]
                || !guid(field(p, "controller"))
                || !p["revision"].as_u64().is_some_and(|n| n > 0)
        }
    {
        return Err(BLOCK.into());
    }
    Ok(Restore { object: o, destination: d, expected: p })
}
pub(super) fn preview(mut v: Value, read: &mut dyn FnMut(&Value) -> Data) -> Data {
    parse(&v, true)?;
    v["snapshot"] = read(&v)?;
    v["action"] = json!("DirectoryEdit");
    parse(&v, false)?;
    Ok(v)
}
pub(super) fn question(v: &Value) -> Result<String> {
    let r = parse(v, false)?;
    let what = match field(r.object, "kind") {
        "ou" => "l’unité",
        "group" => "le groupe",
        "computer" => "le compte du poste",
        _ => "le compte utilisateur",
    };
    Ok(format!(
        "Restaurer {what} « {} » ?\nDans {}\nGUID · {}\n\n{} Un seul objet est restauré.",
        field(r.object, "name"),
        field(r.destination, "dn"),
        field(r.object, "id"),
        field(r.object, "state")
    ))
}

/// Ce qui revient avec l’objet. Dit avant la confirmation, comparé avant l’envoi.
pub(crate) fn state(kind: &str, enabled: Option<bool>) -> &'static str {
    match (kind, enabled) {
        ("ou", _) => "L’unité revient vide. Ses anciens objets se restaurent un par un.",
        ("group", _) => "Le groupe revient avec ses membres et ses appartenances d’avant.",
        (_, Some(true)) => "Le compte revient actif, avec ses groupes et son mot de passe d’avant.",
        (_, Some(false)) => "Le compte revient désactivé, avec ses groupes et son mot de passe d’avant.",
        _ => "Le compte revient avec ses groupes et son mot de passe d’avant. Son état actif ou désactivé n’est pas lisible.",
    }
}

impl Directory {
    pub(crate) fn read_recycle(&self, v: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        permitted(false)?;
        let search = Search {
            kind: field(v, "kind"),
            text: field(v, "text"),
        };
        if v.as_object().map(|m| m.len()) != Some(3)
            || search.kind != "all" && !KINDS.contains(&search.kind)
            || !safe(search.text, 64)
        {
            return Err(BLOCK.into());
        }
        self.recycle_with(Step::List(&search), stop)
    }
    pub(super) fn recycle_operation(&self, v: &Value, inspect: bool, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        let restore = parse(v, inspect)?;
        self.recycle_with(if inspect { Step::Inspect(&restore) } else { Step::Restore(&restore) }, stop)
    }
    fn recycle_with(&self, step: Step<'_>, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            use super::{journal, ldap, system};
            self.with_account(super::Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                system::with_user(credential, || match step {
                    Step::List(search) => ldap::recycle::list(search, stop),
                    Step::Inspect(r) => ldap::recycle::run(r, true, stop),
                    Step::Restore(r) => journal::classify_change(ldap::recycle::run(r, false, stop)),
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            match step {
                Step::List(s) => _ = (s.kind, s.text),
                Step::Inspect(r) | Step::Restore(r) => _ = (r.path(), r.expected),
            }
            Err(super::WINDOWS.into())
        }
    }
}
#[derive(Clone, Copy)]
enum Step<'a> {
    List(&'a Search<'a>),
    Inspect(&'a Restore<'a>),
    Restore(&'a Restore<'a>),
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "12345678-4321-4abc-8123-123456789abc";
    const B: &str = "12345678-4321-4abc-8123-123456789abd";
    #[test]
    fn la_restauration_est_liee_a_un_objet_une_destination_et_une_revision() {
        let v = json!({"action":"DirectoryEditInspect","operation":"recycleRestore","snapshot":null,
            "object":{"id":A,"kind":"user","name":"Personne, fictive","account":"compte.fictif","state":"Le compte revient désactivé."},
            "destination":{"id":B,"dn":format!("OU=Bureau,{}", active().scope)}});
        let proof = json!({"id":A,"parentId":B,"controller":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","revision":2});
        let plan = preview(v.clone(), &mut |_| Ok(proof.clone())).unwrap();
        let text = question(&plan).unwrap();
        assert!(text.contains(A) && text.contains("Personne, fictive") && text.contains("OU=Bureau"));
        assert!(parse(&plan, false).unwrap().path().starts_with("CN=Personne\\, fictive,OU=Bureau,"));
        for (k, x) in [("id", json!(B)), ("parentId", json!(A)), ("revision", json!(0)), ("controller", json!("")), ("lot", json!(true))] {
            let mut bad = proof.clone();
            bad[k] = x;
            assert!(preview(v.clone(), &mut |_| Ok(bad.clone())).is_err(), "{k}");
        }
        for (at, k, x) in [
            ("object", "kind", json!("contact")),
            ("object", "account", json!("")),
            ("object", "name", json!("")),
            ("object", "id", json!("*")),
            ("destination", "dn", json!("OU=Ailleurs,DC=autre,DC=test")),
            ("destination", "dn", json!(format!("CN=Users,{}", active().root))),
        ] {
            let mut bad = v.clone();
            bad[at][k] = x;
            assert!(preview(bad, &mut |_| panic!("cible refusée avant lecture")).is_err(), "{at} {k}");
        }
    }
}
