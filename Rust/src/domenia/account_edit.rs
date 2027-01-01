//! Les champs de la page servent à préparer un aperçu. Seule sa copie
//! native, liée à la branche et à la fiche courantes, est exécutable.
use super::*;
pub(super) mod attributes;
mod availability;
mod multi;
pub(super) mod reading;
use crate::{directory::account_edit as edits, studio::escape as e};
pub(super) use availability::{barrier, obstacle, PENDING};
use availability::{gestures_panel, hardening_enabled, options_panel};
use crate::clock::Instant;
use std::time::Duration;
const EXPIRED: &str = "Aperçu absent ou expiré. Vérifiez à nouveau l’intervention.";
pub(super) struct Draft {
    request: Value,
    created: Instant,
    branch: usize,
    waiting: bool,
    pub(super) departure: bool,
    completed: Vec<Value>,
    remaining: Vec<Value>,
}
impl Draft {
    pub(super) fn request(&self) -> &Value {
        &self.request
    }
    /// Une demande isolée, sans suite.
    pub(super) fn single(request: Value, branch: usize) -> Self {
        Self {
            request,
            branch,
            created: Instant::now(),
            waiting: false,
            departure: false,
            completed: Vec::new(),
            remaining: Vec::new(),
        }
    }
    pub(super) fn restores(&self) -> bool {
        self.request["operation"] == "recycleRestore"
    }
}

fn target(row: &Value) -> Value {
    json!({"kind":row["kind"],"dn":row["dn"],"id":row["id"],"account":row["account"],"name":row["name"]})
}
fn can_restore_expiry(row: &Value) -> bool {
    row["kind"] == "user" && obstacle("accountEnforceExpiry", row).is_none()
}
fn same_exemption(row: &Value, request: &Value) -> bool {
    can_restore_expiry(row) && request["snapshot"]["before"] == row["flags"].to_string()
}

impl State {
    pub(crate) fn departure_plan(&self) -> bool {
        self.edit_plan.as_ref().is_some_and(|d| d.departure)
    }

    /// L’interrupteur des champs LDAP s’applique aussi à un aperçu déjà prêt.
    pub(crate) fn technical_plan(&self) -> bool {
        self.edit_plan
            .as_ref()
            .is_some_and(|d| edits::technical(field(&d.request, "field")).is_some())
    }

    /// Temps restant de l’aperçu que porte cette écriture. Les gestes sans
    /// aperçu n’ont que l’échéance de leur confirmation.
    pub(crate) fn plan_left(&self, op: &str) -> Option<Duration> {
        let edit = self.edit_plan.as_ref().map(|d| (&d.request, d.created));
        let group = self.group_plan.as_ref().map(group_lifecycle::Draft::dated);
        let arrival = self.arrival.as_ref().map(arrival::Arrival::dated);
        [edit, group, arrival]
            .into_iter()
            .flatten()
            .find(|(request, _)| request["operation"] == op)
            .map(|(_, created)| Duration::from_secs(120).saturating_sub(created.elapsed()))
    }

    pub(super) fn undo_target(&self, b: &Branch) -> Option<Value> {
        use crate::directory::ou_undo::WINDOW;
        if self.branch == 0
            || !group_lifecycle::creatable(b)
            || b.children.as_ref().is_some_and(|c| !c.is_empty())
            || !b.warning.is_empty()
            || b.guid.is_empty()
        {
            return None;
        }
        let now = crate::clock::utc().unix_timestamp();
        let held = self
            .recent_ous
            .get(&b.guid)
            .is_some_and(|t| t.elapsed().as_secs() < WINDOW as u64);
        let receipt = self.records.iter().any(|r| {
            r["operation"] == "ouCreate"
                && r["state"] == "verified"
                && r["type"] == "action"
                && r["dn"] == b.dn
                && r["id"] == b.guid
                && r["createdStamp"].is_string()
                && r["time"].as_i64().is_some_and(|t| {
                    now.checked_sub(t)
                        .is_some_and(|age| (0..WINDOW).contains(&age))
                })
        });
        (held || receipt)
            .then(|| json!({"kind":"ou","id":b.guid,"name":b.name,"dn":b.dn,"account":""}))
    }

    pub(super) fn edit_request(&self, op: &str) -> Data {
        let d = self
            .edit_plan
            .as_ref()
            .filter(|d| {
                self.tab == if op == "recycleRestore" { "recycle" } else { "search" }
                    && !d.waiting
                    && d.branch == self.branch
                    && d.request["operation"] == op
                    && d.created.elapsed() < Duration::from_secs(120)
            })
            .ok_or(EXPIRED)?;
        if op == "recycleRestore" {
            if !self.restorable(&d.request) {
                return Err(EXPIRED.into());
            }
            edits::question(&d.request)?;
            return Ok(d.request.clone());
        }
        let b = self.live_branch(self.branch)?;
        let o = &d.request["object"];
        if op == "ouCreate" {
            if !group_lifecycle::creatable(b)
                || group_lifecycle::parent(b) != field(o, "dn")
                || b.guid != field(o, "id")
            {
                return Err(EXPIRED.into());
            }
        } else if op == "leafDelete" && o["kind"] == "ou" {
            if self.branch == 0
                || !group_lifecycle::creatable(b)
                || b.dn != field(o, "dn")
                || b.guid != field(o, "id")
                || b.name != field(o, "name")
            {
                return Err(EXPIRED.into());
            }
        } else if op == "ouDelete" {
            if self.undo_target(b).as_ref() != Some(o) {
                return Err(EXPIRED.into());
            }
        } else if target(&self.recovery_object().ok_or(REREAD)?) != *o {
            return Err(EXPIRED.into());
        }
        if matches!(op, "userMove" | "groupMove")
            && !self.branches.iter().any(|b| {
                group_lifecycle::creatable(b)
                    && d.request["destination"]["id"] == b.guid
                    && d.request["destination"]["dn"] == b.dn
            })
        {
            return Err(EXPIRED.into());
        }
        if op == "groupMove"
            && !self.detail.as_ref().is_some_and(|row| {
                edits::same_group(row, &d.request["destination"])
                    && d.request["destination"]["version"]
                        .as_u64()
                        .is_none_or(|n| field(row, "usnChanged") == n.to_string())
            })
        {
            return Err(EXPIRED.into());
        }
        if op == "accountEnforceExpiry"
            && !self
                .detail
                .as_ref()
                .is_some_and(|row| same_exemption(row, &d.request))
        {
            return Err(EXPIRED.into());
        }
        if op == "accountHarden"
            && !self.detail.as_ref().is_some_and(|row| {
                hardening_enabled(row, field(&d.request, "value"), Some(&d.request))
            })
        {
            return Err(EXPIRED.into());
        }
        edits::question(&d.request)?;
        Ok(d.request.clone())
    }

