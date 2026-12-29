//! Sélection locale, sans autorisation d’écrire. Une série ne peut préparer
//! qu’une seule fiche à la fois, avec la confirmation individuelle habituelle.
use super::*;
use crate::studio::escape as e;

pub(super) mod report;

pub(super) const LIMIT: usize = 100;

#[derive(Default)]
pub(super) struct Selection {
    ids: BTreeSet<String>,
    only: bool,
    series: Option<Series>,
}

fn guid(row: &Value) -> String {
    field(row, "id").to_ascii_lowercase()
}

impl Selection {
    pub(super) fn contains(&self, row: &Value) -> bool {
        !self.ids.is_empty() && self.ids.contains(&guid(row))
    }

    pub(super) fn len(&self) -> usize {
        self.ids.len()
    }

    pub(super) fn only(&self) -> bool {
        self.only
    }

    pub(super) fn in_series(&self) -> bool {
        self.series.is_some()
    }

    pub(super) fn reloaded(&self, list: &Reading) -> Self {
        let ids: BTreeSet<_> = list
            .rows
            .iter()
            .filter(|r| self.contains(r))
            .map(guid)
            .collect();
        Self {
            only: self.only && !ids.is_empty(),
            ids,
            series: None,
        }
    }

    pub(super) fn visible(&self, r: &Reading, index: &Index) -> Vec<(usize, Link)> {
        let mut rows = r.filtered(index);
        if self.only {
            rows.retain(|(i, _)| self.contains(&r.rows[*i]));
        }
        rows
    }

    pub(super) fn chosen(&self, r: &Reading, index: &Index) -> Vec<(usize, Link)> {
        r.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.contains(row))
            .map(|(i, row)| (i, index.link(row)))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Excluded,
    Pending,
    Ready,
    Skipped,
    ReadError,
    Changed,
    Refused,
    Uncertain,
    Verified,
    Stopped,
}

impl Step {
    fn active(self) -> bool {
        matches!(self, Self::Pending | Self::Ready)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Excluded => "Hors critères ou état inconnu",
            Self::Pending => "À relire",
            Self::Ready => "Relu · à confirmer",
            Self::Skipped => "Passé sans modification",
            Self::ReadError => "Lecture impossible · non exécuté",
            Self::Changed => "Compte modifié ou non éligible · non exécuté",
            Self::Refused => "Refus de l’annuaire",
            Self::Uncertain => "Résultat non confirmé · à vérifier",
            Self::Verified => "Modification vérifiée",
            Self::Stopped => "Arrêté avant exécution",
        }
    }
}

struct Series {
    operation: &'static str,
    // La liste reste immuable jusqu’à la fermeture du bilan.
    items: Vec<(usize, Step)>,
}

impl Series {
    fn current(&self) -> Option<(usize, Step)> {
        self.items.iter().copied().find(|(_, step)| step.active())
    }

    fn finish(&mut self, step: Step) {
        if let Some((_, current)) = self.items.iter_mut().find(|(_, state)| state.active()) {
            *current = step;
        }
    }

    fn stop(&mut self) {
        for (_, step) in &mut self.items {
            if step.active() {
                *step = Step::Stopped;
            }
        }
    }

    fn title(&self) -> &'static str {
        if self.operation == "accountEnable" {
            "Réactivation de comptes"
        } else {
            "Déverrouillage d’utilisateurs"
        }
    }
}

pub(super) fn candidate(row: &Value, enable: bool) -> bool {
    if field(row, "account").is_empty() {
        return false;
    }
    if enable {
        matches!(field(row, "kind"), "user" | "computer") && row["enabled"] == false
    } else {
        row["kind"] == "user" && row["locked"] == true
    }
}

