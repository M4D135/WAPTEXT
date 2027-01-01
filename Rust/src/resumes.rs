//! Un résumé du parc par jour, gardé sur ce PC : des nombres par site, jamais un poste.
//! La page compte avec ses propres règles. Rust vérifie le total, les sites et les bornes
//! contre le relevé affiché, puis confie le résumé au coffre. Rien ne s’écrit sans l’accord
//! du technicien. Les repères et les notes suivent la même durée et le même effacement.
use crate::{
    coffre::{Coffre, Usage, UNREADABLE},
    prefs,
    releves::{heure, jours_depuis},
    string,
};
use serde_json::{json, Value};
use std::collections::HashSet;

type Res<T> = Result<T, String>;
/// Mesures de `resume.js`, dans le même ordre.
const KEYS: [&str; 11] = [
    "total", "online", "offline", "error", "upgrade", "auditError", "stale", "lost", "undated",
    "noInventory", "identity",
];
const SITES: usize = 300;
const NOTE: usize = 120;
const REFUSED: &str = "Résumé du jour refusé : il ne correspond pas au relevé affiché. Rien n’a été gardé.";
const GONE: &str = "Ce résumé n’est plus gardé. Relisez la liste.";
const NONE: &str = "Aucun résumé n’est gardé sur ce PC. Choisissez d’abord une durée.";

/// Relevé affiché. Les postes servent au contrôle, ils ne sont pas gardés.
pub(crate) struct Affiche<'a> {
    pub(crate) server: &'a str,
    pub(crate) user: &'a str,
    pub(crate) stamp: &'a str,
    pub(crate) hosts: &'a [Value],
    /// Lu en entier, à jour et relu dans cette session.
    pub(crate) complet: bool,
}

fn empty() -> Value {
    json!({"points":[],"a":null,"b":null})
}
fn text(v: &Value, max: usize) -> bool {
    v.as_str()
        .is_some_and(|s| s.chars().count() <= max && !s.chars().any(char::is_control))
}
fn counts(v: &Value, limit: u64) -> Option<u64> {
    let list = v.as_array().filter(|a| a.len() == KEYS.len())?;
    let bon = |n: &Value| n.is_null() || n.as_u64().is_some_and(|n| n <= limit);
    list.iter().all(bon).then(|| list[0].as_u64())?
}
/// Un résumé dont un nombre ou un site ne vient pas du relevé n’est pas gardé. Un nom de
/// poste glissé à la place d’un site est refusé ici.
fn check(point: &Value, hosts: &[Value]) -> Res<()> {
    let total = hosts.len() as u64;
    let bon = || {
        let known: HashSet<String> = hosts
            .iter()
            .flat_map(|h| ["businessSite", "site", "siteName"].map(|k| string(&h[k]).trim().to_uppercase()))
            .collect();
        let sites = point["sites"].as_array().filter(|a| a.len() <= SITES)?;
        let (mut sum, mut seen) = (0, HashSet::new());
        for site in sites {
            let [key, title, own] = site.as_array()?.as_slice() else { return None };
            let title_known = |s: &str| s == "NON RENSEIGNÉ" || known.contains(s);
            if !text(key, 200)
                || !text(title, 200)
                || !known.contains(string(key)) && !string(key).is_empty()
                || !title_known(&string(title).to_uppercase())
                || !seen.insert(string(key))
            {
                return None;
            }
            sum += counts(own, total)?;
        }
        let omitted = point["omitted"].as_u64()?;
        let whole = counts(&point["counts"], total)? == total;
        (point["keys"] == json!(KEYS)
            && point.as_object()?.len() == 4
            && whole
            && total > 0
            && (sum == total && omitted == 0 || sum < total && omitted > 0))
            .then_some(())
    };
    bon().ok_or_else(|| REFUSED.into())
}
fn age(point: &Value) -> Option<i64> {
    heure(string(&point["stamp"])).map(jours_depuis)
}
fn day(point: &Value) -> &str {
    string(&point["stamp"]).split(' ').next().unwrap_or("")
}
/// Retirer ce qui dépasse la durée. Une date à venir ou illisible part aussi.
fn trim(book: &mut Value, days: u16) {
    let keep = |p: &Value| age(p).is_some_and(|n| (0..=i64::from(days)).contains(&n));
    if let Some(points) = book["points"].as_array_mut() {
        points.retain(keep);
    }
    for mark in ["a", "b"] {
        if !keep(&book[mark]) {
            book[mark] = Value::Null;
        }
    }
}
fn load(coffre: &Coffre, owner: &str) -> Res<Value> {
    match coffre.read(Usage::Resumes, owner)? {
        Some(k) if k.value["points"].is_array() => Ok(k.value),
        Some(_) => Err(UNREADABLE.into()),
        None => Ok(empty()),
    }
}
/// Un fichier dont tout est trop ancien disparaît, quel que soit son compte. Les autres
/// sont raccourcis à leur prochaine ouverture.
pub(crate) fn purger(coffre: &Coffre, days: u16) -> Res<()> {
    let keep = |v: &Value| {
        let mut book = v.clone();
        trim(&mut book, days);
        book["points"].as_array().is_some_and(|p| !p.is_empty()) || !book["a"].is_null() || !book["b"].is_null()
    };
    let retenir = |usage, contenu: Option<&Value>| usage != Usage::Resumes || days > 0 && contenu.is_none_or(keep);
    coffre.retain(|e, contenu| retenir(e.usage, contenu), &[Usage::Resumes]).map(drop)
}

