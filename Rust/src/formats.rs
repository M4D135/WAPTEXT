//! Dates et états des vues, écrits sous la même forme que dans `formats.js`. Rust pose l’instant dans
//! `<time>` et le code WAPT dans `<data>`. La page écrit « 30/12/2026 18:24 · il y a 3 h » ou « À mettre
//! à jour » et garde l’UTC ou le code en infobulle.
//! Les textes copiés, les exports et les journaux gardent leur format.
use crate::studio::escape;
use serde_json::Value;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};

/// Valeur absente, jamais remplacée par zéro ni par une date du jour.
const ABSENT: &str = "–";

/// Formes déjà écrites par les lectures. « 9 » vaut un chiffre, la plus longue passe d’abord.
const SHAPES: [&str; 11] = [
    "99/99/9999 à 99 h 99 UTC",
    "99/99/9999 · 99:99:99 UTC",
    "99/99/9999 · 99:99 UTC",
    "9999-99-99 à 99:99:99 UTC",
    "9999-99-99T99:99:99Z",
    "99/99 · 99:99:99 UTC",
    "99/99 · 99:99:99",
    "99/99/9999 99:99:99",
    "99/99/9999 99:99",
    "99/99/9999",
    "9999-99-99",
];

enum Moment {
    Utc(OffsetDateTime),
    /// Heure du poste, sans décalage connu.
    Local(PrimitiveDateTime),
    Day(Date),
}

fn day(d: Date) -> String {
    format!("{:02}/{:02}/{}", d.day(), u8::from(d.month()), d.year())
}

impl Moment {
    fn node(&self) -> String {
        let iso = |d: Date| format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day());
        let clock = |t: Time| format!("{:02}:{:02}", t.hour(), t.minute());
        let (at, shown) = match self {
            Self::Utc(t) => (
                format!("{}T{}:{:02}Z", iso(t.date()), clock(t.time()), t.second()),
                format!("{} {} UTC", day(t.date()), clock(t.time())),
            ),
            Self::Local(t) => (
                format!("{}T{}:{:02}", iso(t.date()), clock(t.time()), t.second()),
                format!("{} {}", day(t.date()), clock(t.time())),
            ),
            Self::Day(d) => (iso(*d), day(*d)),
        };
        format!(r#"<time datetime="{at}">{shown}</time>"#)
    }
    fn local(&self) -> String {
        match self {
            Self::Utc(t) => crate::ops::stamp(*t),
            Self::Local(t) => format!("{} {:02}:{:02}", day(t.date()), t.hour(), t.minute()),
            Self::Day(d) => day(*d),
        }
    }
}

/// Longueur et valeur de la date qui commence ce texte. Une date impossible reste du texte.
fn read(raw: &str) -> Option<(usize, Moment)> {
    SHAPES.iter().find_map(|shape| {
        let (mut rest, mut numbers, mut inside) = (raw.chars(), Vec::<u32>::new(), false);
        for want in shape.chars() {
            let got = rest.next()?;
            if want != '9' {
                inside = false;
                if got != want {
                    return None;
                }
                continue;
            }
            let digit = got.to_digit(10)?;
            match numbers.last_mut().filter(|_| inside) {
                Some(n) => *n = *n * 10 + digit,
                None => numbers.push(digit),
            }
            inside = true;
        }
        if rest.as_str().starts_with(|c: char| c.is_alphanumeric()) {
            return None;
        }
        let date = |y: i32, m: u32, d: u32| {
            Date::from_calendar_date(y, Month::try_from(m as u8).ok()?, d as u8).ok()
        };
        let (date, clock) = if shape.starts_with("9999") {
            (date(numbers[0] as i32, numbers[1], numbers[2])?, &numbers[3..])
        } else if shape.starts_with("99/99/") {
            (date(numbers[2] as i32, numbers[1], numbers[0])?, &numbers[3..])
        } else {
            // Une lecture de la session n’écrit pas l’année. Elle est passée : c’est la plus récente.
            // L’heure est celle du poste, en avance de 14 h au plus sur UTC : il peut déjà être à l’an prochain.
            let limit = crate::clock::utc() + time::Duration::hours(14);
            let hour = numbers.get(2).copied().unwrap_or_default();
            let last = |y| {
                let day = date(y, numbers[1], numbers[0])?;
                let at = day.with_time(Time::from_hms(hour as u8, 0, 0).ok()?);
                (at.assume_utc() <= limit).then_some(day)
            };
            (last(limit.year()).or_else(|| last(limit.year() - 1))?, &numbers[2..])
        };
        let moment = match *clock {
            [] => Moment::Day(date),
            [h, m, ref s @ ..] => {
                let s = s.first().copied().unwrap_or_default();
                let at = date.with_time(Time::from_hms(h as u8, m as u8, s as u8).ok()?);
                if shape.ends_with(['C', 'Z']) {
                    Moment::Utc(at.assume_utc())
                } else {
                    Moment::Local(at)
                }
            }
            _ => return None,
        };
        Some((raw.len() - rest.as_str().len(), moment))
    })
}

