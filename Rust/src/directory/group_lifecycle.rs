//! Contrat natif partagé entre l’aperçu en lecture seule et l’écriture unique.
//! Seule une OU choisie dans l’arbre ou la fiche d’un groupe relu fournit le DN.
#[cfg(any(windows, test))]
pub(super) mod protection;
use super::{
    active, browse, field, json, membership, permitted, split_dn, Data, Directory, Result, Value,
};

const INVALID: &str =
    "Groupe ou unité non vérifiable. Relisez la branche et préparez à nouveau l’intervention.";
const BAD_NAME: &str = "Choisissez un nom de 1 à 64 caractères et un identifiant sans espace de 1 à 64 caractères. Lettres, chiffres, point, tiret et soulignement sont acceptés.";
const PROTECTED: &str = "Seuls les groupes métier d’une unité d’organisation gérée sont admis.";

#[derive(Debug)]
pub(crate) struct Plan {
    pub(super) create: bool,
    pub(super) parent: String,
    pub(super) parent_id: String,
    pub(super) name: String,
    pub(super) account: String,
    pub(super) description: String,
    pub(super) group_type: i32,
    pub(super) dn: String,
    pub(super) id: String,
    pub(super) stamp: String,
}

pub(super) fn safe(s: &str, len: usize) -> bool {
    s.encode_utf16().count()<=len && !s.chars().any(|c|c.is_control() || matches!(c,'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}'))
}
pub(super) fn segment(s: &str, is_name: bool) -> bool {
    s.chars().any(char::is_alphanumeric)
        && !s.ends_with('.')
        && safe(s, 64)
        && s.chars()
            .all(|c| c.is_alphanumeric() || "-_.".contains(c) || is_name && " ()'’".contains(c))
}

pub(crate) fn group_label(group_type: i32) -> Option<String> {
    let scope = match (group_type as u32) & 0x7fff_ffff {
        2 => "globale",
        4 => "locale au domaine",
        8 => "universelle",
        _ => return None,
    };
    Some(format!(
        "{} · portée {scope}",
        if group_type < 0 {
            "Sécurité"
        } else {
            "Distribution"
        }
    ))
}
pub(crate) fn group_type(input: &Value) -> Result<i32> {
    let scope = match input["scope"].as_str() {
        Some("global") => 2,
        Some("local") => 4,
        Some("universal") => 8,
        _ => return Err(INVALID.into()),
    };
    match input["category"].as_str() {
        Some("security") => Ok(i32::MIN | scope),
        Some("distribution") => Ok(scope),
        _ => Err(INVALID.into()),
    }
}
pub(crate) fn guid(id: &str) -> bool {
    browse::object_guid(id).is_ok()
}