    pub(super) fn prepare_edit(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        self.edit_plan = None;
        self.membership = None;
        if self.tab != "search" {
            return Err(STALE.into());
        }
        let b = self.live_branch(self.branch)?;
        let verb = field(input, "op");
        let op = edits::operation(verb).filter(|v| *v != verb).ok_or(STALE)?;
        let form = input.as_object().ok_or(STALE)?;
        let allowed: &[&str] = match op {
            "userMove" => &["destination", "value"],
            "groupMove" => &["destination"],
            "ouCreate" => &["name", "description", "requireParentDenial"],
            "directoryEdit" => &["field", "value", "clear"],
            "accountExpiry" => &["value", "clear"],
            "accountHarden" => &["value"],
            _ => &[],
        };
        let corrections: Vec<_> = edits::OPTIONS
            .iter()
            .filter_map(|option| {
                let (key, _, _) = option.correction.ok()?;
                (op == "accountHarden" && input[key] == "1").then_some(key)
            })
            .collect();
        if form.iter().any(|(k, v)| {
            !v.is_string()
                || k != "op"
                    && !allowed.contains(&k.as_str())
                    && !corrections.contains(&k.as_str())
                    && !(op == "ouCreate" && edits::address_fields().any(|(key, _, _, _)| key == k))
        }) || form.get("clear").is_some_and(|v| v != "1")
            || form.get("requireParentDenial").is_some_and(|v| v != "1")
        {
            return Err(STALE.into());
        }
        let clear = input["clear"] == "1";
        let selection = corrections.join(",");
        let value = if op == "accountHarden" {
            if form.contains_key("value") {
                // Ancienne fiche à choix unique. Ne pas mélanger deux formats.
                let single = field(input, "value");
                if !selection.is_empty() || input["value"] != single || single.contains(',') {
                    return Err(STALE.into());
                }
                single
            } else if selection.is_empty() {
                return Err("Cochez au moins une correction à vérifier.".into());
            } else {
                selection.as_str()
            }
        } else {
            field(
                input,
                if op == "ouCreate" {
                    "description"
                } else {
                    "value"
                },
            )
        };
        if matches!(op, "directoryEdit" | "accountExpiry") && value.is_empty() != clear {
            return Err(
                "Indiquez une valeur ou cochez la suppression en laissant le champ vide.".into(),
            );
        }
        if op == "directoryEdit"
            && (input["field"] != field(input, "field")
                || form.get("value").is_some_and(|raw| raw != value))
        {
            return Err("Retirez les espaces en début ou fin de saisie.".into());
        }
        let object = if op == "ouDelete" {
            self.undo_target(b).ok_or(EXPIRED)?
        } else if op == "ouCreate" {
            if !group_lifecycle::creatable(b) {
                return Err(STALE.into());
            }
            json!({"kind":"ou","id":b.guid,"name":field(input,"name"),"dn":group_lifecycle::parent(b),"account":""})
        } else {
            let row = self.recovery_object().ok_or(REREAD)?;
            // Un formulaire direct reçoit le même refus que le bouton absent.
            if let Some(reason) = self
                .detail
                .as_ref()
                .filter(|_| row["kind"] != "group")
                .and_then(|detail| obstacle(op, detail))
            {
                return Err(reason.into());
            }
            if op == "accountHarden"
                && !self
                    .detail
                    .as_ref()
                    .is_some_and(|r| hardening_enabled(r, value, None))
            {
                return Err(
                    "Option indisponible sur cette fiche. Vérifiez le compte et ses droits.".into(),
                );
            }
            if op == "accountEnforceExpiry" && !self.detail.as_ref().is_some_and(can_restore_expiry)
            {
                return Err("Aucune exemption vérifiable à retirer sur cette fiche.".into());
            }
            target(&row)
        };
        let mut req = json!({"action":"DirectoryEditInspect","operation":op,"object":object,"field":field(input,"field"),"value":value,"clear":clear,"snapshot":null});
        if matches!(op, "userMove" | "groupMove") {
            if form.get("value").is_some_and(|raw| raw != value) {
                return Err("Retirez les espaces en début ou fin de nom commun.".into());
            }
            let index = field(input, "destination")
                .parse::<usize>()
                .map_err(|_| STALE)?;
            let dest = self.live_branch(index)?;
            if index == 0 || !group_lifecycle::creatable(dest) {
                return Err(STALE.into());
            }
            req["destination"] = json!({"dn":dest.dn,"id":dest.guid});
            if op == "groupMove" {
                let row = self
                    .detail
                    .as_ref()
                    .filter(|v| edits::movable_group(v))
                    .ok_or(REREAD)?;
                req["destination"]["groupType"] = row["groupType"].clone();
                if !field(row, "usnChanged").is_empty()
                    || row["groupType"].as_i64().is_some_and(|t| t < 0)
                    || row["members"].as_array().is_some_and(|m| !m.is_empty())
                {
                    req["destination"]["members"] = row["members"].clone();
                    req["destination"]["version"] = json!(field(row, "usnChanged")
                        .parse::<u64>()
                        .map_err(|_| REREAD)?);
                }
            }
        }
        if op == "ouCreate" && input["requireParentDenial"] == "1" {
            req["requireParentDenial"] = json!(true);
        }
        if op == "ouCreate" {
            for (key, _, _, _) in edits::address_fields() {
                if let Some(raw) = input[key].as_str().filter(|s| !s.is_empty()) {
                    req["address"][key] = json!(raw);
                }
            }
        }
        let request = edits::preview(req, read)?;
        if op == "accountHarden"
            && !self
                .detail
                .as_ref()
                .is_some_and(|row| hardening_enabled(row, value, Some(&request)))
        {
            return Err(REREAD.into());
        }
        if op == "accountEnforceExpiry"
            && !self
                .detail
                .as_ref()
                .is_some_and(|row| same_exemption(row, &request))
        {
            return Err(REREAD.into());
        }
        self.edit_plan = Some(Draft {
            request,
            branch: self.branch,
            created: Instant::now(),
            waiting: false,
            departure: false,
            completed: Vec::new(),
            remaining: Vec::new(),
        });
        Ok(())
    }