fn rewrite(raw: &str, text: impl Fn(&str) -> String, dated: impl Fn(&Moment) -> String) -> String {
    let (mut out, mut from, mut at) = (String::with_capacity(raw.len()), 0, 0);
    while let Some(c) = raw[at..].chars().next() {
        // Un nombre plus long ou un numéro de version ne contient pas de date.
        let edge = c.is_ascii_digit()
            && !raw[..at].ends_with(|p: char| p.is_alphanumeric() || matches!(p, '/' | '-' | '.'));
        if let Some((len, moment)) = edge.then(|| read(&raw[at..])).flatten() {
            out += &text(&raw[from..at]);
            out += &dated(&moment);
            at += len;
            from = at;
        } else {
            at += c.len_utf8();
        }
    }
    out + &text(&raw[from..])
}

fn moment(seconds: &Value) -> Option<Moment> {
    let t = OffsetDateTime::from_unix_timestamp(seconds.as_i64()?).ok()?;
    Some(Moment::Utc(t))
}

/// Instant connu en secondes, pour une vue.
pub(crate) fn at(seconds: &Value) -> String {
    moment(seconds).map_or_else(|| ABSENT.into(), |m| m.node())
}
/// Le même instant sans balise, pour une liste déroulante, une infobulle ou une question.
pub(crate) fn at_plain(seconds: &Value) -> String {
    moment(seconds).map_or_else(|| ABSENT.into(), |m| m.local())
}
/// Texte déjà rédigé, pour une vue. Ses dates sont balisées, le reste est échappé.
pub(crate) fn text(raw: &str) -> String {
    rewrite(raw, escape, Moment::node)
}
/// Le même texte sans balise.
pub(crate) fn plain(raw: &str) -> String {
    rewrite(raw, str::to_owned, Moment::local)
}
/// Case d’un tableau ou d’une fiche. Une date absente reste absente.
pub(crate) fn cell(raw: &str) -> String {
    if raw.is_empty() {
        ABSENT.into()
    } else {
        text(raw)
    }
}
/// Date reçue de WAPT. La page la lit comme dans ses autres écrans, ou la laisse telle quelle.
pub(crate) fn wapt(raw: &str) -> String {
    if raw.is_empty() {
        return ABSENT.into();
    }
    let raw = escape(raw);
    format!(r#"<time datetime="{raw}">{raw}</time>"#)
}
/// État reçu de WAPT. `domain` est celui de `wxFormat.state` : `host`, `audit`, `package` ou `reach`.
pub(crate) fn state(code: &Value, domain: &str) -> String {
    let code = match code {
        Value::String(s) => escape(s.trim()),
        Value::Bool(_) | Value::Number(_) => code.to_string(),
        _ => String::new(),
    };
    if code.is_empty() {
        return ABSENT.into();
    }
    format!(r#"<data class="{domain}" value="{code}">{code}</data>"#)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chaque_forme_porte_le_meme_instant() {
        let utc = r#"<time datetime="2026-12-31T08:12:00Z">31/12/2026 08:12 UTC</time>"#;
        for raw in [
            "31/12/2026 à 08 h 12 UTC",
            "31/12/2026 · 08:12:00 UTC",
            "31/12/2026 · 08:12 UTC",
            "2026-12-31 à 08:12:00 UTC",
            "2026-12-31T08:12:00Z",
        ] {
            assert_eq!(text(raw), utc, "{raw}");
        }
        assert_eq!(at(&json!(1_798_704_720)), utc);
        for raw in ["31/12/2026 09:12:00", "31/12/2026 09:12"] {
            assert_eq!(text(raw), r#"<time datetime="2026-12-31T09:12:00">31/12/2026 09:12</time>"#);
        }
        for raw in ["31/12/2026", "2026-12-31"] {
            assert_eq!(text(raw), r#"<time datetime="2026-12-31">31/12/2026</time>"#);
        }
    }

    #[test]
    fn une_phrase_garde_son_texte_et_ses_deux_dates() {
        assert_eq!(
            text("du 30/12/2026 · 08:12 UTC au 31/12/2026 · 09:00 UTC · <3 absents>"),
            concat!(
                r#"du <time datetime="2026-12-30T08:12:00Z">30/12/2026 08:12 UTC</time>"#,
                r#" au <time datetime="2026-12-31T09:00:00Z">31/12/2026 09:00 UTC</time> · &lt;3 absents&gt;"#
            )
        );
        let one = plain("Copie du 30/12/2026, à remplacer <ici>");
        assert_eq!(one, "Copie du 30/12/2026, à remplacer <ici>");
    }

    #[test]
    fn rien_ne_devient_une_date_par_erreur() {
        for raw in [
            "31/02/2026",
            "2026-13-01",
            "31/12/2026 · 24:00 UTC",
            "1.31/12/2026",
            "931/12/2026",
            "31/12/20261",
            "2026-12-31T08:12:00.5Z",
            "10.2026-12-31",
            "Date inconnue",
            "",
        ] {
            assert!(!text(raw).contains("datetime=\"2026-12-31T") && !text(raw).contains("02-31"), "{raw}");
        }
        assert_eq!(text("31/02/2026"), "31/02/2026");
        assert_eq!(text("31/12/20261"), "31/12/20261");
        assert_eq!(cell(""), "–");
        assert_eq!(at(&Value::Null), "–");
        assert_eq!(at(&json!("1798704720")), "–");
        assert_eq!(at_plain(&json!(i64::MAX)), "–");
    }

    #[test]
    fn une_lecture_sans_annee_est_la_plus_recente() {
        let now = crate::clock::utc();
        // Pas 364 : le 31 décembre, « 01/01 » peut déjà être le lendemain.
        for days in [0, 1, 200, 363] {
            let at = now - time::Duration::days(days);
            let raw = format!("{:02}/{:02} · 10:20:30", at.day(), u8::from(at.month()));
            let day = at.date();
            let want = format!("datetime=\"{:04}-{:02}-{:02}T10:20:30\"", day.year(), u8::from(day.month()), day.day());
            assert!(text(&raw).contains(&want), "{raw} {want}");
        }
    }

    #[test]
    fn la_premiere_heure_de_l_annee_ne_recule_pas_d_un_an() {
        // Le 31 décembre à 23 h 30 UTC, il est déjà minuit passé sur le poste du technicien.
        let now = crate::clock::utc();
        let eve = |year| {
            let day = Date::from_calendar_date(year, Month::December, 31).unwrap();
            day.with_time(Time::from_hms(23, 30, 0).unwrap()).assume_utc()
        };
        let year = now.year() + i32::from(eve(now.year()) < now);
        crate::clock::avancer((eve(year) - now).unsigned_abs());
        for (raw, want) in [
            ("01/01 · 00:20:30", format!("{}-01-01T00:20:30", year + 1)),
            ("31/12 · 22:20:30", format!("{year}-12-31T22:20:30")),
            ("02/01 · 08:00:00", format!("{year}-01-02T08:00:00")),
        ] {
            assert!(text(raw).contains(&format!("datetime=\"{want}\"")), "{raw} {want}");
        }
    }

    #[test]
    fn une_date_wapt_reste_lisible_par_la_page() {
        assert_eq!(
            wapt("2026-12-30 17:24:00.12+01:00"),
            r#"<time datetime="2026-12-30 17:24:00.12+01:00">2026-12-30 17:24:00.12+01:00</time>"#
        );
        assert_eq!(wapt("<b>\""), r#"<time datetime="&lt;b&gt;&quot;">&lt;b&gt;&quot;</time>"#);
        assert_eq!(wapt(""), "–");
    }

    #[test]
    fn un_etat_garde_son_code_pour_la_page() {
        assert_eq!(state(&json!(" TO-UPGRADE "), "host"), r#"<data class="host" value="TO-UPGRADE">TO-UPGRADE</data>"#);
        assert_eq!(state(&json!(false), "reach"), r#"<data class="reach" value="false">false</data>"#);
        assert_eq!(state(&json!("<i>"), "audit"), r#"<data class="audit" value="&lt;i&gt;">&lt;i&gt;</data>"#);
        for absent in [Value::Null, json!(""), json!([1])] {
            assert_eq!(state(&absent, "host"), "–");
        }
    }
}
