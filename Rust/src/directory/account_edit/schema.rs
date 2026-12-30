//! Qualification des seuls champs techniques du catalogue. Le schéma peut
//! réduire leur domaine de valeurs, jamais autoriser un nouveau champ.
use super::{refusal, safe, technical, value_issue, Result};
use crate::directory::{browse, domain::trusted_dns, split_dn};

pub(in crate::directory) const INVALID: &str =
    "Propriété absente, ambiguë ou incompatible avec le schéma de cet annuaire. Aucune modification.";

pub(in crate::directory) fn context(
    domain: &str,
    default: &str,
    forest: &str,
    configuration: &str,
    schema: &str,
) -> Result<()> {
    // Une forêt peut comporter plusieurs arbres DNS distincts. La racine de
    // forêt et les trois contextes proviennent du même RootDSE authentifié.
    if domain.is_empty()
        || !default.eq_ignore_ascii_case(domain)
        || forest.len() > 1024
        || !forest.split(',').all(|rdn| {
            rdn.split_once('=').is_some_and(|(key, value)| {
                key.eq_ignore_ascii_case("DC") && !value.contains('.') && trusted_dns(value)
            })
        })
        || !configuration.eq_ignore_ascii_case(&format!("CN=Configuration,{forest}"))
        || !schema.eq_ignore_ascii_case(&format!("CN=Schema,{configuration}"))
    {
        return Err(INVALID.into());
    }
    Ok(())
}

/// Attribut du schéma de base, hors catalogue. Sa présence dans la même
/// réponse prouve que le schéma est lisible quand un champ n’y figure pas.
pub(in crate::directory) const WITNESS: &str = "description";

/// Motif fermé. Seul son code quitte le lecteur, jamais la réponse du schéma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::directory) enum Refusal {
    Missing,
    Retired,
    Restricted,
    Computed,
    Linked,
    System,
    Multiple,
    Syntax,
    Range,
    Unclear,
}
impl Refusal {
    pub(in crate::directory) fn code(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Retired => "retired",
            Self::Restricted => "restricted",
            Self::Computed => "computed",
            Self::Linked => "linked",
            Self::System => "system",
            Self::Multiple => "multiple",
            Self::Syntax => "syntax",
            Self::Range => "range",
            Self::Unclear => "unclear",
        }
    }
}
impl From<Refusal> for String {
    fn from(cause: Refusal) -> Self {
        format!(
            "{} Aucune modification.",
            refusal(cause.code()).unwrap_or(INVALID)
        )
    }
}
type Checked<T> = std::result::Result<T, Refusal>;

/// Sans le témoin, une absence peut venir des droits sur le schéma.
pub(in crate::directory) fn conclude<T>(found: Option<Checked<T>>, witness: bool) -> Checked<T> {
    found.unwrap_or(Err(if witness {
        Refusal::Missing
    } else {
        Refusal::Unclear
    }))
}

#[derive(Debug)]
pub(in crate::directory) struct Bounds {
    lower: usize,
    upper: usize,
    declared: Option<u32>,
}

fn number(text: &str) -> Checked<Option<u32>> {
    if text.is_empty() {
        return Ok(None);
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Refusal::Unclear);
    }
    text.parse().map(Some).map_err(|_| Refusal::Unclear)
}

