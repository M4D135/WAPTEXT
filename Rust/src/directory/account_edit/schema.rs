//! Qualification des seuls champs techniques du catalogue. Le schéma peut
//! réduire leur domaine de valeurs, jamais autoriser un nouveau champ.
use super::{safe, technical, Result};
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

pub(in crate::directory) struct Bounds {
    lower: usize,
    upper: usize,
}

fn number(text: &str, default: u32) -> Result<u32> {
    if text.is_empty() {
        return Ok(default);
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(INVALID.into());
    }
    text.parse::<u32>().map_err(|_| INVALID.into())
}

impl Bounds {
    pub(in crate::directory) fn read(
        base: &str,
        key: &str,
        get: impl Fn(&str) -> Result<String>,
    ) -> Result<Self> {
        let (_, limit) = technical(key).ok_or(INVALID)?;
        let dn = get("distinguishedName")?;
        let (rdn, parent) = split_dn(&dn).ok_or(INVALID)?;
        let off = |raw: &str| raw.is_empty() || raw.eq_ignore_ascii_case("FALSE");
        if !parent.eq_ignore_ascii_case(base)
            || !safe(&dn, 4096)
            || !browse::rdn_valid(rdn, true)
            || !get("lDAPDisplayName")?.eq_ignore_ascii_case(key)
            || get("attributeSyntax")? != "2.5.5.12"
            || get("oMSyntax")? != "64"
            || !get("isSingleValued")?.eq_ignore_ascii_case("TRUE")
            || !off(&get("isDefunct")?)
            || !off(&get("systemOnly")?)
            || number(&get("systemFlags")?, 0)? & 4 != 0
            || number(&get("linkID")?, 0)? != 0
            || number(&get("searchFlags")?, 0)? & (0x80 | 0x200) != 0
        {
            return Err(INVALID.into());
        }
        let lower = number(&get("rangeLower")?, 0)? as usize;
        let upper = limit.min(number(&get("rangeUpper")?, limit as u32)? as usize);
        if upper == 0 || lower > upper {
            return Err(INVALID.into());
        }
        Ok(Self { lower, upper })
    }

    pub(in crate::directory) fn check(&self, value: &str) -> Result<()> {
        // Une chaîne vide désigne l’absence de valeur, jamais un ajout vide.
        if !value.is_empty()
            && (!safe(value, self.upper)
                || value != value.trim()
                || value.encode_utf16().count() < self.lower)
        {
            return Err(format!(
                "Valeur incompatible avec le schéma local. Texte sur une ligne, de {} à {} unités UTF-16.",
                self.lower.max(1), self.upper
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "CN=Schema,CN=Configuration,DC=demo,DC=invalid";
    const CONFIG: &str = "CN=Configuration,DC=demo,DC=invalid";
    const DOMAIN: &str = "DC=agence,DC=demo,DC=invalid";
    const FOREST: &str = "DC=demo,DC=invalid";

    fn read(key: &str, changes: &[(&str, &str)]) -> Result<Bounds> {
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
    fn reject_unknown_ambiguous_sensitive_or_non_text_schema() {
        for forbidden in [
            "employeeId",
            "extensionAttribute16",
            "userPrincipalName",
            "info;binary",
        ] {
            assert!(Bounds::read(BASE, forbidden, |_| panic!("lecture imprévue")).is_err());
        }
        assert!(Bounds::read(BASE, "info", |_| Err("lecture refusée".into())).is_err());
        for bad in [
            ("distinguishedName", "CN=Exemple,DC=demo,DC=invalid"),
            ("lDAPDisplayName", "employeeType"),
            ("attributeSyntax", "2.5.5.10"),
            ("oMSyntax", "4"),
            ("isSingleValued", "FALSE"),
            ("isSingleValued", ""),
            ("isDefunct", "TRUE"),
            ("systemOnly", "TRUE"),
            ("systemOnly", "inconnu"),
            ("systemFlags", "20"),
            ("systemFlags", "x"),
            ("linkID", "2"),
            ("linkID", "3"),
            ("searchFlags", "129"),
            ("searchFlags", "512"),
            ("rangeLower", "-1"),
            ("rangeUpper", "0"),
            ("rangeUpper", "x"),
            ("rangeUpper", "4294967296"),
        ] {
            assert!(read("info", &[bad]).is_err(), "{bad:?}");
        }
        assert!(read("info", &[("rangeLower", "3"), ("rangeUpper", "2")]).is_err());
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
