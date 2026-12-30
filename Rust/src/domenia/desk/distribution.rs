//! Abonnement explicite, en lecture seule et limité à cette session.
//! Le chemin vient du sélecteur natif, jamais de la WebView ou du fichier partagé.
use super::*;
use std::path::PathBuf;

pub(super) struct Source {
    path: PathBuf,
    observed: String,
    applied: bool,
}
impl Source {
    pub(super) fn select(path: PathBuf) -> Self {
        Self {
            path,
            observed: String::new(),
            applied: false,
        }
    }
    fn read(&self) -> Result<String, String> {
        let metadata = std::fs::symlink_metadata(&self.path)
            .map_err(|_| "Bibliothèque indisponible. Les versions locales sont conservées.")?;
        if !metadata.file_type().is_file() || metadata.len() > 512 * 1024 + 4 {
            return Err(
                "Fichier partagé non pris en charge. La bibliothèque locale est conservée.".into(),
            );
        }
        #[cfg(windows)]
        crate::native::recheck_library(&self.path)?;
        crate::desktop::import(&self.path)
    }
    pub(super) fn observe(&mut self) -> Result<&str, String> {
        self.observed = self.read()?;
        self.applied = false;
        Ok(&self.observed)
    }
    fn plan(&mut self, doc: &Value, force: bool) -> Result<Pending, String> {
        let raw = self.read()?;
        if self.applied && !force && raw == self.observed {
            return Ok(None);
        }
        let mut plan = bundle::prepare(doc, &raw)?;
        self.observed = raw;
        self.applied = false;
        plan["preview"] = json!(format!(
            "Fichier suivi · vérifiez les changements avant leur import.\n{}",
            field(&plan, "preview")
        ));
        Ok(Some(("deskBundleFollowApply", plan)))
    }
    pub(super) fn verify(&self) -> Result<(), String> {
        if self.applied || self.read()? != self.observed {
            return Err(
                "Le fichier partagé a changé. Comparez-le de nouveau avant de confirmer.".into(),
            );
        }
        Ok(())
    }
    pub(super) fn mark_applied(&mut self) {
        self.applied = true;
    }
}

impl Desk {
    pub(super) fn compare_source(
        &mut self,
        doc: &Value,
        select: bool,
        force: bool,
    ) -> Result<String, String> {
        let mut candidate = if select {
            Some(Source::select(bundle::pick_path()?))
        } else {
            None
        };
        let source = candidate.as_mut().or(self.source.as_mut()).ok_or(STALE)?;
        self.pending = source.plan(doc, force)?;
        if candidate.is_some() {
            self.source = candidate;
        }
        Ok(if self.pending.is_some() {
            "Comparaison terminée. Aucun changement appliqué."
        } else {
            "Fichier partagé inchangé depuis la dernière confirmation."
        }
        .into())
    }
}
