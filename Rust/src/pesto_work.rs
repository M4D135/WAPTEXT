//! Atelier Pesto. La file vit dans la session WAPT et n'exécute aucune écriture.
//! À chaque visite, on résout les anciennes fiches par UUID dans le nouveau parc.
use crate::studio::escape;
use serde_json::{json, Value};
use std::fmt::Write;

mod model;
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

#[derive(Default)]
pub struct State {
    rules: Rules,
    plan: Plan,
    preset: Option<Settings>,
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
        self.search.clear();
        self.filter.clear();
        self.page = 0;
    }
    fn replace(&mut self, plan: Plan) {
        self.previous = Some(std::mem::replace(&mut self.plan, plan));
        self.redo = false;
        self.switch(Tab::Review);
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
            let name = field(input, "target").to_ascii_uppercase();
            if !self.rules.valid_proposal(&name) {
                return Err(if self.rules.lab0 {
                    "Indiquez le nouveau nom complet avec un numéro entre 001 et 999."
                } else {
                    "Saisissez un nom Windows valide de 1 à 15 caractères."
                }
                .into());
            }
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
            let v = json!({"source":"paste","names":format!("{};{}",row.original,name),"append":"1",
                "exclude": row.exclude.as_ref()});
            let (_, mut prepared) = model::prepare(&v, inventory, &[], &rows)?;
            let proposal = prepared.pop().ok_or("Fiche absente de la préparation.")?;
            if let Intent::Issue(reason) = &proposal.intent {
                return Err((*reason).into());
            }
            rows.insert(index, proposal);
        }
        self.previous = Some(Plan {
            settings: self.plan.settings.clone(),
            rows: std::mem::replace(&mut self.plan.rows, rows),
        });
        self.redo = false;
        Ok(())
    }
    pub fn run(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
    ) -> Result<Value, String> {
        let op = field(input, "op");
        let inventory = Inventory::new(hosts, self.rules);
        match op {
            "" | "open" => {}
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
            "plan" => {
                let (settings, rows) =
                    model::prepare(input, &inventory, selected, &self.plan.rows)?;
                self.replace(Plan { settings, rows });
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
            "unfilter" => self.switch(self.tab),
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
        let mut html = self.header(&observations, hosts.len(), selected.len());
        let mut result = json!({});
        if self.tab == Tab::Setup {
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
            self.table(&mut html, &sheet);
        }
        html.push_str("</div>");
        result["html"] = Value::String(html);
        Ok(result)
    }
}
