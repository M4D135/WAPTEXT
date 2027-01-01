//! La vue n'affiche qu'une page. Les contrôles, le bilan et les sélections
//! s'appliquent à l'intégralité des lignes du filtre.
use super::*;

const PAGE_SIZE: usize = 35;
/// Fiches détaillées sous un conflit. Le bouton les ouvre toutes.
const HOLDERS: usize = 5;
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
            r#"<div class="card stack pe-work{marker}"><div class="between pe-toolbar"><div class="ws-row pe-tabs" role="group" aria-label="Préparation par lot">"#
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
            let active = tab == self.tab;
            let class = if active { "soft" } else { "link" };
            let _ = write!(
                html,
                r#"<button type="button" class="{class}" data-op="{op}" aria-pressed="{active}">{label}</button>"#
            );
        }
        let _ = write!(
            html,
            r#"</div><span class="tag">Sélection WAPT · {selected} sur {total}</span></div>"#
        );
        if observations.is_empty() || self.preview.is_some() || self.draft.is_some() {
            return html;
        }
        html.push_str(r#"<div class="ws-row pe-summary" role="status">"#);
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
            let _ = write!(html, r#"<span class="tag"><b>{value}</b> {label}</span>"#);
        }
        html.push_str("</div>");
        html
    }
    pub(super) fn host_editor(&self, html: &mut String, draft: &HostDraft, inventory: &Inventory) {
        let Ok(i) = draft.locate(inventory) else {
            html.push_str(r#"<p class="ws-alert">Identité absente ou modifiée. Rouvrez la fiche depuis Postes. Le lot est inchangé.</p>"#);
            return;
        };
        let _ = write!(
            html,
            r#"<form class="stack pe-host-draft" data-key="{i}">
            <h3>Préparer le renommage de {}</h3>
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
        html.push_str(r#"<small>Les autres fiches et la sélection restent inchangées. Vérifiez le nom dans l’annuaire avant de confirmer le renommage.</small><div class="actions">"#);
        button(html, "addHost", "Ajouter au lot", "gradient");
        let _ = write!(
            html,
            r#"<button type="button" class="link" data-host="{i}" data-view="Accueil">Retour au poste</button></div></form>"#
        );
    }

    pub(super) fn editor(&self, html: &mut String, selected: usize) {
        let cfg = self.preset.as_ref().unwrap_or(&self.plan.settings);
        html.push_str(r#"<form class="stack pe-batch-draft"><div class="ws-pair pe-fields"><section class="stack" aria-label="Choisir les postes"><label class="field"><span>Source du lot</span><select name="source">"#);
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
                html.push_str(r#"<textarea rows="4" class="mono" name="names" spellcheck="false" placeholder="PC-NORD&#10;PC-SUD"></textarea></label></section>
                <section class="stack"><h3>Rapprocher les fiches WAPT</h3>
                <small>Utilisez les noms courts Windows pour repérer les doublons et les postes introuvables.</small>
                <small>Domaine Windows non vérifié. Seuls le rapprochement, le retour vers Postes et le bilan local sont disponibles.</small></section></div>"#);
            } else {
                let _ = write!(
                    html,
                    r#"<textarea rows="4" class="mono" name="names" spellcheck="false" placeholder="PC-NORD&#10;PC-SUD;ATELIER-02"></textarea></label></section>
                <section class="stack"><div class="between"><h3>Rapprocher ou renommer</h3><span class="tag">Domaine · {}</span></div>
                <small>Un nom court ou DNS par ligne. Ajoutez la proposition après une tabulation ou un point-virgule, ou utilisez « Corriger » dans le lot.</small>
                <small>Nom Windows de 1 à 15 caractères. Lettres, chiffres et tirets acceptés. Les noms réservés, occupés et les doublons sont signalés.</small></section></div>"#,
                    escape(self.rules.domain)
                );
            }
            self.submit(html);
            return;
        }
        html.push_str(r#"</select></label>
            <label class="field"><span>Liste collée · ancien nom et proposition éventuelle</span><textarea rows="4" name="names" spellcheck="false" class="mono" placeholder="PC-NORD&#10;PC-SUD;P990001AA808001"></textarea></label>
            <small>Un nom court ou DNS connu de WAPT par ligne. Ajoutez une cible après une tabulation ou un point-virgule.</small>
            <label class="field"><span>Intervention</span><select name="mode">"#);
        option(
            html,
            "rename",
            "Renommer et vérifier le rangement",
            &cfg.mode,
        );
        option(html, "move", "Ranger uniquement par site", &cfg.mode);
        html.push_str(r#"</select></label><small>Pour le rangement seul, indiquez le site. Choisissez l’unité exacte lors du contrôle dans l’annuaire.</small></section>
            <section class="stack" aria-label="Construire les noms">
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
            <small><strong>P · 990001 · AA · 808 · 001</strong> · Laissez un code vide pour le conserver. Dans l’ordre du lot, la numérotation évite les exclusions, les noms et alias DNS connus ainsi que les cibles déjà proposées.</small></section></div>"#,
            escape(&cfg.site),
            escape(&cfg.service),
            cfg.start.max(1),
            escape(&cfg.exclude),
            if cfg.renumber { " checked" } else { "" }
        );
        self.submit(html);
    }

    fn submit(&self, html: &mut String) {
        html.push_str(r#"<div class="between pe-submit"><div class="actions">"#);
        button(html, "preview", "Vérifier le lot", "gradient");
        if !self.plan.rows.is_empty() {
            html.push_str(r#"<label class="check"><input type="checkbox" name="append" value="1" checked>Ajouter au lot actuel · décocher pour le remplacer</label>"#)
        }
        html.push_str("</div>");
        if !self.rules.domain.is_empty() {
            html.push_str("<small>Lot local, sans réservation. Vérifiez et confirmez chaque opération dans l’annuaire.</small>");
        }
        html.push_str("</div></form>");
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
        for (i, row) in preview.rows.iter().enumerate() {
            let (group, reason) = preview::Preview::classify(row);
            counts[group] += 1;
            let (key, label) = preview::CHOICES[group];
            let label = if group == 0 { "Prêt" } else { label };
            if !self.filter.is_empty() && self.filter != key {
                continue;
            }
            let name = row.label();
            let mut cells = vec![preview.line(i).to_string(), row.original.clone(), name.clone()];
            if self.rules.lab0 {
                // Même lecture du nom que le renommage d’un seul poste.
                let read = match row.intent {
                    Intent::Same | Intent::Move(_) => &row.original,
                    _ => &name,
                };
                let parts = crate::directory::structure(read);
                cells.extend([0, 2, 3].map(|n| parts.as_ref().map_or("–".into(), |p| p[n].1.clone())));
            }
            cells.extend([label.into(), reason.into()]);
            if self.search.is_empty()
                || cells
                    .iter()
                    .any(|s| s.to_uppercase().contains(&self.search))
            {
                rows.push(Printed {
                    cells,
                    host: None,
                    line: Some(i),
                    site: None,
                    review: group == 0,
                    series: None,
                });
            }
        }
        let conflicts = preview.conflicts();
        let stale = preview.stale(inventory, hosts);
        html.push_str(r#"<section class="stack pe-preview"><div class="between"><div class="ws-row"><h3>Aperçu du lot</h3><span class="tag">Lot inchangé</span></div><div class="actions">"#);
        if !stale && conflicts == 0 && counts[0] > 0 {
            let label = if preview.append {
                "Ajouter au lot"
            } else if self.plan.rows.is_empty() {
                "Générer les fiches"
            } else {
                "Remplacer le lot"
            };
            button(html, "appendPreview", &format!("{label} · {}", counts[0]), "gradient");
        }
        let gone = preview.removable().len();
        if !stale && gone > 0 {
            button(html, "dropConflicts", &format!("Retirer les lignes en conflit · {gone}"), "outline");
        }
        button(html, "setup", "Reprendre la liste", "outline");
        html.push_str(r#"</div></div><div class="ws-row pe-summary" role="status">"#);
        let plural = |n: usize, one: &'static str, many: &'static str| if n > 1 { many } else { one };
        let total = preview.rows.len();
        let _ = write!(
            html,
            r#"<span class="tag"><b>{total}</b> {}</span><span class="tag"><b>{conflicts}</b> {}</span>"#,
            plural(total, "poste", "postes"),
            plural(conflicts, "conflit", "conflits")
        );
        for (i, &(_, label)) in preview::CHOICES.iter().enumerate() {
            if counts[i] > 0 || i == 0 {
                let _ = write!(html, r#"<span class="tag">{label} · {}</span>"#, counts[i]);
            }
        }
        html.push_str("</div>");
        if stale {
            html.push_str(r#"<p class="ws-alert">Le relevé a changé depuis cet aperçu. Revenez à la liste pour la vérifier à nouveau.</p>"#);
        } else if conflicts > 0 {
            html.push_str(r#"<p class="ws-alert">Les fiches se génèrent quand il ne reste aucun conflit. Corrigez ou retirez les lignes signalées.</p>"#);
        } else if counts[0] > 0 {
            html.push_str("<small>Toutes les lignes prêtes sont reprises, même hors filtre ou sur une autre page. La sélection du parc reste inchangée.</small>");
        }
        html.push_str("</section>");
        Sheet {
            title: "Contrôle des lignes",
            headings: if self.rules.lab0 {
                &["Ligne", "Poste", "Proposition", "Type", "Site", "Service", "État", "Détail"]
            } else {
                &["Ligne", "Poste", "Proposition", "État", "Détail"]
            },
            choices: preview::CHOICES,
            info: "La recherche et les filtres servent à examiner l’aperçu.",
            rows,
        }
    }

    fn preview_buttons(
        &self,
        html: &mut String,
        preview: &preview::Preview,
        r: &Printed,
        inventory: &Inventory,
        hosts: &[Value],
    ) {
        let index = r.line.unwrap_or_default();
        html.push_str(r#"<td><div class="ws-row pe-row-actions">"#);
        if !self.rules.domain.is_empty() && preview.correctable(index, inventory) {
            let row = &preview.rows[index];
            let value = match &row.intent {
                Intent::Rename(name) => name.as_str(),
                _ => row.rejected.as_deref().unwrap_or_default(),
            };
            correction(html, value, &row.exclude, index, "Appliquer");
        }
        let _ = write!(
            html,
            r#"<button type="button" class="link" data-op="drop" data-key="{index}">Retirer</button></div></td>"#
        );
        if r.review {
            return;
        }
        // Les fiches en cause, avec ce qui aide à choisir : dernier contact et unité.
        let holders = preview.holders(index, inventory, &self.plan.rows);
        if holders.is_empty() {
            return;
        }
        let _ = write!(
            html,
            r#"</tr><tr class="pe-holders"><td></td><td colspan="{}"><ul>"#,
            if self.rules.lab0 { 8 } else { 5 }
        );
        for &i in holders.iter().take(HOLDERS) {
            let ou = field(&hosts[i], "ou");
            let _ = write!(
                html,
                r#"<li><b>{}</b> · Dernier contact {} · <span class="mono">{}</span></li>"#,
                escape(match field(&hosts[i], "name") {
                    "" => field(&hosts[i], "fqdn"),
                    name => name,
                }),
                crate::formats::wapt(field(&hosts[i], "contact")),
                if ou.is_empty() { "–".into() } else { escape(ou) }
            );
        }
        let _ = write!(
            html,
            r#"</ul><button type="button" class="soft" data-op="focus" data-key="{index}">Voir ces fiches dans Postes ({})</button></td>"#,
            holders.len()
        );
    }

    fn row_buttons(&self, html: &mut String, r: &Printed) {
        html.push_str(r#"<td><div class="ws-row pe-row-actions">"#);
        if let Some(prefix) = &r.series {
            let _ = write!(
                html,
                r#"<button type="button" class="soft" data-op="series" data-key="{}">Préparer cette série</button>"#,
                escape(prefix)
            );
        }
        let host = r.host.filter(|_| !self.rules.domain.is_empty());
        if let (Some(i), Some(code)) = (host, &r.site) {
            let _ = write!(
                html,
                r#"<button type="button" class="soft" data-host="{i}" data-view="Ou" data-site="{}">Vérifier l’OU</button>"#,
                escape(code)
            );
        }
        if let (Some(i), Some(index)) = (host, r.line) {
            let row = &self.plan.rows[index];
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
        if let Some(i) = host {
            let _ = write!(
                html,
                r#"<button type="button" class="link" data-host="{i}" data-view="Accueil">Poste</button>"#
            );
        }
        if let Some(index) = r.line {
            let row = &self.plan.rows[index];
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
                correction(html, value, &row.exclude, index, "Appliquer au lot");
            }
            let _ = write!(
                html,
                r#"<button type="button" class="link" data-op="drop" data-key="{index}">Retirer</button>"#
            );
        }
        html.push_str("</div></td>");
    }
    pub(super) fn table(
        &mut self,
        html: &mut String,
        sheet: &Sheet,
        current: Option<usize>,
        inventory: &Inventory,
        hosts: &[Value],
    ) {
        let count = sheet.rows.len();
        let pages = count.div_ceil(PAGE_SIZE).max(1);
        if let Some(index) = current {
            self.page = index / PAGE_SIZE;
        }
        self.page = self.page.min(pages - 1);
        html.push_str(r#"<section class="stack pe-sheet">"#);
        if self.preview.is_none() {
            let _ = write!(
                html,
                r#"<div class="between"><h3>{} · {count}</h3><div class="ws-row">"#,
                sheet.title
            );
            let n = sheet.indices().len();
            if n > 0 {
                button(
                    html,
                    "focus",
                    &format!("Voir dans Postes ({n})"),
                    "gradient",
                )
            }
            if count > 0 {
                button(html, "export", "Enregistrer le bilan", "outline")
            }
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
            let _ = write!(html, "</div></div><small>{}</small>", escape(sheet.info));
        }
        let _ = write!(
            html,
            r#"<form class="ws-row pe-filters" aria-label="{}"><label class="field fill"><span>Rechercher dans le tableau</span><input type="search" name="search" maxlength="80" placeholder="Poste, site, service…" value="{}"></label><label class="field"><span>Filtrer</span><select name="status">"#,
            escape(sheet.title),
            escape(&self.search)
        );
        option(html, "", "Tout", &self.filter);
        for (v, t) in sheet.choices {
            option(html, v, t, &self.filter)
        }
        html.push_str(r#"</select></label><div class="actions">"#);
        button(html, "filter", "Appliquer", "soft");
        button(html, "unfilter", "Réinitialiser", "link");
        html.push_str("</div>");
        if self.preview.is_some() {
            let _ = write!(html, "<small>{} · {count}</small>", sheet.title);
        }
        html.push_str("</form>");
        if count == 0 {
            html.push_str(if self.tab==Tab::Review && self.plan.rows.is_empty() {r#"<p class="note">Cochez les postes dans le parc WAPT puis ouvrez « Préparer un lot ».</p>"#}else{r#"<p class="note">Aucune ligne pour cette vue. Vérifiez les filtres et la dernière lecture WAPT.</p>"#});
        } else {
            if pages > 1 {
                html.push_str(r#"<div class="actions">"#);
                if self.page > 0 {
                    button(html, "previous", "Précédente", "outline")
                }
                let _ = write!(html, "<span>Page {} sur {pages}</span>", self.page + 1);
                if self.page + 1 < pages {
                    button(html, "next", "Suivante", "outline")
                }
                html.push_str("</div>");
            }
            html.push_str(r#"<div class="ws-scroll"><table><thead><tr>"#);
            for heading in sheet.headings {
                let _ = write!(html, r#"<th scope="col">{heading}</th>"#);
            }
            html.push_str(r#"<th scope="col">Actions</th>"#);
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
                    // L’export garde son tiret long.
                    let shown = if cell == "—" { "–" } else { cell };
                    let _ = write!(html, "<td>{}</td>", escape(shown));
                }
                if let Some(preview) = &self.preview {
                    self.preview_buttons(html, preview, row, inventory, hosts);
                } else {
                    self.row_buttons(html, row);
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table></div>");
        }
        html.push_str("</section>");
    }
}

fn correction(html: &mut String, value: &str, excluded: &str, index: usize, label: &str) {
    let _ = write!(
        html,
        r#"<details><summary>Corriger</summary><form class="stack"><label class="field"><span>Nom proposé</span><input name="target" maxlength="15" value="{}"></label>"#,
        escape(value)
    );
    exclusions(html, excluded);
    let _ = write!(
        html,
        r#"<button type="button" class="outline" data-op="correct" data-key="{index}">{label}</button></form></details>"#
    );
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
