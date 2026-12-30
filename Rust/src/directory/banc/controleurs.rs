//! Localisateur, services et réplication des contrôleurs fictifs. Chaque
//! lecture rend l’état préparé par l’essai et ne le modifie jamais.
use super::annuaire;
use crate::directory::Result;
use serde_json::{json, Value};

pub(crate) fn pdc(domaine: &str) -> Option<String> {
    annuaire::present()
        .then(|| {
            annuaire::avec(|a| {
                a.pdc
                    .clone()
                    .filter(|_| domaine.eq_ignore_ascii_case(&a.domaine))
            })
        })
        .flatten()
}
pub(crate) fn locate(
    domaine: &str,
    check: &dyn Fn() -> Result<()>,
) -> Result<(Vec<String>, bool)> {
    check()?;
    if !annuaire::present() {
        return Ok((vec![], false));
    }
    Ok(annuaire::avec(|a| {
        assert_eq!(domaine, a.domaine);
        (a.controleurs.iter().map(|c| c.nom.clone()).collect(), true)
    }))
}
pub(crate) fn services(dc: &str, check: &dyn Fn() -> Result<()>) -> Result<Vec<Value>> {
    check()?;
    Ok(annuaire::avec(|a| {
        a.controleurs
            .iter()
            .find(|c| c.nom == dc)
            .map(|c| {
                c.services
                    .iter()
                    .map(|(nom, etat)| json!({"name":nom,"status":etat}))
                    .collect()
            })
            .unwrap_or_default()
    }))
}
pub(crate) fn replication(dc: &str) -> Value {
    annuaire::avec(|a| {
        a.controleurs
            .iter()
            .find(|c| c.nom == dc)
            .and_then(|c| c.voisins.clone())
            .map_or(Value::Null, Value::Array)
    })
}
