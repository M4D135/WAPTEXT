//! Recherche d’un compte ou d’un groupe depuis Ctrl + K. Lectures seules, menées
//! sur une copie de l’accès : l’Explorateur garde sa fiche et sa sélection.
use super::*;
use crate::directory::{digits, name_parts, numbers};

const ASK: &str = "Demande incomplète. Relancez la recherche.";
const ELSEWHERE: &str = "Ce compte relève d’un autre domaine que celui de la console.";
/// Réponses rendues. Au-delà, la saisie doit être précisée.
const FOUND: usize = 50;
/// Noms voisins proposés quand rien ne répond exactement.
const NEAR: usize = 8;
pub(crate) fn run(v: &Value, read: &mut Read) -> Data {
    let known = |k: &String| matches!(k.as_str(), "action" | "op" | "target" | "kind" | "text");
    if field(v, "op") != "find" || !v.as_object().is_some_and(|o| o.keys().all(known)) {
        return Err(ASK.into());
    }
    find(v, read)
}

fn phones(row: &Value) -> Vec<&str> {
    ["phone", "mobile", "otherPhone", "otherMobile"]
        .iter()
        .flat_map(|k| field(row, k).split(" ; "))
        .filter(|n| !n.is_empty())
        .collect()
}
/// Lettres à changer, à ajouter ou à retirer pour passer d’un mot à l’autre.
fn distance(a: &str, b: &str) -> usize {
    let b = b.chars().collect::<Vec<_>>();
    let mut line = (0..=b.len()).collect::<Vec<_>>();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut line[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let best = (corner + usize::from(x != *y)).min(line[j] + 1);
            corner = std::mem::replace(&mut line[j + 1], 0);
            line[j + 1] = best.min(corner + 1);
        }
    }
    line[b.len()]
}
/// Écart entre la saisie et une personne. `None` : aucun mot ne se ressemble.
fn gap(typed: &[String], row: &Value) -> Option<usize> {
    let names = fold(
        &["name", "display", "account"]
            .map(|k| field(row, k))
            .join(" "),
    );
    let names = name_parts(&names);
    let mut like = false;
    let mut total = 0;
    for word in typed {
        let size = word.chars().count();
        let best = names.iter().map(|n| distance(word, n)).min()?.min(size);
        like |= size > 2 && best <= (size / 3).max(1);
        total += best;
    }
    like.then_some(total)
}
fn person(row: &Value) -> Value {
    let mut out = json!({"unit":relations::unit(field(row,"dn")),
        "login":account(field(row,"account")),"phones":phones(row)});
    for key in [
        "id",
        "kind",
        "name",
        "display",
        "account",
        "title",
        "department",
        "mail",
        "enabled",
        "locked",
    ] {
        out[key] = row[key].clone();
    }
    out
}

