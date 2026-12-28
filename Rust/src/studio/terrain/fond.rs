//! Fonds cartographiques locaux. Tracés IGN ADMIN EXPRESS COG 2018,
//! nomenclature INSEE 2018, conversion France GeoJSON par Grégoire David.
//! Licence Ouverte 2.0 https://www.data.gouv.fr/pages/legal/licences/etalab-2-0
//! https://github.com/gregoiredavid/france-geojson/blob/master/departements-version-simplifiee.geojson
//! https://github.com/gregoiredavid/france-geojson/blob/master/departements/13-bouches-du-rhone/communes-13-bouches-du-rhone.geojson
//! Tracés simplifiés entre jonctions (Douglas-Peucker, tolérances 0,021°
//! et 0,0013°). Les libellés sont placés à l'intérieur des polygones et
//! n'indiquent pas la position des chefs-lieux. Aucune affectation de site.
use super::*;

pub const CREDIT: &str = "INSEE 2018 · limites simplifiées par WAPTEXT";
const FR: &str = include_str!("departements.txt");
const LOCAL: &str = include_str!("communes.txt");

pub(super) fn draw(
    h: &mut String,
    regional: bool,
    center: Point,
    scale: f64,
    project: impl Fn(Point) -> Point,
    used: &[(f64, f64)],
) {
    // Ne jamais relier des points placés de part et d'autre d'une discontinuité de projection.
    let francais = (-11.0..=17.0).contains(&center.1) && (36.0..=56.0).contains(&center.0);
    if !francais && !regional {
        return;
    }
    let source = if regional { LOCAL } else { FR };
    let mut path = String::new();
    let mut labels: Vec<(f64, f64, f64)> = vec![];
    let mut text = String::new();
    for row in source.lines() {
        let Some((name, numbers)) = row.split_once('|') else {
            continue;
        };
        // Longitude puis latitude en dix-millièmes de degré. Seul le
        // premier sommet est absolu, les suivants sont des déplacements.
        let mut xy = numbers
            .split_ascii_whitespace()
            .filter_map(|s| s.parse::<i32>().ok());
        let Some((mut lon, mut lat)) = xy.next().zip(xy.next()) else {
            continue;
        };
        let point = |x, y| project((f64::from(y) / 10000., f64::from(x) / 10000.));
        let (x, y) = point(lon, lat);
        if !name.is_empty() {
            let width = name.chars().count() as f64 * 2.9;
            if (width + 6.0..634.0 - width).contains(&x)
                && (18.0..352.0).contains(&y)
                && labels.len() < 15
                && used
                    .iter()
                    .all(|(u, v)| (x - u).abs() > width + 28. || (y - v).abs() > 24.)
                && labels
                    .iter()
                    .all(|(u, v, w)| (x - u).abs() > width + w + 10. || (y - v).abs() > 29.)
            {
                labels.push((x, y, width));
                let _ = write!(
                    text,
                    r#"<text x="{x:.1}" y="{y:.1}" text-anchor="middle">{}</text>"#,
                    escape(name)
                );
            }
            continue;
        }
        let mut points = vec![(x, y)];
        while let Some((dx, dy)) = xy.next().zip(xy.next()) {
            lon += dx;
            lat += dy;
            points.push(point(lon, lat));
        }
        if points.iter().all(|p| p.0 < 0.)
            || points.iter().all(|p| p.0 > 640.)
            || points.iter().all(|p| p.1 < 0.)
            || points.iter().all(|p| p.1 > 400.)
        {
            continue;
        }
        for (i, (x, y)) in points.iter().enumerate() {
            let op = if i == 0 { 'M' } else { 'L' };
            let _ = write!(path, "{op}{x:.1},{y:.1}");
        }
        if !regional {
            path.push('Z')
        }
    }
    if regional {
        let coast = super::super::coast::paths(|lat, lon| project((lat, lon)));
        let _ = write!(
            h,
            r#"<path class="geo-land local" d="{coast}" fill-rule="evenodd"/>"#
        );
    }
    let class = if regional { "geo-communes" } else { "geo-land" };
    if !path.is_empty() {
        let _ = write!(
            h,
            r#"<path class="{class}" d="{path}" fill-rule="evenodd"/>"#
        );
    }
    if !text.is_empty() && (regional || scale >= 26.) {
        let _ = write!(h, r#"<g class="geo-names">{text}</g>"#);
    }
}
