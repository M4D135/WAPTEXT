//! Contrats natifs des scénarios de recette de `docs/ANNUAIRE.md`,
//! joués sur le domaine fictif. Un fichier par scénario. Chaque essai part
//! d’un domaine neuf, passe par le vrai contrôleur et relit l’annuaire
//! directement, sans se fier au message affiché.
use super::{annuaire, annuaire::Panne, console::*, domaine::*};
use serde_json::{json, Value};
use std::time::Duration;

mod alignement;
mod appartenances;
mod arrivee;
mod attributs;
mod controleurs;
mod creation;
mod depart;
mod deplacement;
mod droits;
mod garde;
mod hygiene;
mod index;
mod inverse;
mod liens;
mod liste;
mod modifications;
mod options;
mod pannes;
mod privileges;
mod recherche;
mod retrait;
mod sauvegardes;
mod corbeille;
mod secrets;
mod strategies;
mod verrouillages;
mod voies;

/// Constat indépendant de la console.
fn constat(dn: &str, attribut: &str) -> Vec<String> {
    annuaire::avec(|a| a.constat(dn, attribut))
}
/// Cible d’une écriture désignée par son GUID, jamais par son seul chemin.
fn par_identite(dn: &str) -> String {
    let id = annuaire::avec(|a| a.trouver(dn)).expect("objet");
    format!("<GUID={}>", crate::directory::browse::guid(id))
}
fn photographie() -> Value {
    annuaire::avec(|a| a.photographie())
}
