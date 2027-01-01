//! Lecture ciblée des règles de mot de passe et des liens des unités parentes.
//! Aucune recherche libre. Les seuls chemins hors périmètre possibles sont
//! des objets de stratégie du domaine actif référencés par l’annuaire.
use super::{
    active, browse,
    group_lifecycle::{guid, safe},
    json, membership, permitted, split_dn, Data, Directory, Result, Value,
};
#[cfg(any(windows, test))]
use super::unit;

pub(crate) const LIMIT: usize = 16;
pub(crate) const LEVELS: usize = 6;
pub(super) const STALE: &str =
    "La stratégie n’a pas pu être reliée à cette fiche. Relisez la fiche du compte.";

const UNREAD: &str = "Cette unité a changé ou ses liens ne sont pas lisibles avec ce compte. Actualisez sa branche.";

/// Une unité à lire, ou deux à comparer. Le chemin et l’identifiant viennent de l’arbre lu.
fn units_asked(req: &Value) -> Result<Vec<(&str, &str)>> {
    permitted(false)?;
    let rows = req["units"].as_array().filter(|v| (1..=2).contains(&v.len())).ok_or(UNREAD)?;
    let read = |v: &Value| v.as_object().is_some_and(|o| o.len() == 2);
    let units: Vec<_> = rows.iter().map(|v| (super::field(v, "id"), super::field(v, "dn"))).collect();
    let unit = |(id, dn): &(&str, &str)| {
        guid(id) && dn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU=")) && browse::in_scope(dn, false)
    };
    if req.as_object().map(|m| m.len()) != Some(2)
        || !rows.iter().all(read)
        || !units.iter().all(unit)
        || units.len() == 2 && units[0].0.eq_ignore_ascii_case(units[1].0)
    {
        return Err(UNREAD.into());
    }
    Ok(units)
}

/// Une unité : ses liens dans l’ordre de force. Deux : leurs écarts.
#[cfg(any(windows, test))]
fn present(units: &[(&str, &str)], read: &[Value]) -> Data {
    if read.len() != units.len() || units.iter().zip(read).any(|((id, _), v)| v["unit"] != **id) {
        return Err(UNREAD.into());
    }
    let mut out = match read {
        [one] => {
            let u = unit::read(one);
            json!({"lines":u.lines.iter().map(unit::Line::json).collect::<Vec<_>>(),"gaps":u.gaps,"note":unit::NOTE})
        }
        [a, b] => unit::compare(a, b),
        _ => return Err(UNREAD.into()),
    };
    out["units"] = json!(units.iter().zip(read).map(|((id, _), v)| json!({"id":id,"name":v["name"]})).collect::<Vec<_>>());
    Ok(out)
}

fn target(req: &Value) -> Result<membership::Target<'_>> {
    permitted(false)?;
    if req.as_object().map(|m| m.len()) != Some(2) || req["action"] != "DirectoryPolicy" {
        return Err(STALE.into());
    }
    let t = membership::target(&req["object"])?;
    match t.kind {
        browse::Kind::Computer => permitted(true)?,
        browse::Kind::User => (),
        _ => return Err(STALE.into()),
    }
    Ok(t)
}

pub(crate) fn computer_in_scope(dn: &str, flags: u32) -> bool {
    permitted(true).is_ok()
        && browse::in_scope(dn, true)
        && super::beneath(dn, &active().parent)
        && account_type(browse::Kind::Computer, flags)
}

pub(super) fn account_type(kind: browse::Kind, flags: u32) -> bool {
    flags & 0x0400_0000 == 0
        && matches!(
            (kind, flags & 0x3b00),
            (browse::Kind::User, 0x200) | (browse::Kind::Computer, 0x1000)
        )
}

pub(super) fn valid_pso(dn: &str) -> bool {
    safe(dn, 4096)
        && split_dn(dn).is_some_and(|(rdn, parent)| {
            browse::rdn_valid(rdn, true)
                && parent.eq_ignore_ascii_case(&format!(
                    "CN=Password Settings Container,CN=System,{}",
                    active().root
                ))
        })
}

