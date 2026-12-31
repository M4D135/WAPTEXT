//! Retrouver une personne ou un groupe d’après ce qui se dit au téléphone. La
//! saisie ne fournit que des valeurs littérales. Attributs, jokers, type et
//! portée restent natifs.
use super::{literal, Result};
use std::fmt::Write;

const ASK: &str = "Indiquez un nom, un identifiant ou un numéro, de 2 à 64 caractères.";
const WORDS: usize = 4;
/// Au-delà, la saisie est trop courte pour choisir. La lecture s’arrête et le dit.
#[cfg(any(test, windows))]
pub(super) const LIMIT: usize = 200;
/// Numéros où la personne peut répondre. Une télécopie n’en est pas un.
pub(in crate::directory) const PHONES: &[&str] =
    &["telephoneNumber", "mobile", "otherTelephone", "otherMobile"];

/// Fin d’un numéro, sans mise en forme ni indicatif : trois chiffres au moins.
/// Un numéro français garde ses neuf derniers chiffres, écrit 06 ou +33 6.
pub(crate) fn digits(raw: &str) -> Option<String> {
    let raw = raw.trim().replace("(0)", "");
    if raw.parse::<std::net::Ipv4Addr>().is_ok() {
        return None;
    }
    let (abroad, rest) = match raw.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, raw.as_str()),
    };
    let mut number = String::new();
    for c in rest.chars() {
        match c {
            '0'..='9' => number.push(c),
            ' ' | '.' | '-' | '/' | '(' | ')' | '\u{a0}' | '\u{202f}' => (),
            _ => return None,
        }
    }
    let local = if abroad {
        number.strip_prefix("33")
    } else {
        number
            .strip_prefix("0033")
            .or_else(|| number.strip_prefix("00"))
            .or_else(|| number.strip_prefix('0').filter(|n| n.len() == 9))
    };
    let number = local.unwrap_or(&number);
    (3..=15).contains(&number.len()).then(|| number.to_owned())
}

/// Mots d’un nom ou d’un identifiant : « c.martin » en compte deux.
pub(crate) fn parts(typed: &str) -> Vec<&str> {
    typed
        .split(|c: char| c.is_whitespace() || ".'’_-@".contains(c))
        .filter(|w| !w.is_empty())
        .collect()
}

fn word(out: &mut String, word: &str) {
    let w = literal(word);
    // Deux lettres au milieu d’un nom ramèneraient tout l’annuaire.
    let inside = if word.chars().count() > 2 { "*" } else { "" };
    let _ = write!(
        out,
        "(|(name={inside}{w}*)(displayName={inside}{w}*)(displayName=* {w}*)(sn={w}*)(givenName={w}*)(sAMAccountName={inside}{w}*)(userPrincipalName={w}*))"
    );
}
fn every(words: &[&str]) -> String {
    let mut out = String::from("(&");
    words.iter().for_each(|w| word(&mut out, w));
    out.push(')');
    out
}

/// `near` cherche des noms voisins, quand la saisie exacte n’a rien donné.
pub(super) fn filter(raw: &str, near: bool) -> Result<String> {
    let typed = raw.trim();
    let size = typed.chars().count();
    if !(2..=64).contains(&size) || raw.chars().any(char::is_control) {
        return Err(ASK.into());
    }
    let words = typed.split_whitespace().collect::<Vec<_>>();
    let parts = parts(typed);
    let number = digits(typed);
    if parts.is_empty() || number.is_none() && (words.len() > WORDS || parts.len() > 2 * WORDS) {
        return Err(ASK.into());
    }
    let mut out = String::from("(|");
    if near {
        for part in parts.iter().filter(|p| p.chars().count() > 2) {
            let head = literal(&part.chars().take(3).collect::<String>());
            let tail = part.chars().rev().take(3).collect::<Vec<_>>();
            let tail = literal(&tail.into_iter().rev().collect::<String>());
            let _ = write!(
                out,
                "(displayName={head}*)(displayName=* {head}*)(name={head}*)(sn={head}*)(sn=*{tail})(sAMAccountName={head}*)"
            );
        }
        if out.len() == 2 {
            return Err(ASK.into());
        }
    } else {
        // Un numéro écrit par paires n’est pas un nom de plusieurs mots.
        let name = number.is_none() || words.len() == 1;
        if let Some(number) = number {
            let mut spaced = String::new();
            for c in number.chars() {
                spaced.push('*');
                spaced.push(c);
            }
            for attr in PHONES {
                let _ = write!(out, "({attr}={spaced})");
            }
        }
        if typed.contains('@') && words.len() == 1 {
            let mail = literal(typed);
            let _ = write!(out, "(mail={mail})(userPrincipalName={mail})");
        } else if name {
            out.push_str(&every(&words));
            // « c.martin » se lit aussi « C » puis « Martin ».
            if parts.len() > words.len() {
                out.push_str(&every(&parts));
            }
        }
    }
    out.push(')');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_numero_garde_ses_derniers_chiffres_quelle_que_soit_son_ecriture() {
        for raw in [
            "06 12 34 56 78",
            "+33 6 12 34 56 78",
            "+33 (0)6.12.34.56.78",
            "0033-6-12-34-56-78",
            "0612345678",
        ] {
            assert_eq!(digits(raw).as_deref(), Some("612345678"), "{raw}");
        }
        assert_eq!(digits("4512").as_deref(), Some("4512"));
        assert_eq!(digits("+41 22 123 45 67").as_deref(), Some("41221234567"));
        assert_eq!(digits("0041 22 123 45 67").as_deref(), Some("41221234567"));
        for raw in [
            "12",
            "10.0.0.5",
            "06 12 poste 4",
            "c.martin",
            "",
            "1234567890123456",
        ] {
            assert_eq!(digits(raw), None, "{raw}");
        }
    }
    #[test]
    fn la_saisie_reste_une_valeur_et_ne_porte_aucun_joker() {
        for near in [false, true] {
            let built = filter("*)(objectClass=*", near).unwrap();
            assert!(built.contains(r"\2a\29\28"), "{built}");
            assert!(!built.contains("(objectClass"), "{built}");
        }
        for raw in ["", " ", "a", "a\nb", "un deux trois quatre cinq", "...."] {
            assert_eq!(filter(raw, false), Err(ASK.to_owned()), "{raw:?}");
        }
        assert!(filter(&"a".repeat(65), false).is_err());
        // Deux lettres ne se cherchent qu’au début d’un nom.
        let short = filter("li", false).unwrap();
        assert!(
            short.contains("(name=li*)") && !short.contains("=*li"),
            "{short}"
        );
        assert!(filter("ab cd", true).is_err());
    }
    #[test]
    fn un_numero_se_cherche_par_ses_chiffres_et_une_adresse_en_entier() {
        let phone = filter("+33 6 12 34 56 78", false).unwrap();
        assert!(phone.contains("(mobile=*6*1*2*3*4*5*6*7*8)"), "{phone}");
        assert!(
            !phone.contains("facsimile") && !phone.contains("(sn="),
            "{phone}"
        );
        assert!(filter("4512", false)
            .unwrap()
            .contains("(sAMAccountName=*4512*)"));
        let mail = filter("c.martin@exemple.test", false).unwrap();
        assert_eq!(
            mail,
            "(|(mail=c.martin@exemple.test)(userPrincipalName=c.martin@exemple.test))"
        );
        let login = filter("c.martin", false).unwrap();
        assert!(login.contains("(sAMAccountName=*c.martin*)") && login.contains("(sn=martin*)"));
    }
}
