//! Carte des sites de rattachement. Chaque filtre et chaque transfert vers
//! Postes ou Lots sont recalculés à partir des fiches de la révision active.
use super::{
    escape,
    locations::{self, Place},
};
use crate::insights::{reach, state};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use super::analysis::fold;
use std::fmt::Write;

mod fiche;
mod fond;
mod map;
mod raster;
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
const HIDDEN: &str = "Le filtre de la carte masque ce site. Réinitialisez-le pour l’afficher.";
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
/// Code de service à trois caractères, ou rien.
fn service(h: &Value) -> String {
    let s = field(h, "serviceCode");
    if s.len() == 3 && s.bytes().all(|b| b.is_ascii_alphanumeric()) {
        s.to_ascii_uppercase()
    } else {
        String::new()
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
/// Site porté par une ligne, un repère ou la carte « Site actif ». Les nombres sont ceux du
/// filtre appliqué à la carte. Sans code WAPT, les postes d’un lieu ne sont pas connus et son
/// repère interne ne dit rien au technicien.
fn object(c: &str, s: &Site, p: &Places) -> String {
    let linked = !c.starts_with('@');
    let name = description(c, p);
    let name = match name.split_once(" · ") {
        Some((_, name)) if !linked => name,
        _ => &name,
    };
    super::target(&json!({
        "on": "site", "map": true, "code": c, "name": name,
        "hosts": linked.then_some(s.hosts.len()), "signals": linked.then_some(s.attention),
    }))
}
#[derive(Default)]
pub struct State {
    reason: String,
    search: String,
    only_selected: bool,
    active: String,
    page: usize,
    zoom: u8,
    center: String,
    pan: (i32, i32),
    layer: String,
    cache: raster::Cache,
}

impl State {
    fn group(&self, hosts: &[Value], selected: &[usize], places: &Places) -> Sites {
        let ids = selected.iter().copied().collect::<HashSet<_>>();
        let mut sites = Sites::new();
        // Déterminer le sens du code avant d’appliquer la sélection et les
        // motifs. Un site sans résultat ne doit pas élargir la recherche.
        let exact = !self.search.is_empty()
            && (places.contains_key(&self.search) || hosts.iter().any(|h| code(h) == self.search));
        let wanted = fold(&self.search);
        let matches_site = |c: &str| {
            if exact {
                c == self.search
            } else {
                self.search.is_empty()
                    || fold(&description(c, places)).contains(&wanted)
            }
        };
        for (i, h) in hosts.iter().enumerate() {
            if self.only_selected && !ids.contains(&i) {
                continue;
            }
            let c = code(h);
            let f = flags(h);
            if !accepts(&self.reason, f) {
                continue;
            }
            if !matches_site(&c)
                && (exact
                    || ![
                        "name",
                        "site",
                        "serviceCode",
                        "siteIssue",
                        "ouSite",
                        "siteOrigin",
                    ]
                    .iter()
                    .any(|k| fold(field(h, k)).contains(&wanted)))
            {
                continue;
            }
            let s = sites.entry(c).or_default();
            s.hosts.push(i);
            s.attention += usize::from(accepts("attention", f));
            for (count, b) in s.counts.iter_mut().zip(f) {
                *count += usize::from(b)
            }
            let service = service(h);
            if !service.is_empty() {
                *s.services.entry(service).or_default() += 1;
            }
        }
        if self.reason.is_empty() && !self.only_selected {
            for c in places.keys() {
                if matches_site(c) {
                    sites.entry(c.clone()).or_default();
                }
            }
        }
        sites
    }

    /// Filtre en place, tel que la fiche imprimée l’annonce.
    fn scope(&self) -> String {
        let mut parts = Vec::new();
        if let Some((_, title)) = MOTIVES[1..].iter().find(|(k, _)| *k == self.reason) {
            parts.push((*title).to_owned());
        }
        if !self.search.is_empty() {
            parts.push(format!("recherche « {} »", text(&self.search)));
        }
        if self.only_selected {
            parts.push("postes cochés".to_owned());
        }
        if parts.is_empty() {
            "Tous les postes du site".into()
        } else {
            format!("Filtre de la carte · {}", parts.join(" · "))
        }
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
    pub(super) fn update(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
        places: &Places,
        note: &str,
    ) -> Result<Value, String> {
        let op = field(input, "op");
        let key = field(input, "key");
        let background = field(input, "background");
        if !background.is_empty()
            && (!matches!(background, "plan" | "photo")
                || !matches!(
                    op,
                    "background"
                        | "previous"
                        | "next"
                        | "site"
                        | "zoom"
                        | "out"
                        | "wide"
                        | "pan"
                        | "layer"
                        | "filter"
                        | "all"
                ))
        {
            return Err("Fond de carte invalide.".into());
        }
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
            self.pan = (0, 0);
            if op == "all" {
                self.layer.clear();
            }
        }
        let sites = self.group(hosts, selected, places);
        let mut ranking = sites.keys().map(String::as_str).collect::<Vec<_>>();
        ranking.sort_by_key(|c| std::cmp::Reverse((sites[*c].attention, sites[*c].hosts.len())));
        if !sites.contains_key(&self.active) {
            self.active = ranking.first().copied().unwrap_or_default().into()
        }
        if !sites.contains_key(&self.center) || coords(&self.center, places).is_none() {
            self.zoom = 0;
            self.pan = (0, 0);
        }
        let mut out = json!({});
        match op {
            "open" | "filter" | "all" | "background" => (),
            "wide" => {
                self.zoom = 0;
                self.pan = (0, 0);
            }
            "layer" if matches!(key, "status" | "attention" | "volume") => {
                self.layer = key.into();
            }
            "out" => {
                self.zoom = self.zoom.saturating_sub(1);
                self.pan = if self.zoom == 0 {
                    (0, 0)
                } else {
                    (self.pan.0 / 5, self.pan.1 / 5)
                };
            }
            "pan" if self.zoom > 0 => {
                let delta = |s: &str| {
                    s.parse::<i32>()
                        .ok()
                        .filter(|v| (-640..=640).contains(v))
                        .ok_or("Déplacement de carte invalide.")
                };
                let (dx, dy) = key
                    .split_once(',')
                    .ok_or("Déplacement de carte invalide.")?;
                let limit = 640 * 5_i32.pow(self.zoom.into());
                self.pan = (
                    (self.pan.0 + delta(dx)?).clamp(-limit, limit),
                    (self.pan.1 + delta(dy)?).clamp(-limit, limit),
                );
            }
            "zoom" => {
                if !sites.contains_key(key) || coords(key, places).is_none() {
                    return Err(STALE.into());
                }
                self.center = key.into();
                self.active = key.into();
                self.zoom = (self.zoom + 1).min(3);
                self.pan = (0, 0);
            }
            "site" | "sheet" => {
                let Some(site) = sites.get(key) else {
                    // Demandé depuis une autre vue, le site peut exister sans passer le filtre.
                    let known = places.contains_key(key) || hosts.iter().any(|h| code(h) == key);
                    return Err(if known { HIDDEN } else { STALE }.into());
                };
                if op == "sheet" {
                    out["sheet"] = fiche::build(key, site, hosts, places, &self.scope());
                }
                self.active = key.into();
                if self.zoom > 0 && coords(key, places).is_some() {
                    self.center = key.into();
                    self.pan = (0, 0);
                }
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
            "focus" | "lots" => {
                let indices = &sites.get(key).ok_or(STALE)?.hosts;
                if indices.is_empty() {
                    return Err("Aucun poste dans ce périmètre.".into());
                }
                out["focus"] = json!(indices);
                out["label"] = json!(format!("Site · {}", label(key)));
                if op == "lots" {
                    out["lots"] = json!(true);
                }
            }
            _ => return Err("Commande de carte inconnue.".into()),
        }
        let (html, frame) = self.render(&sites, &ranking, places, note, selected.len());
        out["html"] = Value::String(html);
        if !background.is_empty() {
            out["background"] = frame
                .and_then(|f| self.cache.render(f, background))
                .unwrap_or(Value::Null);
        } else {
            self.cache = Default::default();
        }
        Ok(out)
    }
}

fn btn(h: &mut String, op: &str, key: &str, title: &str, class: &str) {
    let intent = if op == "lots" {
        r#" data-terrain="lots""#
    } else {
        ""
    };
    let _ = write!(
        h,
        r#"<button type="button" class="{class}" data-op="{op}"{intent} data-key="{}">{}</button>"#,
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
    ) -> (String, Option<raster::Frame>) {
        let mut frame = None;
        let located = rank.iter().filter(|c| coords(c, places).is_some()).count();
        let count: usize = sites.values().map(|s| s.hosts.len()).sum();
        let alert: usize = sites.values().map(|s| s.attention).sum();
        let mut h = String::from(
            r#"<div class="stack"><section class="card tint geo-tools"><div class="ws-grid">"#,
        );
        for (n, title) in [
            (count, "Postes du filtre"),
            (alert, "Avec signal"),
            (located, "Sites géolocalisés"),
            (sites.len() - located, "Groupes hors carte"),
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
        h.push_str("</form></section>");
        h.push_str(r#"<div class="ws-row geo-layers geo-modes" role="group" aria-label="Affichage des sites"><button type="button" class="link" data-map-tool="list" aria-pressed="true">Liste des sites</button><button type="button" class="link" data-map-tool="map" aria-pressed="false">Carte</button></div>"#);
        h.push_str(r#"<div class="geo-layout" data-atlas=""><section class="card geo-list">"#);
        self.render_list(&mut h, sites, rank, places);
        h.push_str("</section>");
        if located > 0 {
            let _ = write!(
                h,
                r#"<section class="card geo-view"><div class="between"><h3>Carte des sites · {located}</h3><div class="ws-row"><span class="geo-local">Hors ligne</span><button type="button" class="outline" aria-pressed="false" data-map-tool="expand">Agrandir la carte</button></div></div><div class="between"><div role="group" aria-label="Valeur affichée sur les repères" class="ws-row geo-layers">"#
            );
            let selected = if self.layer.is_empty() {
                "status"
            } else {
                self.layer.as_str()
            };
            for (key, title) in [
                ("status", "Sites"),
                ("volume", "Postes"),
                ("attention", "Avec signal"),
            ] {
                let _ = write!(
                    h,
                    r#"<button type="button" class="link" data-op="layer" data-key="{key}" aria-pressed="{}">{title}</button>"#,
                    key == selected
                );
            }
            h.push_str(r#"</div><div class="ws-row geo-zoom">"#);
            if self.zoom > 0 {
                btn(&mut h, "wide", "", "Vue d’ensemble", "link");
                h.push_str(r#"<button type="button" class="outline" data-op="out" data-key="" aria-label="Dézoomer" title="Dézoomer">−</button>"#);
            }
            let _ = write!(h, r#"<span class="caps">Zoom {}/3</span>"#, self.zoom);
            let target = if coords(&self.active, places).is_some() {
                Some(self.active.as_str())
            } else {
                rank.iter().copied().find(|c| coords(c, places).is_some())
            };
            if let Some(target) = target.filter(|_| self.zoom < 3) {
                let _ = write!(
                    h,
                    r#"<button type="button" class="outline" data-op="zoom" data-key="{}" aria-label="Zoom sur le site {}" title="Zoom sur le site {}">+</button>"#,
                    escape(target),
                    escape(target),
                    escape(target)
                );
            }
            h.push_str("</div></div>");
            frame = map::draw(&mut h, sites, places, self);
            h.push_str(r#"<div class="geo-legend"><span>Groupe</span><span>Erreur</span><span>Autre signal</span><span>Aucun signal</span><span>Sans poste</span></div>"#);
            let hint = if self.zoom == 0 {
                "Cliquez sur un groupe pour l’agrandir."
            } else {
                "Déplacez le fond par glisser ou avec les flèches."
            };
            let _ = write!(
                h,
                r#"<small>{hint} Les repères indiquent les sites de rattachement.</small><small class="geo-source">{} · {}</small>"#,
                escape(super::coast::CREDIT),
                fond::CREDIT
            );
            h.push_str("</section>");
        } else {
            h.push_str(r#"<section class="card geo-view geo-empty"><h3>Carte des sites</h3>"#);
            if places.values().any(|place| place.coords.is_some()) {
                h.push_str("<p>Aucun lieu géolocalisé dans ce filtre. Les coordonnées enregistrées sont conservées.</p>");
                btn(&mut h, "all", "", "Afficher tous les lieux", "soft");
            } else {
                if places.is_empty() {
                    h.push_str("<p>Aucun lieu chargé. Importez vos sites et confirmez les changements. Si vous avez changé de dossier portable, vérifiez le fichier WAPTEXT-Master.json à côté de l’exécutable.</p>");
                } else {
                    h.push_str("<p>Les lieux chargés n’ont pas de coordonnées. Complétez la latitude et la longitude pour afficher les repères.</p>");
                }
                h.push_str(r#"<div class="actions"><button type="button" class="gradient" data-view="Lieux">Sites et lieux</button><button type="button" class="outline" data-view="Pack">Configuration portable</button></div>"#);
            }
            h.push_str("</section>");
        }
        let current = sites.get(&self.active);
        let _ = write!(
            h,
            r#"<section class="card geo-info"{}>"#,
            current.map_or_else(String::new, |s| object(&self.active, s, places))
        );
        if let Some(s) = current {
            let c = &self.active;
            let _ = write!(
                h,
                r#"<span class="caps">Site actif</span><h3>{}</h3><div class="between"><strong>{}</strong><span class="tag">{} à examiner</span></div><p>{}</p>"#,
                escape(&description(c, places)),
                quantity(s.hosts.len(), "poste"),
                s.attention,
                s.reason()
            );
            if !s.hosts.is_empty() {
                let _ = write!(
                    h,
                    r#"<div class="geo-meter"><progress value="{}" max="{}" aria-label="Part des postes à examiner"></progress><b>{:.0} %</b></div>"#,
                    s.attention,
                    s.hosts.len(),
                    100. * s.attention as f64 / s.hosts.len() as f64
                );
            }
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
                btn(&mut h, "lots", c, "Préparer un lot", "soft");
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
            btn(&mut h, "sheet", c, "Imprimer la fiche", "outline");
            h.push_str("</div><p>Un même poste peut cumuler plusieurs motifs. Les compteurs de postes sont dédoublonnés par fiche.</p>");
        } else {
            h.push_str("<h3>Site actif</h3><p>Choisissez un site sur la carte ou dans le tableau pour examiner ses postes.</p>")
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
        let _ = write!(
            h,
            "<small>{} sans coordonnées · {} sans site identifié</small><small>{}</small>",
            quantity(unplaced, "site"),
            quantity(unknown, "poste"),
            escape(note)
        );
        if located == 0 && !sites.is_empty() {
            h.push_str("<details><summary>Répartition des postes</summary>");
            for &c in rank.iter().take(6) {
                let s = &sites[c];
                let _ = write!(
                    h,
                    r#"<div class="between"{}>"#,
                    object(c, s, places)
                );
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
            h.push_str("</details>");
        }
        h.push_str("</section></div></div>");
        (h, frame)
    }

    fn render_list(&mut self, h: &mut String, sites: &Sites, rank: &[&str], places: &Places) {
        if sites.is_empty() {
            h.push_str(r#"<p class="note">Aucun poste visible. Vérifiez le filtre ou actualisez le parc WAPT.</p>"#);
            return;
        }
        let pages = rank.len().div_ceil(PAGE).max(1);
        self.page = self.page.min(pages - 1);
        let _ = write!(
            h,
            r#"<div class="between"><h3>Sites par priorité · {}</h3><div class="ws-row">"#,
            sites.len()
        );
        if self.page > 0 {
            btn(h, "previous", "", "Précédente", "outline")
        }
        let _ = write!(h, "<span>Page {} sur {pages}</span>", self.page + 1);
        if self.page + 1 < pages {
            btn(h, "next", "", "Suivante", "outline")
        }
        h.push_str(r#"</div></div><div class="ws-scroll"><table><thead><tr><th>Site</th><th>Postes</th><th>Avec signal</th><th>Lot</th><th>Erreurs</th><th>Audit</th><th>Mises à jour</th><th>Hors ligne</th><th>Site à vérifier</th></tr></thead><tbody>"#);
        for &c in rank.iter().skip(self.page * PAGE).take(PAGE) {
            let s = &sites[c];
            let active = self.active == c;
            let _ = write!(
                h,
                "<tr{}{}><td>",
                if active { r#" class="geo-current""# } else { "" },
                object(c, s, places)
            );
            btn(
                h,
                "site",
                c,
                &description(c, places),
                if active { "soft" } else { "link" },
            );
            if s.hosts.is_empty() {
                h.push_str("</td><td>0</td><td>0</td><td>—</td>");
            } else {
                let key = escape(c);
                let name = escape(label(c));
                let _ = write!(
                    h,
                    r#"</td><td><button class="link" type="button" data-op="focus" data-key="{key}" aria-label="Voir dans Postes · {name}" title="Voir dans Postes">{}</button></td><td>"#,
                    s.hosts.len()
                );
                if s.attention > 0 {
                    let _ = write!(
                        h,
                        r#"<button class="soft geo-signals" type="button" data-op="focusFlags" data-key="{key}" aria-label="Examiner les signaux · {name}" title="{}">{}</button>"#,
                        escape(&s.reason()),
                        s.attention
                    );
                } else {
                    h.push('0');
                }
                let _ = write!(
                    h,
                    r#"</td><td><button class="outline" type="button" data-op="lots" data-terrain="lots" data-key="{key}" aria-label="Préparer un lot · {name}" title="Préparer un lot">Lot</button></td>"#
                );
            }
            for n in s.counts {
                let _ = write!(h, "<td>{n}</td>");
            }
            h.push_str("</tr>");
        }
        h.push_str("</tbody></table></div>");
    }
}
