//! Correspondance exacte dans les observations du relevé. Jamais de recherche
//! par nom d'affichage, de suppression du domaine ou d'interrogation AD.
use super::{json, Controller, Value};
use crate::queries::identity;
use std::collections::HashSet;

pub(super) fn permis(c: &Controller<'_>) -> bool {
    !c.off("Accueil") && !c.off("relations")
}
pub(super) fn compte(raw: &str) -> bool {
    crate::queries::compte_observe(raw)
        && raw.trim() == raw
        && !raw.contains('$')
        && raw
            .chars()
            .all(|c| c.is_alphanumeric() || "._-@'’\\".contains(c))
        && raw.chars().filter(|&c| c == '@').count() <= 1
        && (!raw.contains('@') || !raw.contains('\\'))
        && raw
            .split(['\\', '@'])
            .all(|p| p.chars().any(|c| c.is_alphanumeric()))
}
#[derive(Clone, Debug)]
pub(super) struct Fiche {
    pub index: usize,
    pub nom: String,
    pub id: String,
}
impl Fiche {
    pub fn valide(&self, c: &Controller<'_>) -> bool {
        permis(c)
            && c.session.hosts.get(self.index).is_some_and(|h| {
                h["uuid"] == self.id && h["name"] == self.nom && h["uuidIssue"].is_null()
            })
    }
    pub fn resume(&self) -> Value {
        json!({"id":self.id,"name":self.nom})
    }
}
pub(super) fn chercher(c: &Controller<'_>, user: &str) -> Option<Vec<Fiche>> {
    if !permis(c) || !compte(user) {
        return None;
    }
    let mut ids = HashSet::new();
    let mut doublons = HashSet::new();
    for h in c.session.hosts.iter() {
        let id = identity::key(h["uuid"].as_str().unwrap_or_default());
        if !ids.insert(id.clone()) {
            doublons.insert(id);
        }
    }
    let mut trouves = Vec::new();
    for (index, h) in c.session.hosts.iter().enumerate() {
        let observe = h["relationUsers"].as_array().is_some_and(|rows| {
            rows.iter().any(|r| {
                matches!(r["source"].as_str(), Some("connected" | "last"))
                    && r["account"]
                        .as_str()
                        .is_some_and(|a| a.eq_ignore_ascii_case(user))
            })
        });
        if !observe {
            continue;
        }
        let id = h["uuid"].as_str()?;
        let nom = h["name"].as_str()?;
        if identity::issue(id).is_some()
            || !h["uuidIssue"].is_null()
            || doublons.contains(&identity::key(id))
            || id.len() > 128
            || !id.is_ascii()
            || nom.is_empty()
            || nom.len() > 128
            || !nom
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || trouves.len() >= 32
        {
            return None;
        }
        trouves.push(Fiche {
            index,
            nom: nom.to_owned(),
            id: id.to_owned(),
        });
    }
    Some(trouves)
}
