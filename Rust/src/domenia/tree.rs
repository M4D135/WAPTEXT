//! L’arbre est propre à une session. Seule l’ouverture initiale d’une branche
//! ou son actualisation explicite demande les enfants directs à l’annuaire.
//! Le DN original reste intact, y compris les virgules et octets échappés.
use super::*;

impl State {
    pub(super) fn live_branch(&self, id: usize) -> Result<&Branch, String> {
        self.branches.get(id).filter(|b| b.live).ok_or_else(|| {
            "Branche absente du dernier relevé. Relisez son parent avant de poursuivre.".into()
        })
    }

    pub(super) fn load_children(&mut self, node: usize, read: &mut Read) -> Result<(), String> {
        let dn = &self.live_branch(node)?.dn;
        let reply = read(&json!({"action":"DirectoryBrowse","op":"tree","base":dn}))?;
        let base = field(&reply, "base").to_owned();
        let (values, warning) = rows(reply, "tree", dn)?;
        let mut previous = BTreeMap::new();
        for &id in self.branches[node].children.iter().flatten() {
            previous.insert(self.branches[id].dn.to_lowercase(), id);
        }
        // Préparer le niveau entier avant de toucher aux branches déjà affichées.
        // Un même DN avec un nouveau GUID est une autre unité, sans ses favoris.
        let mut next = Vec::new();
        let mut names = BTreeSet::new();
        for row in values {
            let path = field(&row, "dn");
            let name = field(&row, "name");
            let guid = field(&row, "id");
            let lookup = path.to_lowercase();
            let (_, parent) = crate::directory::split_dn(path).ok_or(INVALID)?;
            if name.is_empty()
                || !parent.eq_ignore_ascii_case(&base)
                || !names.insert(lookup.clone())
            {
                return Err(INVALID.into());
            }
            let container = field(&row, "kind") == "container";
            let existing = previous.get(&lookup).copied().filter(|&id| {
                let b = &self.branches[id];
                b.guid.eq_ignore_ascii_case(guid) && b.container == container
            });
            if existing.is_some() {
                previous.remove(&lookup);
            }
            next.push((
                existing,
                Branch {
                    name: name.to_owned(),
                    dn: path.to_owned(),
                    guid: guid.to_owned(),
                    container,
                    parent: node,
                    live: true,
                    ..Branch::default()
                },
            ));
        }
        next.sort_by_cached_key(|(_, b)| (fold(&b.name), b.dn.to_lowercase()));
        let mut removed = previous.into_values().collect::<Vec<_>>();
        while let Some(id) = removed.pop() {
            let b = &mut self.branches[id];
            b.live = false;
            b.expanded = false;
            removed.extend(b.children.take().unwrap_or_default());
            self.pins.remove(&id);
        }
        let mut children = Vec::with_capacity(next.len());
        for (old, branch) in next {
            let id = if let Some(id) = old {
                self.branches[id].name = branch.name;
                self.branches[id].dn = branch.dn;
                id
            } else {
                self.branches.push(branch);
                self.branches.len() - 1
            };
            children.push(id);
        }
        let b = &mut self.branches[node];
        b.expanded = !children.is_empty();
        b.children = Some(children);
        b.warning = warning;
        b.read = stamp();
        Ok(())
    }

    // Les parents sont créés avant les enfants. Un passage remontant conserve
    // le contexte des résultats, sans altérer l’état de dépliage enregistré.
    pub(super) fn visible_tree(&self) -> Vec<(usize, usize)> {
        let expanded = !self.tree_filter.is_empty();
        let mut kept = vec![!expanded; self.branches.len()];
        if expanded {
            let terms = fold(&self.tree_filter);
            for (id, b) in self.branches.iter().enumerate().skip(1).rev() {
                if !b.live {
                    continue;
                }
                let name = fold(&b.name);
                if kept[id] || terms.split_whitespace().all(|word| name.contains(word)) {
                    kept[id] = true;
                    kept[b.parent] = true;
                }
            }
        }
        let mut result = Vec::new();
        let mut stack = vec![(0, 0)];
        while let Some((id, depth)) = stack.pop() {
            let b = &self.branches[id];
            if id != 0 {
                result.push((id, depth));
            }
            if expanded || b.expanded {
                if let Some(children) = &b.children {
                    stack.extend(
                        children
                            .iter()
                            .rev()
                            .filter(|&&i| kept[i])
                            .map(|&i| (i, depth + 1)),
                    );
                }
            }
        }
        result
    }

    fn locate(&mut self, id: usize) {
        self.tree_page = self
            .visible_tree()
            .iter()
            .position(|&(i, _)| i == id)
            .unwrap_or(0)
            / SIZE;
    }

