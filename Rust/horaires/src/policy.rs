//! Contrat JSON partagé par l’éditeur WAPTEXT et le moteur local.
//! Les jours ISO 1 à 7 désignent la date de départ, même après un passage à minuit.
use serde_json::Value;

struct Slot {
    days: [bool; 7],
    start: u16,
    end: u16,
}

fn time(input: &Value) -> Result<u16, String> {
    let bad = "Une heure doit être au format HH:MM, de 00:00 à 23:59.";
    let [h1, h2, b':', m1, m2] = input.as_str().ok_or(bad)?.as_bytes() else {
        return Err(bad.into());
    };
    let digit = |b: &u8| {
        if b.is_ascii_digit() {
            Ok(u16::from(b - b'0'))
        } else {
            Err(bad)
        }
    };
    let hour = 10 * digit(h1)? + digit(h2)?;
    let min = 10 * digit(m1)? + digit(m2)?;
    if hour >= 24 || min >= 60 {
        return Err(bad.into());
    }
    Ok(hour * 60 + min)
}

fn slots(v: &Value) -> Result<Vec<Slot>, String> {
    if v["schema"].as_u64() != Some(1) || v.as_object().map(|m| m.len()) != Some(3) {
        return Err("La stratégie doit contenir exactement schema (1), mode et windows.".into());
    }
    let rows = v["windows"]
        .as_array()
        .ok_or("Le champ windows doit être un tableau.")?;
    match v["mode"].as_str() {
        Some("always") if rows.is_empty() => return Ok(Vec::new()),
        Some("always") => return Err("Le mode permanent exige une liste de créneaux vide.".into()),
        Some("windows") if (1..=12).contains(&rows.len()) => {}
        Some("windows") => return Err("Prévoyez de 1 à 12 créneaux.".into()),
        _ => return Err("Mode inconnu. Choisissez always ou windows.".into()),
    }
    let mut list = Vec::with_capacity(rows.len());
    for (n, row) in rows.iter().enumerate() {
        let parse = || -> Result<Slot, String> {
            if row.as_object().map(|m| m.len()) != Some(3) {
                return Err("Seuls days, start et end sont attendus.".into());
            }
            let mut days = [false; 7];
            let dates = row["days"]
                .as_array()
                .filter(|a| (1..=7).contains(&a.len()))
                .ok_or("Choisissez au moins un jour de la semaine.")?;
            for d in dates {
                let i = d
                    .as_u64()
                    .filter(|n| (1..=7).contains(n))
                    .ok_or("Un jour doit être un entier de 1 à 7.")?
                    as usize
                    - 1;
                if days[i] {
                    return Err("Un jour apparaît plusieurs fois.".into());
                }
                days[i] = true;
            }
            let start = time(&row["start"])?;
            let end = time(&row["end"])?;
            if start == end {
                return Err("Les heures de début et de fin doivent être distinctes.".into());
            }
            Ok(Slot { days, start, end })
        };
        list.push(parse().map_err(|why| format!("Créneau {} · {why}", n + 1))?);
    }
    Ok(list)
}

pub fn validate(v: &Value) -> Result<(), String> {
    slots(v).map(drop)
}

/// Évaluation en heure murale locale. Une heure répétée est évaluée de façon identique.
#[allow(dead_code)]
pub fn due(v: &Value, day: u16, hour: u16, minute: u16) -> Result<bool, String> {
    if !(1..=7).contains(&day) || hour >= 24 || minute >= 60 {
        return Err("Heure locale indisponible.".into());
    }
    Ok(active(&slots(v)?, day, hour * 60 + minute))
}

fn active(rows: &[Slot], day: u16, at: u16) -> bool {
    let today = usize::from(day - 1);
    rows.is_empty()
        || rows.iter().any(|slot| {
            if slot.start < slot.end {
                slot.days[today] && (slot.start..slot.end).contains(&at)
            } else {
                (slot.days[today] && at >= slot.start)
                    || (slot.days[(today + 6) % 7] && at < slot.end)
            }
        })
}

