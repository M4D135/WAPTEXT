//! Liens de stratégie d’une unité, directs et hérités, et comparaison de deux unités.
//!
//! Entrée : la valeur rendue par `policy::inheritance`, chaque niveau portant
//! `entries` (dans l’ordre de `gPLink`), `partial`, `inherit`, `passes` et, si la
//! lecture le donne, `name`. Le dernier lien de `gPLink` est le plus fort de son
//! unité : c’est l’ordre 1 de la console Microsoft.
use serde_json::{json, Value};
use std::collections::HashMap;

pub(super) const NOTE: &str = "Un lien lu n’est pas une stratégie appliquée. Les filtres de sécurité, les filtres WMI, les liens du domaine et des sites Active Directory ne sont pas vérifiés ici.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Direct,
    Inherited,
    Enforced,
    Blocked,
    Disabled,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) id: String,
    pub(super) label: Option<String>,
    /// 0 pour l’unité lue, 1 pour sa parente, et ainsi de suite.
    pub(super) level: usize,
    pub(super) origin: String,
    pub(super) enforced: bool,
    pub(super) state: State,
    /// Rang parmi les liens lus, absent dès qu’un lien plus fort a pu manquer.
    pub(super) rank: Option<usize>,
    /// Unité qui applique déjà la même stratégie avec plus de force.
    pub(super) stronger: Option<String>,
}

pub(super) struct Unit {
    pub(super) lines: Vec<Line>,
    /// Ce qui n’a pas pu être lu. Vide si tout ce qui était demandé l’a été.
    pub(super) gaps: Vec<String>,
}

impl State {
    fn applies(self) -> bool {
        matches!(self, Self::Direct | Self::Inherited | Self::Enforced)
    }
}

impl Line {
    pub(super) fn text(&self) -> String {
        match self.state {
            State::Direct if self.enforced => "Lien direct, imposé".into(),
            State::Direct => "Lien direct".into(),
            State::Inherited => format!("Hérité de {}", self.origin),
            State::Enforced => format!("Imposé par {}", self.origin),
            State::Blocked => "Arrêté par un blocage d’héritage".into(),
            State::Disabled => "Lien désactivé".into(),
            State::Unknown => "Inconnu".into(),
        }
    }

    pub(super) fn json(&self) -> Value {
        json!({"id":self.id,"label":self.label,"level":self.level,"origin":self.origin,"enforced":self.enforced,
            "applies":self.state.applies(),"text":self.text(),"rank":self.rank,"stronger":self.stronger})
    }
}

/// Liens de l’unité, du plus fort au plus faible, puis ceux qui ne s’appliquent
/// pas ou dont l’effet est inconnu.
pub(super) fn read(unit: &Value) -> Unit {
    let mut lines = Vec::new();
    let mut gaps = Vec::new();
    let parents = unit["parents"].as_array();
    if !unit.is_object() || parents.is_none() {
        gaps.push("L’unité ou ses parentes n’ont pas été lues.".into());
    }
    for (level, value) in std::iter::once(unit)
        .chain(parents.into_iter().flatten())
        .enumerate()
    {
        let origin = match value["name"].as_str().map(str::trim) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ if level == 0 => "cette unité".into(),
            _ => format!("l’unité parente {level}"),
        };
        let Some(entries) = value["entries"]
            .as_array()
            .filter(|_| value["unavailable"] != true)
        else {
            gaps.push(format!("Liens illisibles : {origin}."));
            continue;
        };
        if value["partial"] != false {
            gaps.push(format!("Liste de liens incomplète : {origin}."));
        }
        if !value["inherit"].is_boolean() {
            gaps.push(format!("Blocage d’héritage inconnu : {origin}."));
        }
        // Le dernier lien de l’attribut est le plus fort : il passe en tête.
        for entry in entries.iter().rev() {
            let Some(id) = entry["id"].as_str() else {
                gaps.push(format!("Un lien illisible : {origin}."));
                continue;
            };
            let enforced = entry["enforced"] == true;
            let state = match (entry["enabled"].as_bool(), entry["enforced"].as_bool()) {
                (Some(false), _) => State::Disabled,
                (None, _) | (_, None) => State::Unknown,
                _ if level == 0 => State::Direct,
                // Un lien imposé traverse les blocages, même ceux qui n’ont pas pu être lus.
                (_, Some(true)) => State::Enforced,
                _ => match value["passes"].as_bool() {
                    Some(true) => State::Inherited,
                    Some(false) => State::Blocked,
                    None => State::Unknown,
                },
            };
            lines.push(Line {
                id: id.to_ascii_lowercase(),
                label: entry["label"].as_str().map(str::to_string),
                level,
                origin: origin.clone(),
                enforced,
                state,
                rank: None,
                stronger: None,
            });
        }
    }
    if unit["limited"] != false {
        gaps.push("Des unités plus hautes n’ont pas été lues.".into());
    }
    // Imposés d’abord, le plus haut placé en tête. Puis les autres, le plus proche en tête.
    lines.sort_by_key(|l| {
        let height = l.level as isize;
        (
            !l.state.applies(),
            !(l.state.applies() && l.enforced),
            if l.enforced { -height } else { height },
        )
    });
    let mut strongest: HashMap<String, String> = HashMap::new();
    let mut rank = 0;
    for line in lines.iter_mut().filter(|l| l.state.applies()) {
        if let Some(origin) = strongest.get(&line.id) {
            line.stronger = Some(origin.clone());
            continue;
        }
        strongest.insert(line.id.clone(), line.origin.clone());
        rank += 1;
        line.rank = gaps.is_empty().then_some(rank);
    }
    Unit { lines, gaps }
}