    pub(super) fn reveal(&mut self, id: usize) {
        if self.live_branch(id).is_err() {
            return;
        }
        self.tree_filter.clear();
        let mut cursor = id;
        while cursor != 0 {
            cursor = self.branches[cursor].parent;
            self.branches[cursor].expanded = true;
        }
        self.locate(id);
    }

    pub(super) fn navigate_tree(
        &mut self,
        op: &str,
        input: &Value,
        read: &mut Read,
    ) -> Result<(), String> {
        match op {
            "tree" => {
                self.load_children(self.branch, read)?;
                self.reveal(self.branch);
            }
            "treeToggle" => {
                let id = key(input)?;
                let b = self.live_branch(id)?;
                if b.children.is_none() {
                    self.load_children(id, read)?;
                } else {
                    self.branches[id].expanded = !b.expanded;
                }
                self.reveal(id);
            }
            "treeFold" => {
                for (id, b) in self.branches.iter_mut().enumerate() {
                    b.expanded = id == 0 && b.children.as_ref().is_some_and(|c| !c.is_empty());
                }
                self.tree_filter.clear();
                self.tree_page = 0;
            }
            "treeReveal" => self.reveal(self.branch),
            "treePage" => self.tree_page = key(input)?,
            "treeFilter" => {
                self.tree_page = 0;
                self.tree_filter = field(input, "filter").chars().take(128).collect();
            }
            "branch" => {
                let id = key(input)?;
                self.live_branch(id)?;
                if self.branch != id {
                    self.close();
                    self.position = None;
                    self.trail = related::Trail::default();
                    self.branch = id;
                }
                self.reveal(id);
                self.tab = "search";
            }
            _ => return Err(STALE.into()),
        }
        Ok(())
    }
}

use crate::studio::escape as e;

/// Ce que la console sait du contenu d’une unité, avec la date de lecture.
pub(super) fn reading_state(b: &Branch) -> String {
    let Some(children) = b.children.as_ref().filter(|_| b.live) else {
        return "Sous-unités non lues".into();
    };
    format!(
        "Sous-unités lues le {} · {}",
        crate::formats::text(&b.read),
        match (b.warning.is_empty(), children.len()) {
            (false, _) => "liste partielle".into(),
            (_, 0) => "aucune visible".to_owned(),
            (_, n) => format!("{n}, liste complète"),
        }
    )
}

impl State {
    /// Unité portée par une ligne de l’arbre, un favori ou le fil d’Ariane.
    fn unit(&self, id: usize) -> String {
        let b = &self.branches[id];
        crate::studio::target(&json!({
            "on": "ou", "key": id.to_string(), "name": b.name, "dn": b.dn,
            "type": if id == 0 { "root" } else if b.container { "container" } else { "unit" },
            "live": b.live, "pinned": self.pins.contains(&id), "create": group_lifecycle::creatable(b),
        }))
    }

    fn branch_link(&self, out: &mut String, id: usize, favorite: bool) {
        let b = &self.branches[id];
        let class = if id == self.branch { "soft" } else { "link" };
        let parent = if favorite && b.parent != 0 {
            format!(" · {}", e(&self.branches[b.parent].name))
        } else {
            String::new()
        };
        let _ = write!(
            out,
            r#"<button class="{class}"{} data-op="branch" data-key="{id}" title="{}"{}>{}{parent}</button>"#,
            self.unit(id),
            e(&b.dn),
            if b.live { "" } else { " disabled" },
            e(&b.name)
        );
    }

