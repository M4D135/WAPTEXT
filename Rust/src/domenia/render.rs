//! Rendu de l’annuaire. Les identifiants de branche et de ligne sont des
//! positions locales, jamais des DN transmis par la vue.
use super::relations::Source;
use super::*;
use crate::{formats, studio::escape as e};

fn label(v: &Value, key: &str) -> String {
    match field(v, key) {
        "" => "–".into(),
        s => e(s),
    }
}
fn delegation(out: &mut String, row: &Value) {
    let indication = |key: &str| match row["delegation"][key].as_bool() {
        Some(true) => "écriture indiquée",
        Some(false) => "écriture non indiquée",
        None => "écriture inconnue",
    };
    let _ = write!(
        out,
        r#"<small class="ad-delegation"><strong>Délégations du compte d’annuaire actif</strong> · Réactivation (userAccountControl) · {}"#,
        indication("enable")
    );
    if row["kind"] == "user" {
        let _ = write!(
            out,
            " · Déverrouillage (lockoutTime) · {}",
            indication("unlock")
        );
    }
    out.push_str(". Ces indices ne garantissent pas l’autorisation d’agir.</small>");
}

/// Fiche portée par une ligne. `open` reprend le bouton qui l’ouvre. Sans lui, la fiche est
/// déjà lue et affichée.
fn card(row: &Value, index: &Index, link: &Link, open: Option<(&str, String)>) -> String {
    let kind = field(row, "kind");
    let login = field(row, "account");
    let seen = (kind == "user")
        .then(|| account(login))
        .flatten()
        .and_then(|u| index.people.get(&u))
        .map_or(0, Vec::len);
    crate::studio::target(&json!({
        "on": if kind == "group" { "group" } else { "account" }, "type": kind,
        "name": field(row, "name"), "login": login, "dn": field(row, "dn"),
        "enabled": row["enabled"], "locked": row["locked"], "forever": row["pwdNever"],
        "seen": seen, "hosts": link.indices.len(), "card": true,
        "open": open.map(|(op, key)| json!([op, key])),
    }))
}
/// Objet connu par son seul chemin. `find` reprend le bouton qui le recherche dans l’annuaire,
/// `drop` celui qui prépare le retrait du lien.
pub(super) fn linked(
    on: &str,
    kind: &str,
    dn: &str,
    find: Option<Value>,
    drop: Option<usize>,
) -> String {
    let name = relations::target(dn).map_or_else(|| dn.to_owned(), |(name, _)| name);
    crate::studio::target(&json!({
        "on": on, "type": kind, "name": name, "dn": dn,
        "find": find,
        "drop": drop.map(|i| json!(["manageRelation", i.to_string()])),
    }))
}