impl Bounds {
    pub(in crate::directory) fn read(
        base: &str,
        key: &str,
        get: impl Fn(&str) -> Result<String>,
    ) -> Checked<Self> {
        let (_, limit) = technical(key).ok_or(Refusal::Unclear)?;
        let get = |attr: &str| get(attr).map_err(|_| Refusal::Unclear);
        let flag = |attr: &str| match get(attr)?.to_ascii_uppercase().as_str() {
            "" => Ok(None),
            "TRUE" => Ok(Some(true)),
            "FALSE" => Ok(Some(false)),
            _ => Err(Refusal::Unclear),
        };
        let bits = |attr: &str| number(&get(attr)?).map(Option::unwrap_or_default);
        let dn = get("distinguishedName")?;
        let (rdn, parent) = split_dn(&dn).ok_or(Refusal::Unclear)?;
        if !parent.eq_ignore_ascii_case(base)
            || !safe(&dn, 4096)
            || !browse::rdn_valid(rdn, true)
            || !get("lDAPDisplayName")?.eq_ignore_ascii_case(key)
        {
            return Err(Refusal::Unclear);
        }
        // Du motif le plus structurel au plus local. Un champ sensible le
        // reste même si une autre règle suffirait à l’écarter.
        if flag("isDefunct")? == Some(true) {
            return Err(Refusal::Retired);
        }
        if bits("searchFlags")? & (0x80 | 0x200) != 0 {
            return Err(Refusal::Restricted);
        }
        if bits("systemFlags")? & 4 != 0 {
            return Err(Refusal::Computed);
        }
        if bits("linkID")? != 0 {
            return Err(Refusal::Linked);
        }
        if flag("systemOnly")? == Some(true) {
            return Err(Refusal::System);
        }
        match flag("isSingleValued")? {
            Some(true) => (),
            Some(false) => return Err(Refusal::Multiple),
            None => return Err(Refusal::Unclear),
        }
        if get("attributeSyntax")? != "2.5.5.12" || get("oMSyntax")? != "64" {
            return Err(Refusal::Syntax);
        }
        let lower = bits("rangeLower")? as usize;
        let declared = number(&get("rangeUpper")?)?;
        let upper = declared.map_or(limit, |n| limit.min(n as usize));
        if upper == 0 || lower > upper {
            return Err(Refusal::Range);
        }
        Ok(Self {
            lower,
            upper,
            declared,
        })
    }

    /// Bornes de saisie retenues ici, puis maximum propre au schéma.
    pub(in crate::directory) fn limits(&self) -> (usize, usize, Option<u32>) {
        (self.lower.max(1), self.upper, self.declared)
    }

