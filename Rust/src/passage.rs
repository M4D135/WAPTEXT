//! Règle de passage d’une étape de campagne à la suivante : seuil d’échecs, audit de la
//! première vague, plage horaire. Un verdict, jamais un envoi.
use serde_json::{json, Value};
use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset, Weekday};

const BAD: &str = "Règle de passage à vérifier.";
/// Au-delà, l’échec est la règle : une décision reste demandée.
pub(crate) const LIMIT: u64 = 50;

#[derive(Clone, Debug, PartialEq)]
struct Window {
    from: Time,
    to: Time,
    /// Lundi vaut 1, dimanche 7.
    days: Vec<u8>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rule {
    /// Un audit réussi, fait après l’installation, sur la première vague.
    pub audit: bool,
    /// Part d’échecs tolérée sans décision, en pour cent des postes de l’étape.
    pub limit: u64,
    window: Option<Window>,
}
/// Ce que la plage dit maintenant, et l’instant où cela change.
#[derive(Debug, PartialEq)]
pub(crate) struct Gate {
    pub open: bool,
    pub change: PrimitiveDateTime,
}

fn hour(v: &Value) -> Option<Time> {
    let s = v.as_str().filter(|s| s.len() == 5 && s.as_bytes()[2] == b':')?;
    let part = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<u8>().ok()).flatten();
    Time::from_hms(part(s.get(..2)?)?, part(s.get(3..)?)?, 0).ok()
}
impl Window {
    fn read(v: &Value) -> Option<Self> {
        let fields = v.as_object().filter(|o| o.len() == 3)?;
        let mut days = vec![];
        for d in fields.get("days")?.as_array().filter(|a| !a.is_empty())? {
            let d = d.as_u64().filter(|d| (1..=7).contains(d))? as u8;
            if days.contains(&d) {
                return None;
            }
            days.push(d);
        }
        let (from, to) = (hour(fields.get("from")?)?, hour(fields.get("to")?)?);
        (from != to).then_some(Self { from, to, days })
    }
    /// Plages ouvertes ce jour-là. Après minuit, la fin tombe le lendemain.
    fn on(&self, day: Date) -> Option<(PrimitiveDateTime, PrimitiveDateTime)> {
        self.days.contains(&day.weekday().number_from_monday()).then_some(())?;
        let last = if self.from < self.to { day } else { day.next_day()? };
        Some((day.with_time(self.from), last.with_time(self.to)))
    }
    fn gate(&self, now: PrimitiveDateTime) -> Option<Gate> {
        let spans = (-1..=8).filter_map(|n| self.on(now.date().checked_add(Duration::days(n))?));
        for (start, end) in spans {
            if now < start {
                return Some(Gate { open: false, change: start });
            }
            if now < end {
                return Some(Gate { open: true, change: end });
            }
        }
        None
    }
}
fn day(d: Weekday) -> &'static str {
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"][d.number_days_from_monday() as usize]
}
fn month(m: Month) -> &'static str {
    [
        "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre",
        "novembre", "décembre",
    ][m as usize - 1]
}
/// Heure du PC. La plage se lit sur l’horloge que le technicien a devant lui.
fn local() -> (PrimitiveDateTime, UtcOffset) {
    let now = crate::clock::utc();
    let zone = UtcOffset::local_offset_at(now).unwrap_or(UtcOffset::UTC);
    let t = now.to_offset(zone);
    (PrimitiveDateTime::new(t.date(), t.time()), zone)
}

