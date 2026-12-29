//! Motifs des codes de site, appliqués au libellé entier, sans expression régulière.
use std::ops::RangeInclusive;
use std::str::Chars;

const LIMIT: usize = 200;
const INVALID: &str = "Motif de site invalide. Vérifiez la longueur, les crochets et les plages.";

#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    parts: Vec<Part>,
    specificity: usize,
    wildcard: bool,
}

#[derive(Clone, Debug)]
enum Part {
    Star,
    Any,
    Literal(char),
    Class(Vec<RangeInclusive<char>>),
}

// Une transformation de casse ne doit pas remplacer une lettre par plusieurs
// caractères, ni confondre un caractère accentué avec sa version sans accent.
fn lower(c: char) -> char {
    let mut mapped = c.to_lowercase();
    let first = mapped.next().unwrap();
    if mapped.next().is_none() {
        first
    } else {
        c
    }
}

impl Part {
    fn class(chars: &mut Chars<'_>) -> Result<Self, String> {
        let mut members = Vec::new();
        loop {
            let c = chars.next().ok_or(INVALID)?;
            // Un crochet fermant en première position est littéral.
            if c == ']' && !members.is_empty() {
                break;
            }
            members.push(if c == '`' {
                (chars.next().ok_or(INVALID)?, true)
            } else {
                (c, false)
            });
        }
        let mut ranges = Vec::new();
        let mut rest = members.as_slice();
        while let Some(&(start, _)) = rest.first() {
            let end = if let [_, ('-', false), (end, _), ..] = rest {
                rest = &rest[3..];
                *end
            } else {
                rest = &rest[1..];
                start
            };
            if start > end {
                return Err(INVALID.into());
            }
            ranges.push(start..=end);
        }
        Ok(Self::Class(ranges))
    }

    fn accepts(&self, c: char) -> bool {
        match self {
            Self::Any => true,
            Self::Literal(expected) => *expected == lower(c),
            Self::Class(ranges) => {
                let mut upper = c.to_uppercase();
                let first = upper.next().unwrap();
                let upper = if upper.next().is_none() { first } else { c };
                let folded = lower(c);
                ranges
                    .iter()
                    .any(|r| r.contains(&c) || r.contains(&folded) || r.contains(&upper))
            }
            Self::Star => unreachable!(),
        }
    }
}

impl Pattern {
    pub(crate) fn new(pattern: &str) -> Result<Self, String> {
        if pattern.is_empty()
            || pattern.encode_utf16().count() > LIMIT
            || pattern.chars().any(char::is_control)
        {
            return Err(INVALID.into());
        }
        let mut parts = Vec::new();
        let mut chars = pattern.chars();
        while let Some(c) = chars.next() {
            parts.push(match c {
                '*' => Part::Star,
                '?' => Part::Any,
                '[' => Part::class(&mut chars)?,
                '`' => Part::Literal(lower(chars.next().unwrap_or(c))),
                _ => Part::Literal(lower(c)),
            });
        }
        // Le classement d'origine compte les caractères du motif écrit,
        // y compris crochets et échappements, sauf les étoiles et les '?'.
        Ok(Self {
            parts,
            specificity: pattern
                .encode_utf16()
                .filter(|&c| c != b'*' as u16 && c != b'?' as u16)
                .count(),
            wildcard: pattern.contains(['*', '?', '[', '`']),
        })
    }

    pub(crate) fn specificity(&self) -> usize {
        self.specificity
    }

    pub(crate) fn is_wildcard(&self) -> bool {
        self.wildcard
    }

    pub(crate) fn matches(&self, alias: &str) -> bool {
        // Seule la dernière étoile peut encore avoir besoin de s'étendre.
        // Chaque reprise avance son point de départ d'un caractère. Aucun
        // tableau à allouer par libellé et au plus n × m comparaisons.
        let mut parts = self.parts.as_slice();
        let mut chars = alias.chars();
        let mut retry = None;
        loop {
            if let Some((part, tail)) = parts.split_first() {
                if matches!(part, Part::Star) {
                    if tail.is_empty() {
                        return true;
                    }
                    retry = Some((tail, chars.clone()));
                    parts = tail;
                    continue;
                }
                if chars.next().is_some_and(|c| part.accepts(c)) {
                    parts = tail;
                    continue;
                }
            } else if chars.as_str().is_empty() {
                return true;
            }
            let Some((tail, start)) = &mut retry else {
                return false;
            };
            if start.next().is_none() {
                return false;
            }
            chars = start.clone();
            parts = tail;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casse_unicode_et_chaine_entiere() {
        let literal = Pattern::new("Îlot").unwrap();
        assert!(!literal.is_wildcard());
        assert_eq!(literal.specificity(), 4);
        assert!(literal.matches("îLOT"));
        assert!(!literal.matches("Ilot"));
        assert!(!literal.matches("Îlot Est"));
        assert!(!literal.matches("Est Îlot"));
        assert!(Pattern::new("?cole [À-Ë]té").unwrap().matches("École été"));
        assert!(!Pattern::new("[A-Z]").unwrap().matches("É"));
        assert!(!Pattern::new("[S]").unwrap().matches("ß"));
    }

    #[test]
    fn ensembles_plages_et_echappements() {
        for (raw, alias, expected) in [
            ("[A-D]ile??", "bILEçà", true),
            ("[A-D]ile??", "Eileab", false),
            ("[-B]", "-", true),
            ("[B-]", "-", true),
            ("[]B]", "]", true),
            ("[A`-Z]", "B", false),
            ("[A`-Z]", "-", true),
            ("[^B]", "C", false),
            ("[^B]", "^", true),
            ("`[B`]", "[B]", true),
            ("A`*", "A*", true),
            ("A`?", "AB", false),
            ("A`", "A`", true),
            ("(A|B)", "A", false),
            ("A.B", "ACB", false),
        ] {
            assert_eq!(Pattern::new(raw).unwrap().matches(alias), expected, "{raw}");
        }
        for invalid in ["", "[", "[]", "[AB", "[Z-A]", "[a-`]", "a\nb"] {
            assert!(Pattern::new(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn priorite_et_longueur_bornee() {
        for (raw, score) in [("*", 0), ("Ab*?", 2), ("[A-B]b*", 6), ("A`*", 2)] {
            let pattern = Pattern::new(raw).unwrap();
            assert!(pattern.is_wildcard());
            assert_eq!(pattern.specificity(), score);
        }
        assert!(Pattern::new("**").unwrap().matches(""));
        assert!(Pattern::new("A**B*C*").unwrap().matches("AblancBC"));
        assert!(!Pattern::new("A*B").unwrap().matches("AC"));
        assert!(Pattern::new(&"É".repeat(LIMIT))
            .unwrap()
            .matches(&"é".repeat(LIMIT)));
        assert!(Pattern::new(&"*".repeat(LIMIT + 1)).is_err());
        let many = Pattern::new(&"*X".repeat(LIMIT / 2)).unwrap();
        assert!(!many.matches(&"X".repeat(LIMIT / 2 - 1)));
    }
}
