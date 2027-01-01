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
