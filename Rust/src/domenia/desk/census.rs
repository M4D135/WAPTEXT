//! Recensement à la demande. Une unité par étape, dans la branche choisie.
//! La file et ses résultats sont enregistrés ensemble dans l’espace protégé.
//! Aucune cible, expression LDAP ou identité n’est acceptée depuis le DOM.
use super::*;
use crate::directory::{group_lifecycle::guid, split_dn};

const MAX_UNITS: usize = 64;
const MAX_ITEMS: usize = 2_000;
const CHANGED: &str =
    "L’unité a changé ou n’est plus visible. Vérifiez son identité dans l’explorateur.";
const SELECT: &str =
    "Sélectionnez l’unité de départ dans l’explorateur pour reprendre le recensement.";

fn direct_child(dn: &str, parent: &str) -> bool {
    split_dn(dn).is_some_and(|(_, p)| p.eq_ignore_ascii_case(parent))
}

fn within(dn: &str, base: &str) -> bool {
    let mut next = dn;
    for _ in 0..MAX_UNITS {
        if next.eq_ignore_ascii_case(base) {
            return true;
        }
        let Some((_, parent)) = split_dn(next) else {
            break;
        };
        next = parent;
    }
    false
}

fn unit(dn: &str, id: &str, name: &str) -> Value {
    json!({"dn":dn,"id":id.to_ascii_lowercase(),"name":name})
}

fn open(branch: &Branch) -> Data {
    if branch.dn.is_empty() || !guid(&branch.guid) {
        return Err(SELECT.into());
    }
    Ok(json!({
        "units":[unit(&branch.dn, &branch.guid, &branch.name)],
        "cursor":0, "rows":[], "started":now(), "partial":false, "done":false
    }))
}

fn tree(read: &mut Read, base: &str) -> Result<(Vec<Value>, String), String> {
    rows(
        read(&json!({"action":"DirectoryBrowse","op":"tree","base":base}))?,
        "tree",
        base,
    )
}

// Le DN peut désigner une unité recréée depuis l'étape précédente. Retrouver
// son GUID chez le parent avant de lire ses seuls enfants directs.
fn verify_unit(read: &mut Read, dn: &str, id: &str) -> Result<(), String> {
    let (_, parent) = split_dn(dn).ok_or(STALE)?;
    let (siblings, _) = tree(read, parent)?;
    let mut found = siblings
        .iter()
        .filter(|r| field(r, "dn").eq_ignore_ascii_case(dn));
    if !found
        .next()
        .is_some_and(|r| field(r, "id").eq_ignore_ascii_case(id))
        || found.next().is_some()
    {
        return Err(CHANGED.into());
    }
    Ok(())
}

fn read_unit(c: &mut Value, i: usize, read: &mut Read) -> Result<(), String> {
    let current = &c["units"][i];
    let dn = field(current, "dn");
    let id = field(current, "id");
    if !guid(id) || !within(dn, field(&c["units"][0], "dn")) {
        return Err(STALE.into());
    }
    if i != 0 {
        // La sélection affichée peut dater d’une autre session, même si
        // le conteneur suivant est encore visible sous le même chemin.
        let first = &c["units"][0];
        verify_unit(read, field(first, "dn"), field(first, "id"))?;
    }
    verify_unit(read, dn, id)?;
    let (children, warning) = tree(read, dn)?;
    let (objects, object_warning) = rows(
        read(&json!({
            "action":"DirectoryBrowse","op":"list","base":dn,"kind":"all",
            "query":"","prefix":false,"recursive":false
        }))?,
        "list",
        dn,
    )?;

    let units = list(c, "units");
    let items = list(c, "rows");
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for row in units.iter().chain(items) {
        ids.insert(field(row, "id").to_ascii_lowercase());
        names.insert(field(row, "dn").to_lowercase());
    }
    let mut next = Vec::new();
    let mut additions = Vec::new();
    let mut repeated = 0;
    let mut omitted_units = 0;
    let mut omitted_items = 0;
    for (subunit, row) in children
        .iter()
        .map(|r| (true, r))
        .chain(objects.iter().map(|r| (false, r)))
    {
        let path = field(row, "dn");
        let guid_text = field(row, "id");
        if !guid(guid_text) || !direct_child(path, dn) || field(row, "name").is_empty() {
            return Err(INVALID.into());
        }
        if !ids.insert(guid_text.to_ascii_lowercase()) || !names.insert(path.to_lowercase()) {
            repeated += 1;
        } else if subunit {
            if units.len() + next.len() == MAX_UNITS {
                omitted_units += 1;
            } else {
                next.push(unit(path, guid_text, field(row, "name")));
            }
        } else if items.len() + additions.len() == MAX_ITEMS {
            omitted_items += 1;
        } else {
            additions.push(project(row));
        }
    }

    let mut alerts = Vec::new();
    if !warning.is_empty() || !object_warning.is_empty() {
        alerts.push("lecture partielle du serveur".to_owned());
    }
    if repeated > 0 {
        alerts.push(format!("{repeated} identités ou chemins répétés"));
    }
    if omitted_units > 0 {
        alerts.push(format!("{omitted_units} branches hors plafond"));
    }
    if omitted_items > 0 {
        alerts.push(format!("{omitted_items} objets hors plafond"));
    }
    let n = additions.len();
    c["units"].as_array_mut().ok_or(STALE)?.extend(next);
    c["rows"].as_array_mut().ok_or(STALE)?.extend(additions);
    c["units"][i]["count"] = json!(n);
    if !alerts.is_empty() {
        c["units"][i]["warning"] = json!(alerts.join(" · "));
        c["partial"] = json!(true);
    }
    Ok(())
}