// Une absence de msDS-ResultantPSO ne prouve pas sa lisibilité. La stratégie
// de domaine est alors une référence, sauf aux niveaux sans prise en charge PSO.
pub(super) fn source(pso: Option<&str>, level: Option<u32>) -> &'static str {
    match pso {
        Some(dn) if valid_pso(dn) && !level.is_some_and(|n| n < 3) => "pso",
        Some("") if level.is_some_and(|n| n < 3) => "domain",
        Some("") => "reference",
        _ => "unknown",
    }
}

pub(super) fn duration(raw: &str, maximum: bool) -> Option<String> {
    let ticks = raw.parse::<i64>().ok()?;
    if maximum && matches!(ticks, 0 | i64::MIN) {
        return Some("Sans limite".into());
    }
    if ticks > 0 || ticks == i64::MIN || ticks % 10_000_000 != 0 {
        return None;
    }
    let seconds = -ticks / 10_000_000;
    Some(if seconds == 0 {
        "Aucun délai".into()
    } else if seconds % 86400 == 0 {
        format!("{} j", seconds / 86400)
    } else if seconds % 3600 == 0 {
        format!("{} h", seconds / 3600)
    } else if seconds % 60 == 0 {
        format!("{} min", seconds / 60)
    } else {
        format!("{seconds} s")
    })
}

pub(super) fn rules(pso: bool, values: &[String; 5]) -> Value {
    let number = |i: usize| values[i].parse::<u16>().ok();
    let complexity = if pso {
        match values[4].to_ascii_lowercase().as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    } else {
        values[4].parse::<u32>().ok().map(|flags| flags & 1 != 0)
    };
    json!({"minimum":number(0),"history":number(1),"age":duration(&values[2],false),"maximum":duration(&values[3],true),"complexity":complexity})
}

#[derive(Debug, PartialEq)]
pub(super) struct Link {
    pub(super) id: String,
    pub(super) dn: String,
    pub(super) enabled: bool,
    pub(super) enforced: bool,
}

// Reconstituer les DN depuis des GUID valides. Une URL, un serveur,
// un autre domaine ou une syntaxe partielle ne sont jamais résolus.
// Le dernier lien de l’attribut est le plus fort : au-delà de la limite, ce
// sont les premiers qui manquent.
pub(super) fn links(mut raw: &str) -> Option<(Vec<Link>, bool)> {
    if raw.len() > 16_384 || raw.chars().any(char::is_control) {
        return None;
    }
    let mut found = Vec::new();
    while !raw.is_empty() {
        let (part, rest) = raw.strip_prefix('[')?.split_once(']')?;
        let (path, options) = part.rsplit_once(';')?;
        if !path.get(..7)?.eq_ignore_ascii_case("LDAP://") {
            return None;
        }
        let (rdn, parent) = split_dn(&path[7..])?;
        let id = rdn.get(4..)?.strip_suffix('}')?;
        if !rdn.get(..4)?.eq_ignore_ascii_case("CN={")
            || !guid(id)
            || !parent.eq_ignore_ascii_case(&format!("CN=Policies,CN=System,{}", active().root))
            || !matches!(options, "0" | "1" | "2" | "3")
        {
            return None;
        }
        let dn = format!("CN={{{id}}},CN=Policies,CN=System,{}", active().root);
        found.push(Link {
            id: id.to_ascii_lowercase(),
            dn,
            enabled: matches!(options, "0" | "2"),
            enforced: matches!(options, "2" | "3"),
        });
        raw = rest;
    }
    let extra = found.len().saturating_sub(LIMIT);
    found.drain(..extra);
    Some((found, extra > 0))
}

