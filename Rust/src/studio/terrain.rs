//! Carte des sites de rattachement. Chaque filtre et chaque transfert vers
//! Postes ou Lots sont recalculés à partir des fiches de la révision active.
use super::{
    escape,
    locations::{self, Place},
};
use crate::insights::{reach, state, UPGRADE};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use super::analysis::fold;
use std::fmt::Write;

mod cause;
mod fiche;
mod figure;
mod fond;
mod map;
mod raster;
#[cfg(test)]
mod tests;

/// Point d’un lieu sur le fond local, avant de confirmer ses coordonnées.
pub(super) fn mini(h: &mut String, at: Point, old: Option<Point>) {
    map::mini(h, at, old);
}
type Places = BTreeMap<String, Place>;
type Sites = BTreeMap<String, Site>;
type Point = (f64, f64);
const MOTIVES: &[(&str, &str)] = &[
    ("", "Tous les postes"),
    ("attention", "Au moins un signal"),
    ("error", "Erreur WAPT"),
    ("audit", "Erreur d’audit"),
    ("update", UPGRADE),
    ("offline", "Hors ligne"),
    ("location", "Site à vérifier"),
];
const STALE: &str = "Ce site ne figure plus dans les résultats. Actualisez le parc.";
const HIDDEN: &str = "Le filtre de la carte masque ce site. Réinitialisez-le pour l’afficher.";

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
        status == UPGRADE,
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
    fn look(&self) -> &'static map::Look {
        if self.hosts.is_empty() {
            &map::EMPTY
        } else if self.counts[0] + self.counts[1] > 0 {
            &map::ERROR
        } else if self.attention > 0 {
            &map::SIGNAL
        } else {
            &map::CLEAR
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
/// Erreurs, mises à jour et postes hors ligne par site du relevé précédent, comptés par Supervision.
struct Base {
    stamp: String,
    total: usize,
    sites: BTreeMap<String, (usize, [Option<usize>; 3])>,
}
impl Base {
    fn read(v: &Value) -> Option<Self> {
        let n = |v: &Value| v.as_u64().filter(|n| *n <= 1_000_000).map(|n| n as usize);
        let mut sites = BTreeMap::new();
        for s in v["sites"].as_array().filter(|a| a.len() <= 300)? {
            if let Some(all) = n(&s[1]) {
                sites.insert(s[0].as_str()?.to_owned(), (all, [n(&s[2]), n(&s[3]), n(&s[4])]));
            }
        }
        let date = |s: &&str| s.len() == 19 && s.bytes().all(|b| b.is_ascii_digit() || b"/ :".contains(&b));
        let stamp = v["stamp"].as_str().filter(date)?;
        Some(Self { stamp: stamp.into(), total: n(&v["total"])?, sites })
    }
    /// Au-delà de 20 % d’écart sur l’effectif, le périmètre a changé, comme dans `resume.js`.
    fn differs(before: usize, after: usize) -> bool {
        before.abs_diff(after) * 5 > before.max(after)
    }
    fn change(&self, code: &str, hosts: usize, errors: usize) -> Option<i64> {
        let (all, [bad, ..]) = *self.sites.get(code)?;
        // Sans état connu ce jour-là, le site n’a pas de comparaison.
        bad.filter(|_| !Self::differs(all, hosts)).map(|bad| errors as i64 - bad as i64)
    }
}
#[derive(Default)]
pub struct State {
    reason: String,
    search: String,
    only_selected: bool,
    active: String,
    zoom: u8,
    center: String,
    pan: (i32, i32),
    layer: String,
    base: Option<Base>,
    cache: raster::Cache,
    batch: Option<cause::Batch>,
    /// Cadrages quittés, du plus ancien au dernier.
    trail: Vec<(u8, String, (i32, i32))>,
    /// Postes déjà cochés par site, quel que soit le filtre de la carte.
    picked: BTreeMap<String, usize>,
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

    /// Écart d’erreurs d’un site, sur tous ses postes. Un filtre de la carte fausserait l’effectif.
    fn change(&self, code: &str, site: &Site) -> Option<i64> {
        if !self.reason.is_empty() || self.only_selected || site.hosts.is_empty() {
            return None;
        }
        self.base.as_ref()?.change(code, site.hosts.len(), site.counts[0])
    }
    /// Filtre en place, tel que la fiche imprimée l’annonce.
    fn scope(&self, whole: &str) -> String {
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
            whole.into()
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
        // Carte d’une présentation : les postes reçus, sans filtre ni cadrage de l’écran Sites et carte.
        if op == "figure" {
            let fresh = Self { only_selected: true, ..Self::default() };
            return Ok(json!({"figure":figure::build(&fresh.group(hosts, selected, places), places)?}));
        }
        let mut key = field(input, "key");
        let background = field(input, "background");
        // La page renvoie ses nombres à chaque demande : un relevé neuf change la référence.
        self.base = Base::read(&input["base"]).filter(|b| !Base::differs(b.total, hosts.len()));
        if !background.is_empty()
            && (!matches!(background, "plan" | "photo")
                || !matches!(
                    op,
                    "background"
                        | "open"
                        | "step"
                        | "back"
                        | "batch"
                        | "sheet"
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
            self.zoom = 0;
            self.pan = (0, 0);
            self.trail.clear();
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
            self.trail.clear();
        }
        self.picked.clear();
        for h in selected.iter().filter_map(|&i| hosts.get(i)) {
            *self.picked.entry(code(h)).or_default() += 1;
        }
        let view = (self.zoom, self.center.clone(), self.pan);
        let mut out = json!({});
        // Un aperçu ne survit à aucun autre geste.
        let batch = self.batch.take();
        // Le voisin parmi les sites en signal, dans l’ordre de la liste. Après le dernier, le premier.
        let flagged = ranking.iter().copied().filter(|c| sites[*c].attention > 0).map(str::to_owned).collect::<Vec<_>>();
        if op == "step" {
            let n = flagged.len();
            let at = flagged.iter().position(|c| *c == self.active);
            let next = match (key, at) {
                (_, _) if n == 0 => return Err("Aucun site avec signal dans ce filtre.".into()),
                ("next", at) => at.map_or(0, |i| (i + 1) % n),
                ("prev", at) => at.map_or(n - 1, |i| (i + n - 1) % n),
                _ => return Err("Commande de carte inconnue.".into()),
            };
            key = &flagged[next];
        }
        match op {
            "open" | "filter" | "all" | "background" => (),
            "wide" => {
                self.zoom = 0;
                self.pan = (0, 0);
            }
            "back" => {
                (self.zoom, self.center, self.pan) = self.trail.pop().ok_or("Aucune vue précédente.")?;
            }
            "layer" if matches!(key, "status" | "attention" | "volume" | "worse") => {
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
            "site" | "sheet" | "step" => {
                let Some(site) = sites.get(key) else {
                    // Demandé depuis une autre vue, le site peut exister sans passer le filtre.
                    let known = places.contains_key(key) || hosts.iter().any(|h| code(h) == key);
                    return Err(if known { HIDDEN } else { STALE }.into());
                };
                if op == "sheet" {
                    out["sheet"] = fiche::build(key, site, hosts, places, &self.scope("Tous les postes du site"));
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
            "focusService" => {
                let (key, wanted) = key.split_once('/').ok_or(STALE)?;
                let indices = sites.get(key).ok_or(STALE)?.hosts.iter().copied()
                    .filter(|&i| !wanted.is_empty() && service(&hosts[i]) == wanted).collect::<Vec<_>>();
                if indices.is_empty() {
                    return Err("Aucun poste dans ce périmètre.".into());
                }
                out["focus"] = json!(indices);
                out["label"] = json!(format!("Site · {} · service {wanted}", label(key)));
            }
            "focusCause" => {
                let site = sites.get(key).ok_or(STALE)?;
                let cause = cause::dominant(site, hosts).ok_or("Aucune cause commune sur ce site.")?;
                out["focus"] = json!(cause.hosts);
                out["label"] = json!(format!("Site · {} · {}", label(key), cause.title));
            }
            "lotsFlags" => {
                let (kept, dropped, unknown) = cause::signals(&sites.get(key).ok_or(STALE)?.hosts, hosts);
                if kept.is_empty() {
                    return Err("Aucun poste avec signal sur ce site.".into());
                }
                out["message"] = json!(cause::told(kept.len(), dropped, unknown));
                out["focus"] = json!(kept);
                out["label"] = json!(format!("Site · {} · avec signal", label(key)));
                out["lots"] = json!(true);
            }
            "batch" if matches!(key, "signals" | "all") => {
                self.batch = Some(cause::Batch::new(key == "signals", &sites, hosts)?);
            }
            "batchGo" => {
                let batch = batch.ok_or("Revoyez d’abord l’aperçu du lot.")?;
                out["message"] = json!(batch.said());
                out["label"] = json!(if batch.signals { "Sites filtrés · avec signal" } else { "Sites filtrés" });
                out["focus"] = json!(batch.confirm(&sites, hosts)?);
                out["lots"] = json!(true);
            }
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
        // Un simple déplacement ne compte pas : « Vue précédente » défait un zoom ou un changement de site.
        if op != "back" && (self.zoom != view.0 || self.zoom > 0 && self.center != view.1) {
            self.trail.push(view);
            if self.trail.len() > 20 {
                self.trail.remove(0);
            }
        }
        let (html, frame) = self.render(&sites, &ranking, places, note, selected.len(), hosts);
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
    let intent = if matches!(op, "lots" | "lotsFlags" | "batch" | "batchGo") {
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
        hosts: &[Value],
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
        ] {
            let _ = write!(
                h,
                r#"<div class="ws-metric"><strong>{n}</strong><span>{title}</span></div>"#
            );
        }
        let absent: usize = sites.iter().filter(|(key, _)| coords(key, places).is_none()).map(|(_, site)| site.hosts.len()).sum();
        if absent > 0 {
            let _ = write!(h, r#"<div class="ws-metric"><button type="button" class="link" data-op="focusUnplaced" data-key="" title="Voir dans Postes" aria-label="Voir les postes hors carte ({absent})">{absent}</button><span>Postes hors carte</span></div>"#);
        } else {
            h.push_str(r#"<div class="ws-metric"><strong>0</strong><span>Postes hors carte</span></div>"#);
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
        if count > 0 && self.batch.is_none() {
            btn(&mut h, "batch", if alert > 0 { "signals" } else { "all" }, "Lot sur ces sites…", "outline");
        }
        h.push_str("</form></section>");
        if let Some(batch) = &self.batch {
            batch.render(&mut h, sites, rank, places, &self.scope("Tous les sites"));
        }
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
                ("worse", "Dégradation"),
            ] {
                let _ = write!(
                    h,
                    r#"<button type="button" class="link" data-op="layer" data-key="{key}" aria-pressed="{}">{title}</button>"#,
                    key == selected
                );
            }
            h.push_str(r#"</div><div class="ws-row geo-zoom">"#);
            if !self.trail.is_empty() {
                btn(&mut h, "back", "", "Vue précédente", "link");
            }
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
            if selected == "worse" {
                map::worse_legend(&mut h, self);
            } else {
                map::legend(&mut h);
            }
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
                r#"<div class="between"><span class="caps">Site actif</span>{}</div><h3>{}</h3><div class="between"><strong>{}</strong><span class="tag">{} à examiner</span></div><p>{}</p>"#,
                self.steps(sites, rank),
                escape(&description(c, places)),
                quantity(s.hosts.len(), "poste"),
                s.attention,
                s.reason()
            );
            h.push_str(&self.badge(c));
            if !s.hosts.is_empty() {
                let _ = write!(
                    h,
                    r#"<div class="geo-meter"><progress value="{}" max="{}" aria-label="Part des postes à examiner"></progress><b>{:.0} %</b></div>"#,
                    s.attention,
                    s.hosts.len(),
                    100. * s.attention as f64 / s.hosts.len() as f64
                );
            }
            if !s.hosts.is_empty() {
                cause::render(&mut h, self, c, s, hosts);
            }
            if let Some((a, b)) = coords(c, places) {
                let _ = write!(h, r#"<p class="mono">{a:.5}° · {b:.5}°</p>"#);
            }
            let mut services = s.services.iter().collect::<Vec<_>>();
            services.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            if !services.is_empty() {
                h.push_str(r#"<span class="caps">Principaux services</span><div class="ws-row">"#);
                for (k, v) in services.into_iter().take(6) {
                    let _ = write!(h, r#"<button type="button" class="soft geo-service" data-op="focusService" data-key="{}/{k}" title="Voir dans Postes" aria-label="Voir dans Postes · service {k} · {}">{k} · {v}</button>"#, escape(c), quantity(*v, "poste"));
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
                    btn(&mut h, "lotsFlags", c, "Lot signal seul", "soft");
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
                    r##"<strong>{} · {}</strong></div><svg class="ws-map" viewBox="0 0 500 8"><rect width="500" height="8" rx="4" fill="#d9e3f2"/><rect width="{:.2}" height="8" rx="4" fill="{}"/></svg>"##,
                    quantity(s.hosts.len(), "poste"),
                    s.look().caption(),
                    500. * s.hosts.len() as f64 / count.max(1) as f64,
                    s.look().color
                );
            }
            h.push_str("</details>");
        }
        h.push_str("</section></div></div>");
        (h, frame)
    }

    /// Postes du site déjà cochés dans Postes. Rien si aucun ne l’est.
    fn badge(&self, c: &str) -> String {
        self.picked.get(c).map_or_else(String::new, |n| {
            let s = if *n > 1 { "s" } else { "" };
            format!(r#"<span class="tag geo-picked" title="Déjà coché{s} dans Postes, sur tout le site">✓ {n} coché{s}</span>"#)
        })
    }
    /// Rang parmi les sites en signal, avec le précédent et le suivant.
    fn steps(&self, sites: &Sites, rank: &[&str]) -> String {
        let flagged = rank.iter().filter(|c| sites[**c].attention > 0).collect::<Vec<_>>();
        let at = flagged.iter().position(|c| **c == self.active);
        let mut h = String::new();
        if flagged.len() > usize::from(at.is_some()) {
            h.push_str(r#"<div class="ws-row geo-step" role="group" aria-label="Sites avec signal">"#);
            for (key, sign, title) in [("prev", "‹", "Site précédent avec signal"), ("next", "›", "Site suivant avec signal")] {
                if key == "next" {
                    let at = at.map_or("–".into(), |i| (i + 1).to_string());
                    let _ = write!(h, "<small>{at} sur {}</small>", flagged.len());
                }
                let _ = write!(h, r#"<button type="button" class="outline" data-op="step" data-key="{key}" aria-label="{title}" title="{title}">{sign}</button>"#);
            }
            h.push_str("</div>");
        }
        h
    }

    fn render_list(&self, h: &mut String, sites: &Sites, rank: &[&str], places: &Places) {
        if sites.is_empty() {
            h.push_str(r#"<p class="note">Aucun poste visible. Vérifiez le filtre ou actualisez le parc WAPT.</p>"#);
            return;
        }
        let scope = escape(&self.scope("Tous les sites"));
        let _ = write!(
            h,
            r#"<h3>Sites par priorité · {}</h3><small>Périmètre : {scope}</small><div class="ws-scroll"><table aria-label="Sites par priorité" data-perimeter="{scope}">"#,
            sites.len()
        );
        h.push_str(r#"<thead><tr><th>Site</th><th title="Rang des sites avec signal : le plus de postes avec signal d’abord, puis le plus de postes à égalité">Priorité</th><th>Postes</th><th>Avec signal</th><th class="tw-skip">Lot</th><th>Erreurs</th><th>Audit</th><th>À mettre à jour</th><th>Hors ligne</th><th>Site à vérifier</th></tr></thead><tbody>"#);
        for (at, &c) in rank.iter().enumerate() {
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
            h.push_str(&self.badge(c));
            // Les sites avec signal viennent en tête du classement : leur place est leur rang.
            if s.attention > 0 {
                let _ = write!(h, r#"</td><td title="{} avec signal, puis {}">{}"#, s.attention, quantity(s.hosts.len(), "poste"), at + 1);
            } else {
                h.push_str("</td><td>–");
            }
            if s.hosts.is_empty() {
                h.push_str("</td><td>0</td><td>0</td><td>–</td>");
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