    pub(in crate::directory) fn check(&self, value: &str) -> Result<()> {
        // Une chaîne vide désigne l’absence de valeur, jamais un ajout vide.
        let (min, max, _) = self.limits();
        match value_issue(value, min, max).filter(|_| !value.is_empty()) {
            None => Ok(()),
            Some(issue) => Err(format!(
                "{issue} Le schéma local attend un texte sur une ligne, de {min} à {max} unités UTF-16."
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "CN=Schema,CN=Configuration,DC=demo,DC=invalid";
    const CONFIG: &str = "CN=Configuration,DC=demo,DC=invalid";
    const DOMAIN: &str = "DC=agence,DC=demo,DC=invalid";
    const FOREST: &str = "DC=demo,DC=invalid";

    fn read(key: &str, changes: &[(&str, &str)]) -> Checked<Bounds> {
        Bounds::read(BASE, key, |attr| {
            if let Some((_, value)) = changes.iter().find(|(k, _)| attr == *k) {
                return Ok(value.to_string());
            }
            Ok(match attr {
                "distinguishedName" => format!("CN=Exemple,{BASE}"),
                "lDAPDisplayName" => key.to_owned(),
                "attributeSyntax" => "2.5.5.12".into(),
                "oMSyntax" => "64".into(),
                "isSingleValued" => "TRUE".into(),
                _ => String::new(),
            })
        })
    }

    #[test]
    fn schema_must_match_root_dse_and_selected_domain() {
        assert!(context(DOMAIN, DOMAIN, FOREST, CONFIG, BASE).is_ok());
        assert!(context(DOMAIN, FOREST, FOREST, CONFIG, BASE).is_err());
        assert!(context(DOMAIN, DOMAIN, FOREST, CONFIG, CONFIG).is_err());
        assert!(context(DOMAIN, DOMAIN, FOREST, DOMAIN, BASE).is_err());
        for bad in ["", "DC=", "DC=bad.example", "OU=test,DC=invalid", "DC=x\n"] {
            let config = format!("CN=Configuration,{bad}");
            assert!(context(DOMAIN, DOMAIN, bad, &config, &format!("CN=Schema,{config}")).is_err());
        }
    }

    #[test]
    fn each_refusal_names_its_own_cause() {
        for forbidden in [
            "employeeId",
            "extensionAttribute16",
            "userPrincipalName",
            "info;binary",
        ] {
            assert!(Bounds::read(BASE, forbidden, |_| panic!("lecture imprévue")).is_err());
        }
        assert_eq!(
            Bounds::read(BASE, "info", |_| Err("lecture refusée".into())).unwrap_err(),
            Refusal::Unclear
        );
        for (attr, value, cause) in [
            (
                "distinguishedName",
                "CN=Exemple,DC=demo,DC=invalid",
                Refusal::Unclear,
            ),
            ("lDAPDisplayName", "employeeType", Refusal::Unclear),
            ("attributeSyntax", "2.5.5.10", Refusal::Syntax),
            ("attributeSyntax", "", Refusal::Syntax),
            ("oMSyntax", "4", Refusal::Syntax),
            ("isSingleValued", "FALSE", Refusal::Multiple),
            ("isSingleValued", "", Refusal::Unclear),
            ("isDefunct", "TRUE", Refusal::Retired),
            ("systemOnly", "TRUE", Refusal::System),
            ("systemOnly", "inconnu", Refusal::Unclear),
            ("systemFlags", "20", Refusal::Computed),
            ("systemFlags", "x", Refusal::Unclear),
            ("linkID", "2", Refusal::Linked),
            ("linkID", "3", Refusal::Linked),
            ("searchFlags", "129", Refusal::Restricted),
            ("searchFlags", "512", Refusal::Restricted),
            ("rangeLower", "-1", Refusal::Unclear),
            ("rangeUpper", "0", Refusal::Range),
            ("rangeUpper", "x", Refusal::Unclear),
            ("rangeUpper", "4294967296", Refusal::Unclear),
        ] {
            assert_eq!(
                read("info", &[(attr, value)]).unwrap_err(),
                cause,
                "{attr} {value}"
            );
        }
        assert_eq!(
            read("info", &[("rangeLower", "3"), ("rangeUpper", "2")]).unwrap_err(),
            Refusal::Range
        );
        // Un champ confidentiel reste annoncé comme tel, quel que soit son type.
        assert_eq!(
            read("info", &[("searchFlags", "128"), ("oMSyntax", "4")]).unwrap_err(),
            Refusal::Restricted
        );
    }

    #[test]
    fn absence_from_the_schema_requires_a_readable_witness() {
        assert!(technical(WITNESS).is_none());
        assert_eq!(conclude::<()>(None, true), Err(Refusal::Missing));
        assert_eq!(conclude::<()>(None, false), Err(Refusal::Unclear));
        for witness in [true, false] {
            assert_eq!(conclude(Some(Ok(1)), witness), Ok(1));
            assert_eq!(
                conclude::<()>(Some(Err(Refusal::Multiple)), witness),
                Err(Refusal::Multiple)
            );
        }
    }

    #[test]
    fn every_cause_has_a_text_for_the_card_and_for_a_refused_write() {
        let causes = [
            Refusal::Missing,
            Refusal::Retired,
            Refusal::Restricted,
            Refusal::Computed,
            Refusal::Linked,
            Refusal::System,
            Refusal::Multiple,
            Refusal::Syntax,
            Refusal::Range,
            Refusal::Unclear,
        ];
        assert_eq!(causes.len(), super::super::REFUSALS.len());
        for cause in causes {
            let text = refusal(cause.code()).unwrap();
            assert!(text.ends_with('.'));
            assert_eq!(String::from(cause), format!("{text} Aucune modification."));
        }
        assert!(refusal("usable").is_none() && refusal("").is_none());
    }

    #[test]
    fn declared_maximum_is_kept_apart_from_the_input_limit() {
        let limits = |changes: &[(&str, &str)]| read("info", changes).unwrap().limits();
        assert_eq!(limits(&[]), (1, 256, None));
        assert_eq!(limits(&[("rangeUpper", "1024")]), (1, 256, Some(1024)));
        assert_eq!(
            limits(&[("rangeLower", "2"), ("rangeUpper", "16")]),
            (2, 16, Some(16))
        );
    }

    #[test]
    fn schema_never_expands_the_catalogue_and_checks_both_values_in_utf16() {
        for &(name, limit) in super::super::TECHNICAL {
            let rules = read(name, &[("rangeUpper", "4096"), ("systemFlags", "16")]).unwrap();
            assert!(rules.check(&"a".repeat(limit)).is_ok());
            assert!(rules.check(&"b".repeat(limit + 1)).is_err());
        }
        let limits = read(
            "extensionAttribute1",
            &[("rangeLower", "2"), ("rangeUpper", "3")],
        )
        .unwrap();
        for valid in ["", "ab", "a😀"] {
            assert!(limits.check(valid).is_ok());
        }
        for invalid in ["a", "ab😀", "ab ", "a\nb"] {
            assert!(limits.check(invalid).is_err());
        }
    }
}
