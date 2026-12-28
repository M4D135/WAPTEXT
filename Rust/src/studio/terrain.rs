//! Tournées locales. Les seuls éléments mémorisés entre deux relevés sont
//! des codes de site et les filtres. Ni coordonnées ni postes ne sont figés.
use super::{
    escape,
    locations::{self, Place},
};
use crate::insights::{reach, state};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

mod map;
#[cfg(test)]
mod tests;

type Places = BTreeMap<String, Place>;
type Sites = BTreeMap<String, Site>;
type Point = (f64, f64);
const MOTIVES: &[(&str, &str)] = &[
    ("", "Tous les postes"),
    ("attention", "Au moins un signal"),
    ("error", "Erreur WAPT"),
    ("audit", "Erreur d’audit"),
    ("update", "Mise à jour"),
    ("offline", "Hors ligne"),
    ("location", "Site à vérifier"),
];
const STALE: &str = "Ce site ne figure plus dans les résultats. Actualisez le parc.";
const PAGE: usize = 25;

fn quantity(n: usize, item: &str) -> String {
    format!("{n} {item}{}", if n > 1 { "s" } else { "" })
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default().trim()
}
fn code(h: &Value) -> String {
    let s = field(h, "businessSite");
    if (1..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) {
        s.to_ascii_uppercase()
    } else {
        "?".into()
    }
}
fn label(c: &str) -> &str {
    if c == "?" {
        "À identifier"
    } else {
        c
    }
}
fn text(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(128).collect()
}
fn description(c: &str, p: &Places) -> String {
    let mut parts = vec![label(c).to_string()];
    if let Some(place) = p.get(c) {
        for v in [&place.label, &place.town] {
            let value = text(v.trim());
            if !value.is_empty() && !parts.contains(&value) {
                parts.push(value)
            }
        }
    }
    parts.join(" · ")
}
fn coords(c: &str, p: &Places) -> Option<Point> {
    if c == "?" {
        return None;
    }
    p.get(c)?
        .coords
        .filter(|(lat, lon)| (-90.0..=90.0).contains(lat) && (-180.0..=180.0).contains(lon))
}
fn distance((a, b): Point, (c, d): Point) -> f64 {
    let h = ((c - a).to_radians() / 2.0).sin().powi(2)
        + a.to_radians().cos() * c.to_radians().cos() * ((d - b).to_radians() / 2.0).sin().powi(2);
    12742.0 * h.clamp(0., 1.).sqrt().asin()
}
fn km(n: f64) -> String {
    format!("{n:.1} km").replace('.', ",")
}
fn flags(h: &Value) -> [bool; 5] {
    let status = state(&h["status"], false);
    [
        status == "Erreur",
        state(&h["audit"], true) == "Erreur",
        status == "Mise à jour",
        reach(&h["reachable"]) == "Hors ligne",
        !field(h, "siteIssue").is_empty() || code(h) == "?",
    ]
}
fn accepts(key: &str, f: [bool; 5]) -> bool {
    match key {
        "" => true,
        "attention" => f.iter().any(|v| *v),
        _ => MOTIVES[2..].iter().zip(f).any(|((k, _), b)| *k == key && b),
    }
}
#[derive(Default)]
struct Site {
    hosts: Vec<usize>,
    counts: [usize; 5],
    attention: usize,
    services: BTreeMap<String, usize>,
}
impl Site {
    fn reason(&self) -> String {
        let reasons = self
            .counts
            .iter()
            .zip(&MOTIVES[2..])
            .filter(|(n, _)| **n > 0)
            .map(|(n, (_, title))| format!("{title} {n}"))
            .collect::<Vec<_>>();
        if reasons.is_empty() {
            "Aucun signal".into()
        } else {
            reasons.join(" · ")
        }
    }
    fn color(&self) -> &'static str {
        if self.counts[0] + self.counts[1] > 0 {
            "#c03967"
        } else if self.attention > 0 {
            "#af650f"
        } else {
            "#08796d"
        }
    }
}
#[derive(Default)]
pub struct State {
    reason: String,
    search: String,
    only_selected: bool,
    route: Vec<String>,
    previous_order: Option<Vec<String>>,
    active: String,
    page: usize,
    zoom: u8,
    center: String,
}

