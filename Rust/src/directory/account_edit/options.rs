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

fn lookup(key: &str) -> Result<&'static OptionFlag> {
    OPTIONS
        .iter()
        .find(|f| f.correction.is_some_and(|(k, _, _)| k == key))
        .ok_or_else(|| INVALID.into())
}
pub(super) fn describe(key: &str) -> Result<(&'static str, &'static str)> {
    let (_, label, warning) = lookup(key)?.correction.ok_or(INVALID)?;
    Ok((label, warning))
}
pub(super) fn after(key: &str, flags: u32) -> Result<String> {
    let option = lookup(key)?;
    if !option.available(flags) {
        return Err(
            "Option déjà appliquée ou état du compte incompatible. Relisez la fiche.".into(),
        );
    }
    Ok((flags ^ option.mask).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_named_protective_change_is_possible() {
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
}
