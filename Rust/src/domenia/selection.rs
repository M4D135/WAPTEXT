//! Sélection locale, sans autorisation d’écrire. Une série ne peut préparer
//! qu’une seule fiche à la fois, avec la confirmation individuelle habituelle.
use super::*;
use crate::studio::escape as e;

mod checkpoint;
pub(super) mod report;

pub(super) const LIMIT: usize = 100;

#[derive(Default)]
pub(super) struct Selection {
    ids: BTreeSet<String>,
    only: bool,
    series: Option<Series>,
    saved: Option<(u64, Value)>,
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

    /// Coche exactement ces objets, déjà bornés par l’appelant.
    pub(super) fn take(&mut self, rows: &[Value]) {
        self.ids = rows.iter().take(LIMIT).map(guid).collect();
    }

    pub(super) fn only(&self) -> bool {
        self.only
    }

    pub(super) fn in_series(&self) -> bool {
        self.series.is_some()
    }

    /// Le compte relu redevient à relire. La série garde sa place et son suivi.
    pub(super) fn ready(&self) -> bool {
        self.series.iter().flat_map(|s| &s.items).any(|(_, step)| *step == Step::Ready)
    }
    pub(super) fn unready(&mut self) -> bool {
        let steps = self.series.iter_mut().flat_map(|s| &mut s.items);
        let mut changed = false;
        for (_, step) in steps.filter(|(_, step)| *step == Step::Ready) {
            *step = Step::Pending;
            changed = true;
        }
        changed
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
            saved: None,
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
            Self::Refused => "Refusé · aucune modification",
            Self::Uncertain => "Résultat non confirmé · à vérifier",
            Self::Verified => "Modification vérifiée",
            Self::Stopped => "Arrêté avant exécution",
        }
    }
}

struct Series {
    operation: &'static str,
    // L'échéance est validée avant la première lecture et à chaque aperçu.
    edit: Option<Value>,
    // La liste reste immuable jusqu’à la fermeture du bilan.
    items: Vec<(usize, Step)>,
    checkpoint: Option<Value>,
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

    fn resumable(&self) -> bool {
        self.current().is_none()
            && self.items.iter().any(|(_, step)| *step == Step::Stopped)
            && !self.items.iter().any(|(_, step)| *step == Step::Uncertain)
    }

    fn title(&self) -> String {
        match self.operation {
            "accountEnable" => "Réactivation de comptes".into(),
            "accountUnlock" => "Déverrouillage d’utilisateurs".into(),
            "accountDisable" => "Désactivation de comptes".into(),
            "accountForceChange" => "Changement obligatoire à la prochaine connexion".into(),
            "accountExpiry" => match self.edit.as_ref().map(|v| field(v, "value")) {
                Some(day) if !day.is_empty() => format!("Dernier jour d’accès inclus · {day} UTC"),
                _ => "Retrait de l’échéance des comptes".into(),
            },
            _ => unreachable!(),
        }
    }
}

fn candidate(row: &Value, operation: &str) -> bool {
    if field(row, "account").is_empty() {
        return false;
    }
    let user = row["kind"] == "user";
    let account = user || row["kind"] == "computer";
    match operation {
        "accountEnable" => account && row["enabled"] == false,
        "accountUnlock" => user && row["locked"] == true,
        "accountDisable" => account && row["enabled"] == true,
        "accountExpiry" => user && row["enabled"] == true,
        "accountForceChange" => {
            user && row["enabled"] == true && row["mustChange"] == false && row["pwdNever"] == false
        }
        _ => false,
    }
}

const ACTIONS: &[(&str, &str, &str)] = &[
    (
        "adPlanEnable",
        "accountEnable",
        "Préparer les réactivations",
    ),
    (
        "adPlanUnlock",
        "accountUnlock",
        "Préparer les déverrouillages",
    ),
    (
        "adPlanDisable",
        "accountDisable",
        "Préparer les désactivations",
    ),
    (
        "adPlanForceChange",
        "accountForceChange",
        "Exiger le changement de mot de passe",
    ),
    ("adPlanExpiry", "accountExpiry", "Préparer les échéances"),
];

