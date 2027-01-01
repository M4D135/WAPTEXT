//! Carte figée pour une présentation : tracé hors ligne, un repère par site, aucun fond en ligne.
use super::*;

/// Suite de points d’un tracé écrit « M1,2L3,4Z ». Un trait seul n’entoure rien.
fn rings(path: &str) -> Vec<Vec<f64>> {
    path.split('M')
        .map(|part| {
            part.trim_end_matches('Z')
                .split(['L', ','])
                .filter_map(|n| n.parse::<f64>().ok())
                .map(|n| (n * 10.).round() / 10.)
                .collect::<Vec<_>>()
        })
        .filter(|r| r.len() >= 6)
        .collect()
}
pub(super) fn build(sites: &Sites, p: &Places) -> Result<Value, String> {
    let pts = map::located(sites, p);
    if pts.is_empty() {
        return Err("Aucun site de ce périmètre n’a de coordonnées. Complétez Lieux et préproduction.".into());
    }
    let (regional, center, scale) = map::fit(&pts);
    let mut land = String::new();
    fond::draw(&mut land, regional, center, scale, |q| map::anchor(q, center, scale), &[]);
    // Les limites de communes ne sont que des traits. Le contour du département suffit.
    let land = land
        .split("<path ")
        .filter(|s| s.starts_with(r#"class="geo-land"#))
        .filter_map(|s| s.split_once(r#" d=""#)?.1.split_once('"'))
        .flat_map(|(d, _)| rings(d))
        .collect::<Vec<_>>();
    let pins = pts
        .into_iter()
        .map(|(code, at)| {
            let (x, y) = map::anchor(at, center, scale);
            map::Pin { code, x, y }
        })
        .collect::<Vec<_>>();
    let (mut used, mut out) = (vec![], vec![]);
    for group in map::gather(pins, true) {
        let pin = &group[0];
        let hosts: usize = group.iter().map(|g| sites[g.code].hosts.len()).sum();
        let (x, y) = map::spread(pin.x, pin.y, &used);
        used.push((x, y));
        let cluster = group.len() > 1;
        out.push(json!({
            "x":(x * 10.).round() / 10., "y":(y * 10.).round() / 10.,
            "ax":(pin.x * 10.).round() / 10., "ay":(pin.y * 10.).round() / 10.,
            "label":if cluster { format!("×{}", group.len()) } else { pin.code.chars().take(4).collect() },
            "count":hosts.to_string(),
            "look":if cluster { 0 } else { sites[pin.code].look().rank() },
        }));
    }
    let placed: usize = sites.iter().filter(|(k, _)| coords(k, p).is_some()).map(|(_, s)| s.hosts.len()).sum();
    let away = sites.values().map(|s| s.hosts.len()).sum::<usize>() - placed;
    let mut note = format!("Site de rattachement, pas position du poste · {}", quantity(placed, "poste"));
    if away > 0 {
        let _ = write!(note, " · {} hors carte", quantity(away, "poste"));
    }
    let _ = write!(note, " · {}", fond::CREDIT);
    Ok(json!({"land":land,"pins":out,"looks":map::shapes(),"note":note}))
}
