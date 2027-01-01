//! Consultation de l’annuaire depuis la console. L’interface choisit une
//! branche et un type. Les filtres avancés sont analysés côté natif.
use super::{active, split_dn, Result, Value};
mod filter;
pub(super) mod identifiers;
pub(super) mod lookup;
pub(crate) use filter::{validate_ldap_filter, LDAP_ATTRIBUTES};

pub(super) const CANCELLED: &str = "Consultation de l’annuaire interrompue.";
const BAD: &str = "Critères de consultation d’annuaire incorrects.";
const RANGE: &str = "Cette branche ne relève pas de l’établissement géré.";
const STALE: &str = "Objet absent, déplacé ou modifié. Relisez le contenu de l’unité.";
const MAX_DN: usize = 4096;

// Périmètre de consultation validé sur le domaine Windows actif.
fn root() -> &'static str {
    &active().scope
}
fn text(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}
pub(crate) fn rdn_valid(rdn: &str, object: bool) -> bool {
    let Some((kind, value)) = rdn.split_once('=') else {
        return false;
    };
    if (!kind.eq_ignore_ascii_case("CN") && (object || !kind.eq_ignore_ascii_case("OU")))
        || value.trim().is_empty()
    {
        return false;
    }
    // Les DN sont rendus par AD. Les virgules et autres caractères de
    // structure ne sont acceptés que protégés selon la syntaxe des DN.
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(' ' | ',' | '+' | ';' | '"' | '\\' | '<' | '>' | '=' | '#' | '/') => (),
                Some(first) if first.is_ascii_hexdigit() => {
                    let Some(last) = chars.next() else {
                        return false;
                    };
                    if !last.is_ascii_hexdigit() || (first == '0' && last == '0') {
                        return false;
                    }
                }
                _ => return false,
            },
            ',' | '+' | ';' | '"' | '<' | '>' => return false,
            _ => (),
        }
    }
    true
}
pub(super) fn in_scope(dn: &str, object: bool) -> bool {
    if !text(dn, MAX_DN) {
        return false;
    }
    let mut cursor = dn;
    for depth in 0..=96 {
        if cursor.eq_ignore_ascii_case(root()) {
            return depth > 0 || !object;
        }
        let Some((rdn, parent)) = split_dn(cursor) else {
            return false;
        };
        if !rdn_valid(rdn, depth == 0 && object) {
            return false;
        }
        cursor = parent;
    }
    false
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Kind {
    Branch,
    All,
    User,
    Computer,
    Group,
}
impl Kind {
    fn parse(s: &str, detail: bool) -> Result<Self> {
        match s {
            "user" => Ok(Self::User),
            "computer" => Ok(Self::Computer),
            "group" => Ok(Self::Group),
            "all" if !detail => Ok(Self::All),
            _ => Err(BAD.into()),
        }
    }
    pub(super) fn filter(self) -> &'static str {
        match self {
            Self::Branch => "(|(objectCategory=organizationalUnit)(objectCategory=container))",
            Self::User => "(&(objectCategory=person)(objectClass=user))",
            Self::Computer => "(objectCategory=computer)",
            Self::Group => "(objectCategory=group)",
            Self::All => "(|(&(objectCategory=person)(objectClass=user))(objectCategory=computer)(objectCategory=group))",
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Direction {
    Groups,
    Members,
    Primary,
}

/// Lien lu à l’envers, depuis la fiche qui en est la cible.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Related {
    /// Comptes dont le responsable est cette personne.
    Team,
    /// Objets confiés à ce groupe et unités dont les droits le nomment.
    Uses,
}
/// Unités dont la liste de contrôle est relue pour un groupe.
pub(crate) const UNITS: usize = 40;

// Inverse de la projection guid(). Les trois premiers champs de l’objectGUID
// sont en petit-boutiste dans AD. Valider chaque octet avant toute indexation.
pub(super) fn object_guid(value: &str) -> Result<[u8; 16]> {
    if value.len() != 36
        || !value.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        return Err(STALE.into());
    }
    let mut bytes = [0; 16];
    let offsets = [6, 4, 2, 0, 11, 9, 16, 14, 19, 21, 24, 26, 28, 30, 32, 34];
    for (out, start) in bytes.iter_mut().zip(offsets) {
        *out = u8::from_str_radix(&value[start..start + 2], 16).map_err(|_| STALE)?;
    }
    if bytes == [0; 16] {
        return Err(STALE.into());
    }
    Ok(bytes)
}

/// Valeur de filtre sans joker ni parenthèse active.
pub(crate) fn literal(value: &str) -> String {
    let mut term = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '*' => term.push_str(r"\2a"),
            '(' => term.push_str(r"\28"),
            ')' => term.push_str(r"\29"),
            '\\' => term.push_str(r"\5c"),
            _ => term.push(c),
        }
    }
    term
}

