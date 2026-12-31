//! Fiche d’un site à imprimer. Ses nombres sont ceux du filtre de la carte, écrit dans le
//! périmètre. Ni compte, ni adresse, ni chemin d’annuaire : la feuille sort de la console.
use super::*;
use crate::insights::field as known;

/// Postes par valeur, les plus nombreux d’abord. Une valeur absente ferme la liste.
fn tally<'a>(values: impl Iterator<Item = &'a str>) -> Vec<Value> {
    let mut seen = BTreeMap::<&str, usize>::new();
    for v in values {
        *seen.entry(v).or_default() += 1;
    }
    let mut rows = seen.into_iter().collect::<Vec<_>>();
    rows.sort_by_key(|(v, n)| (v.is_empty(), std::cmp::Reverse(*n)));
    rows.into_iter().map(|(v, n)| json!([text(v), n])).collect()
}

pub(super) fn build(c: &str, s: &Site, hosts: &[Value], places: &Places, scope: &str) -> Value {
    let rows = || s.hosts.iter().map(|&i| &hosts[i]);
    let all = s.hosts.len();
    let told = |test: fn(&Value) -> bool| rows().filter(|h| test(h)).count();
    let wapt = told(|h| !state(&h["status"], false).is_empty());
    let audit = told(|h| !state(&h["audit"], true).is_empty());
    let link = told(|h| !reach(&h["reachable"]).is_empty());
    let sources = [wapt, audit, wapt, link, all];
    let unlinked = c.starts_with('@');
    // Un renseignement absent de tous ces postes est inconnu, pas nul. Donné par une partie
    // d’entre eux, le total dit sur combien il porte.
    let silent = |told: usize| all > 0 && told == 0;
    let total = |title: &str, n: usize, told: usize| {
        if unlinked || silent(told) {
            json!([title, null])
        } else if told < all {
            let s = if told > 1 { "s" } else { "" };
            let told = crate::effects::amount(told as u64);
            json!([title, n, format!("sur {told} renseigné{s}")])
        } else {
            json!([title, n])
        }
    };
    let complete = sources.iter().all(|told| *told == all);
    let mut totals = vec![total("Postes", all, all)];
    totals.push(if s.attention == 0 && sources.into_iter().any(silent) {
        json!(["À examiner", null])
    } else if complete {
        total("À examiner", s.attention, all)
    } else {
        json!(["À examiner", s.attention, "renseignements partiels"])
    });
    for (((_, title), n), told) in MOTIVES[2..].iter().zip(s.counts).zip(sources) {
        totals.push(total(title, n, told));
    }

    let mut flagged = rows()
        .map(|h| (h, flags(h)))
        .filter(|(_, f)| accepts("attention", *f))
        .collect::<Vec<_>>();
    // Les erreurs d’abord, puis l’ordre des motifs et le nom.
    flagged
        .sort_by_cached_key(|(h, f)| (f.iter().position(|v| *v), field(h, "name").to_lowercase()));
    let flagged = flagged
        .into_iter()
        .map(|(h, f)| {
            let motives = MOTIVES[2..]
                .iter()
                .zip(f)
                .filter(|(_, on)| *on)
                .map(|((key, title), _)| match known(&h["siteIssue"]) {
                    why if *key == "location" && !why.is_empty() => {
                        format!("{title} ({})", text(why))
                    }
                    _ => (*title).to_owned(),
                })
                .collect::<Vec<_>>()
                .join(", ");
            let name = Some(known(&h["name"])).filter(|n| !n.is_empty());
            json!([
                text(name.unwrap_or_else(|| known(&h["fqdn"]))),
                service(h),
                motives,
                known(&h["contact"]),
                text(known(&h["model"])),
                text(known(&h["os"])),
            ])
        })
        .collect::<Vec<_>>();

    let mut notes = Vec::new();
    if unlinked {
        notes.push(
            "Aucun code WAPT n’est associé à ce lieu. Ses postes ne sont pas connus.".to_owned(),
        );
    }
    let unknown = [(wapt, "état WAPT"), (audit, "audit"), (link, "connexion")]
        .into_iter()
        .filter_map(|(told, name)| silent(told).then_some(name))
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        notes.push(format!(
            "Non communiqué pour ces postes : {}.",
            unknown.join(", ")
        ));
    }
    if s.attention > 0 {
        notes.push("Un même poste peut avoir plusieurs motifs.".to_owned());
    }

    // Un lieu sans code porte un repère interne, inutile sur le papier.
    let place = places.get(c);
    let title = [
        (!unlinked).then(|| label(c)),
        place.map(|p| p.label.as_str()),
    ];
    let title = title.into_iter().flatten().filter(|v| !v.is_empty());
    let number = |title: &str| json!({"title":title,"type":"number"});
    let share = |title: &str, rows: Vec<Value>| {
        json!({"title":title,"half":true,"columns":[title.trim_end_matches('s'),number("Postes")],
            "rows":rows,"empty":"Aucun poste."})
    };
    json!({
        "kind": "Fiche de site",
        "title": title.collect::<Vec<_>>().join(" · "),
        "scope": scope,
        "facts": [
            ["Commune", place.map_or("", |p| &p.town)],
            ["Coordonnées", coords(c, places).map_or_else(String::new, |(a, b)| format!("{a:.5}° · {b:.5}°"))],
        ],
        "totals": totals,
        "notes": notes,
        "sections": [
            {"title":"Postes à examiner","columns":["Poste","Service","Motifs",{"title":"Dernier contact","type":"date"},"Modèle","Système"],
                "rows":flagged,"empty":if complete && !unlinked { "Aucun poste à examiner." } else { "Aucun signal dans ce qui a été communiqué." }},
            share("Services", tally(rows().map(service).collect::<Vec<_>>().iter().map(String::as_str))),
            share("Modèles", tally(rows().map(|h| known(&h["model"])))),
            share("Systèmes", tally(rows().map(|h| known(&h["os"])))),
        ],
    })
}
