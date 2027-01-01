//! Lecture avant création d’un compte, ajout unique et relecture par GUID.
use super::group_lifecycle::{add_fields, cancelled, exists, literal, one, parent};
use super::*;
use crate::directory::arrival::{twin_ids, Plan, MAX_TWINS};

type Check<'a> = dyn Fn() -> Result<()> + 'a;
const TAKEN: &str = "Cet identifiant est déjà pris dans le domaine. Aucun compte créé.";
const SAME_LOGIN: &str = "Ce nom de connexion est déjà pris dans le domaine. Aucun compte créé.";
const SAME_NAME: &str = "Ce nom est déjà utilisé dans cette unité. Aucun compte créé.";
const CHANGED: &str = "Les homonymes ont changé depuis la vérification. Vérifiez à nouveau avant de créer. Aucun compte créé.";
const STALE: &str = "L’unité ou le compte a changé. Recommencez la vérification.";
/// Compte ordinaire désactivé. Sans cette valeur, l’annuaire ajouterait « mot de passe facultatif ».
const DISABLED: u32 = 0x200 | 2;

/// L’identifiant et le nom de connexion sont uniques dans le domaine, pas dans la seule unité gérée.
fn available(session: &Session, plan: &Plan, check: &Check<'_>) -> Result<()> {
    let root = &active().root;
    for (base, scope, filter, reason) in [
        (root, LDAP_SCOPE_SUBTREE, format!("(sAMAccountName={})", literal(&plan.account)), TAKEN),
        (root, LDAP_SCOPE_SUBTREE, format!("(userPrincipalName={})", literal(&plan.upn)), SAME_LOGIN),
        (&plan.parent, LDAP_SCOPE_ONELEVEL, format!("(name={})", literal(&plan.name)), SAME_NAME),
    ] {
        if exists(session, base, &filter, scope, check)? {
            return Err(reason.into());
        }
    }
    Ok(())
}

/// Personnes de même prénom et nom, ou de même nom affiché, dans tout le domaine.
fn twins(session: &Session, plan: &Plan, check: &Check<'_>) -> Result<Vec<Value>> {
    let (name, given, surname) = (literal(&plan.name), literal(&plan.given), literal(&plan.surname));
    let filter = format!("(&(objectCategory=person)(objectClass=user)(|(name={name})(displayName={name})(&(givenName={given})(sn={surname}))))");
    let mut found = Vec::new();
    let keys = ["name", "sAMAccountName", "distinguishedName", "userAccountControl", "objectGUID"];
    session.visit(&active().root, &filter, &keys, LDAP_SCOPE_SUBTREE, check, |entry| {
        if found.len() == MAX_TWINS {
            return Err("Plus de 20 personnes portent ce nom. Précisez le nom affiché.".into());
        }
        let dn = entry.get("distinguishedName")?;
        let flags = entry.get("userAccountControl")?.parse::<u32>().ok();
        // Hors du périmètre géré, l’existence suffit : ni nom, ni unité ne sont montrés.
        found.push(if browse::in_scope(&dn, true) {
            json!({"id":browse::guid(entry.guid()?),"name":entry.get("name")?,"account":entry.get("sAMAccountName")?,"dn":dn,"enabled":flags.map(|f| f & 2 == 0)})
        } else {
            json!({"outside":true})
        });
        Ok(true)
    })?;
    Ok(found)
}

fn preflight(session: &Session, plan: &Plan, check: &Check<'_>) -> Data {
    available(session, plan, check)?;
    let id = parent(session, &plan.parent, &plan.parent_id, Some("user"), check)?;
    Ok(json!({"parentId":id,"twins":twins(session, plan, check)?}))
}

pub(in crate::directory) fn inspect(plan: &Plan, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    cancelled(stop)?;
    preflight(&Session::open()?, plan, &|| cancelled(stop))
}

struct Created {
    id: String,
    flags: u32,
    /// Attributs copiés dont la valeur relue diffère.
    gaps: Vec<&'static str>,
}

fn created(session: &Session, plan: &Plan) -> Result<Created> {
    let mut keys = vec!["distinguishedName", "objectGUID", "sAMAccountName", "userPrincipalName", "userAccountControl"];
    keys.extend(plan.fields.iter().map(|f| f.0));
    one(session, &plan.dn, "(&(objectCategory=person)(objectClass=user))", &keys, &|| Ok(()), |e| {
        if !e.dn()?.eq_ignore_ascii_case(&plan.dn)
            || e.get("sAMAccountName")? != plan.account
            || e.get("userPrincipalName")? != plan.upn
        {
            return Err(STALE.into());
        }
        Ok(Created {
            id: browse::guid(e.guid()?),
            flags: e.get("userAccountControl")?.parse().map_err(|_| STALE)?,
            gaps: plan
                .fields
                .iter()
                .filter(|(attribute, value)| !e.get(attribute).is_ok_and(|v| v == *value))
                .map(|(attribute, _)| *attribute)
                .collect(),
        })
    })
}