impl Plan {
    fn parse(req: &Value, inspect: bool) -> Result<Self> {
        permitted(false)?;
        if req.as_object().map(|m| m.len()) != Some(3)
            || req["action"]
                != if inspect {
                    "DirectoryGroupInspect"
                } else {
                    "DirectoryGroup"
                }
        {
            return Err(INVALID.into());
        }
        let create = match req["operation"].as_str() {
            Some("groupCreate") => true,
            Some("groupDelete") => false,
            _ => return Err(INVALID.into()),
        };
        let o = &req["object"];
        if o.as_object().map(|m| m.len()) != Some(10) || o["kind"] != "group" {
            return Err(INVALID.into());
        }
        let get = |key: &str| o[key].as_str().ok_or(INVALID);
        let name = get("name")?;
        let account = get("account")?;
        let description = get("description")?;
        let dn = get("dn")?;
        let parent = get("parent")?;
        let parent_id = get("parentId")?;
        let id = get("id")?;
        let stamp = get("stamp")?;
        let group_type = o["groupType"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(INVALID)?;
        let (_, ou) = split_dn(dn).ok_or(INVALID)?;
        if !browse::in_scope(dn, true)
            || !safe(dn, 4096)
            || ou != parent
            || !parent
                .get(..3)
                .is_some_and(|s| s.eq_ignore_ascii_case("OU="))
            || !(guid(parent_id)
                || inspect
                    && parent_id.is_empty()
                    && (!create || parent.eq_ignore_ascii_case(&active().scope)))
        {
            return Err(PROTECTED.into());
        }
        if name.is_empty()
            || account.is_empty()
            || account.ends_with('$')
            || !safe(name, 64)
            || !safe(account, 256)
            || name != name.trim()
            || account != account.trim()
            || !safe(description, 1024)
            || membership::reserved_group(name, account)
        {
            return Err(PROTECTED.into());
        }
        if create {
            if !segment(name, true)
                || !segment(account, false)
                || dn != format!("CN={name},{parent}")
            {
                return Err(BAD_NAME.into());
            }
            if !id.is_empty() || !stamp.is_empty() || description.encode_utf16().count() > 256 {
                return Err(INVALID.into());
            }
        } else {
            if !guid(id) || id.eq_ignore_ascii_case(parent_id) {
                return Err(INVALID.into());
            }
            if inspect {
                if !stamp.is_empty()
                    || group_type != 0
                    || !description.is_empty()
                    || !parent_id.is_empty()
                {
                    return Err(INVALID.into());
                }
            } else if !stamp.split_once(':').is_some_and(|(controller, n)| {
                guid(controller)
                    && n.bytes().all(|c| c.is_ascii_digit())
                    && n.parse::<u64>().is_ok_and(|v| v > 0)
            }) {
                return Err(INVALID.into());
            }
        }
        if (create || !inspect) && group_label(group_type).is_none() {
            return Err(PROTECTED.into());
        }
        Ok(Self {
            create,
            group_type,
            parent: parent.into(),
            parent_id: parent_id.into(),
            name: name.into(),
            account: account.into(),
            description: description.into(),
            dn: dn.into(),
            id: id.into(),
            stamp: stamp.into(),
        })
    }
}

pub(crate) fn preview(mut req: Value, read: &mut dyn FnMut(&Value) -> Data) -> Data {
    let request = Plan::parse(&req, true)?;
    let snapshot = read(&req)?;
    let o = &mut req["object"];
    if !request.parent_id.is_empty()
        && !request
            .parent_id
            .eq_ignore_ascii_case(field(&snapshot, "parentId"))
    {
        return Err(INVALID.into());
    }
    o["parentId"] = snapshot["parentId"].clone();
    if !request.create {
        if snapshot["id"] != o["id"] {
            return Err(INVALID.into());
        }
        for key in ["stamp", "description", "groupType"] {
            o[key] = snapshot[key].clone();
        }
    }
    req["action"] = json!("DirectoryGroup");
    Plan::parse(&req, false)?;
    Ok(req)
}

pub(crate) fn question(req: &Value) -> Result<String> {
    let plan = Plan::parse(req, false)?;
    let (verb, effect) = if plan.create {
        ("Créer","Le groupe sera créé vide dans cette unité. Aucun accès ni membre ne sera ajouté automatiquement.")
    } else {
        ("Supprimer","Seuls les liens visibles par le compte actif ont été contrôlés. Un groupe vide peut encore porter des autorisations sur des fichiers ou des applications. La suppression peut rompre ces accès. Recréer le même nom ne restaure pas l’identité du groupe. Aucun retour arrière automatique.")
    };
    Ok(format!(
        "{verb} le groupe « {} » ({}) ?\n{}\n{}\n\n{effect}",
        plan.name,
        plan.account,
        group_label(plan.group_type).ok_or(INVALID)?,
        plan.dn
    ))
}

impl Directory {
    pub(crate) fn inspect_group(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        let plan = Plan::parse(req, true)?;
        self.group_operation(&plan, true, stop)
    }
    pub(super) fn change_group(&mut self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.clear_plans();
        let plan = Plan::parse(req, false)?;
        let item = json!({"type":"action","operation":req["operation"],"kind":"group","id":plan.id,"name":plan.name,
            "dn":plan.dn,"groupType":plan.group_type,"state":"pending"});
        self.recorded(item, |directory| {
            directory.group_operation(&plan, false, stop)
        })
    }
    fn group_operation(
        &self,
        plan: &Plan,
        inspect: bool,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            use super::{journal, ldap::group_lifecycle, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                system::with_user(credential, || {
                    if inspect {
                        group_lifecycle::inspect(plan, stop)
                    } else {
                        journal::classify_change(group_lifecycle::run(plan, stop))
                    }
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (inspect, &plan.stamp, &plan.description, &plan.parent);
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_supported_group_variants_have_labels() {
        for category in ["distribution", "security"] {
            for scope in ["local", "global", "universal"] {
                let n = group_type(&json!({"category":category,"scope":scope})).unwrap();
                assert_eq!(n < 0, category == "security");
                assert!(group_label(n).is_some());
            }
        }
        for unsupported in [0, 1, 3, 7, 9, 16, 32, i32::MIN] {
            assert!(group_label(unsupported).is_none());
        }
    }
    #[test]
    fn only_validated_individual_changes_have_a_confirmation() {
        let ou = &active().scope;
        let req = json!({"action":"DirectoryGroup","operation":"groupDelete","object":{
            "kind":"group","dn":format!("CN=Lecture,{ou}"),"id":"44444444-2222-4333-8444-555555555555",
            "parent":ou,"parentId":"aaaaaaaa-2222-4333-8444-555555555555","name":"Lecture",
            "account":"g-lecture","groupType":2,"description":"","stamp":"bbbbbbbb-2222-4333-8444-555555555555:9"}});
        assert!(question(&req).unwrap().contains("autorisations"));
        for (key, value) in [
            ("id", json!("")),
            ("parentId", json!("")),
            ("parent", json!("OU=Autre")),
            ("dn", json!("CN=Lecture")),
            ("kind", json!("computer")),
            ("account", json!("DnsAdmins")),
            ("stamp", json!(":9")),
            ("groupType", json!(1)),
            ("member", json!([])),
        ] {
            let mut bad = req.clone();
            bad["object"][key] = value;
            assert!(question(&bad).is_err(), "{key}");
        }
        let mut bad = req.clone();
        bad["action"] = json!("DirectoryGroupInspect");
        assert!(question(&bad).is_err());
    }
}
