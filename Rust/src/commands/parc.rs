//! Questions sur le parc déjà relevé : comparer deux postes, trouver les doublons, les champs vides,
//! les postes silencieux et les erreurs par site. Rien n’est demandé au serveur.
use super::{clean, key, matched, prop, Lecture, FIELDS};
use crate::{insights, queries::identity, string};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use time::{Date, OffsetDateTime};

type Res<T> = Result<T, String>;
/// Champs qui devraient désigner un seul poste.
const UNIQUE: [&str; 3] = ["uuid", "name", "fqdn"];
const NOWHERE: &str = "Non renseigné";

/// Une ligne de liste. Les quatre premières clés sont toujours là, les autres seulement renseignées.
pub(super) fn row(h: &Value) -> Value {
    let mut out = json!({"name":prop(h,"name"),"status":prop(h,"status"),"site":prop(h,"businessSite"),"uuid":prop(h,"uuid")});
    for (label, k) in FIELDS {
        let v = prop(h, k);
        if !v.is_empty() {
            out[*label] = json!(v)
        }
    }
    out
}
/// Fiche désignée sans ambiguïté par son nom, son DNS ou son UUID.
pub(super) fn one<'a>(hosts: &'a [Value], id: &str) -> Res<&'a Value> {
    let id = id.trim();
    if id.is_empty() {
        return Err("Nom ou UUID requis.".into());
    }
    let mut found = hosts.iter().filter(|h| {
        ["name", "fqdn", "uuid"]
            .iter()
            .any(|k| string(&h[k]).eq_ignore_ascii_case(id))
    });
    let h = found.next().ok_or("Fiche absente de cet inventaire.")?;
    if found.next().is_some() {
        return Err("Plusieurs fiches correspondent. Utilisez un UUID unique.".into());
    }
    Ok(h)
}
/// Ce qui manque sous une liste coupée. Une liste entière ne dit rien.
pub(super) fn cut(count: usize, l: &Lecture) -> String {
    if count <= l.rows {
        return String::new();
    }
    let next = if l.cli {
        "Affinez ou ajoutez --limit."
    } else {
        "Affinez ou utilisez hosts.filter dans l’interface."
    };
    format!("\nAperçu de {} fiches. {next}", l.rows)
}
fn whole(hosts: &[Value]) -> Vec<bool> {
    // Un champ absent de tout le relevé est inconnu, pas vide.
    FIELDS
        .iter()
        .map(|(_, k)| hosts.iter().any(|h| !prop(h, k).is_empty()))
        .collect()
}

fn compare(args: &[String], l: &Lecture, out: &mut Value) -> Res<String> {
    let (a, b) = (one(l.hosts, &args[0])?, one(l.hosts, &args[1])?);
    if std::ptr::eq(a, b) {
        return Err("Les deux noms désignent la même fiche.".into());
    }
    let (mut rows, mut lines) = (vec![], vec![]);
    let (mut same, mut empty) = (0, 0);
    let shown = |s: &str| if s.is_empty() { "–".to_owned() } else { s.to_owned() };
    for (label, k) in FIELDS {
        let (x, y) = (prop(a, k), prop(b, k));
        let state = if x.is_empty() && y.is_empty() {
            empty += 1;
            "empty"
        } else if x == y {
            same += 1;
            "same"
        } else {
            lines.push(format!("{label:<11} {:<32} {}", shown(&x), shown(&y)));
            "different"
        };
        rows.push(json!({"field":label,"left":x,"right":y,"state":state}));
    }
    let title = format!("{} · {}", prop(a, "name"), prop(b, "name"));
    out["count"] = json!(lines.len());
    out["rows"] = json!(rows);
    lines.insert(
        0,
        format!("{title}\n{} différences · {same} champs identiques · {empty} vides des deux côtés", lines.len()),
    );
    Ok(lines.join("\n"))
}