impl State {
    pub(super) fn selection_action(&mut self, input: &Value, index: &Index) -> Result<(), String> {
        let op = field(input, "op");
        if self.tab != "search"
            || input.as_object().map(|o| o.len()) != Some(if op == "adPick" { 2 } else { 1 })
        {
            return Err(STALE.into());
        }
        let list = self.current().ok_or(STALE)?;
        let mut ids = self.selection.ids.clone();
        let mut only = self.selection.only;
        match op {
            "adPick" | "adPickPage" | "adPickResults" => {
                let rows = self.selection.visible(list, index);
                let start = list.filter.page.min(rows.len().saturating_sub(1) / SIZE) * SIZE;
                let page = rows.iter().skip(start).take(SIZE);
                if op == "adPick" {
                    let i = key(input)?;
                    if !page.into_iter().any(|(j, _)| *j == i) {
                        return Err(STALE.into());
                    }
                    let id = guid(&list.rows[i]);
                    if !ids.remove(&id) {
                        ids.insert(id);
                    }
                } else {
                    let next = if op == "adPickPage" {
                        &rows[start..(start + SIZE).min(rows.len())]
                    } else {
                        &rows[..]
                    };
                    ids.extend(
                        next.iter()
                            .map(|(i, _)| guid(&list.rows[*i]))
                            .take(LIMIT + 1),
                    );
                }
                if ids.len() > LIMIT {
                    return Err(format!("Limite de {LIMIT} objets. Affinez le filtre ou libérez des places. Sélection inchangée."));
                }
            }
            "adUnpick" => ids.clear(),
            "adOnly" if !ids.is_empty() => only = !only,
            "adPlanEnable" | "adPlanUnlock" => {
                if list.past {
                    return Err("Actualisez le relevé avant de préparer une intervention.".into());
                }
                self.live_branch(list.branch)?;
                let enable = op == "adPlanEnable";
                let mut items: Vec<_> = list
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| self.selection.contains(row))
                    .map(|(i, row)| {
                        (
                            i,
                            if candidate(row, enable) {
                                Step::Pending
                            } else {
                                Step::Excluded
                            },
                        )
                    })
                    .collect();
                items.sort_by_cached_key(|(i, _)| fold(field(&list.rows[*i], "account")));
                let series = Series {
                    operation: if enable {
                        "accountEnable"
                    } else {
                        "accountUnlock"
                    },
                    items,
                };
                if series.current().is_none() {
                    return Err("Aucun compte sélectionné ne remplit les critères.".into());
                }
                self.close();
                self.selection.series = Some(series);
                return Ok(());
            }
            _ => return Err(STALE.into()),
        }
        if op == "adOnly" || op == "adUnpick" {
            self.current_mut()?.filter.page = 0;
        }
        self.selection.only = only && !ids.is_empty();
        self.selection.ids = ids;
        Ok(())
    }

    // S’applique aussi à la préparation de la confirmation native.
    pub(super) fn check_series_target(&self, operation: &str) -> Result<(), String> {
        let Some(series) = &self.selection.series else {
            return Ok(());
        };
        let Some((i, Step::Ready)) = series.current() else {
            return Err(REREAD.into());
        };
        if series.operation != operation
            || self.preview != Some(i)
            || !self.selection.contains(self.current_row(i)?)
        {
            return Err(REREAD.into());
        }
        Ok(())
    }

    fn review_next(&mut self, i: usize, operation: &str, query: &mut Read) -> Step {
        self.close();
        self.preview = Some(i);
        if self.details(query).is_err() {
            return Step::ReadError;
        }
        // details a déjà contrôlé GUID, type et chemin. Ne jamais substituer
        // à l’aperçu un compte renommé ou dont l’état a entre-temps changé.
        let Some(object) = self.recovery_object() else {
            return Step::Changed;
        };
        let Ok(row) = self.current_row(i) else {
            return Step::Changed;
        };
        if !self.selection.contains(row)
            || ["name", "account"].iter().any(|k| object[*k] != row[*k])
            || !crate::directory::recovery::eligible(operation, &object)
        {
            return Step::Changed;
        }
        Step::Ready
    }

    pub(super) fn series_action(&mut self, input: &Value, query: &mut Read) -> Data {
        if input.as_object().map(|o| o.len()) != Some(1) {
            return Err(STALE.into());
        }
        let series = self.selection.series.as_ref().ok_or(STALE)?;
        let operation = series.operation;
        let current = series.current();
        let mut response = json!({});
        let step = match (field(input, "op"), current) {
            ("adSaveSeries", _) => {
                let mut out = format!(
                    "{} · {}\r\nType\tNom\tCompte\tRésultat\r\n",
                    series.title(),
                    self.current().ok_or(STALE)?.when
                );
                for &(i, state) in &series.items {
                    let row = self.current_row(i)?;
                    let _ = write!(
                        out,
                        "{}\t{}\t{}\t{}\r\n",
                        kind(row),
                        cell(field(row, "name")),
                        cell(field(row, "account")),
                        state.label()
                    );
                }
                return Ok(json!({"export":out}));
            }
            ("adDismiss", None) => {
                self.selection.series = None;
                return Ok(response);
            }
            ("adStop", Some(_)) => Step::Stopped,
            ("adSkip", Some(_)) => Step::Skipped,
            ("adReviewNext", Some((i, Step::Pending))) => self.review_next(i, operation, query),
            (op, Some((_, Step::Ready))) if op == operation => {
                response = self.recover(input, query)?;
                if response["cancelled"] == true {
                    Step::Skipped
                } else if response["verified"] == true {
                    Step::Verified
                } else if response["failed"] == true {
                    Step::Refused
                } else {
                    Step::Uncertain
                }
            }
            _ => return Err("Terminez ou arrêtez la série avant de changer de vue.".into()),
        };
        if matches!(step, Step::ReadError | Step::Changed) {
            let (i, _) = current.ok_or(STALE)?;
            response["message"] = json!(format!(
                "{} · {}.",
                field(self.current_row(i)?, "account"),
                step.label()
            ));
        }
        if step != Step::Ready {
            self.close();
        }
        let series = self.selection.series.as_mut().ok_or(STALE)?;
        series.finish(step);
        // Une rupture de transport peut masquer une modification effective.
        // On arrête la série sans relancer la cible ni passer à la suivante.
        if matches!(step, Step::Uncertain | Step::Stopped) {
            series.stop();
        }
        Ok(response)
    }

    pub(super) fn series_panel(&self, response: &Value) -> Option<String> {
        let series = self.selection.series.as_ref()?;
        let list = self.current()?;
        let total = series.items.len();
        let excluded = series
            .items
            .iter()
            .filter(|(_, s)| *s == Step::Excluded)
            .count();
        let count = total - excluded;
        let remaining = series.items.iter().filter(|(_, s)| s.active()).count();
        let stopped = series
            .items
            .iter()
            .filter(|(_, s)| *s == Step::Stopped)
            .count();
        let complete = count - remaining - stopped;
        let verified = series
            .items
            .iter()
            .filter(|(_, s)| *s == Step::Verified)
            .count();
        let mut out = format!(
            r#"<section class="card stack ad-queue"><div class="between"><div><h2>{}</h2><p>{total} sélectionnés · {excluded} hors critères · relevé du {}</p></div><div class="actions"><button class="outline ad-series" data-op="adSaveSeries">Exporter le suivi</button>"#,
            series.title(),
            e(&list.when)
        );
        if remaining > 0 {
            out.push_str(r#"<button class="outline" data-op="adStop">Arrêter la série</button>"#);
        } else {
            out.push_str(
                r#"<button class="soft" data-op="adDismiss">Retour aux résultats</button>"#,
            );
        }
        let _ = write!(
            out,
            r#"</div></div><div class="actions" role="status"><progress max="{count}" value="{complete}" aria-label="Progression"></progress><strong>Progression · {complete} sur {count} · Modifications vérifiées · {verified}</strong></div>"#
        );
        if stopped > 0 {
            let _ = write!(
                out,
                r#"<small>Arrêt de la série · Comptes restants sans intervention · {stopped}</small>"#
            );
        }
        if !field(response, "message").is_empty() {
            let class = if response["verified"] == true {
                "note"
            } else {
                "ws-alert"
            };
            let _ = write!(
                out,
                r#"<p class="{class}" role="status">{}</p>"#,
                e(field(response, "message"))
            );
        }
        if let Some((i, state)) = series.current() {
            let row = &list.rows[i];
            let _ = write!(
                out,
                r#"<div class="ad-series stack"><p>Chaque compte demande une relecture et une confirmation individuelle. Aucun envoi automatique. Le déverrouillage ne touche pas aux sessions Windows.</p><div><h3>{} · {}</h3><small>{}</small></div><div class="actions">"#,
                kind(row),
                e(field(row, "account")),
                e(field(row, "dn"))
            );
            if state == Step::Ready {
                let label = if series.operation == "accountEnable" {
                    "Réactiver ce compte"
                } else {
                    "Déverrouiller ce compte"
                };
                let _ = write!(
                    out,
                    r#"<button class="gradient" data-op="{}">{label}</button>"#,
                    series.operation
                );
            } else {
                out.push_str(
                    r#"<button class="soft" data-op="adReviewNext">Relire ce compte</button>"#,
                );
            }
            out.push_str(
                r#"<button class="outline" data-op="adSkip">Passer ce compte</button></div></div>"#,
            );
        } else if series.items.iter().any(|(_, s)| *s == Step::Uncertain) {
            out.push_str(r#"<p class="ws-alert">Série arrêtée. Un résultat est incertain. Vérifiez le compte dans l’annuaire avant toute nouvelle intervention.</p>"#);
        }
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Compte</th><th>Nom</th><th>Type</th><th>Suivi</th></tr></thead><tbody>"#);
        for &(i, step) in &series.items {
            let row = &list.rows[i];
            let _ = write!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                e(field(row, "account")),
                e(field(row, "name")),
                kind(row),
                step.label()
            );
        }
        out.push_str("</tbody></table></div></section>");
        Some(out)
    }
}

