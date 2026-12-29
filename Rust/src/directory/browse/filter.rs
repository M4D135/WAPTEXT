//! Sous-ensemble de filtres d’inventaire en lecture seule (RFC 4515 §3).
//! Reconstruire l’expression, sans insérer le texte brut dans une requête.
//! La base, la portée, le type et les attributs retournés restent natifs.
use super::Result;

pub(crate) const LDAP_ATTRIBUTES: &[&str] = &[
    "name",
    "cn",
    "displayName",
    "sAMAccountName",
    "userPrincipalName",
    "dNSHostName",
    "operatingSystem",
    "department",
    "physicalDeliveryOfficeName",
    "objectCategory",
    "objectClass",
];

const MAX_BYTES: usize = 1024;
const LENGTH: &str = "Le filtre LDAP doit tenir en 1 024 octets après échappement.";
const SYNTAX: &str = "Vérifiez les parenthèses et les opérateurs du filtre LDAP.";
const STRUCTURE: &str = "Limitez le filtre LDAP à 6 niveaux, 16 conditions et 32 expressions.";
const ATTRIBUTE: &str =
    "Attribut LDAP non autorisé. Consultez la liste des attributs d’inventaire.";
const OPERATOR: &str = "Seuls =, les jokers * et les opérateurs logiques &, | et ! sont admis.";
const VALUE: &str = "Renseignez une valeur LDAP de 1 à 128 caractères, sans caractère de contrôle.";
const ESCAPE: &str = r"Échappement LDAP incorrect. Utilisez deux chiffres hexadécimaux, par exemple \2a pour une étoile littérale.";
const WILDCARDS: &str = "Limitez les jokers à 3 par condition et 12 au total, avec 4 recherches à joker initial au maximum.";
const PATTERN: &str = "Utilisez une seule étoile pour la présence ou au moins deux caractères de texte pour une recherche partielle.";

pub(crate) fn validate_ldap_filter(raw: &str) -> Result<String> {
    if raw.len() > MAX_BYTES {
        return Err(LENGTH.into());
    }
    let mut parser = Parser {
        rest: raw,
        nodes: 0,
        terms: 0,
        stars: 0,
        leading: 0,
    };
    parser.whitespace();
    if parser.rest.is_empty() {
        return Err("Indiquez un filtre LDAP ou choisissez un exemple.".into());
    }
    let normalized = parser.expression(1)?;
    parser.whitespace();
    if !parser.rest.is_empty() {
        return Err("Saisissez un seul filtre LDAP. Combinez les conditions avec & ou |.".into());
    }
    if normalized.len() > MAX_BYTES {
        return Err(LENGTH.into());
    }
    Ok(normalized)
}

struct Parser<'a> {
    rest: &'a str,
    nodes: usize,
    terms: usize,
    stars: usize,
    leading: usize,
}

impl Parser<'_> {
    fn whitespace(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\n', '\r', '\t']);
    }

    fn expression(&mut self, depth: usize) -> Result<String> {
        self.nodes += 1;
        if depth > 6 || self.nodes > 32 {
            return Err(STRUCTURE.into());
        }
        self.rest = self.rest.strip_prefix('(').ok_or(SYNTAX)?;
        self.whitespace();
        let body = if let Some(op @ ('&' | '|' | '!')) = self.rest.chars().next() {
            self.rest = &self.rest[1..];
            self.whitespace();
            let mut group = op.to_string();
            // Un groupe vide et une négation à plusieurs opérandes sont invalides.
            group.push_str(&self.expression(depth + 1)?);
            self.whitespace();
            while op != '!' && self.rest.starts_with('(') {
                group.push_str(&self.expression(depth + 1)?);
                self.whitespace();
            }
            group
        } else {
            self.terms += 1;
            if self.terms > 16 {
                return Err(STRUCTURE.into());
            }
            let (item, _) = self.rest.split_once(')').ok_or(SYNTAX)?;
            if item.contains('(') {
                return Err(SYNTAX.into());
            }
            self.rest = &self.rest[item.len()..];
            let (name, value) = item.split_once('=').ok_or(OPERATOR)?;
            if !name.bytes().all(|c| c.is_ascii_alphanumeric()) {
                return Err(OPERATOR.into());
            }
            let attr = LDAP_ATTRIBUTES
                .iter()
                .copied()
                .find(|a| a.eq_ignore_ascii_case(name))
                .ok_or(ATTRIBUTE)?;
            let value = self.assertion(attr, value)?;
            format!("{attr}={value}")
        };
        self.rest = self.rest.strip_prefix(')').ok_or(SYNTAX)?;
        Ok(format!("({body})"))
    }

    fn assertion(&mut self, attr: &str, value: &str) -> Result<String> {
        let stars = value.matches('*').count();
        self.stars += stars;
        if value.starts_with('*') && value != "*" {
            self.leading += 1;
        }
        if stars > 3 || self.stars > 12 || self.leading > 4 {
            return Err(WILDCARDS.into());
        }
        if value == "*" {
            return Ok("*".into());
        }
        if value.contains("**") {
            return Err(PATTERN.into());
        }
        let mut parts = value.split('*').map(decode).collect::<Result<Vec<_>>>()?;
        let text = parts.concat();
        if text.trim().is_empty() || text.chars().count() > 128 {
            return Err(VALUE.into());
        }
        if text.contains("://") {
            return Err("Indiquez un filtre d’inventaire sans URL de serveur.".into());
        }
        if stars != 0 && text.chars().filter(|c| !c.is_whitespace()).count() < 2 {
            return Err(PATTERN.into());
        }
        if matches!(attr, "objectCategory" | "objectClass") {
            let allowed = match attr {
                "objectCategory" => &["person", "computer", "group"][..],
                _ => &["person", "computer", "user", "group"][..],
            };
            if stars != 0 || !allowed.iter().any(|s| s.eq_ignore_ascii_case(&text)) {
                return Err("Utilisez objectCategory avec person, computer ou group, ou objectClass avec user, person, computer ou group.".into());
            }
        }
        for part in &mut parts {
            let mut encoded = String::new();
            for c in part.chars() {
                match c {
                    '*' => encoded.push_str(r"\2a"),
                    '(' => encoded.push_str(r"\28"),
                    ')' => encoded.push_str(r"\29"),
                    '\\' => encoded.push_str(r"\5c"),
                    '/' => encoded.push_str(r"\2f"),
                    _ => encoded.push(c),
                }
            }
            *part = encoded;
        }
        Ok(parts.join("*"))
    }
}

// Un joker littéral est décodé après séparation des jokers actifs, puis
// protégé de nouveau. Refuser les séquences binaires et les octets nuls.
fn decode(part: &str) -> Result<String> {
    let mut data = Vec::with_capacity(part.len());
    let mut src = part.bytes();
    while let Some(c) = src.next() {
        if c == b'\\' {
            let mut digit = || {
                src.next()
                    .and_then(|b| char::from(b).to_digit(16))
                    .ok_or(ESCAPE)
            };
            data.push((digit()? * 16 + digit()?) as u8);
        } else {
            data.push(c);
        }
    }
    let text = String::from_utf8(data).map_err(|_| ESCAPE)?;
    if text.chars().any(char::is_control) {
        return Err(VALUE.into());
    }
    Ok(text)
}
