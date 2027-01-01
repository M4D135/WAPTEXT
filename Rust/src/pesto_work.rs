//! Préparation des postes. La file vit dans la session WAPT et n'exécute aucune écriture.
//! À chaque visite, on résout les anciennes fiches par UUID dans le nouveau parc.
use crate::studio::escape;
use serde_json::{json, Value};
use std::fmt::Write;

mod model;
mod preview;
#[cfg(test)]
mod tests;
mod view;

use model::{Intent, Inventory, Observation, Row, Rules, Settings, Status};

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Setup,
    Review,
    Audit,
    Capacity,
}

#[derive(Default)]
struct Plan {
    settings: Settings,
    rows: Vec<Row>,
}

struct HostDraft {
    name: String,
    uuid: String,
}

impl HostDraft {
    fn locate(&self, inventory: &Inventory) -> Result<usize, String> {
        inventory
            .by_uuid
            .get(&self.uuid)
            .copied()
            .flatten()
            .filter(|&i| {
                let machine = &inventory.machines[i];
                machine.name == self.name && machine.blocked.is_none()
            })
            .ok_or_else(|| "Identité absente ou modifiée. Reprenez le poste dans WAPT.".into())
    }
}

#[derive(Default)]
pub struct State {
    rules: Rules,
    plan: Plan,
    preset: Option<Settings>,
    draft: Option<HostDraft>,
    preview: Option<preview::Preview>,
    previous: Option<Plan>,
    redo: bool,
    tab: Tab,
    search: String,
    filter: String,
    page: usize,
}