impl Rule {
    /// `Null` : aucune règle choisie. Chaque échec demande alors une décision.
    pub(crate) fn read(v: &Value) -> Result<Self, String> {
        if v.is_null() {
            return Ok(Self::default());
        }
        let fields = v.as_object().ok_or(BAD)?;
        if fields.keys().any(|k| !matches!(k.as_str(), "audit" | "limit" | "window")) {
            return Err(BAD.into());
        }
        let limit = v["limit"].as_u64().filter(|n| *n <= LIMIT);
        Ok(Self {
            audit: v["audit"].as_bool().ok_or(BAD)?,
            limit: limit.ok_or("Seuil d’échecs : un nombre entier de 0 à 50 %.")?,
            window: match &v["window"] {
                Value::Null => None,
                w => Some(Window::read(w).ok_or(
                    "Plage horaire : deux heures différentes au format 08:00 et au moins un jour.",
                )?),
            },
        })
    }
    /// Refus de préparer ou d’envoyer hors de la plage choisie.
    pub(crate) fn allowed(&self) -> Result<(), String> {
        let shut = self.window.as_ref().and_then(|w| w.gate(local().0)).filter(|g| !g.open);
        shut.map_or(Ok(()), |g| Err(closed(g.change)))
    }
    /// La même chose pour l’écran, avec l’instant du prochain changement.
    pub(crate) fn view(&self) -> Value {
        let (now, zone) = local();
        let Some(gate) = self.window.as_ref().and_then(|w| w.gate(now)) else {
            return Value::Null;
        };
        let at = gate.change.assume_offset(zone).unix_timestamp() * 1000;
        json!({"open":gate.open,"at":at,"text":if gate.open {
            format!("Dans la plage horaire, jusqu’à {:02}:{:02}.", gate.change.hour(), gate.change.minute())
        } else {
            closed(gate.change)
        }})
    }
}
fn closed(t: PrimitiveDateTime) -> String {
    format!(
        "Hors plage horaire. Prochaine ouverture : {} {} {} à {:02}:{:02}.",
        day(t.weekday()), t.day(), month(t.month()), t.hour(), t.minute()
    )
}

