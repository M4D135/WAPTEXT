//! La page choisit un rang. Seule la liste lue par le moteur fournit l'identifiant.
use super::*;
use crate::directory::desk::{backup_enabled, backup_limit, is_safe_backup_id, MAX_BACKUPS};

const INVALID_BACKUP: &str =
    "Impossible de relire la liste des sauvegardes. Actualisez-la avant de restaurer.";

fn kind_label(entry: &Value) -> Result<&'static str, String> {
    match field(entry, "kind") {
        "manual" => Ok("Manuelle"),
        "auto" => Ok("Périodique"),
        "safety" => Ok("Protection avant restauration"),
        _ => Err(INVALID_BACKUP.into()),
    }
}

fn describe(entry: &Value) -> Result<String, String> {
    Ok(format!(
        "{} · {} à {} UTC · révision {}",
        kind_label(entry)?,
        field(entry, "date"),
        field(entry, "time"),
        entry["revision"].as_u64().ok_or(INVALID_BACKUP)?
    ))
}

fn parse_settings(input: &Value) -> Result<(bool, usize), String> {
    let enabled = match field(input, "backupEnabled") {
        "true" => true,
        "false" => false,
        _ => return Err("Indiquez si la sauvegarde périodique doit être active.".into()),
    };
    let max = field(input, "backupMax")
        .parse::<usize>()
        .ok()
        .filter(|number| (1..=MAX_BACKUPS).contains(number))
        .ok_or_else(|| format!("Choisissez entre 1 et {MAX_BACKUPS} sauvegardes."))?;
    Ok((enabled, max))
}

fn load_list(read: &mut Read) -> Result<Vec<Value>, String> {
    let response = read(&json!({"action":"DirectoryDesk","op":"backupList"}))?;
    let entries = response.as_array().ok_or(INVALID_BACKUP)?;
    for item in entries {
        if !is_safe_backup_id(field(item, "id"))
            || field(item, "date").is_empty()
            || field(item, "time").is_empty()
        {
            return Err(INVALID_BACKUP.into());
        }
        describe(item)?;
    }
    Ok(entries.clone())
}

impl Desk {
    pub(super) fn reload_backups(&mut self, read: &mut Read) {
        self.backups = load_list(read).ok();
    }

    pub(super) fn backup_action(
        &mut self,
        op: &str,
        input: &Value,
        prior: Pending,
        read: &mut Read,
        rev: &mut u64,
        doc: &mut Value,
    ) -> Result<(bool, String), String> {
        if self.family != "settings" {
            return Err(STALE.into());
        }
        let limit = backup_limit(doc);
        match op {
            "deskBackupSettings" => {
                let (enabled, max) = parse_settings(input)?;
                let status = if enabled { "activée" } else { "désactivée" };
                self.pending = Some((
                    "deskBackupSettingsApply",
                    json!({
                        "settings":{"enabled":enabled,"max":max},
                        "preview":format!("Sauvegarde périodique {status}.\nConserver {max} sauvegardes au lieu de {limit}. Au prochain archivage, y compris automatique, les copies excédentaires les plus anciennes seront supprimées.")
                    }),
                ));
            }
            "deskBackupSettingsApply" => {
                doc["backup"] = consume(prior, op)?["settings"].take();
                return Ok((true, "Réglage des sauvegardes enregistré.".into()));
            }
            "deskBackupCreate" => {
                if *rev == 0 {
                    return Err(
                        "Enregistrez d’abord une donnée locale avant de créer une sauvegarde."
                            .into(),
                    );
                }
                self.pending = Some((
                    "deskBackupCreateApply",
                    json!({
                        "preview":format!("Sauvegarder l’espace local, révision {rev} ? La copie restera liée au profil Windows, au compte et au périmètre. Au-delà de {limit} sauvegardes, les plus anciennes seront supprimées.")
                    }),
                ));
            }
            "deskBackupCreateApply" => {
                consume(prior, op)?;
                let created =
                    read(&json!({"action":"DirectoryDesk","op":"backupCreate","expected":*rev}))?;
                if !is_safe_backup_id(field(&created, "id")) || created["revision"] != *rev {
                    return Err(INVALID_BACKUP.into());
                }
                return Ok((
                    false,
                    "Sauvegarde manuelle créée pour ce profil et ce compte.".into(),
                ));
            }
            "deskBackupRestore" => {
                let entry = self
                    .backups
                    .as_ref()
                    .and_then(|b| b.get(key(input).ok()?))
                    .ok_or(STALE)?;
                let description = describe(entry)?;
                self.pending = Some((
                    "deskBackupRestoreApply",
                    json!({
                        "id":entry["id"],
                        "preview":format!("Restaurer cette sauvegarde ?\n{description}\nTout l’espace local de ce profil et de ce compte sera remplacé, y compris les réglages. Une copie de protection de la révision {rev} sera créée. Au-delà de {limit} sauvegardes, les plus anciennes seront supprimées. Aucun objet AD ne sera modifié.")
                    }),
                ));
            }
            "deskBackupRestoreApply" => {
                let item = consume(prior, op)?;
                let id = field(&item, "id");
                if !is_safe_backup_id(id) {
                    return Err(STALE.into());
                }
                let mut restored = read(
                    &json!({"action":"DirectoryDesk","op":"backupRestore","expected":*rev,"backup":id}),
                )?;
                let version = rev.checked_add(1).ok_or(STALE)?;
                if restored["revision"] != version || !restored["data"].is_object() {
                    return Err(INVALID_BACKUP.into());
                }
                *rev = version;
                *doc = restored["data"].take();
                self.detail = None;
                self.page = 0;
                self.text.clear();
                return Ok((
                    false,
                    "Espace restauré. L’état précédent figure dans les sauvegardes de protection."
                        .into(),
                ));
            }
            _ => return Err(STALE.into()),
        }
        Ok((false, String::new()))
    }
}

