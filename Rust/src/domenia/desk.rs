//! Espace de travail privé. Les copies hors ligne ne sont jamais des fiches
//! actives et ne peuvent pas armer une commande d’écriture dans l’annuaire.
use super::*;
use crate::{formats, studio::escape as e};
pub(super) mod audit;
mod backup;
mod bundle;
mod campaign;
mod candidates;
mod census;
mod distribution;
mod history;
mod links;
mod migration;
mod render;
mod scopes;
mod share;
pub(super) mod supervision;
mod support;
#[derive(Default)]
pub(super) struct Desk {
    pub(super) timeline: Option<String>,
    scopes: scopes::Preferences,
    audit: audit::View,
    candidates: candidates::Search,
    rev: Option<u64>,
    doc: Value,
    page: usize,
    text: String,
    alerts: String,
    detail: Option<usize>,
    family: &'static str,
    pub(super) pending: Option<(&'static str, Value)>,
    notice: String,
    exported: Option<String>,
    source: Option<distribution::Source>,
    survey: Option<distribution::Source>,
    backups: Option<Vec<Value>>,
}
impl Desk {
    pub(in crate::domenia) fn loaded(&self) -> bool {
        self.rev.is_some()
    }
    pub(in crate::domenia) fn supervision_bridge(&self) -> Value {
        supervision::bridge(&self.doc)
    }
}
fn list<'a>(doc: &'a Value, k: &str) -> &'a [Value] {
    doc[k].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn limited(input: &Value, key: &str, max: usize) -> Result<String, String> {
    let s = field(input, key);
    if s.is_empty()
        || s.chars().count() > max
        || s.chars()
            .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
    {
        return Err(format!(
            "Texte manquant ou invalide. Maximum {max} caractères."
        ));
    }
    Ok(s.into())
}
pub(super) fn fetch(read: &mut Read) -> Result<(u64, Value), String> {
    fetch_mode(read, false)
}
fn fetch_mode(read: &mut Read, catch_up: bool) -> Result<(u64, Value), String> {
    let mut req = json!({"action":"DirectoryDesk","op":"load"});
    if catch_up {
        req["catchUp"] = json!(true);
    }
    let mut r = read(&req)?;
    let doc = r["data"].take();
    if !doc.is_object() {
        return Err(INVALID.into());
    }
    Ok((r["revision"].as_u64().ok_or(INVALID)?, doc))
}
pub(super) fn store(read: &mut Read, revision: u64, doc: &Value) -> Result<u64, String> {
    persist(read, revision, doc, false)
}
fn persist(read: &mut Read, revision: u64, doc: &Value, protect: bool) -> Result<u64, String> {
    let mut request = json!({"action":"DirectoryDesk","op":"save","expected":revision,"data":doc});
    if protect {
        request["protect"] = json!(true);
    }
    let r = read(&request)?;
    r["revision"]
        .as_u64()
        .filter(|n| Some(*n) == revision.checked_add(1))
        .ok_or_else(|| INVALID.into())
}
fn project(row: &Value) -> Value {
    let mut out = json!({});
    for k in [
        "id",
        "kind",
        "dn",
        "name",
        "account",
        "dns",
        "enabled",
        "locked",
        "changed",
        "lastLogon",
        "lastLogonDays",
        "pwdExpired",
        "mustChange",
        "accountUntil",
        "pwdExpiry",
        "accountExpiry",
    ] {
        if row[k].is_boolean() || row[k].is_string() || row[k].is_number() {
            out[k] = row[k].clone()
        }
    }
    out
}
/// Champ réservé aux copies locales. Les files de collecte, imports, empreintes et
/// historiques ordinaires continuent de passer par la projection sans responsable.
fn project_copy(row: &Value) -> Value {
    let mut out = project(row);
    let dn = field(row, "copyManager");
    if row["kind"] == "user" && relations::target(dn).is_some() {
        out["manager"] = json!(dn);
    }
    out
}
fn prepend(doc: &mut Value, k: &str, item: Value, limit: usize) -> Result<(), String> {
    if doc[k].is_null() {
        doc[k] = json!([])
    }
    let entries = doc[k].as_array_mut().ok_or(INVALID)?;
    entries.insert(0, item);
    entries.truncate(limit);
    Ok(())
}
pub(super) fn now() -> i64 {
    crate::clock::utc().unix_timestamp()
}
/// Date des textes copiés, des exports et des relevés conservés. Une vue passe par `formats`.
fn date(t: &Value) -> String {
    let Some(time) = t
        .as_i64()
        .and_then(|n| OffsetDateTime::from_unix_timestamp(n).ok())
    else {
        return "–".into();
    };
    format!(
        "{:02}/{:02}/{} · {:02}:{:02} UTC",
        time.day(),
        u8::from(time.month()),
        time.year(),
        time.hour(),
        time.minute()
    )
}
fn feature(op: &str) -> Option<&'static str> {
    Some(match op {
        "desk" => "adDesk",
        "deskSave" | "deskFilter" | "deskItem" | "deskRestore"
        | "deskRestoreApply" | "deskIndex" | "deskLive" | "deskAudit" | "deskAuditCompare" => "adIndex",
        "deskShareExport"
        | "deskShareImport"
        | "deskShareImportApply"
        | "deskBundleExport"
        | "deskBundleImport"
        | "deskBundleApply"
        | "deskBundleStop"
        | "deskBundleFollow"
        | "deskBundleCheck"
        | "deskBundleFollowApply"
        | "deskBundleSave" => "adShare",
        "deskCensusStart"
        | "deskCensusResume"
        | "deskCensusSkip"
        | "deskCensusClear"
        | "deskCensusClearApply"
        | "deskCensusSave"
        | "deskCensusSaveApply"
        | "deskCensusSync"
        | "deskCensusSyncApply"
        | "deskCensusExport"
        | "deskCensusExportSave"
        | "deskCensusOpen"
        | "deskCensusPlan"
        | "deskCensusPlanApply"
        | "deskCensusNext"
        | "deskCensusStop"
        | "deskCensusStopApply" => "adCensus",
        "deskBase" | "deskBaseAuto" | "deskApplyBase" => "adDefault",
        "deskScopeArchive" | "deskScopeCopy" | "deskScopeCensus" | "deskScopeRead"
        | "deskScopeApply" => "adDefault",
        "deskQueue"
        | "deskSkip"
        | "deskCollect"
        | "deskRetry"
        | "deskCampaign"
        | "deskRefreshStale"
        | "deskCampaignSwitch"
        | "deskCampaignRemove"
        | "deskCampaignRemoveApply"
        | "deskCampaignName"
        | "deskCampaignPage" => "adCollect",
        "deskLibrary"
        | "deskTemplate"
        | "deskUse"
        | "deskTemplateApply"
        | "deskTemplateRestore" => "adLibrary",
        "deskSupervision"
        | "deskWidgetCreate"
        | "deskWidgetApply"
        | "deskWidgetRefresh"
        | "deskWidgetRefreshAll"
        | "deskWidgetDelete"
        | "deskWidgetDeleteApply"
        | "deskWidgetOpen"
        | "deskWidgetExport" => "adSupervision",
        "deskProbes"
        | "deskProbeCreate"
        | "deskProbePreset"
        | "deskProbeApply"
        | "deskProbeRun"
        | "deskProbeRunAll"
        | "deskProbeDelete"
        | "deskProbeDeleteApply"
        | "deskProbeExport" => "adProbes",
        "deskTicket" | "deskPin" | "deskNote" => "adTicket",
        "deskProcedures"
        | "deskProcedureTemplate"
        | "deskProcedureApply"
        | "deskProcedureRestore"
        | "deskProcedureUse"
        | "deskProcedureFocus"
        | "deskProcedureStep"
        | "deskProcedureNote"
        | "deskProcedureBefore"
        | "deskProcedureAfter"
        | "deskProcedureFinish" => "adProcedures",
        "deskAssignments" | "deskAssign" | "deskImport" | "deskImportApply" | "deskUndo"
        | "deskCandidates" | "deskUnassign" | "deskLinksOpen" | "deskLinksExport"
        | "deskLinksSave" => "adAssignments",
        "deskSettings"
        | "deskPolicy"
        | "deskPurge"
        | "deskPurgeApply"
        | "deskBackupList"
        | "deskBackupSettings"
        | "deskBackupSettingsApply"
        | "deskBackupCreate"
        | "deskBackupCreateApply"
        | "deskBackupRestore"
        | "deskBackupTrim"
        | "deskBackupTrimApply"
        | "deskBackupRestoreApply" => "adMaintenance",
        "deskMigration"
        | "deskMigrationToggle"
        | "deskMigrationPreview"
        | "deskMigrationApply"
        | "deskMigrationRestore"
        | "deskMigrationRestoreApply" => "adMigration",
        _ => return None,
    })
}
pub(crate) fn blocked(op: &str, disabled: impl Fn(&str) -> bool) -> bool {
    feature(op).is_some_and(|k| {
        disabled("adDesk")
            || disabled(k)
            || matches!(
                op,
                "deskScopeArchive" | "deskScopeCopy" | "deskScopeRead" | "deskScopeApply"
            ) && disabled("adSummary")
            || matches!(
                op,
                "deskScopeCopy" | "deskScopeRead" | "deskScopeApply" | "deskScopeCensus"
            ) && disabled("adIndex")
            || op == "deskScopeCensus" && disabled("adCensus")
            || op.starts_with("deskBundle") && (disabled("adMaintenance") || disabled("adColumns"))
            || (matches!(k, "adCensus" | "adMigration") && disabled("adIndex"))
            || (k == "adShare" && disabled("adLibrary"))
            || (matches!(k, "adShare" | "adLibrary" | "adSupervision") && disabled("ldapSearch"))
    })
}
/// Ne relit que le stockage privé du compte AD actif. Ni LDAP ni serveur WAPT.
pub(crate) fn saved_metrics(
    directory: &mut crate::directory::Directory,
    disabled: &Value,
) -> Option<Value> {
    let off = |id: &str| crate::prefs::cut(disabled, id);
    let widgets = !blocked("deskSupervision", off);
    let probes = !blocked("deskProbes", off);
    if off("Annuaire") || off("Supervision") || (!widgets && !probes) {
        return None;
    }
    let mut stored = directory
        .desk_with_policy(&json!({"action":"DirectoryDesk","op":"load"}), false)
        .ok()?;
    let doc = &mut stored["data"];
    if !widgets {
        doc["adWidgets"] = json!([]);
    }
    if !probes {
        doc["probes"] = json!([]);
    }
    Some(supervision::bridge(doc))
}