/// Ce qu’une ligne dit de l’étape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    Ok,
    Error,
    Pending,
    Unknown,
    /// Laissée de côté par une décision déjà prise.
    Aside,
}
impl Found {
    pub(crate) fn code(self) -> &'static str {
        ["ok", "error", "pending", "unknown", "aside"][self as usize]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Tout est prouvé, ou les échecs restent sous le seuil choisi.
    Go,
    Wait,
    /// « Poursuivre » ou « S’arrêter ».
    Decide,
}
impl Verdict {
    pub(crate) fn code(self) -> &'static str {
        ["go", "wait", "decide"][self as usize]
    }
}
/// Audit d’un paquet dont la version est prouvée. `recent` : fait après l’installation.
pub(crate) fn audit(status: &str, recent: Option<bool>) -> (Found, &'static str) {
    match (status, recent) {
        ("", _) => (Found::Pending, "Audit non relu"),
        (_, None) => (Found::Unknown, "Audit sans date utilisable"),
        (_, Some(false)) => (Found::Pending, "Audit antérieur à l’installation"),
        ("OK", _) => (Found::Ok, "Audit réussi"),
        ("WARNING", _) => (Found::Error, "Audit avec avertissement"),
        ("ERROR", _) => (Found::Error, "Audit en erreur"),
        // Aucune relecture ne le rendra lisible : une décision, pas une attente sans fin.
        _ => (Found::Unknown, "État d’audit non reconnu"),
    }
}
/// Une issue inconnue n’est jamais tolérée en silence, même sous le seuil : elle retient
/// aussi les postes pas encore servis, une décision est donc demandée tout de suite.
pub(crate) fn verdict(rows: &[Found], limit: u64) -> Verdict {
    let count = |f: Found| rows.iter().filter(|r| **r == f).count() as u64;
    let (error, unknown, pending) = (count(Found::Error), count(Found::Unknown), count(Found::Pending));
    if unknown > 0 || rows.is_empty() || error * 100 > limit.min(LIMIT) * rows.len() as u64 {
        Verdict::Decide
    } else if pending > 0 {
        Verdict::Wait
    } else {
        Verdict::Go
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Found::*;
    fn at(day: u8, h: u8, m: u8) -> PrimitiveDateTime {
        // Le 4 janvier 2027 est un lundi.
        Date::from_calendar_date(2027, Month::January, day).unwrap().with_hms(h, m, 0).unwrap()
    }
    fn window(from: &str, to: &str, days: &[u8]) -> Value {
        json!({"audit":false,"limit":0,"window":{"from":from,"to":to,"days":days}})
    }
    fn gate(rule: &Value, now: PrimitiveDateTime) -> (bool, PrimitiveDateTime) {
        let g = Rule::read(rule).unwrap().window.unwrap().gate(now).unwrap();
        (g.open, g.change)
    }

    #[test]
    fn une_regle_ne_porte_que_des_valeurs_bornees() {
        assert_eq!(Rule::read(&Value::Null).unwrap(), Rule::default());
        assert!(Rule::read(&json!({"audit":true,"limit":50})).unwrap().audit);
        for bad in [
            json!([]),
            json!({"limit":0}),
            json!({"audit":true}),
            json!({"audit":1,"limit":0}),
            json!({"audit":true,"limit":51}),
            json!({"audit":true,"limit":2.5}),
            json!({"audit":true,"limit":0,"command":"x"}),
            window("08:00", "08:00", &[1]),
            window("8:00", "12:00", &[1]),
            window("24:00", "12:00", &[1]),
            window("+8:00", "12:00", &[1]),
            window("08:00", "12:60", &[1]),
            window("08:00", "12:00", &[]),
            window("08:00", "12:00", &[8]),
            window("08:00", "12:00", &[1, 1]),
        ] {
            assert!(Rule::read(&bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn la_plage_dit_si_elle_est_ouverte_et_quand_cela_change() {
        let day = window("08:00", "12:00", &[1, 2]);
        assert_eq!(gate(&day, at(4, 7, 59)), (false, at(4, 8, 0)));
        assert_eq!(gate(&day, at(4, 8, 0)), (true, at(4, 12, 0)));
        assert_eq!(gate(&day, at(4, 12, 0)), (false, at(5, 8, 0)));
        assert_eq!(gate(&day, at(6, 9, 0)), (false, at(11, 8, 0)));
        // La nuit du lundi se termine mardi, même si mardi n’est pas choisi.
        let night = window("22:00", "05:00", &[1]);
        assert_eq!(gate(&night, at(4, 23, 0)), (true, at(5, 5, 0)));
        assert_eq!(gate(&night, at(5, 4, 59)), (true, at(5, 5, 0)));
        assert_eq!(gate(&night, at(5, 5, 0)), (false, at(11, 22, 0)));
        assert_eq!(closed(at(11, 22, 0)), "Hors plage horaire. Prochaine ouverture : lundi 11 janvier à 22:00.");
    }
    #[test]
    fn seul_un_audit_fait_apres_l_installation_compte() {
        assert_eq!(audit("OK", Some(true)).0, Ok);
        for (status, recent) in [("", Some(true)), ("OK", Some(false)), ("ERROR", Some(false))] {
            assert_eq!(audit(status, recent).0, Pending, "{status} {recent:?}");
        }
        for (status, recent) in [("OK", None), ("AUTRE", Some(true))] {
            assert_eq!(audit(status, recent).0, Unknown, "{status} {recent:?}");
        }
        assert_eq!((audit("ERROR", Some(true)).0, audit("WARNING", Some(true)).0), (Error, Error));
    }
    #[test]
    fn le_verdict_demande_une_decision_des_le_seuil_depasse() {
        let v = |rows: &[Found], limit| verdict(rows, limit);
        assert_eq!(v(&[Ok, Ok], 0), Verdict::Go);
        assert_eq!(v(&[Ok, Aside], 0), Verdict::Go);
        assert_eq!(v(&[Ok, Pending], 0), Verdict::Wait);
        assert_eq!(v(&[Error, Pending, Pending], 0), Verdict::Decide);
        // Un échec sur quatre reste sous 25 %, deux le dépassent.
        assert_eq!(v(&[Error, Pending, Ok, Ok], 25), Verdict::Wait);
        assert_eq!(v(&[Error, Ok, Ok, Ok], 25), Verdict::Go);
        assert_eq!(v(&[Error, Error, Ok, Ok], 25), Verdict::Decide);
        // Une issue inconnue ne passe jamais toute seule.
        assert_eq!(v(&[Unknown, Ok, Ok, Ok], 50), Verdict::Decide);
        // Sous le seuil avec des postes à servir : attendre ne débloquerait rien.
        assert_eq!(v(&[Unknown, Pending, Pending, Pending], 50), Verdict::Decide);
        assert_eq!(v(&[], 0), Verdict::Decide);
    }
}