fn duplicates(args: &[String], l: &Lecture, out: &mut Value) -> Res<String> {
    let asked = args.first().map(|s| s.to_ascii_lowercase());
    if asked.as_deref().is_some_and(|s| !UNIQUE.contains(&s)) {
        return Err("Doublons cherchés dans uuid, name ou fqdn.".into());
    }
    let (mut rows, mut lines, mut groups) = (vec![], vec![], 0);
    let mut totals = json!({});
    for field in UNIQUE.into_iter().filter(|f| asked.as_deref().is_none_or(|a| a == *f)) {
        let mut found = BTreeMap::<String, Vec<&Value>>::new();
        for h in l.hosts {
            let raw = clean(string(&h[field]));
            let id = match field {
                "uuid" if identity::issue(&raw).is_some() => continue,
                "uuid" => identity::key(&raw),
                _ => raw.trim().trim_end_matches('.').to_lowercase(),
            };
            if !id.is_empty() {
                found.entry(id).or_default().push(h)
            }
        }
        found.retain(|_, hosts| hosts.len() > 1);
        let shared: usize = found.values().map(Vec::len).sum();
        totals[field] = json!({"groups":found.len(),"hosts":shared});
        groups += found.len();
        lines.push(match found.len() {
            0 => format!("{field:<6} aucun doublon"),
            n => format!("{field:<6} {n} valeurs partagées par {shared} fiches"),
        });
        for (id, hosts) in found {
            if rows.len() < l.rows {
                let names: Vec<_> = hosts.iter().take(4).map(|h| prop(h, "name")).collect();
                let more = if hosts.len() > 4 { " …" } else { "" };
                lines.push(format!("  {id} · {} fiches · {}{more}", hosts.len(), names.join(", ")));
            }
            for h in hosts {
                let mut r = row(h);
                r["shared"] = json!(field);
                r["value"] = json!(id);
                rows.push(r);
            }
        }
    }
    let count = rows.len();
    out["count"] = json!(groups);
    out["totals"] = totals;
    rows.truncate(l.rows);
    out["rows"] = json!(rows);
    Ok(lines.join("\n") + &cut(count, l))
}

fn fields_empty(args: &[String], l: &Lecture, out: &mut Value) -> Res<String> {
    let ids = matched(l.hosts, args)?;
    let known = whole(l.hosts);
    let (mut rows, mut lines) = (vec![], vec![]);
    for ((label, k), known) in FIELDS.iter().zip(known) {
        let missing = ids.iter().filter(|&&i| prop(&l.hosts[i], k).is_empty()).count();
        if !known {
            lines.push(format!("{label:<11} absent du relevé"));
            rows.push(json!({"field":label,"missing":null,"total":ids.len()}));
        } else {
            lines.push(format!("{label:<11} {missing:>6} vides"));
            rows.push(json!({"field":label,"missing":missing,"total":ids.len()}));
        }
    }
    out["count"] = json!(ids.len());
    out["rows"] = json!(rows);
    Ok(format!("{} / {} fiches\n{}", ids.len(), l.hosts.len(), lines.join("\n")))
}

fn hosts_empty(args: &[String], l: &Lecture, out: &mut Value) -> Res<String> {
    let k = key(&args[0])?;
    let ids = matched(l.hosts, &args[1..])?;
    if l.hosts.iter().all(|h| prop(h, k).is_empty()) {
        return Err("Ce champ est absent de tout le relevé. Il est inconnu, pas vide.".into());
    }
    let found: Vec<_> = ids.into_iter().map(|i| &l.hosts[i]).filter(|h| prop(h, k).is_empty()).collect();
    let mut s = format!("{} fiches sans {}", found.len(), args[0].to_ascii_lowercase());
    for h in found.iter().take(l.rows) {
        s += &format!("\n{:<16} {:<12} {}", prop(h, "name"), prop(h, "status"), prop(h, "businessSite"));
    }
    out["count"] = json!(found.len());
    out["rows"] = json!(found.iter().take(l.rows).map(|h| row(h)).collect::<Vec<_>>());
    Ok(s + &cut(found.len(), l))
}