/// Une demande de la page. Chacune rend tout ce qui est gardé pour ce serveur et ce compte.
pub(crate) fn run(v: &Value, now: &Affiche) -> Res<Value> {
    prefs::keeping(|| {
        let op = string(&v["op"]);
        if !matches!(op, "read" | "days" | "keep" | "mark" | "note") {
            return Err("Demande inconnue pour un résumé du parc.".into());
        }
        let coffre = Coffre::profile()?;
        if op == "days" {
            let days = v["days"].as_u64().and_then(|n| u16::try_from(n).ok());
            let days = days.ok_or("Choisissez une durée de conservation.")?;
            prefs::summary_days(Some(days))?;
            purger(&coffre, days)?;
        }
        let days = prefs::summary_days(None)?;
        let reply = |book: &Value| {
            json!({"days":days,"choices":prefs::SUMMARY_DAYS,"points":book["points"],"a":book["a"],"b":book["b"]})
        };
        if now.user.is_empty() {
            return if op == "days" { Ok(reply(&empty())) } else { Err("Connectez-vous au serveur WAPT.".into()) };
        }
        let Some(limit) = days.filter(|n| *n > 0) else {
            return if matches!(op, "read" | "days") { Ok(reply(&empty())) } else { Err(NONE.into()) };
        };
        let owner = format!("{}\n{}", now.server, now.user);
        let mut book = load(&coffre, &owner)?;
        let before = book.clone();
        let mut previous = None;
        trim(&mut book, limit);
        let points = book["points"].as_array_mut().ok_or(UNREADABLE)?;
        match op {
            "keep" => {
                if !now.complet {
                    return Err("Relevé partiel ou périmé : il ne fait pas un résumé du jour.".into());
                }
                check(&v["point"], now.hosts)?;
                let lu = heure(now.stamp).ok_or(REFUSED)?;
                // Dernier résumé lu avant celui-ci, même plus tôt dans la journée : la page s’y compare.
                previous = points.iter().rfind(|p| heure(string(&p["stamp"])).is_some_and(|q| q < lu)).cloned();
                let mut point = v["point"].clone();
                point["stamp"] = json!(now.stamp);
                // Un résumé par jour : le dernier relevé remplace celui du matin, sa note reste.
                let same = points.iter().position(|p| day(p) == day(&point));
                if let Some(at) = same {
                    if heure(string(&points[at]["stamp"])).is_some_and(|q| q > lu) {
                        return Ok(reply(&book));
                    }
                    let old = points.remove(at);
                    if !old["note"].is_null() {
                        point["note"] = old["note"].clone();
                    }
                }
                points.push(point);
                points.sort_by_key(|p| heure(string(&p["stamp"])));
            }
            "mark" => {
                let slot = string(&v["slot"]);
                if !matches!(slot, "a" | "b") {
                    return Err("Repère inconnu.".into());
                }
                // Le repère est une copie : le relevé suivant du même jour ne le change pas.
                book[slot] = if v["stamp"].is_null() {
                    Value::Null
                } else {
                    points.iter().find(|p| p["stamp"] == v["stamp"]).cloned().ok_or(GONE)?
                };
            }
            "note" => {
                if !text(&v["text"], NOTE) {
                    return Err(format!("Note trop longue : {NOTE} caractères au plus. Rien n’a été écrit."));
                }
                let note = string(&v["text"]).trim();
                let point = points.iter_mut().find(|p| p["stamp"] == v["stamp"]).ok_or(GONE)?;
                if note.is_empty() {
                    point.as_object_mut().ok_or(UNREADABLE)?.remove("note");
                } else {
                    point["note"] = json!(note);
                }
            }
            _ => (),
        }
        if book != before {
            coffre.write(Usage::Resumes, &owner, &book)?;
        }
        let mut out = reply(&book);
        out["previous"] = json!(previous);
        Ok(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SERVEUR: &str = "https://wapt.exemple.invalid";

    fn stamp(ago: i64, time: &str) -> String {
        let d = crate::ops::local_time(crate::clock::utc()).date() - time::Duration::days(ago);
        format!("{:02}/{:02}/{} {time}", d.day(), d.month() as u8, d.year())
    }
    fn hosts(n: usize, bad: usize) -> Vec<Value> {
        let un = |i| json!({"name":format!("PC-{i}"),"businessSite":if i % 2 == 0 {"Nord"} else {"Sud"},
            "status":if i < bad {"ERROR"} else {"OK"}});
        (0..n).map(un).collect()
    }
    fn point(n: u64, bad: u64) -> Value {
        let own = |n: u64, bad: u64| json!([n, n, 0, bad, 0, null, 0, 0, 0, 0, 0]);
        let (north, south) = (n.div_ceil(2), n / 2);
        json!({"keys":KEYS,"counts":own(n, bad),"omitted":0,
            "sites":[["NORD","Nord",own(north, bad.min(north))],["SUD","Sud",own(south, 0)]]})
    }
    fn dire(user: &str, at: &str, hosts: &[Value], v: Value) -> Res<Value> {
        run(&v, &Affiche { server: SERVEUR, user, stamp: at, hosts, complet: true })
    }
    fn lire(user: &str) -> Value {
        dire(user, "", &[], json!({"op":"read"})).unwrap()
    }
    fn garder(at: &str, n: u64, bad: u64) -> Res<Value> {
        dire("a", at, &hosts(n as usize, bad as usize), json!({"op":"keep","point":point(n, bad)}))
    }
    fn stamps(v: &Value) -> Vec<&str> {
        v["points"].as_array().unwrap().iter().map(|p| string(&p["stamp"])).collect()
    }

    #[test]
    fn les_mesures_sont_celles_de_la_page() {
        let page = include_str!("../interface/resume.js");
        let list = page.split_once("const MEASURES=[").unwrap().1.split_once("].map(").unwrap().0;
        let mut rest = list;
        for key in KEYS {
            rest = rest.split_once(&format!("['{key}',")).unwrap_or_else(|| panic!("{key}")).1;
        }
        assert_eq!(list.matches("['").count(), KEYS.len());
    }

    #[test]
    fn rien_ne_se_garde_sans_accord_et_la_duree_efface() {
        assert_eq!(lire("a")["days"], Value::Null);
        assert_eq!(garder(&stamp(0, "00:00:01"), 4, 1).unwrap_err(), NONE);
        let jours = |n: u16| dire("a", "", &[], json!({"op":"days","days":n}));
        assert!(jours(8).is_err() && lire("a")["days"].is_null());
        assert_eq!(jours(90).unwrap()["choices"], json!([0, 30, 90, 365]));
        for (ago, bad) in [(60, 0), (8, 1), (0, 2)] {
            garder(&stamp(ago, "00:00:01"), 4, bad).unwrap();
        }
        let old = stamp(60, "00:00:01");
        dire("a", "", &[], json!({"op":"mark","slot":"a","stamp":old})).unwrap();
        assert_eq!(stamps(&lire("a")).len(), 3);
        assert_eq!(lire("b")["points"], json!([]), "un autre compte ne lit rien");
        // Réduire la durée retire aussi le repère posé sur un point trop ancien.
        let court = jours(30).unwrap();
        assert_eq!((stamps(&court).len(), &court["a"]), (2, &Value::Null));
        assert_eq!(jours(0).unwrap()["points"], json!([]));
        assert!(Coffre::profile().unwrap().entries().unwrap().is_empty());
        assert_eq!(jours(30).unwrap()["points"], json!([]), "effacé, pas caché");
    }

    #[test]
    fn un_seul_resume_par_jour_et_un_repere_fige() {
        dire("a", "", &[], json!({"op":"days","days":30})).unwrap();
        let (tot, tard) = (stamp(0, "00:00:01"), stamp(0, "00:00:02"));
        garder(&tot, 4, 1).unwrap();
        dire("a", "", &[], json!({"op":"note","stamp":tot,"text":" Panne réseau "})).unwrap();
        dire("a", "", &[], json!({"op":"mark","slot":"b","stamp":tot})).unwrap();
        let v = garder(&tard, 6, 3).unwrap();
        assert_eq!((stamps(&v), &v["points"][0]["note"]), (vec![tard.as_str()], &json!("Panne réseau")));
        assert_eq!((&v["previous"]["stamp"], &v["previous"]["counts"][3]), (&json!(tot), &json!(1)));
        assert_eq!((&v["b"]["stamp"], &v["b"]["counts"][0]), (&json!(tot), &json!(4)));
        // Un relevé plus ancien, venu d’une autre fenêtre, ne remplace pas le dernier.
        assert_eq!(stamps(&garder(&tot, 4, 1).unwrap()), [tard.as_str()]);
        let mut encore = garder(&tot, 4, 1).unwrap();
        encore["previous"] = Value::Null;
        assert_eq!(lire("a"), encore);
        for bad in [json!({"op":"list"}), json!({"op":"note","stamp":tot,"text":"x"}), json!({"op":"note","stamp":tard,"text":"x".repeat(121)}),
            json!({"op":"note","stamp":tard,"text":"a\nb"}), json!({"op":"mark","slot":"c","stamp":tard}),
            json!({"op":"mark","slot":"a","stamp":tot})] {
            assert!(dire("a", "", &[], bad.clone()).is_err(), "{bad}");
        }
        let v = dire("a", "", &[], json!({"op":"note","stamp":tard,"text":""})).unwrap();
        assert!(v["points"][0].get("note").is_none());
        assert!(dire("a", "", &[], json!({"op":"mark","slot":"b","stamp":null})).unwrap()["b"].is_null());
    }

    #[test]
    fn un_resume_etranger_au_releve_est_refuse() {
        dire("a", "", &[], json!({"op":"days","days":30})).unwrap();
        let (at, list) = (stamp(0, "00:00:01"), hosts(4, 1));
        let essai = |p: Value| dire("a", &at, &list, json!({"op":"keep","point":p}));
        let changer = |chemin: &str, valeur: Value| {
            let mut p = point(4, 1);
            *p.pointer_mut(chemin).unwrap() = valeur;
            p
        };
        // Un nom de poste ne passe ni pour un site, ni pour un titre, ni en champ de plus.
        let mut plus = point(4, 1);
        plus["hosts"] = json!(["PC-1"]);
        for p in [plus, changer("/sites/0/0", json!("PC-1")), changer("/sites/0/1", json!("PC-1")),
            changer("/counts/0", json!(5)), changer("/counts/3", json!(5)), changer("/counts/3", json!("1")),
            changer("/sites/0/2/0", json!(1)), changer("/sites/1/0", json!("NORD")), changer("/keys/0", json!("autre")),
            changer("/omitted", json!(1)), json!({}), Value::Null] {
            assert_eq!(essai(p.clone()).unwrap_err(), REFUSED, "{p}");
        }
        let demande = json!({"op":"keep","point":point(4, 1)});
        let partiel = Affiche { server: SERVEUR, user: "a", stamp: &at, hosts: &list, complet: false };
        assert!(run(&demande, &partiel).unwrap_err().contains("partiel"));
        assert!(dire("", &at, &list, demande.clone()).is_err());
        assert_eq!(lire("a")["points"], json!([]));
        let v = essai(point(4, 1)).unwrap();
        assert!(!v.to_string().contains("PC-"));
        assert_eq!(v["points"][0]["counts"][5], Value::Null, "inconnu reste inconnu");
    }
}
