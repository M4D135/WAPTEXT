//! Transfert entre zones de travail, coordonnées du bureau virtuel.
//! Les bords sont convertis séparément pour conserver les portions impaires.
pub(crate) fn axe(
    (debut, fin): (i32, i32),
    (a, b): (i32, i32),
    (c, d): (i32, i32),
    minimum: i32,
) -> Option<(i32, i32)> {
    let source = b.checked_sub(a)?;
    let cible = d.checked_sub(c)?;
    if source <= 0 || cible <= 0 || fin <= debut || minimum <= 0 {
        return None;
    }
    let projeter = |x: i32| {
        let n = i64::from(x.clamp(a, b) - a) * i64::from(cible);
        c + ((n + i64::from(source) / 2) / i64::from(source)) as i32
    };
    let x = projeter(debut);
    let taille = (projeter(fin) - x).clamp(minimum.min(cible), cible);
    Some((x.min(d - taille), taille))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moniteurs_a_gauche_en_haut_et_taches_reservees() {
        assert_eq!(
            axe((960, 1920), (0, 1920), (-1280, 0), 280),
            Some((-640, 640))
        );
        assert_eq!(
            axe((0, 1040), (0, 1040), (-1080, -40), 180),
            Some((-1080, 1040))
        );
        assert_eq!(axe((10, 20), (0, 0), (0, 20), 10), None);
        assert_eq!(axe((10, 20), (0, 100), (60, 60), 10), None);
        assert_eq!(axe((2, 8), (0, 10), (-95, 0), 280), Some((-95, 95)));
    }

    #[test]
    fn reste_accessible_pour_chaque_transfert() {
        let zones = [(-1921, 0), (0, 1536), (1536, 2815)];
        for (a, b) in zones {
            for (c, d) in zones {
                for (u, v) in [(0, 1), (0, 2), (1, 3), (2, 3), (0, 3), (-1, 1), (2, 4)] {
                    for min in [280, 780] {
                        let (x, w) = axe(
                            (a + (b - a) * u / 3, a + (b - a) * v / 3),
                            (a, b),
                            (c, d),
                            min,
                        )
                        .unwrap();
                        assert!(x >= c && w >= min && x + w <= d);
                    }
                }
            }
        }
    }
}

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) type Zone = [i32; 4];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Position {
    pub ecran: u32,
    pub zone: Zone,
    pub cadre: Zone,
    pub agrandi: bool,
}
impl Position {
    fn valide(&self) -> bool {
        [self.zone, self.cadre]
            .into_iter()
            .all(|r| r.iter().all(|v| v.unsigned_abs() <= 1_000_000) && r[0] < r[2] && r[1] < r[3])
    }

    /// Retrouver l'écran logique, puis la même aire, sinon l'écran principal.
    pub fn cible(&self, zones: &[(u32, Zone, bool)], principal: bool) -> Option<Zone> {
        if !self.valide() {
            return None;
        }
        let (_, z, _) = zones
            .iter()
            .find(|e| self.ecran != 0 && e.0 == self.ecran)
            .or_else(|| zones.iter().find(|e| e.1 == self.zone))
            .or_else(|| zones.iter().find(|e| e.2))
            .or_else(|| zones.first())?;
        let [a, b, c, d] = self.zone;
        let [l, t, r, f] = self.cadre;
        let (x, w) = axe(
            (l, r),
            (a, c),
            (z[0], z[2]),
            if principal { 780 } else { 280 },
        )?;
        let (y, h) = axe(
            (t, f),
            (b, d),
            (z[1], z[3]),
            if principal { 510 } else { 180 },
        )?;
        Some([x, y, x + w, y + h])
    }
}

/// Préférence locale hors des profils exportables. Les seules chaînes acceptées
/// sont des noms de sections et des dispositions du registre du produit.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    pub version: u8,
    pub principale: Position,
    pub onglets: BTreeMap<String, Position>,
    pub bureau: Value,
}
impl Plan {
    fn valide(&self) -> bool {
        self.version == 1
            && self.principale.valide()
            && crate::prefs::disposition(&self.bureau)
            && self.onglets.iter().all(|(id, p)| {
                crate::lectures::PAGES.contains(&id.as_str())
                    && p.valide()
                    && !self.bureau["panes"]
                        .as_array()
                        .is_some_and(|v| v.iter().any(|page| page == id))
            })
    }
    pub fn lire(s: &str) -> Option<Self> {
        if s.len() > 32768 {
            return None;
        }
        serde_json::from_str::<Self>(s).ok().filter(Self::valide)
    }
    pub fn texte(&self) -> Option<String> {
        self.valide()
            .then(|| serde_json::to_string(self).ok())
            .flatten()
            .filter(|s| s.len() <= 32768)
    }
}

#[cfg(test)]
mod reprise {
    use super::*;
    use serde_json::json;
    fn position() -> Position {
        Position {
            ecran: 3,
            zone: [-1920, -200, 0, 840],
            cadre: [-960, -200, 0, 320],
            agrandi: true,
        }
    }
    #[test]
    fn retrouve_meme_ecran_deplace_reduit_ou_absent() {
        let p = position();
        let a = (1, [0, 0, 1920, 1040], true);
        let b = (3, [1920, -100, 3200, 620], false);
        assert_eq!(p.cible(&[(3, p.zone, false), a], false), Some(p.cadre));
        assert_eq!(p.cible(&[a, b], false), Some([2560, -100, 3200, 260]));
        assert_eq!(p.cible(&[a], true), Some([960, 0, 1920, 520]));
        assert_eq!(p.cible(&[], true), None);
        assert_eq!(
            p.cible(&[(1, [0, 0, 510, 200], true)], true),
            Some([0, 0, 510, 200])
        );
    }
    #[test]
    fn reprise_limitee_aux_geometries_et_cles_publiques() {
        let mut p = Plan {
            version: 1,
            principale: position(),
            onglets: crate::lectures::PAGES
                .iter()
                .map(|&id| (id.to_owned(), position()))
                .collect(),
            bureau: json!({"order":crate::lectures::PAGES,"pins":["Postes"],"panes":[],"plan":"full","x":500,"y":500,"width":214,"tree":0,"row":0,"quick":true}),
        };
        let texte = p.texte().unwrap();
        assert_eq!(Plan::lire(&texte).unwrap(), p);
        assert!(Plan::lire(&texte.replacen('{', r#"{"url":"interdit","#, 1)).is_none());
        assert!(Plan::lire(&texte.replace("Postes", "../cible")).is_none());
        assert!(Plan::lire(&texte.replace("-960", "-2147483648")).is_none());
        assert!(Plan::lire(&" ".repeat(32769)).is_none());
        p.version = 2;
        assert!(p.texte().is_none());
        p.version = 1;
        p.bureau["selection"] = json!(7);
        assert!(p.texte().is_none());
    }
}
