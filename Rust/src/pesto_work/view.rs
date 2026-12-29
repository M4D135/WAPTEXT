//! La vue n'affiche qu'une page. Les contrôles, le bilan et les sélections
//! s'appliquent à l'intégralité des lignes du filtre.
use super::*;

const PAGE_SIZE: usize = 35;
const REVIEW: &[(&str, &str)] = &[
    ("review", "À vérifier"),
    ("blocked", "Bloqué"),
    ("match", "Vu dans WAPT"),
    ("same", "Conforme"),
];
const GENERIC_REVIEW: &[(&str, &str)] = &[
    ("review", "Nom à vérifier"),
    ("blocked", "Bloqué"),
    ("match", "Nom suivi dans WAPT"),
    ("same", "Identifié"),
];
const AUDIT: &[(&str, &str)] = &[
    ("site", "Écart de site"),
    ("outside", "Hors convention"),
    ("legacy", "Ancien numéro"),
    ("unknown", "OU à vérifier"),
    ("blocked", "Identité à vérifier"),
    ("ok", "Site concordant"),
];
const CAPACITY: &[(&str, &str)] = &[
    ("50", "50 libres ou moins"),
    ("10", "10 libres ou moins"),
    ("0", "Séries épuisées"),
];

fn option(html: &mut String, value: &str, label: &str, active: &str) {
    let _ = write!(
        html,
        r#"<option value="{}"{}>{}</option>"#,
        escape(value),
        if active == value { " selected" } else { "" },
        escape(label)
    );
}
fn button(html: &mut String, op: &str, title: &str, class: &str) {
    let _ = write!(
        html,
        r#"<button type="button" class="{class}" data-op="{op}">{}</button>"#,
        escape(title)
    );
}

pub(super) struct Sheet {
    pub(super) title: &'static str,
    headings: &'static [&'static str],
    choices: &'static [(&'static str, &'static str)],
    info: &'static str,
    pub(super) rows: Vec<Printed>,
}
pub(super) struct Printed {
    cells: Vec<String>,
    host: Option<usize>,
    line: Option<usize>,
    site: Option<String>,
    review: bool,
    series: Option<String>,
}
impl Sheet {
    pub(super) fn indices(&self) -> Vec<usize> {
        let mut seen = std::collections::HashSet::new();
        self.rows
            .iter()
            .filter_map(|r| r.host)
            .filter(|i| seen.insert(*i))
            .collect()
    }
    pub(super) fn export(&self) -> String {
        let mut out = format!(
            "WAPTEXT · {}\r\n{}\r\n{} lignes · filtre actuel, toutes pages\r\n\r\n{}\r\n",
            self.title,
            self.info,
            self.rows.len(),
            self.headings.join("\t")
        );
        for row in &self.rows {
            out.push_str(&row.cells.join("\t"));
            out.push_str("\r\n");
        }
        out
    }
}