// Lecture du conteneur le plus proche vers la racine gérée. Une unité
// illisible n'autorise aucune déduction sur les liens hérités de plus haut.
#[cfg(any(test, windows))]
pub(super) fn units(dn: &str) -> (Vec<&str>, bool) {
    let mut list = Vec::new();
    let mut child = dn;
    while let Some((_, parent)) = split_dn(child) {
        if !parent
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("OU="))
            || !browse::in_scope(parent, false)
        {
            break;
        }
        if list.len() == LEVELS {
            return (list, true);
        }
        list.push(parent);
        if parent.eq_ignore_ascii_case(&active().scope) {
            break;
        }
        child = parent;
    }
    (list, false)
}

#[cfg(any(test, windows))]
pub(super) fn inheritance(mut levels: Vec<Value>, limited: bool) -> Value {
    if levels.is_empty() {
        return Value::Null;
    }
    let mut allowed = Some(true);
    for level in &mut levels {
        if !level.is_object() {
            *level = json!({"unavailable":true});
        }
        level["passes"] = json!(allowed);
        allowed = match (allowed, level["inherit"].as_bool()) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        };
    }
    let mut first = levels.remove(0);
    first["parents"] = json!(levels);
    first["limited"] = json!(limited);
    first
}

impl Directory {
    fn read_units(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        let units = units_asked(req)?;
        #[cfg(any(windows, test))]
        {
            use super::{ldap, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                let read = system::with_user(credential, || ldap::policy::units(&units, stop))?;
                present(&units, &read)
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (units, stop);
            Err(super::WINDOWS.into())
        }
    }
    pub(crate) fn read_policy(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        if req.get("units").is_some() {
            return self.read_units(req, stop);
        }
        let user = target(req)?;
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
                system::with_user(credential, || ldap::policy::read(&user, stop))
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = user;
            Err(super::WINDOWS.into())
        }
    }
    /// Liens des unités d’un poste désigné par son nom, retrouvé comme pour sa fiche.
    pub(crate) fn machine_policy(&self, name: &str, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        permitted(true)?;
        let name = super::target(name)?;
        #[cfg(any(windows, test))]
        {
            use super::{ldap, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                system::with_user(credential, || ldap::policy::machine(&name, stop))
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (name, stop);
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn computer_policy_is_restricted_to_workstations_and_the_existing_detail_contract() {
        use browse::Kind;
        assert!(account_type(Kind::User, 0x200));
        assert!(account_type(Kind::Computer, 0x1002));
        for other in [0x200, 0x2000, 0x1200, 0x0400_1000, 0] {
            assert!(!account_type(Kind::Computer, other));
        }
        let mut req = json!({"action":"DirectoryPolicy","object":{"id":"11111111-2222-4333-8444-555555555555",
        "name":"Poste","account":"Poste$","kind":"computer","dn":format!("CN=Poste,{}",active().parent)}});
        assert!(target(&req).is_ok());
        req["object"]["account"] = json!("Utilisateur");
        assert!(target(&req).is_err());
        req["object"]["kind"] = json!("group");
        assert!(target(&req).is_err());
    }
    #[test]
    fn pso_absence_does_not_confirm_domain_defaults() {
        let dn = format!(
            "CN=Courte,CN=Password Settings Container,CN=System,{}",
            active().root
        );
        assert_eq!(source(Some(&dn), Some(7)), "pso");
        assert_eq!(source(Some(""), Some(2)), "domain");
        assert_eq!(source(Some(""), Some(7)), "reference");
        assert_eq!(source(None, Some(7)), "unknown");
        assert_eq!(
            source(Some("CN=Autre,DC=example,DC=test"), Some(7)),
            "unknown"
        );
        assert_eq!(source(Some(&dn), Some(1)), "unknown");
        assert_eq!(source(Some(&format!("CN=Autre,{dn}")), None), "unknown");
    }
    #[test]
    fn durations_and_missing_fields_are_not_defaults() {
        let raw = ["12", "24", "-864000000000", "-25920000000000", "17"].map(String::from);
        let domain = rules(false, &raw);
        assert_eq!(domain["complexity"], true);
        assert_eq!(domain["age"], "1 j");
        assert_eq!(domain["maximum"], "30 j");
        assert!(rules(true, &raw)["complexity"].is_null());
        let missing = rules(true, &Default::default());
        assert!(missing.as_object().unwrap().values().all(Value::is_null));
        assert_eq!(
            duration("-9223372036854775808", true).as_deref(),
            Some("Sans limite")
        );
        for value in ["-9223372036854775808", "1000", "-1", ""] {
            assert!(duration(value, false).is_none())
        }
    }
    #[test]
    fn inheritance_is_bounded_and_unknown_when_an_intermediate_unit_is_unreadable() {
        let dn = format!(
            "CN=Essai,{}{}",
            "OU=Local,".repeat(LEVELS + 1),
            active().scope
        );
        let (units, limited) = units(&dn);
        assert!(
            limited && units.len() == LEVELS && units.iter().all(|v| browse::in_scope(v, false))
        );
        let tree = inheritance(
            vec![
                json!({"inherit":true}),
                Value::Null,
                json!({"inherit":false}),
                json!({"inherit":true}),
            ],
            true,
        );
        assert_eq!(tree["parents"][0]["unavailable"], true);
        assert!(tree["parents"][1]["passes"].is_null());
        assert_eq!(tree["parents"][2]["passes"], false);
        assert_eq!(tree["limited"], true);
        assert!(!tree.to_string().contains("OU="));
        assert!(inheritance(Vec::new(), false).is_null());
    }

    #[test]
    fn only_direct_local_policy_guids_can_be_resolved() {
        let item = format!(
            "[LDAP://cn={{11111111-2222-4333-8444-555555555555}},cn=policies,cn=system,{};2]",
            active().root
        );
        // Le premier lien, le plus faible, est celui qui manque.
        let weak = item.replace(";2]", ";1]");
        let (list, more) = links(&(weak + &item.repeat(LIMIT))).unwrap();
        assert!(more && list.len() == LIMIT && list[0].enabled && list[0].enforced);
        assert!(!links(&item.repeat(LIMIT)).unwrap().1);
        assert!(!links(&item.replace(";2]", ";1]")).unwrap().0[0].enabled);
        for bad in [
            item.replace("LDAP://", "LDAP://host/"),
            item.replace(";2]", ";9]"),
            item.replace(&active().root, "DC=other,DC=test"),
            item.replace("cn=policies", "cn=unknown"),
            item.replace("11111111", "*"),
            "x".repeat(16_385),
        ] {
            assert!(links(&bad).is_none())
        }
    }

    #[test]
    fn deux_unites_distinctes_du_perimetre_et_rien_d_autre() {
        let id = |n: u32| format!("{n:08}-2222-4333-8444-555555555555");
        let one = |n: u32| json!({"id":id(n),"dn":format!("OU=U{n},{}",active().scope)});
        let ask = |units: Value| json!({"action":"DirectoryPolicy","units":units});
        assert_eq!(units_asked(&ask(json!([one(1), one(2)]))).unwrap().len(), 2);
        let mut outside = one(1);
        outside["dn"] = json!("OU=Ailleurs,DC=autre,DC=test");
        let mut account = one(1);
        account["dn"] = json!(format!("CN=Compte,{}", active().scope));
        let mut extra = ask(json!([one(1)]));
        extra["server"] = json!("x");
        for bad in [ask(json!([])), ask(json!([one(1), one(1)])), ask(json!([one(1), one(2), one(3)])),
            ask(json!([outside])), ask(json!([account])), extra] {
            assert!(units_asked(&bad).is_err(), "{bad}");
        }
        // Une autre unité recréée au même chemin ne prête pas ses liens.
        let asked = one(1);
        let asked = [(asked["id"].as_str().unwrap(), asked["dn"].as_str().unwrap())];
        let mut read = json!({"unit":id(9),"name":"U1","entries":[],"partial":false,"inherit":true,"parents":[],"limited":false});
        assert!(present(&asked, &[read.clone()]).is_err());
        read["unit"] = json!(id(1));
        assert_eq!(present(&asked, &[read]).unwrap()["units"][0]["name"], "U1");
    }
}