fn advance(c: &mut Value, branch: &Branch, read: &mut Read, skip: bool) -> Result<(), String> {
    let first = &c["units"][0];
    if !field(first, "dn").eq_ignore_ascii_case(&branch.dn)
        || !guid(&branch.guid)
        || !field(first, "id").eq_ignore_ascii_case(&branch.guid)
    {
        return Err(SELECT.into());
    }
    let i = c["cursor"].as_u64().ok_or(STALE)? as usize;
    if c["done"] != false
        || i >= list(c, "units").len()
        || list(c, "units").len() > MAX_UNITS
        || !c["rows"].is_array()
        || list(c, "rows").len() >= MAX_ITEMS
    {
        return Err(STALE.into());
    }
    if skip {
        if i == 0 {
            return Err(STALE.into());
        }
        c["units"][i]["warning"] = json!("branche ignorée par l’opérateur");
        c["partial"] = json!(true);
    } else {
        read_unit(c, i, read)?;
    }
    c["cursor"] = json!(i + 1);
    if list(c, "units").len() == i + 1 {
        c["done"] = json!(true);
    } else if list(c, "rows").len() == MAX_ITEMS {
        c["partial"] = json!(true);
        c["done"] = json!(true);
    }
    Ok(())
}

impl State {
    pub(super) fn census_action(
        &mut self,
        doc: &mut Value,
        op: &str,
        prior: Pending,
        read: &mut Read,
    ) -> Result<(bool, String, Pending), String> {
        let c = &doc["census"];
        if op != "deskCensusStart" && !c.is_object() {
            return Err(STALE.into());
        }
        let count = list(c, "rows").len();
        let notice = match op {
            "deskCensusStart" | "deskCensusResume" | "deskCensusSkip" => {
                let b = self.live_branch(self.branch)?;
                if op == "deskCensusStart" {
                    if !c.is_null() {
                        return Err(
                            "Un recensement est déjà en cours ou en attente de classement.".into(),
                        );
                    }
                    doc["census"] = open(b)?;
                }
                advance(&mut doc["census"], b, read, op == "deskCensusSkip")?;
                "Étape enregistrée dans l’espace local."
            }
            "deskCensusClear" => {
                return Ok((
                    false,
                    String::new(),
                    Some((
                        "deskCensusClearApply",
                        json!({
                            "preview":format!("Abandonner le recensement et ses {count} objets locaux ? Les copies déjà classées seront conservées.")
                        }),
                    )),
                ));
            }
            "deskCensusClearApply" => {
                consume(prior, op)?;
                doc.as_object_mut().ok_or(INVALID)?.remove("census");
                "Recensement local effacé. Aucun changement dans l’annuaire."
            }
            "deskCensusSave" if c["done"] == true && count > 0 => {
                let state = if c["partial"] == true {
                    "partiel"
                } else {
                    "terminé"
                };
                let retention = if list(doc, "snapshots").len() >= 3 {
                    " La copie la plus ancienne sera retirée."
                } else {
                    ""
                };
                return Ok((
                    false,
                    String::new(),
                    Some((
                        "deskCensusSaveApply",
                        json!({
                            "preview":format!("Classer le recensement {state} de {count} objets comme nouvelle copie hors connexion ?{retention}\n{}",field(&c["units"][0],"dn"))
                        }),
                    )),
                ));
            }
            "deskCensusSaveApply" if c["done"] == true && count > 0 => {
                consume(prior, op)?;
                let mut c = doc
                    .as_object_mut()
                    .ok_or(STALE)?
                    .remove("census")
                    .ok_or(STALE)?;
                let rows = c["rows"].take();
                let snap = json!({
                    "at": c["started"], "base":c["units"][0]["dn"], "rows":rows,
                    "partial":c["partial"] != false, "when":format!("du {} au {}",date(&c["started"]),date(&c["last"]))
                });
                prepend(doc, "snapshots", snap, 3)?;
                self.desk.page = 0;
                self.desk.text.clear();
                self.desk.detail = None;
                "Recensement classé dans les copies hors connexion."
            }
            _ => return Err(STALE.into()),
        };
        if doc["census"].is_object() {
            doc["census"]["last"] = json!(now());
        }
        Ok((true, notice.into(), None))
    }
}