// Un masque par type de résultat. Seules les préférences d’affichage
// franchissent la frontière de persistance, jamais le contenu des lignes.
pub(super) struct Columns {
    pub(super) kind: &'static str,
    pub(super) mask: u8,
    pub(super) choices: [(u8, &'static str); 8],
}

impl Columns {
    pub(super) fn for_list(list: &Reading, saved: &Value) -> Self {
        let kind = match if list.filter.facet.is_empty() {
            field(&list.request, "kind")
        } else {
            &list.filter.facet
        } {
            "user" => "user",
            "computer" => "computer",
            "group" => "group",
            _ => "all",
        };
        let default = match kind {
            "group" => 2 | 16 | 32,
            "all" => 15,
            _ => 14,
        };
        let mask = saved[kind]
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .unwrap_or(default);
        let account = if kind == "group" { "" } else { "État" };
        let link = if kind == "group" {
            ""
        } else {
            "Rapprochement WAPT"
        };
        let activity = if kind == "group" {
            ""
        } else {
            "Connexion AD estimée"
        };
        let extra = match kind {
            "computer" => "Adresse DNS",
            "user" => "Fin du compte",
            _ => "Nom affiché",
        };
        Self {
            kind,
            mask,
            choices: [
                (1, "Type"),
                (2, "Compte"),
                (4, account),
                (8, link),
                (16, "Modification AD"),
                (32, "Unité"),
                (64, activity),
                (128, extra),
            ],
        }
    }
}

impl State {
    pub(super) fn columns_action(&mut self, input: &Value, query: &mut Read) -> Data {
        let list = self
            .current()
            .filter(|_| self.tab == "search")
            .ok_or(STALE)?;
        let columns = Columns::for_list(list, &self.columns);
        let mut next = None;
        if input["op"] == "adColumnsSave" {
            let mut mask = 0u8;
            for (bit, title) in columns.choices {
                if !title.is_empty() && field(input, &format!("c{bit}")) == "1" {
                    mask |= bit;
                }
            }
            if input.as_object().map(|o| o.len()) != Some(1 + mask.count_ones() as usize) {
                return Err(STALE.into());
            }
            next = Some(json!({(columns.kind): mask}));
        }
        let stored = Self::desk_columns(query, next)?;
        let message = if input["op"] == "adColumnsSave" {
            "Colonnes enregistrées sur ce poste."
        } else if stored[columns.kind].is_null() {
            "Aucune vue enregistrée pour ce type. Colonnes par défaut rétablies."
        } else {
            "Colonnes enregistrées chargées."
        };
        self.columns = stored;
        Ok(json!({"message":message}))
    }
}

#[cfg(test)]
mod tests;
