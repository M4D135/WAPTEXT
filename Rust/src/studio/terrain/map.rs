//! Projection locale équirectangulaire, axe vertical orienté au nord.
//! Un repère est toujours ancré sur les coordonnées fournies. Aux petites
//! échelles les symboles proches sont regroupés, puis dépliés par rappel.
use super::*;

/// Un repère se lit aussi sans couleur. Contour, signe et mot changent avec l’état du site.
pub(super) struct Look {
    pub(super) color: &'static str,
    sign: &'static str,
    word: &'static str,
    /// Contour posé sur le coin haut gauche d’un cadre de 42 × 34.
    outline: &'static str,
}
impl Look {
    pub(super) fn caption(&self) -> String {
        format!("{} {}", self.sign, self.word)
    }
    pub(super) fn rank(&self) -> usize {
        LOOKS.iter().position(|l| l.word == self.word).unwrap_or(0)
    }
}
const fn look(
    color: &'static str,
    sign: &'static str,
    word: &'static str,
    outline: &'static str,
) -> Look {
    Look {
        color,
        sign,
        word,
        outline,
    }
}
const GROUP: Look = look(
    "#3854bf",
    "",
    "Groupe",
    "m16 0h10a16 16 0 0 1 16 16v2a16 16 0 0 1-16 16h-10a16 16 0 0 1-16-16v-2a16 16 0 0 1 16-16z",
);
pub(super) const ERROR: Look = look(
    "#c03967",
    "✕",
    "Erreur",
    "m11 0h20l11 10v14l-11 10h-20l-11-10v-14z",
);
pub(super) const SIGNAL: Look = look("#af650f", "!", "Autre signal", "m21-6l21 11v29h-42v-29z");
pub(super) const CLEAR: Look = look(
    "#08796d",
    "✓",
    "Aucun signal",
    "m10 0h22a10 10 0 0 1 10 10v14a10 10 0 0 1-10 10h-22a10 10 0 0 1-10-10v-14a10 10 0 0 1 10-10z",
);
pub(super) const EMPTY: Look = look("#63718a", "○", "Sans poste", "m0 0h42v34h-42z");