pub(super) fn render(s: &mut String, doc: &Value, branch: Option<&str>) {
    let c = &doc["census"];
    if !c.is_object() {
        s.push_str(r#"<details class="ad-census"><summary>Recenser une unité et ses sous-unités</summary>"#);
        if let Some(b) = branch {
            let _ = write!(
                s,
                r#"<p>Départ · <strong>{}</strong></p><p>Une unité par étape. Reprise dans cet espace, jusqu’à {MAX_UNITS} unités et 2 000 objets visibles.</p><button class="soft" data-op="deskCensusStart">Lire la première unité</button>"#,
                e(b)
            );
        } else {
            s.push_str("<p>Dans l’explorateur, choisissez une unité sous la racine du profil.</p>");
        }
        s.push_str("</details>");
        return;
    }
    let units = list(c, "units");
    let n = c["cursor"].as_u64().unwrap_or_default() as usize;
    let count = list(c, "rows").len();
    let done = c["done"] == true;
    let status = if !done {
        "en cours"
    } else if c["partial"] == true {
        "partiel"
    } else {
        "terminé"
    };
    let _ = write!(
        s,
        r#"<section class="ad-census stack"><h3>Recensement {status} · {} objets</h3><code>{}</code><small>{n} / {} unités traitées · Dernière étape le {}</small>"#,
        count,
        e(field(&c["units"][0], "dn")),
        units.len(),
        date(&c["last"])
    );
    if c["partial"] == true {
        s.push_str(
            r#"<p class="ws-alert">Relevé partiel. Une absence ne prouve aucune suppression.</p>"#,
        );
    }
    if done && n < units.len() {
        let _ = write!(
            s,
            "<p>Plafond de 2 000 objets atteint. {} unités en attente non lues.</p>",
            units.len() - n
        );
    }
    s.push_str("<details><summary>Détail par unité</summary><ul>");
    for (i, u) in units.iter().enumerate() {
        let label = if i >= n {
            "non lue".to_owned()
        } else if let Some(k) = u["count"].as_u64() {
            format!("{k} objets")
        } else {
            "ignorée".to_owned()
        };
        let _ = write!(
            s,
            "<li>{} · {label} {}</li>",
            e(field(u, "dn")),
            e(field(u, "warning"))
        );
    }
    s.push_str("</ul></details><div class=\"actions\">");
    if !done {
        if let Some(next) = units.get(n) {
            let _ = write!(
                s,
                "<small>Prochaine unité · {}</small>",
                e(field(next, "name"))
            );
        }
        if branch.is_some() {
            s.push_str(r#"<button class="soft" data-op="deskCensusResume">Lire la suite</button><button class="outline" data-op="deskCensusSkip">Ignorer cette branche</button>"#);
        } else {
            let _ = write!(s, "<small>{SELECT}</small>");
        }
    } else if count > 0 {
        s.push_str(r#"<button class="soft" data-op="deskCensusSave">Classer en copie hors connexion</button>"#);
    }
    s.push_str(r#"<button class="outline" data-op="deskCensusClear">Abandonner le recensement</button></div></section>"#);
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "OU=Exemple,DC=demo,DC=invalid";

    fn id(n: usize) -> String {
        format!("{n:08x}-3333-4444-8555-666666666666")
    }

    fn branch() -> Branch {
        Branch {
            name: "Exemple".into(),
            dn: BASE.into(),
            guid: id(0),
            live: true,
            ..Branch::default()
        }
    }

    fn child(base: &str, n: usize) -> Value {
        json!({"kind":"ou","name":format!("Zone {n}"),"id":id(n),"dn":format!("OU=Zone {n},{base}")})
    }

    fn object(base: &str, n: usize) -> Value {
        json!({"kind":"user","name":format!("Objet {n}"),"id":id(n),"dn":format!("CN=Objet {n},{base}"),"unused":"NE_PAS_COPIER"})
    }

    fn first(q: &Value) -> Data {
        let base = field(q, "base");
        assert_eq!(q["action"], "DirectoryBrowse");
        let (op, entries) = match (field(q, "op"), base) {
            ("tree", "DC=demo,DC=invalid") => (
                "tree",
                json!([{"id":id(0),"kind":"ou","name":"Exemple","dn":BASE}]),
            ),
            ("tree", BASE) => ("tree", json!([child(BASE, 1)])),
            ("list", BASE) => ("list", json!([object(BASE, 99)])),
            _ => panic!("Lecture imprévue"),
        };
        Ok(json!({"base":base,"op":op,"rows":entries}))
    }

    #[test]
    fn census_requests_pass_the_native_parser_before_cancellation() {
        let root = &crate::enterprise::active().scope;
        let b = Branch {
            dn: format!(r"OU=Exemple\, Est,{root}"),
            ..branch()
        };
        let mut c = open(&b).unwrap();
        let mut directory = crate::directory::Directory::default();
        let mut checked = Vec::new();
        let mut read = |q: &Value| {
            // Le point d’annulation se situe juste après la validation de la
            // portée et la construction de Request, avant toute connexion.
            let parsed = std::sync::atomic::AtomicBool::new(false);
            let stop = || {
                parsed.store(true, std::sync::atomic::Ordering::Relaxed);
                true
            };
            assert!(directory.browse(q, &stop).is_err());
            assert!(parsed.load(std::sync::atomic::Ordering::Relaxed));
            let base = field(q, "base");
            checked.push(field(q, "op").to_owned());
            let rows = if base == root {
                json!([{"id":b.guid,"kind":"ou","name":b.name,"dn":b.dn}])
            } else {
                assert_eq!(base, b.dn);
                if q["op"] == "tree" {
                    json!([])
                } else {
                    assert_eq!(q["kind"], "all");
                    assert_eq!(q["query"], "");
                    assert_eq!(q["recursive"], false);
                    json!([object(base, 9)])
                }
            };
            Ok(json!({"base":base,"op":q["op"],"rows":rows}))
        };
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(checked, ["tree", "tree", "list"]);
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], false);
    }

    #[test]
    fn census_recovers_after_interruption_but_rejects_replaced_or_unrelated_units() {
        let b = branch();
        let mut c = open(&b).unwrap();
        advance(&mut c, &b, &mut first, false).unwrap();
        assert_eq!(c["cursor"], 1);
        assert_eq!(c["done"], false);
        assert!(c["rows"][0]["unused"].is_null());
        let checkpoint = c.clone();
        let changed = Branch {
            guid: id(3),
            ..branch()
        };
        assert!(advance(&mut c, &changed, &mut |_| panic!(), false).is_err());
        assert!(advance(
            &mut c,
            &b,
            &mut |_| Err("Lecture interrompue".into()),
            false
        )
        .is_err());
        assert!(advance(
            &mut c,
            &b,
            &mut |q| {
                let mut r = first(q)?;
                r["rows"][0]["id"] = json!(id(4));
                Ok(r)
            },
            false
        )
        .is_err());
        assert!(advance(
            &mut c,
            &b,
            &mut |q| {
                if matches!(field(q, "base"), BASE | "DC=demo,DC=invalid") {
                    return first(q);
                }
                Ok(json!({"op":"tree","base":q["base"],"rows":[child(BASE,2)]}))
            },
            false
        )
        .is_err());
        assert_eq!(c, checkpoint);
        advance(&mut c, &b, &mut |_| panic!(), true).unwrap();
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], true);
        assert!(advance(&mut c, &b, &mut |_| panic!(), false).is_err());
    }

    #[test]
    fn census_limits_units_and_items_and_reports_incomplete_readings() {
        let b = branch();
        let mut c = open(&b).unwrap();
        let mut read = |q: &Value| {
            if field(q, "base") != BASE {
                return first(q);
            }
            let entries: Vec<_> = if q["op"] == "tree" {
                (1..=MAX_UNITS).map(|i| child(BASE, i)).collect()
            } else {
                (0..=MAX_ITEMS).map(|i| object(BASE, 1000 + i)).collect()
            };
            Ok(json!({"op":q["op"],"base":BASE,"rows":entries}))
        };
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(list(&c, "units").len(), MAX_UNITS);
        assert_eq!(list(&c, "rows").len(), MAX_ITEMS);
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], true);
        let mut html = String::new();
        render(&mut html, &json!({"census":c}), Some(&b.name));
        assert!(html.contains("Plafond"));
        assert!(!html.contains("deskCensusResume"));
        assert!(html.contains("hors plafond"));
    }

    #[test]
    fn census_covers_nested_units_and_projects_distinct_objects() {
        let b = branch();
        let mut c = open(&b).unwrap();
        advance(&mut c, &b, &mut first, false).unwrap();
        let mut read = |q: &Value| {
            let base = field(q, "base");
            if base == "DC=demo,DC=invalid" {
                return first(q);
            }
            let entries = if q["op"] == "tree" {
                if base == BASE {
                    json!([child(BASE, 1)])
                } else if base.starts_with("OU=Zone 1,") {
                    json!([child(base, 2)])
                } else {
                    json!([])
                }
            } else {
                assert_eq!(q["recursive"], false);
                if base.starts_with("OU=Zone 1,") {
                    json!([object(base, 99)])
                } else {
                    json!([object(base, 100)])
                }
            };
            Ok(
                json!({"op":q["op"],"base":base,"rows":entries,"partial":base.starts_with("OU=Zone 2,")}),
            )
        };
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(c["done"], false);
        assert_eq!(list(&c, "units").len(), 3);
        assert!(field(&c["units"][1], "warning").contains("répétés"));
        advance(&mut c, &b, &mut read, false).unwrap();
        assert_eq!(c["done"], true);
        assert_eq!(c["partial"], true);
        assert_eq!(list(&c, "rows").len(), 2);
        assert!(field(&c["units"][2], "warning").contains("partielle"));
    }

    #[test]
    fn census_interface_resumes_across_windows_and_requires_local_confirmation() {
        for op in [
            "deskCensusStart",
            "deskCensusResume",
            "deskCensusSkip",
            "deskCensusSave",
            "deskCensusSaveApply",
            "deskCensusClear",
            "deskCensusClearApply",
        ] {
            for k in ["adIndex", "adDesk", "adCensus"] {
                assert!(blocked(op, |f| f == k));
            }
        }
        let mut data = json!({"revision":0,"data":{}});
        let mut read = |q: &Value| {
            if q["action"] == "DirectoryDesk" {
                if q["op"] == "save" {
                    assert_eq!(q["expected"], data["revision"]);
                    data =
                        json!({"revision":data["revision"].as_u64().unwrap()+1,"data":q["data"]});
                } else {
                    assert_eq!(q["op"], "load");
                }
                return Ok(data.clone());
            }
            first(q)
        };
        let mut run = |s: &mut State, op: &str| {
            s.run(
                &json!({"op":op,"base":"OU=Interdit,DC=demo,DC=invalid"}),
                &[],
                &[],
                &mut read,
            )
        };
        let mut s = State::default();
        run(&mut s, "deskIndex").unwrap();
        assert!(run(&mut s, "deskCensusStart").is_err());
        s.branches.push(branch());
        s.branch = 1;
        let result = run(&mut s, "deskIndex").unwrap();
        assert!(field(&result, "html").contains("deskCensusStart"));
        let result = run(&mut s, "deskCensusStart").unwrap();
        assert!(field(&result, "html").contains("deskCensusResume"));
        let mut other = State::default();
        let page = run(&mut other, "deskIndex").unwrap();
        let html = field(&page, "html");
        assert!(html.contains("deskCensusClear") && !html.contains("deskCensusResume"));
        assert!(run(&mut other, "deskCensusResume").is_err());
        other.branches.push(branch());
        other.branch = 1;
        run(&mut other, "deskCensusSkip").unwrap();
        assert!(run(&mut s, "deskCensusResume").is_err());
        assert!(run(&mut other, "deskCensusSaveApply").is_err());
        run(&mut other, "deskCensusSave").unwrap();
        run(&mut other, "deskCancel").unwrap();
        assert!(run(&mut other, "deskCensusSaveApply").is_err());
        run(&mut other, "deskCensusSave").unwrap();
        let result = run(&mut other, "deskCensusSaveApply").unwrap();
        let html = field(&result, "html");
        assert!(html.contains("Objet 99") && html.contains("Lecture partielle"));
        assert!(other.desk.doc["census"].is_null());
        run(&mut other, "deskCensusStart").unwrap();
        assert!(run(&mut other, "deskCensusClearApply").is_err());
        let page = run(&mut other, "deskCensusClear").unwrap();
        let html = field(&page, "html");
        assert!(html.contains("deskCensusClearApply") && html.contains("deskCancel"));
        run(&mut other, "deskCensusClearApply").unwrap();
        assert!(other.desk.doc["census"].is_null());
        assert_eq!(list(&other.desk.doc, "snapshots").len(), 1);
    }
}