fn account_status(row: &Value) -> String {
    let mut parts = vec![status(row)];
    if row["kind"] == "user" {
        for (flag, title) in [
            ("locked", "Verrouillé"),
            ("pwdExpired", "Mot de passe expiré"),
            ("mustChange", "Changement requis"),
        ] {
            if row[flag] == true || flag == "pwdExpired" && row["pwdExpiry"] == "expired" {
                parts.push(title)
            }
        }
        if row["pwdExpiry"] == "soon" {
            parts.push("Mot de passe à échéance sous 14 jours");
        }
        match field(row, "accountExpiry") {
            "expired" => parts.push("Compte expiré"),
            "soon" => parts.push("Compte à échéance sous 14 jours"),
            _ => (),
        }
    }
    let mut result = parts.join(" · ");
    if let Some(days) = row["lastLogonDays"].as_u64().filter(|n| *n >= 30) {
        let _ = write!(
            result,
            " · Dernière connexion AD estimée il y a {days} jours"
        );
    }
    result
}
fn account_details(out: &mut String, row: &Value) {
    let expiry = match field(row, "accountExpiry") {
        "expired" => "Expiré",
        "soon" => "Sous 14 jours",
        "future" => "À venir",
        "never" => "Sans échéance",
        _ => "Indéterminée",
    };
    let _ = write!(out, "<div><dt>Expiration du compte</dt><dd>{expiry}");
    if !field(row, "accountUntil").is_empty() {
        let _ = write!(out, " · {}", formats::text(field(row, "accountUntil")));
    }
    out.push_str("</dd></div>");
    for (flag, title) in [
        ("pwdExpired", "Mot de passe expiré"),
        (
            "mustChange",
            "Changement obligatoire à la prochaine connexion",
        ),
        ("pwdNever", "Mot de passe sans expiration"),
    ] {
        let value = match row[flag].as_bool() {
            Some(true) => "Oui",
            Some(false) => "Non",
            None => "Indéterminé",
        };
        let _ = write!(out, "<div><dt>{title}</dt><dd>{value}</dd></div>");
    }
    for (date, title) in [
        ("pwdSetAt", "Dernier changement du mot de passe"),
        ("pwdUntil", "Échéance du mot de passe"),
        ("lastLogonApprox", "Dernière connexion approximative"),
    ] {
        if !field(row, date).is_empty() {
            let _ = write!(
                out,
                "<div><dt>{title}</dt><dd>{}</dd></div>",
                formats::text(field(row, date))
            );
        }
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
pub(super) fn host(out: &mut String, index: &Index, i: usize) {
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
            r#"<button class="link" data-host="{i}" data-view="Accueil" title="Ouvrir la fiche WAPT">{name}</button>"#
        );
    } else {
        let _ = write!(out, "{name} <small>Identité à vérifier</small>");
    }
}
fn observations_table(
    out: &mut String,
    index: &Index,
    rows: &[usize],
    login: Option<&str>,
    filter: &Filter,
) {
    if rows.is_empty() {
        return;
    }
    out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Poste · site métier</th><th>Comptes · sources</th><th>État WAPT · dernier contact</th><th>Actions</th></tr></thead><tbody>"#);
    for &i in rows {
        let h = &index.hosts[i];
        let evidence = &index.evidence[i];
        out.push_str("<tr><td>");
        host(out, index, i);
        let site = if h["businessSite"].is_string() {
            "businessSite"
        } else {
            "site"
        };
        let _ = write!(out, "<p>{}</p>", label(h, site));
        if evidence.shared {
            out.push_str(r#"<span class="tag">Poste partagé</span>"#)
        }
        out.push_str("</td><td>");
        if evidence.conflict {
            warn(
                out,
                "Comptes différents entre WAPT et WMI. Vérifiez les dates.",
            );
        }
        for item in &evidence.rows {
            out.push_str("<div>");
            if let Some(key) = item.login.as_deref() {
                let count = index.people[key].len();
                let unit = if count > 1 { "postes" } else { "poste" };
                let _ = write!(
                    out,
                    r#"<button class="link"{} data-op="observed" data-key="{}" title="Voir les observations de ce compte">{} · {count} {unit}</button>"#,
                    crate::studio::target(&json!({
                        "on": "account", "type": "user", "name": item.reported, "login": key,
                        "seen": count, "find": ["prefillUser", key],
                    })),
                    e(key),
                    e(item.reported)
                );
            } else {
                let _ = write!(
                    out,
                    "{} <small>Compte non rapproché</small>",
                    e(item.reported)
                );
            }
            let _ = write!(out, "<p><small>{}", item.source.label());
            if !item.stamp.is_empty() {
                let _ = write!(out, " · relevé du {}", formats::wapt(item.stamp));
            }
            out.push_str("</small></p></div>");
        }
        if evidence.wmi_read && !evidence.has(Source::Wmi) {
            out.push_str("<small>WMI lu · aucun compte indiqué</small>");
        } else if evidence.rows.is_empty() {
            out.push_str("<small>Aucun compte communiqué</small>");
        }
        if !evidence.wmi_read {
            out.push_str("<p><small>WMI non lu</small></p>");
        }
        let _ = write!(
            out,
            "</td><td>{}<p>{}</p></td><td>",
            formats::state(&h["status"], "host"),
            formats::wapt(field(h, "contact"))
        );
        if index.eligible(i) {
            let _ = write!(
                out,
                r#"<div class="actions"><button class="soft" data-op="prefillComputer" data-key="{i}">Recherche AD</button><button class="outline" data-host="{i}" data-view="agentUsers">Lire les utilisateurs WMI</button>"#
            );
            if index.transferable(i, filter, login) {
                let _ = write!(
                    out,
                    r#"<button class="outline" data-host="{i}" data-view="prepareOne">Préparer ce poste</button>"#
                );
            }
            out.push_str("</div>");
        } else {
            out.push_str("–");
        }
        out.push_str("</td></tr>");
    }
    out.push_str("</tbody></table></div>");
}
pub(super) fn pager(out: &mut String, op: &str, page: usize, len: usize) -> usize {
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
fn ldap_marker(r: &Reading) -> &'static str {
    if r.request["ldap"].is_string() {
        r#" data-ldap="1""#
    } else {
        ""
    }
}
fn scope(r: &Reading) -> String {
    if let Some(dn) = &r.relation {
        return format!("Relation · {}", e(dn));
    }
    let req = &r.request;
    let category = match field(req, "kind") {
        "all" => "Tous les objets",
        _ => kind(req),
    };
    let term = match field(req, "query") {
        _ if req["ldap"].is_string() => format!("LDAP · {}", e(field(req, "ldap"))),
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
fn group_differences(out: &mut String, a: &Value, b: &Value) {
    let (left, right) = (relation_names(a, "groups"), relation_names(b, "groups"));
    let partial = match (uncertain(a, "groups"), uncertain(b, "groups")) {
        (true, true) => "A et B",
        (true, false) => "A",
        (false, true) => "B",
        (false, false) => "",
    };
    if !partial.is_empty() {
        warn(out, &format!("Groupes partiels ou indisponibles pour {partial}. Un groupe visible d’un seul côté peut manquer à l’autre relevé."));
    } else if left.keys().eq(right.keys()) {
        out.push_str("<p>Aucun écart entre les groupes directs visibles dans ce périmètre.</p>");
    }
    out.push_str(r#"<div class="ws-grid">"#);
    directory_names(
        out,
        "En commun",
        "",
        left.iter()
            .filter(|(k, _)| right.contains_key(*k))
            .map(|(_, dn)| *dn)
            .enumerate(),
        None,
    );
    for (title, names, other) in [
        ("Observés seulement dans A", &left, &right),
        ("Observés seulement dans B", &right, &left),
    ] {
        directory_names(
            out,
            title,
            "",
            names
                .iter()
                .filter(|(k, _)| !other.contains_key(*k))
                .map(|(_, dn)| *dn)
                .enumerate(),
            None,
        );
    }
    out.push_str("</div>");
}
fn directory_names<'a>(
    out: &mut String,
    title: &str,
    note: &str,
    names: impl Iterator<Item = (usize, &'a str)>,
    action: Option<(&str, bool)>,
) {
    let names = names.collect::<Vec<_>>();
    let _ = write!(
        out,
        r#"<div class="stack"><h3>{title} · {}</h3>"#,
        names.len()
    );
    warn(out, note);
    if !names.is_empty() {
        out.push_str(r#"<div class="ws-scroll"><table><tbody>"#);
        let (on, kind) = if matches!(action, Some(("findMember", _))) {
            ("account", "member")
        } else {
            ("group", "group")
        };
        for (i, dn) in names {
            // Hors du périmètre, un membre reste un membre. Il ne se recherche pas d’ici.
            let action = action.filter(|_| relations::target(dn).is_some());
            let _ = write!(
                out,
                r#"<tr{}><td class="mono">{}</td>"#,
                linked(
                    on,
                    kind,
                    dn,
                    action.map(|(op, _)| json!([op, i.to_string()])),
                    action.filter(|(_, manage)| *manage).map(|_| i),
                ),
                e(dn)
            );
            if let Some((op, manage)) = action {
                let _ = write!(
                    out,
                    r#"<td><button class="link" data-op="{op}" data-key="{i}">Rechercher dans l’annuaire</button></td>"#
                );
                if manage {
                    let _ = write!(
                        out,
                        r#"<td><button class="link" data-op="manageRelation" data-key="{i}">Préparer le retrait</button></td>"#
                    );
                }
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</div>");
}

impl selection::Columns {
    fn controls(&self, out: &mut String, saved: &Value, expanded: bool) {
        let title = match self.kind {
            "user" => "Utilisateurs",
            "computer" => "Postes",
            "group" => "Groupes",
            _ => "Tous les types",
        };
        let _ = write!(
            out,
            r#"<details class="ad-columns"{}><summary>Colonnes · {title}</summary><form class="actions">"#,
            if expanded { " open" } else { "" }
        );
        for (bit, name) in self.choices {
            if !name.is_empty() {
                let _ = write!(
                    out,
                    r#"<label><input type="checkbox" name="c{bit}" value="1"{}> {name}</label>"#,
                    check(self.mask & bit != 0)
                );
            }
        }
        out.push_str(r#"<label>Nom de la vue<input name="title" maxlength="48" placeholder="Facultatif"></label><button class="soft" data-op="adColumnsSave">Appliquer et mémoriser</button></form>
            <div class="actions"><button class="link" data-op="adColumnsLoad">Charger mes vues sur ce poste</button><small>Donnez un nom pour conserver plusieurs vues de ce type.</small></div>"#);
        if let Ok(views) = self.views(saved) {
            for (i, view) in views.items.iter().enumerate() {
                let _ = write!(
                    out,
                    r#"<div class="actions"><button class="outline" data-op="adColumnsUse" data-key="{i}">{}</button><button class="link" data-op="adColumnsDelete" data-key="{i}" aria-label="Supprimer la vue {}">Supprimer</button></div>"#,
                    e(&view.title),
                    e(&view.title)
                );
            }
            if let Some(removed) = views.removed {
                let _ = write!(
                    out,
                    r#"<div class="actions"><button class="soft" data-op="adColumnsRestore">Rétablir « {} »</button><small>Seule la dernière suppression de ce type peut être annulée.</small></div>"#,
                    e(&removed.title)
                );
            }
        }
        out.push_str("</details>");
    }

    fn cells(&self, out: &mut String, row: &Value, link: &Link) {
        for (bit, name) in self.choices {
            if self.mask & bit == 0 || name.is_empty() {
                continue;
            }
            let value = match bit {
                1 => kind(row).into(),
                2 => label(row, "account"),
                4 => account_status(row),
                8 => e(&link.status(field(row, "kind"))),
                16 => formats::cell(field(row, "changed")),
                32 => crate::directory::split_dn(field(row, "dn"))
                    .map(|(_, parent)| e(parent))
                    .unwrap_or_else(|| "–".into()),
                64 => row["lastLogonDays"]
                    .as_u64()
                    .map(|n| format!("{n} j"))
                    .unwrap_or_else(|| "–".into()),
                _ if self.kind == "user" => formats::cell(field(row, "accountUntil")),
                _ => label(row, if self.kind == "computer" { "dns" } else { "display" }),
            };
            let _ = write!(out, "<td>{value}</td>");
        }
    }
}

impl State {
    pub(super) fn render(&self, index: &Index, selected: &[usize], response: &Value) -> String {
        if let Some(panel) = self.link_panel(response) {
            return panel;
        }
        if let Some(panel) = self.series_panel(response) {
            return panel;
        }
        let mut out =
            String::from(r#"<div class="stack"><div class="between"><div class="actions">"#);
        for (tab, label) in [
            ("search", "Explorateur AD"),
            ("observations", "Utilisateurs et postes"),
            ("adGaps", "Écarts WAPT / annuaire"),
            ("comparison", "Comparer les groupes"),
            ("archive", "Objets déjà lus"),
            ("history", "Historique"),
            ("records", "Relevés et interventions"),
            ("desk", "Espace local"),
        ] {
            let on = tab == self.tab || tab == "adGaps" && self.tab == "gaps";
            let style = if on {
                "gradient"
            } else {
                "outline"
            };
            let _ = write!(
                out,
                r#"<button class="{style}" data-op="{tab}" aria-pressed="{}">{label}</button>"#,
                on
            );
        }
        self.links_button(&mut out);
        out.push_str(r#"</div><span class="tag">Active Directory</span></div>"#);
        access::rights_panel(&mut out);
        health::panel(&mut out, &response["health"]);
        if let Some(verified) = response["verified"].as_bool() {
            let class = if verified { "note" } else { "ws-alert" };
            let _ = write!(
                out,
                r#"<p class="{class}" role="status">{}</p>"#,
                e(field(response, "message"))
            );
        }
        match self.tab {
            "archive" => self.archive_panel(&mut out, index),
            "history" => self.history_panel(&mut out),
            "records" => self.records_panel(&mut out),
            "desk" => {
                let branch = (self.branch != 0 && self.branches[self.branch].live)
                    .then_some(self.branches[self.branch].dn.as_str());
                self.desk.panel(&mut out, index, branch);
            }
            "observations" => self.users_panel(&mut out, index, selected),
            "comparison" => self.compare_panel(&mut out),
            "gaps" => self.gaps_panel(&mut out, selected.len()),
            _ => {
                self.explorer(&mut out);
                let label = if self.branch == 0 {
                    "Retirer ma préférence d’unité"
                } else {
                    "Mémoriser cette unité"
                };
                let _ = write!(
                    out,
                    r#"<details class="ad-default"><summary>Unité de travail</summary><p>Retrouvez votre unité dans Espace local. Son chemin et son identité seront vérifiés avant de la sélectionner.</p><button class="outline" data-op="deskBase">{label}</button></details>"#
                );
                if self.branch != 0 {
                    out.push_str(r#"<button class="link ad-default" data-op="deskBaseAuto">Ouvrir cette unité par défaut</button>"#);
                }
                self.scope_controls(&mut out);
                self.group_tools(&mut out);
                self.edit_tools(&mut out);
                self.retirement_panel(&mut out, true);
                if self.preview.is_none() {
                    self.timeline_panel(&mut out);
                }
                if let Some(reading) = self.current() {
                    if let Some(i) = self.preview {
                        self.object_panel(
                            &mut out,
                            index,
                            self.detail.as_ref().unwrap_or(&reading.rows[i]),
                            response,
                        )
                    }
                    self.results(&mut out, index, reading, response["columnsOpen"] == true);
                    if !reading.past && !reading.rows.is_empty() {
                        out.push_str(r#"<div class="actions ad-copy"><button class="outline" data-op="deskSave">Conserver hors connexion</button><button class="outline" data-op="deskQueue">Préparer une collecte</button><small>Sur les résultats visibles, toutes pages confondues.</small></div>"#);
                    }
                }
            }
        }
        out.push_str("</div>");
        out
    }

    fn explorer(&self, out: &mut String) {
        let b = &self.branches[self.branch];
        out.push_str(r#"<div class="ws-pair ad-explorer">"#);
        self.tree_panel(out);
        let req = &self.directory_form;
        let _ = write!(
            out,
            r#"<form class="card ad-query"><h2>Rechercher dans {}</h2>
             <details><summary>Chemin LDAP</summary><code class="ad-path">{}</code></details>
             <label class="field"><span>Nom, compte, DNS ou identifiant</span>
             <input name="query" type="search" value="{}" maxlength="4100" placeholder="Nom, compte, DNS, DN, guid:… ou sid:…" autocomplete="off">
             <small>En mode exact, collez le DN complet de l’objet ou utilisez guid: ou sid: avec l’identifiant complet. Pour un objet sous l’unité choisie, cochez « Inclure les sous-unités ».</small></label>
             <div class="actions">"#,
            e(&b.name),
            e(if self.branch == 0 {
                &crate::enterprise::active().scope
            } else {
                &b.dn
            }),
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
            r#"</div><label class="check"><input type="checkbox" name="recursive" value="1"{1}>Inclure les sous-unités</label>
             <div class="actions"><button class="gradient" data-op="find"{0}>Rechercher</button>
             <button class="outline" data-op="list"{0} title="Lister les objets du type choisi, sans critère de nom">Afficher le contenu</button></div>"#,
            disabled(!b.live),
            check(req["recursive"] == true)
        );
        self.ldap_panel(out);
        out.push_str("</form></div>");
    }

    fn selection_toolbar(
        &self,
        index: &Index,
        out: &mut String,
        r: &Reading,
        rows: &[(usize, Link)],
        start: usize,
    ) {
        let count = self.selection.len();
        let hidden = count
            - rows
                .iter()
                .filter(|(i, _)| self.selection.contains(&r.rows[*i]))
                .count();
        let remaining = selection::LIMIT - count;
        let free = |items: &[(usize, Link)]| {
            items
                .iter()
                .filter(|(i, _)| !self.selection.contains(&r.rows[*i]))
                .count()
        };
        let page = free(&rows[start..(start + SIZE).min(rows.len())]);
        let all = rows.len() - (count - hidden);
        let _ = write!(
            out,
            r#"<div class="ad-selection actions"><strong role="status">{count} / {} sélectionnés</strong>"#,
            selection::LIMIT
        );
        if hidden > 0 {
            let _ = write!(out, r#"<small>dont {hidden} hors filtre</small>"#);
        }
        if !self.selection.only() {
            let _ = write!(
                out,
                r#"<button class="outline" data-op="adPickPage"{}>Ajouter la page</button>"#,
                disabled(page == 0 || page > remaining)
            );
            if rows.len() > SIZE {
                let _ = write!(
                    out,
                    r#"<button class="outline" data-op="adPickResults"{}>Ajouter tous les résultats · {}</button>"#,
                    disabled(all == 0 || all > remaining),
                    rows.len()
                );
            }
        }
        if count > 0 {
            let only = self.selection.only();
            let text = if only {
                "Revoir tout le filtre"
            } else {
                "Limiter à la sélection"
            };
            let _ = write!(
                out,
                r#"<button class="soft" data-op="adOnly" aria-pressed="{only}">{text}</button>
                <button class="outline" data-op="adSaveSelection">Exporter les {count} objets</button>
                <button class="link" data-op="adUnpick">Tout décocher</button>"#
            );
            if !r.past {
                self.selection.series_options(out, r);
            }
        }
        out.push_str("</div>");
        if count > 0 {
            let selected: Vec<_> = r
                .rows
                .iter()
                .filter(|o| self.selection.contains(o))
                .cloned()
                .collect();
            let mut title = format!(
                "Sélection · {} objets dont {hidden} hors filtre · relevé du {}",
                selected.len(),
                r.when
            );
            if !r.warning.is_empty() {
                title.push_str(" · résultat partiel");
            }
            if r.past {
                title.push_str(" · archive");
            }
            let mut text = title.clone();
            for metric in ["types", "alerts", "activity", "waptLink"] {
                let (_, lines) = desk::supervision::compute_ad_aggregate(&selected, metric, index);
                text.push('\n');
                text.push_str(
                    &lines
                        .iter()
                        .map(|line| format!("{} · {}", field(line, "label"), line["value"]))
                        .collect::<Vec<_>>()
                        .join(" / "),
                );
            }
            let _ = write!(
                out,
                r#"<details class="ad-selection ad-selection-summary"><summary>Bilan de sélection pour ticket · {count}</summary><small>Mesures locales sur les objets cochés. Plusieurs alertes peuvent concerner un même objet.</small><textarea rows="6" readonly aria-label="Résumé de sélection sans identifiants">{}</textarea></details>"#,
                e(&text)
            );
        }
    }

    fn results(&self, out: &mut String, index: &Index, r: &Reading, columns_open: bool) {
        let rows = self.selection.visible(r, index);
        let linked = rows
            .iter()
            .flat_map(|(_, link)| link.indices.iter())
            .collect::<BTreeSet<_>>()
            .len();
        let _ = write!(
            out,
            r#"<section class="card"><div class="between"><div><h2>{} sur {} objets · {}</h2><p>{} · {}</p></div>
          <div class="actions"><button class="outline" data-op="refresh"{ldap}>Actualiser</button>
          <button class="outline" data-op="saveSearch"{ldap}{}>Mémoriser la recherche</button>
          <button class="outline" data-op="saveList"{}>Enregistrer la liste</button>
          <button class="gradient" data-op="focus"{}>Afficher dans Postes · {linked}</button></div></div>"#,
            rows.len(),
            r.rows.len(),
            e(&self.branches[r.branch].name),
            scope(r),
            formats::text(&r.when),
            disabled(r.relation.is_some() || r.request["op"] != "list"),
            disabled(rows.is_empty()),
            disabled(linked == 0),
            ldap = ldap_marker(r)
        );
        if r.past {
            warn(
                out,
                "Relevé de l’historique. Actualisez pour consulter les données actuelles.",
            )
        }
        self.checkpoint_panel(out,r);
        warn(out, &r.warning);
        if !r.delta.is_empty() {
            let _ = write!(out, r#"<p class="note">{}</p>"#, formats::text(&r.delta));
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
            r#"<form class="stack"><div class="actions"><label class="field grow"><span>Dans les résultats</span>
             <input type="search" name="filter" value="{}" maxlength="200" placeholder="Nom, compte, DNS ou unité"></label>"#,
            e(&f.text)
        );
        select(
            out,
            "column",
            "Chercher dans",
            &f.column,
            &[
                ("", "Tous les champs"),
                ("name", "Nom ou nom affiché"),
                ("account", "Compte"),
                ("dns", "Adresse DNS"),
                ("unit", "Chemin de l’unité"),
            ],
        );
        let object_kind = field(&r.request, "kind");
        if object_kind == "all" || !f.facet.is_empty() {
            select(
                out,
                "facet",
                "Type d’objet",
                &f.facet,
                &[
                    ("", "Tous les résultats"),
                    ("computer", "Postes"),
                    ("user", "Utilisateurs"),
                    ("group", "Groupes"),
                ],
            );
        }
        select(
            out,
            "sort",
            "Trier par",
            &f.sort,
            &[
                ("name", "Nom"),
                ("account", "Compte"),
                ("kind", "Type"),
                ("modified", "Modification la plus récente"),
                ("activity", "Connexion AD la plus ancienne"),
                ("count", "Nombre de postes"),
            ],
        );
        let open = if f.rules.is_empty() { "" } else { " open" };
        let _ = write!(
            out,
            r#"</div><details{open}><summary>Combiner les critères · {}</summary>
            <small>Tous les critères doivent correspondre sur le même objet du relevé. Les valeurs inconnues restent distinctes.</small>
            <div class="actions">"#,
            f.rules.len()
        );
        for &(key, title, choices) in Filter::OPTIONS {
            let applicable = match key {
                "lock" | "expiry" | "passwordState" | "userActivity" => {
                    matches!(object_kind, "all" | "user")
                }
                "activity" => matches!(object_kind, "all" | "computer"),
                "presence" | "state" => object_kind != "group",
                _ => true,
            };
            let current = f.rules.get(key).copied().unwrap_or_default();
            if applicable || !current.is_empty() {
                select(out, key, title, current, choices);
            }
        }
        out.push_str("</div>");
        if object_kind != "group" {
            out.push_str("<small>La dernière connexion AD est une estimation répliquée. Les dates inconnues restent séparées. Elle ne mesure pas le dernier contact WAPT.</small>");
        }
        if r.delta.is_empty() {
            out.push_str("<small>La comparaison nécessite deux lectures complètes de la même recherche. Utilisez Actualiser.</small>");
        }
        out.push_str(r#"</details><div class="actions"><button type="submit" class="soft" data-op="filter">Filtrer</button></div></form><div class="between">"#);
        if !f.text.is_empty() || !f.facet.is_empty() || !f.column.is_empty() || !f.rules.is_empty()
        {
            out.push_str(r#"<button type="button" class="link" data-op="filter">Effacer les critères</button>"#);
        }
        if r.warning.is_empty() {
            out.push_str("<small>Ouvrez un nom pour consulter sa fiche.</small>");
        } else {
            out.push_str("<small>Lecture partielle. Les filtres portent uniquement sur les objets reçus. Une absence ici ne prouve pas une absence dans l’annuaire.</small>");
        }
        let start = pager(out, "page", f.page, rows.len());
        out.push_str("</div>");
        let columns = selection::Columns::for_list(r, &self.columns);
        self.selection_toolbar(index, out, r, &rows, start);
        selection::report::summary(out, r, &rows);
        columns.controls(out, &self.columns, columns_open);
        if rows.is_empty() {
            out.push_str("<p>Aucun résultat pour ce filtre.</p></section>");
            return;
        }
        out.push_str(r#"<div class="ws-scroll ad-results"><table><thead><tr><th class="ad-selection">Choix</th><th>Nom</th>"#);
        for (bit, title) in columns.choices {
            if columns.mask & bit != 0 && !title.is_empty() {
                let _ = write!(out, "<th>{title}</th>");
            }
        }
        out.push_str("</tr></thead><tbody>");
        for (i, link) in rows.iter().skip(start).take(SIZE) {
            let row = &r.rows[*i];
            let flag = if r.changed.contains(i) {
                r#"<span class="tag">Nouveau ou modifié</span>"#
            } else {
                ""
            };
            let picked = self.selection.contains(row);
            let name = label(row, "name");
            let _ = write!(
                out,
                r#"<tr{}><td class="ad-selection"><button class="{}" data-op="adPick" data-key="{i}" aria-pressed="{picked}" aria-label="Sélectionner {name}">{}</button></td>
                <td><button class="link" data-op="peek" data-key="{i}" title="{}">{name}</button>{flag}</td>"#,
                card(row, index, link, Some(("peek", i.to_string()))),
                if picked { "soft" } else { "outline" },
                if picked { "✓" } else { "○" },
                e(field(row, "dn"))
            );
            columns.cells(out, row, link);
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div><p>Le rapprochement utilise le parc actuellement visible. Un lien utilisateur signale un compte relevé par WAPT, sans indication de propriété du poste.</p></section>");
    }

    fn object_panel(&self, out: &mut String, index: &Index, row: &Value, response: &Value) {
        let detail = self.detail.is_some();
        let _ = write!(
            out,
            r#"<section class="card tint ad-card"><div class="between"{}><div><span class="caps">{} · {}</span><h2>{}</h2></div>
            <div class="actions"><button data-op="detail">{}</button>{}<button class="outline" data-op="close">Fermer la fiche</button></div></div>
            <p class="mono">{}</p><dl class="ws-grid">"#,
            card(
                row,
                index,
                &index.link(row),
                self.preview
                    .filter(|_| !detail)
                    .map(|i| ("peek", i.to_string()))
            ),
            kind(row),
            if detail { "Détail" } else { "Aperçu" },
            label(row, "name"),
            if detail {
                "Actualiser la fiche"
            } else {
                "Lire la fiche et les groupes"
            },
            crate::lien::button(row),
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
            let value = field(row, key);
            if !value.is_empty() {
                let dated = matches!(key, "changed" | "localDate");
                let shown = if dated { formats::text(value) } else { e(value) };
                let _ = write!(out, "<div><dt>{name}</dt><dd>{shown}</dd></div>");
            }
        }
        if field(row, "kind") != "group" {
            let _ = write!(
                out,
                "<div><dt>État du compte</dt><dd>{}</dd></div>",
                status(row)
            );
            if detail && field(row, "kind") == "user" {
                let lock = match row["locked"].as_bool() {
                    Some(true) => "Verrouillé",
                    Some(false) => "Non verrouillé",
                    None => "Indéterminé",
                };
                let _ = write!(out, "<div><dt>Verrouillage AD</dt><dd>{lock}</dd></div>");
                account_details(out, row);
                if let Some(date) = crate::directory::recovery::locked_since(row) {
                    let _ = write!(
                        out,
                        "<div><dt>Verrouillé depuis le</dt><dd>{}</dd></div>",
                        formats::text(&date)
                    );
                }
            }
        }
        if detail {
            if let Some(label) = row["groupType"]
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .and_then(crate::directory::group_lifecycle::group_label)
            {
                let _ = write!(out, "<div><dt>Groupe</dt><dd>{}</dd></div>", e(&label));
            }
            for (key, title) in [
                ("upn", "Identifiant principal"),
                ("mail", "Adresse de messagerie"),
                ("phone", "Téléphone"),
                ("title", "Fonction"),
                ("location", "Emplacement"),
                (
                    "manager",
                    if row["kind"] == "user" {
                        "Responsable"
                    } else {
                        "Gestionnaire"
                    },
                ),
                ("description", "Description"),
            ] {
                if key == "manager" && relations::target(field(row, key)).is_some() {
                    let _ = write!(
                        out,
                        r#"<div{}><dt>{title}</dt><dd><button class="link" data-op="findManager">{}</button></dd></div>"#,
                        linked(
                            "account",
                            "",
                            field(row, key),
                            Some(json!(["findManager"])),
                            None
                        ),
                        label(row, key)
                    );
                } else if !field(row, key).is_empty() {
                    let _ = write!(
                        out,
                        "<div><dt>{title}</dt><dd>{}</dd></div>",
                        label(row, key)
                    );
                }
            }
        }
        out.push_str("</dl>");
        warn(out, field(row, "localWarning"));
        // La page y ajoute la note gardée sur ce PC, si elle existe. Un ordinateur reconnu sans
        // ambiguïté dans WAPT partage la note de sa fiche de poste. « also » retrouve celle prise
        // avant ce lien.
        if matches!(field(row, "kind"), "user" | "computer") {
            let own = format!("{}:{}", field(row, "kind"), field(row, "id"));
            let host = match index.link(row).indices[..] {
                // Sans UUID sûr, la note n’aurait pas de clef. Elle reste sur l’objet de l’annuaire.
                [i] if field(row, "kind") == "computer" && index.eligible(i) => {
                    Some(format!("host:{}", field(&index.hosts[i], "uuid")))
                }
                _ => None,
            };
            let _ = match host {
                Some(host) => write!(
                    out,
                    r#"<div class="actions"><button class="outline" data-view="Traiter" data-key="{}" data-also="{}">Note et rappel…</button></div>"#,
                    e(&host),
                    e(&own)
                ),
                None => write!(
                    out,
                    r#"<div class="actions"><button class="outline" data-view="Traiter" data-key="{}">Note et rappel…</button></div>"#,
                    e(&own)
                ),
            };
        }
        if detail {
            access::field_rights(out, row);
        }
        if detail && matches!(field(row, "kind"), "user" | "computer") {
            delegation(out, row);
        }
        // Un compte verrouillé montre d’abord l’origine, puis le geste qui la suit et la dernière connexion.
        let locked = detail && row["locked"] == true;
        if locked {
            self.render_lockouts(out, index, row);
        }
        if let Some(object) = self.recovery_object() {
            let computer = object["kind"] == "computer";
            let enable = crate::directory::recovery::eligible("accountEnable", &object);
            let unlock =
                !computer && crate::directory::recovery::eligible("accountUnlock", &object);
            if enable || unlock {
                out.push_str(r#"<div class="actions">"#);
                if enable {
                    let kind = if computer {
                        "ordinateur"
                    } else {
                        "utilisateur"
                    };
                    let _ = write!(
                        out,
                        r#"<button class="outline" data-op="accountEnable">Réactiver le compte {kind}</button>"#
                    );
                }
                if unlock && row["localAfterReset"] == true {
                    out.push_str(r#"<button class="soft" data-op="accountUnlock">Après réinitialisation · déverrouiller ce compte…</button>"#);
                } else if unlock {
                    out.push_str(r#"<button class="outline" data-op="accountUnlock">Déverrouiller le compte utilisateur</button>"#);
                }
                out.push_str("</div><small>La confirmation concerne uniquement le compte Active Directory. Aucune session Windows ne sera déverrouillée.</small>");
            }
            if locked {
                self.render_logons(out, row);
            }
            access::delegation_panel(out, row, &response["acl"]);
            policy::panel(out, row);
            account_edit::reading::panel(out, row, &response["fieldRead"]);
            self.retirement_panel(out, false);
            self.edit_fields(out, row);
        }
        if field(row, "kind") != "group" {
            let link = index.link(row);
            let _ = write!(
                out,
                r#"<div class="actions"><strong>{}</strong>"#,
                e(&link.status(field(row, "kind")))
            );
            let login = if field(row, "kind") == "user" {
                account(field(row, "account"))
            } else {
                None
            };
            let evidence = login
                .as_ref()
                .and_then(|u| index.people.get(u))
                .unwrap_or(&link.indices);
            if let Some(name) = login.as_deref().filter(|_| !evidence.is_empty()) {
                let _ = write!(
                    out,
                    r#"<button class="soft" data-op="observed" data-key="{}">Toutes les observations · {}</button>"#,
                    e(name),
                    evidence.len()
                );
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
            observations_table(
                out,
                index,
                &evidence[..evidence.len().min(6)],
                login.as_deref(),
                &Filter::default(),
            );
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
            self.management_panel(out, row);
            self.queue_link_button(out);
            self.group_delete_button(out, row);
            if !locked {
                self.render_lockouts(out, index, row);
                self.render_logons(out, row);
            }
            self.object_history(out, row);
            self.timeline_panel(out);
            self.compare_detail(out, row);
            out.push_str(r#"<div class="actions"><button class="outline" data-op="saveCard">Conserver pour comparaison</button><button class="outline" data-op="deskPin">Épingler au dossier</button><button class="link" data-op="records">Ouvrir les relevés locaux</button></div>"#);
            self.desk.procedure_actions(out, row);
            let _ = write!(
                out,
                r#"<form class="actions"><label class="field fill"><span>Relations directes</span>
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
                out.push_str(r#"<div class="stack">"#);
                let doubt = field(row, if k == "groups" { "groupsDoubt" } else { "membersDoubt" });
                let note = if doubt == "hidden" {
                    "Liste non accessible au compte actif. Des liens peuvent exister."
                } else if row[partial] != false || !row[k].is_array() {
                    "Liste partielle ou indisponible dans ce périmètre."
                } else if doubt == "unproven" {
                    "Aucun lien visible. Le droit de lire cette liste n’a pas pu être établi."
                } else {
                    ""
                };
                directory_names(
                    out,
                    name,
                    note,
                    row[k]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .filter_map(|(i, v)| v.as_str().map(|s| (i, s)))
                        .filter(|(_, s)| !s.trim().is_empty() && fold(s).contains(&needle)),
                    Some((
                        if k == "groups" {
                            "findGroup"
                        } else {
                            "findMember"
                        },
                        (row["kind"] == "group") == (k == "members"),
                    )),
                );
                out.push_str("</div>");
            }
            out.push_str("</div>");
            self.nested_panel(out, row);
        }
        out.push_str("</section>")
    }

    fn compare_detail(&self, out: &mut String, row: &Value) {
        let reference = self.pair[0].as_ref();
        out.push_str("<details><summary>Comparer les groupes directs");
        if let Some(a) = reference {
            let _ = write!(out, " · Référence A · {}", label(a, "name"));
        }
        out.push_str(r#"</summary><p>Choisissez une référence puis ouvrez le détail d’un autre compte du même type. La comparaison porte sur les groupes directs visibles, sans calcul ni copie de droits.</p><div class="actions">"#);
        for (i, k) in ["A", "B"].iter().enumerate() {
            let name = match &self.pair[i] {
                Some(r) => format!("Remplacer {k} · {}", label(r, "name")),
                None if i == 0 => "Définir comme référence A".into(),
                None => "Choisir pour B".into(),
            };
            let _ = write!(
                out,
                r#"<button class="outline" data-op="compare{k}">{name}</button>"#
            );
        }
        if reference.is_some() {
            out.push_str(r#"<button class="link" data-op="forgetA">Retirer la référence</button>"#);
        }
        out.push_str("</div>");
        if let Some(a) = reference.filter(|a| {
            matches!(field(row, "kind"), "user" | "computer")
                && a["kind"] == row["kind"]
                && !field(a, "id").eq_ignore_ascii_case(field(row, "id"))
                && field(a, "dn").to_lowercase() != field(row, "dn").to_lowercase()
        }) {
            let _ = write!(
                out,
                r#"<p>Référence A · {} · {}<br><span class="mono">{}</span></p>
                <p>Fiche ouverte B · {} · {}</p>"#,
                label(a, "name"),
                formats::cell(field(a, "localDate")),
                label(a, "dn"),
                label(row, "name"),
                formats::cell(field(row, "localDate"))
            );
            group_differences(out, a, row);
        }
        out.push_str("</details>");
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
                    formats::cell(field(item, "localDate"))
                );
                if self.pair[1 - i].is_none() && uncertain(item, "groups") {
                    warn(out,"Groupes partiels ou indisponibles. L’absence d’un groupe reste à confirmer.")
                }
            } else {
                out.push_str(if i == 0 {
                    "<p>Dans une fiche détaillée, cliquez sur « Définir comme référence A ».</p>"
                } else {
                    "<p>Dans une fiche détaillée, cliquez sur « Choisir pour B ».</p>"
                });
            }
            out.push_str("</div>")
        }
        out.push_str("</div>");
        if let [Some(a), Some(b)] = &self.pair {
            group_differences(out, a, b);
            access::comparison(out, a, b);
        }
        out.push_str("</section>");
    }

    fn users_panel(&self, out: &mut String, index: &Index, selected: &[usize]) {
        out.push_str(r#"<section class="card"><div class="between"><h2>Comptes observés sur le parc</h2><span class="tag">WAPT et inventaires WMI</span></div>"#);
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
            index.evidence.iter().filter(|v| v.shared).count(),
            "Postes partagés",
        );
        metric(
            out,
            index.evidence.iter().filter(|v| v.conflict).count(),
            "Écarts WAPT et WMI",
        );
        metric(
            out,
            index.evidence.iter().filter(|v| v.rows.is_empty()).count(),
            "Postes sans utilisateur indiqué",
        );
        out.push_str("</div><p>Les inventaires peuvent être décalés. Une observation ne prouve ni la présence actuelle ni l’affectation du poste. Cliquez sur un poste pour ouvrir sa fiche WAPT ou sur un compte pour retrouver ses observations.</p>");
        let f = &self.observations;
        let rows = self.visible_observations(index, selected);
        let login = self.observed_login.as_deref();
        if let Some(name) = login {
            let _ = write!(
                out,
                r#"<div class="actions"><span class="tag">Compte exact · {}</span><button class="soft" data-op="prefillUser"{}>Rechercher le compte dans l’annuaire</button><button class="link" data-op="observeFilter">Effacer les filtres</button></div>"#,
                e(name),
                disabled(!index.people.contains_key(name))
            );
            if f.selected {
                out.push_str(r#"<div class="actions"><span class="tag">Observations limitées à la sélection WAPT</span><button class="link" data-op="observeDetach">Retirer le filtre de sélection pour ce compte</button></div>"#);
            }
        }
        let _ = write!(
            out,
            r#"<form class="actions"><label class="field grow"><span>Recherche locale</span>
             <input name="filter" type="search" maxlength="200" placeholder="Poste, compte, site, modèle ou unité" value="{}"></label>"#,
            e(&f.text)
        );
        if login.is_some() {
            out.push_str(r#"<input type="hidden" name="exact" value="1">"#)
        }
        select(
            out,
            "facet",
            "Situation",
            &f.facet,
            &[
                ("", "Toutes les situations"),
                ("connected", "Connexion relevée par WAPT"),
                ("last", "Historique de connexion"),
                ("wmi", "Compte relevé par WMI"),
                ("wmiEmpty", "WMI lu sans compte"),
                ("legacy", "Relevé sans source précise"),
                ("conflict", "Écart entre WAPT et WMI"),
                ("unmatched", "Compte non rapproché"),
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
        let count = rows
            .iter()
            .filter(|i| index.transferable(**i, f, login))
            .count();
        let _ = write!(
            out,
            r#"<button class="gradient" data-op="focusObservations"{}>Afficher dans Postes · {count}</button></div>"#,
            disabled(count == 0)
        );
        if count < rows.len() {
            warn(
                out,
                "Les identités incertaines, les sources contradictoires et les liens uniquement historiques restent hors transfert.",
            )
        }
        observations_table(
            out,
            index,
            &rows[start..(start + SIZE).min(rows.len())],
            login,
            f,
        );
        out.push_str("</section>");
    }
    fn archive_panel(&self, out: &mut String, index: &Index) {
        let mut rows = self.archived();
        self.archive_scope(out, &mut rows);
        let mut alerts = String::new();
        self.archived_alerts(&mut alerts, &mut rows);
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
        out.push_str(&alerts);
        out.push_str(r#"<button class="soft" data-op="archiveFilter">Filtrer</button></form>
            <small class="ad-summary">Un compte peut cumuler plusieurs alertes. Seule sa dernière apparition dans les recherches de cette session est comptée. Vérifiez la date avant toute intervention.</small>"#);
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
                r#"<tr{}><td><button class="link" data-op="archiveRow" data-key="{i}/{j}" title="{}">{}</button></td>
                <td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>"#,
                card(row, index, &index.link(row), Some(("archiveRow", format!("{i}/{j}")))),
                label(row, "dn"),
                label(row, "name"),
                kind(row),
                label(row, "account"),
                account_status(row),
                formats::text(&r.when)
            );
        }
        out.push_str("</tbody></table></div></section>");
    }

    fn history_panel(&self, out: &mut String) {
        self.timings.panel(out);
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
                <td><button class="link" data-op="historyItem" data-key="{i}"{}>Ouvrir</button></td></tr>"#,
                formats::text(&r.when),
                e(&b.dn),
                e(&b.name),
                scope(r),
                r.rows.len(),
                if r.warning.is_empty() {
                    ""
                } else {
                    "· Partiel"
                },
                ldap_marker(r)
            );
        }
        out.push_str("</tbody></table></div></section>");
    }
}
