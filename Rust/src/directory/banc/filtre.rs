//! Filtres LDAP du serveur fictif, RFC 4515. Une construction inconnue est
//! une erreur visible, jamais une réponse vide.
use super::annuaire::Syntaxe;

pub(super) enum Filtre {
    Et(Vec<Filtre>),
    Ou(Vec<Filtre>),
    Non(Box<Filtre>),
    Present(String),
    Egal(String, Vec<u8>),
    Contient(String, Vec<u8>, Vec<Vec<u8>>, Vec<u8>),
    AuMoins(String, Vec<u8>),
    AuPlus(String, Vec<u8>),
    /// LDAP_MATCHING_RULE_IN_CHAIN, parcours des liens de proche en proche.
    Chaine(String, Vec<u8>),
    /// LDAP_MATCHING_RULE_BIT_AND puis BIT_OR.
    Bits(String, u32, bool),
}

fn octets(raw: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let src = raw.as_bytes();
    let mut i = 0;
    while i < src.len() {
        if src[i] == b'\\' {
            out.push(u8::from_str_radix(raw.get(i + 1..i + 3)?, 16).ok()?);
            i += 3;
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    Some(out)
}

pub(super) fn lire(text: &str) -> Option<Filtre> {
    let (filtre, reste) = groupe(text)?;
    reste.is_empty().then_some(filtre)
}
fn groupe(text: &str) -> Option<(Filtre, &str)> {
    let inner = text.strip_prefix('(')?;
    match inner.as_bytes().first()? {
        op @ (b'&' | b'|') => {
            let mut reste = &inner[1..];
            let mut parts = Vec::new();
            while reste.starts_with('(') {
                let (part, next) = groupe(reste)?;
                parts.push(part);
                reste = next;
            }
            let reste = reste.strip_prefix(')')?;
            if parts.is_empty() {
                return None;
            }
            let filtre = if *op == b'&' {
                Filtre::Et(parts)
            } else {
                Filtre::Ou(parts)
            };
            Some((filtre, reste))
        }
        b'!' => {
            let (part, reste) = groupe(&inner[1..])?;
            Some((Filtre::Non(Box::new(part)), reste.strip_prefix(')')?))
        }
        _ => {
            let end = inner.find(')')?;
            Some((condition(&inner[..end])?, &inner[end + 1..]))
        }
    }
}
fn condition(text: &str) -> Option<Filtre> {
    let (gauche, valeur) = text.split_once('=')?;
    if valeur.contains('(') || gauche.is_empty() {
        return None;
    }
    if let Some((nom, regle)) = gauche.split_once(':') {
        return match regle {
            "1.2.840.113556.1.4.1941:" => Some(Filtre::Chaine(nom.into(), octets(valeur)?)),
            "1.2.840.113556.1.4.803:" => Some(Filtre::Bits(nom.into(), valeur.parse().ok()?, true)),
            "1.2.840.113556.1.4.804:" => Some(Filtre::Bits(nom.into(), valeur.parse().ok()?, false)),
            _ => None,
        };
    }
    if let Some(nom) = gauche.strip_suffix('>') {
        return Some(Filtre::AuMoins(nom.into(), octets(valeur)?));
    }
    if let Some(nom) = gauche.strip_suffix('<') {
        return Some(Filtre::AuPlus(nom.into(), octets(valeur)?));
    }
    if !gauche
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return None;
    }
    if valeur == "*" {
        return Some(Filtre::Present(gauche.into()));
    }
    if valeur.contains('*') {
        let mut parts = valeur.split('*').map(octets).collect::<Option<Vec<_>>>()?;
        let fin = parts.pop()?;
        let debut = parts.remove(0);
        return Some(Filtre::Contient(gauche.into(), debut, parts, fin));
    }
    Some(Filtre::Egal(gauche.into(), octets(valeur)?))
}

/// Ce que le serveur met à disposition pour une fiche et un demandeur. Une
/// valeur que le demandeur ne peut pas lire est traitée comme inexistante.
pub(super) trait Lecture {
    fn valeurs(&self, nom: &str) -> Option<Vec<Vec<u8>>>;
    fn syntaxe(&self, nom: &str) -> Syntaxe;
    fn categorie(&self, nom: &str) -> Option<String>;
    fn chaine(&self, nom: &str, dn: &str) -> bool;
}

fn normal(syntaxe: Syntaxe, raw: &[u8]) -> Vec<u8> {
    match syntaxe {
        Syntaxe::Octets => raw.to_vec(),
        Syntaxe::Nom | Syntaxe::Lien => super::annuaire::cle(&String::from_utf8_lossy(raw))
            .unwrap_or_default()
            .into_bytes(),
        _ => String::from_utf8_lossy(raw).to_lowercase().into_bytes(),
    }
}
fn nombre(raw: &[u8]) -> Option<i64> {
    std::str::from_utf8(raw).ok()?.trim().parse().ok()
}

impl Filtre {
    pub(super) fn vrai(&self, f: &dyn Lecture) -> bool {
        let any = |nom: &str, test: &dyn Fn(&[u8]) -> bool| {
            f.valeurs(nom)
                .is_some_and(|rows| rows.iter().any(|v| test(v)))
        };
        match self {
            Self::Et(parts) => parts.iter().all(|p| p.vrai(f)),
            Self::Ou(parts) => parts.iter().any(|p| p.vrai(f)),
            Self::Non(part) => !part.vrai(f),
            Self::Present(nom) => f.valeurs(nom).is_some_and(|v| !v.is_empty()),
            Self::Egal(nom, voulu) => {
                let syntaxe = f.syntaxe(nom);
                let resolue = nom
                    .eq_ignore_ascii_case("objectCategory")
                    .then(|| f.categorie(&String::from_utf8_lossy(voulu)))
                    .flatten();
                let voulu = normal(syntaxe, resolue.as_ref().map_or(voulu, |s| s.as_bytes()));
                any(nom, &|v| match syntaxe {
                    Syntaxe::Entier => nombre(v).is_some() && nombre(v) == nombre(&voulu),
                    _ => normal(syntaxe, v) == voulu,
                })
            }
            Self::Contient(nom, debut, milieu, fin) => {
                let min = |raw: &[u8]| String::from_utf8_lossy(raw).to_lowercase();
                let (debut, fin) = (min(debut), min(fin));
                any(nom, &|v| {
                    let v = min(v);
                    let Some(mut reste) = v.strip_prefix(&debut) else {
                        return false;
                    };
                    for part in milieu {
                        let part = min(part);
                        let Some(at) = reste.find(&part) else {
                            return false;
                        };
                        reste = &reste[at + part.len()..];
                    }
                    reste.ends_with(&fin)
                })
            }
            Self::AuMoins(nom, borne) => any(nom, &|v| compare(v, borne).is_ge()),
            Self::AuPlus(nom, borne) => any(nom, &|v| compare(v, borne).is_le()),
            Self::Chaine(nom, dn) => f.chaine(nom, &String::from_utf8_lossy(dn)),
            Self::Bits(nom, masque, tous) => any(nom, &|v| {
                nombre(v).is_some_and(|n| {
                    let n = n as u32 & masque;
                    if *tous {
                        n == *masque
                    } else {
                        n != 0
                    }
                })
            }),
        }
    }
}
fn compare(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    match (nombre(a), nombre(b)) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ => a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()),
    }
}