impl State {
    pub(super) fn header(
        &self,
        observations: &[Observation],
        total: usize,
        selected: usize,
        new_batch: bool,
    ) -> String {
        let marker = if new_batch { " pe-new-batch" } else { "" };
        let mut html = format!(
            r#"<div class="stack{marker}"><div class="card tint"><div class="between"><div class="ws-row">"#
        );
        for (tab, op, label) in [
            (Tab::Setup, "setup", "Préparer un lot"),
            (Tab::Review, "review", "Mes fiches"),
            (Tab::Audit, "audit", "Contrôler le parc"),
            (Tab::Capacity, "capacity", "Numéros disponibles"),
        ] {
            if !self.rules.lab0 && matches!(tab, Tab::Audit | Tab::Capacity) {
                continue;
            }
            button(
                &mut html,
                op,
                label,
                if tab == self.tab {
                    "gradient"
                } else {
                    "outline"
                },
            )
        }
        let _ = write!(
            html,
            r#"</div><span class="tag">Sélection WAPT · {selected} sur {total}</span></div><div class="ws-grid">"#
        );
        for (value, label) in [
            (observations.len(), "Fiches du lot"),
            (
                observations
                    .iter()
                    .filter(|o| {
                        if self.rules.domain.is_empty() {
                            o.status == Status::Same
                        } else {
                            o.status == Status::Review
                        }
                    })
                    .count(),
                if self.rules.domain.is_empty() {
                    "Correspondances uniques"
                } else {
                    "À vérifier dans l’annuaire"
                },
            ),
            (
                observations
                    .iter()
                    .filter(|o| o.status == Status::Blocked)
                    .count(),
                "Fiches bloquées",
            ),
            (
                observations
                    .iter()
                    .filter(|o| o.status == Status::Match)
                    .count(),
                "Cibles vues dans WAPT",
            ),
        ] {
            let _ = write!(
                html,
                r#"<div class="ws-metric"><strong>{value}</strong><span>{label}</span></div>"#
            );
        }
        html.push_str("</div></div>");
        html
    }
    pub(super) fn host_editor(&self, html: &mut String, draft: &HostDraft, inventory: &Inventory) {
        let Ok(i) = draft.locate(inventory) else {
            html.push_str(r#"<p class="ws-alert">Identité absente ou modifiée. Rouvrez la fiche depuis Postes. Le lot est inchangé.</p>"#);
            return;
        };
        let _ = write!(
            html,
            r#"<form class="card pe-host-draft" data-key="{i}">
            <div class="between"><h3>Préparer le renommage de {}</h3><span class="tag">Un seul poste</span></div>
            <label class="field"><span>Nom proposé</span><input name="target" maxlength="15" autocomplete="off" spellcheck="false" required></label>"#,
            escape(&draft.name)
        );
        if self.rules.lab0 {
            html.push_str(
                "<small>Indiquez le nom complet de la série avec un numéro de 001 à 999.</small>",
            );
            exclusions(html, &self.plan.settings.exclude);
        } else {
            html.push_str("<small>Nom Windows de 1 à 15 caractères. Utilisez des lettres, chiffres et tirets.</small>");
        }
        html.push_str(r#"<p>Le lot conserve ses autres fiches et la sélection du parc reste inchangée. Vous vérifierez la disponibilité dans l’annuaire avant de confirmer le renommage.</p><div class="actions">"#);
        button(html, "addHost", "Ajouter au lot", "gradient");
        let _ = write!(
            html,
            r#"<button type="button" class="link" data-host="{i}" data-view="Accueil">Retour au poste</button></div></form>"#
        );
    }

    pub(super) fn editor(&self, html: &mut String, selected: usize) {
        let cfg = self.preset.as_ref().unwrap_or(&self.plan.settings);
        html.push_str(r#"<form class="stack pe-batch-draft"><div class="ws-pair"><section class="card"><h3>1 · Choisir les postes</h3><label class="field"><span>Source du lot</span><select name="source">"#);
        option(
            html,
            "selection",
            &format!("Sélection dans Postes ({selected})"),
            "selection",
        );
        option(html, "paste", "Liste collée", "selection");
        if !self.rules.lab0 {
            html.push_str(r#"</select></label><label class="field"><span>Liste collée · un poste par ligne</span>"#);
            if self.rules.domain.is_empty() {
                html.push_str(r#"<textarea rows="5" class="mono" name="names" spellcheck="false" placeholder="PC-NORD&#10;PC-SUD"></textarea></label></section>
                <section class="card"><h3>2 · Rapprocher les fiches WAPT</h3>
                <p>Utilisez les noms courts Windows. Le lot identifie les correspondances uniques, les doublons et les postes introuvables dans le parc.</p>
                <p class="note">Domaine Windows non vérifié. Seuls le rapprochement, le retour vers Postes et le bilan local sont disponibles.</p></section></div>"#);
            } else {
                let _ = write!(
                    html,
                    r#"<textarea rows="5" class="mono" name="names" spellcheck="false" placeholder="PC-NORD&#10;PC-SUD;ATELIER-02"></textarea></label></section>
                <section class="card"><h3>2 · Rapprocher ou renommer</h3><span class="tag">Domaine · {}</span>
                <p>Un nom court ou DNS suffit pour retrouver un poste. Indiquez une proposition après une tabulation ou un point-virgule, ou utilisez « Corriger » dans les fiches du lot.</p>
                <p>Nouveau nom Windows de 1 à 15 caractères, composé de lettres, de chiffres ou de tirets. Les noms réservés, déjà utilisés et les doublons sont signalés.</p>
                <p class="note">Le lot reste local. Vérifiez le nom dans l’annuaire et confirmez chaque renommage séparément.</p></section></div>"#,
                    escape(self.rules.domain)
                );
            }
            html.push_str(r#"<section class="card"><div class="ws-row">"#);
            button(html, "plan", "Rapprocher les fiches", "gradient");
            if !self.plan.rows.is_empty() {
                html.push_str(r#"<label class="check"><input type="checkbox" name="append" value="1" checked>Ajouter au lot actuel · décocher pour le remplacer</label>"#)
            }
            html.push_str("</div></section></form>");
            return;
        }
        html.push_str(r#"</select></label>
            <label class="field"><span>Liste collée · ancien nom et proposition éventuelle</span><textarea rows="4" name="names" spellcheck="false" class="mono" placeholder="PC-NORD&#10;PC-SUD;P990001AA808001"></textarea></label>
            <p>Un nom court ou DNS par ligne. Ajoutez un nom cible après une tabulation ou un point-virgule pour imposer un renommage. Chaque poste doit figurer dans WAPT.</p>
            <label class="field"><span>Intervention</span><select name="mode">"#);
        option(
            html,
            "rename",
            "Renommer et vérifier le rangement",
            &cfg.mode,
        );
        option(html, "move", "Ranger uniquement par site", &cfg.mode);
        html.push_str(r#"</select></label><p>Pour un rangement seul, le site suffit. Vous choisirez l’unité exacte lors du contrôle dans l’annuaire.</p></section>
            <section class="card"><h3>2 · Construire les noms</h3>
            <div class="ws-grid"><label class="field"><span>Type</span><select name="kind">"#);
        for (v, t) in [("", "Conserver"), ("P", "P"), ("S", "S"), ("V", "V")] {
            option(html, v, t, &cfg.kind)
        }
        let _ = write!(
            html,
            r#"</select></label>
            <label class="field"><span>Site · 2 lettres</span><input name="site" maxlength="2" placeholder="Conserver" value="{}"></label>
            <label class="field"><span>Service · 3 caractères</span><input name="service" maxlength="3" placeholder="Conserver" value="{}"></label>
            <label class="field"><span>Premier numéro</span><input name="start" maxlength="3" inputmode="numeric" value="{:03}"></label></div>
            <label class="field"><span>Numéros à exclure de cette série</span><input name="exclude" maxlength="2000" placeholder="003, 015-020, 099" value="{}"></label>
            <label class="check"><input type="checkbox" name="renumber" value="1"{}>Renuméroter aussi les postes déjà conformes</label>
            <p>Format <strong>P · 990001 · AA · 808 · 001</strong>. Un champ vide conserve le code du poste. Les numéros sont attribués dans l’ordre du lot, en évitant les exclusions, les noms et alias DNS du parc et les noms déjà proposés ou imposés dans la liste.</p></section></div>"#,
            escape(&cfg.site),
            escape(&cfg.service),
            cfg.start.max(1),
            escape(&cfg.exclude),
            if cfg.renumber { " checked" } else { "" }
        );
        html.push_str(r#"<section class="card"><div class="between"><div class="actions">"#);
        button(html, "plan", "Préparer les fiches", "gradient");
        if !self.plan.rows.is_empty() {
            html.push_str(r#"<label class="check"><input type="checkbox" name="append" value="1" checked>Ajouter au lot actuel · décocher pour le remplacer</label>"#)
        }
        html.push_str(r#"</div><span class="tag">Session en cours</span></div><p>Les propositions tiennent compte des noms WAPT et des fiches de ce lot. Elles ne réservent rien dans l’annuaire. Vérifiez et confirmez chaque opération séparément.</p></section></form>"#)
    }
    pub(super) fn sheet(
        &self,
        inventory: &Inventory,
        hosts: &[Value],
        observed: &[Observation],
    ) -> Sheet {
        let mut rows = vec![];
        let matches = |cells: &[String]| {
            self.search.is_empty()
                || cells
                    .iter()
                    .any(|s| s.to_uppercase().contains(&self.search))
        };
        let wanted = |key: &str| self.filter.is_empty() || key == self.filter;
        match self.tab {
            Tab::Review => {
                let choices = if self.rules.lab0 {
                    REVIEW
                } else {
                    GENERIC_REVIEW
                };
                for (i, (r, o)) in self.plan.rows.iter().zip(observed).enumerate() {
                    let (key, caption) = choices[match o.status {
                        Status::Review => 0,
                        Status::Blocked => 1,
                        Status::Match => 2,
                        Status::Same => 3,
                    }];
                    if !wanted(key) {
                        continue;
                    }
                    let cells = vec![
                        (i + 1).to_string(),
                        r.original.clone(),
                        r.label(),
                        caption.to_owned(),
                        o.detail.to_owned(),
                    ];
                    if matches(&cells) {
                        rows.push(Printed {
                            cells,
                            host: o.index,
                            line: Some(i),
                            site: None,
                            review: o.status == Status::Review,
                            series: None,
                        });
                    }
                }
                Sheet {
                    title: "Fiches de renommage",
                    headings: &["N°", "Poste initial", "Cible", "État", "Contrôle"],
                    choices,
                    info: if self.rules.domain.is_empty() {
                        "Rapprochement local avec les fiches du dernier relevé WAPT. Une identité ambiguë reste hors sélection."
                    } else {
                        "Lot local. Une cible vue dans WAPT reste à vérifier dans l’annuaire. Actualisez Postes pour comparer le dernier relevé."
                    },
                    rows,
                }
            }
            Tab::Audit => {
                for (i, h) in hosts.iter().enumerate() {
                    let (key, detail) = inventory.audit(i, h);
                    if !wanted(key) {
                        continue;
                    }
                    let name = &inventory.machines[i].name;
                    let prefix = model::split(name).map(|p| p.0);
                    let site = prefix.map(|p| &p[7..9]);
                    let cells = vec![
                        if name.is_empty() {
                            format!("Fiche {}", i + 1)
                        } else {
                            name.clone()
                        },
                        site.unwrap_or("—").into(),
                        prefix.map(|p| &p[9..]).unwrap_or("—").into(),
                        model::observed_site(h).unwrap_or("—").to_ascii_uppercase(),
                        detail.into(),
                    ];
                    if matches(&cells) {
                        rows.push(Printed {
                            cells,
                            host: (key != "blocked").then_some(i),
                            line: None,
                            site: site.filter(|_| key == "site").map(str::to_owned),
                            review: false,
                            series: None,
                        });
                    }
                }
                Sheet{title:"Contrôle des noms WAPT",headings:&["Poste","Site du nom","Service","Site de l’OU","Analyse"],choices:AUDIT,info:"Comparaison du nom et de l’unité remontée par WAPT. Les identités ambiguës restent hors sélection. Un écart demande une vérification.",rows}
            }
            _ => {
                let mut pools = inventory
                    .pools(&self.plan.rows)
                    .into_iter()
                    .collect::<Vec<_>>();
                pools.sort_by_key(|(_, p)| p.free());
                let ceiling = self.filter.parse::<usize>().unwrap_or(999);
                for (prefix, pool) in pools {
                    if pool.free() > ceiling {
                        continue;
                    }
                    let cells = vec![
                        prefix.clone(),
                        prefix[7..9].into(),
                        prefix[9..].into(),
                        pool.occupied.to_string(),
                        pool.planned.to_string(),
                        pool.free().to_string(),
                        pool.available()
                            .take(3)
                            .map(|n| format!("{n:03}"))
                            .collect::<Vec<_>>()
                            .join(", "),
                        pool.level().to_owned(),
                    ];
                    if matches(&cells) {
                        rows.push(Printed {
                            cells,
                            host: None,
                            line: None,
                            site: None,
                            review: false,
                            series: (pool.free() > 0).then_some(prefix),
                        });
                    }
                }
                Sheet{title:"Disponibilité des séries",headings:&["Préfixe","Site","Service","Dans WAPT","Dans le lot","Restants","Premiers libres","Capacité"],choices:CAPACITY,info:"De 001 à 999. Estimation sur les noms distincts du parc et les propositions locales, hors exclusions temporaires et réservations des autres opérateurs.",rows}
            }
        }
    }

    pub(super) fn preview_sheet(
        &self,
        html: &mut String,
        preview: &preview::Preview,
        inventory: &Inventory,
        hosts: &[Value],
    ) -> Sheet {
        let mut counts = [0usize; preview::CHOICES.len()];
        let mut rows = Vec::new();
        for (&line, row) in preview.lines.iter().zip(&preview.rows) {
            let (group, reason) = preview::Preview::classify(row);
            counts[group] += 1;
            let (key, label) = preview::CHOICES[group];
            if !self.filter.is_empty() && self.filter != key {
                continue;
            }
            let cells = vec![
                line.to_string(),
                row.original.clone(),
                row.label(),
                label.into(),
                reason.into(),
            ];
            if self.search.is_empty()
                || cells
                    .iter()
                    .any(|s| s.to_uppercase().contains(&self.search))
            {
                rows.push(Printed {
                    cells,
                    host: None,
                    line: None,
                    site: None,
                    review: false,
                    series: None,
                });
            }
        }
        html.push_str(r#"<section class="card pe-preview"><div class="between"><h3>Aperçu de la liste collée</h3><span class="tag">Lot inchangé</span></div><div class="ws-row">"#);
        for (i, &(_, label)) in preview::CHOICES.iter().enumerate() {
            let _ = write!(html, r#"<span class="tag">{label} · {}</span>"#, counts[i]);
        }
        let stale = preview.stale(inventory, hosts);
        html.push_str("</div>");
        if stale {
            html.push_str(r#"<p class="ws-alert">Le relevé a changé depuis cet aperçu. Revenez à la liste pour la vérifier à nouveau.</p>"#);
        } else if counts[0] > 0 {
            html.push_str("<p>Seules les fiches prêtes seront ajoutées, toutes pages et tous filtres confondus. La sélection du parc reste inchangée.</p>");
        }
        html.push_str(r#"<div class="actions">"#);
        if !stale && counts[0] > 0 {
            button(
                html,
                "appendPreview",
                &format!("Ajouter au lot · {}", counts[0]),
                "gradient",
            );
        }
        button(html, "setup", "Corriger la liste", "outline");
        html.push_str("</div></section>");
        Sheet {
            title: "Contrôle des lignes",
            headings: &["Ligne", "Poste", "Proposition", "État", "Détail"],
            choices: preview::CHOICES,
            info: "La recherche et les filtres servent à examiner l’aperçu.",
            rows,
        }
    }

    fn row_buttons(&self, html: &mut String, r: &Printed) {
        html.push_str(r#"<td><div class="ws-row">"#);
        if let Some(prefix) = &r.series {
            let _ = write!(
                html,
                r#"<button type="button" class="soft" data-op="series" data-key="{}">Préparer cette série</button>"#,
                escape(prefix)
            );
        }
        if let Some(i) = r.host.filter(|_| !self.rules.domain.is_empty()) {
            let _ = write!(
                html,
                r#"<button type="button" class="link" data-host="{i}" data-view="Accueil">Poste</button>"#
            );
            if let Some(code) = &r.site {
                let _ = write!(
                    html,
                    r#"<button type="button" class="soft" data-host="{i}" data-view="Ou" data-site="{}">Vérifier l’OU</button>"#,
                    escape(code)
                );
            }
        }
        if let Some(index) = r.line {
            let row = &self.plan.rows[index];
            if let Some(i) = r.host.filter(|_| !self.rules.domain.is_empty()) {
                match &row.intent {
                    Intent::Rename(name) if r.review => {
                        let _ = write!(
                            html,
                            r#"<button type="button" class="soft" data-host="{i}" data-view="Renommer" data-rename="{}">Vérifier le nom</button>"#,
                            escape(name)
                        );
                    }
                    Intent::Rename(name) => {
                        // L’UUID porte le nouveau nom dans WAPT. Le rangement
                        // reste à vérifier sans rejouer le renommage.
                        let site = if self.rules.lab0 {
                            model::split(name)
                                .map(|(prefix, _)| format!(r#" data-site="{}""#, &prefix[7..9]))
                        } else {
                            None
                        };
                        let _ = write!(
                            html,
                            r#"<button type="button" class="soft" data-host="{i}" data-view="Ou"{}>Vérifier uniquement l’OU</button>"#,
                            site.unwrap_or_default()
                        );
                    }
                    Intent::Move(code) => {
                        let _ = write!(
                            html,
                            r#"<button type="button" class="soft" data-host="{i}" data-view="Ou" data-site="{}">Vérifier l’OU</button>"#,
                            escape(code)
                        );
                    }
                    _ => {}
                }
            }
            if !self.rules.domain.is_empty()
                && !row.uuid.is_empty()
                && !matches!(row.intent, Intent::Move(_))
                && (r.review
                    || r.host.is_none()
                    || (!self.rules.lab0 && matches!(row.intent, Intent::Same)))
            {
                let value = match &row.intent {
                    Intent::Rename(name) => name.as_str(),
                    _ => row.rejected.as_deref().unwrap_or_default(),
                };
                let _ = write!(
                    html,
                    r#"<details><summary>Corriger</summary><form class="stack"><label class="field"><span>Nom proposé</span><input name="target" maxlength="15" value="{}"></label>"#,
                    escape(value)
                );
                exclusions(html, &row.exclude);
                let _ = write!(
                    html,
                    r#"<button type="button" class="outline" data-op="correct" data-key="{index}">Appliquer au lot</button></form></details>"#
                );
            }
            let _ = write!(
                html,
                r#"<button type="button" class="link" data-op="drop" data-key="{index}">Retirer</button>"#
            );
        }
        html.push_str("</div></td>");
    }
    pub(super) fn table(&mut self, html: &mut String, sheet: &Sheet, current: Option<usize>) {
        let count = sheet.rows.len();
        let pages = count.div_ceil(PAGE_SIZE).max(1);
        if let Some(index) = current {
            self.page = index / PAGE_SIZE;
        }
        self.page = self.page.min(pages - 1);
        let _ = write!(
            html,
            r#"<section class="card"><div class="between"><h3>{} · {count}</h3><div class="ws-row">"#,
            sheet.title
        );
        if self.tab == Tab::Review {
            if self.previous.is_some() {
                button(
                    html,
                    "undo",
                    if self.redo {
                        "Rétablir"
                    } else {
                        "Annuler la dernière modification"
                    },
                    "outline",
                )
            }
            if !self.plan.rows.is_empty() {
                button(html, "clear", "Vider le lot", "link")
            }
        }
        if count > 0 && self.preview.is_none() {
            button(html, "export", "Enregistrer le bilan", "outline")
        }
        let n = sheet.indices().len();
        if n > 0 {
            button(
                html,
                "focus",
                &format!("Voir dans Postes ({n})"),
                "gradient",
            )
        }
        let _ = write!(
            html,
            r#"</div></div><p>{}</p><form class="ws-row"><label class="field fill"><span>Rechercher dans le tableau</span><input type="search" name="search" maxlength="80" placeholder="Poste, site, service…" value="{}"></label><label class="field"><span>Filtrer</span><select name="status">"#,
            escape(sheet.info),
            escape(&self.search)
        );
        option(html, "", "Tout", &self.filter);
        for (v, t) in sheet.choices {
            option(html, v, t, &self.filter)
        }
        html.push_str(r#"</select></label><div class="actions">"#);
        button(html, "filter", "Appliquer", "soft");
        button(html, "unfilter", "Réinitialiser", "link");
        html.push_str("</div></form>");
        if count == 0 {
            html.push_str(if self.tab==Tab::Review && self.plan.rows.is_empty() {r#"<p class="note">Cochez les postes dans le parc WAPT puis ouvrez « Préparer un lot ».</p>"#}else{r#"<p class="note">Aucune ligne pour cette vue. Vérifiez les filtres et la dernière lecture WAPT.</p>"#});
        } else {
            if pages > 1 {
                let _ = write!(
                    html,
                    r#"<div class="between"><p>Bilan et filtre sur toutes les pages.</p><div class="actions">"#
                );
                if self.page > 0 {
                    button(html, "previous", "Précédente", "outline")
                }
                let _ = write!(html, "<span>Page {} sur {pages}</span>", self.page + 1);
                if self.page + 1 < pages {
                    button(html, "next", "Suivante", "outline")
                }
                html.push_str("</div></div>");
            }
            html.push_str(r#"<div class="ws-scroll"><table><thead><tr>"#);
            for heading in sheet.headings {
                let _ = write!(html, r#"<th scope="col">{heading}</th>"#);
            }
            if self.preview.is_none() {
                html.push_str(r#"<th scope="col">Actions</th>"#);
            }
            html.push_str("</tr></thead><tbody>");
            for row in sheet
                .rows
                .iter()
                .skip(self.page * PAGE_SIZE)
                .take(PAGE_SIZE)
            {
                if current.is_some() && current == row.line {
                    html.push_str(r#"<tr class="pe-host-current" tabindex="-1">"#);
                } else {
                    html.push_str("<tr>");
                }
                for cell in &row.cells {
                    let _ = write!(html, "<td>{}</td>", escape(cell));
                }
                if self.preview.is_none() {
                    self.row_buttons(html, row);
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table></div>");
        }
        html.push_str("</section>");
    }
}

fn exclusions(html: &mut String, excluded: &str) {
    if !excluded.is_empty() {
        let _ = write!(
            html,
            r#"<small>Numéros exclus pour cette fiche · {}</small>"#,
            escape(excluded)
        );
    }
}
