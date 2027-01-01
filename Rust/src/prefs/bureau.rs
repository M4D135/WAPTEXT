//! Les dispositions sont des préférences d'affichage. Aucune identité de poste,
//! commande, saisie, requête ou valeur de session ne peut être restaurée ici.
use crate::lectures::PAGES;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

const REFUS: &str = "Disposition du bureau invalide.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bureau<'a> {
    #[serde(borrow)]
    order: Vec<&'a str>,
    pins: Vec<&'a str>,
    panes: Vec<&'a str>,
    plan: &'a str,
    x: u16,
    y: u16,
    width: u16,
    tree: u16,
    row: u16,
    #[serde(rename = "quick")]
    _quick: bool,
}
impl Bureau<'_> {
    fn valide(&self) -> bool {
        let nombre = match self.plan {
            "full" => 0,
            "left" | "right" | "top" | "bottom" | "wide" => 2,
            "three" => 3,
            "four" => 4,
            _ => return false,
        };
        let uniques = |liste: &[&str]| liste.iter().collect::<BTreeSet<_>>().len() == liste.len();
        (1..=PAGES.len()).contains(&self.order.len())
            && uniques(&self.order)
            && self.order.iter().all(|id| PAGES.contains(id))
            && uniques(&self.pins)
            && self.pins.iter().all(|id| self.order.contains(id))
            && self.panes.len() == nombre
            && uniques(&self.panes)
            && self.panes.iter().all(|id| {
                self.order.contains(id)
                    && matches!(
                        *id,
                        "Postes"
                            | "Parc"
                            | "Supervision"
                            | "Depot"
                            | "Applications"
                            | "Operations"
                            | "Lots"
                            | "Accueil"
                            | "Terrain"
                            | "Annuaire"
                            | "Analyse"
                            | "Requetes"
                            | "Garanties"
                            | "Traiter"
                            | "Inventaire"
                    )
            })
            && (180..=820).contains(&self.x)
            && (180..=820).contains(&self.y)
            && (160..=440).contains(&self.width)
            && matches!(self.tree, 0 | 84..=700)
            && matches!(self.row, 0 | 24..=56)
    }
}
pub(super) fn check(v: &Value) -> Result<(), String> {
    let places = v.as_array().filter(|a| a.len() == 3).ok_or(REFUS)?;
    for item in places.iter().filter(|p| !p.is_null()) {
        if !Bureau::deserialize(item).is_ok_and(|bureau| bureau.valide()) {
            return Err(REFUS.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn trio() -> Value {
        json!({"order":["Postes","Depot","Accueil","Compte"],"pins":["Postes"],"panes":["Postes","Accueil","Depot"],
               "plan":"three","x":500,"y":500,"width":214,"tree":0,"row":0,"quick":true})
    }
    #[test]
    fn le_trio_survit_au_transfert_sans_modifier_les_autres_preferences() {
        let ancien = json!({"theme":"dark","readOnly":true,"pane":"none"});
        let ajout = json!({"desk":[trio(),null,null]});
        let style = super::super::style(&ancien, &ajout).unwrap();
        assert_eq!(style["readOnly"], true);
        assert!(super::super::newer(&style).is_empty());
        let verifie =
            super::super::check_display(None, &json!({"style":style,"views":[],"pins":[]}))
                .unwrap();
        assert_eq!(verifie["style"]["desk"], ajout["desk"]);
        let mut efface = super::super::style(&style, &json!({"desk":[null,null,null]})).unwrap();
        super::super::settle(&json!({}), &mut efface);
        assert_eq!(efface, ancien);
    }
    #[test]
    fn interdit_les_saisies_les_doublons_et_les_vues_sensibles_en_mosaique() {
        for (cle, valeur) in [
            ("query", json!("exemple")),
            ("width", json!(441)),
            ("tree", json!(5)),
            ("row", json!(23)),
            ("y", json!(-1)),
            ("x", json!(900)),
            ("quick", json!(0)),
            ("order", json!(["Postes", "Inconnue", "Accueil", "Depot"])),
            ("pins", json!(["Postes", "Postes"])),
            ("plan", json!("test")),
            ("panes", json!(["Postes", "Depot", "Compte"])),
            ("panes", json!(["Postes", "Depot", "Depot"])),
            ("panes", json!(["Postes", "Depot"])),
        ] {
            let mut p = trio();
            p[cle] = valeur;
            assert!(check(&json!([null, p, null])).is_err(), "{cle}");
        }
        assert!(check(&json!([null, null, null, null])).is_err());
    }
}