impl Selection {
    pub(super) fn series_options(&self, out: &mut String, list: &Reading) {
        let chosen: Vec<_> = list.rows.iter().filter(|row| self.contains(row)).collect();
        for &(plan, operation, label) in ACTIONS {
            let count = chosen
                .iter()
                .filter(|row| candidate(row, operation))
                .count();
            if count == 0 {
                continue;
            }
            if operation == "accountExpiry" {
                let _ = write!(
                    out,
                    r#"<details class="ad-series ad-accountExpiry"><summary>Échéance des comptes · {count}</summary>
                 <form class="actions"><label class="field"><span>Dernier jour d’accès inclus · UTC</span><input type="date" name="value"></label>
                 <label><input type="checkbox" name="clear" value="1"> Retirer l’échéance</label>
                 <button class="outline" data-op="{plan}">{label}</button></form></details>"#
                );
            } else {
                let _ = write!(
                    out,
                    r#"<button class="outline ad-series ad-{operation}" data-op="{plan}">{label} · {count}</button>"#
                );
            }
        }
    }
}

impl State {
    pub(crate) fn series_feature(&self) -> Option<&'static str> {
        self.selection.series.as_ref().map(|s| match s.operation {
            "accountEnable" => "enableAccount",
            "accountUnlock" => "unlockAccount",
            op => op,
        })
    }

    pub(super) fn selection_action(&mut self, input: &Value, index: &Index) -> Result<(), String> {
        let op = field(input, "op");
        if self.tab != "search"
            || op != "adPlanExpiry"
                && input.as_object().map(|o| o.len()) != Some(if op == "adPick" { 2 } else { 1 })
        {
            return Err(STALE.into());
        }
        let list = self.current().ok_or(STALE)?;
        let mut ids = self.selection.ids.clone();
        let mut only = self.selection.only;
        match op {
            // « 3 » bascule une ligne. « +3,7 » et « -3,7 » cochent ou décochent celles que la page affiche.
            "adPick" => {
                let raw = field(input, "key");
                let (mode, keys) = match raw.as_bytes().first() {
                    Some(b'+') => (Some(true), &raw[1..]),
                    Some(b'-') => (Some(false), &raw[1..]),
                    _ => (None, raw),
                };
                let shown: BTreeSet<usize> = self.selection.visible(list, index).iter().map(|(i, _)| *i).collect();
                for part in keys.split(',') {
                    let i = part.parse::<usize>().ok().filter(|i| shown.contains(i)).ok_or(STALE)?;
                    let id = guid(&list.rows[i]);
                    if mode.unwrap_or(!ids.contains(&id)) {
                        ids.insert(id);
                    } else {
                        ids.remove(&id);
                    }
                }
                if ids.len() > LIMIT {
                    return Err(format!("Limite de {LIMIT} objets. Affinez le filtre ou libérez des places. Sélection inchangée."));
                }
            }
            "adUnpick" => ids.clear(),
            "adOnly" if !ids.is_empty() => only = !only,
            _ => {
                let &(_, operation, _) = ACTIONS.iter().find(|a| a.0 == op).ok_or(STALE)?;
                if list.past {
                    return Err("Actualisez le relevé avant de préparer une intervention.".into());
                }
                self.live_branch(list.branch)?;
                let edit = if let Some(&(prepare, _)) = crate::directory::account_edit::ACTIONS
                    .iter()
                    .find(|a| a.1 == operation)
                {
                    if operation == "accountExpiry" {
                        let value = input["value"].as_str().ok_or(STALE)?;
                        let clear = input.get("clear").is_some();
                        if input.as_object().map(|o| o.len()) != Some(2 + usize::from(clear))
                            || clear && input["clear"] != "1"
                            || value.is_empty() != clear
                        {
                            return Err("Indiquez une date ou cochez le retrait de l’échéance en laissant la date vide.".into());
                        }
                        if !clear {
                            crate::directory::account_edit::expiry(
                                value,
                                OffsetDateTime::now_utc(),
                            )?;
                        }
                    }
                    let mut form = input.clone();
                    form["op"] = json!(prepare);
                    Some(form)
                } else {
                    None
                };
                let mut items: Vec<_> = list
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| self.selection.contains(row))
                    .map(|(i, row)| {
                        (
                            i,
                            if candidate(row, operation) {
                                Step::Pending
                            } else {
                                Step::Excluded
                            },
                        )
                    })
                    .collect();
                items.sort_by_cached_key(|(i, _)| fold(field(&list.rows[*i], "account")));
                let series = Series {
                    checkpoint: None,
                    operation,
                    edit,
                    items,
                };
                if series.current().is_none() {
                    return Err("Aucun compte sélectionné ne remplit les critères.".into());
                }
                self.close();
                self.selection.series = Some(series);
                return Ok(());
            }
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
        {
            return Step::Changed;
        }
        if let Some(form) = self.selection.series.as_ref().and_then(|s| s.edit.clone()) {
            if !self
                .detail
                .as_ref()
                .is_some_and(|row| candidate(row, operation))
                || self.prepare_edit(&form, query).is_err()
                || self.edit_request(operation).is_err()
            {
                return Step::Changed;
            }
        } else if !crate::directory::recovery::eligible(operation, &object) {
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
        let edited = series.edit.is_some();
        let op = field(input, "op");
        if op == "adCheckpointStart" {
            return self.start_checkpoint(query);
        }
        if let Some((i, state)) = current {
            // Le délai de l’aperçu peut expirer pendant la confirmation native.
            // Dans ce cas, conserver la cible tant qu'elle n'a pas été réservée.
            if state == Step::Ready && op == operation {
                self.recovery_request(input)?;
            }
            if op == "adSkip" || state == Step::Ready && op == operation {
                self.reserve_target(i, query)?;
            }
        }
        let step = match (op, current) {
            ("adSaveSeries", _) => {
                let mut out = format!(
                    "{} · {}\r\nType\tNom\tCompte\tRésultat\r\n",
                    self.selection.series.as_ref().ok_or(STALE)?.title(),
                    self.current().ok_or(STALE)?.when
                );
                for &(i, state) in &self.selection.series.as_ref().ok_or(STALE)?.items {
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
            ("adResumeSeries", None)
                if self
                    .selection
                    .series
                    .as_ref()
                    .is_some_and(Series::resumable) =>
            {
                self.live_branch(self.current().ok_or(STALE)?.branch)?;
                for (_, step) in &mut self.selection.series.as_mut().ok_or(STALE)?.items {
                    if *step == Step::Stopped {
                        *step = Step::Pending;
                    }
                }
                return Ok(response);
            }
            ("adDismiss", None) => {
                self.selection.series = None;
                return Ok(response);
            }
            ("adStop", Some(_)) => Step::Stopped,
            ("adSkip", Some(_)) => Step::Skipped,
            ("adReviewNext", Some((i, Step::Pending))) => self.review_next(i, operation, query),
            (op, Some((_, Step::Ready))) if op == operation => {
                let outcome = if edited {
                    self.execute_edit(input, query)
                } else {
                    self.recover(input, query)
                };
                // Une réservation consommée ne doit jamais laisser une cible
                // active. Arrêt sans rejeu si le second contrôle échoue.
                response = intervention_receipt(outcome);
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
            self.reserve_target(i, query)?;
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
            e(&series.title()),
            crate::formats::text(&list.when)
        );
        if remaining > 0 && !list.past && list.warning.is_empty() && series.checkpoint.is_none() {
            out.push_str(r#"<details class="ad-series ad-checkpoint"><summary>Prévoir une reprise après fermeture</summary><p>Activez cette option avant le premier envoi. Seules les identités restant à traiter sont conservées dans le profil protégé. La cible est retirée avant chaque envoi. Après interruption, vérifiez les reçus puis choisissez « Vérifier une reprise » dans les résultats.</p><button type="button" class="soft" data-op="adCheckpointStart">Conserver la progression</button></details>"#);
        } else if series.checkpoint.as_ref().is_some_and(|v| !v.is_null()) {
            out.push_str(r#"<small class="ad-checkpoint">Liste de reprise active · Contrôlez les reçus après toute interruption.</small>"#);
        }
        if remaining > 0 {
            out.push_str(r#"<button class="outline" data-op="adStop">Arrêter la série</button>"#);
        } else {
            if series.resumable() {
                let _ = write!(
                    out,
                    r#"<button class="outline ad-series ad-{}" data-op="adResumeSeries">Reprendre les comptes non traités · {stopped}</button>"#,
                    series.operation
                );
            }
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
                let operation = series.operation;
                let label = match operation {
                    "accountEnable" => "Réactiver ce compte",
                    "accountUnlock" => "Déverrouiller ce compte",
                    "accountDisable" => "Désactiver ce compte…",
                    "accountExpiry" => "Modifier cette échéance…",
                    "accountForceChange" => "Exiger le changement…",
                    _ => unreachable!(),
                };
                let ready = if series.edit.is_some() {
                    let ready = self.edit_request(operation).and_then(|q| {
                        let question = crate::directory::account_edit::question(&q)?;
                        Ok((question, super::changes::account(&q)?))
                    });
                    if let Ok((question, rows)) = ready {
                        let _ = write!(
                            out,
                            r#"<p class="ws-alert">{}</p>{}"#,
                            e(&question),
                            super::changes::table(&rows)
                        );
                        true
                    } else {
                        out.push_str(
                            "<small>Aperçu expiré. Passez ce compte ou arrêtez la série.</small>",
                        );
                        false
                    }
                } else {
                    true
                };
                if ready {
                    let _ = write!(
                        out,
                        r#"<button class="danger ad-{operation}" data-op="{operation}">{label}</button>"#
                    );
                }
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
        let mut columns = vec![("account", "Compte"), ("name", "Nom"), ("kind", "Type"), ("state", "Suivi")];
        let day = series.edit.as_ref().filter(|_| series.operation == "accountExpiry").map(|v| field(v, "value"));
        if day.is_some() {
            columns.insert(3, ("day", "Dernier jour demandé"));
        }
        // Tableau commun : la file se trie, se copie et s’enregistre en CSV.
        let mut sheet = crate::feuille::Sheet::new("ad-queue", "File des comptes", &columns).scope(list.when.clone()).wrap();
        for &(i, step) in &series.items {
            let row = &list.rows[i];
            let mut cells = vec![row["account"].clone(), row["name"].clone(), json!(kind(row)), json!(step.label())];
            if let Some(day) = day {
                cells.insert(3, if day.is_empty() { json!("Aucune échéance") } else { crate::feuille::date(day) });
            }
            sheet.row(i, Value::Null, false, cells);
        }
        sheet.write(&mut out);
        out.push_str("</section>");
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
        Self::for_kind(kind, saved)
    }
    pub(super) fn for_kind(kind: &'static str, saved: &Value) -> Self {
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

// Les anciens masques restent aux mêmes clés. Seuls les titres et les
// masques des vues nommées sont ajoutés sous columns.views[type].
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ColumnView {
    pub(super) title: String,
    mask: u8,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ColumnViews {
    pub(super) items: Vec<ColumnView>,
    pub(super) removed: Option<ColumnView>,
}

impl ColumnViews {
    fn insert(&mut self, view: ColumnView) -> Result<(), String> {
        if self.items.len() >= 20 {
            return Err(
                "Vingt vues par type au maximum. Supprimez une vue avant de continuer.".into(),
            );
        }
        let name = fold(&view.title);
        if self.items.iter().any(|v| fold(&v.title) == name) {
            return Err("Une vue porte déjà ce nom pour ce type de résultat.".into());
        }
        self.items.insert(0, view);
        Ok(())
    }
}

impl Columns {
    pub(super) fn views(&self, saved: &Value) -> Result<ColumnViews, String> {
        if !saved["views"].is_null() && !saved["views"].is_object() {
            return Err(INVALID.into());
        }
        let raw = &saved["views"][self.kind];
        if raw.is_null() {
            return Ok(ColumnViews::default());
        }
        let views: ColumnViews = serde_json::from_value(raw.clone()).map_err(|_| INVALID)?;
        if views.items.len() > 20
            || views.items.iter().chain(&views.removed).any(|v| {
                v.title.trim().is_empty()
                    || v.title.chars().count() > 48
                    || v.title.chars().any(char::is_control)
                    || self
                        .choices
                        .iter()
                        .any(|(bit, name)| name.is_empty() && v.mask & bit != 0)
            })
        {
            return Err(INVALID.into());
        }
        Ok(views)
    }

    fn from_form(&self, input: &Value) -> Result<ColumnView, String> {
        let mut mask = 0u8;
        for (bit, title) in self.choices {
            if !title.is_empty() && field(input, &format!("c{bit}")) == "1" {
                mask |= bit;
            }
        }
        let form = input.as_object().ok_or(STALE)?;
        let title = match form.get("title") {
            Some(raw) => raw.as_str().ok_or(STALE)?.trim(),
            None => "",
        };
        if form.len() != 1 + mask.count_ones() as usize + usize::from(form.contains_key("title")) {
            return Err(STALE.into());
        }
        if title.chars().count() > 48 || title.chars().any(char::is_control) {
            return Err("Nom de vue invalide. Utilisez 48 caractères au maximum.".into());
        }
        Ok(ColumnView {
            title: title.into(),
            mask,
        })
    }
}

impl State {
    pub(super) fn columns_action(&mut self, input: &Value, query: &mut Read) -> Data {
        let list = self
            .current()
            .filter(|_| self.tab == "search")
            .ok_or(STALE)?;
        let columns = Columns::for_list(list, &self.columns);
        let kind = columns.kind;
        let op = field(input, "op");
        let save = match op {
            "adColumnsSave" => Some(columns.from_form(input)?),
            "adColumnsUse" | "adColumnsDelete"
                if input.as_object().is_some_and(|v| v.len() == 2) =>
            {
                key(input)?;
                None
            }
            "adColumnsLoad" | "adColumnsRestore"
                if input.as_object().is_some_and(|v| v.len() == 1) =>
            {
                None
            }
            _ => return Err(STALE.into()),
        };
        let mut message = "Colonnes enregistrées chargées.";
        let stored = Self::desk_columns(query, |saved| {
            let mut views = columns.views(saved)?;
            if op == "adColumnsLoad" {
                if saved[kind].is_null() {
                    message = "Aucune vue enregistrée pour ce type. Colonnes par défaut rétablies.";
                }
                return Ok(false);
            }
            // Relire la rubrique avant d'interpréter un indice de la fenêtre.
            // Les modifications d'un autre type ou dossier restent indépendantes.
            if (self.columns.is_null() && op != "adColumnsSave")
                || (!self.columns.is_null()
                    && (saved[kind] != self.columns[kind]
                        || saved["views"][kind] != self.columns["views"][kind]))
            {
                return Err("Ces vues ont changé dans une autre fenêtre. Rechargez vos vues avant de continuer.".into());
            }
            match op {
                "adColumnsSave" => {
                    let view = save.ok_or(STALE)?;
                    saved[kind] = json!(view.mask);
                    if view.title.is_empty() {
                        message = "Colonnes enregistrées sur ce poste.";
                        return Ok(true);
                    }
                    views.insert(view)?;
                    message = "Vue enregistrée et appliquée.";
                }
                "adColumnsUse" => {
                    saved[kind] = json!(views.items.get(key(input)?).ok_or(STALE)?.mask);
                    message = "Vue appliquée et mémorisée.";
                    return Ok(true);
                }
                "adColumnsDelete" => {
                    let i = key(input)?;
                    if i >= views.items.len() {
                        return Err(STALE.into());
                    }
                    views.removed = Some(views.items.remove(i));
                    message =
                        "Vue supprimée. Vous pouvez rétablir la dernière vue supprimée de ce type.";
                }
                "adColumnsRestore" => {
                    let view = views.removed.take().ok_or(STALE)?;
                    views.insert(view)?;
                    message = "Vue rétablie dans la liste.";
                }
                _ => return Err(STALE.into()),
            }
            saved["views"][kind] = json!(views);
            Ok(true)
        })?;
        self.columns = stored;
        Ok(json!({"message":message, "columnsOpen":op != "adColumnsUse"}))
    }
}

#[cfg(test)]
mod tests;
