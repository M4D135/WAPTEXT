//! Santé d’un contrôleur en une ligne et évolution sur les relevés de la session.
//!
//! Entrée : les lignes déjà contrôlées de `DirectoryHealth`. Une donnée absente ou
//! refusée est inconnue. Elle n’est jamais comptée comme saine ni comme en panne.
use super::super::plural;
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

/// Sans eux, un contrôleur n’authentifie plus personne.
const ESSENTIAL: [&str; 3] = ["NTDS", "Netlogon", "Kdc"];
const KEPT: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tone {
    Ok,
    Unknown,
    Warn,
    Bad,
}

/// « 03/02/2027 · 08:15:00 UTC », la forme des dates de réplication, en secondes.
fn moment(text: &str) -> Option<i64> {
    let n: Vec<u32> = text
        .strip_suffix(" UTC")?
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().ok())
        .collect::<Option<_>>()?;
    let [day, month, year, hour, minute, second] = n[..] else {
        return None;
    };
    let month = time::Month::try_from(u8::try_from(month).ok()?).ok()?;
    let date =
        time::Date::from_calendar_date(i32::try_from(year).ok()?, month, u8::try_from(day).ok()?)
            .ok()?;
    let small = |v: u32| u8::try_from(v).ok();
    Some(
        date.with_hms(small(hour)?, small(minute)?, small(second)?)
            .ok()?
            .assume_utc()
            .unix_timestamp(),
    )
}

fn since(seconds: i64) -> String {
    match seconds.max(0) {
        s if s < 3600 => "depuis moins d’une heure".into(),
        s if s < 172_800 => format!("depuis {}", plural((s / 3600) as usize, "heure", "heures")),
        s => format!("depuis {}", plural((s / 86_400) as usize, "jour", "jours")),
    }
}

/// Échecs de suite d’un partenaire. Zéro quand le dernier essai a réussi.
fn failures(neighbor: &Value) -> Option<u64> {
    let (count, code) = (neighbor["failures"].as_u64()?, neighbor["code"].as_u64()?);
    Some(if code == 0 { count } else { count.max(1) })
}