#[derive(Debug)]
pub(super) struct Request {
    pub(super) base: String,
    pub(super) kind: Kind,
    pub(super) recursive: bool,
    // id est réservé aux fiches relues sur un DN précis, y compris pour
    // le dépannage. identity sert exclusivement à retrouver un objet.
    pub(super) id: Option<String>,
    identity: Option<[u8; 16]>,
    pub(super) nested: Option<Direction>,
    pub(super) explain: Option<(String, String)>,
    /// Un des deux comptes d’une comparaison.
    pub(super) compare: bool,
    pub(super) related: Option<Related>,
    /// Branche où un lien se lit à l’envers. `base` reste le chemin de la fiche.
    pub(super) branch: String,
    pub(super) units: Vec<(String, String)>,
    ldap: Option<String>,
    exact_dn: Option<String>,
    query: String,
    prefix: bool,
    /// Comptes d’une branche avec ce qui sert à les revoir.
    pub(super) review: bool,
    /// Réglage du contrôleur, jamais un champ accepté depuis la page.
    pub(super) copy_manager: bool,
    /// Recherche d’un compte ou d’un groupe d’après un nom, un identifiant ou un numéro.
    pub(super) lookup: bool,
}
impl Request {
    pub(super) fn parse(v: &Value) -> Result<Self> {
        let o = v.as_object().ok_or(BAD)?;
        let string = |key| -> Result<&str> {
            match o.get(key) {
                None => Ok(""),
                Some(value) => value.as_str().ok_or_else(|| BAD.into()),
            }
        };
        let boolean = |key| -> Result<bool> {
            match o.get(key) {
                None => Ok(false),
                Some(value) => value.as_bool().ok_or_else(|| BAD.into()),
            }
        };
        // Le pont WAPTEXT renseigne parfois la cible du bandeau sur chaque
        // message. Elle n’est jamais utilisée pour fixer le périmètre LDAP.
        let target = string("target")?;
        if string("action")? != "DirectoryBrowse" || (!target.is_empty() && !text(target, 512)) {
            return Err(BAD.into());
        }
        let op = string("op")?;
        let allowed: &[&str] = match op {
            "tree" => &["base"],
            "list" if o.contains_key("ldap") => &["base", "kind", "recursive", "ldap"],
            "list" => &["base", "kind", "query", "prefix", "recursive"],
            "identity" if o.len() == 4 => &["kind", "id"],
            "detail" => &["dn", "kind", "id"],
            "nestedGroups" => &["dn", "kind", "id", "key", "explain", "compare"],
            "lookup" => &["kind", "query", "near"],
            "related" => &["dn", "kind", "id", "key", "base", "units"],
            "review" => &["base"],
            _ => return Err(BAD.into()),
        };
        if o.keys().any(|k| {
            !matches!(k.as_str(), "action" | "op" | "target") && !allowed.contains(&k.as_str())
        }) {
            return Err(BAD.into());
        }
        let detail = matches!(op, "detail" | "nestedGroups" | "related");
        let lookup = op == "lookup";
        let ldap = if lookup {
            Some(lookup::filter(string("query")?, boolean("near")?)?)
        } else if o.contains_key("ldap") {
            // Pas de valeur implicite pour le périmètre d’un filtre avancé.
            if o.contains_key("target") || !o.contains_key("base") || !o.contains_key("recursive") {
                return Err(BAD.into());
            }
            Some(validate_ldap_filter(string("ldap")?)?)
        } else {
            None
        };
        let base = match string(if detail { "dn" } else { "base" })? {
            "" if !detail => root(),
            dn if in_scope(dn, detail) => dn,
            _ => return Err(RANGE.into()),
        };
        let (id, identity) = if detail || op == "identity" {
            let id = string("id")?;
            let bytes = object_guid(id)?;
            if detail {
                (Some(id.to_ascii_lowercase()), None)
            } else {
                (None, Some(bytes))
            }
        } else {
            (None, None)
        };
        let review = op == "review";
        let kind = if op == "tree" {
            Kind::Branch
        } else if review {
            Kind::User
        } else {
            Kind::parse(string("kind")?, detail || lookup || identity.is_some())?
        };
        if lookup && kind == Kind::Computer {
            return Err(BAD.into());
        }
        let nested = if op == "nestedGroups" {
            Some(match string("key")? {
                "groups" => Direction::Groups,
                "members" if kind == Kind::Group => Direction::Members,
                "primary" if kind == Kind::Group => Direction::Primary,
                _ => return Err(BAD.into()),
            })
        } else {
            None
        };
        let related = if op == "related" {
            Some(match (string("key")?, kind) {
                ("team", Kind::User) => Related::Team,
                ("uses", Kind::Group) => Related::Uses,
                _ => return Err(BAD.into()),
            })
        } else {
            None
        };
        let branch = match string("base")? {
            dn if related.is_none() || dn.is_empty() => root(),
            dn if in_scope(dn, false) => dn,
            _ => return Err(RANGE.into()),
        };
        let units = match o.get("units") {
            None => Vec::new(),
            Some(list) if related == Some(Related::Uses) => list
                .as_array()
                .filter(|rows| rows.len() <= UNITS)
                .ok_or(BAD)?
                .iter()
                .map(|unit| {
                    let (dn, id) = (unit["dn"].as_str(), unit["id"].as_str());
                    let (dn, id) = dn.zip(id).ok_or(BAD)?;
                    object_guid(id)?;
                    if unit.as_object().map(|v| v.len()) != Some(2) || !in_scope(dn, false) {
                        return Err(BAD.into());
                    }
                    Ok((dn.to_owned(), id.to_ascii_lowercase()))
                })
                .collect::<Result<_>>()?,
            Some(_) => return Err(BAD.into()),
        };
        let explain = match o.get("explain") {
            Some(target) => {
                let dn = target["dn"].as_str().ok_or(BAD)?;
                let group = target["id"].as_str().ok_or(BAD)?;
                object_guid(group)?;
                if target.as_object().map(|v| v.len()) != Some(2)
                    || nested != Some(Direction::Groups)
                    || !matches!(kind, Kind::User | Kind::Computer)
                    || !in_scope(dn, true)
                    || dn.eq_ignore_ascii_case(base)
                    || id.as_deref().is_none_or(|v| v.eq_ignore_ascii_case(group))
                {
                    return Err(BAD.into());
                }
                Some((dn.to_owned(), group.to_ascii_lowercase()))
            }
            None => None,
        };
        let compare = boolean("compare")?;
        if compare
            && (nested != Some(Direction::Groups)
                || explain.is_some()
                || !matches!(kind, Kind::User | Kind::Computer))
        {
            return Err(BAD.into());
        }
        // La saisie d’une recherche de personne est déjà dans son filtre.
        let raw = if lookup { "" } else { string("query")? };
        let query = raw.trim();
        let prefix = boolean("prefix")?;
        let recursive = identity.is_some() || lookup || review || boolean("recursive")?;
        let exact_dn = identifiers::exact_dn(raw, base, prefix, recursive)?;
        if exact_dn.is_none()
            && !raw.is_empty()
            && (!text(raw, 512) || query.is_empty() || query.chars().count() > 128)
        {
            return Err(
                "Indiquez un nom, un identifiant ou un début de nom de 128 caractères au maximum."
                    .into(),
            );
        }
        let ldap = ldap.or(identifiers::lookup(query, prefix)?);
        if prefix && !query.is_empty() && query.chars().count() < 2 {
            return Err("Précisez au moins deux caractères du début du nom.".into());
        }
        Ok(Self {
            base: base.to_owned(),
            kind,
            recursive,
            id,
            identity,
            nested,
            explain,
            compare,
            related,
            branch: branch.to_owned(),
            units,
            ldap,
            exact_dn: exact_dn.map(str::to_owned),
            query: query.to_owned(),
            prefix,
            lookup,
            review,
            copy_manager: false,
        })
    }

