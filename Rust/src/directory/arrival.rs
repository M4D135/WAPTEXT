//! Création d’un compte utilisateur, toujours désactivé, sans mot de passe ni groupe.
//! Même contrat que la création d’un groupe : une unité relue, un aperçu en lecture
//! seule, puis une écriture unique dont la demande entière est vérifiée de nouveau.
use super::{account_edit::FIELDS, browse, field, json, membership, permitted, split_dn};
use super::{active, group_lifecycle::{guid, safe, segment}, Data, Directory, Result, Value};

const INVALID: &str = "Demande de création non vérifiable. Recommencez la vérification.";
const BAD_NAME: &str = "Indiquez un prénom, un nom et un nom affiché de 1 à 64 caractères. Lettres, chiffres, espaces, apostrophes, parenthèses, points et tirets sont acceptés.";
const BAD_ACCOUNT: &str = "Choisissez un identifiant de 1 à 20 caractères. Lettres sans accent, chiffres, point, tiret et soulignement sont acceptés.";
const BAD_UNIT: &str = "Un compte se crée dans une unité d’organisation gérée, choisie dans l’arbre.";

/// Ce qui peut venir d’un modèle. Ni groupe, ni option de compte, ni coordonnée personnelle.
const COPIED: [&str; 8] = ["title", "department", "company", "office", "street", "city", "region", "postal"];

/// Clé, libellé, attribut et longueur admise de chaque champ repris d’un modèle.
pub(crate) fn copied() -> impl Iterator<Item = (&'static str, &'static str, &'static str, usize)> {
    COPIED
        .iter()
        .filter_map(|key| FIELDS.iter().find(|f| f.0 == *key))
        .map(|f| (f.0, f.1, f.2, f.3))
        .chain([("manager", "Responsable", "manager", 4096)])
}