    pub(super) fn prepare_leaf(&mut self, object: Value, read: &mut Read) -> Result<(), String> {
        let request = edits::preview(
            json!({"action":"DirectoryEditInspect","operation":"leafDelete","object":object,"snapshot":null}),
            read,
        )?;
        self.edit_plan = Some(Draft::single(request, self.branch));
        Ok(())
    }

    pub(super) fn execute_edit(&mut self, input: &Value, read: &mut Read) -> Data {
        let plan = self.recovery_request(input)?;
        let mut draft = self.edit_plan.take().ok_or(EXPIRED)?;
        let create = plan["operation"] == "ouCreate";
        let leaf = plan["operation"] == "leafDelete";
        let deleting = plan["operation"] == "ouDelete" || leaf && plan["object"]["kind"] == "ou";
        if !create && !deleting {
            self.detail = None;
            self.groups.clear();
            self.current_mut()?.past = true;
        }
        let receipt = intervention_receipt(read(&plan));
        let id = field(&receipt, "id");
        let failed = receipt["refused"] == true;
        let mut verified = !failed && receipt["verified"] == true;
        let mut message = field(&receipt, "message").to_owned();
        if verified
            && (!crate::directory::group_lifecycle::guid(id)
                || if create {
                    plan["snapshot"]["id"] == id
                } else {
                    plan["object"]["id"] != id
                })
            || message.is_empty()
            || !receipt["verified"].is_boolean()
        {
            verified = false;
            message =
                "Identité ou résultat non confirmé. Contrôlez l’annuaire sans relancer la demande."
                    .into();
        }
        if deleting {
            self.recent_ous.remove(field(&plan["object"], "id"));
            self.records.clear();
            self.close();
            self.position = None;
            let old = self.branch;
            self.branch = self.branches[old].parent;
            if verified {
                self.branches[old].live = false;
                self.pins.remove(&old);
                if let Some(children) = self.branches[self.branch].children.as_mut() {
                    children.retain(|i| *i != old)
                }
            }
            if self.load_children(self.branch, read).is_err()
                || verified && self.branches.iter().any(|b| b.live && b.guid == id)
            {
                message.push_str(" Actualisez la branche parente après réplication.")
            }
        } else if leaf {
            self.close();
            self.position = None;
            self.records.clear();
            message.push_str(" Relisez la liste pour contrôler le périmètre.");
        } else if verified && create {
            if receipt["createdStamp"].is_string() {
                self.recent_ous.retain(|_, when| {
                    when.elapsed().as_secs() < crate::directory::ou_undo::WINDOW as u64
                });
                self.recent_ous.insert(id.to_owned(), Instant::now());
            }
            if self.load_children(self.branch, read).is_err()
                || !self
                    .branches
                    .iter()
                    .any(|b| b.live && b.parent == self.branch && b.guid == id)
            {
                message.push_str(" Actualisez la branche après réplication.")
            }
        } else if !create {
            if verified {
                let issue = if self.refresh_edit(&plan, read).is_err() {
                    Some(" La fiche reste indisponible après l’envoi.")
                } else if !self
                    .detail
                    .as_ref()
                    .is_some_and(|row| edits::matches_detail(&plan, row))
                {
                    Some(" La fiche relue affiche un état différent de celui demandé.")
                } else {
                    None
                };
                if let Some(issue) = issue {
                    verified = false;
                    message.push_str(issue);
                    message.push_str(" Actualisez après réplication et contrôlez le compte sans relancer la modification.");
                }
            }
            if !verified {
                self.close()
            }
        }
        if !draft.remaining.is_empty() || !draft.completed.is_empty() {
            if verified && self.detail.is_some() {
                draft.completed.push(plan.clone());
                let _ = write!(
                    message,
                    " Corrections vérifiées · {} sur {}.",
                    draft.completed.len(),
                    draft.completed.len() + draft.remaining.len()
                );
                if !draft.remaining.is_empty() {
                    draft.request = draft.remaining.remove(0);
                    draft.waiting = true;
                    draft.created = Instant::now();
                    self.edit_plan = Some(draft);
                }
            } else {
                message.push_str(" Brouillon arrêté. Aucun autre champ ne sera envoyé. Les corrections déjà vérifiées restent en place.");
            }
        }
        if plan["operation"] == "accountDisable" {
            self.departure_disabled(&plan["object"], verified, failed);
        }
        Ok(json!({"verified":verified,"message":message,"failed":failed}))
    }

    fn refresh_edit(&mut self, plan: &Value, read: &mut Read) -> Result<(), String> {
        if matches!(field(plan, "operation"), "userMove" | "groupMove") {
            let branch = self
                .branches
                .iter()
                .position(|b| b.live && plan["destination"]["id"] == b.guid)
                .ok_or(STALE)?;
            self.close();
            self.position = None;
            self.branch = branch;
            self.search(json!({"action":"DirectoryBrowse","op":"identity","id":plan["object"]["id"],"kind":plan["object"]["kind"]}),read,false,None)?;
            self.preview = Some(0);
        }
        self.details(read)
    }