fn silent(args: &[String], l: &Lecture, today: Date, out: &mut Value) -> Res<String> {
    let days = args[0]
        .parse::<i64>()
        .ok()
        .filter(|n| (1..=36_500).contains(n))
        .ok_or("Nombre de jours attendu, de 1 à 36500.")?;
    let ids = matched(l.hosts, &args[1..])?;
    let total = ids.len();
    let mut undated = 0;
    let mut found = vec![];
    for h in ids.into_iter().map(|i| &l.hosts[i]) {
        match crate::studio::day(&prop(h, "contact")) {
            Some(d) => {
                let age = (today - d).whole_days();
                if age > days {
                    found.push((age, h))
                }
            }
            None => undated += 1,
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| prop(a.1, "name").cmp(&prop(b.1, "name"))));
    let mut s = format!(
        "{} postes sans contact depuis plus de {days} jours sur {total} · {undated} sans date de contact",
        found.len()
    );
    let mut rows = vec![];
    for (age, h) in found.iter().take(l.rows) {
        s += &format!("\n{:<16} {age:>5} jours  {}", prop(h, "name"), prop(h, "businessSite"));
        let mut r = row(h);
        r["days"] = json!(age);
        rows.push(r);
    }
    out["count"] = json!(found.len());
    out["undated"] = json!(undated);
    out["rows"] = json!(rows);
    Ok(s + &cut(found.len(), l))
}

fn site_errors(args: &[String], l: &Lecture, out: &mut Value) -> Res<String> {
    let ids = matched(l.hosts, args)?;
    let mut sites = BTreeMap::<String, [usize; 3]>::new();
    for h in ids.iter().map(|&i| &l.hosts[i]) {
        let name = Some(prop(h, "businessSite")).filter(|s| !s.is_empty());
        let row = sites.entry(name.unwrap_or_else(|| NOWHERE.into())).or_default();
        row[2] += 1;
        match insights::state(&h["status"], false).as_str() {
            "Erreur" => row[0] += 1,
            insights::UPGRADE => row[1] += 1,
            _ => (),
        }
    }
    let mut list: Vec<_> = sites.into_iter().collect();
    list.sort_by(|a, b| b.1[0].cmp(&a.1[0]).then_with(|| a.0.cmp(&b.0)));
    let errors: usize = list.iter().map(|(_, n)| n[0]).sum();
    let mut s = format!("{errors} postes avec une erreur de paquet sur {}", ids.len());
    let mut rows = vec![];
    for (site, [error, upgrade, total]) in &list {
        if *error > 0 && rows.len() < l.rows.max(100) {
            s += &format!("\n{error:>6} sur {total:<6} {site} · {upgrade} à mettre à jour");
        }
        rows.push(json!({"site":site,"error":error,"upgrade":upgrade,"total":total}));
    }
    out["count"] = json!(errors);
    out["rows"] = json!(rows);
    Ok(s)
}