/// Prochaine bascule en heure murale. Ne déduit pas de durée réelle lors
/// du changement de fuseau ou du passage heure d'été / heure d'hiver.
#[allow(dead_code)]
pub fn preview(v: &Value, day: u16, clock: &str) -> Result<Value, String> {
    let rows = slots(v)?;
    let minute = time(&serde_json::json!(clock))?;
    if !(1..=7).contains(&day) {
        return Err("Jour ISO attendu de 1 à 7.".into());
    }
    let current = active(&rows, day, minute);
    let mut result = serde_json::json!({"mode":v["mode"],"day":day,"time":clock,
        "active":current,"next":null});
    for delta in 1..=7 * 1440 {
        let clock = minute + delta;
        let next_day = (day - 1 + clock / 1440) % 7 + 1;
        let t = clock % 1440;
        if active(&rows, next_day, t) != current {
            result["next"] = serde_json::json!({"day":next_day,
                "time":format!("{:02}:{:02}",t/60,t%60),"active":!current});
            break;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn prochaine_transition_ignore_les_chevauchements() {
        let v = json!({"schema":1,"mode":"windows","windows":[
            {"days":[7],"start":"23:00","end":"01:00"},
            {"days":[1],"start":"00:30","end":"02:00"}]});
        assert_eq!(
            preview(&v, 7, "23:59").unwrap()["next"],
            json!({"day":1,"time":"02:00","active":false})
        );
        assert_eq!(
            preview(&v, 1, "02:00").unwrap()["next"],
            json!({"day":7,"time":"23:00","active":true})
        );
        assert!(preview(&v, 1, "24:00").is_err());
        assert!(preview(&v, 8, "12:00").is_err());
        let a = json!({"schema":1,"mode":"always","windows":[]});
        assert_eq!(preview(&a, 7, "00:00").unwrap()["next"], Value::Null);
    }
    #[test]
    fn inclusif_et_exclusif() {
        let v = json!({"schema":1,"mode":"windows","windows":[{"days":[1,3],"start":"07:00","end":"09:00"},{"days":[1],"start":"08:45","end":"10:05"}]});
        for (day, h, m, ok) in [
            (1, 6, 59, false),
            (1, 7, 0, true),
            (3, 8, 59, true),
            (3, 9, 0, false),
            (1, 9, 0, true),
            (1, 10, 5, false),
            (2, 8, 0, false),
        ] {
            assert_eq!(due(&v, day, h, m), Ok(ok));
        }
    }
    #[test]
    fn dimanche_vers_lundi() {
        let v = json!({"schema":1,"mode":"windows","windows":[{"days":[7],"start":"22:30","end":"01:15"}]});
        for (day, h, m, ok) in [
            (7, 0, 45, false),
            (7, 22, 29, false),
            (7, 22, 30, true),
            (1, 0, 0, true),
            (1, 1, 14, true),
            (1, 1, 15, false),
            (1, 22, 30, false),
        ] {
            assert_eq!(due(&v, day, h, m), Ok(ok));
        }
    }
    #[test]
    fn permanent_et_schema_strict() {
        let always = json!({"schema":1,"mode":"always","windows":[]});
        assert_eq!(due(&always, 7, 23, 59), Ok(true));
        assert!(due(&always, 0, 12, 30).is_err());
        let row = json!({"days":[1],"start":"09:00","end":"12:00"});
        let mut v = json!({"schema":1,"mode":"windows","windows":[row]});
        for (k, x) in [
            ("mode", json!("always")),
            ("windows", json!([])),
            ("schema", json!(2)),
            ("unknown", json!(0)),
            ("windows", json!(vec![row.clone(); 13])),
        ] {
            let mut bad = v.clone();
            bad[k] = x;
            assert!(validate(&bad).is_err());
        }
        for (k, x) in [
            ("days", json!([1, 1])),
            ("days", json!([])),
            ("days", json!([0])),
            ("days", json!([8])),
            ("days", json!(["2"])),
            ("end", json!("09:00")),
            ("extra", json!(1)),
            ("end", json!("08:60")),
            ("end", json!("7:30")),
            ("end", json!("24:00")),
            ("end", json!("0é:5")),
        ] {
            v["windows"][0] = row.clone();
            v["windows"][0][k] = x;
            assert!(validate(&v).is_err());
        }
    }
}