    fn tree_row(
        &self,
        out: &mut String,
        id: usize,
        level: usize,
        first: bool,
        filtered_open: bool,
    ) {
        let b = &self.branches[id];
        let filtered = !self.tree_filter.is_empty();
        let selected = id == self.branch;
        let open = if filtered { filtered_open } else { b.expanded };
        let mut aria = String::new();
        let _ = write!(
            out,
            r#"<div class="ad-item" role="presentation"{}>"#,
            self.unit(id)
        );
        for _ in 0..level.min(6) {
            out.push_str(r#"<span class="ad-indent"></span>"#);
        }
        let name = e(&b.name);
        if b.children.as_ref().is_some_and(Vec::is_empty) || filtered {
            out.push_str(r#"<span class="ad-spacer"></span>"#);
        } else {
            let (action, arrow) = if open {
                ("Replier", "▾")
            } else {
                ("Déplier", "▸")
            };
            let _ = write!(
                out,
                r#"<button class="link ad-toggle" data-op="treeToggle" data-key="{id}" tabindex="-1" aria-label="{action} {name}">{arrow}</button>"#
            );
            aria = format!(r#" aria-expanded="{open}""#);
        }
        let tag = if id == 0 {
            "Racine"
        } else if b.container {
            "CN"
        } else {
            "OU"
        };
        let _ = write!(
            out,
            r#"<button class="ad-unit link" role="treeitem" aria-level="{}" aria-selected="{selected}"{aria} tabindex="{}" data-op="branch" data-key="{id}" title="{}"><span class="ad-kind">{tag}</span><span class="ad-name">{name}</span>"#,
            level + 1,
            if first { 0 } else { -1 },
            e(&b.dn)
        );
        if self.pins.contains(&id) {
            out.push_str(r#"<span title="Favori">★</span>"#)
        }
        if let Some(items) = &b.children {
            let mark = if b.warning.is_empty() { "" } else { "+" };
            let _ = write!(
                out,
                r#"<small title="Sous-unités lues">{}{mark}</small>"#,
                items.len()
            );
        }
        out.push_str("</button></div>");
        if !b.warning.is_empty() {
            let _ = write!(out, r#"<p class="ws-alert">{}</p>"#, e(&b.warning));
        }
    }

    pub(super) fn tree_panel(&self, out: &mut String) {
        let current = &self.branches[self.branch];
        let flat = self.visible_tree();
        let mut pages = String::new();
        let start = super::render::pager(&mut pages, "treePage", self.tree_page, flat.len());
        let shown = flat.iter().skip(start).take(SIZE);
        let selected_visible = self.branch == 0 || shown.clone().any(|&(i, _)| i == self.branch);
        out.push_str(
            r#"<section class="card ad-browser"><div class="between"><h2>Arborescence</h2>"#,
        );
        if current.live {
            let label = if current.children.is_some() {
                "Actualiser cette branche"
            } else {
                "Charger les sous-unités"
            };
            let _ = write!(
                out,
                r#"<button class="soft" data-op="tree">{label}</button>"#
            );
        }
        out.push_str(r#"</div><div class="actions ad-trail" aria-label="Unité sélectionnée">"#);
        let mut trail = vec![self.branch];
        while let Some(&node) = trail.last().filter(|n| **n != 0) {
            trail.push(self.branches[node].parent);
        }
        for (i, &id) in trail.iter().rev().enumerate() {
            if i > 0 {
                out.push_str("<small>›</small>");
            }
            self.branch_link(out, id, false);
        }
        out.push_str("</div>");
        if !self.pins.is_empty() {
            out.push_str(r#"<div class="actions ad-pins"><span class="caps">Favoris</span>"#);
            for &id in &self.pins {
                self.branch_link(out, id, true);
            }
            out.push_str("</div>");
        }
        let loaded = self.branches.iter().skip(1).filter(|b| b.live).count();
        if self.branches[0].children.is_some() {
            let _ = write!(
                out,
                r#"<form class="actions ad-filter"><label class="field fill"><span>Filtrer les branches déjà lues · {loaded}</span><input type="search" name="filter" value="{}" maxlength="128" placeholder="Nom d’unité ou de conteneur" autocomplete="off"></label><button class="soft" data-op="treeFilter">Filtrer</button></form>"#,
                e(&self.tree_filter)
            );
        }
        out.push_str(r#"<div class="ws-scroll ad-tree" role="tree" aria-label="Unités et conteneurs de l’annuaire">"#);
        self.tree_row(
            out,
            0,
            0,
            self.branch == 0 || !selected_visible,
            !flat.is_empty(),
        );
        for &(id, level) in shown {
            self.tree_row(out, id, level, id == self.branch, false);
        }
        out.push_str("</div>");
        out.push_str(&pages);
        if !self.tree_filter.is_empty() {
            let _ = write!(
                out,
                r#"<div class="between"><small>{} branches avec leurs parents</small><button class="link" data-op="treeReveal">Effacer le filtre</button></div>"#,
                flat.len()
            );
        }
        if !current.live {
            out.push_str(r#"<p class="ws-alert">Cette branche ne figure plus dans le dernier relevé. Sélectionnez une branche disponible.</p>"#);
        } else if !selected_visible && self.tree_filter.is_empty() {
            out.push_str(r#"<button class="link" data-op="treeReveal">Retrouver l’unité sélectionnée</button>"#);
        }
        if current.children.as_ref().is_some_and(Vec::is_empty) && current.warning.is_empty() {
            out.push_str("<small>Aucune sous-unité visible. Les objets de cette branche restent consultables.</small>");
        }
        if loaded > 0 {
            out.push_str(r#"<div class="between"><button class="link" data-op="treeFold">Replier les niveaux</button>"#);
            if self.branch != 0 && current.live {
                let act = if self.pins.contains(&self.branch) {
                    "Retirer des favoris"
                } else {
                    "Épingler cette unité"
                };
                let _ = write!(out, r#"<button class="link" data-op="pin">{act}</button>"#);
            }
            out.push_str("</div>");
        }
        let _ = write!(out, r#"<p class="ad-fresh">{}</p>"#, reading_state(current));
        out.push_str("<small>La flèche ouvre un niveau. Le nom choisit le périmètre de recherche.</small></section>");
    }
}
