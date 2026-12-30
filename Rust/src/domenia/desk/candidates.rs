//! Suggestions locales, jamais une preuve d'affectation. Les boutons repassent
//! par la préparation et la confirmation de la déclaration par GUID.
use super::*;

#[derive(Default)]
pub(super) struct Search {
    person: String,
    hint: String,
}
impl Search {
    pub(super) fn select(&mut self, doc: &Value, input: &Value) -> Result<(), String> {
        let term = limited(input, "person", 128)?;
        let who = support::resolve(doc, "user", &term)?;
        self.person = field(who, "id").to_owned();
        self.hint = field(input, "hint").chars().take(128).collect();
        Ok(())
    }
}

fn parent(row: &Value) -> Option<&str> {
    crate::directory::split_dn(field(row, "dn")).map(|(_, dn)| dn)
}
struct Match<'a> {
    pc: &'a Value,
    rank: u8,
    basis: String,
    other: Option<&'a Value>,
}
fn find<'a>(doc: &'a Value, user: &Value, hint: &str, index: &Index) -> Vec<Match<'a>> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    let links = list(doc, "links");
    let mut previous = BTreeSet::new();
    let mut current = BTreeMap::new();
    for (i, c) in links.iter().enumerate() {
        for pair in list(c, "rows") {
            let id = field(&pair["pc"], "id");
            if i == 0 {
                current.insert(id, &pair["user"]);
            } else if pair["user"]["id"] == user["id"] {
                previous.insert(id);
            }
        }
    }
    let login = account(field(user, "account"));
    let needle = fold(hint);
    for c in list(doc, "snapshots") {
        for pc in list(c, "rows") {
            let id = field(pc, "id");
            if pc["kind"] != "computer" || id.is_empty() || !seen.insert(id) {
                continue;
            }
            if !needle.is_empty()
                && !["name", "account", "id", "dns", "dn"]
                    .iter()
                    .any(|k| fold(field(pc, k)).contains(&needle))
            {
                continue;
            }
            let declared = current.get(id).copied();
            let assigned = declared.is_some_and(|p| p["id"] == user["id"]);
            let mut basis = Vec::new();
            if assigned {
                basis.push("Affectation actuelle".into());
            }
            let link = index.link(pc);
            if let [i] = link.indices.as_slice() {
                if !link.ambiguous
                    && !link.mismatch
                    && !index.evidence[*i].conflict
                    && login.is_some()
                {
                    for observation in &index.evidence[*i].rows {
                        if observation.login == login {
                            basis.push(format!(
                                "{} · {}",
                                observation.source.label(),
                                observation.stamp
                            ));
                        }
                    }
                }
            }
            let rank = if assigned {
                0
            } else if !basis.is_empty() {
                1
            } else if previous.contains(id) {
                basis.push("Affectation antérieure".into());
                2
            } else if parent(pc)
                .zip(parent(user))
                .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
            {
                basis.push("Même unité directe".into());
                3
            } else if !needle.is_empty() {
                basis.push("Indice saisi".into());
                4
            } else {
                continue;
            };
            result.push(Match {
                pc,
                rank,
                basis: basis.join(" · "),
                other: declared.filter(|_| !assigned),
            });
        }
    }
    result.sort_by_cached_key(|m| (m.rank, fold(field(m.pc, "name"))));
    result
}

pub(super) fn render(s: &mut String, d: &Value, index: &Index, search: &Search) {
    let _ = write!(
        s,
        r#"<form class="actions"><label class="field">Utilisateur à retrouver<input name="person" value="{}" required maxlength="128" placeholder="Nom, compte ou GUID"></label><label class="field">Indice de poste, facultatif<input name="hint" value="{}" maxlength="128" placeholder="Nom, ordinateur, unité ou DNS"></label><button data-op="deskCandidates" class="outline">Chercher des postes</button></form>"#,
        e(&search.person),
        e(&search.hint)
    );
    if search.person.is_empty() {
        return;
    }
    let Ok(person) = support::resolve(d, "user", &search.person) else {
        return;
    };
    let rows = find(d, person, &search.hint, index);
    let _=write!(s,"<h3>{} · {} candidats locaux</h3><p>Les affectations, les observations et l’unité donnent des pistes. Vérifiez le poste avant de déclarer un lien. Saisissez un indice pour rechercher dans les autres unités.</p>",e(field(person,"name")),rows.len());
    if rows.is_empty() {
        return;
    }
    if rows.len() > 40 {
        s.push_str("<small>40 premières pistes. Précisez le nom ou le chemin du poste.</small>")
    }
    s.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Poste</th><th>Indice</th><th>Déclaration</th></tr></thead><tbody>"#);
    for m in rows.iter().take(40) {
        let _ = write!(
            s,
            "<tr><td>{}<br><small>{}</small></td><td>{}</td><td>",
            e(field(m.pc, "name")),
            e(field(m.pc, "dn")),
            e(&m.basis)
        );
        if let Some(other) = m.other {
            let _ = write!(
                s,
                "<strong>Déjà affecté · {}</strong>",
                e(field(other, "account"))
            );
        }
        if m.rank != 0 {
            let _ = write!(
                s,
                r#"<form><input type="hidden" name="person" value="{}"><input type="hidden" name="pc" value="{}"><button class="outline" data-op="deskAssign">Préparer le lien</button></form>"#,
                e(field(person, "id")),
                e(field(m.pc, "id"))
            );
        } else {
            s.push_str("Déjà lié")
        }
        s.push_str("</td></tr>");
    }
    s.push_str("</tbody></table></div>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hints_without_activity_never_declare_links() {
        let user = json!({"name":"A","id":"u","kind":"user","dn":"CN=A,OU=X,DC=demo,DC=invalid"});
        let pc = json!({"name":"Poste 1","id":"c","kind":"computer","dn":"CN=PC1,OU=X,DC=demo,DC=invalid"});
        let pc2 = json!({"name":"Poste 2","id":"d","kind":"computer","dn":"CN=PC2,OU=Y,DC=demo,DC=invalid"});
        let d = json!({"snapshots":[{"rows":[user,pc,pc2]},{"rows":[pc]}],"links":[{"rows":[{"pc":pc,"user":{"id":"b","account":"b"}}]}]});
        let index = Index::new(&[]);
        let rows = find(&d, &user, "", &index);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].rank, 3);
        assert!(rows[0].other.is_some());
        let rows = find(&d, &user, "poste 2", &index);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].rank, 4);
        let mut search = Search::default();
        search.select(&d, &json!({"person":"A"})).unwrap();
        let mut s = String::new();
        render(&mut s, &d, &index, &search);
        assert!(s.contains("Déjà affecté") && s.contains("deskAssign"));
        assert!(!s.contains("deskImportApply"));
    }
}
