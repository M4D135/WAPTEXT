//! Stratégies liées à l’unité choisie dans l’arbre, et comparaison avec une autre
//! unité chargée. Rust relit les deux unités dans la même session à chaque demande.
use super::*;
use crate::studio::escape as e;

const CHOOSE: &str = "Choisissez dans l’arborescence une unité encore visible.";

pub(super) struct View {
    branch: usize,
    other: Option<usize>,
    at: String,
    data: Value,
}

fn title(line: &Value) -> String {
    match field(line, "label") {
        "" => format!("Nom non lu · {}", e(field(line, "id"))),
        label => e(label),
    }
}
fn gaps(out: &mut String, list: &Value, whose: &str) {
    let list = list.as_array().map(Vec::as_slice).unwrap_or_default();
    if list.is_empty() {
        return;
    }
    let _ = write!(
        out,
        r#"<div class="ws-alert"><strong>Lecture partielle{whose}</strong><ul>"#
    );
    for gap in list {
        let _ = write!(out, "<li>{}</li>", e(gap.as_str().unwrap_or_default()));
    }
    out.push_str("</ul>Un lien absent de cette lecture peut exister.</div>");
}

impl State {
    fn unit_target(&self, id: usize) -> Result<Value, String> {
        let b = self.live_branch(id)?;
        if id == 0
            || !group_lifecycle::creatable(b)
            || !crate::directory::group_lifecycle::guid(&b.guid)
        {
            return Err(CHOOSE.into());
        }
        Ok(json!({"id":b.guid,"dn":b.dn}))
    }
    pub(super) fn unit_policy(
        &mut self,
        op: &str,
        input: &Value,
        read: &mut Read,
    ) -> Result<(), String> {
        let fields = input.as_object().map_or(0, |o| o.len());
        let other = match op {
            "adUnitPolicy" if fields == 1 => None,
            "adUnitCompare" if fields == 2 => {
                Some(field(input, "other").parse::<usize>().map_err(|_| CHOOSE)?)
            }
            _ => return Err(STALE.into()),
        };
        if self.tab != "search" {
            return Err(STALE.into());
        }
        let mut units = vec![self.unit_target(self.branch)?];
        if let Some(id) = other {
            if id == self.branch {
                return Err("Choisissez une autre unité à comparer.".into());
            }
            units.push(self.unit_target(id)?);
        }
        let data = read(&json!({"action":"DirectoryPolicy","units":units}))?;
        let same = |v: &Vec<Value>| {
            v.len() == units.len() && v.iter().zip(&units).all(|(a, b)| a["id"] == b["id"])
        };
        if !data["units"].as_array().is_some_and(same) {
            return Err(INVALID.into());
        }
        self.unit_policy = Some(View {
            branch: self.branch,
            other,
            at: stamp(),
            data,
        });
        Ok(())
    }

    /// Unités de la plus proche à la racine : le niveau d’un lien y donne sa ligne dans l’arbre.
    fn ancestors(&self, id: usize) -> Vec<usize> {
        let mut list = vec![id];
        while let Some(&node) = list.last().filter(|n| **n != 0) {
            list.push(self.branches[node].parent);
        }
        list
    }
    fn origin(&self, line: &Value, trail: &[usize]) -> String {
        let name = e(field(line, "origin"));
        match line["level"].as_u64().and_then(|n| trail.get(n as usize)) {
            Some(&id) if self.branches[id].live => format!(
                r#"<button type="button" class="link" data-op="branch" data-key="{id}" title="Ouvrir cette unité dans l’arbre">{name}</button>"#
            ),
            _ => name,
        }
    }