    pub(super) fn filter(&self) -> String {
        let category = self.kind.filter();
        if let Some(guid) = self.identity {
            let escaped = identifiers::escaped(&guid);
            return format!("(&{category}(objectGUID={escaped}))");
        }
        if let Some(dn) = &self.exact_dn {
            // Le DN reste une valeur d’égalité. La base et le type de
            // recherche proviennent toujours de la branche active.
            let escaped = identifiers::escaped(dn.as_bytes());
            return format!("(&{category}(distinguishedName={escaped}))");
        }
        if let Some(ldap) = &self.ldap {
            // Le type imposé par la vue englobe toujours le filtre de lecture.
            return format!("(&{category}{ldap})");
        }
        if self.query.is_empty() {
            return category.into();
        }
        // L’utilisateur ne fournit que des valeurs littérales. Seule la
        // case « commence par » peut introduire un joker dans l’expression.
        let mut term = literal(&self.query);
        if self.prefix {
            term.push('*');
        }
        format!("(&{category}(|(name={term})(sAMAccountName={term})(displayName={term})(dNSHostName={term})(userPrincipalName={term})))")
    }
}

#[cfg(any(test, windows))]
pub(super) use result::*;
#[cfg(any(test, windows))]
pub(super) mod nested;
#[cfg(any(test, windows))]
pub(super) mod primary;
#[cfg(any(test, windows))]
pub(super) mod related;
#[cfg(any(test, windows))]
mod result;

#[cfg(test)]
mod tests;