#[derive(Debug)]
pub(crate) struct Plan {
    pub(super) name: String,
    pub(super) given: String,
    pub(super) surname: String,
    pub(super) account: String,
    pub(super) upn: String,
    pub(super) parent: String,
    pub(super) parent_id: String,
    pub(super) dn: String,
    /// GUID des homonymes vus à l’aperçu. Hors périmètre, seule l’existence est connue.
    pub(super) twins: Vec<Option<String>>,
    /// Attribut et valeur, dans l’ordre de `copied`.
    pub(super) fields: Vec<(&'static str, String)>,
}

/// Domaine de connexion : celui du modèle, sinon celui de l’annuaire géré.
pub(crate) fn suffix(model: &str) -> String {
    let own = model.rsplit_once('@').map(|(_, s)| s).filter(|s| domain(s));
    own.map(str::to_string).unwrap_or_else(|| {
        let parts: Vec<_> = active()
            .root
            .split(',')
            .filter_map(|p| p.trim().get(3..))
            .map(str::to_string)
            .collect();
        parts.join(".")
    })
}

fn domain(s: &str) -> bool {
    s.len() <= 255
        && s.split('.').all(|label| {
            !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl Plan {
    fn parse(req: &Value, inspect: bool) -> Result<Self> {
        permitted(false)?;
        let action = if inspect { "DirectoryArrivalInspect" } else { "DirectoryArrival" };
        let o = &req["object"];
        if req["action"] != action
            || req["operation"] != "accountCreate"
            || req.as_object().map(|m| m.len()) != Some(3)
            || o.as_object().map(|m| m.len()) != Some(12)
            || o["kind"] != "user"
            || o["id"] != ""
        {
            return Err(INVALID.into());
        }
        let get = |key: &str| o[key].as_str().map(str::to_string).ok_or(INVALID);
        let (name, given, surname) = (get("name")?, get("given")?, get("surname")?);
        let person = |s: &str| segment(s, true) && s == s.trim();
        if !person(&name) || !person(&given) || !person(&surname) {
            return Err(BAD_NAME.into());
        }
        let account = get("account")?;
        if !segment(&account, false) || !account.is_ascii() || account.len() > 20 {
            return Err(BAD_ACCOUNT.into());
        }
        let upn = get("upn")?;
        if !upn.strip_prefix(&account).and_then(|s| s.strip_prefix('@')).is_some_and(domain) {
            return Err(INVALID.into());
        }
        let (dn, parent, parent_id) = (get("dn")?, get("parent")?, get("parentId")?);
        if dn != format!("CN={name},{parent}")
            || split_dn(&dn).is_none_or(|(_, ou)| ou != parent)
            || !browse::in_scope(&dn, true)
            || !safe(&dn, 4096)
            || !parent.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
            || !(guid(&parent_id) || inspect && parent_id.is_empty() && parent.eq_ignore_ascii_case(&active().scope))
        {
            return Err(BAD_UNIT.into());
        }
        let given_fields = o["fields"].as_object().ok_or(INVALID)?;
        let mut fields = Vec::new();
        for (key, _, attribute, max) in copied() {
            let Some(value) = given_fields.get(key) else { continue };
            let value = value.as_str().ok_or(INVALID)?;
            if value.is_empty()
                || value != value.trim()
                || !safe(value, max)
                || key == "manager" && !browse::in_scope(value, true)
            {
                return Err(INVALID.into());
            }
            fields.push((attribute, value.to_string()));
        }
        if fields.len() != given_fields.len() {
            return Err(INVALID.into());
        }
        let twins: Vec<Option<String>> = serde_json::from_value(o["twins"].clone()).map_err(|_| INVALID)?;
        if twins.len() > MAX_TWINS || inspect && !twins.is_empty() || twins.iter().flatten().any(|id| !guid(id)) {
            return Err(INVALID.into());
        }
        Ok(Self {
            name,
            given,
            surname,
            account,
            upn,
            parent,
            parent_id,
            dn,
            twins,
            fields,
        })
    }
}

pub(super) const MAX_TWINS: usize = 20;

/// L’ordre de réponse peut changer sans qu’un seul compte ait été remplacé.
pub(super) fn twin_ids(seen: &Value) -> Result<Vec<Option<String>>> {
    let mut ids = Vec::new();
    for row in seen["twins"].as_array().ok_or(INVALID)? {
        if row["outside"] == true {
            ids.push(None);
        } else {
            let id = field(row, "id");
            if !guid(id) {
                return Err(INVALID.into());
            }
            ids.push(Some(id.to_ascii_lowercase()));
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

/// Relit l’unité, l’identifiant et les homonymes. Rend la demande à confirmer et les homonymes.
pub(crate) fn preview(mut req: Value, read: &mut dyn FnMut(&Value) -> Data) -> Result<(Value, Value)> {
    let plan = Plan::parse(&req, true)?;
    let seen = read(&req)?;
    let id = field(&seen, "parentId");
    if !plan.parent_id.is_empty() && !plan.parent_id.eq_ignore_ascii_case(id) {
        return Err(INVALID.into());
    }
    req["object"]["parentId"] = json!(id);
    req["object"]["twins"] = json!(twin_ids(&seen)?);
    req["action"] = json!("DirectoryArrival");
    Plan::parse(&req, false)?;
    Ok((req, seen["twins"].clone()))
}

pub(crate) fn question(req: &Value) -> Result<String> {
    let plan = Plan::parse(req, false)?;
    let twins = match plan.twins.len() {
        0 => String::new(),
        1 => "\n\nUne personne porte déjà ce nom dans l’annuaire. Vérifiez qu’il ne s’agit pas de la même.".into(),
        n => format!("\n\n{n} personnes portent déjà ce nom dans l’annuaire. Vérifiez qu’il ne s’agit pas de la même."),
    };
    Ok(format!(
        "Créer le compte désactivé « {} » ({}) ?\n{}{twins}\n\nLe compte sera créé sans mot de passe et sans groupe. Personne ne pourra s’en servir avant sa réactivation, qui se confirme à part.",
        plan.name, plan.account, plan.dn
    ))
}

impl Directory {
    pub(crate) fn inspect_arrival(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.arrival_operation(&Plan::parse(req, true)?, true, stop)
    }
    pub(super) fn create_account(&mut self, req: &Value, item: Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.clear_plans();
        let plan = Plan::parse(req, false)?;
        self.recorded(item, |directory| directory.arrival_operation(&plan, false, stop))
    }
    fn arrival_operation(&self, plan: &Plan, inspect: bool, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            use super::{journal, ldap::arrival, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                system::with_user(credential, || {
                    if inspect {
                        arrival::inspect(plan, stop)
                    } else {
                        journal::classify_change(arrival::run(plan, stop))
                    }
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (inspect, &plan.given, &plan.surname, &plan.upn, &plan.parent, &plan.fields);
            Err(super::WINDOWS.into())
        }
    }
}

/// Un groupe réservé ou protégé n’est jamais proposé depuis un modèle.
pub(crate) fn offered(group: &Value) -> bool {
    !membership::reserved_group(field(group, "name"), field(group, "account"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Value {
        let ou = &active().scope;
        json!({"action":"DirectoryArrival","operation":"accountCreate","object":{
            "kind":"user","id":"","name":"Zoé Essai","given":"Zoé","surname":"Essai","account":"zoe.essai",
            "upn":format!("zoe.essai@{}", suffix("")),"parent":ou,"parentId":"aaaaaaaa-2222-4333-8444-555555555555",
            "dn":format!("CN=Zoé Essai,{ou}"),"twins":[],"fields":{"title":"Assistante"}}})
    }

    #[test]
    fn seule_une_demande_entiere_et_bornee_se_confirme() {
        let ok = request();
        assert!(question(&ok).unwrap().contains("désactivé"));
        for (key, value) in [
            ("kind", json!("computer")),
            ("id", json!("aaaaaaaa-2222-4333-8444-555555555556")),
            ("name", json!("Zoé, Essai")),
            ("given", json!(" ")),
            ("surname", json!("a*b")),
            ("account", json!("zoé.essai")),
            ("account", json!("identifiant.bien.trop.long")),
            ("upn", json!("autre@wxdemo.local")),
            ("upn", json!("zoe.essai@")),
            ("parent", json!("OU=Ailleurs,DC=x")),
            ("parentId", json!("")),
            ("dn", json!("CN=Autre")),
            ("twins", Value::Null),
            ("twins", json!(1)),
            ("twins", json!(["inconnu"])),
            ("twins", json!(vec![Value::Null; MAX_TWINS + 1])),
            ("fields", json!({"userAccountControl":"512"})),
            ("fields", json!({"memberOf":"CN=x"})),
            ("fields", json!({"title":""})),
            ("fields", json!({"title":"x".repeat(65)})),
            ("fields", json!({"manager":"CN=Dehors,DC=x"})),
            ("password", json!("x")),
        ] {
            let mut bad = ok.clone();
            bad["object"][key] = value.clone();
            assert!(question(&bad).is_err(), "{key} {value}");
        }
        let mut twins = ok.clone();
        twins["object"]["twins"] = json!([null, "aaaaaaaa-2222-4333-8444-555555555556"]);
        assert!(question(&twins).unwrap().contains("2 personnes portent déjà ce nom"));
    }

    #[test]
    fn les_homonymes_ne_dependent_pas_de_l_ordre_et_le_hors_perimetre_reste_anonyme() {
        let local = json!({"id":"aaaaaaaa-2222-4333-8444-555555555556"});
        let dehors = json!({"outside":true});
        let ids = twin_ids(&json!({"twins":[local,dehors]})).unwrap();
        assert_eq!(ids, twin_ids(&json!({"twins":[dehors,local]})).unwrap());
        assert_eq!(ids, vec![None, Some("aaaaaaaa-2222-4333-8444-555555555556".to_owned())]);
        assert!(twin_ids(&json!({"twins":[{}]})).is_err());
    }

    #[test]
    fn le_domaine_de_connexion_vient_du_modele_puis_de_l_annuaire() {
        assert_eq!(suffix("a.b@exemple.test"), "exemple.test");
        assert!(domain(&suffix("sans-domaine")) && suffix("sans-domaine").contains('.'));
        assert_eq!(suffix("a@mauvais domaine"), suffix(""));
    }
}
