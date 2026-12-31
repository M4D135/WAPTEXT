//! Comparaison locale des lectures. Une absence n'est jamais une suppression.
use super::*;

pub(super) struct View {
    before: usize,
    after: usize,
    page: usize,
    term: String,
}
impl Default for View {
    fn default() -> Self {
        Self {
            before: 1,
            after: 0,
            page: 0,
            term: String::new(),
        }
    }
}
impl View {
    pub(super) fn select(&mut self, d: &Value, input: &Value) -> Result<(), String> {
        let n = list(d, "snapshots").len();
        let choice = |k| {
            field(input, k)
                .parse::<usize>()
                .ok()
                .filter(|i| *i < n)
                .ok_or(STALE)
        };
        let after = choice("after")?;
        let before = if n < 2 { 1 } else { choice("before")? };
        if before == after {
            return Err("Choisissez deux copies différentes.".into());
        }
        *self = Self {
            before,
            after,
            page: 0,
            term: field(input, "term").chars().take(128).collect(),
        };
        Ok(())
    }

    pub(super) fn page(&mut self, input: &Value) -> Result<(), String> {
        self.page = key(input)?;
        Ok(())
    }
}

const FIELDS: &[(&str, &str)] = &[
    ("kind", "Type"),
    ("name", "Nom"),
    ("account", "Compte"),
    ("dn", "Chemin"),
    ("dns", "DNS"),
    ("enabled", "Activation"),
    ("locked", "Verrouillage"),
    ("changed", "Modification"),
    ("lastLogon", "Dernière connexion"),
    ("mustChange", "Changement obligatoire"),
    ("pwdExpired", "Mot de passe expiré"),
    ("pwdExpiry", "Échéance du mot de passe"),
    ("accountUntil", "Validité du compte"),
    ("accountExpiry", "Échéance du compte"),
];
fn text(v: &Value) -> String {
    match v {
        Value::Bool(true) => "Oui".into(),
        Value::Bool(false) => "Non".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => "–".into(),
    }
}
pub(super) fn delta(a: &Value, b: &Value) -> String {
    let mut details = String::new();
    for &(k, label) in FIELDS {
        if a[k] != b[k] {
            let _ = writeln!(details, "{label} · {} → {}", text(&a[k]), text(&b[k]));
        }
    }
    details
}
fn describe(r: &Value) -> String {
    format!(
        "{} · {} · {} · {}",
        field(r, "name"),
        field(r, "account"),
        field(r, "dn"),
        field(r, "id")
    )
}
#[derive(Default)]
pub(super) struct Report {
    pub(super) added: usize,
    pub(super) missing: usize,
    pub(super) changed: usize,
    pub(super) warnings: usize,
    pub(super) entries: Vec<(String, String)>,
}
fn groups<'a>(rows: &'a [Value], k: &str) -> BTreeMap<String, Vec<&'a Value>> {
    let mut values = BTreeMap::<_, Vec<_>>::new();
    for r in rows {
        let raw = field(r, k);
        if !raw.is_empty() || k == "id" {
            let key = if k == "name" {
                fold(raw)
            } else {
                raw.to_lowercase()
            };
            values.entry(key).or_default().push(r);
        }
    }
    values
}
pub(super) fn compare(a: &Value, b: &Value) -> Report {
    let mut report = Report::default();
    let former = list(a, "rows");
    let current = list(b, "rows");
    // Examiner aussi les changements de GUID sous un même compte, DNS ou DN.
    for (key, label) in [
        ("id", "GUID"),
        ("account", "Compte"),
        ("dn", "Chemin"),
        ("dns", "DNS"),
        ("name", "Nom"),
    ] {
        let old = groups(former, key);
        let new = groups(current, key);
        for (value, rows) in &new {
            if rows.len() > 1 || value.is_empty() {
                report.warnings += 1;
                report.entries.push((
                    format!("{label} absent ou répété · {value}"),
                    rows.iter()
                        .map(|r| describe(r))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ));
            }
            if key != "name" && key != "id" && rows.len() == 1 {
                if let Some([prior]) = old.get(value).map(Vec::as_slice) {
                    if !field(prior, "id").eq_ignore_ascii_case(field(rows[0], "id")) {
                        report.warnings += 1;
                        report.entries.push((
                            format!("{label} réutilisé · {value}"),
                            format!("{}\n→ {}", describe(prior), describe(rows[0])),
                        ));
                    }
                }
            }
        }
        if key != "id" || !a.is_object() {
            continue;
        }
        for (id, rows) in &old {
            if rows.len() != 1 || id.is_empty() {
                report.warnings += 1;
                report.entries.push((
                    format!("GUID de départ absent ou répété · {id}"),
                    rows.iter()
                        .map(|r| describe(r))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ));
                continue;
            }
            let r = rows[0];
            match new.get(id).map(Vec::as_slice) {
                None => {
                    report.missing += 1;
                    report.entries.push((
                        format!("Absent à l’arrivée · {}", field(r, "name")),
                        describe(r),
                    ));
                }
                Some([other]) => {
                    let details = delta(r, other);
                    if !details.is_empty() {
                        report.changed += 1;
                        report.entries.push((
                            format!("Modifié · {}", field(other, "name")),
                            format!("{}\n{details}", describe(other)),
                        ));
                    }
                }
                _ => {}
            }
        }
        for (id, rows) in new {
            if rows.len() == 1 && !id.is_empty() && !old.contains_key(&id) {
                report.added += 1;
                report.entries.push((
                    format!("Nouveau dans la lecture · {}", field(rows[0], "name")),
                    describe(rows[0]),
                ));
            }
        }
    }
    report
}