/// Écarts entre deux unités, stratégie par stratégie. Une absence n’est affirmée
/// que si l’autre unité a été lue en entier.
pub(super) fn compare(a: &Value, b: &Value) -> Value {
    let (a, b) = (read(a), read(b));
    // Une ligne par stratégie : la plus forte des deux unités.
    let first = |u: &Unit| {
        let mut seen: Vec<Line> = Vec::new();
        for l in &u.lines {
            if !seen.iter().any(|s| s.id == l.id) {
                seen.push(l.clone());
            }
        }
        seen
    };
    let (left, right) = (first(&a), first(&b));
    let find = |list: &[Line], id: &str| list.iter().find(|l| l.id == id).cloned();
    let alone = |mine: &[Line], other: &[Line], read: bool| -> Vec<Value> {
        mine.iter()
            .filter(|l| find(other, &l.id).is_none())
            .map(|l| {
                let mut row = l.json();
                row["absent"] = json!(read);
                row
            })
            .collect()
    };
    let mut changed = Vec::new();
    let mut same = 0;
    for l in &left {
        let Some(r) = find(&right, &l.id) else {
            continue;
        };
        if (l.state, l.enforced) == (r.state, r.enforced) {
            same += 1;
        } else {
            changed.push(json!({"id":l.id,"label":l.label.clone().or(r.label.clone()),"a":l.json(),"b":r.json()}));
        }
    }
    // L’ordre se compare sur les seules stratégies appliquées des deux côtés.
    let order = |mine: &[Line], other: &[Line]| -> Vec<String> {
        mine.iter()
            .filter(|l| l.state.applies() && find(other, &l.id).is_some_and(|o| o.state.applies()))
            .map(|l| l.id.clone())
            .collect()
    };
    json!({"onlyA":alone(&left,&right,b.gaps.is_empty()),"onlyB":alone(&right,&left,a.gaps.is_empty()),
        "changed":changed,"same":same,"order":order(&left,&right)!=order(&right,&left),
        "gapsA":a.gaps,"gapsB":b.gaps,"note":NOTE})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(id: &str, options: u8) -> Value {
        json!({"id":id,"label":id.to_uppercase(),"enabled":options&1==0,"enforced":options&2!=0})
    }
    fn level(name: &str, entries: Vec<Value>) -> Value {
        json!({"name":name,"entries":entries,"partial":false,"inherit":true,"passes":true})
    }
    fn unit(mut levels: Vec<Value>) -> Value {
        let mut first = levels.remove(0);
        first["parents"] = json!(levels);
        first["limited"] = json!(false);
        first
    }
    fn shown(u: &Value) -> Vec<(String, String, Option<usize>)> {
        read(u)
            .lines
            .iter()
            .map(|l| (l.id.clone(), l.text(), l.rank))
            .collect()
    }
    fn row(id: &str, text: &str, rank: usize) -> (String, String, Option<usize>) {
        (id.into(), text.into(), (rank > 0).then_some(rank))
    }

    #[test]
    fn le_plus_fort_en_premier() {
        // Dans une unité, le dernier lien de l’attribut l’emporte. Entre unités, la plus proche.
        let u = unit(vec![
            level("Est", vec![link("a", 0), link("b", 0), link("c", 1)]),
            level("Sites", vec![link("d", 0), link("e", 2)]),
            level("Parc", vec![link("f", 0), link("g", 2)]),
        ]);
        assert_eq!(
            shown(&u),
            [
                row("g", "Imposé par Parc", 1),
                row("e", "Imposé par Sites", 2),
                row("b", "Lien direct", 3),
                row("a", "Lien direct", 4),
                row("d", "Hérité de Sites", 5),
                row("f", "Hérité de Parc", 6),
                row("c", "Lien désactivé", 0),
            ]
        );
        assert!(read(&u).gaps.is_empty());
        // Un lien direct imposé passe devant les liens ordinaires, derrière ceux des parentes.
        let u = unit(vec![
            level("Est", vec![link("a", 2), link("b", 0)]),
            level("Sites", vec![link("e", 2)]),
        ]);
        assert_eq!(
            shown(&u),
            [
                row("e", "Imposé par Sites", 1),
                row("a", "Lien direct, imposé", 2),
                row("b", "Lien direct", 3)
            ]
        );
        // Imposé mais désactivé : il ne s’applique pas.
        assert_eq!(
            shown(&unit(vec![level("Est", vec![link("a", 3)])])),
            [row("a", "Lien désactivé", 0)]
        );
        assert_eq!(shown(&unit(vec![level("Est", vec![])])), []);
    }

    #[test]
    fn blocage_et_lecture_partielle() {
        let mut parent = level("Sites", vec![link("d", 0), link("e", 2)]);
        parent["passes"] = json!(false);
        let u = unit(vec![level("Est", vec![]), parent.clone()]);
        assert_eq!(
            shown(&u),
            [
                row("e", "Imposé par Sites", 1),
                row("d", "Arrêté par un blocage d’héritage", 0)
            ]
        );
        // Héritage inconnu : ni bloqué, ni appliqué. Le lien imposé passe quand même, sans rang affirmé.
        parent["passes"] = Value::Null;
        let u = unit(vec![
            level("Est", vec![link("a", 0)]),
            json!({"unavailable":true,"passes":true}),
            parent,
        ]);
        let r = read(&u);
        assert_eq!(
            shown(&u),
            [
                row("e", "Imposé par Sites", 0),
                row("a", "Lien direct", 0),
                row("d", "Inconnu", 0)
            ]
        );
        assert_eq!(r.gaps, ["Liens illisibles : l’unité parente 1."]);
        // Chaque lacune retire les rangs et se dit.
        for (key, value, gap) in [
            ("partial", json!(true), "Liste de liens incomplète : Est."),
            ("inherit", Value::Null, "Blocage d’héritage inconnu : Est."),
            (
                "limited",
                json!(true),
                "Des unités plus hautes n’ont pas été lues.",
            ),
        ] {
            let mut u = unit(vec![level("Est", vec![link("a", 0)])]);
            u[key] = value;
            assert_eq!(shown(&u), [row("a", "Lien direct", 0)], "{key}");
            assert_eq!(read(&u).gaps, [gap]);
        }
        let mut odd = link("a", 0);
        odd["enabled"] = Value::Null;
        let r = read(&unit(vec![level(
            "Est",
            vec![odd, json!({"label":"sans identifiant"})],
        )]));
        assert_eq!(
            (r.lines[0].state, r.lines.len(), r.gaps.len()),
            (State::Unknown, 1, 1)
        );
        assert!(!read(&Value::Null).gaps.is_empty());
    }

    #[test]
    fn une_strategie_liee_deux_fois() {
        let u = unit(vec![
            level("Est", vec![link("a", 0)]),
            level("Sites", vec![link("A", 0), link("b", 0)]),
        ]);
        let r = read(&u);
        assert_eq!(
            shown(&u),
            [
                row("a", "Lien direct", 1),
                row("b", "Hérité de Sites", 2),
                row("a", "Hérité de Sites", 0)
            ]
        );
        assert_eq!(r.lines[2].stronger.as_deref(), Some("Est"));
        // Bloquée en haut, directe en bas : la ligne bloquée n’est pas dite plus faible.
        let mut parent = level("Sites", vec![link("a", 0)]);
        parent["passes"] = json!(false);
        assert_eq!(
            read(&unit(vec![level("Est", vec![link("a", 0)]), parent])).lines[1].stronger,
            None
        );
    }

    #[test]
    fn comparer_deux_unites() {
        let a = unit(vec![level(
            "Est",
            vec![link("a", 0), link("b", 0), link("c", 0), link("x", 0)],
        )]);
        let b = unit(vec![level(
            "Ouest",
            vec![link("b", 0), link("a", 0), link("c", 2), link("y", 0)],
        )]);
        let c = compare(&a, &b);
        assert_eq!((&c["same"], &c["order"]), (&json!(2), &json!(true)));
        assert_eq!(c["onlyA"][0]["id"], "x");
        assert_eq!(
            (&c["onlyA"][0]["absent"], &c["onlyB"][0]["id"]),
            (&json!(true), &json!("y"))
        );
        assert_eq!(
            (&c["changed"][0]["id"], &c["changed"][0]["b"]["text"]),
            (&json!("c"), &json!("Lien direct, imposé"))
        );
        // Un lien de plus en tête ne change pas l’ordre des autres.
        let more = unit(vec![level(
            "Est",
            vec![
                link("a", 0),
                link("b", 0),
                link("c", 0),
                link("x", 0),
                link("z", 0),
            ],
        )]);
        assert_eq!(
            (&compare(&a, &more)["order"], &compare(&a, &more)["same"]),
            (&json!(false), &json!(4))
        );
        // Unité partielle : une absence n’est pas affirmée.
        let mut part = b.clone();
        part["partial"] = json!(true);
        let c = compare(&a, &part);
        assert_eq!(
            (&c["onlyA"][0]["absent"], &c["onlyB"][0]["absent"]),
            (&json!(false), &json!(true))
        );
        assert_eq!(c["gapsB"].as_array().unwrap().len(), 1);
        assert_eq!(c["note"], NOTE);
    }
}