fn name(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

pub(super) struct Line {
    pub(super) tone: Tone,
    pub(super) text: String,
}

pub(super) fn line(row: &Value, now: i64) -> Line {
    if row["available"] != true {
        return Line {
            tone: Tone::Unknown,
            text: "Sans réponse, état inconnu".into(),
        };
    }
    let mut tone = Tone::Ok;
    let mut parts = Vec::new();
    let mut say = |level: Tone, text: String| {
        tone = tone.max(level);
        parts.push(text);
    };
    match row["services"].as_array() {
        None => say(Tone::Unknown, "services non lus".into()),
        Some(list) => {
            let of = |wanted: &[&str]| -> Vec<String> {
                list.iter()
                    .filter(|s| wanted.contains(&s["status"].as_str().unwrap_or_default()))
                    .map(|s| name(s, "name"))
                    .collect()
            };
            let running = of(&["En cours"]);
            let stopped = of(&["Arrêté"]);
            let moving = of(&["En pause", "En transition"]);
            let refused = of(&["Accès refusé"]);
            // Un rôle absent du serveur, comme DNS, n’est ni une panne ni une lecture manquée.
            let unread = list.len()
                - running.len()
                - stopped.len()
                - moving.len()
                - refused.len()
                - of(&["Non installé"]).len();
            if !running.is_empty() {
                say(
                    Tone::Ok,
                    plural(running.len(), "service en cours", "services en cours"),
                );
            }
            if !stopped.is_empty() {
                let essential = stopped
                    .iter()
                    .any(|s| ESSENTIAL.iter().any(|e| e.eq_ignore_ascii_case(s)));
                let level = if essential { Tone::Bad } else { Tone::Warn };
                say(
                    level,
                    format!(
                        "{} ({})",
                        if stopped.len() > 1 {
                            "arrêtés"
                        } else {
                            "arrêté"
                        },
                        stopped.join(", ")
                    ),
                );
            }
            if !moving.is_empty() {
                say(
                    Tone::Warn,
                    format!("en pause ou en transition ({})", moving.join(", ")),
                );
            }
            if !refused.is_empty() {
                say(
                    Tone::Unknown,
                    plural(refused.len(), "service refusé", "services refusés"),
                );
            }
            if unread > 0 || list.is_empty() {
                say(Tone::Unknown, "état des services incomplet".into());
            }
        }
    }
    match row["neighbors"].as_array() {
        None => say(Tone::Unknown, "réplication non lue".into()),
        Some(list) if list.is_empty() => say(Tone::Ok, "aucun partenaire entrant".into()),
        Some(list) => {
            let failing: Vec<_> = list
                .iter()
                .filter(|n| failures(n).is_some_and(|f| f > 0))
                .collect();
            let mut text = plural(list.len(), "partenaire", "partenaires");
            let mut level = Tone::Ok;
            if !failing.is_empty() {
                text += &format!(", {} en échec", failing.len());
                // La plus ancienne réussite parmi les partenaires en échec, si toutes sont datées.
                let dates: Option<Vec<i64>> = failing
                    .iter()
                    .map(|n| moment(n["success"].as_str()?))
                    .collect();
                text += &match dates.and_then(|d| d.into_iter().min()) {
                    Some(at) => format!(" {}", since(now - at)),
                    None => ", dernière réussite inconnue".into(),
                };
                level = if failing.iter().any(|n| failures(n) >= Some(2)) {
                    Tone::Bad
                } else {
                    Tone::Warn
                };
            }
            say(level, text);
            if list.iter().any(|n| failures(n).is_none()) {
                say(Tone::Unknown, "état d’un partenaire illisible".into());
            }
        }
    }
    match super::skew(row) {
        None => say(Tone::Unknown, "horloge inconnue".into()),
        // Kerberos refuse par défaut un écart de plus de cinq minutes.
        Some(s) => say(
            match s.unsigned_abs() {
                0..=59 => Tone::Ok,
                60..=299 => Tone::Warn,
                _ => Tone::Bad,
            },
            format!("horloge à {s:+} s"),
        ),
    }
    if row["sync"] == false {
        say(Tone::Warn, "synchronisation initiale non confirmée".into());
    }
    let text = parts.join(" · ");
    let first = text
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    Line {
        tone,
        text: first
            + text
                .get(text.chars().next().map_or(0, char::len_utf8)..)
                .unwrap_or_default(),
    }
}

struct Reading {
    at: String,
    services: Option<BTreeMap<String, String>>,
    partners: Option<BTreeMap<String, u64>>,
    skew: Option<i64>,
}

/// Dix relevés au plus par contrôleur, en mémoire. À vider avec la session.
#[derive(Default)]
pub(in crate::domenia) struct Series(BTreeMap<String, VecDeque<Reading>>);

impl Series {
    pub(in crate::domenia) fn push(&mut self, health: &Value) {
        for row in health["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["available"] == true)
        {
            let list = |key: &str| row[key].as_array();
            let reading = Reading {
                at: name(health, "at"),
                services: list("services").map(|l| {
                    l.iter()
                        .map(|s| (name(s, "name"), name(s, "status")))
                        .collect()
                }),
                partners: list("neighbors").map(|l| {
                    l.iter()
                        .filter_map(|n| Some((n["partner"].as_str()?.to_lowercase(), failures(n)?)))
                        .collect()
                }),
                skew: super::skew(row),
            };
            let kept = self
                .0
                .entry(name(row, "source").to_lowercase())
                .or_default();
            kept.push_back(reading);
            if kept.len() > KEPT {
                kept.pop_front();
            }
        }
    }

    /// Relevés gardés pour ce contrôleur.
    pub(super) fn count(&self, source: &str) -> usize {
        self.0.get(&source.to_lowercase()).map_or(0, VecDeque::len)
    }

    /// Un contrôleur devenu muet. Ses anciens écarts ne sont plus son état présent.
    pub(super) fn silent(&self, source: &str) -> Vec<String> {
        self.0
            .get(&source.to_lowercase())
            .and_then(VecDeque::back)
            .map(|r| format!("Sans réponse maintenant, lu au relevé du {}", r.at))
            .into_iter()
            .collect()
    }

    /// Ce qui a changé depuis le relevé précédent qui portait la même donnée.
    pub(super) fn changes(&self, source: &str) -> Vec<String> {
        let Some(list) = self.0.get(&source.to_lowercase()) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut read = list.iter().rev();
        let Some(last) = read.next() else {
            return found;
        };
        if let (Some(now), Some((before, at))) = (
            &last.services,
            read.clone()
                .find_map(|r| Some((r.services.as_ref()?, &r.at))),
        ) {
            for (service, state) in now {
                if let Some(old) = before.get(service).filter(|old| *old != state) {
                    found.push(format!("{service} : {old} → {state} (relevé du {at})"));
                }
            }
        }
        if let (Some(now), Some((before, at))) = (
            &last.partners,
            read.clone()
                .find_map(|r| Some((r.partners.as_ref()?, &r.at))),
        ) {
            for (partner, failed) in now {
                match before.get(partner) {
                    Some(0) if *failed > 0 => found.push(format!(
                        "Réplication depuis {partner} en échec, réussie au relevé du {at}"
                    )),
                    Some(old) if *old > 0 && *failed == 0 => found.push(format!(
                        "Réplication depuis {partner} rétablie, en échec au relevé du {at}"
                    )),
                    _ => {}
                }
            }
        }
        if let (Some(now), Some((before, at))) =
            (last.skew, read.find_map(|r| Some((r.skew?, &r.at))))
        {
            // Sous cinq secondes, l’écart tient à la durée de la lecture.
            if now.abs_diff(before) >= 5 {
                found.push(format!(
                    "Horloge : {before:+} s → {now:+} s (relevé du {at})"
                ));
            }
        }
        found
    }

    /// Partenaires en échec sur au moins deux relevés de suite, avec leur nombre.
    pub(super) fn repeated(&self, source: &str) -> Vec<(String, usize)> {
        let read: Vec<_> = self
            .0
            .get(&source.to_lowercase())
            .into_iter()
            .flatten()
            .rev()
            .filter_map(|r| r.partners.as_ref())
            .collect();
        let Some(last) = read.first() else {
            return Vec::new();
        };
        last.keys()
            .map(|p| {
                (
                    p.clone(),
                    read.iter()
                        .take_while(|r| r.get(p).is_some_and(|f| *f > 0))
                        .count(),
                )
            })
            .filter(|(_, n)| *n >= 2)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_800_921_600; // 26/01/2027 · 00:00:00 UTC

    fn dc() -> Value {
        let services = ["NTDS", "Netlogon", "Kdc", "DNS", "DFSR", "W32Time"]
            .map(|n| json!({"name":n,"status":"En cours"}));
        json!({"source":"DC1.exemple.test","available":true,"sync":true,"clock":"x","skew":2,"services":services,
            "neighbors":[{"partner":"dc2.exemple.test","failures":0,"code":0,"success":"25/01/2027 · 23:50:00 UTC"}]})
    }
    fn with(change: impl Fn(&mut Value)) -> (Tone, String) {
        let mut row = dc();
        change(&mut row);
        let l = line(&row, NOW);
        (l.tone, l.text)
    }

    #[test]
    fn une_ligne_par_controleur() {
        assert_eq!(
            with(|_| ()),
            (
                Tone::Ok,
                "6 services en cours · 1 partenaire · horloge à +2 s".into()
            )
        );
        let (tone, text) = with(|r| r["services"][3]["status"] = json!("Arrêté"));
        assert_eq!(
            (tone, text.split(" · ").nth(1)),
            (Tone::Warn, Some("arrêté (DNS)"))
        );
        let (tone, text) = with(|r| {
            r["services"][0]["status"] = json!("Arrêté");
            r["services"][4]["status"] = json!("Arrêté");
        });
        assert_eq!(
            (tone, text.split(" · ").nth(1)),
            (Tone::Bad, Some("arrêtés (NTDS, DFSR)"))
        );
        // Un rôle non installé ne dit rien, un état refusé ou illisible se dit et n’est pas vert.
        assert_eq!(
            with(|r| r["services"][3]["status"] = json!("Non installé")).0,
            Tone::Ok
        );
        for (state, said) in [
            ("Accès refusé", "1 service refusé"),
            ("Inconnu", "état des services incomplet"),
            ("Autre", "état des services incomplet"),
        ] {
            let (tone, text) = with(|r| r["services"][0]["status"] = json!(state));
            assert!(
                tone == Tone::Unknown && text.contains(said),
                "{state} : {text}"
            );
        }
        assert_eq!(
            with(|r| r["services"][5]["status"] = json!("En transition")).0,
            Tone::Warn
        );
        // Lecture simple : ni service ni réplication, donc pas de vert.
        let (tone, text) = with(|r| {
            r["services"] = Value::Null;
            r["neighbors"] = Value::Null;
        });
        assert_eq!(
            (tone, text.as_str()),
            (
                Tone::Unknown,
                "Services non lus · réplication non lue · horloge à +2 s"
            )
        );
        assert_eq!(
            with(|r| r["available"] = json!(false)),
            (Tone::Unknown, "Sans réponse, état inconnu".into())
        );
    }

    #[test]
    fn replication_et_horloge() {
        let fail = |failures: u64, code: u64, success: Value| {
            with(
                |r| r["neighbors"] = json!([{"partner":"a","failures":failures,"code":code,"success":success},{"partner":"b","failures":0,"code":0}]),
            )
        };
        let (tone, text) = fail(1, 1722, json!("25/01/2027 · 23:30:00 UTC"));
        assert!(
            tone == Tone::Warn
                && text.contains("2 partenaires, 1 en échec depuis moins d’une heure"),
            "{text}"
        );
        let (tone, text) = fail(40, 1722, json!("23/01/2027 · 00:00:00 UTC"));
        assert!(
            tone == Tone::Bad && text.contains("1 en échec depuis 3 jours"),
            "{text}"
        );
        assert!(fail(4, 5, json!("25/01/2027 · 19:00:00 UTC"))
            .1
            .contains("depuis 5 heures"));
        assert!(fail(4, 5, Value::Null)
            .1
            .contains("dernière réussite inconnue"));
        assert_eq!(
            fail(0, 8461, Value::Null).0,
            Tone::Warn,
            "dernier essai sans succès, pas encore compté"
        );
        assert_eq!(with(|r| r["neighbors"] = json!([])).0, Tone::Ok);
        assert_eq!(
            with(|r| r["neighbors"][0]["failures"] = json!("1")).0,
            Tone::Unknown
        );
        for (skew, tone) in [
            (-59, Tone::Ok),
            (60, Tone::Warn),
            (-299, Tone::Warn),
            (300, Tone::Bad),
        ] {
            assert_eq!(with(|r| r["skew"] = json!(skew)).0, tone, "{skew}");
        }
        assert_eq!(with(|r| r["clock"] = Value::Null).0, Tone::Unknown);
        assert_eq!(with(|r| r["sync"] = json!(false)).0, Tone::Warn);
        assert_eq!(moment("26/01/2027 · 00:00:00 UTC"), Some(NOW));
        for odd in [
            "26/01/2027 · 00:00:00",
            "31/02/2027 · 00:00:00 UTC",
            "26/01/2027 · 00:00 UTC",
            "",
            "1/2/3/4/5/6/7 UTC",
        ] {
            assert_eq!(moment(odd), None, "{odd}");
        }
    }

    fn at(n: usize, row: Value) -> Value {
        json!({"at":format!("r{n}"),"rows":[row]})
    }

    #[test]
    fn evolution_de_la_session() {
        let mut s = Series::default();
        s.push(&at(1, dc()));
        assert!(s.changes("dc1.exemple.test").is_empty());
        // Une lecture simple entre deux ne fait pas perdre la comparaison des services.
        let mut simple = dc();
        simple["services"] = Value::Null;
        simple["neighbors"] = Value::Null;
        simple["skew"] = json!(6);
        s.push(&at(2, simple));
        assert!(
            s.changes("dc1.exemple.test").is_empty(),
            "quatre secondes tiennent à la lecture"
        );
        let mut worse = dc();
        worse["services"][1]["status"] = json!("Arrêté");
        worse["neighbors"][0]["failures"] = json!(1);
        worse["skew"] = json!(90);
        s.push(&at(3, worse.clone()));
        assert_eq!(
            s.changes("DC1.EXEMPLE.TEST"),
            [
                "Netlogon : En cours → Arrêté (relevé du r1)",
                "Réplication depuis dc2.exemple.test en échec, réussie au relevé du r1",
                "Horloge : +6 s → +90 s (relevé du r2)"
            ]
        );
        assert!(
            s.repeated("dc1.exemple.test").is_empty(),
            "un seul relevé en échec"
        );
        s.push(&at(4, worse));
        assert_eq!(
            s.repeated("dc1.exemple.test"),
            [("dc2.exemple.test".to_string(), 2)]
        );
        assert!(s.changes("dc1.exemple.test").is_empty());
        s.push(&at(5, dc()));
        assert!(s.changes("dc1.exemple.test")[1].contains("rétablie"));
        assert!(s.repeated("dc1.exemple.test").is_empty());
        // Un contrôleur sans réponse n’ajoute rien, un autre ne se compare pas au premier.
        let mut other = dc();
        other["source"] = json!("dc9.exemple.test");
        s.push(&at(6, other));
        assert!(s.changes("dc9.exemple.test").is_empty());
        let mut away = dc();
        away["available"] = json!(false);
        s.push(&at(7, away));
        assert_eq!(s.count("dc1.exemple.test"), 5);
        (0..20).for_each(|n| s.push(&at(n, dc())));
        assert_eq!(s.count("dc1.exemple.test"), KEPT);
    }
}
