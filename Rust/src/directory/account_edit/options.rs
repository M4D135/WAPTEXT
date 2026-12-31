//! Valeurs de userAccountControl sur une fiche utilisateur. Seules les
//! corrections ci-dessous sont autorisées. Aucun entier ne vient de la page.
//! https://learn.microsoft.com/troubleshoot/windows-server/active-directory/useraccountcontrol-manipulate-account-properties
use super::{Result, INVALID};

pub(crate) struct OptionFlag {
    pub(crate) mask: u32,
    pub(crate) title: &'static str,
    /// Clé, libellé et effet de la seule correction permise, ou raison pour
    /// laquelle l’option reste en lecture seule.
    pub(crate) correction: std::result::Result<Correction, &'static str>,
}
type Correction = (&'static str, &'static str, &'static str);

/// Situation d’une option pour les indicateurs relus.
#[derive(Debug, PartialEq)]
pub(crate) enum Standing {
    Reserved(&'static str),
    Applied,
    Blocked(String),
    Open,
}

pub(crate) const OPTIONS: &[OptionFlag] = &[
    OptionFlag { mask: 0x10000, title: "Mot de passe sans échéance", correction: Err(
        "Se règle avec « Rétablir l’expiration normale du mot de passe ». L’exemption n’est jamais créée ici.",
    ) },
    OptionFlag { mask: 0x40000, title: "Carte à puce obligatoire", correction: Err(
        "Change le mode d’ouverture de session. À traiter avec les outils de l’annuaire.",
    ) },
    OptionFlag { mask: 0x100000, title: "Compte sensible, non délégable", correction: Ok((
        "sensitive", "Interdire la délégation du compte", "Les applications qui délèguent l’identité de l’utilisateur peuvent perdre leurs accès.",
    )) },
    OptionFlag { mask: 0x20, title: "Mot de passe facultatif", correction: Ok((
        "required", "Exiger un mot de passe", "Vérifiez que l’utilisateur dispose d’un mot de passe valide. Cette opération ne le réinitialise pas.",
    )) },
    OptionFlag { mask: 0x80, title: "Stockage réversible autorisé", correction: Ok((
        "irreversible", "Retirer l’autorisation de stockage réversible", "Vérifiez la compatibilité des applications et prévoyez un changement de mot de passe séparé.",
    )) },
    OptionFlag { mask: 0x400000, title: "Préauthentification Kerberos facultative", correction: Ok((
        "preauth", "Exiger la préauthentification Kerberos", "Les applications anciennes incompatibles peuvent perdre leurs accès.",
    )) },
    OptionFlag { mask: 0x200000, title: "Chiffrement DES uniquement", correction: Ok((
        "modern", "Retirer la restriction à DES", "Contrôlez la compatibilité des services et la stratégie du domaine avant l’intervention.",
    )) },
    OptionFlag { mask: 0x80000, title: "Délégation non contrainte approuvée", correction: Err(
        "Délégation de service. À traiter par l’administration du domaine.",
    ) },
    OptionFlag { mask: 0x1000000, title: "Délégation avec transition de protocole", correction: Err(
        "Délégation de service. À traiter par l’administration du domaine.",
    ) },
];

impl OptionFlag {
    pub(crate) fn enabled(&self, flags: u32) -> bool {
        flags & self.mask != 0
    }
    /// Une option protectrice s’active, toutes les autres se retirent.
    fn protective(&self) -> bool {
        self.mask == 0x100000
    }
    // Ne jamais proposer l’inverse. Les comptes de service, de confiance
    // et les bits inconnus sont réservés au circuit spécialisé.
    pub(crate) fn standing(&self, flags: u32) -> Standing {
        const ALLOWED: u32 = 0x200 | 0x10000 | 0x100000 | 0x20 | 0x80 | 0x400000 | 0x200000;
        if let Err(reason) = self.correction {
            return Standing::Reserved(reason);
        }
        if self.enabled(flags) == self.protective() {
            return Standing::Applied;
        }
        let extra = flags & !ALLOWED;
        if extra == 0 && flags & 0x200 != 0 {
            return Standing::Open;
        }
        let named: Vec<_> = OPTIONS
            .iter()
            .filter(|other| extra & other.mask != 0)
            .map(|other| format!("« {} »", other.title))
            .collect();
        Standing::Blocked(if named.is_empty() {
            "Type de compte ou indicateur non pris en charge ici.".into()
        } else {
            format!("Incompatible avec {}.", named.join(" et "))
        })
    }
    /// Passage affiché avant toute confirmation, sans valeur numérique.
    fn passage(&self) -> (&'static str, &'static str, &'static str) {
        let (from, to) = if self.protective() {
            ("Non", "Oui")
        } else {
            ("Oui", "Non")
        };
        (self.title, from, to)
    }
    pub(crate) fn transition(&self) -> String {
        let (title, from, to) = self.passage();
        format!("{title} · {from} → {to}")
    }
}

// Une seule écriture sur la valeur relue. Les noms doivent suivre l’ordre
// du catalogue, ce qui exclut doublons, valeurs numériques et options libres.
fn selected(keys: &str) -> Result<Vec<&'static OptionFlag>> {
    let mut remaining = OPTIONS.iter();
    keys.split(',')
        .map(|key| {
            remaining
                .find(|f| f.correction.is_ok_and(|(k, _, _)| k == key))
                .ok_or_else(|| INVALID.into())
        })
        .collect()
}
pub(super) fn labels(keys: &str) -> Result<Vec<&'static str>> {
    selected(keys)?
        .iter()
        .map(|option| Ok(option.correction?.1))
        .collect()
}
pub(super) fn passages(keys: &str) -> Result<Vec<(&'static str, &'static str, &'static str)>> {
    Ok(selected(keys)?.iter().map(|option| option.passage()).collect())
}
pub(super) fn describe(keys: &str) -> Result<(&'static str, String)> {
    let choices = selected(keys)?;
    let mut title = "Renforcer les options du compte";
    let mut impacts = Vec::new();
    for option in &choices {
        let (_, label, warning) = option.correction?;
        if choices.len() == 1 {
            title = label;
        }
        impacts.push(format!("• {label}. {}. {warning}", option.transition()));
    }
    Ok((title, impacts.join("\n")))
}
pub(crate) fn after(keys: &str, flags: u32) -> Result<String> {
    let mut next = flags;
    for option in selected(keys)? {
        if option.standing(flags) != Standing::Open {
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
    fn smart_card_delegation_and_exemption_never_get_a_correction() {
        for option in OPTIONS {
            let reserved = [0x10000, 0x40000, 0x80000, 0x1000000].contains(&option.mask);
            assert_eq!(option.correction.is_err(), reserved, "{}", option.title);
            for flags in [0x200, 0x200 | option.mask] {
                let standing = option.standing(flags);
                assert_eq!(matches!(standing, Standing::Reserved(_)), reserved);
                // Une protection s’ajoute, une option affaiblie se retire.
                // Le sens inverse n’est jamais ouvert.
                let weak = option.enabled(flags) != option.protective();
                assert_eq!(standing == Standing::Open, !reserved && weak);
            }
        }
    }

    #[test]
    fn a_blocked_option_names_what_stands_in_the_way() {
        let required = OPTIONS.iter().find(|o| o.mask == 0x20).unwrap();
        let blocked = |extra: u32| match required.standing(0x220 | extra) {
            Standing::Blocked(text) => text,
            other => panic!("{extra:#x} {other:?}"),
        };
        assert_eq!(
            blocked(0x40000),
            "Incompatible avec « Carte à puce obligatoire »."
        );
        let both = blocked(0x80000 | 0x1000000);
        assert!(both.contains("non contrainte") && both.contains("transition de protocole"));
        for unknown in [2, 0x40, 0x8000, 0x4000000, 0x8000_0000] {
            assert!(blocked(unknown).starts_with("Type de compte"));
        }
        assert!(matches!(required.standing(0x20), Standing::Blocked(_)));
        // Une exemption d’expiration n’empêche aucun renforcement.
        assert_eq!(required.standing(0x10220), Standing::Open);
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
        assert!(impact.contains("Mot de passe facultatif · Oui → Non."));
        assert!(describe("sensitive").unwrap().1.contains("Non → Oui."));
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
