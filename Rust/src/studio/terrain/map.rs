//! Projection locale équirectangulaire, axe vertical orienté au nord.
//! Un repère est toujours ancré sur les coordonnées fournies. Aux petites
//! échelles les symboles proches sont regroupés, puis dépliés par rappel.
use super::*;

struct Pin<'a> {
    code: &'a str,
    x: f64,
    y: f64,
}
fn anchor(p: Point, center: Point, scale: f64) -> (f64, f64) {
    (
        320.0
            + ((p.1 - center.1 + 180.).rem_euclid(360.) - 180.)
                * scale
                * center.0.to_radians().cos(),
        193.0 - (p.0 - center.0) * scale,
    )
}
fn spread(x: f64, y: f64, used: &[(f64, f64)]) -> (f64, f64) {
    for r in 0..15 {
        let steps = if r == 0 { 1 } else { 8 * r };
        for n in 0..steps {
            let a = std::f64::consts::TAU * n as f64 / steps as f64;
            let tx = x + r as f64 * 42. * a.cos();
            let ty = y + r as f64 * 29. * a.sin();
            if (26.0..614.0).contains(&tx)
                && (26.0..354.0).contains(&ty)
                && used
                    .iter()
                    .all(|(u, v)| (u - tx).abs() > 45. || (v - ty).abs() > 28.)
            {
                return (tx, ty);
            }
        }
    }
    (x, y)
}

