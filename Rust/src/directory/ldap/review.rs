//! Lecture de revue des comptes d’une branche, demandée par un clic. Elle ajoute
//! aux listes ce qui sert à les relire : responsable, nom principal de service,
//! protection, délégation et groupes. LDAP ne distingue pas une valeur absente
//! d’une valeur illisible : une absence n’est rendue que prouvée par les droits.
use super::super::{active, browse, field::Property, Data, Result, Value};
use super::{api::LDAP_SCOPE_SUBTREE, card, field, Entry, Session};
use serde_json::json;
use std::{
    collections::{BTreeSet, HashMap},
    time::{Duration, Instant},
};

pub(super) const KEYS: [&str; 7] = [
    "manager",
    "servicePrincipalName",
    "adminCount",
    "msDS-AllowedToDelegateTo",
    "primaryGroupID",
    "objectSid",
    "memberOf;range=0-499",
];
/// Nom rendu, attribut lu. Tous se prouvent absents de la même façon.
const FACTS: [(&str, &str); 4] = [
    ("manager", "manager"),
    ("spn", "servicePrincipalName"),
    ("admin", "adminCount"),
    ("constrained", "msDS-AllowedToDelegateTo"),
];
/// Au-delà, les absences restantes sont rendues comme non vérifiées.
const PROOFS: Duration = Duration::from_secs(20);

/// Ce que la ligne dit elle-même. `false` attend encore sa preuve.
pub(super) fn signals(entry: &Entry) -> Value {
    let rid = entry.get("primaryGroupID").unwrap_or_default();
    let sid = entry.bytes("objectSid").ok().flatten();
    let primary = sid.and_then(|sid| browse::identifiers::primary_sid(&sid, &rid));
    let (links, omitted) = entry.first_links("memberOf");
    let mut out = json!({
        "flags": entry.get("userAccountControl").ok().and_then(|v| v.parse::<u32>().ok()),
        "primary": match rid.as_str() { "" => Value::Null, "513" => json!("usual"), _ => json!("unusual") },
        "primaryPrivileged": primary.is_some_and(|sid| browse::identifiers::privileged(&sid)),
        "links": links.rows, "partial": links.partial && !omitted, "omitted": omitted,
    });
    for (key, attribute) in FACTS {
        out[key] = json!(entry.present(attribute));
    }
    // 0 signifie une protection retirée, pas une protection.
    out["admin"] = json!(entry.get("adminCount").is_ok_and(|v| v == "1"));
    out["adminRead"] = json!(entry.present("adminCount"));
    out
}

/// Groupes du périmètre avec leurs parents, puis preuve des absences.
pub(super) fn complete(session: &Session, mut answer: Value, check: &dyn Fn() -> Result<()>) -> Data {
    let mut groups = vec![];
    let mut known = HashMap::new();
    let mut parents: Vec<(card::Groups, bool)> = vec![];
    let keys = ["distinguishedName", "objectGUID", "objectSid", "adminCount", "memberOf;range=0-499"];
    session.visit(&active().scope, browse::Kind::Group.filter(), &keys, LDAP_SCOPE_SUBTREE, check, |e| {
        let dn = e.dn()?;
        if !browse::in_scope(&dn, true) {
            return Ok(true);
        }
        let sid = e.bytes("objectSid").ok().flatten();
        known.insert(dn.to_lowercase(), groups.len());
        groups.push(json!({"dn":dn,"id":browse::guid(e.guid()?),
            "sidRead":sid.as_ref().is_some_and(|sid| browse::identifiers::group_sid(sid)),
            "privileged":sid.as_ref().is_some_and(|sid| browse::identifiers::privileged(sid)),
            "adminMarker":e.get("adminCount").is_ok_and(|v| v == "1")}));
        parents.push(e.first_links("memberOf"));
        Ok(true)
    })?;
    let index = |dns: &[String]| dns.iter().filter_map(|dn| known.get(&dn.to_lowercase()).copied()).collect::<BTreeSet<_>>();
    let properties = super::account_edit::properties(session, &FACTS.map(|(_, name)| name), check)?;
    let connection = field::Connection::read(session, check)?;
    let started = Instant::now();
    let rights = |dn: &str, id: &str, kind| match &connection {
        Some(c) if started.elapsed() < PROOFS => field::Rights::read(c, session, dn, id, kind, check),
        _ => Ok(None),
    };
    // Seuls les groupes atteints par un compte comptent. Un lien parent caché
    // ou hors du périmètre empêche de conclure pour ces comptes.
    let mut reached = BTreeSet::new();
    let mut queue = Vec::new();
    for row in answer["rows"].as_array().into_iter().flatten() {
        let links: Vec<String> = serde_json::from_value(row["review"]["links"].clone()).unwrap_or_default();
        queue.extend(index(&links));
    }
    while let Some(i) = queue.pop() {
        if !reached.insert(i) {
            continue;
        }
        check()?;
        let (links, omitted) = &parents[i];
        let found = index(&links.rows);
        let listed = if *omitted {
            let (dn, id) = (super::super::field(&groups[i], "dn"), super::super::field(&groups[i], "id"));
            rights(dn, id, browse::Kind::Group)?.and_then(|r| r.readable(&Property::GROUPS)) == Some(true)
        } else {
            !links.partial
        };
        groups[i]["whole"] = json!(listed && found.len() == links.rows.len() && groups[i]["sidRead"] == true);
        groups[i]["parents"] = json!(found);
        queue.extend(found);
    }
    let mut unproven = 0;
    for row in answer["rows"].as_array_mut().into_iter().flatten() {
        check()?;
        let (dn, id) = (super::super::field(row, "dn").to_owned(), super::super::field(row, "id").to_owned());
        let rights = rights(&dn, &id, browse::Kind::User)?;
        unproven += usize::from(rights.is_none());
        let readable = |property: Option<&Property>| {
            rights.as_ref().zip(property).and_then(|(r, p)| r.readable(p)) == Some(true)
        };
        let review = &mut row["review"];
        let seen = review["adminRead"] == true;
        for (key, name) in FACTS {
            if review[key] == false && !(key == "admin" && seen) && !readable(properties.get(name)) {
                review[key] = Value::Null;
            }
        }
        let links: Vec<String> = serde_json::from_value(review["links"].take()).unwrap_or_default();
        let found = index(&links);
        let whole = found.len() == links.len();
        let listed = review["partial"] == false && (review["omitted"] == false || readable(Some(&Property::GROUPS)));
        review["groupsRead"] = json!(whole && listed);
        review["links"] = json!(found);
        if let Some(fields) = review.as_object_mut() {
            for key in ["partial", "omitted", "adminRead"] {
                fields.remove(key);
            }
        }
    }
    answer["groups"] = json!(groups);
    answer["unproven"] = json!(unproven);
    Ok(answer)
}
