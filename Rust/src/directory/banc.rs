//! Banc d’essai. Un annuaire entièrement fictif tient en mémoire derrière les
//! fonctions WinLDAP appelées par la console. Les vrais contrôles natifs sont
//! ainsi exécutés de bout en bout, sur Mac comme dans la recette Windows, sans
//! domaine, réseau ni service. Rien de ce dossier n’est livré.
//!
//! Le banc suit les règles publiées par Microsoft et les RFC LDAP. Il ne
//! remplace pas une recette sur un domaine isolé.
pub(crate) mod annuaire;
mod console;
pub(crate) mod controleurs;
pub(crate) mod domaine;
mod droits;
pub(crate) mod fichiers;
mod filtre;
mod pilote;
mod recette;
pub(crate) mod wldap;