    fn move_panel(&self, out: &mut String, row: &Value) {
        let Some((_, source)) = crate::directory::split_dn(field(row, "dn")) else {
            return;
        };
        if !source
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("OU="))
        {
            return;
        }
        let group = row["kind"] == "group";
        let (feature, prepare, title) = if group {
            if !edits::movable_group(row) {
                return;
            }
            ("groupMove", "prepareGroupMove", "Déplacer le groupe")
        } else {
            ("userMove", "prepareUserMove", "Déplacer l’utilisateur")
        };
        let _ = write!(
            out,
            r#"<details class="ad-edit ad-{feature}"><summary>{title}</summary>
          <form><label class="field"><span>Destination dans l’arbre</span><select name="destination" required>
          <option value="">Choisir une sous-unité…</option>"#
        );
        let mut choices = 0;
        for (i, b) in self.branches.iter().enumerate().skip(1) {
            if group_lifecycle::creatable(b)
                && !b.dn.eq_ignore_ascii_case(source)
                && crate::directory::group_lifecycle::guid(&b.guid)
            {
                let _ = write!(out, r#"<option value="{i}">{}</option>"#, e(&b.dn));
                choices += 1;
            }
        }
        out.push_str("</select></label>");
        if group {
            out.push_str("<small>Groupe sans parent, sans compte principal et sans protection. Le type, le nom et les membres relus sont contrôlés après déplacement.</small>");
        } else {
            out.push_str(r#"<label class="field"><span>Nouveau nom commun (CN) · facultatif</span><input name="value" maxlength="64" autocomplete="off" placeholder="Conserver le nom actuel"></label>"#);
        }
        let _ = write!(
            out,
            r#"<button class="outline" data-op="{prepare}"{}>Vérifier le déplacement</button>
            <small>Dépliez les branches pour charger les destinations. L’identifiant de connexion reste inchangé. Les autorisations héritées peuvent changer.</small></form></details>"#,
            if choices == 0 { " disabled" } else { "" }
        );
    }

    /// Unité parente, nommée en entier, avec l’état de sa dernière lecture.
    fn parent_state(&self, b: &Branch) -> String {
        format!(
            r#"<div class="ad-parent"><small>Unité parente</small><code class="ad-path">{}</code><small>{}. La vérification relit cette unité avant tout envoi.</small></div>"#,
            e(group_lifecycle::parent(b)),
            tree::reading_state(b)
        )
    }

    pub(super) fn edit_tools(&self, out: &mut String) {
        if let Some(d) = &self.edit_plan {
            if d.multi_panel(out) {
                return;
            }
            let op = field(&d.request, "operation");
            let (Ok(question), Ok(rows)) = (edits::question(&d.request), changes::account(&d.request)) else {
                return;
            };
            let _ = write!(
                out,
                r#"<section class="card ad-edit-plan ad-{op}"><h2>Vérifier avant confirmation</h2><p>{}</p>{}{}<small>La confirmation expire après deux minutes. Aucune écriture à ce stade.</small><div class="actions"><button class="outline" data-op="cancelEditPlan">Annuler</button><button class="danger{}" data-op="{op}">Confirmer…</button></div></section>"#,
                e(&question),
                changes::table(&rows),
                self.branches
                    .get(self.branch)
                    .filter(|_| op == "ouCreate")
                    .map(|b| self.parent_state(b))
                    .unwrap_or_default(),
                if self.technical_plan() {
                    " ad-technical-edit"
                } else if d.departure {
                    " ad-from-accountDeparture"
                } else {
                    ""
                }
            );
            return;
        }
        let Some(b) = self
            .branches
            .get(self.branch)
            .filter(|b| group_lifecycle::creatable(b))
        else {
            return;
        };
        let _ = write!(
            out,
            r#"<details class="ad-edit ad-ouCreate"><summary>Créer une sous-unité</summary>
            {}<form>
            <label class="field"><span>Nom de l’unité · virgules et accents acceptés</span><input name="name" maxlength="64" required autocomplete="off"></label>
            <label class="field"><span>Description facultative</span><input name="description" maxlength="256" autocomplete="off"></label>
            <details><summary>Adresse et bureau · facultatifs</summary><div class="ws-grid">"#,
            self.parent_state(b)
        );
        for (key, label, _, limit) in edits::address_fields() {
            let _ = write!(
                out,
                r#"<label class="field"><span>{label}</span><input name="{key}" maxlength="{limit}" autocomplete="off"></label>"#
            );
        }
        out.push_str(r#"</div></details><label><input type="checkbox" name="requireParentDenial" value="1"> Exiger que le parent refuse déjà la suppression de ses enfants</label>
            <small>La console contrôle les protections existantes sans changer les permissions. Le parent seul ne suffit pas à protéger la nouvelle unité.</small>
            <button class="outline" data-op="prepareOuCreate">Vérifier la création</button></form></details>"#);
        if self.undo_target(b).is_some() {
            out.push_str(r#"<details class="ad-edit ad-ouDelete"><summary>Annuler la création de cette unité</summary>
            <p>Uniquement dans les deux heures suivant une création vérifiée, si l’unité reste vide, inchangée et sans lien de stratégie.</p>
            <button class="outline" data-op="prepareOuDelete">Vérifier avant suppression</button></details>"#);
        }
    }

    pub(super) fn edit_fields(&self, out: &mut String, row: &Value) {
        let pending = self.edit_plan.is_some() || self.group_plan.is_some();
        gestures_panel(out, row, pending);
        options_panel(out, row, pending);
        if pending {
            return;
        }
        if let Some(cause) = obstacle("directoryEdit", row).filter(|_| row["kind"] != "group") {
            let _ = write!(
                out,
                r#"<p class="ws-alert ad-closed">Corrections indisponibles sur cette fiche. {cause}</p>"#
            );
            return;
        }
        out.push_str(
            r#"<details class="ad-edit ad-directoryEdit"><summary>Corriger la fiche</summary><form>
          <label class="field"><span>Champ</span><select name="field">"#,
        );
        for (key, label) in edits::fields(field(row, "kind")) {
            let _ = write!(out, r#"<option value="{key}">{label}</option>"#);
        }
        if row["kind"] == "user" {
            for &(name, _) in edits::TECHNICAL {
                let _ = write!(
                    out,
                    r#"<option class="ad-technical-edit" value="{name}">LDAP · {name}</option>"#
                );
            }
        }
        out.push_str("</select></label>");
        if row["kind"] == "user" {
            out.push_str(r#"<small class="ad-technical-edit">Champs LDAP · relisez d’abord la valeur avec « Relire un champ technique ». La vérification relit uniquement la propriété choisie. Les extensions nécessitent un schéma et des droits compatibles.</small>"#);
        }
        attributes::panel(out, row);
        out.push_str(r#"
          <label class="field"><span>Nouvelle valeur</span><input name="value" maxlength="256" autocomplete="off"></label>
          <label><input type="checkbox" name="clear" value="1"> Effacer le champ</label>
          <button class="outline" data-op="prepareDirectoryEdit">Vérifier la correction</button>
          <small>Un champ par intervention. Pour effacer sa valeur, laissez la saisie vide et cochez la case.</small>
          </form></details>"#);
        multi::form(out, row);
        if row["kind"] == "group" {
            self.move_panel(out, row);
            return;
        }
        if row["kind"] == "user" {
            self.move_panel(out, row);
        }
        if row["kind"] == "user" && obstacle("accountExpiry", row).is_none() {
            out.push_str(r#"<details class="ad-edit ad-accountExpiry"><summary>Modifier l’expiration du compte</summary><form>
              <label class="field"><span>Dernier jour d’accès inclus · UTC</span><input type="date" name="value"></label>
              <label><input type="checkbox" name="clear" value="1"> Supprimer l’échéance</label>
              <button class="outline" data-op="prepareAccountExpiry">Vérifier l’échéance</button></form></details>"#);
        }
        out.push_str(r#"<div class="actions">"#);
        if row["kind"] == "user" && obstacle("accountForceChange", row).is_none() {
            out.push_str(r#"<button class="outline ad-accountForceChange" data-op="prepareAccountForceChange">Exiger un nouveau mot de passe…</button>"#);
        }
        if can_restore_expiry(row) {
            out.push_str(r#"<button class="outline ad-accountEnforceExpiry" data-op="prepareAccountEnforceExpiry">Rétablir l’expiration normale du mot de passe…</button>"#);
        }
        if obstacle("accountDisable", row).is_none() {
            out.push_str(r#"<button class="outline ad-accountDisable" data-op="prepareAccountDisable">Désactiver le compte…</button>"#);
        }
        out.push_str("</div>");
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    mod multi;
    mod options;
    pub(in crate::domenia) mod reading;
    const ID: &str = "abbbbbbb-1111-4333-8444-aaaaaaaaaaaa";
    const OTHER: &str = "11111111-2222-4333-8444-555555555555";
    fn row() -> Value {
        json!({"kind":"user","id":ID,"name":"Exemple","account":"exemple","enabled":true,
        "dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),"flags":512,"title":"Avant",
        "mustChange":false,"accountExpiry":"never"})
    }
    fn no_read(_: &Value) -> Data {
        panic!("Consultation inattendue")
    }
    fn card() -> State {
        let mut s = State::default();
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
        ] {
            s.run(&form, &[], &[], &mut |q| {
                Ok(json!({"op":q["op"],"base":q["base"],"rows":[row()]}))
            })
            .unwrap();
        }
        s
    }
    fn input() -> Value {
        json!({"op":"prepareDirectoryEdit","field":"title","value":"Après <&>"})
    }
    fn inspect(q: &Value) -> Data {
        assert_eq!(q["action"], "DirectoryEditInspect");
        assert_eq!(q["object"]["id"], ID);
        Ok(json!({"id":ID,"stamp":format!("{OTHER}:15"),"before":"Avant","link":"","linkedId":""}))
    }

    #[test]
    fn technical_field_uses_preview_only_and_discards_values_after_verification() {
        let mut s = card();
        let mut page = String::new();
        s.edit_fields(&mut page, &row());
        for &(name, _) in edits::TECHNICAL {
            assert!(page.contains(&format!("LDAP · {name}")));
            assert!(!page.contains(&format!("set_{name}")));
        }
        let mut ask = input();
        ask["field"] = json!("employeeID ");
        assert!(s.run(&ask, &[], &[], &mut no_read).is_err());
        ask["field"] = json!("extensionAttribute15");
        assert!(s.run(&ask, &[], &[], &mut |_| Err("Refus".into())).is_err());
        let preview = s
            .run(&ask, &[], &[], &mut |q| {
                assert_eq!(q["field"], "extensionAttribute15");
                let mut result = inspect(q)?;
                result["before"] = json!("Test <avant>");
                Ok(result)
            })
            .unwrap();
        let html = field(&preview, "html");
        assert!(html.contains("Test &lt;avant&gt;") && html.contains("Après &lt;&amp;&gt;"));
        let cmd = json!({"op":"directoryEdit"});
        let reply = s
            .run(&cmd, &[], &[], &mut |q| {
                if q["action"] == "DirectoryEdit" {
                    assert_eq!(q["snapshot"]["before"], "Test <avant>");
                    assert_eq!(q["field"], "extensionAttribute15");
                    return Ok(json!({"id":ID,"verified":true,"message":"Contrôle"}));
                }
                assert_eq!(q["op"], "detail");
                assert!(q.get("field").is_none());
                Ok(json!({"op":"detail","rows":[row()]}))
            })
            .unwrap();
        assert_eq!(reply["verified"], true);
        assert!(s
            .detail
            .as_ref()
            .unwrap()
            .get("extensionAttribute15")
            .is_none());
        assert!(!reply.to_string().contains("Test &lt;avant&gt;"));
        assert!(s.recovery_request(&cmd).is_err());
    }

    #[test]
    fn technical_profile_on_disabled_cards_is_read_only() {
        let mut row = row();
        row["enabled"] = json!(false);
        row["given"] = json!("<exemple>");
        row["private"] = json!("exclu");
        let mut html = String::new();
        State::default().edit_fields(&mut html, &row);
        attributes::inventory(&mut html, &row);
        assert!(html.contains("givenName") && html.contains("&lt;exemple&gt;"));
        assert!(!html.contains("<form") && !html.contains("data-op="));
        assert!(!html.contains("exclu") && !html.contains("<exemple>"));
    }
    #[test]
    fn checkbox_set_has_one_preview_bound_to_all_flags() {
        let mut s = card();
        s.detail.as_mut().unwrap()["flags"] = json!(0x220);
        for bad in [
            json!({}),
            json!({"required":"0"}),
            json!({"value":"sensitive","required":"1"}),
            json!({"preauth":"1","required":"1"}),
            json!({"delegate":"1"}),
        ] {
            let mut input = bad;
            input["op"] = json!("prepareAccountHarden");
            assert!(s.run(&input, &[], &[], &mut no_read).is_err());
        }
        let prep = json!({"op":"prepareAccountHarden","required":"1","sensitive":"1"});
        s.run(&prep, &[], &[], &mut |q| {
            assert_eq!(q["value"], "sensitive,required");
            let mut response = inspect(q)?;
            response["before"] = json!("544");
            Ok(response)
        })
        .unwrap();
        let action = json!({"op":"accountHarden"});
        let plan = s.recovery_request(&action).unwrap();
        let message = edits::question(&plan).unwrap();
        assert!(message.contains("délégation") && message.contains("Exiger un mot de passe"));
        s.detail.as_mut().unwrap()["flags"] = json!(0x200);
        assert!(s.recovery_request(&action).is_err());
    }

    #[test]
    fn options_are_bound_to_the_card_and_must_be_rechecked_before_send() {
        let mut s = card();
        let prep = json!({"op":"prepareAccountHarden","value":"sensitive"});
        let action = json!({"op":"accountHarden"});
        let mut html = String::new();
        s.edit_fields(&mut html, s.detail.as_ref().unwrap());
        assert!(html.contains("prepareAccountHarden") && html.contains("Carte à puce"));
        for value in ["512", "preauth", "delegate", "smartcard"] {
            let mut invalid = prep.clone();
            invalid["value"] = json!(value);
            assert!(s.run(&invalid, &[], &[], &mut no_read).is_err());
        }
        let mut preflight = |q: &Value| {
            let mut response = inspect(q)?;
            response["before"] = json!("512");
            Ok(response)
        };
        s.run(&prep, &[], &[], &mut preflight).unwrap();
        assert!(s.recovery_request(&action).is_ok());
        s.detail.as_mut().unwrap()["flags"] = json!(0x10200);
        assert!(s.recovery_request(&action).is_err());
        assert!(s.run(&prep, &[], &[], &mut preflight).is_err());
        s.detail.as_mut().unwrap()["delegation"] = json!({"enable":false});
        assert!(s.run(&prep, &[], &[], &mut no_read).is_err());
    }

    #[test]
    fn account_exemption_requires_a_known_ordinary_card_and_independent_confirmation() {
        let mut s = card();
        let prepare = json!({"op":"prepareAccountEnforceExpiry"});
        let action = json!({"op":"accountEnforceExpiry"});
        assert!(s.run(&prepare, &[], &[], &mut no_read).is_err());
        let row = s.detail.as_mut().unwrap();
        row["flags"] = json!(66048);
        row["pwdNever"] = json!(true);
        row["pwdSetAt"] = json!("date");
        let mut html = String::new();
        s.edit_fields(&mut html, s.detail.as_ref().unwrap());
        assert!(html.contains("prepareAccountEnforceExpiry"));
        assert!(html.contains("set_surname") && html.contains("set_postal"));
        assert!(s
            .run(
                &json!({"op":"prepareAccountEnforceExpiry","flags":"512"}),
                &[],
                &[],
                &mut no_read
            )
            .is_err());
        let mut preflight = |q: &Value| {
            let mut answer = inspect(q)?;
            answer["before"] = json!("66048");
            Ok(answer)
        };
        let preview = s.run(&prepare, &[], &[], &mut preflight).unwrap();
        assert!(field(&preview, "html").contains("immédiatement"));
        assert!(s.recovery_request(&json!({"op":"accountDisable"})).is_err());
        assert!(s.recovery_request(&action).is_ok());
        s.detail.as_mut().unwrap()["flags"] = json!(0x110200);
        assert!(s.recovery_request(&action).is_err());
        assert!(s.run(&prepare, &[], &[], &mut preflight).is_err());
        s.detail.as_mut().unwrap()["flags"] = json!(66048);
        s.run(&prepare, &[], &[], &mut preflight).unwrap();
        s.detail.as_mut().unwrap()["pwdNever"] = json!(false);
        assert!(s.recovery_request(&action).is_err());
        // Une délégation retirée entre-temps ferme le bouton, l’aperçu et l’envoi.
        let row = s.detail.as_mut().unwrap();
        row["pwdNever"] = json!(true);
        row["delegation"] = json!({"enable":false});
        assert_eq!(
            s.recovery_request(&action).unwrap_err(),
            "Aperçu absent ou expiré. Vérifiez à nouveau l’intervention."
        );
        s.run(&json!({"op":"cancelEditPlan"}), &[], &[], &mut no_read)
            .unwrap();
        let mut html = String::new();
        s.edit_fields(&mut html, s.detail.as_ref().unwrap());
        assert!(!html.contains("prepareAccountEnforceExpiry"));
        assert_eq!(
            s.run(&prepare, &[], &[], &mut no_read).unwrap_err(),
            "Écriture des options non signalée pour le compte connecté."
        );
    }

    #[test]
    fn distribution_move_rechecks_card_and_loaded_destination() {
        let mut s = card();
        let mut group = row();
        group["kind"] = json!("group");
        group["groupType"] = json!(8);
        group["members"] = json!([]);
        group["groups"] = json!([]);
        group["groupsPartial"] = json!(false);
        group["membersPartial"] = json!(false);
        s.current_mut().unwrap().rows[0] = group.clone();
        s.detail = Some(group.clone());
        let target = format!("OU=Cible,{}", crate::enterprise::active().scope);
        s.branches.push(Branch {
            dn: target.clone(),
            guid: OTHER.into(),
            name: "Cible".into(),
            live: true,
            ..Default::default()
        });
        s.branches[0].children = Some(vec![1]);
        let mut html = String::new();
        s.edit_fields(&mut html, &group);
        assert!(html.contains("prepareGroupMove") && !html.contains("prepareUserMove"));
        let prepare = json!({"op":"prepareGroupMove","destination":"1"});
        let action = json!({"op":"groupMove"});
        let mut preflight = |q: &Value| {
            assert_eq!(q["action"], "DirectoryEditInspect");
            assert_eq!(
                q["destination"],
                json!({"id":OTHER,"dn":target,"groupType":8})
            );
            Ok(
                json!({"id":ID,"stamp":format!("{OTHER}:15"),"before":"Exemple","link":target,"linkedId":OTHER}),
            )
        };
        s.run(&prepare, &[], &[], &mut preflight).unwrap();
        assert!(s.recovery_request(&action).is_ok());
        assert!(s.recovery_request(&json!({"op":"userMove"})).is_err());
        s.detail.as_mut().unwrap()["membersPartial"] = json!(true);
        assert!(s.recovery_request(&action).is_err());
        s.detail.as_mut().unwrap()["membersPartial"] = json!(false);
        s.branches[1].live = false;
        assert!(s.recovery_request(&action).is_err());
        s.branches[1].live = true;
        s.detail.as_mut().unwrap()["groupType"] = json!(-2147483640);
        assert!(s.run(&prepare, &[], &[], &mut no_read).is_err());
        s.detail = Some(group.clone());
        s.run(&prepare, &[], &[], &mut preflight).unwrap();
        let expected = s.recovery_request(&action).unwrap();
        group["dn"] = json!(format!("CN=Exemple,{target}"));
        let mut calls = 0;
        let result = s
            .run(&action, &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q, &expected);
                    return Ok(json!({"verified":true,"id":ID,"message":"Groupe déplacé"}));
                }
                assert_eq!(q["kind"], "group");
                assert_eq!(q["id"], ID);
                assert_eq!(q["op"], if calls == 2 { "identity" } else { "detail" });
                Ok(json!({"op":if calls==2 {"list"} else {"detail"},"rows":[group]}))
            })
            .unwrap();
        assert_eq!(result["verified"], true);
        assert_eq!(calls, 3);
        assert_eq!(s.branch, 1);
        assert!(s.recovery_request(&action).is_err());
    }

    #[test]
    fn ou_optional_address_is_validated_and_displayed_before_creation() {
        let mut s = card();
        let mut input = json!({"op":"prepareOuCreate","name":"Salle","office":"Salle B","street":"Adresse","city":"Ville <&>","region":"","postal":"AB 01","requireParentDenial":"1"});
        let mut inspect = |q: &Value| {
            assert_eq!(q["action"], "DirectoryEditInspect");
            assert_eq!(
                q["address"],
                json!({"street":"Adresse","city":"Ville <&>","postal":"AB 01","office":"Salle B"})
            );
            assert_eq!(q["requireParentDenial"], true);
            Ok(json!({"id":ID,"stamp":format!("{OTHER}:15"),"before":"","link":"","linkedId":""}))
        };
        let preview = s.run(&input, &[], &[], &mut inspect).unwrap();
        let html = field(&preview, "html");
        assert!(html.contains("Ville &lt;&amp;&gt;") && html.contains("Salle B"));
        let cmd = json!({"op":"ouCreate"});
        assert!(s.recovery_request(&cmd).is_ok());
        input["postal"] = json!("**");
        assert!(s.run(&input, &[], &[], &mut no_read).is_err());
        assert!(s.recovery_request(&cmd).is_err());
    }

    #[test]
    fn preview_is_bound_to_the_card_and_never_uses_an_external_target() {
        let mut s = card();
        let action = json!({"op":"directoryEdit"});
        for forged in [
            json!({"op":"prepareAccountDisable","account":"autre"}),
            json!({"op":"prepareDirectoryEdit","field":"userAccountControl","value":"512"}),
            json!({"op":"prepareAccountExpiry","value":""}),
            json!({"op":"prepareDirectoryEdit","field":"title","value":"Après","clear":"1"}),
        ] {
            assert!(s.run(&forged, &[], &[], &mut no_read).is_err());
        }
        let result = s.run(&input(), &[], &[], &mut inspect).unwrap();
        let html = field(&result, "html");
        assert!(html.contains("Après &lt;&amp;&gt;") && !html.contains("Après <&>"));
        assert!(s
            .recovery_request(&json!({"op":"directoryEdit","value":"autre"}))
            .is_err());
        assert!(s.recovery_request(&json!({"op":"accountDisable"})).is_err());
        let d = s.edit_plan.as_mut().unwrap();
        d.created = Instant::now() - Duration::from_secs(121);
        assert!(s.recovery_request(&action).is_err());
        s.run(&input(), &[], &[], &mut inspect).unwrap();
        s.run(&json!({"op":"cancelEditPlan"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(s.recovery_request(&action).is_err());
        s.run(&input(), &[], &[], &mut inspect).unwrap();
        s.detail.as_mut().unwrap()["id"] = json!(OTHER);
        assert!(s.recovery_request(&action).is_err());
    }
    #[test]
    fn undo_requires_an_original_leaf_and_returns_to_the_parent() {
        let mut state = State::default();
        let base = &crate::enterprise::active().scope;
        state
            .run(&json!({"op":"open"}), &[], &[], &mut no_read)
            .unwrap();
        let parent = format!("OU=Parent,{base}");
        let dn = format!("OU=Exemple,{parent}");
        state.branches.push(Branch {
            dn: parent.clone(),
            guid: OTHER.into(),
            name: "Parent".into(),
            live: true,
            children: Some(vec![2]),
            ..Branch::default()
        });
        state.branches.push(Branch {
            dn: dn.clone(),
            guid: ID.into(),
            name: "Exemple".into(),
            parent: 1,
            live: true,
            ..Branch::default()
        });
        state.branches[0].children = Some(vec![1]);
        state.branch = 2;
        let prepare = json!({"op":"prepareOuDelete"});
        let command = json!({"op":"ouDelete"});
        assert!(state.run(&prepare, &[], &[], &mut no_read).is_err());
        state.recent_ous.insert(ID.into(), Instant::now());
        state.branches[2].children = Some(vec![3]);
        assert!(state.run(&prepare, &[], &[], &mut no_read).is_err());
        state.branches[2].children = None;
        assert!(state
            .run(
                &json!({"op":"prepareOuDelete","key":"1"}),
                &[],
                &[],
                &mut no_read
            )
            .is_err());
        state.run(&prepare,&[],&[],&mut |q|{
            assert_eq!(q["action"],"DirectoryEditInspect");
            assert_eq!(q["object"]["dn"],dn);
            Ok(json!({"id":ID,"parentId":OTHER,"stamp":format!("{OTHER}:15"),"createdAt":OffsetDateTime::now_utc().unix_timestamp()}))
        }).unwrap();
        let frozen = state.recovery_request(&command).unwrap();
        let mut calls = 0;
        let result = state
            .run(&command, &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q, &frozen);
                    return Ok(json!({"verified":true,"id":ID,"message":"Suppression vérifiée."}));
                }
                assert_eq!(q["op"], "tree");
                assert_eq!(q["base"], parent);
                Ok(json!({"op":"tree","base":parent,"rows":[]}))
            })
            .unwrap();
        assert_eq!(result["verified"], true);
        assert_eq!(calls, 2);
        assert_eq!(state.branch, 1);
        assert!(!state.branches[2].live);
        assert!(state.recovery_request(&command).is_err());
    }

    #[test]
    fn move_uses_only_loaded_ou_and_reopens_the_same_user_by_guid() {
        let mut s = card();
        let base = &crate::enterprise::active().scope;
        let destination = format!("OU=Cible,{base}");
        let form = json!({"op":"prepareUserMove","destination":"1"});
        assert!(s.run(&form, &[], &[], &mut no_read).is_err());
        s.branches.push(Branch {
            dn: destination.clone(),
            guid: OTHER.into(),
            name: "Cible".into(),
            live: true,
            ..Branch::default()
        });
        s.branches[0].children = Some(vec![1]);
        for bad in [
            json!({"op":"prepareUserMove","destination":destination}),
            json!({"op":"prepareUserMove","destination":"1","dn":destination}),
            json!({"op":"prepareUserMove","destination":"0"}),
        ] {
            assert!(s.run(&bad, &[], &[], &mut no_read).is_err());
        }
        let mut preflight = |q: &Value| {
            assert_eq!(q["action"], "DirectoryEditInspect");
            assert_eq!(q["destination"], json!({"id":OTHER,"dn":destination}));
            Ok(
                json!({"id":ID,"stamp":format!("{OTHER}:14"),"before":"Exemple","link":destination,"linkedId":OTHER}),
            )
        };
        s.run(&form, &[], &[], &mut preflight).unwrap();
        let command = json!({"op":"userMove"});
        s.branches[1].live = false;
        assert!(s.recovery_request(&command).is_err());
        s.branches[1].live = true;
        s.run(&form, &[], &[], &mut preflight).unwrap();
        let expected = s.recovery_request(&command).unwrap();
        let mut calls = 0;
        let response = s
            .run(&command, &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q, &expected);
                    return Ok(json!({"verified":true,"id":ID,"message":"Déplacement vérifié"}));
                }
                assert_eq!(q["id"], ID);
                assert_eq!(q["op"], if calls == 2 { "identity" } else { "detail" });
                let mut moved = row();
                moved["dn"] = json!(format!("CN=Exemple,{destination}"));
                Ok(json!({"op":if calls==2{"list"}else{"detail"},"rows":[moved]}))
            })
            .unwrap();
        assert_eq!(response["verified"], true);
        assert_eq!(calls, 3);
        assert_eq!(s.branch, 1);
        assert_eq!(
            s.detail.as_ref().unwrap()["dn"],
            format!("CN=Exemple,{destination}")
        );
        assert!(s.recovery_request(&command).is_err());
    }
    #[test]
    fn one_shot_edit_checks_receipt_and_distinguishes_loss_from_rejection() {
        for expected in ["verified", "unknown", "refused", "different"] {
            let mut s = card();
            s.run(&input(), &[], &[], &mut inspect).unwrap();
            let command = json!({"op":"directoryEdit"});
            let native = s.recovery_request(&command).unwrap();
            let mut calls = 0;
            let response=s.run(&command,&[],&[],&mut |q|{
                calls+=1;
                if calls==1{
                    assert_eq!(q,&native);
                    return match expected{
                        "unknown"=>Err("Connexion interrompue.".into()),
                        "refused"=>Ok(json!({"verified":false,"refused":true,"message":"Refus"})),
                        _=>Ok(json!({"verified":true,"id":if expected=="different"{OTHER}else{ID},"message":"Contrôle"}))
                    }
                }
                assert_eq!(q["op"],"detail");
                let mut detail=row();
                detail["title"]=json!("Après <&>");
                Ok(json!({"op":"detail","rows":[detail]}))
            }).unwrap();
            assert_eq!(calls, if expected == "verified" { 2 } else { 1 });
            assert_eq!(response["verified"], expected == "verified");
            assert_eq!(response["failed"], expected == "refused");
            assert_eq!(s.detail.is_some(), expected == "verified");
            assert!(s.recovery_request(&command).is_err())
        }
    }
}
