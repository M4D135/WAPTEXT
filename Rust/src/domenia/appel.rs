//! Prise d’appel. Trouver une personne d’après ce qui se dit au téléphone, puis
//! relire sa fiche, ses postes et ses verrouillages. Lectures seules, menées sur
//! une copie de l’accès : l’Explorateur garde sa fiche et sa sélection.
use super::relations::Source;
use super::*;
use crate::directory::{digits, name_parts, numbers, recovery};

const ASK: &str = "Demande incomplète. Relancez la recherche.";
const ELSEWHERE: &str = "Ce compte relève d’un autre domaine que celui de la console.";
/// Réponses rendues. Au-delà, la saisie doit être précisée.
const FOUND: usize = 50;
/// Noms voisins proposés quand rien ne répond exactement.
const NEAR: usize = 8;
/// Postes d’un même compte. Un compte partagé peut en avoir des centaines.
const MACHINES: usize = 12;
/// Autres postes nommés à côté du poste appelant.
const OTHERS: usize = 3;

pub(crate) fn run(v: &Value, hosts: &[Value], read: &mut Read) -> Data {
    let op = field(v, "op");
    let allowed: &[&str] = match op {
        "find" => &["kind", "text"],
        "card" => &["id", "login"],
        "lockouts" => &["id", "days"],
        _ => return Err(ASK.into()),
    };
    let known = |k: &String| {
        matches!(k.as_str(), "action" | "op" | "target") || allowed.contains(&k.as_str())
    };
    if !v.as_object().is_some_and(|o| o.keys().all(known)) {
        return Err(ASK.into());
    }
    match op {
        "find" => find(v, read),
        "card" => card(v, hosts, read),
        _ => lockouts(v, hosts, read),
    }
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
/// Les dates d’une fiche sont rédigées en UTC. La page les remet à l’heure du poste.
fn instant(text: &str) -> String {
    let parts = text
        .strip_suffix(" UTC")
        .unwrap_or_default()
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>();
    match parts[..] {
        [d, m, y, h, min] => format!("{y}-{m}-{d}T{h}:{min}:00Z"),
        [d, m, y, h, min, s] => format!("{y}-{m}-{d}T{h}:{min}:{s}Z"),
        _ => text.to_owned(),
    }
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
        let named = login.as_ref().is_some_and(|l| field(row, "account").to_lowercase() == *l);
        if named || ["upn", "mail"].iter().any(is) {
            0
        } else {
            1 + u8::from(!["name", "display"].iter().any(is))
        }
    };
    let word = kind == "user" && !typed.contains(char::is_whitespace);
    if word && !warning.is_empty() && !found.iter().any(|row| rank(row) == 0) {
        found.extend(one(&json!({"login":text}), read));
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

/// Un seul compte, relu par son identifiant AD ou par son nom d’ouverture de session.
fn one(v: &Value, read: &mut Read) -> Data {
    let id = field(v, "id");
    let (request, login) = match field(v, "login") {
        "" if id.is_empty() => return Err(ASK.into()),
        "" => (
            json!({"action":"DirectoryBrowse","op":"identity","id":id,"kind":"user"}),
            None,
        ),
        _ if !id.is_empty() => return Err(ASK.into()),
        raw => {
            let login = account(raw).ok_or(ELSEWHERE)?;
            (
                json!({"action":"DirectoryBrowse","op":"list","kind":"user","query":login,"recursive":true}),
                Some(login),
            )
        }
    };
    let (mut list, warning) = rows(read(&request)?, "list", "")?;
    list.retain(|row| {
        row["kind"] == "user"
            && match &login {
                // Le filtre exact répond aussi à un nom affiché.
                Some(login) => field(row, "account").to_lowercase() == *login,
                None => field(row, "id").eq_ignore_ascii_case(id),
            }
    });
    match list.len() {
        // Un identifiant n’existe qu’une fois dans le domaine : une liste coupée n’y change rien.
        1 => Ok(list.remove(0)),
        0 if !warning.is_empty() => Err(format!("Compte non trouvé dans ce qui a été lu. {warning}")),
        0 => Err(login.map_or_else(
            || INVALID.into(),
            |login| format!("Aucun compte « {login} » dans le périmètre de la console."),
        )),
        _ => Err("Plusieurs réponses pour ce compte. Cherchez-le par son nom.".into()),
    }
}

/// Un poste du relevé. Sans identité sûre il se nomme, il ne s’ouvre pas.
fn machine(index: &Index, i: usize) -> Value {
    let host = &index.hosts[i];
    let uuid = index.eligible(i).then(|| host["uuid"].clone());
    json!({"name":field(host, "name"),"uuid":uuid})
}
/// Postes où WAPT a vu ce compte, la source la plus sûre d’abord.
fn machines(index: &Index, login: &str) -> Vec<Value> {
    let mut seen = index
        .people
        .get(login)
        .into_iter()
        .flatten()
        .filter_map(|&i| {
            let rows = &index.evidence[i].rows;
            let best = rows.iter().find(|o| o.login.as_deref() == Some(login))?;
            Some((best.source, i, best.stamp))
        })
        .collect::<Vec<_>>();
    seen.sort_unstable_by_key(|(source, i, _)| (*source, *i));
    seen.into_iter()
        .map(|(source, i, stamp)| {
            let mut out = machine(index, i);
            out["source"] = json!(source.label());
            out["past"] = json!(source == Source::Last);
            out["stamp"] = json!(stamp);
            out["conflict"] = json!(index.evidence[i].conflict);
            out
        })
        .collect()
}

fn card(v: &Value, hosts: &[Value], read: &mut Read) -> Data {
    let row = one(v, read)?;
    let row = reread(&row, read)?;
    let mut out = person(&row);
    for key in [
        "office",
        "upn",
        "mustChange",
        "pwdNever",
        "pwdExpiry",
        "pwdExpired",
        "accountExpiry",
        "lastLogonDays",
        "groupsDoubt",
    ] {
        out[key] = row[key].clone();
    }
    for key in ["pwdSetAt", "pwdUntil", "accountUntil", "lastLogonApprox"] {
        out[key] = json!(instant(field(&row, key)));
    }
    let mut partial = row["groupsPartial"] != false || !row["groups"].is_array();
    let mut groups = Vec::new();
    for dn in row["groups"].as_array().into_iter().flatten() {
        match dn.as_str().and_then(relations::target) {
            Some((name, _)) => groups.push(name),
            None => partial = true,
        }
    }
    groups.sort_unstable_by_key(|name| fold(name));
    out["op"] = json!("card");
    out["groups"] = json!(groups);
    out["groupsPartial"] = json!(partial);
    out["lockedAt"] = json!(recovery::locked_since(&row).map(|at| instant(&at)));
    out["pwdDays"] = json!(recovery::age(field(&row, "pwdStamp")));
    // Le bouton, son motif et l’aperçu suivent la même décision native.
    for op in ["accountUnlock", "accountEnable", "passwordReset"] {
        out["reasons"][op] = json!(account_edit::obstacle(op, &row));
    }
    out["warning"] = row["localWarning"].clone();
    // Sans relevé, l’absence de poste ne dit rien.
    if !hosts.is_empty() {
        let list = account(field(&row, "account"))
            .map(|login| machines(&Index::new(hosts), &login))
            .unwrap_or_default();
        out["hostsTotal"] = json!(list.len());
        out["hosts"] = json!(list.into_iter().take(MACHINES).collect::<Vec<_>>());
    }
    Ok(out)
}

fn lockouts(v: &Value, hosts: &[Value], read: &mut Read) -> Data {
    let days = v.get("days").map_or(Some(1), Value::as_u64).ok_or(ASK)?;
    let period = super::lockouts::period(days).ok_or(ASK)?;
    let user = one(&json!({"id":v["id"]}), read)?;
    let audit = super::lockouts::events(&user, days, read)?;
    let index = Index::new(hosts);
    let mut out = json!({"op":"lockouts","id":user["id"],"period":period,
        "source":super::lockouts::source(&audit),"notes":super::lockouts::notes(&audit)});
    if let Some(mut seen) = super::lockouts::synthesis(&index, field(&user, "account"), &audit) {
        let place = |v: &Value| v.as_u64().map(|i| machine(&index, i as usize));
        let others = seen["elsewhere"].as_array().map_or(&[][..], Vec::as_slice);
        let more = others.len().saturating_sub(OTHERS);
        let others = others
            .iter()
            .take(OTHERS)
            .filter_map(place)
            .collect::<Vec<_>>();
        seen["host"] = json!(place(&seen["host"]));
        seen["elsewhere"] = json!(others);
        seen["more"] = json!(more);
        for key in ["when", "callerAt"] {
            seen[key] = json!(instant(field(&seen, key)));
        }
        out["seen"] = seen;
    }
    Ok(out)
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
            json!({"op":"card"}),
            json!({"op":"card","id":ID,"login":"a.b"}),
            json!({"op":"card","id":ID,"dn":"CN=X"}),
            json!({"op":"lockouts","id":ID,"days":2}),
            json!({"op":"lockouts","id":ID,"days":"7"}),
            json!({"op":"lockouts"}),
            json!({"op":"accountUnlock","id":ID}),
            json!({"op":"find","kind":"user","text":"AUTRE\\camille"}),
            json!([]),
        ] {
            assert!(run(&bad, &[], &mut silent).is_err(), "{bad}");
        }
    }
    #[test]
    fn une_date_part_en_utc_et_un_texte_inconnu_reste_lisible() {
        for (text, out) in [
            ("01/12/2026 à 09 h 02 UTC", "2026-12-01T09:02:00Z"),
            ("31/12/2026 · 09:00:39 UTC", "2026-12-31T09:00:39Z"),
            ("10:42 UTC", "10:42 UTC"),
            ("31/12/2026 09:00:39", "31/12/2026 09:00:39"),
            ("", ""),
        ] {
            assert_eq!(instant(text), out);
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
        let got = run(&ask, &[], &mut |q| {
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
        assert!(run(&ask, &[], &mut |_| Err("Refus".into())).is_err());
        let got = run(&ask, &[], &mut |q| {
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
            let got = run(&ask, &[], &mut |q| {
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
        assert_eq!(find("zab", false, known()), (json!("zabel00"), json!(60), 1));
        assert_eq!(find("zab", true, known()), (json!("zab"), json!(61), 2));
        for nothing in [answer(vec![]), Err("Refus".into())] {
            assert_eq!(find("zab", true, nothing), (json!("zabel00"), json!(60), 2));
        }
        // Déjà dans la liste, il passe devant sans autre lecture. Un nom de plusieurs mots non plus.
        assert_eq!(find("zabel42", true, known()), (json!("zabel42"), json!(60), 1));
        assert_eq!(find("Zabel 07", true, known()), (json!("zabel07"), json!(60), 1));
    }
    #[test]
    fn un_compte_se_retrouve_par_son_identifiant_seul() {
        let ask = json!({"op":"card","login":"camille.exemple"});
        let answer =
            |rows: Vec<Value>| move |_: &Value| Ok(json!({"op":"list","base":"","rows":rows}));
        // Un homonyme par le nom affiché n’est pas le compte demandé.
        let other = row("camille.exemple", "autre.compte");
        let e = run(&ask, &[], &mut answer(vec![other])).unwrap_err();
        assert!(e.contains("Aucun compte « camille.exemple »"), "{e}");
        // Une liste coupée ne change rien au compte trouvé, et ne prouve pas une absence.
        let cut = |rows: Vec<Value>| {
            move |q: &Value| {
                let op = if q["op"] == "detail" { "detail" } else { "list" };
                Ok(json!({"op":op,"base":"","rows":rows,"partial":op == "list"}))
            }
        };
        let got = run(&ask, &[], &mut cut(vec![row("Camille", "camille.exemple")]));
        assert_eq!(got.unwrap()["login"], "camille.exemple");
        let e = run(&ask, &[], &mut cut(vec![])).unwrap_err();
        assert!(e.contains("Lecture partielle"), "{e}");
        let mut twin = row("Camille", "camille.exemple");
        twin["id"] = json!("99999999-2222-3333-4444-555555555555");
        let e = run(
            &ask,
            &[],
            &mut answer(vec![row("Camille", "camille.exemple"), twin]),
        );
        assert!(e.unwrap_err().contains("Plusieurs réponses"));
    }
}
