//! Le texte collé n’est jamais rejoué pour ajouter les postes. Conserver
//! uniquement les noms validés, les identités WAPT et les motifs de refus.
use super::*;
use model::{DUPLICATE, EXISTING, MISSING, SHARED_NAME, SHARED_UUID};

pub(super) const CHOICES: &[(&str, &str)] = &[
    ("ready", "Prêts à ajouter"),
    ("missing", "Absents du parc"),
    ("ambiguous", "Identités ambiguës"),
    ("duplicate", "Doublons de la liste"),
    ("existing", "Déjà dans le lot"),
    ("blocked", "À corriger"),
];

pub(super) struct Preview {
    settings: Settings,
    pub(super) rows: Vec<Row>,
    pub(super) lines: Vec<usize>,
}

impl Preview {
    pub(super) fn new(input: &Value, inventory: &Inventory, prior: &[Row]) -> Result<Self, String> {
        let (settings, rows) = model::prepare(input, inventory, &[], prior)?;
        let lines = input["names"]
            .as_str()
            .unwrap_or_default()
            .trim_start_matches('\u{feff}')
            .lines()
            .enumerate()
            .filter_map(|(i, line)| (!line.trim().is_empty()).then_some(i + 1))
            .collect();
        Ok(Self {
            settings,
            rows,
            lines,
        })
    }

    pub(super) fn classify(row: &Row) -> (usize, &'static str) {
        if let Intent::Issue(reason) = row.intent {
            let group = match reason {
                MISSING => 1,
                SHARED_NAME | SHARED_UUID => 2,
                DUPLICATE => 3,
                EXISTING => 4,
                _ => 5,
            };
            return (group, reason);
        }
        (
            0,
            match row.intent {
                Intent::Rename(_) => "Nom proposé à vérifier dans l’annuaire",
                Intent::Move(_) => "Unité à vérifier dans l’annuaire",
                _ => "Correspondance unique dans WAPT",
            },
        )
    }

    pub(super) fn stale(&self, inventory: &Inventory, hosts: &[Value]) -> bool {
        self.rows.iter().any(|row| {
            !matches!(row.intent, Intent::Issue(_))
                && !row
                    .observe(inventory, hosts)
                    .index
                    .is_some_and(|i| inventory.machines[i].name == row.original)
        })
    }

    pub(super) fn append(
        &self,
        prior: &[Row],
        inventory: &Inventory,
        hosts: &[Value],
    ) -> Result<Plan, String> {
        if self.stale(inventory, hosts) {
            return Err("Le relevé a changé depuis l’aperçu. Vérifiez à nouveau la liste.".into());
        }
        let mut rows = prior.to_vec();
        rows.extend(
            self.rows
                .iter()
                .filter(|r| !matches!(r.intent, Intent::Issue(_)))
                .cloned(),
        );
        if prior.len() == rows.len() {
            return Err("Aucun poste à ajouter. Corrigez la liste.".into());
        }
        Ok(Plan {
            settings: self.settings.clone(),
            rows,
        })
    }
}