/// Jour affiché sur ce PC. Le serveur écrit ses dates sans fuseau : la comparaison porte sur les jours.
pub(super) fn today() -> Date {
    #[cfg(test)]
    return crate::clock::utc().date();
    #[cfg(not(test))]
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc()).date()
}
pub(super) fn run(name: &str, args: &[String], l: &Lecture, out: &mut Value) -> Option<Res<String>> {
    Some(match name {
        "hosts.compare" => compare(args, l, out),
        "hosts.duplicates" => duplicates(args, l, out),
        "hosts.empty" => hosts_empty(args, l, out),
        "hosts.silent" => silent(args, l, today(), out),
        "fields.empty" => fields_empty(args, l, out),
        "sites.errors" => site_errors(args, l, out),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::run;
    use super::*;
    use time::Duration;

    fn ago(days: i64) -> String {
        format!("{}T08:30:00", today() - Duration::days(days))
    }
    /// Petit parc fictif. Les postes 1 et 2 partagent un UUID, 3 et 4 un nom, 4 n’a pas de contact.
    fn hosts() -> Vec<Value> {
        let shared = "aaaaaaaa-2222-4333-8444-bbbbbbbbbbbb";
        vec![
            json!({"name":"PC-01","fqdn":"pc-01.exemple.test","uuid":shared,"businessSite":"VA","status":"ERROR","contact":ago(3),"version":"2.6.1"}),
            json!({"name":"PC-02","fqdn":"PC-02.exemple.test.","uuid":shared.to_uppercase(),"businessSite":"VA","status":"FAILED","contact":ago(45),"version":"2.6.1"}),
            json!({"name":"PC-03","fqdn":"pc-02.exemple.test","uuid":"ffffffff-ffff-ffff-ffff-ffffffffffff","businessSite":"AM","status":"TO-UPGRADE","contact":ago(90),"version":""}),
            json!({"name":"pc-03","fqdn":"","uuid":"ffffffff-ffff-ffff-ffff-ffffffffffff","businessSite":"","status":"OK","contact":""}),
        ]
    }
    fn ask(line: &str) -> Res<Value> {
        run(line, &hosts(), 3, Some(&json!({"user":"demo"})), true).map(|mut d| d["outputs"][0].take())
    }
    fn names(o: &Value) -> Vec<&str> {
        o["rows"].as_array().unwrap().iter().map(|r| string(&r["name"])).collect()
    }
    #[test]
    fn doublons_sans_les_identifiants_absents_ou_generiques() {
        let o = ask("hosts.duplicates").unwrap();
        assert_eq!(o["count"], 3);
        assert_eq!(o["totals"]["uuid"], json!({"groups":1,"hosts":2}));
        assert_eq!(o["totals"]["name"], json!({"groups":1,"hosts":2}));
        // Le point final d’un DNS ne fait pas un autre poste.
        assert_eq!(o["totals"]["fqdn"], json!({"groups":1,"hosts":2}));
        assert_eq!(names(&o), ["PC-01", "PC-02", "PC-03", "pc-03", "PC-02", "PC-03"]);
        assert_eq!(o["rows"][5]["shared"], "fqdn");
        assert_eq!(names(&ask("hosts.duplicates NAME").unwrap()), ["PC-03", "pc-03"]);
        assert!(ask("hosts.duplicates site").unwrap_err().contains("uuid, name ou fqdn"));
    }
    #[test]
    fn comparaison_champ_par_champ() {
        let o = ask("hosts.compare PC-01 PC-02").unwrap();
        let state = |field: &str| {
            let rows = o["rows"].as_array().unwrap();
            string(&rows.iter().find(|r| r["field"] == field).unwrap()["state"]).to_owned()
        };
        assert_eq!([state("site"), state("status"), state("model")], ["same", "different", "empty"]);
        assert!(string(&o["text"]).starts_with("PC-01 · PC-02\n5 différences · 2 champs identiques"), "{}", o["text"]);
        assert_eq!(ask("hosts.compare PC-01 pc-01.exemple.test").unwrap_err(), "Les deux noms désignent la même fiche.");
        assert!(ask("hosts.compare PC-01 PC-03").unwrap_err().contains("Plusieurs fiches"));
        assert!(ask("hosts.compare PC-01 PC-99").unwrap_err().contains("absente"));
    }
    /// Vide chez un poste, ou absent de tout le relevé : ce sont deux réponses différentes.
    #[test]
    fn champ_vide_ou_champ_inconnu() {
        let o = ask("fields.empty").unwrap();
        let missing = |field: &str| {
            let rows = o["rows"].as_array().unwrap();
            rows.iter().find(|r| r["field"] == field).unwrap()["missing"].clone()
        };
        assert_eq!([missing("name"), missing("agent"), missing("os")], [json!(0), json!(2), Value::Null]);
        assert!(string(&o["text"]).contains("os          absent du relevé"));
        assert_eq!(names(&ask("hosts.empty agent").unwrap()), ["PC-03", "pc-03"]);
        assert_eq!(names(&ask("hosts.empty agent site AM").unwrap()), ["PC-03"]);
        assert!(ask("hosts.empty os").unwrap_err().contains("absent de tout le relevé"));
        assert!(ask("hosts.empty user").unwrap_err().contains("Champ inconnu"));
    }
    #[test]
    fn postes_silencieux_du_plus_ancien_au_plus_recent() {
        let o = ask("hosts.silent 30").unwrap();
        assert_eq!(names(&o), ["PC-03", "PC-02"]);
        assert_eq!([&o["rows"][0]["days"], &o["count"], &o["undated"]], [&json!(90), &json!(2), &json!(1)]);
        // « Depuis plus de 45 jours » ne compte pas le poste vu il y a 45 jours.
        assert_eq!(names(&ask("hosts.silent 45").unwrap()), ["PC-03"]);
        assert_eq!(names(&ask("hosts.silent 30 site VA").unwrap()), ["PC-02"]);
        for bad in ["0", "-1", "trente", "36501"] {
            assert!(ask(&format!("hosts.silent \"{bad}\"")).unwrap_err().contains("de 1 à 36500"), "{bad}");
        }
    }
    #[test]
    fn erreurs_par_site_et_sites_sans_nom() {
        let o = ask("sites.errors").unwrap();
        assert_eq!(
            o["rows"],
            json!([{"site":"VA","error":2,"upgrade":0,"total":2},{"site":"AM","error":0,"upgrade":1,"total":1},{"site":NOWHERE,"error":0,"upgrade":0,"total":1}])
        );
        assert!(string(&o["text"]).starts_with("2 postes avec une erreur de paquet sur 4"));
    }
    #[test]
    fn campagne_simulee_aux_memes_limites_que_l_ecran() {
        let owner = json!({"user":"demo"});
        let demo = crate::terminal::demo();
        let plan = |packages: &str| run(&format!("campaign.plan \"{packages}\" 5 50 order"), &demo, 1, Some(&owner), true);
        let o = plan("demo-agent, demo-outil").unwrap()["outputs"][0].take();
        assert_eq!([&o["packages"], &o["actions"], &o["offline"]], [&json!(["demo-agent", "demo-outil"]), &json!(3792), &json!(948)]);
        assert_eq!([&o["waves"][0]["size"], &o["waves"][0]["actions"]], [&json!(5), &json!(10)]);
        assert!(string(&o["text"]).starts_with("Simulation, aucun envoi · 2 paquets · 3792 actions"), "{}", o["text"]);
        let twelve = (1..=12).map(|i| format!("demo-{i}")).collect::<Vec<_>>().join(" ");
        assert!(plan(&twelve).is_ok());
        for (bad, why) in [
            (format!("{twelve} demo-13"), "entre 1 et 12"),
            (" ".into(), "entre 1 et 12"),
            ("demo-agent DEMO-AGENT".into(), "répété"),
            ("demo-agent(=1.0)".into(), "sans version"),
        ] {
            assert!(plan(&bad).unwrap_err().contains(why), "{bad}");
        }
        let wide = vec![json!({"name":"DEMO"}); 10_001];
        let e = run(&format!("campaign.plan \"{twelve}\" 5 50 order"), &wide, 1, Some(&owner), true).unwrap_err();
        assert!(e.contains("120 000"), "{e}");
        // Les interrupteurs de l’écran valent aussi pour la commande.
        for id in ["campaign", "waves", "Lots"] {
            let line = "campaign.plan demo-agent 5 50 order";
            let e = super::super::run_with(line, &demo, 1, Some(&owner), false, &|k| k == id).unwrap_err();
            assert_eq!(e, "Fonction désactivée dans la configuration.", "{id}");
        }
    }
}