impl State {
    fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.preset = None;
        self.draft = None;
        self.preview = None;
        self.reset_filter();
    }
    fn reset_filter(&mut self) {
        self.search.clear();
        self.filter.clear();
        self.page = 0;
    }
    fn replace(&mut self, plan: Plan) {
        self.previous = Some(std::mem::replace(&mut self.plan, plan));
        self.redo = false;
        self.switch(Tab::Review);
    }
    fn prepare_host(
        &mut self,
        input: &Value,
        inventory: &Inventory,
    ) -> Result<Option<usize>, String> {
        let key = field(input, "key");
        let host = key
            .parse::<usize>()
            .ok()
            .filter(|i| i.to_string() == key)
            .and_then(|i| inventory.machines.get(i))
            .ok_or("Fiche absente du relevé. Actualisez le parc.")?;
        if let Some(reason) = host.blocked {
            return Err(reason.into());
        }
        let rows = &self.plan.rows;
        // La ligne active prime sur un éventuel doublon déjà signalé dans le lot.
        let existing = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.uuid == host.uuid)
            .min_by_key(|(_, row)| matches!(row.intent, Intent::Issue(_)))
            .map(|(index, _)| index);
        if let Some(index) = existing {
            self.switch(Tab::Review);
            return Ok(Some(index));
        }
        if rows
            .iter()
            .any(|r| r.original == host.name && !r.uuid.is_empty())
        {
            return Err(
                "Ce nom figure dans le lot avec une autre identité. Vérifiez la ligne existante."
                    .into(),
            );
        }
        if self.rules.domain.is_empty() {
            return Err("Vérifiez le domaine Windows avant de préparer un renommage.".into());
        }
        self.switch(Tab::Setup);
        self.draft = Some(HostDraft {
            name: host.name.clone(),
            uuid: host.uuid.clone(),
        });
        Ok(None)
    }
    fn proposal(
        &self,
        target: &str,
        original: &str,
        exclusions: &str,
        inventory: &Inventory,
        prior: &[Row],
    ) -> Result<Vec<Row>, String> {
        let name = target.to_ascii_uppercase();
        if !self.rules.valid_proposal(&name) {
            return Err(self.rules.wanted().into());
        }
        let v = json!({"source":"paste","names":format!("{original};{name}"),"exclude":exclusions});
        let (settings, source) = model::request(&v, inventory, &[])?;
        let mut prepared = prior.to_vec();
        prepared.extend(model::prepare(&settings, &source, inventory, prior)?);
        let proposal = prepared.last().ok_or("Fiche absente de la préparation.")?;
        if let Intent::Issue(reason) = &proposal.intent {
            return Err((*reason).into());
        }
        Ok(prepared)
    }
    fn add_host(&mut self, input: &Value, inventory: &Inventory) -> Result<usize, String> {
        let draft = self
            .draft
            .as_ref()
            .ok_or("Rouvrez la fiche depuis le parc.")?;
        draft.locate(inventory)?;
        let rows = self.proposal(
            field(input, "target"),
            &draft.name,
            &self.plan.settings.exclude,
            inventory,
            &self.plan.rows,
        )?;
        if !matches!(rows.last().map(|r| &r.intent), Some(Intent::Rename(_))) {
            return Err("Le poste porte déjà ce nom. Proposez un autre nom.".into());
        }
        let index = self.plan.rows.len();
        self.replace(Plan {
            settings: self.plan.settings.clone(),
            rows,
        });
        Ok(index)
    }
    fn update_line(&mut self, input: &Value, inventory: &Inventory) -> Result<(), String> {
        let index = field(input, "key")
            .parse::<usize>()
            .ok()
            .filter(|&i| i < self.plan.rows.len())
            .ok_or("Fiche absente de la préparation. Actualisez le lot.")?;
        let mut rows = self.plan.rows.clone();
        let row = rows.remove(index);
        if field(input, "op") == "correct" {
            // Le nom d'origine et l'identité restent ceux de la fiche en mémoire.
            if row.uuid.is_empty()
                || inventory
                    .by_uuid
                    .get(&row.uuid)
                    .copied()
                    .flatten()
                    .map(|i| &inventory.machines[i].name)
                    != Some(&row.original)
            {
                return Err("Identité absente ou modifiée. Reprenez le poste dans WAPT.".into());
            }
            rows = self.proposal(
                field(input, "target"),
                &row.original,
                &row.exclude,
                inventory,
                &rows,
            )?;
            rows[index..].rotate_right(1);
        }
        self.previous = Some(Plan {
            settings: self.plan.settings.clone(),
            rows: std::mem::replace(&mut self.plan.rows, rows),
        });
        self.redo = false;
        Ok(())
    }
    // L’aperçu se corrige ligne par ligne. Le lot en place ne change pas.
    fn update_preview(
        &mut self,
        input: &Value,
        inventory: &Inventory,
        hosts: &[Value],
    ) -> Result<Vec<usize>, String> {
        let preview = self.preview.as_mut().ok_or("Relancez l’aperçu de la liste.")?;
        let (op, lot) = (field(input, "op"), &self.plan.rows);
        let index = field(input, "key")
            .parse::<usize>()
            .ok()
            .filter(|&i| i < preview.rows.len());
        let line = || index.ok_or("Ligne absente de l’aperçu. Vérifiez à nouveau la liste.");
        if op == "focus" {
            return Ok(preview.holders(line()?, inventory, lot));
        }
        if preview.stale(inventory, hosts) {
            return Err("Le relevé a changé depuis l’aperçu. Vérifiez à nouveau la liste.".into());
        }
        if op == "correct" {
            let index = line()?;
            let name = field(input, "target").to_ascii_uppercase();
            if !preview.correctable(index, inventory) {
                return Err("Cette ligne ne désigne pas un poste unique. Retirez-la ou corrigez la liste.".into());
            }
            if !self.rules.valid_proposal(&name) {
                return Err(self.rules.wanted().into());
            }
            preview.correct(index, name, inventory, lot)?;
        } else {
            let gone = if op == "drop" { [line()?].into() } else { preview.removable() };
            preview.remove(&gone, inventory, lot)?;
        }
        Ok(vec![])
    }
    pub fn run(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
    ) -> Result<Value, String> {
        let op = field(input, "op");
        let inventory = Inventory::new(hosts, self.rules);
        let mut current = None;
        let mut shown = vec![];
        match op {
            "" | "open" => {}
            "prepareHost" if input.as_object().is_some_and(|o| o.len() == 2) => {
                current = self.prepare_host(input, &inventory)?
            }
            "addHost" if input.as_object().is_some_and(|o| o.len() == 2) => {
                current = Some(self.add_host(input, &inventory)?)
            }
            "setup" => self.switch(Tab::Setup),
            "review" => self.switch(Tab::Review),
            "capacity" if self.rules.lab0 => self.switch(Tab::Capacity),
            "series" if self.rules.lab0 && self.tab == Tab::Capacity => {
                let pools = inventory.pools(&self.plan.rows);
                let (prefix, pool) = pools
                    .get_key_value(field(input, "key"))
                    .ok_or("Série absente. Actualisez le parc.")?;
                let start = pool.available().next().ok_or("La série est épuisée.")?;
                self.switch(Tab::Setup);
                self.preset = Some(Settings {
                    kind: prefix[..1].into(),
                    site: prefix[7..9].into(),
                    service: prefix[9..].into(),
                    start,
                    mode: "rename".into(),
                    ..Default::default()
                });
            }
            "audit" if self.rules.lab0 => self.switch(Tab::Audit),
            "preview" => {
                let preview = preview::Preview::new(input, &inventory, selected, &self.plan.rows)?;
                self.switch(Tab::Setup);
                self.preview = Some(preview);
            }
            "correct" | "drop" | "dropConflicts" | "focus" if self.preview.is_some() => {
                shown = self.update_preview(input, &inventory, hosts)?
            }
            "appendPreview" if input.as_object().is_some_and(|o| o.len() == 1) => {
                let preview = self
                    .preview
                    .as_ref()
                    .ok_or("Relancez l’aperçu de la liste.")?;
                let next = preview.append(&self.plan.rows, &inventory, hosts)?;
                self.replace(next);
            }
            "plan" => {
                // Même contrôle que l’aperçu. Un conflit s’affiche et le lot reste en place.
                let preview = preview::Preview::new(input, &inventory, selected, &self.plan.rows)?;
                if preview.conflicts() == 0 {
                    let next = preview.append(&self.plan.rows, &inventory, hosts)?;
                    self.replace(next);
                } else {
                    self.switch(Tab::Setup);
                    self.preview = Some(preview);
                }
            }
            "undo" => {
                let previous = self.previous.as_mut().ok_or("Rien à annuler.")?;
                std::mem::swap(&mut self.plan, previous);
                self.redo = !self.redo;
                self.switch(Tab::Review);
            }
            "drop" | "correct"
                if self.tab == Tab::Review
                    && (op != "correct" || !self.rules.domain.is_empty()) =>
            {
                self.update_line(input, &inventory)?
            }
            "clear" if self.tab == Tab::Review && !self.plan.rows.is_empty() => {
                self.replace(Plan::default())
            }
            "filter" => {
                self.search = field(input, "search")
                    .chars()
                    .take(80)
                    .collect::<String>()
                    .to_uppercase();
                self.filter = field(input, "status").chars().take(20).collect();
                self.page = 0;
            }
            "unfilter" => self.reset_filter(),
            "previous" => self.page = self.page.saturating_sub(1),
            "next" => self.page = self.page.saturating_add(1),
            "export" | "focus" if self.tab != Tab::Setup => {}
            _ => return Err("Commande de l’atelier indisponible. Actualisez la vue.".into()),
        }

        let observations = self
            .plan
            .rows
            .iter()
            .map(|row| row.observe(&inventory, hosts))
            .collect::<Vec<_>>();
        let mut html = self.header(
            &observations,
            hosts.len(),
            selected.len(),
            matches!(op, "plan" | "series" | "appendPreview") && self.preview.is_none(),
        );
        let mut result = json!({});
        if let Some(draft) = &self.draft {
            self.host_editor(&mut html, draft, &inventory);
        } else if let Some(preview) = &self.preview {
            if op == "focus" {
                if shown.is_empty() {
                    return Err("Aucune fiche WAPT pour cette ligne.".into());
                }
                result["label"] = json!(format!("Conflit de la ligne {}", preview.line(
                    field(input, "key").parse().unwrap_or_default())));
                result["focus"] = json!(shown);
            }
            let sheet = self.preview_sheet(&mut html, preview, &inventory, hosts);
            self.table(&mut html, &sheet, None, &inventory, hosts);
        } else if self.tab == Tab::Setup {
            self.editor(&mut html, selected.len());
        } else {
            let sheet = self.sheet(&inventory, hosts, &observations);
            if op == "export" {
                if sheet.rows.is_empty() {
                    return Err("Aucune ligne à enregistrer.".into());
                }
                result["export"] = Value::String(sheet.export());
            }
            if op == "focus" {
                let indices = sheet.indices();
                if indices.is_empty() {
                    return Err("Aucun poste correspondant dans WAPT.".into());
                }
                result["focus"] = json!(indices);
                result["label"] = Value::String(sheet.title.into());
            }
            self.table(&mut html, &sheet, current, &inventory, hosts);
        }
        html.push_str("</div>");
        result["html"] = Value::String(html);
        Ok(result)
    }
}
