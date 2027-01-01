//! Navigation d’une fiche à l’autre : l’équipe d’un responsable, ce qui est
//! confié à un groupe, puis le retour à la fiche ou à la liste de départ.
use super::*;
use crate::directory::{group_lifecycle::guid, UNITS};
use crate::studio::escape as e;

/// Fiches quittées gardées pour le retour.
const TRAIL: usize = 20;

struct Step {
    kind: String,
    id: String,
    name: String,
    /// Liste déjà lue sur cette fiche. Elle revient avec sa date.
    lists: [Value; 2],
}
/// Chemin suivi depuis la dernière liste cherchée.
#[derive(Default)]
pub(super) struct Trail {
    cards: Vec<Step>,
    list: Option<(u64, selection::Selection)>,
}

/// Panneau : clé dans la fiche, opération et question envoyée au lecteur natif.
#[derive(Clone, Copy)]
struct Panel {
    store: &'static str,
    op: &'static str,
    key: &'static str,
    kind: &'static str,
}
const TEAM: Panel = Panel { store: "team", op: "adTeam", key: "team", kind: "user" };
const USES: Panel = Panel { store: "uses", op: "adGroupUse", key: "uses", kind: "group" };

/// Ce que la console ne lit pas. Une absence dans le panneau ne dit rien d’eux.
const UNSEEN: &[&str] = &[
    "Partages de fichiers et droits sur les dossiers",
    "Imprimantes",
    "Applications, sites internes et licences",
    "Groupes locaux et services des postes et des serveurs",
    "Filtrage des stratégies de groupe",
    "Messagerie",
    "Objets hors de la branche lue et autres domaines",
];

fn checked(mut reply: Value, row: &Value, panel: Panel, base: &str, units: &[Value]) -> Data {
    let name = |v: &Value, key: &str| field(v, key).to_lowercase();
    if reply["op"] != "related"
        || reply["key"] != panel.key
        || ["id", "dn"].iter().any(|k| name(&reply, k) != name(row, k))
        || !base.is_empty() && name(&reply, "base") != base.to_lowercase()
        || !reply["limited"].is_boolean()
        || !reply["unknown"].is_u64()
    {
        return Err(INVALID.into());
    }
    let mut seen = BTreeSet::new();
    let rows = reply["rows"].as_array().filter(|v| v.len() <= 500).ok_or(INVALID)?;
    for item in rows {
        let kind = field(item, "kind");
        let expected = if panel.key == TEAM.key {
            kind == "user"
        } else {
            matches!(kind, "ou" | "container" | "computer" | "group")
        };
        if !expected
            || field(item, "name").is_empty()
            || !crate::directory::branch_in_scope(field(item, "dn"))
            || !guid(field(item, "id"))
            || !seen.insert(name(item, "id"))
        {
            return Err(INVALID.into());
        }
    }
    let list = reply["units"].as_array().ok_or(INVALID)?;
    if list.len() != units.len()
        || list.iter().zip(units).any(|(got, sent)| {
            got["dn"] != sent["dn"]
                || name(got, "id") != name(sent, "id")
                || !matches!(field(got, "state"), "direct" | "inherited" | "denied" | "none" | "unreadable")
        })
    {
        return Err(INVALID.into());
    }
    reply["when"] = json!(stamp());
    Ok(reply)
}

impl State {
    /// Une liste s’ouvre : le chemin repart de là. Une fiche liée s’ouvre : la
    /// fiche et la liste quittées restent à portée.
    pub(super) fn leave(&mut self, single: bool) {
        if !single {
            self.trail = Trail::default();
            return;
        }
        if let Some(step) = self.step() {
            self.trail.cards.push(step);
            if self.trail.cards.len() > TRAIL {
                self.trail.cards.remove(0);
            }
        }
        if let Some(seq) = self.current().filter(|r| !r.single()).map(|r| r.seq) {
            self.trail.list = Some((seq, std::mem::take(&mut self.selection)));
        }
    }