fn find(v: &Value, read: &mut Read) -> Data {
    let kind = field(v, "kind");
    if !matches!(kind, "user" | "group") {
        return Err(ASK.into());
    }
    let typed = field(v, "text");
    let text = if typed.contains('\\') {
        account(typed).ok_or(ELSEWHERE)?
    } else {
        typed.to_owned()
    };
    let ask = |near: bool, read: &mut Read| {
        let raw = read(
            &json!({"action":"DirectoryBrowse","op":"lookup","kind":kind,
            "query":text,"near":near}),
        )?;
        rows(raw, "list", "")
    };
    let (mut found, mut warning) = ask(false, read)?;
    if let Some(number) = digits(&text) {
        // Le serveur compare les chiffres dans l’ordre, avec n’importe quoi entre eux.
        let ends = |p: &&str| numbers(p).any(|d| d.ends_with(&number));
        let named = fold(&text);
        found.retain(|row| {
            phones(row).iter().any(ends)
                || matches_terms(&named, row, &["name", "display", "account"])
        });
    }
    // Un identifiant de trois lettres se trouve aussi dans des centaines de noms, et rien ne permet de
    // le préciser. Il passe devant eux. Si l’annuaire a coupé sa liste avant lui, il se relit seul.
    let typed = fold(text.trim());
    let login = account(&text);
    let rank = |row: &Value| {
        let is = |k: &&str| fold(field(row, k)) == typed;
        let named = login
            .as_ref()
            .is_some_and(|l| field(row, "account").to_lowercase() == *l);
        if named || ["upn", "mail"].iter().any(is) {
            0
        } else {
            1 + u8::from(!["name", "display"].iter().any(is))
        }
    };
    let word = kind == "user" && !typed.contains(char::is_whitespace);
    if word && !warning.is_empty() && !found.iter().any(|row| rank(row) == 0) {
        found.extend(login.as_deref().and_then(|login| exact(login, read)));
    }
    found.sort_by_key(rank);
    // Une liste coupée ne prouve pas une absence. Aucun nom voisin n’est alors proposé.
    let near = found.is_empty() && warning.is_empty();
    let typed = name_parts(&typed)
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if near && typed.iter().any(|w| w.chars().count() > 2) {
        match ask(true, read) {
            Ok((others, _)) => {
                let mut close = others
                    .into_iter()
                    .filter_map(|row| gap(&typed, &row).map(|n| (n, row)))
                    .collect::<Vec<_>>();
                close.sort_by_key(|(n, _)| *n);
                close.truncate(NEAR);
                found = close.into_iter().map(|(_, row)| row).collect();
            }
            Err(reason) => warning = format!("Noms voisins non lus. {reason}"),
        }
    }
    let total = found.len();
    Ok(
        json!({"op":"find","kind":kind,"near":near,"total":total,"warning":warning,
        "rows":found.iter().take(FOUND).map(person).collect::<Vec<_>>()}),
    )
}

