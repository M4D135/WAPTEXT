//! Comparaison locale des deux lectures datées. Un nom réutilisé ou un GUID
//! déplacé sur un maillon intermédiaire suffit à rendre le chemin incertain.
use super::*;

struct Side<'a> {
    links: Memberships<'a>,
    by_dn: BTreeMap<String, &'a str>,
}

impl<'a> Side<'a> {
    fn new(read: &'a Value) -> Self {
        let links = Memberships::from_read(read);
        let by_dn = links
            .by_id
            .iter()
            .map(|(&id, g)| (g.dn.to_lowercase(), id))
            .collect();
        Self { links, by_dn }
    }

    fn route(&self, id: &'a str, other: &Self) -> Option<Vec<&'a str>> {
        let group = self.links.by_id.get(id)?;
        let mut path = vec![];
        let mut step = |dn: &str| {
            let key = dn.to_lowercase();
            let &hop = self.by_dn.get(&key)?;
            if other.by_dn.get(&key).is_some_and(|&seen| seen != hop)
                || other
                    .links
                    .by_id
                    .get(hop)
                    .is_some_and(|g| g.dn.to_lowercase() != key)
                || path.contains(&hop)
            {
                return None;
            }
            path.push(hop);
            Some(())
        };
        if group.path.is_empty() {
            step(group.dn)?;
        } else {
            for dn in group.path {
                step(dn.as_str()?)?;
            }
        }
        Some(path)
    }

    fn coverage(&self, out: &mut String, side: &str, read: &Value) {
        let status = if read["limited"] == true {
            "Limite atteinte"
        } else if self.links.unknown {
            "Lecture partielle"
        } else {
            "Lecture dans le périmètre"
        };
        let principal = if self.links.by_id.values().any(|g| g.role == "Principal") {
            ""
        } else {
            " · groupe principal indéterminé"
        };
        let _ = write!(
            out,
            r#"<div><strong>{side} · {}</strong><br><small>{} · {status} · {} groupes vérifiés · {} lectures · {} cycles{principal}</small></div>"#,
            e(field(read, "dn")),
            crate::formats::text(field(read, "when")),
            self.links.by_id.len(),
            read["reads"].as_u64().unwrap_or(0),
            read["cycles"].as_u64().unwrap_or(0)
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Finding {
    Different,
    Uncertain,
    Left,
    Right,
    Same,
}

const LABELS: [&str; 5] = [
    "Chemins différents",
    "Indéterminé",
    "A seulement",
    "B seulement",
    "Même chemin",
];

struct Observation<'a> {
    id: &'a str,
    group: &'a Link<'a>,
    finding: Finding,
    left: Vec<&'a str>,
    right: Vec<&'a str>,
}

impl<'a> Observation<'a> {
    fn new(id: &'a str, a: &'a Side<'a>, b: &'a Side<'a>) -> Self {
        let left = a.route(id, b).unwrap_or_default();
        let right = b.route(id, a).unwrap_or_default();
        let (first, second) = (a.links.by_id.get(id), b.links.by_id.get(id));
        let finding = match (first, second) {
            (Some(l), Some(r)) if !left.is_empty() && !right.is_empty() => {
                if l.role == r.role && left == right {
                    Finding::Same
                } else {
                    Finding::Different
                }
            }
            (Some(_), None) if !left.is_empty() && !b.links.unknown => Finding::Left,
            (None, Some(_)) if !right.is_empty() && !a.links.unknown => Finding::Right,
            _ => Finding::Uncertain,
        };
        Self {
            id,
            group: first
                .or(second)
                .expect("groupe issu de l’union des deux lectures"),
            finding,
            left,
            right,
        }
    }

    fn diagram(&self, out: &mut String, a: &Side, b: &Side, open: bool) {
        if self.finding == Finding::Uncertain {
            return;
        }
        let shared = self
            .left
            .iter()
            .rev()
            .zip(self.right.iter().rev())
            .take_while(|(l, r)| l == r)
            .count();
        let attr = if open { " open" } else { "" };
        let _ = write!(
            out,
            r#"<tr><td colspan="4"><details{attr}><summary>Voir les parcours · {}</summary><div class="ws-pair">"#,
            e(self.group.dn)
        );
        for (label, side, path) in [("A", a, &self.left), ("B", b, &self.right)] {
            let _ = write!(
                out,
                r#"<div role="group" aria-label="Parcours du compte {label}"><strong>Compte {label}</strong>"#
            );
            if path.is_empty() {
                out.push_str("<p>Aucun lien observé dans le périmètre.</p>");
            } else {
                let _ = write!(
                    out,
                    r#" · {}<div class="actions">"#,
                    side.links.by_id[self.id].role
                );
                for (i, &id) in path.iter().enumerate() {
                    let group = &side.links.by_id[id];
                    let dn = group.dn;
                    let name = relations::target(dn)
                        .map(|(cn, _)| cn)
                        .unwrap_or_else(|| dn.to_owned());
                    let (class, suffix) = if i >= path.len() - shared {
                        ("tag blue", " · commun")
                    } else {
                        ("tag", "")
                    };
                    let _ = write!(
                        out,
                        r#" → <span class="{class}" title="{}">{}. {}{suffix}</span>"#,
                        e(dn),
                        i + 1,
                        e(&name)
                    );
                }
                out.push_str("</div>");
            }
            out.push_str("</div>");
        }
        out.push_str("</div>");
        if shared > 0 {
            let first = self.left[self.left.len() - shared];
            let unit = if shared == 1 {
                "groupe commun"
            } else {
                "groupes communs"
            };
            let _ = write!(
                out,
                "<p>{shared} {unit} en fin de parcours à partir de <strong>{}</strong>.</p>",
                e(a.links.by_id[first].dn)
            );
        }
        out.push_str("</details></td></tr>");
    }
}

pub(super) fn render(out: &mut String, a: &Value, b: &Value) {
    let (left, right) = (Side::new(a), Side::new(b));
    let ids = left
        .links
        .by_id
        .keys()
        .chain(right.links.by_id.keys())
        .copied()
        .collect::<BTreeSet<_>>();
    let mut rows = ids
        .into_iter()
        .map(|id| Observation::new(id, &left, &right))
        .collect::<Vec<_>>();
    rows.sort_by_cached_key(|row| {
        (
            row.group.marker,
            row.finding as usize,
            row.group.dn.to_lowercase(),
        )
    });
    let _ = write!(
        out,
        r#"<h3>Groupes directs, principaux et indirects · {}</h3><div class="ws-pair">"#,
        rows.len()
    );
    left.coverage(out, "A", a);
    right.coverage(out, "B", b);
    out.push_str("</div><p>Un seul chemin court par groupe et par compte, jusqu’à six niveaux. Les chemins alternatifs ne sont pas recensés. Les deux lectures sont successives. Les écarts portent uniquement sur les groupes observés dans ce périmètre.</p>");
    let mut counts = [0usize; LABELS.len()];
    let mut marked = 0;
    let mut differences = 0;
    for row in &rows {
        counts[row.finding as usize] += 1;
        if row.group.marker.flagged() {
            marked += 1;
            if matches!(row.finding, Finding::Left | Finding::Right) {
                differences += 1;
            }
        }
    }
    if marked > 0 {
        let _ = write!(
            out,
            r#"<p class="ws-alert">Groupes à vérifier · {marked} · Observés d’un seul côté avec lecture comparable · {differences}. Les noms et les marques de protection sont des indices.</p>"#
        );
    }
    if left.links.unknown || right.links.unknown || counts[Finding::Uncertain as usize] > 0 {
        out.push_str(r#"<p class="ws-alert">Comparaison partielle. Un groupe absent d’une lecture incomplète ou un changement de GUID ou de chemin d’annuaire sur une étape laisse la comparaison indéterminée.</p>"#);
    }
    if rows.is_empty() {
        out.push_str("<p>Aucun groupe vérifié pour ces deux lectures.</p>");
        return;
    }
    out.push_str(r#"<div class="actions">"#);
    for (label, count) in LABELS.iter().zip(counts) {
        if count > 0 {
            let _ = write!(out, r#"<span class="tag">{label} · {count}</span>"#);
        }
    }
    out.push_str(r#"</div><div class="ws-scroll"><table aria-label="Comparaison des appartenances observées"><thead><tr><th scope="col">Groupe</th><th scope="col">A</th><th scope="col">B</th><th scope="col">Observation</th></tr></thead><tbody>"#);
    let mut opened = false;
    for row in rows {
        let name = row.group.dn;
        let _ = write!(
            out,
            r#"<tr{}><td role="rowheader" class="mono">{}</td><td>"#,
            group_mark(name),
            e(name)
        );
        left.links.show(out, row.id, name);
        out.push_str("</td><td>");
        right.links.show(out, row.id, name);
        let _ = write!(out, "</td><td>{}", LABELS[row.finding as usize]);
        if row.finding == Finding::Uncertain {
            for (label, side, path) in [("A", &left, &row.left), ("B", &right, &row.right)] {
                if path.is_empty() {
                    let reason = if side.links.by_id.contains_key(row.id) {
                        "identité d’une étape absente ou modifiée"
                    } else {
                        "aucun lien vérifiable dans cette lecture"
                    };
                    let _ = write!(out, "<br><small>{label} · {reason}</small>");
                }
            }
        }
        out.push_str("</td></tr>");
        let open = !opened && row.finding == Finding::Different;
        row.diagram(out, &left, &right, open);
        opened |= open;
    }
    out.push_str("</tbody></table></div><small>Les indices de protection ou de nom sont distincts des groupes reconnus par SID. Cette lecture ne calcule aucun droit effectif.</small>");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dn(name: &str) -> String {
        format!("CN={name},OU=Essai,{}", crate::enterprise::active().scope)
    }

    fn sample(first: &str, id: &str) -> Value {
        let start = dn(first);
        let middle = dn("Équipe & soutien");
        let target = dn("Partage");
        let main = dn("Principal");
        json!({"dn":dn("Compte"), "primary":main, "direct":[start],
            "paths":[[start,middle],[start,middle,target]],
            "verified":[{"dn":main,"id":"main"},{"dn":start,"id":id},
                {"dn":middle,"id":"common"},{"dn":target,"id":"end"}],
            "reads":6,"cycles":0,"limited":false,"partial":false})
    }

    fn html(a: &Value, b: &Value) -> String {
        let mut out = String::new();
        render(&mut out, a, b);
        out
    }

    #[test]
    fn both_branches_are_named_and_the_common_tail_is_identified() {
        let out = html(&sample("Nord", "a"), &sample("Sud", "b"));
        for expected in [
            "Chemins différents · 2",
            "A seulement · 1",
            "B seulement · 1",
            "Même chemin · 1",
            "2 groupes communs en fin de parcours",
            "1. Nord",
            "1. Sud",
            "2. Équipe &amp; soutien · commun",
            "3. Partage · commun",
            "Parcours du compte A",
            "Parcours du compte B",
        ] {
            assert!(out.contains(expected), "{expected}");
        }
        // Chaque groupe comparé se retrouve au clic droit, sans bouton ni recherche.
        let objects = crate::studio::targets(&out);
        for name in ["Principal", "Nord", "Sud", "Équipe & soutien", "Partage"] {
            let o = objects.iter().find(|o| o["name"] == name).expect(name);
            assert_eq!(json!([o["on"], o["dn"], o["find"]]), json!(["group", dn(name), null]));
        }
        assert_eq!(out.matches("<details open>").count(), 1);
        assert!(!out.contains("data-op="));
        assert!(!out.contains("Comparaison partielle"));
    }

    #[test]
    fn renamed_or_recreated_intermediate_groups_invalidate_downstream_comparisons() {
        let a = sample("Études", "a");
        let same = html(&a, &sample("ÉTUDES", "a"));
        assert!(same.contains("Même chemin · 4"));
        for b in [sample("Autre", "a"), sample("Études", "replacement")] {
            let out = html(&a, &b);
            assert!(out.contains("Comparaison partielle") && out.contains("Même chemin · 1"));
            assert!(!out.contains("Chemins différents") && !out.contains("A seulement"));
            assert!(out.contains("identité d’une étape absente ou modifiée"));
            assert!(!out.contains("Voir les parcours · CN=Partage"));
        }
    }

    #[test]
    fn equal_groups_reached_through_a_primary_group_are_distinguished() {
        let a = sample("Nord", "a");
        let mut b = a.clone();
        b["primary"] = json!(dn("Nord"));
        b["direct"] = json!([dn("Principal")]);
        let out = html(&a, &b);
        assert!(out.contains("Chemins différents · 4"));
        assert!(out.contains("Indirect via le groupe principal"));
        assert!(out.contains("3 groupes communs en fin de parcours"));
    }

    #[test]
    fn partial_reads_do_not_establish_absence_and_missing_hops_are_not_drawn() {
        let mut a = sample("Nord", "a");
        a["limited"] = json!(true);
        a["partial"] = json!(true);
        a["cycles"] = json!(2);
        let mut b = sample("Sud", "b");
        b["verified"].as_array_mut().unwrap().remove(2);
        let out = html(&a, &b);
        for expected in [
            "Limite atteinte",
            "2 cycles",
            "Lecture partielle",
            "Indéterminé · 4",
            "Même chemin · 1",
        ] {
            assert!(out.contains(expected), "{expected}");
        }
        assert!(!out.contains("B seulement") && !out.contains("A seulement"));
        assert!(!out.contains("Voir les parcours · CN=Partage"));
    }
}