    fn step(&self) -> Option<Step> {
        let row = self.detail.as_ref()?;
        Some(Step {
            kind: field(row, "kind").into(),
            id: field(row, "id").into(),
            name: field(row, "name").into(),
            lists: [row[TEAM.store].clone(), row[USES.store].clone()],
        })
    }

    /// Rouvre une fiche par son identifiant, sans changer l’unité choisie.
    fn reopen(&mut self, kind: &str, id: &str, read: &mut Read) -> Result<(), String> {
        let request = json!({"action":"DirectoryBrowse","op":"identity","id":id,"kind":kind});
        self.search(request, read, false, None)?;
        self.preview = Some(0);
        self.details(read)
    }

    pub(super) fn card_back(&mut self, read: &mut Read) -> Result<(), String> {
        // Le chemin attend de côté : cette ouverture est un retour, pas une étape.
        let mut trail = std::mem::take(&mut self.trail);
        let Some(back) = trail.cards.pop() else {
            self.trail = trail;
            return Err(STALE.into());
        };
        if let Err(reason) = self.reopen(&back.kind, &back.id, read) {
            trail.cards.push(back);
            self.trail = trail;
            return Err(reason);
        }
        self.trail = trail;
        if let Some(row) = self.detail.as_mut() {
            for (panel, list) in [TEAM, USES].into_iter().zip(back.lists) {
                if field(&list, "dn").eq_ignore_ascii_case(field(row, "dn")) {
                    row[panel.store] = list;
                }
            }
        }
        Ok(())
    }

    pub(super) fn card_list(&mut self) -> Result<(), String> {
        let seq = self.trail.list.as_ref().ok_or(STALE)?.0;
        let position = self
            .history
            .iter()
            .position(|r| r.seq == seq)
            .ok_or("Cette liste n’est plus en mémoire. Relancez la recherche.")?;
        let list = std::mem::take(&mut self.trail).list.ok_or(STALE)?;
        let past = self.history[position].past;
        self.position(position, past)?;
        self.selection = list.1;
        Ok(())
    }

    /// Unités relues pour un groupe : l’unité choisie, ses parents, puis les
    /// autres unités déjà chargées dans l’arbre.
    fn known_units(&self) -> Vec<Value> {
        let mut order = Vec::new();
        let mut node = self.branch;
        while node != 0 {
            order.push(node);
            node = self.branches[node].parent;
        }
        order.extend(1..self.branches.len());
        let mut seen = BTreeSet::new();
        order
            .into_iter()
            .filter(|i| seen.insert(*i))
            .filter_map(|i| self.branches.get(i))
            .filter(|b| b.live && !b.container && guid(&b.guid))
            .map(|b| json!({"dn":b.dn,"id":b.guid}))
            .collect()
    }

    pub(super) fn related_action(&mut self, op: &str, input: &Value, read: &mut Read) -> Result<(), String> {
        let panel = if op == TEAM.op { TEAM } else { USES };
        let key = field(input, "key");
        let size = input.as_object().map_or(0, |o| o.len());
        self.recovery_object().ok_or(REREAD)?;
        let row = self.detail.as_ref().filter(|r| r["kind"] == panel.kind).ok_or(REREAD)?;
        if key.is_empty() || key == "read" {
            // Le seul choix de la page : l’unité choisie ou tout le périmètre.
            let base = match (field(input, "extent"), size) {
                ("branch", 2 | 3) => self.live_branch(self.branch)?.dn.clone(),
                ("all", 2 | 3) => String::new(),
                ("", 1 | 2) => self.live_branch(self.branch)?.dn.clone(),
                _ => return Err(STALE.into()),
            };
            let mut request = json!({"action":"DirectoryBrowse","op":"related","key":panel.key,
                "kind":panel.kind,"dn":row["dn"],"id":row["id"],"base":base});
            let mut units = Vec::new();
            let mut left = 0;
            if panel.key == USES.key {
                units = self.known_units();
                left = units.len().saturating_sub(UNITS);
                units.truncate(UNITS);
                request["units"] = json!(units);
            }
            let row = row.clone();
            let mut reply = checked(read(&request)?, &row, panel, &base, &units)?;
            reply["left"] = json!(left);
            self.detail.as_mut().ok_or(STALE)?[panel.store] = reply;
            return Ok(());
        }
        let list = &row[panel.store];
        if size != 2 || !list["rows"].is_array() {
            return Err(STALE.into());
        }
        if let Some((group, i)) = key.split_once('/') {
            let store = match group {
                "open" => "rows",
                "unit" => "units",
                _ => return Err(STALE.into()),
            };
            let target = list[store].get(i.parse::<usize>().map_err(|_| STALE)?).ok_or(STALE)?.clone();
            let kind = field(&target, "kind");
            if store == "units" || matches!(kind, "ou" | "container") {
                return self.open_unit(&target, read);
            }
            return self.reopen(kind, field(&target, "id"), read);
        }
        if key != "close" {
            return Err(STALE.into());
        }
        self.detail.as_mut().ok_or(STALE)?[panel.store] = Value::Null;
        Ok(())
    }