/// Tous les repères, dans l’ordre donné à la carte d’une présentation.
const LOOKS: [&Look; 5] = [&GROUP, &ERROR, &SIGNAL, &CLEAR, &EMPTY];
/// Le « ×4 » d’un groupe, dit une fois pour les deux légendes.
fn grouped(h: &mut String) {
    let _ = write!(
        h,
        r##"<span><svg viewBox="-1 -7 44 42" width="20" height="19"><path d="M0 0{}" fill="{}" stroke="none"/><text x="21" y="23" font-size="17" font-weight="700" text-anchor="middle" fill="#ffffff">×4</text></svg>×4 : 4 lieux regroupés, cliquez pour les séparer</span>"##,
        GROUP.outline, GROUP.color
    );
}
pub(super) fn legend(h: &mut String) {
    h.push_str(r#"<div class="geo-legend">"#);
    grouped(h);
    for l in [&ERROR, &SIGNAL, &CLEAR, &EMPTY] {
        let _ = write!(
            h,
            r#"<span><svg viewBox="-1 -7 44 42" width="20" height="19"><path d="M0 0{}" fill="{}" stroke="none"/></svg>{}</span>"#,
            l.outline,
            l.color,
            l.caption().trim_start()
        );
    }
    h.push_str("</div>");
}

const UP: Look = look(ERROR.color, "▲", "Erreurs en hausse", ERROR.outline);
const DOWN: Look = look(CLEAR.color, "▼", "Erreurs en baisse", CLEAR.outline);
const SAME: Look = look("#3854bf", "=", "Sans changement", CLEAR.outline);
const UNKNOWN: Look = look(EMPTY.color, "–", "Comparaison impossible", EMPTY.outline);
/// Un écart inconnu a son propre repère, gris. Il ne passe ni pour nul, ni pour bon.
fn trend(change: Option<i64>) -> (&'static Look, String) {
    match change {
        None => (&UNKNOWN, "–".into()),
        Some(0) => (&SAME, "=".into()),
        Some(n) if n > 0 => (&UP, format!("+{n}")),
        Some(n) => (&DOWN, format!("−{}", -n)),
    }
}
pub(super) fn worse_legend(h: &mut String, current: &State) {
    h.push_str(r#"<div class="geo-legend">"#);
    grouped(h);
    for l in [&UP, &DOWN, &SAME, &UNKNOWN] {
        let _ = write!(
            h,
            r#"<span><svg viewBox="-1 -7 44 42" width="20" height="19"><path d="M0 0{}" fill="{}" stroke="none"/></svg>{}</span>"#,
            l.outline,
            l.color,
            l.caption().trim_start()
        );
    }
    h.push_str("</div>");
    let said = match &current.base {
        Some(b) => format!("Postes en erreur, comparés au relevé du {}.", b.stamp),
        None => "Aucun relevé précédent comparable. Actualisez le parc ou gardez un résumé par jour dans Supervision.".into(),
    };
    let _ = write!(h, r#"<small class="geo-since">{}</small>"#, escape(&said));
}

pub(super) struct Pin<'a> {
    pub(super) code: &'a str,
    pub(super) x: f64,
    pub(super) y: f64,
}
pub(super) fn anchor(p: Point, center: Point, scale: f64) -> (f64, f64) {
    (
        320.0
            + ((p.1 - center.1 + 180.).rem_euclid(360.) - 180.)
                * scale
                * center.0.to_radians().cos().max(0.01),
        193.0 - (p.0 - center.0) * scale,
    )
}
pub(super) fn spread(x: f64, y: f64, used: &[(f64, f64)]) -> (f64, f64) {
    for r in 0..15 {
        let steps = if r == 0 { 1 } else { 8 * r };
        for n in 0..steps {
            let a = std::f64::consts::TAU * n as f64 / steps as f64;
            let tx = x + r as f64 * 42. * a.cos();
            let ty = y + r as f64 * 38. * a.sin();
            if (26.0..614.0).contains(&tx)
                && (26.0..354.0).contains(&ty)
                && used
                    .iter()
                    .all(|(u, v)| (u - tx).abs() > 45. || (v - ty).abs() > 38.)
            {
                return (tx, ty);
            }
        }
    }
    (x, y)
}

/// Petite carte hors ligne d’un seul point, et de l’ancien s’il change de place.
pub(super) fn mini(h: &mut String, at: Point, old: Option<Point>) {
    const SCALE: f64 = 62.0;
    let old = old.filter(|p| *p != at);
    let (mut land, project) = (String::new(), |p| anchor(p, at, SCALE));
    fond::draw(&mut land, false, at, SCALE, project, &[(320.0, 193.0)]);
    let known = land.contains("geo-land");
    h.push_str(r#"<div class="lx-mini">"#);
    if known {
        let _ = write!(h, r#"<svg viewBox="0 0 640 400" role="img" aria-label="Point du lieu sur la carte locale"><rect class="lx-sea" x="0" y="0" width="640" height="400"/>{land}"#);
        if let Some((x, y)) = old.map(project).filter(|p| (0.0..640.0).contains(&p.0) && (0.0..400.0).contains(&p.1)) {
            let _ = write!(h, r#"<line class="lx-move" x1="{x:.1}" y1="{y:.1}" x2="320" y2="193"/><circle class="lx-old" cx="{x:.1}" cy="{y:.1}" r="8"/>"#);
        }
        h.push_str(r#"<circle class="lx-halo" cx="320" cy="193" r="19"/><circle class="lx-point" cx="320" cy="193" r="8"/></svg>"#);
    }
    let _ = write!(h, "<p><strong>Point à enregistrer</strong> · {:.6} · {:.6}</p>", at.0, at.1);
    if let Some(p) = old {
        let _ = write!(h, "<p>Point actuel · {:.6} · {:.6}</p>", p.0, p.1);
    }
    h.push_str(if known {
        "<small>Fond local, sans connexion. Les limites sont celles des départements.</small>"
    } else {
        "<small>La carte locale ne couvre pas cette zone. Vérifiez les deux nombres : la latitude vient en premier.</small>"
    });
    h.push_str("</div>");
}

pub(super) fn located<'a>(sites: &'a Sites, p: &Places) -> Vec<(&'a str, Point)> {
    sites
        .keys()
        .filter_map(|k| coords(k, p).map(|pos| (k.as_str(), pos)))
        .collect()
}
/// Cadre qui contient tous les sites : fond régional ou non, centre et échelle.
pub(super) fn fit(pts: &[(&str, Point)]) -> (bool, Point, f64) {
    let mut lo = pts[0].1;
    let mut hi = lo;
    for (_, q) in pts {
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
    let width = (hi.1 - lo.1) * base.0.to_radians().cos().max(0.01);
    let scale = (570. / width.max(0.01)).min(294. / (hi.0 - lo.0).max(0.015));
    (regional, base, scale)
}
/// Les repères qui se recouvriraient n’en font qu’un.
pub(super) fn gather(pins: Vec<Pin>, near: bool) -> Vec<Vec<Pin>> {
    let mut groups = Vec::<Vec<Pin>>::new();
    for pin in pins {
        let close = |g: &&mut Vec<Pin>| (g[0].x - pin.x).abs() < 45. && (g[0].y - pin.y).abs() < 38.;
        match groups.iter_mut().find(close).filter(|_| near) {
            Some(cluster) => cluster.push(pin),
            None => groups.push(vec![pin]),
        }
    }
    groups
}
/// Contours en points autour du centre du repère. Un quart de cercle devient deux segments.
pub(super) fn shapes() -> Vec<Value> {
    let outline = |l: &Look| {
        // « m16 0h10 » devient « m 16 0 », « h 10 ».
        let mut steps: Vec<(char, String)> = Vec::new();
        for c in l.outline.chars() {
            match steps.last_mut() {
                Some((_, n)) if !c.is_ascii_alphabetic() => {
                    if c == '-' {
                        n.push(' ');
                    }
                    n.push(c)
                }
                _ => steps.push((c, String::new())),
            }
        }
        let (mut x, mut y, mut points) = (-21_f64, -17_f64, Vec::new());
        for (op, numbers) in steps {
            let n = numbers.split_ascii_whitespace().filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>();
            let (dx, dy) = match (op, n.as_slice()) {
                ('h', [dx]) => (*dx, 0.),
                ('v', [dy]) => (0., *dy),
                ('m' | 'l', [dx, dy]) => (*dx, *dy),
                ('a', [.., dx, dy]) => {
                    // Milieu de l’arc, à l’extérieur de la corde.
                    points.extend([x + dx / 2. + dy * 0.2071, y + dy / 2. - dx * 0.2071]);
                    (*dx, *dy)
                }
                _ => continue,
            };
            x += dx;
            y += dy;
            points.extend([x, y]);
        }
        points.iter().map(|n: &f64| (n * 10.).round() / 10.).collect::<Vec<_>>()
    };
    LOOKS.iter().map(|l| json!({"color":l.color,"word":l.word,"points":outline(l)})).collect()
}

pub(super) fn draw(
    h: &mut String,
    sites: &Sites,
    p: &Places,
    current: &State,
) -> Option<raster::Frame> {
    let pts = located(sites, p);
    if pts.is_empty() {
        return None;
    }
    let (regional, base, near) = fit(&pts);
    let zoom = current.zoom.min(3);
    let origin = if zoom > 0 {
        coords(&current.center, p).unwrap_or(base)
    } else {
        base
    };
    let scale = (near * 5f64.powi(i32::from(zoom))).min(100_000.);
    let center = (
        (origin.0 - f64::from(current.pan.1) / scale).clamp(-90., 90.),
        (origin.1
            + f64::from(current.pan.0) / (scale * origin.0.to_radians().cos().max(0.01))
            + 180.)
            .rem_euclid(360.)
            - 180.,
    );
    let total = pts.len();
    let mut pins = pts
        .into_iter()
        .filter_map(|(code, pt)| {
            let (x, y) = anchor(pt, center, scale);
            ((6.0..634.0).contains(&x) && (7.0..362.0).contains(&y)).then_some(Pin { code, x, y })
        })
        .collect::<Vec<_>>();
    let visible = pins.len();
    pins.sort_by_key(|pin| (pin.code != current.active, sites[pin.code].hosts.is_empty()));
    let groups = gather(pins, zoom < 3);
    let movable = if zoom > 0 { "movable" } else { "" };
    let _ = write!(
        h,
        r#"<div class="geo-stage {movable}"><svg class="ws-map" role="group" tabindex="0" aria-label="Carte interactive des sites. Après agrandissement, utilisez les flèches pour déplacer la carte." viewBox="0 0 640 400"><rect class="geo-base" width="640" height="400" rx="12"/><g class="geo-plane">"#
    );
    let mut used = vec![(27., 27.)];
    let mut lines = String::new();
    let mut overlays = String::new();
    let mut named = Vec::new();
    for group in groups {
        let pin = &group[0];
        let key = pin.code;
        let cluster = group.len() > 1;
        let op = if cluster { "zoom" } else { "site" };
        let hosts: usize = group.iter().map(|g| sites[g.code].hosts.len()).sum();
        let signals: usize = group.iter().map(|g| sites[g.code].attention).sum();
        let active = group.iter().any(|g| g.code == current.active);
        let code = if cluster {
            format!("×{}", group.len())
        } else {
            key.trim_start_matches('@').chars().take(4).collect()
        };
        let worse = current.layer == "worse";
        // Un groupe n’additionne que les sites comparables. Sans aucun, il reste inconnu.
        let changes = group.iter().filter(|_| worse).filter_map(|g| current.change(g.code, &sites[g.code])).collect::<Vec<_>>();
        let change = (!changes.is_empty()).then(|| changes.iter().sum::<i64>());
        let (label, detail) = match current.layer.as_str() {
            "attention" => (signals.to_string(), code),
            "volume" => (hosts.to_string(), code),
            "worse" => (trend(change).1, code),
            _ => (code, hosts.to_string()),
        };
        let title = if cluster {
            let places = group
                .iter()
                .take(3)
                .map(|g| description(g.code, p))
                .collect::<Vec<_>>()
                .join(" / ");
            let more = if group.len() > 3 { "…" } else { "" };
            format!("Agrandir · {} sites · {places}{more}", group.len())
        } else {
            description(key, p)
        };
        let look = if worse { trend(change).0 } else if cluster { &GROUP } else { sites[key].look() };
        let color = look.color;
        // Le contour d’un site porte son état. Un groupe mélange les siens, il dit seulement leur nombre.
        let (state, detail) = if cluster {
            (String::new(), detail)
        } else {
            (
                format!(" · {}", look.word),
                format!("{} {detail}", look.sign),
            )
        };
        let picked: usize = group.iter().filter_map(|g| current.picked.get(g.code)).sum();
        let held = if picked > 0 { format!(" · {picked} déjà coché{}", if picked > 1 { "s" } else { "" }) } else { String::new() };
        let info = escape(&format!(
            "{title} · {} · {signals} avec signal{state}{held}",
            quantity(hosts, "poste")
        ));
        let (x, y) = spread(pin.x, pin.y, &used);
        used.push((x, y));
        if !cluster {
            let place = p.get(key);
            let name = place.map(|v| if v.label.trim().is_empty() { &v.town } else { &v.label }).map(|v| text(v.trim())).unwrap_or_default();
            if !name.is_empty() {
                named.push((x, y, name));
            }
        }
        if (x - pin.x).abs() > 1. || (y - pin.y).abs() > 1. {
            let _ = write!(
                lines,
                r#"<line x1="{:.1}" x2="{x:.1}" y1="{:.1}" y2="{y:.1}" stroke="{color}" stroke-width="1.5"/><circle cx="{:.1}" cy="{:.1}" r="3" fill="{color}"/>"#,
                pin.x, pin.y, pin.x, pin.y
            );
        }
        let class = if cluster { "geo-cluster" } else { "geo-site" };
        let _ = write!(
            overlays,
            r#"<g class="{class}"{} data-map-pin="" role="button" tabindex="0" aria-pressed="{active}" aria-label="{info}" data-op="{op}" data-key="{}"><title>{info}</title>"#,
            if cluster {
                String::new()
            } else {
                object(key, &sites[key], p)
            },
            escape(key)
        );
        if cluster {
            let _ = write!(
                overlays,
                r#"<circle cx="{x:.1}" cy="{y:.1}" r="19" fill="{color}" opacity=".21"/>"#
            );
        }
        let size = |text: &str, standard| match text.chars().count() {
            0..=3 => standard,
            4..=5 => 10,
            _ => 8,
        };
        let _ = write!(
            overlays,
            r##"<path d="M{:.1} {:.1}{}" fill="{color}" stroke="#fff" stroke-width="2"/><text x="{x:.1}" y="{:.1}" font-size="{}" text-anchor="middle" font-weight="700" fill="#ffffff">{}</text><text x="{x:.1}" y="{:.1}" font-size="{}" text-anchor="middle" fill="#ffffff">{}</text>"##,
            x - 21.,
            y - 17.,
            look.outline,
            y - 2.,
            size(&label, 13),
            escape(&label),
            y + 11.,
            size(&detail, 11),
            escape(&detail)
        );
        if picked > 0 {
            let told = if picked > 999 { "999+".to_owned() } else { picked.to_string() };
            let wide = 9. + 5. * told.len() as f64;
            let _ = write!(
                overlays,
                r##"<g class="geo-badge"><rect x="{:.1}" y="{:.1}" width="{wide:.1}" height="14" rx="7" fill="#0b2c5c" stroke="#fff"/><text x="{:.1}" y="{:.1}" font-size="9" font-weight="700" text-anchor="middle" fill="#ffffff">{told}</text></g>"##,
                x + 24. - wide / 2., y - 25., x + 24., y - 14.6
            );
        }
        overlays.push_str("</g>");
    }
    // Le nom d’un lieu s’écrit sous son repère quand la place est libre. Sinon le survol le donne.
    let mut taken = used.clone();
    for (x, y, name) in named {
        let short = if name.chars().count() > 24 { name.chars().take(23).chain(['…']).collect() } else { name };
        let half = short.chars().count() as f64 * 2.8 + 4.;
        let free = (half + 4.0..636. - half).contains(&x) && y < 345.
            && used.iter().all(|(u, v)| (*u, *v) == (x, y) || (u - x).abs() > half + 23. || (v - y - 27.).abs() > 25.)
            && taken[used.len()..].iter().all(|(u, v)| (u - x).abs() > half + 32. || (v - y - 27.).abs() > 13.);
        if free {
            // Trois points suffisent pour que les noms du fond évitent aussi cette ligne.
            taken.extend([(x - half + 14., y + 27.), (x, y + 27.), (x + half - 14., y + 27.)]);
            let _ = write!(
                overlays,
                r#"<g class="geo-tag"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="14" rx="4"/><text x="{x:.1}" y="{:.1}" font-size="10" text-anchor="middle">{}</text></g>"#,
                x - half, y + 20., 2. * half, y + 30.4, escape(&short)
            );
        }
    }
    // Une grille de parallèles et méridiens, même loin des fonds embarqués.
    let nice = |span: f64| {
        let unit = 10f64.powf(span.log10().floor());
        if span >= 5. * unit {
            5. * unit
        } else if span >= 2. * unit {
            2. * unit
        } else {
            unit
        }
    };
    let grid = nice(130. / scale);
    let meridian = nice(130. / (scale * center.0.to_radians().cos().max(0.01))).min(180.);
    h.push_str(r#"<g class="geo-offline"><g class="geo-grid">"#);
    for i in -8..=8 {
        let lat = ((center.0 / grid).round() + f64::from(i)) * grid;
        let lon = ((center.1 / meridian).round() + f64::from(i)) * meridian;
        let (x, y) = anchor((lat, lon), center, scale);
        if (0.0..640.).contains(&x) && (lon - center.1).abs() < 180. {
            let _ = write!(h, r#"<line x1="{x:.1}" x2="{x:.1}" y1="0" y2="400"/>"#);
        }
        if (0.0..400.).contains(&y) && lat.abs() <= 90. {
            let _ = write!(h, r#"<line x1="0" x2="640" y1="{y:.1}" y2="{y:.1}"/>"#);
        }
    }
    h.push_str("</g>");
    fond::draw(
        h,
        regional,
        center,
        scale,
        |p| anchor(p, center, scale),
        &taken,
    );
    h.push_str("</g>");
    h.push_str(&lines);
    h.push_str(&overlays);
    h.push_str(r#"</g><g class="geo-compass"><circle cx="27" cy="27" r="20"/><path d="M21 29 L27 11 L33 29 L27 25 Z"/><text x="27" y="41" text-anchor="middle" font-size="11" font-weight="700">N</text></g>"#);
    let span = 85. * 111.195 / scale;
    let step = nice(span);
    let distance = if step >= 1. {
        format!("{step:.0} km")
    } else {
        format!("{:.1} m", step * 1000.)
    };
    let _ = write!(
        h,
        r#"<g class="geo-ruler"><rect x="10" y="364" width="620" height="28" rx="8"/><path d="M21,374v7h{:.1}v-7"/><text x="114" y="383">{distance}</text><text x="273" y="383" text-anchor="middle">{visible} / {total} sites</text><text x="618" y="383" text-anchor="end">{:.4}° / {:.4}°</text></g></svg><div role="status" data-map-tip="" class="geo-tip"></div></div>"#,
        85. * step / span,
        center.0,
        center.1
    );
    if visible == 0 {
        h.push_str("<small>Aucun site dans ce cadre. Revenez à la vue d’ensemble pour les retrouver.</small>");
    }
    Some(raster::Frame { center, scale })
}