pub(super) fn render(s: &mut String, doc: &Value, backups: Option<&[Value]>) {
    let enabled = backup_enabled(doc);
    let _ = write!(
        s,
        r#"<section class="ad-backups stack"><h3>Sauvegardes locales</h3><p class="note">Les copies restent sur ce poste et dépendent du profil Windows, du compte et du périmètre. La sauvegarde périodique conserve l’état précédent lors du premier enregistrement de la journée UTC si aucune copie du jour n’existe.</p>
<form class="actions"><label class="field">Sauvegarde périodique<select name="backupEnabled"><option value="false"{}>Désactivée</option><option value="true"{}>Activée</option></select></label>
<label class="field">Copies à conserver<input type="number" name="backupMax" min="1" max="{MAX_BACKUPS}" value="{}" required></label><button class="soft" data-op="deskBackupSettings">Vérifier le réglage</button></form>
<div class="actions"><button class="soft" data-op="deskBackupCreate">Créer une sauvegarde</button><button class="outline" data-op="deskBackupList">Actualiser la liste</button></div>"#,
        if enabled { "" } else { " selected" },
        if enabled { " selected" } else { "" },
        backup_limit(doc)
    );
    match backups {
        None => {
            let _ = write!(s, r#"<p class="ws-alert">{INVALID_BACKUP}</p>"#);
        }
        Some([]) => s.push_str(r#"<p class="note">Aucune sauvegarde disponible.</p>"#),
        Some(entries) => {
            for (i, entry) in entries.iter().enumerate() {
                let _ = write!(
                    s,
                    r#"<div class="between"><span>{}</span><button class="outline" data-op="deskBackupRestore" data-key="{i}">Préparer la restauration</button></div>"#,
                    e(&describe(entry).unwrap_or_default())
                );
            }
        }
    }
    s.push_str("</section>");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn local(state: &mut State, input: Value) -> Data {
        let mut d = crate::directory::Directory::default();
        state.run(&input, &[], &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryDesk");
            d.desk(q)
        })
    }
    #[test]
    fn backup_settings_require_explicit_flag_bounded_retention_and_confirmation() {
        for (flag, count) in [("yes", "3"), ("false", "0"), ("true", "31")] {
            assert!(parse_settings(&json!({"backupEnabled":flag,"backupMax":count})).is_err());
        }
        let mut state = State::default();
        local(&mut state, json!({"op":"deskSettings"})).unwrap();
        local(
            &mut state,
            json!({"op":"deskBackupSettings","backupEnabled":"true","backupMax":"4"}),
        )
        .unwrap();
        local(&mut state, json!({"op":"deskCancel"})).unwrap();
        assert!(local(&mut state, json!({"op":"deskBackupSettingsApply"})).is_err());
        assert!(!backup_enabled(&state.desk.doc));
    }

    #[test]
    fn restore_only_the_previewed_backup_with_new_revision_and_safety_copy() {
        let mut s = State::default();
        local(&mut s, json!({"op":"deskSettings"})).unwrap();
        local(
            &mut s,
            json!({"op":"deskBackupSettings","backupEnabled":"false","backupMax":"3"}),
        )
        .unwrap();
        local(&mut s, json!({"op":"deskBackupSettingsApply"})).unwrap();
        local(&mut s, json!({"op":"deskBackupCreate"})).unwrap();
        local(&mut s, json!({"op":"deskBackupCreateApply"})).unwrap();
        local(
            &mut s,
            json!({"op":"deskBackupSettings","backupEnabled":"false","backupMax":"2"}),
        )
        .unwrap();
        local(&mut s, json!({"op":"deskBackupSettingsApply"})).unwrap();
        assert_eq!(backup_limit(&s.desk.doc), 2);
        assert!(local(&mut s, json!({"op":"deskBackupRestore","key":"1"})).is_err());
        let preview = local(&mut s, json!({"op":"deskBackupRestore","key":"0"})).unwrap();
        assert!(field(&preview, "html").contains("copie de protection"));
        local(
            &mut s,
            json!({"op":"deskBackupRestoreApply","backup":"forged"}),
        )
        .unwrap();
        assert_eq!(backup_limit(&s.desk.doc), 3);
        assert_eq!(s.desk.rev, Some(3));
        assert_eq!(s.desk.backups.as_ref().unwrap()[0]["kind"], "safety");
        assert!(local(&mut s, json!({"op":"deskBackupRestoreApply"})).is_err());
    }
    #[test]
    fn disabled_maintenance_prevents_automatic_and_manual_copies() {
        let mut d = crate::directory::Directory::default();
        for rev in 0..2 {
            d.desk_with_policy(
                &json!({"op":"save","expected":rev,"data":{"backup":true}}),
                false,
            )
            .unwrap();
        }
        assert!(d
            .desk_with_policy(&json!({"op":"backupCreate","expected":2}), false)
            .is_err());
        assert!(d.desk(&json!({"op":"backupCreate","expected":1})).is_err());
        assert_eq!(d.desk(&json!({"op":"backupList"})).unwrap(), json!([]));
    }
}