    /// Choisit l’unité dans l’arbre après avoir vérifié son chemin et son identité.
    fn open_unit(&mut self, unit: &Value, read: &mut Read) -> Result<(), String> {
        let entry = json!({"request":{"base":unit["dn"]},"baseId":unit["id"]});
        let id = self.saved_branch(&entry, read)?;
        self.leave(true);
        self.close();
        self.position = None;
        self.branch = id;
        self.reveal(id);
        Ok(())
    }

    /// Retour à la fiche quittée, puis à la liste cherchée.
    pub(super) fn trail_buttons(&self, out: &mut String) {
        if let Some(step) = self.trail.cards.last() {
            let _ = write!(
                out,
                r#"<button class="outline ad-back" data-op="adCardBack">Revenir à {}</button>"#,
                e(&step.name)
            );
        }
        if self.trail.list.is_some() {
            out.push_str(r#"<button class="outline ad-back" data-op="adCardList">Revenir à la liste</button>"#);
        }
    }

    fn extent(&self, out: &mut String, row: &Value, panel: Panel, title: &str) {
        // Le choix affiché reste celui de la liste déjà lue.
        let whole = field(&row[panel.store], "base").eq_ignore_ascii_case(&crate::enterprise::active().scope);
        let b = &self.branches[self.branch];
        out.push_str(r#"<form class="actions"><label class="field"><span>Chercher dans</span><select name="extent">"#);
        if self.branch != 0 {
            let _ = write!(out, r#"<option value="branch">{} et ses sous-unités</option>"#, e(&b.name));
        }
        let _ = write!(
            out,
            r#"<option value="all"{}>Tout le périmètre</option></select></label><button class="outline" data-op="{}" data-key="read">{title}</button></form>"#,
            if whole { " selected" } else { "" },
            panel.op
        );
    }

    pub(super) fn team_panel(&self, out: &mut String, row: &Value) {
        if row["kind"] != TEAM.kind || self.recovery_object().is_none() {
            return;
        }
        out.push_str(r#"<section class="ad-team"><h3>Équipe</h3><small>Comptes dont cette personne est le responsable déclaré.</small>"#);
        self.extent(out, row, TEAM, "Voir l’équipe");
        let list = &row[TEAM.store];
        if let Some(rows) = list["rows"].as_array() {
            reading(out, list, rows.len(), ["compte direct", "comptes directs"]);
            if rows.is_empty() {
                out.push_str("<p>Aucun compte visible dans cette lecture.</p>");
            }
            table(out, list, rows, TEAM, "Équipe directe");
            out.push_str("<small>Un compte dont le responsable n’est pas lisible n’apparaît pas ici.</small>");
        }
        out.push_str("</section>");
    }

    pub(super) fn uses_panel(&self, out: &mut String, row: &Value) {
        if row["kind"] != USES.kind || self.recovery_object().is_none() {
            return;
        }
        let list = &row[USES.store];
        let _ = write!(
            out,
            r#"<details class="ad-group-use"{}><summary>À quoi sert ce groupe</summary><p>Ce que l’annuaire montre avec le compte actif. Une liste vide ne prouve pas que le groupe ne sert plus.</p>"#,
            if list["rows"].is_array() { " open" } else { "" }
        );
        let parents: Vec<_> = row["groups"].as_array().into_iter().flatten().filter_map(Value::as_str).enumerate().collect();
        let _ = write!(
            out,
            "<h4>Groupes parents · {} {}</h4>",
            parents.len(),
            facts::cover(facts::coverage(row, "groups"))
        );
        if parents.is_empty() {
            out.push_str("<p>Aucun groupe parent visible.</p>");
        } else {
            out.push_str("<ul>");
            for (i, dn) in parents {
                let Some((name, _)) = relations::target(dn) else {
                    let _ = write!(out, "<li>{}</li>", e(dn));
                    continue;
                };
                let _ = write!(
                    out,
                    r#"<li><button class="link" data-op="findGroup" data-key="{i}">{}</button> <small>{}</small></li>"#,
                    e(&name),
                    e(&facts::place(dn))
                );
            }
            out.push_str("</ul>");
        }
        out.push_str("<h4>Comptes dont c’est le groupe principal</h4>");
        match row["primaryMembers"]["rows"].as_array() {
            Some(rows) => {
                let scan = &row["primaryMembers"];
                let part = scan["limited"] == true || scan["unknown"].as_u64() != Some(0);
                let _ = write!(
                    out,
                    "<p>{} visibles · lu le {}{}</p>",
                    rows.len(),
                    crate::formats::text(field(scan, "when")),
                    if part { " · lecture partielle" } else { "" }
                );
            }
            None => out.push_str("<p>Non examinés. Utilisez « Lire les membres par groupe principal ».</p>"),
        }
        out.push_str("<h4>Objets confiés à ce groupe et droits sur les unités</h4>");
        self.extent(out, row, USES, "Chercher les usages visibles");
        if let Some(rows) = list["rows"].as_array() {
            reading(out, list, rows.len(), ["objet dont ce groupe est le gestionnaire", "objets dont ce groupe est le gestionnaire"]);
            if rows.is_empty() {
                out.push_str("<p>Aucun objet visible dans cette lecture.</p>");
            }
            table(out, list, rows, USES, "Objets confiés à ce groupe");
            delegated(out, list);
        }
        out.push_str(r#"<h4>Non examiné</h4><ul class="ad-unseen">"#);
        for what in UNSEEN {
            let _ = write!(out, "<li>{what} · non examiné</li>");
        }
        out.push_str("</ul></details>");
    }
}

/// Date, étendue et réserves de la lecture.
fn reading(out: &mut String, list: &Value, count: usize, what: [&str; 2]) {
    let unknown = list["unknown"].as_u64().unwrap_or(0);
    let partial = list["limited"] == true || unknown > 0;
    let base = field(list, "base");
    let place = if base.eq_ignore_ascii_case(&crate::enterprise::active().scope) {
        "Tout le périmètre".into()
    } else {
        let name = relations::segment(base);
        format!("{name} et ses sous-unités")
    };
    let _ = write!(
        out,
        r#"<div class="between"><p role="status"><strong>{count}</strong> {} · {} · lu le {} {}</p><button class="link" data-op="{}" data-key="close">Fermer la liste</button></div>"#,
        what[usize::from(count > 1)],
        e(&place),
        crate::formats::text(field(list, "when")),
        facts::cover(if partial { ("partial", "Liste partielle") } else { ("full", "Lecture terminée") }),
        if list["key"] == TEAM.key { TEAM.op } else { USES.op }
    );
    if partial {
        let mut why = Vec::new();
        if list["limited"] == true {
            why.push("Limite de 500 lignes atteinte. Choisissez une unité plus petite.".to_owned());
        }
        if unknown > 0 {
            why.push(if unknown == 1 {
                "Un objet écarté, son lien n’a pas pu être vérifié.".into()
            } else {
                format!("{unknown} objets écartés, leur lien n’a pas pu être vérifié.")
            });
        }
        let _ = write!(out, r#"<p class="ws-alert">Lecture partielle. {}</p>"#, why.join(" "));
    }
}

fn table(out: &mut String, list: &Value, rows: &[Value], panel: Panel, title: &'static str) {
    if rows.is_empty() {
        return;
    }
    let team = panel.key == TEAM.key;
    let titles: &[(&str, &str)] = if team {
        &[("name", "Nom"), ("unit", "Unité"), ("account", "Compte"), ("title", "Fonction"), ("state", "État")]
    } else {
        &[("name", "Nom"), ("unit", "Unité"), ("kind", "Type")]
    };
    // La liste vient de cette fiche et de cette étendue. Une autre repart sans filtre.
    let mut sheet = Sheet::new(if team { "ad-equipe" } else { "ad-usages" }, title, titles)
        .scope(format!("{}/{}", field(list, "dn"), field(list, "base")));
    for (i, item) in rows.iter().enumerate() {
        let dn = field(item, "dn");
        let mut cells = vec![feuille::command(panel.op, format!("open/{i}"), field(item, "name"), dn), json!(facts::place(dn))];
        if team {
            let state = match item["enabled"].as_bool() {
                Some(true) => "Activé",
                Some(false) => "Désactivé",
                None => "État non lu",
            };
            cells.extend([json!(field(item, "account")), json!(field(item, "title")), json!(state)]);
        } else {
            cells.push(json!(kind(item)));
        }
        sheet.row(field(item, "id"), Value::Null, false, cells);
    }
    sheet.write(out);
}

/// Unités déjà chargées dans l’arbre et droits qui nomment ce groupe.
fn delegated(out: &mut String, list: &Value) {
    let units = list["units"].as_array().map(Vec::as_slice).unwrap_or_default();
    let count = |state: &str| units.iter().filter(|u| u["state"] == state).count();
    let _ = write!(
        out,
        "<h4>Unités dont les droits nomment ce groupe · {}</h4><p>Unités examinées · {}. Sans mention de ce groupe · {}.</p>",
        count("direct") + count("inherited") + count("denied"),
        units.len() - count("unreadable"),
        count("none")
    );
    let named: Vec<_> = units
        .iter()
        .enumerate()
        .filter(|(_, u)| matches!(field(u, "state"), "direct" | "inherited" | "denied"))
        .collect();
    if !named.is_empty() {
        out.push_str("<ul>");
        for (i, unit) in named {
            let _ = write!(
                out,
                r#"<li><button class="link" data-op="adGroupUse" data-key="unit/{i}" title="{}">{}</button> <small>{}</small></li>"#,
                e(field(unit, "dn")),
                e(&relations::segment(field(unit, "dn"))),
                match field(unit, "state") {
                    "direct" => "Autorisation posée sur cette unité",
                    "denied" => "Refus qui nomme ce groupe",
                    _ => "Autorisation reçue d’une unité parente",
                }
            );
        }
        out.push_str("</ul>");
    }
    let mut unseen = Vec::new();
    if count("unreadable") > 0 {
        unseen.push(match count("unreadable") {
            1 => "Droits illisibles sur une unité, non examinée.".into(),
            n => format!("Droits illisibles sur {n} unités, non examinées."),
        });
    }
    if let Some(n) = list["left"].as_u64().filter(|n| *n > 0) {
        unseen.push(format!("{n} unités chargées au-delà des {UNITS} premières, non examinées."));
    }
    unseen.push("Les unités absentes de l’arbre ne sont pas examinées. Dépliez-les puis relancez.".into());
    let _ = write!(out, "<small>{}</small>", unseen.join(" "));
}
