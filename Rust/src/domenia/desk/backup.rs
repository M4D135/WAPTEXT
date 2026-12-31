//! La page choisit un rang. Seule la liste lue par le moteur fournit l'identifiant.
use super::*;
use crate::directory::desk::{
    backup_days, backup_enabled, backup_hours, backup_limit, excess, is_safe_backup_id, MAX_BACKUPS,
};

const INVALID_BACKUP: &str =
    "Impossible de relire la liste des sauvegardes. Actualisez-la avant de restaurer.";

fn kind_label(entry: &Value) -> Result<&'static str, String> {
    match field(entry, "kind") {
        "manual" => Ok("Manuelle"),
        "auto" => Ok("Périodique"),
        "safety" => Ok("Protection avant restauration ou purge"),
        _ => Err(INVALID_BACKUP.into()),
    }
}

fn describe(entry: &Value) -> Result<String, String> {
    if entry["kind"] == "unreadable" {
        return Ok(format!(
            "Illisible · {} à {} UTC · conservée hors rotation",
            field(entry, "date"),
            field(entry, "time")
        ));
    }
    let mut label = format!(
        "{} · {} à {} UTC · révision {}",
        kind_label(entry)?,
        field(entry, "date"),
        field(entry, "time"),
        entry["revision"].as_u64().ok_or(INVALID_BACKUP)?
    );
    if let (Some(copies), Some(objects)) = (entry["copies"].as_u64(), entry["objects"].as_u64()) {
        let _ = write!(
            label,
            " · {copies} copie(s) · {objects} objets dans l’index actif"
        );
    }
    Ok(label)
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
                let (settings, cadence) = match (input.get("backupHours"), input.get("backupDays"))
                {
                    (Some(_), Some(_)) => return Err("Choisissez une seule unité de durée.".into()),
                    (Some(_), None) => {
                        let hours = field(input, "backupHours")
                            .parse::<u64>()
                            .ok()
                            .filter(|n| (1..=720).contains(n))
                            .ok_or("Choisissez une cadence de 1 à 720 heures.")?;
                        (
                            json!({"enabled":enabled,"max":max,"hours":hours}),
                            format!("{hours} h"),
                        )
                    }
                    (None, None) if doc["backup"]["hours"].is_u64() => {
                        let hours = backup_hours(doc);
                        (
                            json!({"enabled":enabled,"max":max,"hours":hours}),
                            format!("{hours} h"),
                        )
                    }
                    _ => {
                        let days = if input.get("backupDays").is_none() {
                            backup_days(doc)
                        } else {
                            field(input, "backupDays")
                                .parse::<u64>()
                                .ok()
                                .filter(|n| (1..=30).contains(n))
                                .ok_or("Choisissez une cadence de 1 à 30 jours.")?
                        };
                        (
                            json!({"enabled":enabled,"max":max,"days":days}),
                            format!("{days} jour(s) UTC"),
                        )
                    }
                };
                let status = if enabled { "activée" } else { "désactivée" };
                self.pending = Some((
                    "deskBackupSettingsApply",
                    json!({
                        "settings":settings,
                        "preview":format!("Sauvegarde périodique {status}. Cadence de {cadence} pendant que la console est ouverte.\nConserver {max} sauvegardes au lieu de {limit}. Au prochain archivage, y compris automatique, les copies excédentaires les plus anciennes seront supprimées, hors protections et fichiers illisibles.")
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
            "deskBackupTrim" => {
                let entries = self.backups.as_deref().ok_or(INVALID_BACKUP)?;
                let old = excess(entries, limit);
                if old.is_empty() {
                    return Err("Aucune sauvegarde en excédent.".into());
                }
                let mut preview=format!("Supprimer définitivement les {} sauvegardes suivantes ? Les {limit} plus récentes restent disponibles. Les fichiers illisibles sont conservés. Une protection affichée dans cette liste sera aussi supprimée.",old.len());
                for entry in old {
                    let _ = write!(preview, "\n{}", formats::plain(&describe(entry)?));
                }
                self.pending = Some((
                    "deskBackupTrimApply",
                    json!({"entries":entries,"preview":preview}),
                ));
            }
            "deskBackupTrimApply" => {
                let plan = consume(prior, op)?;
                let entries = plan["entries"].as_array().ok_or(STALE)?;
                let n = excess(entries, limit).len();
                let result = read(
                    &json!({"action":"DirectoryDesk","op":"backupTrim","expected":*rev,"entries":entries}),
                )?;
                if result["removed"] != n as u64 {
                    return Err(INVALID_BACKUP.into());
                }
                return Ok((
                    false,
                    format!("{n} sauvegarde(s) excédentaire(s) retirée(s)."),
                ));
            }
            "deskBackupRestore" => {
                let entry = self
                    .backups
                    .as_ref()
                    .and_then(|b| b.get(key(input).ok()?))
                    .ok_or(STALE)?;
                if entry["kind"] == "unreadable" {
                    return Err(INVALID_BACKUP.into());
                }
                let description = formats::plain(&describe(entry)?);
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
                let message = if restored["rotationPending"] == true {
                    "Espace restauré et copie de protection créée. La rotation est incomplète. Consultez les sauvegardes en excédent."
                } else {
                    "Espace restauré. L’état précédent figure dans les sauvegardes de protection."
                };
                return Ok((false, message.into()));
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
        r#"<section class="ad-backups stack"><h3>Sauvegardes locales</h3><p class="note">Les copies restent sur ce poste et dépendent du profil Windows, du compte et du périmètre. Contrôle chaque minute dans la console ouverte, hors opération en cours. Après un échec, nouvel essai périodique dans 15 minutes. Rattrapage à la réouverture. La rotation automatique conserve les protections et les fichiers illisibles. Les protections peuvent être retirées lors du nettoyage manuel après confirmation.</p>
<form class="actions"><label class="field">Sauvegarde périodique<select name="backupEnabled"><option value="false"{}>Désactivée</option><option value="true"{}>Activée</option></select></label>
<label class="field">Intervalle en heures<input type="number" name="backupHours" min="1" max="720" value="{}" required></label>
<label class="field">Copies à conserver<input type="number" name="backupMax" min="1" max="{MAX_BACKUPS}" value="{}" required></label><button class="soft" data-op="deskBackupSettings">Vérifier le réglage</button></form>
<div class="actions"><button class="soft" data-op="deskBackupCreate">Créer une sauvegarde</button><button class="outline" data-op="deskBackupList">Actualiser la liste</button></div>"#,
        if enabled { "" } else { " selected" },
        if enabled { " selected" } else { "" },
        backup_hours(doc),
        backup_limit(doc)
    );
    match backups {
        None => {
            let _ = write!(s, r#"<p class="ws-alert">{INVALID_BACKUP}</p>"#);
        }
        Some([]) => s.push_str(r#"<p class="note">Aucune sauvegarde disponible.</p>"#),
        Some(entries) => {
            let count = entries.iter().filter(|v| v["kind"] != "unreadable").count();
            let bad = entries.len() - count;
            let _ = write!(
                s,
                "<small>{count} sauvegarde(s) vérifiée(s) · {bad} illisible(s)</small>"
            );
            if enabled && crate::directory::desk::future_backup(entries) {
                s.push_str(r#"<p class="ws-alert">Une sauvegarde est datée dans le futur. Vérifiez l’horloge du poste. La sauvegarde automatique attend cette date.</p>"#);
            }
            if !excess(entries, backup_limit(doc)).is_empty() {
                s.push_str(r#"<div><button class="outline" data-op="deskBackupTrim">Examiner les sauvegardes en excédent</button></div>"#);
            }
            for (i, entry) in entries.iter().enumerate() {
                if entry["kind"] == "unreadable" {
                    let _ = write!(
                        s,
                        r#"<p class="ws-alert">{}</p>"#,
                        formats::text(&describe(entry).unwrap_or_default())
                    );
                    continue;
                }
                let _ = write!(
                    s,
                    r#"<div class="between"><span>{}</span><button class="outline" data-op="deskBackupRestore" data-key="{i}">Préparer la restauration</button></div>"#,
                    formats::text(&describe(entry).unwrap_or_default())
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

    #[test]
    fn backup_interval_catches_up_once_before_any_profile_change() {
        let mut state = State::default();
        local(&mut state, json!({"op":"deskSettings"})).unwrap();
        for bad in ["0", "31", "test"] {
            assert!(local(&mut state,json!({"op":"deskBackupSettings","backupEnabled":"true","backupDays":bad,"backupMax":"4"})).is_err());
        }
        local(&mut state,json!({"op":"deskBackupSettings","backupEnabled":"true","backupDays":"7","backupMax":"4"})).unwrap();
        local(&mut state, json!({"op":"deskBackupSettingsApply"})).unwrap();
        assert_eq!(backup_days(&state.desk.doc), 7);
        let rev = state.desk.rev;
        assert!(state.desk.backups.as_ref().unwrap().is_empty());
        let mut d = crate::directory::Directory::default();
        d.desk_with_policy(&json!({"op":"load","catchUp":true}), false)
            .unwrap();
        d.desk(&json!({"op":"load"})).unwrap();
        assert_eq!(d.desk(&json!({"op":"backupList"})).unwrap(), json!([]));
        let mut reopened = State::default();
        local(&mut reopened, json!({"op":"deskSettings"})).unwrap();
        local(&mut reopened, json!({"op":"deskBackupList"})).unwrap();
        assert_eq!(reopened.desk.rev, rev);
        let saved = reopened.desk.backups.as_ref().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0]["kind"], "auto");
        assert_eq!(saved[0]["revision"], rev.unwrap());
    }
    #[test]
    fn trim_requires_current_list_and_confirmed_retention() {
        let mut s = State::default();
        local(&mut s, json!({"op":"deskSettings"})).unwrap();
        for max in ["4", "1"] {
            local(
                &mut s,
                json!({"op":"deskBackupSettings","backupEnabled":"false","backupMax":max}),
            )
            .unwrap();
            local(&mut s, json!({"op":"deskBackupSettingsApply"})).unwrap();
            if max == "4" {
                for _ in 0..3 {
                    local(&mut s, json!({"op":"deskBackupCreate"})).unwrap();
                    local(&mut s, json!({"op":"deskBackupCreateApply"})).unwrap();
                }
            }
        }
        assert!(local(&mut s, json!({"op":"deskBackupTrimApply"})).is_err());
        local(&mut s, json!({"op":"deskBackupTrim"})).unwrap();
        let mut d = crate::directory::Directory::default();
        let latest = d
            .desk(&json!({"op":"backupCreate","expected":s.desk.rev}))
            .unwrap();
        assert!(local(&mut s, json!({"op":"deskBackupTrimApply"})).is_err());
        local(&mut s, json!({"op":"deskBackupList"})).unwrap();
        assert_eq!(s.desk.backups.as_ref().unwrap()[0]["id"], latest["id"]);
        assert_eq!(s.desk.backups.as_ref().unwrap().len(), 1);
        assert!(local(&mut s, json!({"op":"deskBackupTrim"})).is_err());
    }
    #[test]
    fn hourly_schedule_is_confirmed_and_recovers_in_active_session() {
        let mut state = State::default();
        local(&mut state, json!({"op":"deskSettings"})).unwrap();
        for bad in ["0", "721", "2.5", ""] {
            assert!(local(&mut state,json!({"op":"deskBackupSettings","backupEnabled":"true","backupHours":bad,"backupMax":"4"})).is_err());
        }
        let preview=local(&mut state,json!({"op":"deskBackupSettings","backupEnabled":"true","backupHours":"6","backupMax":"4"})).unwrap();
        assert!(field(&preview, "html").contains("6 h"));
        assert!(!backup_enabled(&state.desk.doc));
        local(&mut state, json!({"op":"deskBackupSettingsApply"})).unwrap();
        assert_eq!(backup_hours(&state.desk.doc), 6);
        let mut d = crate::directory::Directory::default();
        for _ in 0..2 {
            d.desk(&json!({"op":"load","catchUp":true})).unwrap();
        }
        assert_eq!(
            d.desk(&json!({"op":"backupList"}))
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn manual_rotation_preserves_newest_without_advancing_revision() {
        let mut d = crate::directory::Directory::default();
        d.desk(
            &json!({"op":"save","expected":0,"data":{"snapshots":[{"rows":[{"name":"TEST_OBJET_HORS_RESUME_418"}]}]}}),
        )
        .unwrap();
        for _ in 0..3 {
            d.desk(&json!({"op":"backupCreate","expected":1})).unwrap();
        }
        d.desk(&json!({"op":"save","expected":1,"data":{"backup":{"max":1}}}))
            .unwrap();
        let mut s = State::default();
        let page = local(&mut s, json!({"op":"deskSettings"})).unwrap();
        let html = field(&page, "html");
        assert!(!html.contains("TEST_OBJET_HORS_RESUME_418"));
        assert!(html.contains("deskBackupTrim"));
        let latest = s.desk.backups.as_ref().unwrap()[0].clone();
        assert_eq!(latest["objects"], 1);
        local(&mut s, json!({"op":"deskBackupTrim"})).unwrap();
        local(&mut s, json!({"op":"deskBackupTrimApply","entries":[]})).unwrap();
        assert_eq!(s.desk.rev, Some(2));
        assert_eq!(s.desk.backups.unwrap(), vec![latest]);
    }
}
