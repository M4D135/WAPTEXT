//! Fichier choisi par l’opérateur, à la place du sélecteur Windows. Le reste
//! du parcours lit et écrit un vrai fichier avec le code livré.
use std::{cell::RefCell, path::PathBuf};
thread_local! { static CHOIX: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }

/// Désigner le prochain fichier. None ferme le sélecteur sans choix.
pub(crate) fn choisir(fichier: Option<PathBuf>) {
    CHOIX.set(fichier);
}
pub(crate) fn pick(_: &str) -> Result<PathBuf, String> {
    CHOIX.take().ok_or_else(|| "Sélection annulée.".into())
}
