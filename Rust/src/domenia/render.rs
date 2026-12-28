//! Rendu de l’annuaire. Les identifiants de branche et de ligne sont des
//! positions locales, jamais des DN transmis par la vue.
use super::*;
use crate::studio::escape as e;

fn label(v: &Value, key: &str) -> String {
    match field(v, key) {
        "" => "—".into(),
        s => e(s),
    }
}
fn check(checked: bool) -> &'static str {
    if checked {
        " checked"
    } else {
        ""
    }
}
fn disabled(yes: bool) -> &'static str {
    if yes {
        " disabled"
    } else {
        ""
    }
}
fn select(out: &mut String, id: &str, title: &str, current: &str, options: &[(&str, &str)]) {
    let _ = write!(
        out,
        r#"<label class="field grow"><span>{title}</span><select name="{id}">"#
    );
    for &(k, label) in options {
        let selected = if k == current { " selected" } else { "" };
        let _ = write!(out, r#"<option value="{k}"{selected}>{label}</option>"#);
    }
    out.push_str("</select></label>");
}
fn warn(out: &mut String, message: &str) {
    if !message.is_empty() {
        let _ = write!(out, r#"<p class="ws-alert">{}</p>"#, e(message));
    }
}
fn metric(out: &mut String, count: usize, what: &str) {
    let _ = write!(
        out,
        r#"<div class="ws-metric"><strong>{count}</strong><span>{what}</span></div>"#
    );
}
fn host(out: &mut String, index: &Index, i: usize) {
    let h = &index.hosts[i];
    let name = label(
        h,
        if field(h, "fqdn").is_empty() {
            "name"
        } else {
            "fqdn"
        },
    );
    if index.eligible(i) {
        let _ = write!(
            out,
            r#"<button class="link" data-host="{i}" data-view="Accueil">{name}</button>"#
        );
    } else {
        let _ = write!(out, "{name} <small>Identité à vérifier</small>");
    }
}
fn pager(out: &mut String, op: &str, page: usize, len: usize) -> usize {
    let last = len.saturating_sub(1) / SIZE;
    let page = page.min(last);
    if last > 0 {
        let _ = write!(
            out,
            r#"<div class="actions"><button class="outline" data-op="{op}" data-key="{}"{}>Précédente</button>
            <small>Page {} sur {}</small><button class="outline" data-op="{op}" data-key="{}"{}>Suivante</button></div>"#,
            page.saturating_sub(1),
            disabled(page == 0),
            page + 1,
            last + 1,
            page + 1,
            disabled(page == last)
        );
    }
    page * SIZE
}
fn scope(r: &Reading) -> String {
    let req = &r.request;
    let category = match field(req, "kind") {
        "all" => "Tous les objets",
        _ => kind(req),
    };
    let term = match field(req, "query") {
        "" => "Contenu".into(),
        s if req["prefix"] == true => format!("Commence par « {} »", e(s)),
        s => format!("« {} »", e(s)),
    };
    let extent = if req["recursive"] == true {
        "Sous-unités incluses"
    } else {
        "Unité seule"
    };
    format!("{term} · {category} · {extent}")
}
fn relation_names<'a>(v: &'a Value, key: &str) -> BTreeMap<String, &'a str> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| (s.to_lowercase(), s))
        .collect()
}
fn directory_names<'a>(out: &mut String, title: &str, names: impl Iterator<Item = &'a str>) {
    let names = names.collect::<Vec<_>>();
    let _ = write!(
        out,
        r#"<div class="stack"><h3>{title} · {}</h3>"#,
        names.len()
    );
    if !names.is_empty() {
        out.push_str(r#"<div class="ws-scroll"><table><tbody>"#);
        for dn in names {
            let _ = write!(out, r#"<tr><td class="mono">{}</td></tr>"#, e(dn));
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</div>");
}

impl State {
    pub(super) fn render(&self, index: &Index, selected: &[usize]) -> String {
        let mut out =
            String::from(r#"<div class="stack"><div class="between"><div class="actions">"#);
        for (tab, label) in [
            ("search", "Explorateur"),
            ("observations", "Utilisateurs et postes"),
            ("comparison", "Comparer les groupes"),
            ("archive", "Objets déjà lus"),
            ("history", "Historique"),
        ] {
            let style = if tab == self.tab {
                "gradient"
            } else {
                "outline"
            };
            let _ = write!(
                out,
                r#"<button class="{style}" data-op="{tab}" aria-pressed="{}">{label}</button>"#,
                self.tab == tab
            );
        }
        out.push_str(r#"</div><span class="tag">Lecture seule</span></div>"#);
        match self.tab {
            "archive" => self.archive_panel(&mut out),
            "history" => self.history_panel(&mut out),
            "observations" => self.users_panel(&mut out, index, selected),
            "comparison" => self.compare_panel(&mut out),
            _ => {
                self.explorer(&mut out);
                if let Some(reading) = self.current() {
                    if let Some(i) = self.preview {
                        self.object_panel(
                            &mut out,
                            index,
                            self.detail.as_ref().unwrap_or(&reading.rows[i]),
                        )
                    }
                    self.results(&mut out, index, reading);
                }
            }
        }
        out.push_str("</div>");
        out
    }

    fn branch_button(&self, out: &mut String, i: usize) {
        let b = &self.branches[i];
        let class = if i == self.branch { "soft" } else { "link" };
        let _ = write!(
            out,
            r#"<button class="{class}" data-op="branch" data-key="{i}" title="{}">{}</button>"#,
            e(&b.dn),
            e(&b.name)
        );
    }

    fn explorer(&self, out: &mut String) {
        let b = &self.branches[self.branch];
        out.push_str(r#"<div class="ws-pair"><section class="card"><div class="between"><h2>Arborescence</h2>"#);
        if self.branch != 0 {
            let act = if self.pins.contains(&self.branch) {
                "Détacher"
            } else {
                "Épingler"
            };
            let _ = write!(
                out,
                r#"<button class="outline" data-op="pin">{act} cette unité</button>"#
            );
        }
        out.push_str(r#"</div><div class="actions">"#);
        let mut trail = vec![self.branch];
        while let Some(&node) = trail.last().filter(|n| **n != 0) {
            trail.push(self.branches[node].parent)
        }
        for (level, &id) in trail.iter().rev().enumerate() {
            if level > 0 {
                out.push_str("<small>›</small>")
            }
            self.branch_button(out, id)
        }
        out.push_str("</div>");
        if !self.pins.is_empty() {
            out.push_str(r#"<div class="actions"><span class="caps">Favoris</span>"#);
            for &id in &self.pins {
                self.branch_button(out, id)
            }
            out.push_str("</div>")
        }
        if let Some(children) = &b.children {
            let _ = write!(
                out,
                r#"<div class="between"><span class="caps">Sous-unités · {}</span><button class="link" data-op="tree">Actualiser les branches</button></div>"#,
                children.len()
            );
            let needle = fold(&b.needle);
            let visible = children
                .iter()
                .copied()
                .filter(|&id| {
                    if needle.is_empty() {
                        return true;
                    }
                    let name = fold(&self.branches[id].name);
                    needle.split_whitespace().all(|word| name.contains(word))
                })
                .collect::<Vec<_>>();
            if children.len() > 12 || !needle.is_empty() {
                let _ = write!(
                    out,
                    r#"<form class="actions"><label class="field fill"><span>Dans les sous-unités · {}</span>
                    <input type="search" name="filter" value="{}" maxlength="128" placeholder="Nom de l’unité"></label>
                    <button class="soft" data-op="treeFilter">Filtrer</button></form>"#,
                    visible.len(),
                    e(&b.needle)
                );
            }
            if !visible.is_empty() {
                let start = pager(out, "treePage", b.page, visible.len());
                out.push_str(r#"<div class="ws-scroll"><div class="actions">"#);
                for &id in visible.iter().skip(start).take(SIZE) {
                    self.branch_button(out, id)
                }
                out.push_str("</div></div>")
            }
            warn(out, &b.warning);
        } else {
            out.push_str(r#"<div class="actions"><button class="soft" data-op="tree">Charger les sous-unités</button></div>
                <p>Choisissez une unité ou lancez une recherche depuis la racine.</p>"#);
        }
        let req = &self.directory_form;
        let _ = write!(
            out,
            r#"</section><form class="card"><h2>Rechercher dans {}</h2>
             <label class="field"><span>Nom, compte ou adresse DNS</span>
             <input name="query" type="search" value="{}" maxlength="128" placeholder="Nom complet ou début de nom" autocomplete="off"></label>
             <div class="actions">"#,
            e(&b.name),
            e(field(req, "query"))
        );
        select(
            out,
            "kind",
            "Type",
            field(req, "kind"),
            &[
                ("all", "Tous les objets"),
                ("user", "Utilisateurs"),
                ("computer", "Postes"),
                ("group", "Groupes"),
            ],
        );
        select(
            out,
            "match",
            "Correspondance",
            if req["prefix"] == true {
                "prefix"
            } else {
                "exact"
            },
            &[("exact", "Exacte"), ("prefix", "Commence par")],
        );
        let _ = write!(
            out,
            r#"</div><label class="check"><input type="checkbox" name="recursive" value="1"{}>Inclure les sous-unités</label>
             <div class="actions"><button class="gradient" data-op="find">Rechercher</button>
             <button class="outline" data-op="list" title="Lister les objets du type choisi, sans critère de nom">Afficher le contenu</button></div></form></div>"#,
            check(req["recursive"] == true)
        );
    }

    fn results(&self, out: &mut String, index: &Index, r: &Reading) {
        let rows = r.filtered(index);
        let linked = rows
            .iter()
            .flat_map(|(_, link)| link.indices.iter())
            .collect::<BTreeSet<_>>()
            .len();
        let _ = write!(
            out,
            r#"<section class="card"><div class="between"><div><h2>{} sur {} objets · {}</h2><p>{} · {}</p></div>
          <div class="actions"><button class="outline" data-op="refresh">Actualiser</button>
          <button class="outline" data-op="saveList"{}>Enregistrer la liste</button>
          <button class="gradient" data-op="focus"{}>Afficher dans Postes · {linked}</button></div></div>"#,
            rows.len(),
            r.rows.len(),
            e(&self.branches[r.branch].name),
            scope(r),
            e(&r.when),
            disabled(rows.is_empty()),
            disabled(linked == 0)
        );
        if r.past {
            warn(
                out,
                "Relevé de l’historique. Actualisez pour consulter les données actuelles.",
            )
        }
        warn(out, &r.warning);
        if !r.delta.is_empty() {
            let _ = write!(out, r#"<p class="note">{}</p>"#, e(&r.delta));
        }
        if r.rows.is_empty() {
            out.push_str("<p>Aucun objet visible avec ces critères. Vérifiez le périmètre et les sous-unités.</p></section>");
            return;
        }
        if index.hosts.is_empty() {
            out.push_str(
                "<p>Chargez le parc dans Postes pour rapprocher les résultats de WAPT.</p>",
            )
        }
        let f = &r.filter;
        let _ = write!(
            out,
            r#"<form class="actions"><label class="field grow"><span>Dans les résultats</span>
             <input type="search" name="filter" value="{}" maxlength="200" placeholder="Nom, compte, DNS ou unité"></label>"#,
            e(&f.text)
        );
        select(
            out,
            "facet",
            "Afficher",
            &f.facet,
            &[
                ("", "Tous les résultats"),
                ("computer", "Postes"),
                ("user", "Utilisateurs"),
                ("group", "Groupes"),
                ("linked", "Avec lien WAPT"),
                ("missing", "Postes sans lien WAPT"),
                ("review", "Identité ou unité à vérifier"),
                ("disabled", "Comptes désactivés"),
                ("changed", "Nouveaux ou modifiés"),
            ],
        );
        select(
            out,
            "sort",
            "Trier par",
            &f.sort,
            &[
                ("name", "Nom"),
                ("account", "Compte"),
                ("kind", "Type"),
                ("count", "Nombre de postes"),
            ],
        );
        out.push_str(r#"<button class="soft" data-op="filter">Filtrer</button></form><div class="between"><small>Ouvrez un nom pour consulter sa fiche.</small>"#);
        let start = pager(out, "page", f.page, rows.len());
        out.push_str("</div>");
        if rows.is_empty() {
            out.push_str("<p>Aucun résultat pour ce filtre.</p></section>");
            return;
        }
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Nom</th><th>Type</th><th>Compte</th><th>État</th><th>Rapprochement WAPT</th></tr></thead><tbody>"#);
        for (i, link) in rows.iter().skip(start).take(SIZE) {
            let row = &r.rows[*i];
            let flag = if r.changed.contains(i) {
                r#"<span class="tag">Nouveau ou modifié</span>"#
            } else {
                ""
            };
            let _ = write!(
                out,
                r#"<tr><td><button class="link" data-op="peek" data-key="{i}" title="{}">{}</button>{flag}</td>
                <td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>"#,
                e(field(row, "dn")),
                label(row, "name"),
                kind(row),
                label(row, "account"),
                status(row),
                e(&link.status(field(row, "kind")))
            );
        }
        out.push_str("</tbody></table></div><p>Le rapprochement utilise le parc actuellement visible. Un lien utilisateur signale un compte relevé par WAPT, sans indication de propriété du poste.</p></section>");
    }

    fn object_panel(&self, out: &mut String, index: &Index, row: &Value) {
        let detail = self.detail.is_some();
        let _ = write!(
            out,
            r#"<section class="card tint"><div class="between"><div><span class="caps">{} · {}</span><h2>{}</h2></div>
            <div class="actions"><button data-op="detail">{}</button><button class="outline" data-op="close">Fermer la fiche</button></div></div>
            <p class="mono">{}</p><dl class="ws-grid">"#,
            kind(row),
            if detail { "Détail" } else { "Aperçu" },
            label(row, "name"),
            if detail {
                "Actualiser la fiche"
            } else {
                "Lire la fiche et les groupes"
            },
            label(row, "dn")
        );
        for (key, name) in [
            ("account", "Compte"),
            ("display", "Nom affiché"),
            ("dns", "Adresse DNS"),
            ("os", "Système"),
            ("department", "Service"),
            ("office", "Bureau"),
            ("changed", "Modification AD"),
            ("localDate", "Lecture de la fiche"),
        ] {
            if !field(row, key).is_empty() {
                let _ = write!(
                    out,
                    "<div><dt>{name}</dt><dd>{}</dd></div>",
                    label(row, key)
                );
            }
        }
        if field(row, "kind") != "group" {
            let _ = write!(
                out,
                "<div><dt>État du compte</dt><dd>{}</dd></div>",
                status(row)
            );
        }
        out.push_str("</dl>");
        warn(out, field(row, "localWarning"));
        if field(row, "kind") != "group" {
            let link = index.link(row);
            let _ = write!(
                out,
                r#"<div class="actions"><strong>{}</strong>"#,
                e(&link.status(field(row, "kind")))
            );
            for &i in link.indices.iter().take(6) {
                host(out, index, i)
            }
            if !link.indices.is_empty() {
                out.push_str(
                    r#"<button class="soft" data-op="focusRow">Voir dans Postes</button>"#,
                );
                if field(row, "kind") == "computer" {
                    let i = link.indices[0];
                    let _ = write!(
                        out,
                        r#"<button class="outline" data-host="{i}" data-view="Ou">Rangement OU</button>
                        <button class="outline" data-host="{i}" data-view="Renommer">Renommage</button>"#
                    );
                }
            }
            out.push_str("</div>");
            if link.ambiguous {
                warn(
                    out,
                    "Les identités incertaines sont exclues des liens vers Postes.",
                )
            }
            if link.mismatch {
                let _ = write!(
                    out,
                    r#"<p class="ws-alert">L’unité du dernier relevé WAPT diffère de celle de l’annuaire. Unité WAPT · {}</p>"#,
                    label(&index.hosts[link.indices[0]], "ou")
                );
            }
        }
        if detail {
            out.push_str(
                r#"<div class="actions"><span class="caps">Comparer les appartenances</span>"#,
            );
            for (i, k) in ["A", "B"].iter().enumerate() {
                let name = self.pair[i]
                    .as_ref()
                    .map(|r| format!("Remplacer {k} · {}", label(r, "name")))
                    .unwrap_or_else(|| format!("Choisir pour {k}"));
                let _ = write!(
                    out,
                    r#"<button class="outline" data-op="compare{k}">{name}</button>"#
                );
            }
            let _ = write!(
                out,
                r#"</div><form class="actions"><label class="field fill"><span>Relations directes</span>
                 <input name="filter" type="search" value="{}" placeholder="Nom de groupe, membre ou unité" maxlength="175"></label>
                 <button class="soft" data-op="groups">Filtrer les relations</button></form><div class="ws-grid">"#,
                e(&self.groups)
            );
            let needle = fold(&self.groups);
            for (k, name, partial) in [
                ("groups", "Groupes directs", "groupsPartial"),
                ("members", "Membres directs", "membersPartial"),
            ] {
                if k == "members" && field(row, "kind") != "group" {
                    continue;
                }
                let names = relation_names(row, k);
                out.push_str(r#"<div class="stack">"#);
                if row[partial] != false || !row[k].is_array() {
                    warn(out, "Liste partielle ou indisponible dans ce périmètre.")
                }
                directory_names(
                    out,
                    name,
                    names
                        .values()
                        .copied()
                        .filter(|s| fold(s).contains(&needle)),
                );
                out.push_str("</div>");
            }
            out.push_str("</div>");
        }
        out.push_str("</section>")
    }

    fn compare_panel(&self, out: &mut String) {
        out.push_str(r#"<section class="card"><div class="between"><h2>Appartenances directes</h2><button class="soft" data-op="search">Retour à l’explorateur</button></div>
            <p>Placez deux fiches dans A et B pour comparer les noms distinctifs complets des groupes visibles. Cette comparaison ne calcule pas les droits effectifs.</p><div class="ws-pair">"#);
        for (i, k) in ["A", "B"].iter().enumerate() {
            let _ = write!(
                out,
                r#"<div class="stack"><span class="caps">Fiche {k}</span>"#
            );
            if let Some(item) = &self.pair[i] {
                let _ = write!(
                    out,
                    r#"<div class="between"><h3>{} · {}</h3><button class="link" data-op="forget{k}">Retirer</button></div>
                     <p class="mono">{}</p><small>Relevé du {}</small>"#,
                    kind(item),
                    label(item, "name"),
                    label(item, "dn"),
                    label(item, "localDate")
                );
                if item["groupsPartial"] != false || !item["groups"].is_array() {
                    warn(out,"Groupes partiels ou indisponibles. L’absence d’un groupe reste à confirmer.")
                }
            } else {
                let _ = write!(
                    out,
                    "<p>Dans une fiche détaillée, cliquez sur « Choisir pour {k} ».</p>"
                );
            }
            out.push_str("</div>")
        }
        out.push_str("</div>");
        if let [Some(a), Some(b)] = &self.pair {
            let (left, right) = (relation_names(a, "groups"), relation_names(b, "groups"));
            out.push_str(r#"<div class="ws-grid">"#);
            directory_names(
                out,
                "En commun",
                left.iter()
                    .filter(|(k, _)| right.contains_key(*k))
                    .map(|(_, dn)| *dn),
            );
            directory_names(
                out,
                "Observés seulement dans A",
                left.iter()
                    .filter(|(k, _)| !right.contains_key(*k))
                    .map(|(_, dn)| *dn),
            );
            directory_names(
                out,
                "Observés seulement dans B",
                right
                    .iter()
                    .filter(|(k, _)| !left.contains_key(*k))
                    .map(|(_, dn)| *dn),
            );
            out.push_str("</div>");
        }
        out.push_str("</section>");
    }

    fn users_panel(&self, out: &mut String, index: &Index, selected: &[usize]) {
        out.push_str(r#"<section class="card"><div class="between"><h2>Comptes observés sur le parc</h2><span class="tag">Source WAPT</span></div>"#);
        if index.hosts.is_empty() {
            out.push_str("<p>Chargez le parc dans Postes pour consulter les comptes relevés par WAPT.</p></section>");
            return;
        }
        out.push_str(r#"<div class="ws-grid">"#);
        metric(out, index.hosts.len(), "Postes du parc chargé");
        metric(out, index.people.len(), "Comptes rapprochables");
        metric(
            out,
            index.people.values().filter(|v| v.len() > 1).count(),
            "Comptes sur plusieurs postes",
        );
        metric(
            out,
            index
                .hosts
                .iter()
                .filter(|h| field(h, "user").is_empty())
                .count(),
            "Postes sans utilisateur indiqué",
        );
        out.push_str("</div><p>Les données du dernier inventaire peuvent différer de la session actuelle. Cliquez sur un compte pour retrouver tous ses postes dans le parc chargé.</p>");
        let f = &self.observations;
        let rows = self.visible_observations(index, selected);
        if f.facet == "account" {
            let _ = write!(
                out,
                r#"<div class="actions"><span class="tag">Compte exact · {}</span><button class="soft" data-op="prefillUser">Préparer la recherche AD</button><button class="link" data-op="observeFilter">Effacer</button></div>"#,
                e(&f.text)
            );
        }
        let _ = write!(
            out,
            r#"<form class="actions"><label class="field grow"><span>Recherche locale</span>
             <input name="filter" type="search" maxlength="200" placeholder="Poste, compte, site, modèle ou unité" value="{}"></label>"#,
            e(&f.text)
        );
        select(
            out,
            "facet",
            "Situation",
            &f.facet,
            &[
                ("", "Tout le parc"),
                ("empty", "Utilisateur non indiqué"),
                ("shared", "Plusieurs comptes par poste"),
                ("multiple", "Compte sur plusieurs postes"),
                ("unsafe", "Identité WAPT à vérifier"),
            ],
        );
        let _ = write!(
            out,
            r#"<label class="check"><input name="selection" type="checkbox" value="1"{}>Sélection WAPT · {}</label>
             <button class="soft" data-op="observeFilter">Filtrer</button></form><div class="between"><strong>{} postes</strong>"#,
            check(f.selected),
            selected.len(),
            rows.len()
        );
        let start = pager(out, "observePage", f.page, rows.len());
        let count = rows.iter().filter(|i| index.eligible(**i)).count();
        let _ = write!(
            out,
            r#"<button class="gradient" data-op="focusObservations"{}>Afficher dans Postes · {count}</button></div>"#,
            disabled(count == 0)
        );
        if count < rows.len() {
            warn(
                out,
                "Les postes avec une identité absente ou ambiguë sont exclus du transfert.",
            )
        }
        if !rows.is_empty() {
            out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Poste</th><th>Utilisateur relevé</th><th>Comptes et postes associés</th><th>Site</th><th>État WAPT</th></tr></thead><tbody>"#);
            for &i in rows.iter().skip(start).take(SIZE) {
                let h = &index.hosts[i];
                out.push_str("<tr><td>");
                host(out, index, i);
                if index.eligible(i) {
                    let _ = write!(
                        out,
                        r#"<button class="soft" data-op="prefillComputer" data-key="{i}" title="Préparer la recherche de ce poste dans l’annuaire">Recherche AD</button>"#
                    );
                }
                let _ = write!(out, "</td><td>{}</td><td>", label(h, "user"));
                for login in &index.accounts[i] {
                    let name = e(login);
                    let _ = write!(
                        out,
                        r#"<button class="link" data-op="observed" data-key="{name}">{name} · {}</button>"#,
                        index.people[login].len()
                    );
                }
                let _ = write!(
                    out,
                    "</td><td>{}</td><td>{}</td></tr>",
                    label(h, "site"),
                    label(h, "status")
                );
            }
            out.push_str("</tbody></table></div>");
        }
        out.push_str("</section>");
    }
    fn archive_panel(&self, out: &mut String) {
        let rows = self.archived();
        let _ = write!(
            out,
            r#"<section class="card"><div class="between"><h2>Objets déjà lus · {}</h2><span class="tag">Session en cours</span></div>
            <p>Retrouvez la dernière fiche connue de chaque objet dans les relevés mémorisés. Le résultat peut être ancien. Une actualisation depuis sa fiche permet de le vérifier.</p>
            <form class="actions"><label class="field grow"><span>Rechercher dans tous les relevés</span>
            <input name="filter" type="search" value="{}" maxlength="200" placeholder="Nom, compte, DNS ou unité"></label>"#,
            rows.len(),
            e(&self.archive.text)
        );
        select(
            out,
            "facet",
            "Type",
            &self.archive.facet,
            &[
                ("", "Tous les objets"),
                ("user", "Utilisateurs"),
                ("computer", "Postes"),
                ("group", "Groupes"),
            ],
        );
        out.push_str(r#"<button class="soft" data-op="archiveFilter">Filtrer</button></form>"#);
        if rows.is_empty() {
            out.push_str(r#"<div class="actions"><span>Aucun objet correspondant en mémoire.</span><button class="outline" data-op="search">Ouvrir l’explorateur</button></div></section>"#);
            return;
        }
        let start = pager(out, "archivePage", self.archive.page, rows.len());
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Nom</th><th>Type</th><th>Compte</th><th>État</th><th>Dernier relevé connu</th></tr></thead><tbody>"#);
        for &(i, j) in rows.iter().skip(start).take(SIZE) {
            let r = &self.history[i];
            let row = &r.rows[j];
            let _ = write!(
                out,
                r#"<tr><td><button class="link" data-op="archiveRow" data-key="{i}/{j}" title="{}">{}</button></td>
                <td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>"#,
                label(row, "dn"),
                label(row, "name"),
                kind(row),
                label(row, "account"),
                status(row),
                e(&r.when)
            );
        }
        out.push_str("</tbody></table></div></section>");
    }

    fn history_panel(&self, out: &mut String) {
        out.push_str(r#"<section class="card"><div class="between"><h2>Consultations de la session</h2>
             <button class="outline" data-op="clear">Effacer l’espace annuaire</button></div>
             <p>Ouvrir un relevé conserve ses filtres et recalcule ses liens avec le parc chargé. L’effacement retire aussi les unités épinglées et les fiches de comparaison.</p>"#);
        if self.history.is_empty() {
            out.push_str("<p>Aucun relevé dans cette session.</p></section>");
            return;
        }
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Lecture</th><th>Unité</th><th>Recherche</th><th>Objets</th><th>Relevé</th></tr></thead><tbody>"#);
        for (i, r) in self.history.iter().enumerate().rev() {
            let b = &self.branches[r.branch];
            let _ = write!(
                out,
                r#"<tr><td>{}</td><td title="{}">{}</td><td>{}</td><td>{} {}</td>
                <td><button class="link" data-op="historyItem" data-key="{i}">Ouvrir</button></td></tr>"#,
                e(&r.when),
                e(&b.dn),
                e(&b.name),
                scope(r),
                r.rows.len(),
                if r.warning.is_empty() {
                    ""
                } else {
                    "· Partiel"
                }
            );
        }
        out.push_str("</tbody></table></div></section>");
    }
}
