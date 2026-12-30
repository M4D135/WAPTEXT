//! Annulation exceptionnelle de la création d’une OU vide. Seul un
//! reçu local vérifié du même compte permet de préparer cette opération.
use super::{
    active, browse, field,
    group_lifecycle::{guid, safe},
    journal, json, permitted, split_dn, Data, Directory, Result, Value,
};

pub(crate) const WINDOW: i64 = 2 * 60 * 60;
pub(super) const BLOCKED:&str="Annulation impossible. L’unité doit avoir été créée par ce profil depuis moins de deux heures, être vide, inchangée et sans protection ni lien de stratégie.";
pub(super) fn recent(then: i64, now: i64) -> bool {
    now.checked_sub(then)
        .is_some_and(|age| (0..WINDOW).contains(&age))
}

fn valid_stamp(s: &str) -> bool {
    s.split_once(':').is_some_and(|(instance, version)| {
        guid(instance)
            && version.bytes().all(|c| c.is_ascii_digit())
            && version.parse::<u64>().is_ok_and(|n| n > 0)
    })
}

pub(super) fn receipt(rows: &[Value], o: &Value, now: i64) -> Data {
    let mut created = None;
    for r in rows
        .iter()
        .filter(|r| r["type"] == "action" && r["id"] == o["id"])
    {
        if r["operation"] == "ouDelete" && r["state"] != "refused" {
            return Err(BLOCKED.into());
        }
        if r["operation"] != "ouCreate" {
            continue;
        }
        if created.is_some()
            || r["state"] != "verified"
            || r["kind"] != "ou"
            || r["name"] != o["name"]
            || r["dn"] != o["dn"]
            || !guid(field(r, "parentId"))
            || r["parentId"] == r["id"]
            || !valid_stamp(field(r, "createdStamp"))
            || !r["time"].as_i64().is_some_and(|n| recent(n, now))
        {
            return Err(BLOCKED.into());
        }
        created = Some(
            json!({"id":r["id"],"stamp":r["createdStamp"],"parentId":r["parentId"],"createdAt":r["time"]}),
        );
    }
    created.ok_or_else(|| BLOCKED.into())
}

pub(super) struct Target<'a> {
    pub(super) id: &'a str,
    pub(super) dn: &'a str,
    pub(super) name: &'a str,
    pub(super) parent: &'a str,
}

fn parse(req: &Value, inspect: bool) -> Result<Target<'_>> {
    permitted(false)?;
    let o = &req["object"];
    let name = o["name"].as_str().ok_or(BLOCKED)?;
    let dn = o["dn"].as_str().ok_or(BLOCKED)?;
    let id = o["id"].as_str().ok_or(BLOCKED)?;
    let (_, parent) = split_dn(dn).ok_or(BLOCKED)?;
    if req.as_object().map(|m| m.len()) != Some(7)
        || req["operation"] != "ouDelete"
        || req["action"]
            != if inspect {
                "DirectoryEditInspect"
            } else {
                "DirectoryEdit"
            }
        || req["field"] != ""
        || req["value"] != ""
        || req["clear"] != false
        || o.as_object().map(|m| m.len()) != Some(5)
        || o["kind"] != "ou"
        || o["account"] != ""
        || !guid(id)
        || !safe(dn, 4096)
        || !super::account_edit::unit_name(name)
        || name != name.trim()
        || dn != super::account_edit::unit_dn(name, parent)
        || !parent
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("OU="))
        || !browse::in_scope(parent, false)
        || !browse::in_scope(dn, false)
        || [active().scope.as_str(), active().parent.as_str()]
            .iter()
            .any(|d| super::beneath(d, dn))
    {
        return Err(BLOCKED.into());
    }
    let proof = &req["snapshot"];
    if if inspect {
        !proof.is_null()
    } else {
        proof.as_object().map(|m| m.len()) != Some(4)
            || proof["id"] != id
            || !guid(field(proof, "parentId"))
            || proof["parentId"] == id
            || !valid_stamp(field(proof, "stamp"))
            || !proof["createdAt"]
                .as_i64()
                .is_some_and(|n| recent(n, crate::clock::utc().unix_timestamp()))
    } {
        return Err(BLOCKED.into());
    }
    Ok(Target {
        id,
        dn,
        name,
        parent,
    })
}