fn outcome(status: u32, verify: impl FnOnce() -> Result<Created>) -> Data {
    match status {
        0 => (),
        68 => return Err("Ce nom ou cet identifiant vient d’être pris. Aucun compte créé.".into()),
        32 => return Err(STALE.into()),
        49 | 50 => return Err("Active Directory a refusé la création au compte actif.".into()),
        16 | 17 | 19 | 20 | 21 | 34 | 53 | 64 | 65 | 66 | 67 | 69 => return Err("Active Directory a refusé la création. Vérifiez le nom, l’identifiant et les règles du domaine.".into()),
        _ => return Ok(json!({"verified":false,"message":"Réponse indéterminée. Cherchez le compte dans l’unité avant toute nouvelle demande."})),
    }
    let Ok(made) = verify() else {
        return Ok(json!({"verified":false,"message":"Création acceptée par l’annuaire, relecture non concluante. Cherchez le compte dans l’unité sans relancer la création."}));
    };
    if made.flags & DISABLED != DISABLED {
        return Ok(json!({"verified":false,"id":made.id,"message":"Le compte est créé, mais il n’est pas désactivé. Ouvrez sa fiche et désactivez-le avant de continuer."}));
    }
    let mut message = String::from("Création vérifiée. Le compte est désactivé, sans mot de passe ni groupe ajouté.");
    let optional = made.flags & 0x20 != 0;
    if optional {
        message.push_str(" Anomalie : l’annuaire l’a marqué « mot de passe facultatif ». Corrigez cette option depuis sa fiche avant de le réactiver.");
    }
    if !made.gaps.is_empty() {
        let labels: Vec<_> = crate::directory::arrival::copied()
            .filter(|f| made.gaps.contains(&f.2))
            .map(|f| f.1)
            .collect();
        message.push_str(&format!(" À contrôler, la valeur relue diffère : {}.", labels.join(", ")));
    }
    Ok(json!({"verified":true,"id":made.id,"anomaly":optional || !made.gaps.is_empty(),"message":message}))
}

pub(in crate::directory) fn run(plan: &Plan, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    cancelled(stop)?;
    let _guard = system::lock("Move")?;
    let session = Session::open()?;
    let seen = preflight(&session, plan, &|| cancelled(stop))?;
    if twin_ids(&seen)? != plan.twins {
        return Err(CHANGED.into());
    }
    cancelled(stop)?;
    let flags = DISABLED.to_string();
    let mut fields = vec![
        ("objectClass", "user"),
        ("cn", plan.name.as_str()),
        ("sAMAccountName", plan.account.as_str()),
        ("userPrincipalName", plan.upn.as_str()),
        ("givenName", plan.given.as_str()),
        ("sn", plan.surname.as_str()),
        ("displayName", plan.name.as_str()),
        ("userAccountControl", flags.as_str()),
    ];
    fields.extend(plan.fields.iter().map(|(attribute, value)| (*attribute, value.as_str())));
    outcome(add_fields(&session, &plan.dn, &fields), || created(&session, plan))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(flags: u32, gaps: Vec<&'static str>) -> Result<Created> {
        Ok(Created { id: "aaaaaaaa-2222-4333-8444-555555555555".into(), flags, gaps })
    }

    #[test]
    fn une_creation_ne_se_dit_verifiee_que_compte_relu_et_desactive() {
        let ok = outcome(0, || made(514, vec![])).unwrap();
        assert!(ok["verified"] == true && ok["anomaly"] == false);
        // 546 : la valeur que l’annuaire pose seul quand on ne la donne pas.
        let odd = outcome(0, || made(546, vec!["title"])).unwrap();
        assert!(odd["verified"] == true && odd["anomaly"] == true);
        for word in ["mot de passe facultatif", "Fonction"] {
            assert!(field(&odd, "message").contains(word), "{odd}");
        }
        assert_eq!(outcome(0, || made(512, vec![])).unwrap()["verified"], false);
        assert_eq!(outcome(0, || Err(STALE.into())).unwrap()["verified"], false);
        assert_eq!(outcome(81, || unreachable!()).unwrap()["verified"], false);
        for refused in [19, 32, 50, 53, 68] {
            assert!(outcome(refused, || unreachable!()).is_err());
        }
    }
}
