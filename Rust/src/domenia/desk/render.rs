mod cadence;
mod durations;
use super::*;
mod accounts;
pub(super) fn button(s: &mut String, op: &str, key: usize, label: &str) {
    let _ = write!(
        s,
        r#"<button class="outline" data-op="{op}" data-key="{key}">{}</button>"#,
        e(label)
    );
}
fn empty(s: &mut String, what: &str) {
    let _ = write!(s, r#"<p class="note">{}</p>"#, e(what));
}
impl Desk {
    pub(super) fn verified_copy_row(&self, row: &Value) -> bool {
        self.copy_contains(row) && accounts::unique(&self.doc["snapshots"][0], row).is_some()
    }
    pub(in crate::domenia) fn panel(&self, s: &mut String, index: &Index, branch: Option<&str>) {
        let d = &self.doc;
        s.push_str(r#"<section class="card stack ad-desk"><div class="between"><h2>Espace local</h2><small>Profil Windows · Données protégées hors du pack portable</small></div><div class="actions">"#);
        for (f, op, label) in [
            ("index", "deskIndex", "Hors connexion"),
            ("audit", "deskAudit", "Écarts"),
            ("assign", "deskAssignments", "Affectations"),
            ("campaign", "deskCampaign", "Collecte"),
            ("ticket", "deskTicket", "Assistance"),
            ("procedures", "deskProcedures", "Procédures"),
            ("library", "deskLibrary", "Filtres LDAP"),
            ("supervision", "deskSupervision", "Supervision AD"),
            ("probes", "deskProbes", "Sondes"),
            ("migration", "deskMigration", "Migration hors ligne"),
            ("settings", "deskSettings", "Entretien"),
        ] {
            let class = if f == self.family {
                "gradient"
            } else {
                "outline"
            };
            let _ = write!(
                s,
                r#"<button class="{class}" data-op="{op}" aria-pressed="{}">{label}</button>"#,
                f == self.family
            );
        }
        let _ = write!(s, r#"</div><div class="ad-section-{} stack">"#, self.family);
        if self.family == "home" && !d["base"].is_null() {
            let _ = write!(
                s,
                r#"<div class="ad-default actions"><button data-op="deskApplyBase" class="soft">Reprendre mon unité</button><code>{}</code></div>"#,
                e(field(&d["base"]["request"], "base"))
            );
        }
        if d["base"]["auto"] == true {
            s.push_str(r#"<small class="ad-default">Ouverture automatique après vérification de l’identité. Mémorisez de nouveau l’unité en mode manuel pour la désactiver.</small>"#)
        }
        if !self.notice.is_empty() {
            empty(s, &self.notice)
        }
        if let Some((op, plan)) = &self.pending {
            let class = if matches!(
                *op,
                "deskBackupRestoreApply"
                    | "deskBackupTrimApply"
                    | "deskCensusStopApply"
                    | "deskCensusClearApply"
                    | "deskPurgeApply"
                    | "deskCampaignRemoveApply"
                    | "deskWidgetDeleteApply"
                    | "deskProbeDeleteApply"
            ) {
                "danger"
            } else {
                "gradient"
            };
            let _ = write!(
                s,
                r#"<div class="stack ws-alert"><h3>Vérifiez les changements locaux</h3><pre>{}</pre>"#,
                e(field(plan, "preview"))
            );
            let choices = list(plan, "conflicts");
            if *op == "deskImportApply" && !choices.is_empty() {
                s.push_str(r#"<form class="stack"><div class="ws-scroll"><table><thead><tr><th>Poste</th><th>Affectation à conserver</th></tr></thead><tbody>"#);
                for (n, item) in choices.iter().enumerate() {
                    let current = &item["old"];
                    let user = &current["user"];
                    let incoming = &item["incoming"];
                    let _ = write!(
                        s,
                        r#"<tr><td>{}<br><small>{}</small></td><td><select name="choice{n}" aria-label="Affectation de {}"><option value="keep">Conserver · {} · {}</option><option value="replace">Remplacer par · {} · {}</option></select></td></tr>"#,
                        e(field(&current["pc"], "name")),
                        e(field(&current["pc"], "dn")),
                        e(field(&current["pc"], "name")),
                        e(field(user, "account")),
                        e(field(user, "id")),
                        e(field(incoming, "account")),
                        e(field(incoming, "id"))
                    );
                }
                s.push_str("</tbody></table></div>");
            }
            let confirm = if matches!(*op, "deskLinksSave" | "deskCensusExportSave") {
                "Choisir où enregistrer le fichier privé"
            } else {
                "Confirmer les changements"
            };
            let _ = write!(
                s,
                r#"<div class="actions"><button type="button" class="outline" data-op="deskCancel">Annuler</button><button class="{class}" data-op="{op}">{confirm}</button></div>"#
            );
            if *op == "deskImportApply" && !choices.is_empty() {
                s.push_str("</form>")
            }
            s.push_str("</div>");
        } else {
            match self.family {
                "home" => empty(s, "Pour conserver des objets ou préparer une collecte, lancez une recherche dans l’explorateur. Depuis une fiche détaillée, épinglez un constat au dossier d’assistance. Retrouvez ici vos données locales sans contacter le serveur."),
                "ticket" => ticket(s, d),
                "procedures" => procedures(s, d),
                "migration" => migration::render(s, d),
                "settings" => settings(s, d, self.backups.as_deref()),
                "assign" => assignments(s, d, index,&self.candidates),
                "library" => templates(s, d, self.exported.as_deref(), self.source.is_some()),
                "supervision" => supervision::render_supervision(
                    s,
                    d,
                    branch.unwrap_or(""),
                    branch.is_some(),
                ),
                "probes" => supervision::render_probes(s, d, index.hosts.len()),
                "campaign" => campaign(s, d,self.page),
                "audit" => audit::render(s,d,&self.audit),
                _ => {
                    let preferred = self.census_scope(d);
                    match &preferred {
                        Ok(Some(unit)) => census::render(s, d, Some(&unit.dn)),
                        Ok(None) => census::render(s, d, branch),
                        Err(reason) => {
                            empty(s, reason);
                            if d["census"].is_object() {
                                census::render(s, d, None);
                            }
                        }
                    }
                    self.index(s, index);
                }
            }
        }
        s.push_str("</div></section>")
    }
    fn index(&self, s: &mut String, index: &Index) {
        self.copy_scope_panel(s);
        let copies = list(&self.doc, "snapshots");
        if copies.is_empty() {
            empty(s,"Dans l’explorateur, lancez une recherche et choisissez « Conserver hors connexion ». Seuls les résultats visibles sont copiés.");
            return;
        }
        let snap = &copies[0];
        let rows = list(snap, "rows");
        let stale = if list(snap, "units").is_empty() {
            let at = now();
            let ttl = limit(&self.doc["policy"], "hours", 24).clamp(1, 720) as i64 * 3600;
            snap["at"]
                .as_i64()
                .is_none_or(|t| t > at || at.saturating_sub(t) >= ttl)
        } else {
            !census::reconcile::due(&self.doc).is_empty()
        };
        let _ = write!(
            s,
            "<h3>{} objets · Copie du {}</h3><small>Source · {} · Lecture {} · {}</small>",
            rows.len(),
            date(&snap["at"]),
            e(field(snap, "base")),
            e(field(snap, "when")),
            if stale {
                "Copie à actualiser"
            } else {
                "Copie locale"
            }
        );
        if snap["partial"] == true {
            empty(s,"Lecture partielle. L’absence d’un objet dans cette copie ne prouve aucune suppression.")
        }
        if copies.len() > 1 {
            s.push_str("<details><summary>Versions précédentes</summary><div class=\"actions\">");
            for (i, p) in copies.iter().enumerate().skip(1) {
                button(
                    s,
                    "deskRestore",
                    i,
                    &format!(
                        "Rétablir · {} · {} objets",
                        date(&p["at"]),
                        list(p, "rows").len()
                    ),
                )
            }
            s.push_str("</div></details>")
        }
        let needle = fold(&self.text);
        let mut filtered: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.copy_contains(row))
            .filter(|(_, r)| {
                needle.is_empty()
                    || ["name", "id", "account", "dn", "dns"]
                        .iter()
                        .any(|k| fold(field(r, k)).contains(&needle))
            })
            .collect();
        let _ = write!(
            s,
            r#"<form class="actions"><input type="search" aria-label="Rechercher dans la copie" name="term" maxlength="128" placeholder="Nom, identifiant, unité ou GUID" value="{}">"#,
            e(&self.text)
        );
        accounts::filter(s, rows, &mut filtered, &self.alerts);
        let _ = write!(
            s,
            r#"<button class="soft" data-op="deskFilter">Filtrer</button><small>{} résultats</small></form>"#,
            filtered.len()
        );
        if !self.text.is_empty() || !self.alerts.is_empty() {
            button(s, "deskIndex", 0, "Effacer les filtres")
        }
        if let Some((i, r)) = self.detail.and_then(|i| {
            rows.get(i)
                .filter(|row| self.copy_contains(row))
                .map(|row| (i, row))
        }) {
            let _ = write!(
                s,
                r#"<div class="card stack"><h3>{}</h3><code>{}</code><code>{}</code><small>Lectures conservées de cette identité</small>"#,
                e(field(r, "name")),
                e(field(r, "dn")),
                e(field(r, "id"))
            );
            for c in copies {
                if let Some(x) = accounts::unique(c, r) {
                    let _ = write!(
                        s,
                        "<p>{} · {} · {} · {}{}</p>",
                        accounts::observed(c, x),
                        e(field(x, "account")),
                        e(field(x, "dn")),
                        status(x),
                        accounts::signals(x)
                    );
                }
            }
            if self.verified_copy_row(r) {
                accounts::detail(s, r);
                button(s, "deskLive", i, "Relire dans l’annuaire");
            } else {
                empty(
                    s,
                    "GUID absent, invalide ou répété. Vérifiez l’identité dans l’explorateur.",
                );
            }
            s.push_str("</div>")
        }
        s.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Objet</th><th>Compte</th><th>État au relevé</th><th>Postes WAPT actuels</th></tr></thead><tbody>"#);
        for (i, row) in filtered.iter().skip(self.page * SIZE).take(SIZE) {
            let kind = field(row, "kind");
            let _ = write!(
                s,
                "<tr{}><td>",
                crate::studio::target(&json!({
                    "on": if kind == "group" { "group" } else { "account" }, "type": kind,
                    "name": field(row, "name"), "login": field(row, "account"), "dn": field(row, "dn"),
                    "copy": i.to_string(),
                }))
            );
            button(s, "deskItem", *i, field(row, "name"));
            let _ = write!(
                s,
                "</td><td>{}</td><td>{}{}</td><td>{}</td></tr>",
                e(field(row, "account")),
                status(row),
                accounts::signals(row),
                e(&index.link(row).status(field(row, "kind")))
            );
        }
        s.push_str("</tbody></table></div><div class=\"actions\">");
        if self.page > 0 {
            button(s, "deskPage", self.page - 1, "Précédent")
        }
        if filtered.len() > (self.page + 1) * SIZE {
            button(s, "deskPage", self.page + 1, "Suivant")
        }
        s.push_str("</div>")
    }
}
fn status(row: &Value) -> &'static str {
    if row["locked"] == true {
        "Verrouillé"
    } else if row["enabled"] == false {
        "Désactivé"
    } else if row["pwdExpired"] == true {
        "Mot de passe expiré"
    } else if row["enabled"] == true {
        "Activé"
    } else {
        "—"
    }
}
fn templates(s: &mut String, d: &Value, exported: Option<&str>, following: bool) {
    if following {
        s.push_str(r#"<div class="ad-share ad-bundle actions"><strong>Fichier suivi pendant cette session</strong><button class="soft" data-op="deskBundleCheck">Comparer à nouveau</button><button class="outline" data-op="deskBundleStop">Arrêter le suivi</button></div>"#);
    }
    s.push_str(r#"<h3>Bibliothèque de filtres</h3><p>Copiez une expression depuis un modèle ou collez celle d’un collègue. Le titre regroupe ses versions. Le filtre reste soumis aux contrôles de la console et n’inclut aucun résultat. Les 40 dernières versions sont conservées.</p><form class="stack"><label class="field">Titre<input name="title" maxlength="64" required></label><label class="field">Expression LDAP<textarea name="ldap" rows="3" maxlength="1024" required></textarea></label><button class="soft" data-op="deskTemplate">Vérifier et comparer</button></form><div class="actions"><button class="outline" data-op="deskSupervision">Superviser avec ces filtres</button></div>"#);
    s.push_str(r#"<details class="ad-share"><summary>Importer un filtre partagé</summary><form class="stack"><label class="field">Document de partage<textarea name="share" rows="4" maxlength="4096" required></textarea></label><button class="soft" data-op="deskShareImport">Comparer avant import</button></form></details>"#);
    s.push_str(r#"<details class="ad-share ad-bundle"><summary>Partager la bibliothèque et les réglages</summary><p>Versions actives des filtres, vues nommées et cadence de collecte. Les résultats, unités, comptes connectés, affectations et reçus restent locaux. Vérifiez les valeurs des filtres avant de transmettre le fichier.</p><div class="actions"><button class="outline" data-op="deskBundleExport">Vérifier le contenu à exporter</button><button class="soft" data-op="deskBundleImport">Comparer un fichier JSON</button></div><p>Suivre un fichier vérifie ses mises à jour à chaque ouverture de cet onglet, pour cette session seulement. Choisissez un fichier de confiance. Vous confirmez chaque import. La source reste en lecture seule.</p><button class="outline" data-op="deskBundleFollow">Suivre un fichier partagé…</button></details>"#);
    if let Some(text) = exported {
        if text.contains("\"waptext-ad-library\"") {
            s.push_str(r#"<button class="soft ad-bundle ad-share" data-op="deskBundleSave">Enregistrer le fichier JSON vérifié</button>"#)
        }
        let _ = write!(
            s,
            r#"<label class="field ad-share">Document à copier<textarea readonly rows="4">{}</textarea><small>Vérifiez le titre et les valeurs du filtre avant transmission. Ils peuvent identifier des personnes ou des sites.</small></label>"#,
            e(text)
        );
    }
    let mut names = BTreeSet::new();
    for (i, item) in list(d, "templates").iter().enumerate() {
        let current = names.insert(field(item, "name"));
        let _ = write!(
            s,
            r#"<details><summary>{} · v{} · {} {}</summary><textarea readonly rows="2" aria-label="Expression à partager">{}</textarea><div class="actions">"#,
            e(field(item, "name")),
            item["v"].as_u64().unwrap_or_default(),
            date(&item["at"]),
            if current { "· Actif" } else { "" },
            e(field(item, "ldap"))
        );
        button(s, "deskUse", i, "Préparer dans l’explorateur");
        button(s, "deskShareExport", i, "Préparer le partage");
        if !current {
            button(s, "deskTemplateRestore", i, "Comparer pour restaurer")
        }
        s.push_str("</div></details>")
    }
}
fn ticket(s: &mut String, d: &Value) {
    s.push_str(r#"<h3>Dossier d’assistance</h3><p>Depuis la fiche détaillée, épinglez un constat avant l’intervention, puis un second après relecture. Le dossier compare les états sur le même identifiant et intègre les suivis de procédures enregistrés. Relisez le contenu avant de le transmettre.</p><form class="stack"><select aria-label="Étape" name="phase"><option value="diagnostic">Diagnostic</option><option value="intervention">Intervention</option><option value="controle">Contrôle</option></select><label class="field">Note sans mot de passe ni donnée confidentielle<textarea name="note" rows="3" required maxlength="800"></textarea></label><button class="soft" data-op="deskNote">Ajouter au dossier</button></form>"#);
    let _ = write!(
        s,
        r#"<label class="field">Compte rendu à copier · {} / 50 entrées<textarea readonly rows="11">{}</textarea></label><small>Pour ouvrir un nouveau dossier, copiez le compte rendu puis effacez le dossier dans Entretien.</small>"#,
        list(d, "ticket").len(),
        e(&support::report(d))
    );
}
fn constat_card(s: &mut String, heading: &str, c: &Value, hint: &str) {
    let _ = write!(s, r#"<div class="inset stack"><h4>{heading}</h4>"#);
    if c.is_null() {
        empty(s, hint);
        s.push_str("</div>");
        return;
    }
    let _ = write!(
        s,
        r#"<small>{}</small><p><strong>{}</strong> · {}</p><code class="mono">{}</code><dl class="ws-grid"><div><dt>Actif</dt><dd>{}</dd></div><div><dt>Verrouillé</dt><dd>{}</dd></div><div><dt>Groupes directs</dt><dd>{}</dd></div><div><dt>Postes WAPT</dt><dd>{}</dd></div></dl>"#,
        date(&c["at"]),
        e(field(c, "name")),
        e(field(c, "account")),
        e(field(c, "dn")),
        e(&support::value_label(&c["enabled"])),
        e(&support::value_label(&c["locked"])),
        e(&support::value_label(&c["groups"])),
        e(&support::value_label(&c["observations"]))
    );
    if !field(c, "primaryGroup").is_empty() {
        let _ = write!(
            s,
            r#"<small>Groupe principal · {}</small>"#,
            e(field(c, "primaryGroup"))
        );
    }
    let assigned = support::strings_joined(&c["assignments"]);
    if assigned != "aucune" {
        let _ = write!(
            s,
            r#"<small>Affectations déclarées · {}</small>"#,
            e(&assigned)
        );
    }
    if c["partial"] == true {
        empty(
            s,
            "Liste de groupes partielle ou indisponible lors de cette lecture.",
        );
    }
    s.push_str("</div>");
}
impl Desk {
    pub(in crate::domenia) fn procedure_actions(&self, out: &mut String, row: &Value) {
        out.push_str(r#"<div class="ad-section-procedures ad-copy">"#);
        if let Some(i) = support::active_run_index(&self.doc) {
            let run = &self.doc["runs"][i];
            let _ = write!(
                out,
                "<small>{} · {}</small>",
                e(&support::run_label(run)),
                e(field(run, "status"))
            );
            let before = &run["before"];
            let matches = before.is_null() || support::same_object(before, row);
            let open = run["status"] == "En cours" && matches;
            let disabled_before = if open && run["after"].is_null() {
                ""
            } else {
                " disabled"
            };
            let disabled_after = if open && !before.is_null() {
                ""
            } else {
                " disabled"
            };
            let _ = write!(
                out,
                r#"<button class="outline" data-op="deskProcedureBefore"{disabled_before}>Constat avant (procédure)</button><button class="outline" data-op="deskProcedureAfter"{disabled_after}>Constat après (procédure)</button>"#
            );
            if !matches {
                out.push_str("<small>Ce suivi concerne une autre identité.</small>");
            }
        }
        out.push_str(r#"<button class="link" data-op="deskProcedures">Choisir un suivi de procédure</button></div>"#);
    }
}
fn procedures(s: &mut String, d: &Value) {
    s.push_str(r#"<h3>Procédures guidées de support</h3><p>Cochez les étapes après vérification. Elles n’exécutent aucune commande. Dans l’explorateur AD, relevez les constats avant et après sur la même identité (GUID). Ce profil conserve 20 versions, tous modèles confondus, et jusqu’à 10 suivis. Seuls les suivis clôturés peuvent être remplacés sur confirmation.</p>"#);
    let runs = list(d, "runs");
    let active = support::active_run_index(d);
    if runs.is_empty() {
        empty(
            s,
            "Aucun suivi actif. Démarrez une procédure prête à l’emploi ou un modèle personnalisé ci-dessous.",
        );
    } else {
        let _ = write!(
            s,
            r#"<div class="between"><h4>Suivis enregistrés · {} / 10</h4><small>Sélectionnez un dossier pour le consulter ou y rattacher un constat avant/après.</small></div><div class="actions">"#,
            runs.len()
        );
        for (ri, run) in runs.iter().enumerate() {
            let steps = list(run, "steps");
            let done = steps.iter().filter(|x| x["done"] == true).count();
            let selected = active == Some(ri);
            let class = if selected { "soft" } else { "outline" };
            let _ = write!(
                s,
                r#"<button class="{class}" data-op="deskProcedureFocus" data-key="{ri}" aria-pressed="{selected}">{} · {} · {done}/{}</button>"#,
                e(&support::run_label(run)),
                e(field(run, "status")),
                steps.len()
            );
        }
        s.push_str("</div>");
    }
    if let Some(active_idx) = active {
        let run = &runs[active_idx];
        let steps = list(run, "steps");
        let done = steps.iter().filter(|x| x["done"] == true).count();
        let finished = run["status"] == "Terminée";
        let version = match run["v"].as_u64().unwrap_or_default() {
            0 => String::from("Modèle inclus"),
            v => format!("v{v}"),
        };
        let _ = write!(
            s,
            r#"<div class="card stack ad-procedure-run"><div class="between"><div><h4>{} · {version}</h4>"#,
            e(field(run, "template"))
        );
        if !field(run, "subject").is_empty() {
            let _ = write!(s, "<p>Référence · {}</p>", e(field(run, "subject")));
        }
        let _ = write!(s, r#"<small>Début · {}"#, date(&run["at"]));
        if run["finishedAt"].is_i64() {
            let _ = write!(s, " · Fin · {}", date(&run["finishedAt"]));
        }
        let _ = write!(
            s,
            r#"</small></div><span class="tag{}">{} · {done}/{} étapes</span></div><progress max="{}" value="{done}" aria-label="Progression de la procédure"></progress>"#,
            if finished { " ok" } else { " blue" },
            e(field(run, "status")),
            steps.len(),
            steps.len().max(1)
        );
        if !field(run, "goal").is_empty() {
            let _ = write!(s, "<p>{}</p>", e(field(run, "goal")));
        }
        s.push_str(r#"<div class="ws-pair ad-diff-grid">"#);
        constat_card(
            s,
            "Constat avant",
            &run["before"],
            "Ouvrez une fiche détaillée dans l’explorateur AD puis cliquez sur « Constat avant (procédure) ».",
        );
        constat_card(
            s,
            "Constat après",
            &run["after"],
            "Après intervention, relisez la même fiche dans l’explorateur AD puis cliquez sur « Constat après (procédure) ».",
        );
        s.push_str("</div>");
        if let Some(diff) = support::constat_diff(&run["before"], &run["after"]) {
            s.push_str(r#"<div class="inset stack"><h4>Comparaison avant → après</h4>"#);
            if diff.state_changes.is_empty()
                && diff.groups_added.is_empty()
                && diff.groups_removed.is_empty()
            {
                if !diff.partial {
                    empty(
                        s,
                        "Aucun écart constaté sur les champs suivis entre les deux lectures.",
                    );
                }
            } else {
                s.push_str("<ul>");
                for change in &diff.state_changes {
                    let _ = write!(s, "<li>{}</li>", e(change));
                }
                for added in &diff.groups_added {
                    let _ = write!(
                        s,
                        r#"<li class="ad-diff-added">Groupe ajouté · <span class="mono">{}</span></li>"#,
                        e(added)
                    );
                }
                for removed in &diff.groups_removed {
                    let _ = write!(
                        s,
                        r#"<li class="ad-diff-removed">Groupe retiré · <span class="mono">{}</span></li>"#,
                        e(removed)
                    );
                }
                s.push_str("</ul>");
            }
            if diff.partial {
                empty(
                    s,
                    "Liste de groupes partielle. Les appartenances directes ne sont pas comparées.",
                );
            }
            s.push_str("</div>");
        }
        s.push_str(r#"<div class="stack"><h4>Étapes du suivi</h4>"#);
        for (si, step) in steps.iter().enumerate() {
            let is_done = step["done"] == true;
            let disabled = if finished { " disabled" } else { "" };
            let _ = write!(
                s,
                r#"<div class="between ad-step-row{}"><div class="actions"><button class="{}" data-op="deskProcedureStep" data-key="{}" aria-pressed="{is_done}"{disabled}>{}</button><span class="tag">{}</span><span>{}</span></div>"#,
                if is_done { " ad-step-done" } else { "" },
                if is_done { "soft" } else { "outline" },
                active_idx * 16 + si,
                if is_done { "Fait" } else { "À faire" },
                e(field(step, "phase")),
                e(field(step, "title"))
            );
            if is_done && step["at"].is_i64() {
                let _ = write!(s, "<small>{}</small>", date(&step["at"]));
            }
            s.push_str("</div>");
        }
        s.push_str("</div>");
        if !finished {
            let can_finish = done == steps.len() && !steps.is_empty();
            let disabled = if can_finish { "" } else { " disabled" };
            let _ = write!(
                s,
                r#"<div class="actions"><button class="gradient" data-op="deskProcedureFinish" data-key="{active_idx}"{disabled}>Clôturer le suivi</button>"#
            );
            if !can_finish {
                s.push_str(
                    "<small>Cochez toutes les étapes après vérification avant de clôturer.</small>",
                );
            }
            s.push_str("</div>");
            let _ = write!(
                s,
                r#"<form class="stack"><div class="actions"><select aria-label="Phase de la note" name="phase"><option value="diagnostic">Diagnostic</option><option value="intervention">Intervention</option><option value="controle">Contrôle</option></select></div><label class="field">Note du suivi (sans mot de passe ni donnée confidentielle)<textarea name="note" rows="2" required maxlength="800"></textarea></label><button class="soft" data-op="deskProcedureNote" data-key="{active_idx}">Ajouter une note au suivi</button></form>"#
            );
        }
        let notes = list(run, "notes");
        if !notes.is_empty() {
            let _ = write!(
                s,
                "<details open><summary>Notes du suivi · {} / 20</summary><ul>",
                notes.len()
            );
            for n in notes {
                let _ = write!(
                    s,
                    "<li><small>{} · {}</small> · {}</li>",
                    date(&n["at"]),
                    e(field(n, "phase")),
                    e(field(n, "note"))
                );
            }
            s.push_str("</ul></details>");
        }
        let _ = write!(
            s,
            r#"<label class="field">Compte rendu du suivi sélectionné<textarea readonly rows="12">{}</textarea></label><small>Ce suivi est également inclus dans le compte rendu global d’Assistance. Utilisez Entretien pour purger les modèles ou les suivis séparément.</small></div>"#,
            e(&support::run_report(run))
        );
    }
    let presets_open = if runs.is_empty() { " open" } else { "" };
    let _ = write!(
        s,
        r#"<details class="ad-procedure-presets"{presets_open}><summary>Procédures prêtes à l’emploi · {} modèles</summary><div class="stack">"#,
        support::PRESETS.len()
    );
    for (pi, preset) in support::PRESETS.iter().enumerate() {
        let _ = write!(
            s,
            r#"<div class="inset stack"><h4>{}</h4><p>{}</p><ol>"#,
            e(preset.name),
            e(preset.goal)
        );
        for (phase, title) in preset.steps {
            let _ = write!(s, "<li><strong>{}</strong> · {}</li>", e(phase), e(title));
        }
        let _ = write!(
            s,
            r#"</ol><form class="actions"><input type="hidden" name="preset" value="{pi}"><label class="field grow"><span>Référence du dossier · facultatif</span><input name="subject" maxlength="64" placeholder="Ex. Ticket 2026-042"></label><button class="soft" data-op="deskProcedureUse">Démarrer ce suivi</button></form></div>"#
        );
    }
    s.push_str("</div></details>");
    s.push_str(r#"<details class="ad-procedure-editor"><summary>Créer ou réviser un modèle réutilisable</summary><form class="stack"><label class="field"><span>Titre du modèle</span><input name="title" maxlength="64" required placeholder="Ex. Vérification d’accès applicatif"></label><label class="field"><span>Objectif · facultatif</span><input name="goal" maxlength="160" placeholder="Finalité et résultat vérifiable"></label><label class="field"><span>Étapes · phase;titre, une par ligne (12 maximum)</span><textarea name="steps" rows="5" maxlength="4000" required placeholder="diagnostic;Relire la fiche et épingler le constat avant&#10;intervention;Appliquer la correction validée&#10;controle;Relire la fiche et comparer avant/après"></textarea></label><small>Phases admises · diagnostic, intervention, controle. Texte uniquement, aucune commande ni secret.</small><button class="soft" data-op="deskProcedureTemplate">Vérifier et comparer le modèle</button></form></details>"#);
    let templates = list(d, "procedures");
    if !templates.is_empty() {
        let _ = write!(
            s,
            "<h4>Modèles personnalisés · {} / 20 versions</h4>",
            templates.len()
        );
        let mut names = BTreeSet::new();
        for (i, item) in templates.iter().enumerate() {
            let current = names.insert(field(item, "name"));
            let _ = write!(
                s,
                r#"<details><summary>{} · v{} · {} · {} étapes{}</summary>"#,
                e(field(item, "name")),
                item["v"].as_u64().unwrap_or_default(),
                date(&item["at"]),
                list(item, "steps").len(),
                if current { " · Actif" } else { "" }
            );
            if !field(item, "goal").is_empty() {
                let _ = write!(s, "<p>{}</p>", e(field(item, "goal")));
            }
            s.push_str("<ol>");
            for step in list(item, "steps") {
                let _ = write!(
                    s,
                    "<li><strong>{}</strong> · {}</li>",
                    e(field(step, "phase")),
                    e(field(step, "title"))
                );
            }
            let _ = write!(
                s,
                r#"</ol><form class="actions"><label class="field grow"><span>Référence du dossier · facultatif</span><input name="subject" maxlength="64" placeholder="Ex. Ticket 2026-042"></label><button class="soft" data-op="deskProcedureUse" data-key="{i}">Démarrer un suivi</button></form>"#
            );
            if !current {
                s.push_str(r#"<div class="actions">"#);
                button(s, "deskProcedureRestore", i, "Comparer pour restaurer");
                s.push_str("</div>");
            }
            s.push_str("</details>");
        }
    }
}
fn assignments(s: &mut String, d: &Value, index: &Index, search: &candidates::Search) {
    s.push_str(r#"<h3>Affectations déclarées</h3><p>Conservez les utilisateurs et postes concernés dans les copies hors connexion. Indiquez leur nom exact, compte ou GUID. Les observations WAPT restent distinctes de votre déclaration.</p>
 <form class="actions"><label class="field">Utilisateur<input name="person" required maxlength="128"></label><label class="field">Ordinateur<input name="pc" required maxlength="128"></label><button data-op="deskAssign" class="soft">Préparer le lien</button></form>
 <details><summary>Importer plusieurs affectations</summary><form class="stack"><label class="field">Une ligne par poste · utilisateur;poste<textarea name="pairs" rows="5" maxlength="16000"></textarea></label><label class="field">Si le poste est déjà affecté<select name="conflicts"><option value="review">Décider poste par poste</option><option value="keep">Garder ma déclaration</option><option value="replace">Proposer le remplacement</option></select></label><button class="soft" data-op="deskImport">Contrôler les lignes</button></form></details>"#);
    s.push_str(r#"<details><summary>Fusionner les affectations entre consoles</summary><p>Le fichier privé contient les GUID des liens actifs. Les deux fiches doivent déjà exister dans vos copies. Les absences ne retirent aucun lien. Vérifiez les conflits avant de confirmer.</p><div class="actions"><button class="soft" data-op="deskLinksOpen">Comparer un fichier JSON</button>"#);
    if !list(&d["links"][0], "rows").is_empty() {
        s.push_str(r#"<button class="outline" data-op="deskLinksExport">Préparer le fichier privé</button>"#);
    }
    s.push_str("</div></details>");
    candidates::render(s, d, index, search);
    let links = list(d, "links");
    if links.len() > 1 {
        s.push_str(
            "<details><summary>Historique des affectations</summary><div class=\"actions\">",
        );
        for (i, v) in links.iter().enumerate().skip(1) {
            button(
                s,
                "deskUndo",
                i,
                &format!(
                    "Rétablir · {} · {} postes",
                    date(&v["at"]),
                    list(v, "rows").len()
                ),
            )
        }
        s.push_str("</div></details>")
    }
    let entries = list(&d["links"][0], "rows");
    if entries.is_empty() {
        return;
    }
    s.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Poste</th><th>Utilisateur déclaré</th><th>Observations WAPT</th><th>Affectation</th></tr></thead><tbody>"#);
    for (n, v) in entries.iter().enumerate() {
        let _ = write!(
            s,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>",
            e(field(&v["pc"], "name")),
            e(field(&v["user"], "account")),
            e(&support::observation(v, index))
        );
        button(s, "deskUnassign", n, "Retirer");
        s.push_str("</td></tr>");
    }
    s.push_str("</tbody></table></div>")
}
fn campaign(s: &mut String, d: &Value, page: usize) {
    let c = &d["campaign"];
    let rows = list(c, "rows");
    if rows.is_empty() {
        empty(s,"Dans l’explorateur, sélectionnez une unité et lancez la recherche. Choisissez « Préparer une collecte » sous les résultats.");
        return;
    }
    campaign::queue::names(s, c);
    let results = list(c, "results");
    let left = remaining(c);
    let failed = results.iter().filter(|r| campaign::retry(r)).count();
    let policy = &d["policy"];
    let at = now();
    let stale = results
        .iter()
        .zip(rows)
        .filter(|(result, row)| {
            campaign::stale(result, at, campaign::cadence::ttl_for(policy, row))
        })
        .count();
    let _=write!(s,"<p>Périmètre · {} · {}–{} h UTC · {stale} à actualiser. La validité dépend du type de cible. Les informations WAPT proviennent de l’inventaire chargé.</p>",if field(c,"base").is_empty(){"Racine du profil".into()}else{e(field(c,"base"))},limit(policy,"start",0),limit(policy,"end",24));
    let _ = write!(
        s,
        r#"<h3>Collecte · {} / {} objets</h3><progress max="{}" value="{}"></progress><p>Lecture individuelle de l’identité et rapprochement avec l’inventaire WAPT chargé. Une lecture simultanée. Une interruption conserve les lots enregistrés. {} à vérifier.</p><div class="actions">"#,
        results.len(),
        rows.len(),
        rows.len(),
        results.len(),
        failed
    );
    if left > 0 {
        button(
            s,
            "deskCollect",
            0,
            &format!(
                "Lire les {} suivants",
                left.min(limit(&d["policy"], "batch", 5) as usize)
            ),
        )
    }
    if left > 0 {
        button(
            s,
            "deskSkip",
            0,
            &format!("Différer · {}", field(&rows[results.len()], "name")),
        )
    }
    if stale > 0 {
        button(s, "deskRefreshStale", 0, "Relire les résultats périmés")
    }
    if failed > 0 {
        button(s, "deskRetry", 0, "Relire les réponses incomplètes")
    }
    s.push_str(r#"</div><div class="ws-scroll"><table><thead><tr><th>Cible</th><th>État</th><th>Postes WAPT</th><th>Lecture</th><th>Durée</th></tr></thead><tbody>"#);
    let pages = rows.len().div_ceil(SIZE);
    let page = page.min(pages - 1);
    for (i, r) in rows.iter().enumerate().skip(page * SIZE).take(SIZE) {
        let ttl = campaign::cadence::ttl_for(policy, r);
        let _ = write!(
            s,
            "<tr><td>{}<br><small>Validité · {} min</small></td>",
            e(field(r, "name")),
            ttl / 60
        );
        if let Some(v) = results.get(i) {
            let state = if v["failedAt"].is_number() {
                "Relecture incomplète · ancien relevé conservé"
            } else if v["skipped"] == true {
                "Différé"
            } else if v["ok"] != true {
                "À vérifier"
            } else if v["moved"] == true {
                "Chemin modifié"
            } else if v["changed"] == true {
                "Écart"
            } else {
                "Identique"
            };
            let links = if v["uncertain"] == true {
                "Ambigu".into()
            } else {
                v["links"]
                    .as_u64()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "—".into())
            };
            let _ = write!(
                s,
                "<td>{state}</td><td>{links}</td><td>{}{}",
                date(&v["at"]),
                if campaign::stale(v, at, ttl) {
                    " · à relire"
                } else {
                    ""
                }
            );
            campaign::details(s, r, v, list(d, "measurements"));
            let _ = write!(
                s,
                "</td><td>{}</td>",
                v["ms"]
                    .as_u64()
                    .map(|ms| format!("{ms} ms"))
                    .unwrap_or_else(|| "—".into())
            );
        } else {
            s.push_str(r#"<td colspan="4">En attente</td>"#)
        }
        s.push_str("</tr>")
    }
    s.push_str("</tbody></table></div>");
    if pages > 1 {
        s.push_str(r#"<div class="actions">"#);
        if page > 0 {
            button(s, "deskCampaignPage", page - 1, "Précédent")
        }
        let _ = write!(s, "<small>Page {} sur {pages}</small>", page + 1);
        if page + 1 < pages {
            button(s, "deskCampaignPage", page + 1, "Suivant")
        }
        s.push_str("</div>");
    }
}
fn settings(s: &mut String, d: &Value, backups: Option<&[Value]>) {
    cadence::form(s, &d["policy"]);
    backup::render(s, d, backups);
    durations::render(s, d);
    let _ = write!(
        s,
        "<h3>Conservation · {} Kio sur 4 Mio</h3><p>Le fichier local est contrôlé à l’ouverture. Choisissez une seule rubrique pour afficher son aperçu avant retrait. Les reçus d’écriture sont séparés.</p>",
        d.to_string().len().div_ceil(1024)
    );
    s.push_str(r#"<form class="actions"><select name="family" aria-label="Données à retirer">"#);
    for k in [
        "snapshots",
        "templates",
        "adWidgets",
        "probes",
        "campaign",
        "links",
        "ticket",
        "procedures",
        "runs",
        "measurements",
        "migrations",
    ] {
        let _ = write!(s, r#"<option value="{k}">{}</option>"#, family_label(k));
    }
    s.push_str(r#"</select><button class="outline" data-op="deskPurge">Aperçu de la purge</button></form>"#)
}
