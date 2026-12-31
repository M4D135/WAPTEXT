//! Localisateur, services, réplication et journal Sécurité des contrôleurs
//! fictifs. Chaque lecture rend l’état préparé par l’essai et ne le modifie jamais.
use super::annuaire;
use crate::directory::{lockouts, Data, Result};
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
/// Même tri, même période et même limite que la lecture Windows. Chaque ligne
/// passe par la projection livrée, qui refuse un autre compte.
pub(crate) fn read(
    dc: &str,
    sid: &[u8],
    jours: u64,
    echecs: bool,
    check: &dyn Fn() -> Result<()>,
) -> Data {
    check()?;
    let journal = annuaire::avec(|a| {
        let c = a.controleurs.iter().find(|c| c.nom == dc);
        c.and_then(|c| c.journal.clone())
    });
    let mut lignes = journal.ok_or("Accès refusé au journal Sécurité du contrôleur.")?;
    let age = |date: time::OffsetDateTime| (crate::clock::utc() - date).whole_seconds();
    lignes.retain(|e| {
        e.echec == echecs && e.sid == sid && (0..=jours as i64 * 86_400).contains(&age(e.date))
    });
    lignes.sort_by_key(|e| std::cmp::Reverse(e.date));
    let limite = lockouts::limit(echecs);
    let coupe = lignes.len() > limite;
    let attendu = lockouts::sid_text(sid)?;
    let rows = lignes
        .iter()
        .take(limite)
        .map(|e| {
            let ticks = annuaire::filetime(e.date) as u64;
            lockouts::event(&attendu, &lockouts::sid_text(&e.sid)?, ticks, &e.poste)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"source":dc,"rows":rows,"limited":coupe}))
}
