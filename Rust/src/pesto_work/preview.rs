//! Aperçu d’un lot, collé ou sélectionné. Il garde les lignes demandées, les noms
//! choisis et les motifs de conflit. Rien n’entre dans le lot tant qu’un conflit reste.
use super::*;
use model::{Source, DUPLICATE, EXISTING, MISSING, OCCUPIED, REPEATED, SHARED_NAME, SHARED_UUID, TAKEN};
use std::collections::{BTreeSet, HashSet};

pub(super) const CHOICES: &[(&str, &str)] = &[
    ("ready", "Prêts"),
    ("missing", "Absents du parc"),
    ("ambiguous", "Identités ambiguës"),
    ("duplicate", "Doublons de la liste"),
    ("existing", "Déjà dans le lot"),
    ("taken", "Nom en double"),
    ("blocked", "À corriger"),
];
const CHANGED: &str = "Le relevé a changé depuis l’aperçu. Vérifiez à nouveau la liste.";

pub(super) struct Preview {
    settings: Settings,
    source: Vec<Source>,
    /// Ajoute au lot en place. Sinon le lot généré le remplace.
    pub(super) append: bool,
    pub(super) rows: Vec<Row>,
}

impl Preview {
    pub(super) fn new(
        input: &Value,
        inventory: &Inventory,
        selected: &[usize],
        lot: &[Row],
    ) -> Result<Self, String> {
        let (settings, source) = model::request(input, inventory, selected)?;
        let append = field(input, "append") == "1" && !lot.is_empty();
        let rows = model::prepare(&settings, &source, inventory, if append { lot } else { &[] })?;
        Ok(Self {
            settings,
            source,
            append,
            rows,
        })
    }

    pub(super) fn line(&self, index: usize) -> usize {
        self.source[index].line
    }

    pub(super) fn conflicts(&self) -> usize {
        let blocked = |r: &&Row| matches!(r.intent, Intent::Issue(_));
        self.rows.iter().filter(blocked).count()
    }

    /// Un nom se corrige quand la ligne désigne un seul poste et porte un renommage. Un autre
    /// nom ne lève ni une répétition ni la présence du poste dans le lot.
    pub(super) fn correctable(&self, index: usize, inventory: &Inventory) -> bool {
        let old = inventory.names.get(&self.source[index].old).copied().flatten();
        let repeated = matches!(self.rows[index].intent, Intent::Issue(DUPLICATE | EXISTING));
        self.settings.mode != "move" && !repeated && old.is_some_and(|i| inventory.machines[i].blocked.is_none())
    }

    // Les noms déjà proposés aux autres lignes restent les mêmes après une correction.
    fn frozen(&self) -> Vec<Source> {
        let mut source = self.source.clone();
        for (line, row) in source.iter_mut().zip(&self.rows) {
            if let Intent::Rename(name) = &row.intent {
                line.fixed = Some(name.clone());
            }
        }
        source
    }

    pub(super) fn correct(
        &mut self,
        index: usize,
        name: String,
        inventory: &Inventory,
        lot: &[Row],
    ) -> Result<(), String> {
        let mut source = self.frozen();
        source[index].fixed = Some(name);
        source[index].invalid = false;
        let prior = if self.append { lot } else { &[] };
        let rows = model::prepare(&self.settings, &source, inventory, prior)?;
        if let Intent::Issue(reason) = rows[index].intent {
            return Err(reason.into());
        }
        (self.source, self.rows) = (source, rows);
        Ok(())
    }

    /// Lignes en conflit à retirer. Une ligne répétée à l’identique en garde une.
    pub(super) fn removable(&self) -> HashSet<usize> {
        let mut seen = HashSet::new();
        self.rows
            .iter()
            .enumerate()
            .filter(|(i, row)| match row.intent {
                Intent::Issue(DUPLICATE) => {
                    let line = &self.source[*i];
                    !seen.insert((&line.old, &line.fixed))
                }
                Intent::Issue(_) => true,
                _ => false,
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub(super) fn remove(
        &mut self,
        gone: &HashSet<usize>,
        inventory: &Inventory,
        lot: &[Row],
    ) -> Result<(), String> {
        let mut index = 0..;
        let mut source = self.frozen();
        source.retain(|_| !gone.contains(&index.next().unwrap_or_default()));
        let prior = if self.append { lot } else { &[] };
        self.rows = model::prepare(&self.settings, &source, inventory, prior)?;
        self.source = source;
        Ok(())
    }

    /// Fiches du parc en cause sur cette ligne : le poste, ses homonymes, les fiches de même
    /// UUID, celles qui portent le nom demandé et les autres postes qui le demandent.
    pub(super) fn holders(&self, index: usize, inventory: &Inventory, lot: &[Row]) -> Vec<usize> {
        let (line, row) = (&self.source[index], &self.rows[index]);
        let mut found: BTreeSet<_> = inventory.holders(&line.old).collect();
        let ids: HashSet<_> = found
            .iter()
            .map(|&i| &inventory.machines[i].uuid)
            .chain([&line.uuid])
            .filter(|id| !id.is_empty())
            .collect();
        found.extend((0..inventory.machines.len()).filter(|&i| ids.contains(&inventory.machines[i].uuid)));
        if let (Intent::Issue(_), Some(name)) = (&row.intent, &row.rejected) {
            found.extend(inventory.holders(name));
            for other in &self.source {
                if other.fixed.as_ref() == Some(name) {
                    found.extend(inventory.holders(&other.old));
                }
            }
            for other in lot.iter().filter(|_| self.append) {
                if matches!(&other.intent, Intent::Rename(n) if n == name) {
                    found.extend(inventory.holders(&other.original));
                }
            }
        }
        found.into_iter().collect()
    }

    pub(super) fn classify(row: &Row) -> (usize, &'static str) {
        if let Intent::Issue(reason) = row.intent {
            let group = match reason {
                MISSING => 1,
                SHARED_NAME | SHARED_UUID => 2,
                DUPLICATE => 3,
                EXISTING => 4,
                OCCUPIED | REPEATED | TAKEN => 5,
                _ => 6,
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
            return Err(CHANGED.into());
        }
        match self.conflicts() {
            0 if self.rows.is_empty() => return Err("Aucun poste à préparer. Reprenez la liste.".into()),
            0 => {}
            1 => return Err("Un conflit reste dans ce lot. Corrigez ou retirez sa ligne.".into()),
            n => return Err(format!("{n} conflits restent dans ce lot. Corrigez ou retirez leurs lignes.")),
        }
        let mut rows = if self.append { prior.to_vec() } else { Vec::new() };
        rows.extend(self.rows.iter().cloned());
        Ok(Plan {
            settings: self.settings.clone(),
            rows,
        })
    }
}