pub(super) fn render(s: &mut String, d: &Value, view: &View) {
    let copies = list(d, "snapshots");
    if copies.is_empty() {
        s.push_str("<p>Enregistrez une copie hors connexion pour comparer les identités.</p>");
        return;
    }
    let b = &d["snapshots"][view.after];
    let a = &d["snapshots"][view.before];
    s.push_str(r#"<form class="actions">"#);
    for (k, label, selected) in [
        ("before", "Départ", view.before),
        ("after", "Arrivée", view.after),
    ] {
        if k == "before" && copies.len() == 1 {
            continue;
        }
        let _ = write!(s, r#"<label class="field">{label}<select name="{k}">"#);
        for (i, c) in copies.iter().enumerate() {
            let _ = write!(
                s,
                r#"<option value="{i}"{}>N°{} · {} · {} objets{}</option>"#,
                if i == selected { " selected" } else { "" },
                i + 1,
                formats::at_plain(c.get("latest").unwrap_or(&c["at"])),
                list(c, "rows").len(),
                if c["partial"] == true {
                    " · partielle"
                } else {
                    ""
                }
            );
        }
        s.push_str("</select></label>");
    }
    let _ = write!(
        s,
        r#"<label class="field">Rechercher un écart<input name="term" maxlength="128" value="{}"></label><button class="soft" data-op="deskAuditCompare">Comparer</button></form>"#,
        e(&view.term)
    );
    if copies.len() == 1 {
        s.push_str("<p>Contrôle des noms et identités de cette copie. Enregistrez une deuxième lecture pour voir les écarts.</p>");
    } else {
        let _=write!(s,"<p>{} → {} · Une absence peut provenir des filtres, des droits ou du périmètre. Relisez l’identité avant toute intervention.</p>",e(field(a,"base")),e(field(b,"base")));
        if a["criteria"].is_null() || b["criteria"].is_null() {
            s.push_str("<p>Les critères de recherche d’au moins une copie sont inconnus.</p>");
        } else if a["criteria"] != b["criteria"]
            || a["criteria"]["limitedToSelection"] == true
            || a["criteria"]["linked"] == true
        {
            s.push_str(r#"<p class="ws-alert">Filtres différents ou sélection limitée. Comparez les recherches avant d’interpréter les absences.</p>"#);
        }
        if a["partial"] == true || b["partial"] == true || a["base"] != b["base"] {
            s.push_str(r#"<p class="ws-alert">Lecture partielle ou périmètres différents. Les résultats ne prouvent aucun ajout ni suppression dans l’annuaire.</p>"#);
        }
    }
    let report = compare(a, b);
    let search = fold(&view.term);
    let entries = report
        .entries
        .iter()
        .filter(|(title, msg)| {
            search.is_empty() || fold(title).contains(&search) || fold(msg).contains(&search)
        })
        .collect::<Vec<_>>();
    let pages = entries.len().div_ceil(SIZE).max(1);
    let page = view.page.min(pages - 1);
    let _=write!(s,"<h3>{} nouveaux · {} absents · {} modifiés · {} identités à contrôler</h3><small>{} résultats · page {} sur {pages}. Un nom commun peut être légitime.</small>",report.added,report.missing,report.changed,report.warnings,entries.len(),page+1);
    for (title, msg) in entries.into_iter().skip(page * SIZE).take(SIZE) {
        let _ = write!(
            s,
            "<details><summary>{}</summary><pre>{}</pre></details>",
            e(title),
            e(msg)
        );
    }
    s.push_str(r#"<div class="actions">"#);
    if page > 0 {
        render::button(s, "deskAuditPage", page - 1, "Précédent")
    }
    if page + 1 < pages {
        render::button(s, "deskAuditPage", page + 1, "Suivant")
    }
    s.push_str("</div>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aging_a_day_does_not_change_the_account() {
        assert_eq!(
            delta(&json!({"lastLogonDays":6}), &json!({"lastLogonDays":7})),
            ""
        );
        assert!(!delta(&json!({"mustChange":false}), &json!({"mustChange":true})).is_empty());
    }
    #[test]
    fn identity_change_does_not_merge_equal_names() {
        let a = json!({"rows":[{"id":"a","account":"xx","name":"<test>"},{"id":"B","name":"z","locked":false}]});
        let b = json!({"rows":[{"id":"c","account":"XX","name":"<test>"},{"id":"b","name":"z","locked":true}],"partial":true});
        let r = compare(&a, &b);
        assert_eq!((r.added, r.missing, r.changed, r.warnings), (1, 1, 1, 1));
        let mut html = String::new();
        render(&mut html, &json!({"snapshots":[b,a]}), &View::default());
        assert!(
            html.contains("Compte réutilisé")
                && html.contains("Non → Oui")
                && html.contains("Lecture partielle")
        );
        assert!(!html.contains("<test>"));
    }
    #[test]
    fn duplicate_guids_are_not_compared_as_unique() {
        let a = json!({"rows":[{"id":"a"},{"id":"A"}]});
        let b = json!({"rows":[{"id":"a","name":"x"}]});
        let r = compare(&a, &b);
        assert_eq!((r.added, r.missing, r.changed, r.warnings), (0, 0, 0, 1));
    }
    #[test]
    fn selectable_pair_and_all_pages() {
        let rows = (0..135)
            .map(|i| json!({"name":format!("Nom{i}"),"id":format!("{i:04}")}))
            .collect::<Vec<_>>();
        let d = json!({"snapshots":[{"rows":[]},{"rows":rows},{"rows":[]}]});
        let mut v = View::default();
        assert!(v.select(&d, &json!({"before":"0","after":"0"})).is_err());
        assert!(v.select(&d, &json!({"before":"8","after":"0"})).is_err());
        v.select(&d, &json!({"before":"2","after":"1"})).unwrap();
        v.page(&json!({"key":"3"})).unwrap();
        let mut html = String::new();
        render(&mut html, &d, &v);
        assert!(
            html.contains("Nom134") && html.contains("135 nouveaux") && html.contains("Précédent")
        );
    }
}