impl State {
    fn group(&self, hosts: &[Value], selected: &[usize], places: &Places) -> Sites {
        let ids = selected.iter().copied().collect::<HashSet<_>>();
        let mut sites = Sites::new();
        for (i, h) in hosts.iter().enumerate() {
            if self.only_selected && !ids.contains(&i) {
                continue;
            }
            let c = code(h);
            let f = flags(h);
            if !accepts(&self.reason, f) {
                continue;
            }
            if !self.search.is_empty()
                && !description(&c, places)
                    .to_uppercase()
                    .contains(&self.search)
                && ![
                    "name",
                    "site",
                    "serviceCode",
                    "siteIssue",
                    "ouSite",
                    "siteOrigin",
                ]
                .iter()
                .any(|k| field(h, k).to_uppercase().contains(&self.search))
            {
                continue;
            }
            let s = sites.entry(c).or_default();
            s.hosts.push(i);
            s.attention += usize::from(accepts("attention", f));
            for (count, b) in s.counts.iter_mut().zip(f) {
                *count += usize::from(b)
            }
            let service = field(h, "serviceCode");
            if service.len() == 3 && service.bytes().all(|b| b.is_ascii_alphanumeric()) {
                *s.services.entry(service.to_ascii_uppercase()).or_default() += 1;
            }
        }
        if self.reason.is_empty() && !self.only_selected {
            for c in places.keys() {
                if self.search.is_empty()
                    || description(c, places).to_uppercase().contains(&self.search)
                {
                    sites.entry(c.clone()).or_default();
                }
            }
        }
        sites
    }