    pub(super) fn unit_policy_panel(&self, out: &mut String) {
        if self.unit_target(self.branch).is_err() {
            return;
        }
        let view = self
            .unit_policy
            .as_ref()
            .filter(|v| v.branch == self.branch);
        let name = e(&self.branches[self.branch].name);
        let _ = write!(
            out,
            r#"<details class="card stack ad-unit-policy"{}><summary>Stratégies de l’unité · {name}</summary>
            <div class="actions"><button type="button" class="outline" data-op="adUnitPolicy">{}</button><small>Liens de cette unité et de ses parentes, six unités au plus</small></div>"#,
            if view.is_some() { " open" } else { "" },
            if view.is_some() {
                "Relire les liens"
            } else {
                "Lire les liens"
            }
        );
        self.unit_choice(out, view.and_then(|v| v.other));
        if let Some(v) = view {
            let _ = write!(
                out,
                r#"<p role="status" tabindex="-1">Lu le {}</p>"#,
                crate::formats::text(&v.at)
            );
            match v.other {
                None => self.unit_links(out, &v.data),
                Some(other) => self.unit_gaps(out, &v.data, other),
            }
            let _ = write!(out, "<small>{}</small>", e(field(&v.data, "note")));
        }
        out.push_str("</details>");
    }
    fn unit_choice(&self, out: &mut String, chosen: Option<usize>) {
        let mut choices: Vec<_> = (1..self.branches.len())
            .filter(|&i| i != self.branch && self.unit_target(i).is_ok())
            .map(|i| {
                let parent = self.branches[i].parent;
                (
                    i,
                    if parent == 0 {
                        String::new()
                    } else {
                        format!(" · {}", self.branches[parent].name)
                    },
                )
            })
            .collect();
        choices.sort_by_cached_key(|(i, parent)| (fold(&self.branches[*i].name), fold(parent)));
        out.push_str(r#"<form class="actions"><label class="field"><span>Comparer avec</span><select name="other" required><option value="">Choisir une unité chargée…</option>"#);
        for (i, parent) in &choices {
            let _ = write!(
                out,
                r#"<option value="{i}" title="{}"{}>{}{}</option>"#,
                e(&self.branches[*i].dn),
                if Some(*i) == chosen { " selected" } else { "" },
                e(&self.branches[*i].name),
                e(parent)
            );
        }
        let _ = write!(
            out,
            r#"</select></label><button class="soft" data-op="adUnitCompare"{}>Comparer les liens</button><small>Dépliez l’arborescence pour charger d’autres unités.</small></form>"#,
            if choices.is_empty() { " disabled" } else { "" }
        );
    }
    fn unit_links(&self, out: &mut String, data: &Value) {
        gaps(out, &data["gaps"], "");
        let lines = data["lines"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if lines.is_empty() {
            out.push_str(if data["gaps"].as_array().is_some_and(Vec::is_empty) {
                "<p>Aucun lien sur cette unité ni sur ses parentes du périmètre.</p>"
            } else {
                "<p>Aucun lien visible.</p>"
            });
            return;
        }
        let trail = self.ancestors(self.branch);
        out.push_str(r#"<div class="ws-scroll"><table aria-label="Liens de stratégie, du plus fort au plus faible"><thead><tr><th title="1 l’emporte sur les suivants">Ordre</th><th>Stratégie</th><th>État du lien</th><th>Unité du lien</th></tr></thead><tbody>"#);
        for line in lines {
            let _ = write!(
                out,
                "<tr{}><td>{}</td><th scope=\"row\">{}</th><td>{}{}</td><td>{}</td></tr>",
                if line["applies"] == true {
                    ""
                } else {
                    r#" class="ad-off""#
                },
                line["rank"].as_u64().map_or("–".into(), |n| n.to_string()),
                title(line),
                e(field(line, "text")),
                match field(line, "stronger") {
                    "" => String::new(),
                    unit => format!(
                        "<br><small>Déjà liée avec plus de force par {}</small>",
                        e(unit)
                    ),
                },
                self.origin(line, &trail)
            );
        }
        out.push_str("</tbody></table></div>");
    }
    fn unit_gaps(&self, out: &mut String, data: &Value, other: usize) {
        let names = [self.branch, other].map(|i| e(&self.branches[i].name));
        let rows = |key: &str| data[key].as_array().map(Vec::as_slice).unwrap_or_default();
        gaps(out, &data["gapsA"], &format!(" · {}", names[0]));
        gaps(out, &data["gapsB"], &format!(" · {}", names[1]));
        let same = data["same"].as_u64().unwrap_or_default() as usize;
        let found = rows("onlyA").len() + rows("onlyB").len() + rows("changed").len();
        let _ = write!(
            out,
            "<p><strong>{}</strong> · {}{}</p>",
            if found == 0 {
                "Aucun écart lu".into()
            } else {
                plural(found, "écart", "écarts")
            },
            plural(same, "stratégie commune", "stratégies communes"),
            if data["order"] == true {
                " · les stratégies communes ne s’appliquent pas dans le même ordre"
            } else {
                ""
            }
        );
        if found == 0 {
            return;
        }
        let _ = write!(
            out,
            r#"<div class="ws-scroll"><table aria-label="Écarts entre les deux unités"><thead><tr><th>Stratégie</th><th>{}</th><th>{}</th></tr></thead><tbody>"#,
            names[0], names[1]
        );
        let trails = [self.ancestors(self.branch), self.ancestors(other)];
        let cell = |line: &Value, side: usize| {
            let text = e(field(line, "text"));
            // Le nom de l’unité est déjà dans la phrase. Un lien direct ou bloqué n’a pas d’autre unité à ouvrir.
            if line["level"].as_u64().unwrap_or_default() == 0 {
                format!(r#"<td><strong class="tag warn">{text}</strong></td>"#)
            } else {
                format!(
                    r#"<td><strong class="tag warn">{text}</strong><br><small>Unité · {}</small></td>"#,
                    self.origin(line, &trails[side])
                )
            }
        };
        let missing = |line: &Value| {
            if line["absent"] == true {
                r#"<td><strong class="tag warn">Absente</strong></td>"#
            } else {
                "<td>Non vue, lecture partielle</td>"
            }
        };
        for line in rows("changed") {
            let _ = write!(
                out,
                r#"<tr><th scope="row">{}</th>{}{}</tr>"#,
                title(line),
                cell(&line["a"], 0),
                cell(&line["b"], 1)
            );
        }
        for line in rows("onlyA") {
            let _ = write!(
                out,
                r#"<tr><th scope="row">{}</th>{}{}</tr>"#,
                title(line),
                cell(line, 0),
                missing(line)
            );
        }
        for line in rows("onlyB") {
            let _ = write!(
                out,
                r#"<tr><th scope="row">{}</th>{}{}</tr>"#,
                title(line),
                missing(line),
                cell(line, 1)
            );
        }
        out.push_str("</tbody></table></div>");
    }
}
