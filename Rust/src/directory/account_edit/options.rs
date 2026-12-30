//! Valeurs de userAccountControl sur une fiche utilisateur. Seules les
//! corrections ci-dessous sont autorisées. Aucun entier ne vient de la page.
//! https://learn.microsoft.com/troubleshoot/windows-server/active-directory/useraccountcontrol-manipulate-account-properties
use super::{Result, INVALID};

pub(crate) struct OptionFlag {
    pub(crate) mask: u32,
    pub(crate) title: &'static str,
    pub(crate) correction: Option<(&'static str, &'static str, &'static str)>,
}

pub(crate) const OPTIONS: &[OptionFlag] = &[
    OptionFlag { mask: 0x10000, title: "Mot de passe sans échéance", correction: None },
    OptionFlag { mask: 0x40000, title: "Carte à puce obligatoire", correction: None },
    OptionFlag { mask: 0x100000, title: "Compte sensible, non délégable", correction: Some((
        "sensitive", "Interdire la délégation du compte", "Les applications qui délèguent l’identité de l’utilisateur peuvent perdre leurs accès.",
    )) },
    OptionFlag { mask: 0x20, title: "Mot de passe facultatif", correction: Some((
        "required", "Exiger un mot de passe", "Vérifiez que l’utilisateur dispose d’un mot de passe valide. Cette opération ne le réinitialise pas.",
    )) },
    OptionFlag { mask: 0x80, title: "Stockage réversible autorisé", correction: Some((
        "irreversible", "Retirer l’autorisation de stockage réversible", "Vérifiez la compatibilité des applications et prévoyez un changement de mot de passe séparé.",
    )) },
    OptionFlag { mask: 0x400000, title: "Préauthentification Kerberos facultative", correction: Some((
        "preauth", "Exiger la préauthentification Kerberos", "Les applications anciennes incompatibles peuvent perdre leurs accès.",
    )) },
    OptionFlag { mask: 0x200000, title: "Chiffrement DES uniquement", correction: Some((
        "modern", "Retirer la restriction à DES", "Contrôlez la compatibilité des services et la stratégie du domaine avant l’intervention.",
    )) },
    OptionFlag { mask: 0x80000, title: "Délégation non contrainte approuvée", correction: None },
    OptionFlag { mask: 0x1000000, title: "Délégation avec transition de protocole", correction: None },
];

impl OptionFlag {
    pub(crate) fn enabled(&self, flags: u32) -> bool {
        flags & self.mask != 0
    }
    // Ne jamais proposer l’inverse. Les comptes de service, de confiance
    // et les bits inconnus sont réservés au circuit spécialisé.
    pub(crate) fn available(&self, flags: u32) -> bool {
        const ALLOWED: u32 = 0x200 | 0x10000 | 0x100000 | 0x20 | 0x80 | 0x400000 | 0x200000;
        self.correction.is_some()
            && flags & !ALLOWED == 0
            && flags & 0x200 != 0
            && self.enabled(flags) != (self.mask == 0x100000)
    }
}

// Une seule écriture sur la valeur relue. Les noms doivent suivre l’ordre
// du catalogue, ce qui exclut doublons, valeurs numériques et options libres.
fn selected(keys: &str) -> Result<Vec<&'static OptionFlag>> {
    let mut remaining = OPTIONS.iter();
    keys.split(',')
        .map(|key| {
            remaining
                .find(|f| f.correction.is_some_and(|(k, _, _)| k == key))
                .ok_or_else(|| INVALID.into())
        })
        .collect()
}
pub(super) fn describe(keys: &str) -> Result<(&'static str, String)> {
    let choices = selected(keys)?;
    let mut title = "Renforcer les options du compte";
    let mut impacts = Vec::new();
    for option in &choices {
        let (_, label, warning) = option.correction.ok_or(INVALID)?;
        if choices.len() == 1 {
            title = label;
        }
        impacts.push(format!("• {label}. {warning}"));
    }
    Ok((title, impacts.join("\n")))
}
pub(crate) fn after(keys: &str, flags: u32) -> Result<String> {
    let mut next = flags;
    for option in selected(keys)? {
        if !option.available(flags) {
            return Err(
                "Option déjà appliquée ou état du compte incompatible. Relisez la fiche.".into(),
            );
        }
        next ^= option.mask;
    }
    Ok(next.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_named_protective_changes_are_possible() {
        for (key, before, expected) in [
            ("sensitive", 0x10200, 0x110200),
            ("required", 0x1102a0, 0x110280),
            ("irreversible", 0x280, 0x200),
            ("preauth", 0x500200, 0x100200),
            ("modern", 0x2002a0, 0x2a0),
        ] {
            assert_eq!(after(key, before).unwrap(), expected.to_string());
            assert!(after(key, expected).is_err());
            for mask in [2, 0x80000, 0x1000000, 0x40000, 0x8000, 0x2000, 0x8000_0000] {
                assert!(after(key, before | mask).is_err());
            }
        }
        for key in ["512", "flags", "expiry", "delegation", ""] {
            assert!(after(key, 0x200).is_err());
        }
    }

    #[test]
    fn selected_set_is_exact_and_preserves_every_unselected_bit() {
        let before = 0x6102a0;
        assert_eq!(
            after("sensitive,required,irreversible,preauth,modern", before).unwrap(),
            0x110200u32.to_string()
        );
        assert_eq!(
            after("required,modern", before).unwrap(),
            0x410280u32.to_string()
        );
        let (_, impact) = describe("required,modern").unwrap();
        assert_eq!(impact.lines().count(), 2);
        assert!(impact.contains("DES") && impact.contains("mot de passe"));
        for keys in [
            "required,required",
            "modern,required",
            "required,",
            "required,delegate",
            "512,sensitive",
            "sensitive, required",
        ] {
            assert!(describe(keys).is_err());
            assert!(after(keys, before).is_err());
        }
        assert!(after("sensitive,required", 0x200).is_err());
        assert!(after("required,modern", before | 0x40000).is_err());
    }
}