    pub fn run(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
    ) -> Result<Value, String> {
        let (places, note) = locations::load(hosts);
        self.update(input, hosts, selected, &places, &note)
    }
    fn update(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
        places: &Places,
        note: &str,
    ) -> Result<Value, String> {
        let op = field(input, "op");
        let key = field(input, "key");
        if op == "filter" || op == "all" {
            let reason = if op == "all" {
                ""
            } else {
                field(input, "reason")
            };
            if !MOTIVES.iter().any(|(k, _)| *k == reason) {
                return Err("Motif inconnu.".into());
            }
            self.reason = reason.into();
            self.search = if op == "all" {
                String::new()
            } else {
                field(input, "search")
                    .chars()
                    .take(80)
                    .collect::<String>()
                    .to_uppercase()
            };
            self.only_selected = op == "filter" && field(input, "selection") == "1";
            self.page = 0;
            self.zoom = 0;
        }
        let sites = self.group(hosts, selected, places);
        let mut ranking = sites.keys().map(String::as_str).collect::<Vec<_>>();
        ranking.sort_by_key(|c| std::cmp::Reverse((sites[*c].attention, sites[*c].hosts.len())));
        if !sites.contains_key(&self.active) {
            self.active = ranking.first().copied().unwrap_or_default().into()
        }
        if !sites.contains_key(&self.center) || coords(&self.center, places).is_none() {
            self.zoom = 0
        }
        let mut out = json!({});
        match op {
            "open" | "filter" | "all" => (),
            "wide" => self.zoom = 0,
            "zoom" => {
                if !sites.contains_key(key) || coords(key, places).is_none() {
                    return Err(STALE.into());
                }
                self.center = key.into();
                self.active = key.into();
                self.zoom = (self.zoom + 1).min(3);
            }
            "site" | "add" => {
                if !sites.contains_key(key) {
                    return Err(STALE.into());
                }
                if op == "add" {
                    if key == "?" {
                        return Err("Identifiez le site avant de préparer une étape.".into());
                    }
                    if !self.route.iter().any(|k| k == key) {
                        self.previous_order = None;
                        self.route.push(key.into())
                    }
                }
                self.active = key.into();
                if self.zoom > 0 && coords(key, places).is_some() {
                    self.center = key.into()
                }
            }
            "remove" | "up" | "down" => {
                let i = self.route.iter().position(|k| k == key).ok_or(STALE)?;
                self.previous_order = None;
                match op {
                    "up" if i > 0 => self.route.swap(i, i - 1),
                    "down" if i + 1 < self.route.len() => self.route.swap(i, i + 1),
                    "remove" => {
                        self.route.remove(i);
                    }
                    _ => (),
                }
            }
            "nearest" => self.nearest(places)?,
            "restoreOrder" => {
                self.route = self
                    .previous_order
                    .take()
                    .ok_or("Aucun ordre à restaurer.")?;
            }
            "focusUnplaced" | "focusFlags" => {
                let indices = if op == "focusUnplaced" {
                    sites
                        .iter()
                        .filter(|(k, _)| coords(k, places).is_none())
                        .flat_map(|(_, s)| s.hosts.iter().copied())
                        .collect::<Vec<_>>()
                } else {
                    sites
                        .get(key)
                        .ok_or(STALE)?
                        .hosts
                        .iter()
                        .copied()
                        .filter(|&i| accepts("attention", flags(&hosts[i])))
                        .collect::<Vec<_>>()
                };
                if indices.is_empty() {
                    return Err("Aucun poste dans ce périmètre.".into());
                }
                out["focus"] = json!(indices);
                out["label"] = if op == "focusUnplaced" {
                    json!("Hors carte · périmètre filtré")
                } else {
                    json!(format!("Site · {} · avec signal", label(key)))
                };
            }
            "next" => self.page = self.page.saturating_add(1),
            "previous" => self.page = self.page.saturating_sub(1),
            "focus" | "route" => {
                let indices = if op == "route" {
                    self.route
                        .iter()
                        .filter_map(|c| sites.get(c))
                        .flat_map(|s| s.hosts.iter().copied())
                        .collect::<Vec<_>>()
                } else {
                    sites.get(key).ok_or(STALE)?.hosts.clone()
                };
                if indices.is_empty() {
                    return Err("Aucun poste dans ce périmètre.".into());
                }
                out["focus"] = json!(indices);
                out["label"] = json!(if op == "route" {
                    "Tournée · périmètre filtré".into()
                } else {
                    format!("Site · {}", label(key))
                });
            }
            "export" => {
                if !self.route.iter().any(|k| sites.contains_key(k)) {
                    return Err("Ajoutez une étape avec des postes visibles.".into());
                }
                out["export"] = json!(self.export(hosts, &sites, places));
            }
            _ => return Err("Commande de tournée inconnue.".into()),
        }
        out["html"] = Value::String(self.render(&sites, &ranking, places, note, selected.len()));
        Ok(out)
    }
    // Heuristique de proximité. Conserver le départ choisi et ne jamais
    // substituer une coordonnée quand le référentiel est incomplet.
    fn nearest(&mut self, places: &Places) -> Result<(), String> {
        if self.route.len() < 3 || self.route.iter().any(|c| coords(c, places).is_none()) {
            return Err(
                "Indiquez les coordonnées des étapes et choisissez au moins trois sites.".into(),
            );
        }
        let before = self.route.clone();
        let mut points = self
            .route
            .iter()
            .filter_map(|c| coords(c, places))
            .collect::<Vec<_>>();
        let length = |path: &[Point]| path.windows(2).map(|p| distance(p[0], p[1])).sum::<f64>();
        let original = length(&points);
        for i in 1..self.route.len() {
            let from = points[i - 1];
            if let Some(next) = (i..points.len())
                .min_by(|&a, &b| distance(from, points[a]).total_cmp(&distance(from, points[b])))
            {
                self.route.swap(i, next);
                points.swap(i, next);
            }
        }
        // Un plus proche voisin peut être moins bon que la tournée manuelle.
        // Optimisation locale 2-opt ouverte, bornée aux lieux du référentiel.
        for _ in 0..4 {
            let mut changed = false;
            for i in 1..points.len() - 1 {
                for j in i + 1..points.len() {
                    let end = points.get(j + 1);
                    let old = distance(points[i - 1], points[i])
                        + end.map_or(0., |&q| distance(points[j], q));
                    let new = distance(points[i - 1], points[j])
                        + end.map_or(0., |&q| distance(points[i], q));
                    if new + 1e-8 < old {
                        points[i..=j].reverse();
                        self.route[i..=j].reverse();
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        if length(&points) + 1e-8 < original {
            self.previous_order = Some(before);
        } else {
            self.route = before;
        }
        Ok(())
    }
    fn length(&self, places: &Places) -> String {
        if self.route.len() < 2 {
            return "Départ à définir ou étape unique".into();
        }
        let mut n = 0.;
        for pair in self.route.windows(2) {
            let (Some(a), Some(b)) = (coords(&pair[0], places), coords(&pair[1], places)) else {
                return "Trajet incomplet · coordonnées manquantes".into();
            };
            n += distance(a, b);
        }
        format!("{} à vol d’oiseau · aller simple", km(n))
    }
    fn export(&self, hosts: &[Value], sites: &Sites, places: &Places) -> String {
        let reason = MOTIVES
            .iter()
            .find(|p| p.0 == self.reason)
            .map_or("Tous les postes", |p| p.1);
        let mut out = format!(
            "WAPTEXT · Feuille de tournée\r\n{}\r\nMotif · {} · {}{}\r\n",
            self.length(places),
            reason,
            if self.only_selected {
                "sélection WAPT"
            } else {
                "parc WAPT"
            },
            if self.search.is_empty() {
                ""
            } else {
                " · recherche active"
            }
        );
        for (i, c) in self.route.iter().enumerate() {
            let _ = write!(out, "\r\n{}. {}\r\n", i + 1, description(c, places));
            if let Some((lat, lon)) = coords(c, places) {
                let _ = write!(out, "Latitude {lat:.5} · Longitude {lon:.5}\r\n");
            }
            let Some(s) = sites.get(c) else {
                out.push_str("Hors filtre ou absent du relevé.\r\n");
                continue;
            };
            let _ = write!(
                out,
                "{} · {}\r\n",
                quantity(s.hosts.len(), "poste"),
                s.reason()
            );
            for &idx in &s.hosts {
                let h = &hosts[idx];
                let reasons = MOTIVES[2..]
                    .iter()
                    .zip(flags(h))
                    .filter_map(|((_, v), b)| b.then_some(*v))
                    .collect::<Vec<_>>();
                let pc = text(field(h, "name"));
                let _ = write!(
                    out,
                    "[ ] {} · {}\r\n",
                    if pc.is_empty() { "Nom manquant" } else { &pc },
                    if reasons.is_empty() {
                        "Aucun signal".into()
                    } else {
                        reasons.join(", ")
                    }
                );
            }
        }
        out
    }
}

fn btn(h: &mut String, op: &str, key: &str, title: &str, class: &str) {
    let _ = write!(
        h,
        r#"<button type="button" class="{class}" data-op="{op}" data-key="{}">{}</button>"#,
        escape(key),
        escape(title)
    );
}

impl State {
    fn render(
        &mut self,
        sites: &Sites,
        rank: &[&str],
        places: &Places,
        note: &str,
        selected: usize,
    ) -> String {
        let located = rank.iter().filter(|c| coords(c, places).is_some()).count();
        let count: usize = sites.values().map(|s| s.hosts.len()).sum();
        let alert: usize = sites.values().map(|s| s.attention).sum();
        let mut h =
            String::from(r#"<div class="stack"><section class="card tint"><div class="ws-grid">"#);
        for (n, title) in [
            (count, "Postes du filtre"),
            (alert, "Avec signal"),
            (located, "Sites géolocalisés"),
            (self.route.len(), "Étapes retenues"),
        ] {
            let _ = write!(
                h,
                r#"<div class="ws-metric"><strong>{n}</strong><span>{title}</span></div>"#
            );
        }
        let _ = write!(
            h,
            r#"</div><form class="ws-row"><label class="field fill"><span>Site, commune, service ou poste</span><input type="search" name="search" maxlength="80" placeholder="Rechercher…" value="{}"></label><label class="field"><span>Motif d’intervention</span><select name="reason">"#,
            escape(&self.search)
        );
        for &(k, v) in MOTIVES {
            let _ = write!(
                h,
                r#"<option value="{k}"{}>{v}</option>"#,
                if k == self.reason { " selected" } else { "" }
            );
        }
        let _ = write!(
            h,
            r#"</select></label><label class="check"><input type="checkbox" name="selection" value="1"{}>Sélection ({selected})</label>"#,
            if self.only_selected { " checked" } else { "" }
        );
        btn(&mut h, "filter", "", "Appliquer", "gradient");
        btn(&mut h, "all", "", "Réinitialiser", "link");
        h.push_str(r#"</form></section><div class="ws-pair"><section class="card">"#);
        if located > 0 {
            let _ = write!(h, "<h3>Carte des sites · {located}</h3>");
            map::draw(&mut h, sites, places, self);
            let _ = write!(h, "<p>{}</p>", escape(super::coast::CREDIT));
            h.push_str("<p>× · agrandir le groupe. Gris · lieu sans poste. Rose · erreur. Ocre · autre signal. Vert · aucun signal. Les traits bleus relient les étapes visibles.</p>");
            h.push_str(r#"<div class="ws-row">"#);
            if self.zoom > 0 {
                btn(&mut h, "wide", "", "Vue d’ensemble", "outline")
            }
            if self.zoom < 3 && coords(&self.active, places).is_some() {
                btn(
                    &mut h,
                    "zoom",
                    &self.active,
                    "Zoom sur le site actif",
                    "soft",
                )
            }
            h.push_str("</div>");
        } else if sites.is_empty() {
            h.push_str(r#"<p class="note">Aucun poste visible. Vérifiez le filtre ou actualisez le parc WAPT.</p>"#);
        } else {
            h.push_str("<h3>Répartition des postes</h3>");
            for &c in rank.iter().take(6) {
                let s = &sites[c];
                h.push_str(r#"<div class="between">"#);
                btn(
                    &mut h,
                    "site",
                    c,
                    &description(c, places),
                    if self.active == c { "soft" } else { "link" },
                );
                let _ = write!(
                    h,
                    r##"<strong>{}</strong></div><svg class="ws-map" viewBox="0 0 500 8"><rect width="500" height="8" rx="4" fill="#d9e3f2"/><rect width="{:.2}" height="8" rx="4" fill="{}"/></svg>"##,
                    quantity(s.hosts.len(), "poste"),
                    500. * s.hosts.len() as f64 / count.max(1) as f64,
                    s.color()
                );
            }
        }
        let absent: usize = sites
            .iter()
            .filter(|(key, _)| coords(key, places).is_none())
            .map(|(_, site)| site.hosts.len())
            .sum();
        if absent > 0 {
            btn(
                &mut h,
                "focusUnplaced",
                "",
                &format!("Voir les postes hors carte ({absent})"),
                "outline",
            );
        }
        let unknown = sites.get("?").map_or(0, |s| s.hosts.len());
        let unplaced = sites.len() - located - usize::from(sites.contains_key("?"));
        let _=write!(h,"<p>{} sans coordonnées · {} sans site identifié</p><p>{}</p></section><section class=\"card\">",quantity(unplaced,"site"),quantity(unknown,"poste"),escape(note));
        if let Some(s) = sites.get(&self.active) {
            let c = &self.active;
            let _ = write!(
                h,
                r#"<span class="caps">Site actif</span><h3>{}</h3><div class="between"><strong>{}</strong><span class="tag">{} à examiner</span></div><p>{}</p>"#,
                escape(&description(c, places)),
                quantity(s.hosts.len(), "poste"),
                s.attention,
                s.reason()
            );
            if let Some((a, b)) = coords(c, places) {
                let _ = write!(h, r#"<p class="mono">{a:.5}° · {b:.5}°</p>"#);
            }
            let mut services = s.services.iter().collect::<Vec<_>>();
            services.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            if !services.is_empty() {
                h.push_str(r#"<span class="caps">Principaux services</span><div class="ws-row">"#);
                for (k, v) in services.into_iter().take(6) {
                    let _ = write!(h, r#"<span class="tag">{k} · {v}</span>"#);
                }
                h.push_str("</div>");
            }
            if c.starts_with('@') {
                h.push_str(r#"<p class="note">Lieu du référentiel sans code WAPT associé. Aucun rattachement automatique.</p>"#)
            }
            h.push_str(r#"<div class="ws-row">"#);
            if !s.hosts.is_empty() {
                btn(&mut h, "focus", c, "Voir dans Postes", "gradient");
                if s.attention > 0 {
                    btn(
                        &mut h,
                        "focusFlags",
                        c,
                        &format!("Examiner les signaux ({})", s.attention),
                        "outline",
                    );
                }
            }
            if c != "?" {
                if self.route.contains(c) {
                    btn(&mut h, "remove", c, "Retirer de la tournée", "outline")
                } else {
                    btn(&mut h, "add", c, "Ajouter à la tournée", "soft")
                }
            }
            h.push_str("</div><p>Un même poste peut cumuler plusieurs motifs. Les compteurs de postes sont dédoublonnés par fiche.</p>");
        } else {
            h.push_str("<h3>Site actif</h3><p>Choisissez un site dans le tableau pour constituer la tournée.</p>")
        }
        h.push_str("</section></div>");
        if !self.route.is_empty() {
            self.basket(&mut h, sites, places)
        }
        let pages = rank.len().div_ceil(PAGE).max(1);
        self.page = self.page.min(pages - 1);
        let _ = write!(
            h,
            r#"<section class="card"><div class="between"><h3>Sites par priorité · {}</h3><div class="ws-row">"#,
            sites.len()
        );
        if self.page > 0 {
            btn(&mut h, "previous", "", "Précédente", "outline")
        }
        let _ = write!(h, "<span>Page {} sur {pages}</span>", self.page + 1);
        if self.page + 1 < pages {
            btn(&mut h, "next", "", "Suivante", "outline")
        }
        h.push_str(r#"</div></div><div class="ws-scroll"><table><thead><tr><th>Site</th><th>Postes</th><th>Avec signal</th><th>Erreurs</th><th>Audit</th><th>Mises à jour</th><th>Hors ligne</th><th>Site à vérifier</th><th>Tournée</th></tr></thead><tbody>"#);
        for &c in rank.iter().skip(self.page * PAGE).take(PAGE) {
            let s = &sites[c];
            h.push_str("<tr><td>");
            btn(
                &mut h,
                "site",
                c,
                &description(c, places),
                if self.active == c { "soft" } else { "link" },
            );
            let _ = write!(h, "</td><td>{}</td><td>{}</td>", s.hosts.len(), s.attention);
            for n in s.counts {
                let _ = write!(h, "<td>{n}</td>");
            }
            h.push_str("<td>");
            if c == "?" {
                btn(&mut h, "focus", c, "Identifier", "outline")
            } else if self.route.iter().any(|k| k == c) {
                btn(&mut h, "remove", c, "Retirer", "link")
            } else {
                btn(&mut h, "add", c, "Ajouter", "outline")
            }
            h.push_str("</td></tr>");
        }
        h.push_str("</tbody></table></div></section></div>");
        h
    }

    fn basket(&self, h: &mut String, sites: &Sites, places: &Places) {
        let n: usize = self
            .route
            .iter()
            .filter_map(|c| sites.get(c))
            .map(|s| s.hosts.len())
            .sum();
        let _ = write!(
            h,
            r#"<section class="card"><div class="between"><h3>Ma tournée · {}</h3><span class="tag">{}</span></div><p>Les étapes restent en mémoire pendant la session. Le tableau et la feuille de route reprennent les postes du filtre actuel.</p>"#,
            quantity(self.route.len(), "étape"),
            self.length(places)
        );
        for (i, c) in self.route.iter().enumerate() {
            let _ = write!(
                h,
                r#"<div class="between"><strong>{}. {}</strong><div class="ws-row">"#,
                i + 1,
                escape(&description(c, places))
            );
            if i > 0 {
                let leg = coords(&self.route[i - 1], places)
                    .zip(coords(c, places))
                    .map(|(a, b)| km(distance(a, b)))
                    .unwrap_or_else(|| "Distance inconnue".into());
                let _ = write!(h, r#"<small>{leg}</small>"#);
            }
            if let Some(s) = sites.get(c) {
                if s.hosts.is_empty() {
                    h.push_str("<span>Lieu sans poste</span>")
                } else {
                    btn(h, "focus", c, &quantity(s.hosts.len(), "poste"), "soft")
                }
            } else {
                h.push_str("<span>Hors filtre ou absent</span>")
            }
            if i > 0 {
                btn(h, "up", c, "Monter", "outline")
            }
            if i + 1 < self.route.len() {
                btn(h, "down", c, "Descendre", "outline")
            }
            btn(h, "remove", c, "Retirer", "link");
            h.push_str("</div></div>");
        }
        h.push_str(r#"<div class="ws-row">"#);
        if self.route.len() > 2 && self.route.iter().all(|c| coords(c, places).is_some()) {
            btn(
                h,
                "nearest",
                "",
                "Ordre par proximité depuis le départ",
                "outline",
            )
        }
        if self.previous_order.is_some() {
            btn(h, "restoreOrder", "", "Restaurer mon ordre", "outline");
        }
        if n > 0 {
            btn(h, "route", "", &format!("Voir dans Postes ({n})"), "soft")
        }
        if self.route.iter().any(|k| sites.contains_key(k)) {
            btn(
                h,
                "export",
                "",
                "Enregistrer la feuille de route",
                "gradient",
            )
        }
        h.push_str("</div></section>");
    }
}