pub(super) fn preview(mut req: Value, read: &mut dyn FnMut(&Value) -> Data) -> Data {
    parse(&req, true)?;
    let proof = read(&req)?;
    req["snapshot"] = proof;
    req["action"] = json!("DirectoryEdit");
    parse(&req, false)?;
    Ok(req)
}

pub(super) fn question(req: &Value) -> Result<String> {
    let t = parse(req, false)?;
    Ok(format!("Annuler la création de l’unité « {} » ?\n{}\n\nCette suppression est définitive. L’unité parente est conservée. L’intervention sera refusée si l’identité, les protections ou le contenu ne correspondent plus au reçu d’origine.",t.name,t.dn))
}

impl Directory {
    pub(super) fn undo_ou(
        &mut self,
        req: &Value,
        mut item: Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        let target = parse(req, false)?;
        let proof = journal::recent_ou(&self.journal_owner()?, &req["object"])?;
        if proof != req["snapshot"] {
            return Err(BLOCKED.into());
        }
        item["proof"] = proof.clone();
        self.recorded(item, |dir| dir.undo_operation(&target, &proof, false, stop))
    }
    pub(super) fn inspect_undo(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        let target = parse(req, true)?;
        let proof = journal::recent_ou(&self.journal_owner()?, &req["object"])?;
        self.undo_operation(&target, &proof, true, stop)
    }
    fn undo_operation(
        &self,
        target: &Target<'_>,
        proof: &Value,
        inspect: bool,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            use super::{ldap, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                system::with_user(credential, || {
                    if inspect {
                        ldap::ou_undo::inspect(target, proof, stop)
                    } else {
                        journal::classify_change(ldap::ou_undo::run(target, proof, stop))
                    }
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (target.id, target.parent, proof, inspect);
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "12121212-2222-4333-8444-555555555555";
    const PARENT: &str = "23232323-2222-4333-8444-555555555555";
    fn request() -> Value {
        let dn = format!("OU=Exemple,OU=Test,{}", active().scope);
        json!({"action":"DirectoryEditInspect","operation":"ouDelete","object":{"kind":"ou","id":ID,"name":"Exemple","dn":dn,"account":""},"field":"","value":"","clear":false,"snapshot":null})
    }
    #[test]
    fn only_a_recent_verified_unconsumed_creation_of_this_exact_ou() {
        let req = request();
        let o = &req["object"];
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let r = json!({"type":"action","operation":"ouCreate","kind":"ou","name":o["name"],"dn":o["dn"],"id":ID,"state":"verified","time":now,"parentId":PARENT,"createdStamp":format!("{PARENT}:12")});
        let proof = receipt(std::slice::from_ref(&r), o, now).unwrap();
        let plan = preview(req.clone(), &mut |_| Ok(proof.clone())).unwrap();
        assert!(question(&plan).unwrap().contains("définitive"));
        for (k, v) in [
            ("time", json!(now - WINDOW)),
            ("time", json!(now + 1)),
            ("parentId", json!(ID)),
            ("id", json!(PARENT)),
            ("createdStamp", json!("")),
            ("dn", json!("OU=Autre")),
            ("state", json!("pending")),
            ("state", json!("unknown")),
            ("kind", json!("user")),
            ("type", json!("card")),
        ] {
            let mut other = r.clone();
            other[k] = v;
            assert!(receipt(&[other], o, now).is_err(), "{k}");
        }
        for state in ["verified", "unknown", "pending"] {
            let prior = json!({"type":"action","operation":"ouDelete","id":ID,"state":state});
            assert!(receipt(&[r.clone(), prior], o, now).is_err());
        }
        for (k, v) in [
            ("dn", json!(active().scope)),
            ("dn", json!("OU=Exemple,DC=other,DC=test")),
            ("kind", json!("user")),
            ("id", json!("")),
            ("name", json!("Autre")),
        ] {
            let mut bad = req.clone();
            bad["object"][k] = v;
            assert!(preview(bad, &mut |_| panic!("Aucune lecture attendue")).is_err());
        }
    }
}