pub(super) fn handles(op: &str) -> bool {
    feature(op).is_some() || op == "deskCancel"
}
fn category(op: &str) -> Option<&'static str> {
    Some(match feature(op)? {
        "adDefault" if op.starts_with("deskScope") => "index",
        "adDesk" | "adDefault" => "home",
        "adIndex" if op.starts_with("deskAudit") => "audit",
        "adIndex" => "index",
        "adMigration" => "migration",
        "adCollect" => "campaign",
        "adTicket" => "ticket",
        "adProcedures" => "procedures",
        "adAssignments" => "assign",
        "adLibrary" | "adShare" => "library",
        "adCensus" => "index",
        "adSupervision" => "supervision",
        "adProbes" => "probes",
        "adMaintenance" => "settings",
        _ => return None,
    })
}
impl State {
    pub(crate) fn set_copy_managers(&mut self, enabled: bool) {
        if enabled == self.desk.audit.managers {
            return;
        }
        self.desk.audit.reset(enabled);
        if !enabled {
            // Les lectures encore en mémoire ne doivent plus enrichir une copie.
            for row in self.history.iter_mut().flat_map(|r| r.rows.iter_mut()) {
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("copyManager");
                }
            }
            if matches!(self.desk.pending, Some(("deskScopeApply" | "deskCensusSyncApply", _))) {
                self.desk.pending = None;
            }
        }
    }
    pub(crate) fn stop_following_library(&mut self) {
        self.desk.source = None;
        if self
            .desk
            .pending
            .as_ref()
            .is_some_and(|(op, _)| op.starts_with("deskBundle"))
        {
            self.desk.pending = None;
        }
    }
    pub(crate) fn clear_alert_filter(&mut self) {
        self.desk.alerts.clear();
    }
    pub(crate) fn refresh_metrics(
        &mut self,
        family: &str,
        hosts: &[Value],
        off: impl Fn(&str) -> bool,
        read: &mut Read,
    ) -> Data {
        let op = match family {
            "widgets" => "deskWidgetRefreshAll",
            "probes" => "deskProbeRunAll",
            _ => return Err(INVALID.into()),
        };
        if off("Annuaire") || off("Supervision") || blocked(op, &off) {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        let (rev, mut doc) = fetch(read)?;
        let current = self.desk.rev == Some(rev) && doc == self.desk.doc;
        let (modified, message, _) =
            self.supervision_action(&mut doc, &json!({"op":op}), None, read, &Index::new(hosts))?;
        if modified {
            let saved = store(read, rev, &doc)?;
            if current && self.desk.pending.is_none() {
                self.desk.doc = doc.clone();
                self.desk.rev = Some(saved);
            }
        }
        if blocked("deskSupervision", &off) {
            doc["adWidgets"] = json!([]);
        }
        if blocked("deskProbes", &off) {
            doc["probes"] = json!([]);
        }
        Ok(json!({"message":message,"supervisionBridge":supervision::bridge(&doc)}))
    }
    pub(super) fn desk_columns(
        read: &mut Read,
        update: impl FnOnce(&mut Value) -> Result<bool, String>,
    ) -> Data {
        let (version, mut doc) = fetch(read)?;
        if doc["columns"].is_null() {
            doc["columns"] = json!({});
        }
        if !doc["columns"].is_object() {
            return Err(INVALID.into());
        }
        if update(&mut doc["columns"])? {
            store(read, version, &doc)?;
        }
        Ok(doc["columns"].take())
    }
    fn capture(&self, index: &Index, managers: bool) -> Data {
        let r = self
            .current()
            .filter(|r| !r.past && self.tab == "search")
            .ok_or("Actualisez les résultats avant la copie.")?;
        let visible = self.selection.visible(r, index);
        if visible.is_empty() || visible.len() > 2000 {
            return Err("Choisissez entre 1 et 2 000 objets visibles.".into());
        }
        let mut snapshot = Vec::new();
        for (i, _) in visible {
            let row = if managers { project_copy(&r.rows[i]) } else { project(&r.rows[i]) };
            if !crate::directory::group_lifecycle::guid(field(&row, "id")) {
                return Err(INVALID.into());
            }
            snapshot.push(row)
        }
        let mut filters = r.filter.criteria();
        filters.as_object_mut().ok_or(INVALID)?.remove("sort");
        let criteria = json!({"search":r.request,"filter":filters,"limitedToSelection":self.selection.only(),"linked":r.filter.selected});
        Ok(
            json!({"when":r.when,"base":r.request["base"],"at":now(),"partial":!r.warning.is_empty(),"criteria":criteria,"rows":snapshot}),
        )
    }
    pub(super) fn resume_default(&mut self, read: &mut Read) -> Option<&'static str> {
        let (_, doc) = fetch_mode(read, true).ok()?;
        self.desk.scopes.remember(&doc);
        let entry = &doc["base"];
        if entry["auto"] != true {
            return None;
        }
        match self.saved_branch(entry,read) {
            Ok(pos) if pos>0 => {
                self.branch=pos;
                self.reveal(pos);
                Some("Unité de travail vérifiée et sélectionnée.")
            }
            _ => Some("Unité préférée indisponible ou remplacée. Choisissez une unité avant de lancer une recherche.")
        }
    }
    pub(super) fn desk_action(
        &mut self,
        op: &str,
        input: &Value,
        read: &mut Read,
        index: &Index,
    ) -> Data {
        let catch_up = matches!(op, "desk" | "deskIndex" | "deskSettings" | "deskBackupList");
        // Un échec du rattrapage ne doit pas interdire une consultation locale.
        let (mut rev, mut doc, backup_issue) = match fetch_mode(read, catch_up) {
            Ok((rev, doc)) => (rev, doc, false),
            Err(_) if catch_up => {
                let (rev, doc) = fetch(read)?;
                (rev, doc, true)
            }
            Err(error) => return Err(error),
        };
        let source = matches!(
            op,
            "deskBase"
                | "deskBaseAuto"
                | "deskScopeArchive"
                | "deskScopeCopy"
                | "deskScopeCensus"
                | "deskSave"
                | "deskQueue"
                | "deskPin"
                | "deskTemplate"
                | "deskProcedureBefore"
                | "deskProcedureAfter"
        );
        let opening = matches!(
            op,
            "desk"
                | "deskIndex"
                | "deskSettings"
                | "deskBackupList"
                | "deskMigration"
                | "deskLibrary"
                | "deskSupervision"
                | "deskProbes"
                | "deskAssignments"
                | "deskCampaign"
                | "deskTicket"
                | "deskProcedures"
                | "deskAudit"
        );
        if !opening
            && !source
            && (self.tab != "desk" || self.desk.rev != Some(rev) || self.desk.doc != doc)
        {
            return Err(
                "Espace modifié. Rouvrez l’onglet pour retrouver sa dernière version.".into(),
            );
        }
        let prior = self.desk.pending.take();
        if op != "deskCensusPlanApply" {
            self.desk.survey = None;
        }
        self.desk.notice.clear();
        if op != "deskBundleSave" {
            self.desk.exported = None;
        }
        let mut target = category(op).unwrap_or(self.desk.family);
        let mut modified = false;
        let mut notice = if backup_issue {
            "Contrôle de sauvegarde interrompu. Consultez Entretien avant toute modification."
                .to_owned()
        } else {
            String::new()
        };
        if opening || source {
            self.desk.audit.reset(self.desk.audit.managers);
            self.desk.candidates = Default::default();
            self.desk.page = 0;
            self.desk.text.clear();
            self.desk.alerts.clear();
            self.desk.detail = None
        }
        match op {
            "deskLibrary" if self.desk.source.is_some() => {
                notice = self
                    .desk
                    .compare_source(&doc, false, false)
                    .unwrap_or_else(|e| e);
            }
            _ if opening => (),
            "deskCancel" => (),
            "deskScopeArchive" | "deskScopeCopy" | "deskScopeCensus" => {
                notice = self.save_scope(&mut doc, op)?;
                modified = true;
            }
            "deskScopeRead" => {
                self.desk.pending = Some(("deskScopeApply", self.preview_scope(&doc, read)?));
            }
            "deskScopeApply" => {
                let mut plan = consume(prior, op)?;
                prepend(&mut doc, "snapshots", plan["item"].take(), 3)?;
                self.desk.page = 0;
                self.desk.text.clear();
                self.desk.alerts = "any".to_owned();
                self.desk.detail = None;
                modified = true;
                notice =
                    "Copie classée. Le filtre affiche les comptes avec au moins une alerte.".into();
            }
            "deskAuditCompare" => self.desk.audit.select(&doc, input)?,
            "deskCandidates" => self.desk.candidates.select(&doc, input)?,
            "deskCensusExportSave" => return census::reconcile::save(&doc, prior),
            "deskCensusOpen"
            | "deskCensusExport"
            | "deskCensusPlan"
            | "deskCensusPlanApply"
            | "deskCensusStop"
            | "deskCensusStopApply" => {
                (modified, notice, self.desk.pending) =
                    self.review_action(&mut doc, op, input, prior)?;
            }
            "deskCensusSync" | "deskCensusSyncApply" | "deskCensusNext" => {
                (modified, notice, self.desk.pending) =
                    self.sync_unit(&mut doc, input, op, prior, read)?;
            }
            "deskBase" | "deskBaseAuto" => {
                if self.tab != "search" {
                    return Err(STALE.into());
                }
                let b = self.live_branch(self.branch)?;
                if self.branch == 0 {
                    doc.as_object_mut().ok_or(INVALID)?.remove("base");
                    notice = "Préférence retirée. La racine du profil est conservée.".into()
                } else {
                    if !crate::directory::group_lifecycle::guid(&b.guid) {
                        return Err(STALE.into());
                    }
                    doc["base"] = json!({"baseId":b.guid,"request":{"base":b.dn}});
                    if op == "deskBaseAuto" {
                        doc["base"]["auto"] = json!(true);
                        notice =
                            "L’unité sera vérifiée à la prochaine ouverture de l’annuaire.".into()
                    } else {
                        notice="Unité préférée enregistrée. Utilisez Reprendre mon unité pour relire son chemin.".into()
                    }
                }
                modified = true;
            }
            "deskApplyBase" => {
                let entry = doc.get("base").ok_or(STALE)?;
                let pos = self.saved_branch(entry, read)?;
                self.branch = pos;
                self.reveal(pos);
                self.position = None;
                self.tab = "search";
                self.close();
                return Ok(json!({"message":"Unité préférée relue et sélectionnée."}));
            }
            "deskSave" | "deskQueue" => {
                let snap = self.capture(index, op == "deskSave" && self.desk.audit.managers)?;
                if op == "deskSave" {
                    prepend(&mut doc, "snapshots", snap, 3)?;
                    notice =
                        "Copie enregistrée. Les trois derniers instantanés sont conservés.".into()
                } else {
                    notice = campaign::queue::start(&mut doc, snap)?;
                }
                modified = true;
            }
            "deskRestore" | "deskRestoreApply" => {
                if op == "deskRestore" {
                    let n = key(input)?;
                    let item = list(&doc, "snapshots")
                        .get(n)
                        .filter(|_| n > 0)
                        .ok_or(STALE)?;
                    self.desk.pending = Some((
                        "deskRestoreApply",
                        json!({"n":n,"preview":format!("Rétablir la copie du {} en tête et conserver la copie actuelle ?",formats::at_plain(&item["at"]))}),
                    ));
                } else {
                    let item = consume(prior, op)?;
                    let n = item["n"].as_u64().ok_or(STALE)? as usize;
                    let snaps = doc["snapshots"]
                        .as_array_mut()
                        .filter(|v| n > 0 && n < v.len())
                        .ok_or(STALE)?;
                    let selected = snaps.remove(n);
                    snaps.insert(0, selected);
                    modified = true;
                    self.desk.detail = None;
                    self.desk.page = 0;
                    notice = "Instantané rétabli. Aucun changement dans l’annuaire.".into()
                }
            }
            "deskFilter" => {
                self.desk.alerts = field(input, "column").chars().take(7).collect();
                self.desk.text = field(input, "term").chars().take(128).collect();
                self.desk.page = 0;
                self.desk.detail = None
            }
            "deskItem" => {
                let n = key(input)?;
                doc["snapshots"][0]["rows"]
                    .get(n)
                    .filter(|r| self.desk.copy_contains(r))
                    .ok_or(STALE)?;
                self.desk.detail = Some(n)
            }
            "deskLive" => {
                let row = &doc["snapshots"][0]["rows"][self.desk.detail.ok_or(STALE)?];
                if !self.desk.verified_copy_row(row) {
                    return Err(STALE.into());
                }
                let before = self.branch;
                self.branch = 0;
                if let Err(e) = self.search(identity(row), read, false, None) {
                    self.branch = before;
                    return Err(e);
                }
                self.preview = Some(0);
                self.tab = "search";
                return Ok(json!({"message":"Identité relue dans l’annuaire."}));
            }
            "deskTemplate" | "deskTemplateRestore" => {
                let (expr, name) = if op == "deskTemplateRestore" {
                    let t = list(&doc, "templates").get(key(input)?).ok_or(STALE)?;
                    (field(t, "ldap"), field(t, "name"))
                } else {
                    (field(input, "ldap"), field(input, "title"))
                };
                let ldap = crate::directory::validate_ldap_filter(expr)?;
                let name = if name.is_empty() {
                    "Ma recherche"
                } else {
                    name
                };
                if name.chars().count() > 64 || name.chars().any(char::is_control) {
                    return Err("Choisissez un titre court.".into());
                }
                let previous = list(&doc, "templates").iter().find(|t| t["name"] == name);
                if previous.is_some_and(|v| v["ldap"] == ldap) {
                    return Err("Cette version est déjà active.".into());
                }
                let version = previous
                    .and_then(|t| t["v"].as_u64())
                    .unwrap_or_default()
                    .checked_add(1)
                    .ok_or(INVALID)?;
                let preview = format!(
                    "{} · v{}\nAvant · {}\nAprès · {}",
                    name,
                    version,
                    previous.map(|v| field(v, "ldap")).unwrap_or("–"),
                    ldap
                );
                self.desk.pending = Some((
                    "deskTemplateApply",
                    json!({"item":{"name":name,"v":version,"ldap":ldap,"at":now()},"preview":preview}),
                ));
            }
            "deskLinksExport" | "deskLinksOpen" | "deskLinksSave" => {
                if self.desk.family != "assign" {
                    return Err(STALE.into());
                }
                match op {
                    "deskLinksExport" => {
                        self.desk.pending = Some(("deskLinksSave", links::preview(&doc)?))
                    }
                    "deskLinksOpen" => {
                        let body = crate::desktop::import(&bundle::pick_path()?)?;
                        self.desk.pending = Some(("deskImportApply", links::prepare(&doc, &body)?));
                    }
                    _ => {
                        let plan = consume(prior, op)?;
                        let body = links::export(&doc)?;
                        if field(&plan, "body") != body {
                            return Err(STALE.into());
                        }
                        let receipt = crate::desktop::export_config("linksJson", body.as_bytes())?;
                        return Ok(json!({"exportReceipt":receipt}));
                    }
                }
            }
            "deskBundleExport" => {
                self.desk.exported = Some(bundle::export(&doc)?);
            }
            "deskBundleSave" => {
                let body = bundle::export(&doc)?;
                if self.desk.family != "library" || self.desk.exported.as_deref() != Some(&body) {
                    return Err(STALE.into());
                }
                let receipt = crate::desktop::export_config("adJson", body.as_bytes())?;
                self.desk.exported = None;
                return Ok(json!({"exportReceipt":receipt}));
            }
            "deskBundleImport" => {
                let body = if input.get("share").is_some() {
                    field(input, "share").to_owned()
                } else {
                    crate::desktop::import(&bundle::pick_path()?)?
                };
                self.desk.pending = Some(("deskBundleApply", bundle::prepare(&doc, &body)?));
            }
            "deskBundleFollow" | "deskBundleCheck" => {
                if self.desk.family != "library" {
                    return Err(STALE.into());
                }
                notice = self
                    .desk
                    .compare_source(&doc, op == "deskBundleFollow", true)?;
            }
            "deskBundleStop" => {
                self.stop_following_library();
                notice = "Suivi arrêté. Les filtres déjà importés sont conservés.".into();
            }
            "deskBundleApply" | "deskBundleFollowApply" => {
                let mut plan = consume(prior, op)?;
                if op == "deskBundleFollowApply" {
                    self.desk.source.as_ref().ok_or(STALE)?.verify()?;
                }
                doc = plan["next"].take();
                modified = true;
                notice = "Bibliothèque et réglages fusionnés. Aucune recherche lancée.".into()
            }
            "deskShareExport" => {
                let t = list(&doc, "templates").get(key(input)?).ok_or(STALE)?;
                self.desk.exported = Some(share::export(t)?);
            }
            "deskShareImport" => {
                self.desk.pending = Some((
                    "deskShareImportApply",
                    share::prepare(&doc, field(input, "share"))?,
                ));
            }
            "deskCensusStart"
            | "deskCensusResume"
            | "deskCensusSkip"
            | "deskCensusClear"
            | "deskCensusClearApply"
            | "deskCensusSave"
            | "deskCensusSaveApply" => {
                (modified, notice, self.desk.pending) =
                    self.census_action(&mut doc, op, prior, read)?;
            }
            "deskTemplateApply" | "deskShareImportApply" => {
                let mut item = consume(prior, op)?;
                prepend(&mut doc, "templates", item["item"].take(), 40)?;
                notice = "Modèle enregistré sans lancer la recherche.".into();
                modified = true
            }
            "deskUse" => {
                let t = list(&doc, "templates").get(key(input)?).ok_or(STALE)?;
                self.directory_form =
                    json!({"ldap":crate::directory::validate_ldap_filter(field(t,"ldap"))?});
                self.tab = "search";
                self.close();
                return Ok(
                    json!({"message":"Filtre chargé. Vérifiez l’unité et le type avant la lecture."}),
                );
            }
            "deskBackupSettings"
            | "deskBackupSettingsApply"
            | "deskBackupCreate"
            | "deskBackupCreateApply"
            | "deskBackupRestore"
            | "deskBackupTrim"
            | "deskBackupTrimApply"
            | "deskBackupRestoreApply" => {
                (modified, notice) = self
                    .desk
                    .backup_action(op, input, prior, read, &mut rev, &mut doc)?;
            }
            "deskPolicy" => {
                let number = |k: &str, min: u64, max: u64| {
                    field(input, k)
                        .parse::<u64>()
                        .ok()
                        .filter(|n| *n >= min && *n <= max)
                        .ok_or("Vérifiez les limites de collecte.")
                };
                let optional_number = |k: &str, min: u64, max: u64, default: u64| {
                    let raw = field(input, k);
                    if raw.is_empty() {
                        Ok(limit(&doc["policy"], k, default).clamp(min, max))
                    } else {
                        raw.parse::<u64>()
                            .ok()
                            .filter(|n| *n >= min && *n <= max)
                            .ok_or("Vérifiez les limites de collecte.")
                    }
                };
                let hours = number("hours", 1, 720)?;
                let batch = number("batch", 1, 20)?;
                let start = number("start", 0, 23)?;
                let end = number("end", 1, 24)?;
                let widget_minutes = optional_number(
                    "widgetMinutes",
                    supervision::MIN_TTL_MINUTES,
                    supervision::MAX_TTL_MINUTES,
                    60,
                )?;
                let campaign_minutes = optional_number("campaignMinutes", 5, 10080, 60)?;
                let probe_minutes = optional_number(
                    "probeMinutes",
                    supervision::MIN_TTL_MINUTES,
                    supervision::MAX_TTL_MINUTES,
                    60,
                )?;
                if start >= end {
                    return Err("L’heure de fin doit suivre celle du début.".into());
                }
                let cadence = campaign::cadence::parse(&doc["policy"], input, batch)?;
                doc["policy"] = json!({
                    "cadence":cadence,
                    "hours": hours,
                    "batch": batch,
                    "start": start,
                    "end": end,
                    "widgetMinutes": widget_minutes,
                    "campaignMinutes":campaign_minutes,
                    "probeMinutes": probe_minutes
                });
                notice = "Profil local enregistré.".into();
                modified = true
            }
            "deskPurge" => {
                let k = field(input, "family");
                if !matches!(
                    k,
                    "snapshots"
                        | "campaign"
                        | "templates"
                        | "adWidgets"
                        | "probes"
                        | "ticket"
                        | "links"
                        | "measurements"
                        | "procedures"
                        | "runs"
                        | "migrations"
                ) {
                    return Err(STALE.into());
                }
                let mut bytes = doc[k].to_string().len();
                if k == "snapshots" && doc["survey"].is_object() {
                    bytes += doc["survey"].to_string().len() + doc["surveyAt"].to_string().len();
                }
                if doc[k].is_null() {
                    return Err("Cette rubrique est déjà vide.".into());
                }
                self.desk.pending = Some((
                    "deskPurgeApply",
                    json!({"field":k,"preview":format!("Retirer de l’espace local la rubrique « {} » ({} octets avant protection) ? Une sauvegarde de protection est créée avant le retrait et conservée hors rotation automatique. Les reçus des écritures AD restent séparés.",family_label(k),bytes)}),
                ))
            }
            "deskPurgeApply" => {
                let item = consume(prior, op)?;
                let family = field(&item, "field");
                let entries = doc.as_object_mut().ok_or(INVALID)?;
                entries.remove(family);
                if family == "snapshots" {
                    entries.remove("survey");
                    entries.remove("surveyAt");
                }
                if family == "runs" {
                    entries.remove("activeRun");
                }
                self.desk.detail = None;
                self.desk.page = 0;
                notice = "Rubrique locale effacée.".into();
                modified = true
            }
            "deskMigrationToggle"
            | "deskMigrationPreview"
            | "deskMigrationApply"
            | "deskMigrationRestore"
            | "deskMigrationRestoreApply" => {
                if self.desk.family != "migration" {
                    return Err(STALE.into());
                }
                match op {
                    "deskMigrationPreview" => {
                        self.desk.pending =
                            Some(("deskMigrationApply", migration::preview(&doc, input)?))
                    }
                    "deskMigrationRestore" => {
                        self.desk.pending = Some((
                            "deskMigrationRestoreApply",
                            migration::restore_preview(&doc, input)?,
                        ))
                    }
                    _ => {
                        notice = match op {
                            "deskMigrationToggle" => migration::toggle(&mut doc),
                            "deskMigrationApply" => migration::apply(&mut doc, prior, op)?,
                            _ => migration::apply_restore(&mut doc, prior, op)?,
                        };
                        modified = true;
                    }
                }
            }
            "deskCampaignSwitch"
            | "deskCampaignRemove"
            | "deskCampaignRemoveApply"
            | "deskCampaignName"
            | "deskCampaignPage" => {
                if self.desk.family != "campaign" {
                    return Err(STALE.into());
                }
                (modified, notice, self.desk.pending) =
                    campaign::queue::action(&mut doc, op, input, prior, &mut self.desk.page)?;
            }
            "deskSkip" => {
                let c = &mut doc["campaign"];
                if remaining(c) == 0 {
                    return Err(STALE.into());
                }
                if c["results"].is_null() {
                    c["results"] = json!([])
                }
                c["results"]
                    .as_array_mut()
                    .ok_or(STALE)?
                    .push(json!({"ok":false,"skipped":true,"at":now()}));
                self.desk.page = list(c, "results").len().saturating_sub(1) / SIZE;
                notice = "Cible différée. Vous pourrez la reprendre avec les réponses à vérifier."
                    .into();
                modified = true
            }
            "deskCollect" | "deskRetry" | "deskRefreshStale" => {
                let result = collect(&mut doc, read, op, index)?;
                if op == "deskCollect" {
                    self.desk.page =
                        list(&doc["campaign"], "results").len().saturating_sub(1) / SIZE;
                }
                notice = result;
                modified = true
            }
            "deskWidgetOpen" => return self.widget_open(&doc, input),
            "deskWidgetExport" => return supervision::export_widgets(&doc, input),
            "deskProbeExport" => return supervision::export_probes(&doc, input),
            "deskWidgetCreate"
            | "deskWidgetApply"
            | "deskWidgetRefresh"
            | "deskWidgetRefreshAll"
            | "deskWidgetDelete"
            | "deskWidgetDeleteApply"
            | "deskProbeCreate"
            | "deskProbePreset"
            | "deskProbeApply"
            | "deskProbeRun"
            | "deskProbeRunAll"
            | "deskProbeDelete"
            | "deskProbeDeleteApply" => {
                let (changed, msg, pending) =
                    self.supervision_action(&mut doc, input, prior, read, index)?;
                notice = msg;
                modified = changed;
                self.desk.pending = pending;
            }
            "deskPin"
            | "deskNote"
            | "deskImport"
            | "deskAssign"
            | "deskUnassign"
            | "deskImportApply"
            | "deskUndo"
            | "deskProcedureTemplate"
            | "deskProcedureApply"
            | "deskProcedureRestore"
            | "deskProcedureUse"
            | "deskProcedureFocus"
            | "deskProcedureStep"
            | "deskProcedureNote"
            | "deskProcedureBefore"
            | "deskProcedureAfter"
            | "deskProcedureFinish" => {
                let (changed, msg, pending) = self.support_action(&mut doc, input, prior, index)?;
                notice = msg;
                modified = changed;
                self.desk.pending = pending;
            }
            _ => return Err(STALE.into()),
        }
        let version = if modified {
            persist(read, rev, &doc, op == "deskPurgeApply")?
        } else {
            rev
        };
        if target.is_empty() {
            target = "index"
        }
        if target == "settings"
            && (opening
                || modified
                || matches!(
                    op,
                    "deskBackupRestoreApply" | "deskBackupCreateApply" | "deskBackupTrimApply"
                ))
        {
            self.desk.reload_backups(read);
        }
        if op == "deskBundleFollowApply" {
            if let Some(src) = self.desk.source.as_mut() {
                src.mark_applied();
            }
        }
        if matches!(op, "deskBundleApply" | "deskBundleFollowApply") {
            self.columns = doc["columns"].clone();
        }
        self.desk.rev = Some(version);
        self.desk.scopes.remember(&doc);
        self.desk.doc = doc;
        self.desk.family = target;
        self.desk.notice = notice;
        self.close();
        self.tab = "desk";
        if op == "deskScopeArchive" {
            self.archive = Filter::default();
            self.tab = "archive";
            return Ok(json!({"message":self.desk.notice}));
        }
        Ok(json!({}))
    }
}
type Pending = Option<(&'static str, Value)>;
fn consume(pending: Pending, op: &str) -> Data {
    pending
        .filter(|(a, _)| *a == op)
        .map(|(_, x)| x)
        .ok_or_else(|| STALE.into())
}
fn identity(row: &Value) -> Value {
    json!({"action":"DirectoryBrowse","op":"identity","id":row["id"],"kind":row["kind"]})
}
fn remaining(c: &Value) -> usize {
    list(c, "rows")
        .len()
        .saturating_sub(list(c, "results").len())
}
fn family_label(k: &str) -> &'static str {
    match k {
        "snapshots" => "Index, relevé partagé et versions",
        "templates" => "Filtres et versions",
        "adWidgets" => "Widgets de supervision AD",
        "probes" => "Sondes personnalisées d’inventaire",
        "ticket" => "Dossier d’assistance",
        "links" => "Affectations et historique",
        "campaign" => "Toutes les campagnes et leurs relevés",
        "measurements" => "Mesures de collecte",
        "procedures" => "Procédures guidées",
        "runs" => "Suivis de procédures",
        "migrations" => "Lots de migration hors ligne",
        _ => "Données locales",
    }
}
fn limit(policy: &Value, k: &str, default: u64) -> u64 {
    policy[k].as_u64().unwrap_or(default)
}
fn collect(doc: &mut Value, read: &mut Read, op: &str, index: &Index) -> Result<String, String> {
    let hour = OffsetDateTime::now_utc().hour() as u64;
    let policy = &doc["policy"];
    let batch = limit(policy, "batch", 5).clamp(1, 20) as usize;
    if hour < limit(policy, "start", 0) || hour >= limit(policy, "end", 24) {
        return Err("En dehors de la plage de collecte configurée en UTC.".into());
    }
    let policy = policy.clone();
    let at = now();
    let c = &mut doc["campaign"];
    if list(c, "rows").is_empty() {
        return Err(STALE.into());
    }
    let mut results = list(c, "results").to_vec();
    let indices: Vec<usize> = if op != "deskCollect" {
        results
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                if op == "deskRefreshStale" {
                    campaign::stale(r, at, campaign::cadence::ttl_for(&policy, &c["rows"][*i]))
                } else {
                    campaign::retry(r)
                }
            })
            .map(|(i, _)| i)
            .take(batch)
            .collect()
    } else {
        (results.len()..list(c, "rows").len()).take(batch).collect()
    };
    if indices.is_empty() {
        return Err("Aucune cible en attente pour cette action.".into());
    }
    let mut measured = Vec::new();
    for i in indices {
        let r = &c["rows"][i];
        let timer = std::time::Instant::now();
        let data = match read(&identity(r)) {
            Ok(data) => data,
            Err(_) => break,
        };
        let duration = timer.elapsed().as_millis() as u64;
        let mut v = json!({"ok":false,"at":now(),"ms":duration});
        let mut hardware = Value::Null;
        if let Ok((rows, warning)) = rows(data, "list", "") {
            v["partial"] = json!(!warning.is_empty());
            if rows.len() == 1
                && warning.is_empty()
                && rows[0]["id"] == r["id"]
                && rows[0]["kind"] == r["kind"]
            {
                let item = project(&rows[0]);
                let link = index.link(&item);
                v["ok"] = json!(true);
                v["changed"] = json!(item != *r);
                if item != *r {
                    v["delta"] = json!(audit::delta(r, &item));
                }
                if item["kind"] == "computer" {
                    hardware = campaign::hardware::capture(index, &item, &link);
                    let summary =
                        campaign::inventory(index, &link.indices, link.ambiguous || link.mismatch);
                    if !summary.is_empty() {
                        v["inventory"] = json!(summary);
                    }
                }
                v["links"] = json!(link.indices.len());
                v["uncertain"] = json!(link.ambiguous || link.mismatch);
                v["moved"] = json!(item["dn"] != r["dn"]);
            }
        }
        let mut sample = json!({"ms":duration,"ok":v["ok"],"at":v["at"],"family":"collect","operation":op,"partial":v["partial"],"id":r["id"],"changed":v["changed"],"inventory":v["inventory"]});
        if hardware.is_object() {
            sample["hardware"] = hardware;
        }
        measured.push(sample);
        if v["ok"] != true && results.get(i).is_some_and(|last| last["ok"] == true) {
            results[i]["failedAt"] = v["at"].take();
            continue;
        }
        if i == results.len() {
            results.push(v)
        } else {
            results[i] = v
        }
    }
    let done = measured.len();
    if done == 0 {
        return Err("Lecture interrompue. Vérifiez les accès avant de reprendre.".into());
    }
    c["results"] = Value::Array(results);
    for v in measured {
        prepend(doc, "measurements", v, 500)?
    }
    Ok(format!(
        "{done} lectures enregistrées. Les réponses manquantes restent à vérifier."
    ))
}
#[cfg(test)]
pub(super) mod tests;
