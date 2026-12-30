//! Les corrections suivantes restent inertes tant que le technicien n’a pas
//! demandé leur relecture. Une seule révision peut armer une confirmation.
use super::*;

const CHANGED: &str = "Une correction, une identité liée ou le contrôleur a changé. Reprenez le brouillon depuis une fiche à jour. Aucun autre champ envoyé.";

pub(super) fn form(out: &mut String, row: &Value) {
    let kind = field(row, "kind");
    out.push_str(r#"<details class="ad-edit ad-directoryEdit"><summary>Corriger plusieurs champs</summary><form>
        <small>Renseignez uniquement les changements souhaités. Pour retirer une valeur, laissez la saisie vide et cochez Effacer. Chaque champ aura sa propre confirmation.</small>"#);
    for &(key, label, _, max, kinds) in edits::FIELDS {
        if kinds.contains(&kind) {
            let _ = write!(
                out,
                r#"<div class="stack"><label class="field"><span>{label}</span>
                <input name="set_{key}" autocomplete="off" maxlength="{max}"></label>
                <label><input type="checkbox" name="clear_{key}" value="1" aria-label="Effacer · {label}"> Effacer</label></div>"#
            );
        }
    }
    out.push_str(r#"<div class="actions"><button class="outline" data-op="adPrepareDraft">Vérifier le brouillon</button></div></form></details>"#);
}

// Construire tous les formulaires avant toute consultation. Aucun nom
// d’attribut, verbe ou identifiant libre n’est repris de la page.
fn changes(input: &Value, kind: &str) -> Result<Vec<Value>, String> {
    let fields = input.as_object().ok_or(STALE)?;
    let mut consumed = 1;
    let mut result = Vec::new();
    for (key, label) in edits::fields(kind) {
        let value = match fields.get(&format!("set_{key}")) {
            Some(raw) => {
                consumed += 1;
                raw.as_str().ok_or(STALE)?
            }
            None => "",
        };
        let clear = fields.get(&format!("clear_{key}"));
        if let Some(flag) = clear {
            if flag != "1" || !value.is_empty() {
                return Err(format!(
                    "{label} · pour effacer une valeur, laissez la saisie vide."
                ));
            }
            consumed += 1;
        } else if value.is_empty() {
            continue;
        }
        if value != value.trim() {
            return Err(format!(
                "{label} · retirez les espaces en début ou fin de saisie."
            ));
        }
        let mut form = json!({"op":"prepareDirectoryEdit","field":key,"value":value});
        if clear.is_some() {
            form["clear"] = json!("1");
        }
        result.push(form);
    }
    if fields.len() != consumed {
        return Err(STALE.into());
    }
    if result.is_empty() {
        return Err("Indiquez au moins une correction.".into());
    }
    Ok(result)
}

impl State {
    pub(in crate::domenia) fn prepare_draft(
        &mut self,
        input: &Value,
        read: &mut Read,
    ) -> Result<(), String> {
        self.edit_plan = None;
        let object = self.recovery_object().ok_or(REREAD)?;
        let mut first: Option<Draft> = None;
        for form in changes(input, field(&object, "kind"))? {
            self.prepare_edit(&form, read)?;
            let current = self.edit_plan.take().ok_or(EXPIRED)?;
            if let Some(d) = first.as_mut() {
                if current.request["object"] != d.request["object"]
                    || current.request["snapshot"]["stamp"] != d.request["snapshot"]["stamp"]
                {
                    return Err(CHANGED.into());
                }
                d.remaining.push(current.request);
            } else {
                first = Some(current);
            }
        }
        self.edit_plan = first;
        Ok(())
    }

    pub(in crate::domenia) fn draft_next(
        &mut self,
        input: &Value,
        read: &mut Read,
    ) -> Result<(), String> {
        if input.as_object().map(|o| o.len()) != Some(1) {
            return Err(STALE.into());
        }
        let mut draft = self
            .edit_plan
            .take()
            .filter(|d| {
                d.waiting
                    && d.branch == self.branch
                    && d.created.elapsed() < Duration::from_secs(120)
            })
            .ok_or(EXPIRED)?;
        let req = &draft.request;
        if target(&self.recovery_object().ok_or(REREAD)?) != req["object"] {
            return Err(CHANGED.into());
        }
        self.details(read)?;
        let row = self.detail.as_ref().ok_or(REREAD)?;
        // Un groupe hors périmètre rend la liste d’un compte partielle, sans rien
        // retirer au compte. Une fiche de groupe, elle, dépend de ses relations.
        let settled = if row["kind"] == "group" {
            field(row, "localWarning").is_empty()
        } else {
            row["enabled"] == true
        };
        if !settled
            || target(row) != req["object"]
            || draft
                .completed
                .iter()
                .any(|previous| !edits::matches_detail(previous, row))
        {
            return Err(CHANGED.into());
        }
        let mut inspect = req.clone();
        inspect["action"] = json!("DirectoryEditInspect");
        inspect["snapshot"] = Value::Null;
        let refreshed = edits::preview(inspect, read)?;
        let old = &req["snapshot"];
        let new = &refreshed["snapshot"];
        let revision = |s: &Value| -> Option<(String, u64)> {
            let (id, number) = field(s, "stamp").split_once(':')?;
            Some((id.into(), number.parse().ok()?))
        };
        let last = &draft.completed.last().ok_or(CHANGED)?["snapshot"];
        let (controller, previous) = revision(last).ok_or(CHANGED)?;
        let (next_controller, next) = revision(new).ok_or(CHANGED)?;
        if controller != next_controller
            || next <= previous
            || ["id", "before", "link", "linkedId"]
                .iter()
                .any(|k| new[*k] != old[*k])
        {
            return Err(CHANGED.into());
        }
        draft.request = refreshed;
        draft.waiting = false;
        draft.created = Instant::now();
        self.edit_plan = Some(draft);
        Ok(())
    }
}

impl Draft {
    pub(super) fn multi_panel(&self, out: &mut String) -> bool {
        if self.completed.is_empty() && self.remaining.is_empty() {
            return false;
        }
        let total = 1 + self.completed.len() + self.remaining.len();
        let _ = write!(
            out,
            r#"<section class="card ad-edit-plan ad-directoryEdit"><h2>Brouillon · {} sur {total} vérifiées</h2>
            <p>{} · {}</p><small>Une confirmation par champ. Arrêter conserve les modifications déjà vérifiées. Chaque étape expire après deux minutes.</small>
            <div class="ws-scroll"><table><thead><tr><th>Champ</th><th>Avant</th><th>Après</th><th>État</th></tr></thead><tbody>"#,
            self.completed.len(),
            e(field(&self.request["object"], "account")),
            e(field(&self.request["object"], "dn"))
        );
        let status = if self.waiting {
            "À relire"
        } else {
            "À confirmer"
        };
        for (request, state) in self
            .completed
            .iter()
            .map(|r| (r, "Vérifié"))
            .chain(std::iter::once((&self.request, status)))
            .chain(self.remaining.iter().map(|r| (r, "En attente")))
        {
            let Some((_, label)) = edits::fields(field(&request["object"], "kind"))
                .find(|(k, _)| request["field"] == *k)
            else {
                continue;
            };
            let before = field(&request["snapshot"], "before");
            let link = field(&request["snapshot"], "link");
            let after = if request["clear"] == true {
                "Champ effacé"
            } else if !link.is_empty() {
                link
            } else {
                field(request, "value")
            };
            let _ = write!(
                out,
                "<tr><th>{label}</th><td>{}</td><td>{}</td><td>{state}</td></tr>",
                e(if before.is_empty() {
                    "Aucune valeur visible"
                } else {
                    before
                }),
                e(after)
            );
        }
        out.push_str(r#"</tbody></table></div><div class="actions"><button class="outline" data-op="cancelEditPlan">Arrêter le brouillon</button>"#);
        if self.created.elapsed() >= Duration::from_secs(120) {
            out.push_str(
                "<small>Aperçu expiré. Reprenez les changements restants depuis la fiche.</small>",
            );
        } else if self.waiting {
            out.push_str(
                r#"<button class="soft" data-op="adDraftNext">Relire le champ suivant</button>"#,
            );
        } else {
            out.push_str(
                r#"<button class="danger" data-op="directoryEdit">Confirmer ce champ…</button>"#,
            );
        }
        out.push_str("</div></section>");
        true
    }
}