pub(super) fn draw(h: &mut String, sites: &Sites, p: &Places, current: &State) {
    let pts = sites
        .keys()
        .filter_map(|k| coords(k, p).map(|pos| (k.as_str(), pos)))
        .collect::<Vec<_>>();
    if pts.is_empty() {
        return;
    }
    let mut lo = pts[0].1;
    let mut hi = lo;
    for (_, q) in &pts {
        lo.0 = lo.0.min(q.0);
        lo.1 = lo.1.min(q.1);
        hi.0 = hi.0.max(q.0);
        hi.1 = hi.1.max(q.1);
    }
    let regional = lo.0 >= 43.0 && hi.0 <= 44.1 && lo.1 >= 4.0 && hi.1 <= 6.0;
    if regional {
        lo = (lo.0.min(43.157), lo.1.min(4.230));
        hi = (hi.0.max(43.925), hi.1.max(5.814));
    }
    // Retirer le plus grand intervalle vide en longitude. Deux agences
    // voisines de part et d’autre du méridien 180° restent proches à l’écran.
    if hi.1 - lo.1 > 180. {
        let mut lons = pts.iter().map(|(_, p)| p.1).collect::<Vec<_>>();
        lons.sort_by(f64::total_cmp);
        let mut gap = lo.1 + 360. - hi.1;
        for pair in lons.windows(2) {
            if pair[1] - pair[0] > gap {
                gap = pair[1] - pair[0];
                lo.1 = pair[1];
                hi.1 = pair[0] + 360.;
            }
        }
    }
    let base = (
        (lo.0 + hi.0) / 2.,
        ((lo.1 + hi.1) / 2. + 180.).rem_euclid(360.) - 180.,
    );
    let zoom = current.zoom.min(3);
    let center = if zoom > 0 {
        coords(&current.center, p).unwrap_or(base)
    } else {
        base
    };
    let width = (hi.1 - lo.1) * base.0.to_radians().cos();
    let scale =
        (570. / width.max(0.01)).min(294. / (hi.0 - lo.0).max(0.015)) * 5f64.powi(i32::from(zoom));
    let mut pins = pts
        .into_iter()
        .filter_map(|(code, pt)| {
            let (x, y) = anchor(pt, center, scale);
            ((6.0..634.0).contains(&x) && (7.0..362.0).contains(&y)).then_some(Pin { code, x, y })
        })
        .collect::<Vec<_>>();
    pins.sort_by_key(|pin| (pin.code != current.active, sites[pin.code].hosts.is_empty()));
    let mut groups = Vec::<Vec<Pin>>::new();
    for pin in pins {
        if zoom < 3 {
            if let Some(cluster) = groups
                .iter_mut()
                .find(|g| (g[0].x - pin.x).abs() < 45. && (g[0].y - pin.y).abs() < 28.)
            {
                cluster.push(pin);
                continue;
            }
        }
        groups.push(vec![pin]);
    }
    h.push_str(r##"<svg class="ws-map" role="group" aria-label="Situation des sites sur une grille géographique" viewBox="0 0 640 400"><rect width="640" height="400" fill="#eff5fc" rx="14"/>"##);
    if regional {
        let path = super::super::coast::paths(|lat, lon| anchor((lat, lon), center, scale));
        let _ = write!(
            h,
            r##"<path d="{}" fill="#d2e6df" fill-rule="evenodd" stroke="#77a2a3" stroke-width="1.5"/>"##,
            escape(&path)
        );
    }
    for x in (20..635).step_by(40) {
        let _ = write!(
            h,
            r##"<line x1="{x}" y1="8" x2="{x}" y2="363" stroke="#d7e4f2" stroke-width="1"/>"##
        );
    }
    for y in (16..360).step_by(40) {
        let _ = write!(
            h,
            r##"<line x1="7" y1="{y}" x2="633" y2="{y}" stroke="#d7e4f2" stroke-width="1"/>"##
        );
    }
    h.push_str(r##"<path d="M22 30 L27 11 L32 30 L27 26 Z" fill="#365377"/><text x="27" y="46" text-anchor="middle" font-size="12" font-weight="700" fill="#365377">N</text>"##);
    let span = 85. * 111.195 / scale;
    let unit = 10f64.powf(span.log10().floor());
    let step = if span >= 5. * unit {
        5. * unit
    } else if span >= 2. * unit {
        2. * unit
    } else {
        unit
    };
    let km_label = if step >= 1. {
        format!("{step:.0} km")
    } else {
        format!("{:.1} m", step * 1000.)
    };
    let _ = write!(
        h,
        r##"<rect x="14" y="366" width="611" height="27" rx="6" fill="#ffffff"/><line x1="24" x2="{:.1}" y1="380" y2="380" stroke="#48648b" stroke-width="3"/><text x="114" y="385" font-size="14" fill="#304e72">{km_label}</text><text x="610" y="385" font-size="14" text-anchor="end" fill="#304e72">Centre · {:.4}° / {:.4}°</text>"##,
        24. + 85. * step / span,
        center.0,
        center.1
    );
    for leg in current.route.windows(2) {
        if !leg.iter().all(|k| sites.contains_key(k)) {
            continue;
        }
        let (Some(a), Some(b)) = (coords(&leg[0], p), coords(&leg[1], p)) else {
            continue;
        };
        let (x, y) = anchor(a, center, scale);
        let (u, v) = anchor(b, center, scale);
        if (a.1 - b.1).abs().min(360. - (a.1 - b.1).abs()) * scale * center.0.to_radians().cos()
            + 1.
            >= (x - u).abs()
            && [x, u].iter().all(|n| (2.0..638.0).contains(n))
            && [y, v].iter().all(|n| (1.0..362.0).contains(n))
        {
            let _ = write!(
                h,
                r##"<line x1="{x:.1}" y1="{y:.1}" x2="{u:.1}" y2="{v:.1}" stroke="#255cd3" stroke-width="2.8" stroke-dasharray="6 4"/>"##
            );
        }
    }
    let mut used = vec![(27., 27.)];
    let mut overlays = String::new();
    for group in groups {
        let pin = &group[0];
        let key = pin.code;
        let cluster = group.len() > 1;
        let site = &sites[key];
        let op = if cluster { "zoom" } else { "site" };
        let label = if cluster {
            format!("×{}", group.len())
        } else {
            key.trim_start_matches('@').chars().take(4).collect()
        };
        let title = group
            .iter()
            .map(|g| description(g.code, p))
            .collect::<Vec<_>>()
            .join(" / ");
        let info = escape(&if cluster {
            format!("Agrandir · {title}")
        } else {
            format!("{title} · {}", quantity(site.hosts.len(), "poste"))
        });
        let color = if cluster {
            "#3c5fc7"
        } else if site.hosts.is_empty() {
            "#6a7691"
        } else {
            site.color()
        };
        let (x, y) = spread(pin.x, pin.y, &used);
        used.push((x, y));
        if (x - pin.x).abs() > 1. || (y - pin.y).abs() > 1. {
            let _ = write!(
                h,
                r#"<line x1="{:.1}" x2="{x:.1}" y1="{:.1}" y2="{y:.1}" stroke="{color}" stroke-width="1.6"/><circle cx="{:.1}" cy="{:.1}" r="3" fill="{color}"/>"#,
                pin.x, pin.y, pin.x, pin.y
            );
        }
        let edge = if key == current.active {
            "#113671"
        } else {
            "#ffffff"
        };
        let _ = write!(
            overlays,
            r##"<g role="button" tabindex="0" aria-label="{info}" data-op="{op}" data-key="{}"><title>{info}</title><rect x="{:.1}" y="{:.1}" width="42" height="25" rx="11" fill="{color}" stroke="{edge}" stroke-width="2.5"/><text x="{x:.1}" y="{:.1}" font-size="13" text-anchor="middle" font-weight="700" fill="#ffffff">{}</text></g>"##,
            escape(key),
            x - 21.,
            y - 12.5,
            y + 4.4,
            escape(&label)
        );
    }
    h.push_str(&overlays);
    h.push_str("</svg>");
}