/// Un seul compte, relu par son nom d’ouverture de session.
fn exact(login: &str, read: &mut Read) -> Option<Value> {
    let ask = json!({"action":"DirectoryBrowse","op":"list","kind":"user","query":login,"recursive":true});
    let (mut list, _) = rows(read(&ask).ok()?, "list", "").ok()?;
    // Le filtre exact répond aussi à un nom affiché.
    list.retain(|row| row["kind"] == "user" && field(row, "account").to_lowercase() == login);
    // Deux réponses ne désignent personne.
    (list.len() == 1).then(|| list.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "11111111-2222-3333-4444-555555555555";
    fn silent(_: &Value) -> Data {
        panic!("Lecture non sollicitée")
    }
    fn row(name: &str, account: &str) -> Value {
        json!({"id":ID,"kind":"user","dn":format!("CN={name},OU=Test,DC=example,DC=test"),
            "name":name,"display":name,"account":account})
    }

    #[test]
    fn une_demande_hors_liste_n_atteint_pas_l_annuaire() {
        for bad in [
            json!({"op":"find","kind":"computer","text":"abc"}),
            json!({"op":"find","kind":"user","text":"abc","filter":"(cn=*)"}),
            json!({"op":"find","kind":"user","text":"abc","server":"dc.example.test"}),
            json!({"op":"card","id":ID}),
            json!({"op":"find","kind":"user","text":"abc","id":ID}),
            json!({"op":"accountUnlock","id":ID}),
            json!({"op":"find","kind":"user","text":"AUTRE\\camille"}),
            json!([]),
        ] {
            assert!(run(&bad, &mut silent).is_err(), "{bad}");
        }
    }
    #[test]
    fn la_distance_compte_les_lettres_et_ecarte_ce_qui_ne_ressemble_pas() {
        for (a, b, n) in [
            ("martin", "martin", 0),
            ("martni", "martin", 2),
            ("camile", "camille", 1),
            ("", "abc", 3),
            ("abc", "", 3),
            ("chat", "chien", 3),
        ] {
            assert_eq!(distance(a, b), n, "{a} {b}");
        }
        let typed = |s: &str| {
            name_parts(s)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let camille = row("Camille Exemple", "camille.exemple");
        assert_eq!(gap(&typed("camile exemple"), &camille), Some(1));
        assert_eq!(gap(&typed("zorglub"), &camille), None);
    }
    #[test]
    fn une_liste_coupee_ne_propose_aucun_nom_voisin() {
        let mut asked = 0;
        let ask = json!({"op":"find","kind":"user","text":"martin"});
        let got = run(&ask, &mut |q| {
            asked += 1;
            // L’identifiant exact se relit seul. Aucun nom voisin ne se cherche.
            assert_ne!(q["near"], true);
            let cut = q["op"] == "lookup";
            Ok(json!({"op":"list","base":"","rows":[],"partial":cut,"warning":""}))
        })
        .unwrap();
        assert_eq!((asked, &got["near"]), (2, &json!(false)));
        assert!(field(&got, "warning").contains("Lecture partielle"));
        // Un refus reste un refus, y compris pour les noms voisins.
        assert!(run(&ask, &mut |_| Err("Refus".into())).is_err());
        let got = run(&ask, &mut |q| {
            if q["near"] == true {
                return Err("Délai dépassé.".into());
            }
            Ok(json!({"op":"list","base":"","rows":[]}))
        })
        .unwrap();
        assert_eq!(got["warning"], "Noms voisins non lus. Délai dépassé.");
    }
    #[test]
    fn seule_une_liste_coupee_relit_l_identifiant_et_son_refus_ne_retire_rien() {
        let crowd = (0..60)
            .map(|n| {
                let mut one = row(&format!("Zabel {n:02}"), &format!("zabel{n:02}"));
                one["id"] = json!(format!("{n:08}-2222-3333-4444-555555555555"));
                one
            })
            .collect::<Vec<_>>();
        let find = |text: &str, cut: bool, alone: Data| {
            let mut asked = 0;
            let ask = json!({"op":"find","kind":"user","text":text});
            let got = run(&ask, &mut |q| {
                asked += 1;
                if q["op"] == "lookup" {
                    return Ok(json!({"op":"list","base":"","rows":crowd,"partial":cut}));
                }
                assert_eq!(q["query"], text);
                alone.clone()
            });
            let got = got.unwrap();
            (got["rows"][0]["login"].clone(), got["total"].clone(), asked)
        };
        let answer = |rows: Vec<Value>| Ok(json!({"op":"list","base":"","rows":rows}));
        let known = || answer(vec![row("Zoé Témoin", "ZAB")]);
        assert_eq!(
            find("zab", false, known()),
            (json!("zabel00"), json!(60), 1)
        );
        assert_eq!(find("zab", true, known()), (json!("zab"), json!(61), 2));
        for nothing in [answer(vec![]), Err("Refus".into())] {
            assert_eq!(find("zab", true, nothing), (json!("zabel00"), json!(60), 2));
        }
        // Déjà dans la liste, il passe devant sans autre lecture. Un nom de plusieurs mots non plus.
        assert_eq!(
            find("zabel42", true, known()),
            (json!("zabel42"), json!(60), 1)
        );
        assert_eq!(
            find("Zabel 07", true, known()),
            (json!("zabel07"), json!(60), 1)
        );
    }
    #[test]
    fn un_homonyme_ou_deux_reponses_ne_passent_pas_pour_l_identifiant() {
        let ask = json!({"op":"find","kind":"user","text":"zab"});
        let mut twin = row("Zoé Témoin", "zab");
        twin["id"] = json!("99999999-2222-3333-4444-555555555555");
        for (rows, found) in [
            // Le filtre exact répond aussi à un nom affiché.
            (vec![row("zab", "autre.compte")], 0),
            (vec![row("Zoé Témoin", "zab"), twin], 0),
            (vec![row("Zoé Témoin", "ZAB")], 1),
        ] {
            let got = run(&ask, &mut |q| {
                Ok(match q["op"] == "lookup" {
                    true => json!({"op":"list","base":"","rows":[],"partial":true}),
                    false => json!({"op":"list","base":"","rows":rows}),
                })
            })
            .unwrap();
            assert_eq!(got["total"], found, "{rows:?}");
        }
    }
}
