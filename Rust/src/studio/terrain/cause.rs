//! Ce qui domine sur un site, sa tendance entre deux relevés et les lots de ses postes en signal.
//! Un signal garde ici le sens de la carte : ses nombres et ceux de la liste sont les mêmes.
use super::*;

pub(super) struct Cause {
    pub title: String,
    pub hosts: Vec<usize>,
}
/// Sans relevé étendu, aucun poste ne porte de liste : les paquets sont inconnus, pas absents.
pub(super) fn read(hosts: &[Value]) -> bool {
    hosts.iter().any(|h| h["failing"].is_array())
}
/// Motif partagé par au moins deux postes et un tiers de ceux à traiter. Un paquet en erreur dit
/// mieux que « Erreur WAPT » ce qu’il faut corriger. Des postes éteints ne cachent jamais une cause
/// qui se corrige : ils ne dominent que si rien d’autre ne le fait.
pub(super) fn dominant(site: &Site, hosts: &[Value]) -> Option<Cause> {
    let mut packages = BTreeMap::<String, Cause>::new();
    let mut motives: [Vec<usize>; 5] = Default::default();
    let (mut fixable, mut named) = (0, false);
    for &i in &site.hosts {
        let mut names = hosts[i]["failing"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by_key(|n| n.to_lowercase());
        for name in &names {
            packages
                .entry(name.to_lowercase())
                .or_insert_with(|| Cause { title: format!("Paquet {}", text(name)), hosts: vec![] })
                .hosts
                .push(i);
        }
        named |= !names.is_empty();
        let f = flags(&hosts[i]);
        for (k, list) in motives.iter_mut().enumerate() {
            if f[k] && (k != 0 || names.is_empty()) {
                list.push(i)
            }
        }
        fixable += usize::from(!names.is_empty() || f[0] || f[1] || f[2] || f[4]);
    }
    let [error, audit, update, offline, location] = motives;
    let title = if named { "Erreur WAPT sans paquet connu" } else { MOTIVES[2].1 };
    let common = |c: &Cause, total: usize| c.hosts.len() > 1 && c.hosts.len() * 3 >= total;
    let mut causes = packages.into_values().collect::<Vec<_>>();
    for (title, hosts) in [(title, error), (MOTIVES[3].1, audit), (MOTIVES[4].1, update), (MOTIVES[6].1, location)] {
        causes.push(Cause { title: title.into(), hosts });
    }
    // Le tri garde l’ordre ci-dessus entre deux causes de même taille.
    causes.sort_by_key(|c| std::cmp::Reverse(c.hosts.len()));
    let first = causes.into_iter().next().filter(|c| common(c, fixable));
    first.or_else(|| {
        let off = Cause { title: MOTIVES[5].1.into(), hosts: offline };
        common(&off, site.attention).then_some(off)
    })
}

/// Postes en signal, puis le nombre écarté et, parmi eux, ceux dont l’état WAPT est inconnu.
pub(super) fn signals(ids: &[usize], hosts: &[Value]) -> (Vec<usize>, usize, usize) {
    let (kept, dropped): (Vec<usize>, Vec<usize>) =
        ids.iter().partition(|&&i| accepts("attention", flags(&hosts[i])));
    let unknown = dropped.iter().filter(|&&i| state(&hosts[i]["status"], false).is_empty()).count();
    (kept, dropped.len(), unknown)
}
pub(super) fn told(kept: usize, dropped: usize, unknown: usize) -> String {
    let s = if dropped > 1 { "s" } else { "" };
    let mut out = format!("{} dans le lot, {dropped} écarté{s} sans signal", quantity(kept, "poste"));
    if unknown > 0 {
        let _ = write!(out, ", dont {unknown} sans état WAPT connu");
    }
    out + "."
}

/// Écarts d’un site entre les deux derniers relevés complets. `None` : rien à comparer.
fn trend(map: &State, c: &str, site: &Site, hosts: &[Value]) -> Option<(String, String)> {
    let base = map.base.as_ref()?;
    // Un filtre de la carte ou une recherche de poste fausserait l’effectif.
    if !map.reason.is_empty() || map.only_selected || hosts.iter().filter(|h| code(h) == c).count() != site.hosts.len() {
        return None;
    }
    let (all, before) = base.sites.get(c)?;
    if Base::differs(*all, site.hosts.len()) {
        return None;
    }
    let known = |test: fn(&Value) -> bool| site.hosts.iter().any(|&i| test(&hosts[i]));
    let status = known(|h| !state(&h["status"], false).is_empty());
    let link = known(|h| !reach(&h["reachable"]).is_empty());
    let mut parts = Vec::new();
    for (k, old, told) in [(0, before[0], status), (2, before[1], status), (3, before[2], link)] {
        let Some(old) = old.filter(|_| told) else { continue };
        let delta = site.counts[k] as i64 - old as i64;
        let sign = match delta { 0 => "=", d if d > 0 => "+", _ => "−" };
        let amount = if delta == 0 { String::new() } else { delta.abs().to_string() };
        parts.push(format!("{} {sign}{amount}", MOTIVES[k + 2].1));
    }
    (!parts.is_empty()).then(|| (base.stamp.clone(), parts.join(" · ")))
}

pub(super) fn render(h: &mut String, map: &State, c: &str, site: &Site, hosts: &[Value]) {
    h.push_str(r#"<div class="geo-cause"><span class="caps">Cause dominante</span>"#);
    if let Some(cause) = dominant(site, hosts) {
        let _ = write!(h, "<p><strong>{}</strong> · {}</p>", escape(&cause.title), quantity(cause.hosts.len(), "poste"));
        let title = format!("Voir ces {} postes", cause.hosts.len());
        btn(h, "focusCause", c, &title, "outline");
    } else {
        h.push_str("<p>Aucune cause commune.</p>");
    }
    let silent = site.hosts.iter().filter(|&&i| !hosts[i]["failing"].is_array()).count();
    if !read(hosts) {
        h.push_str(r#"<small>Paquets en erreur non lus. Le relevé étendu les ajoute.</small><span data-map-tool="wide"></span>"#);
    } else if silent > 0 {
        let _ = write!(h, "<small>Paquets en erreur inconnus pour {}.</small>", quantity(silent, "poste"));
    }
    h.push_str(r#"</div><p class="geo-trend">"#);
    match trend(map, c, site, hosts) {
        Some((stamp, said)) => {
            let _ = write!(h, "Depuis le relevé du {} : {}", escape(&stamp), escape(&said));
        }
        None if map.base.is_none() => h.push_str("Tendance : – · Il faut deux relevés complets du même parc."),
        None => h.push_str("Tendance : – · Le filtre ou l’effectif du site a changé."),
    }
    h.push_str("</p>");
}

/// Aperçu d’un lot sur les sites affichés. Rien ne rejoint Lots avant la confirmation.
pub(super) struct Batch {
    pub signals: bool,
    ids: Vec<usize>,
    dropped: usize,
    unknown: usize,
}
impl Batch {
    pub fn new(signals_only: bool, sites: &Sites, hosts: &[Value]) -> Result<Self, String> {
        let all = sites.values().flat_map(|s| s.hosts.iter().copied()).collect::<Vec<_>>();
        let (kept, dropped, unknown) = signals(&all, hosts);
        let (ids, dropped, unknown) = if signals_only { (kept, dropped, unknown) } else { (all, 0, 0) };
        if ids.is_empty() {
            return Err(if signals_only { "Aucun poste avec signal dans ces sites." } else { "Aucun poste dans ce périmètre." }.into());
        }
        Ok(Self { signals: signals_only, ids, dropped, unknown })
    }
    /// Le lot confirmé est celui de l’aperçu, ou rien.
    pub fn confirm(self, sites: &Sites, hosts: &[Value]) -> Result<Vec<usize>, String> {
        let now = Self::new(self.signals, sites, hosts)?;
        if now.ids == self.ids { Ok(self.ids) } else { Err("Les postes ont changé depuis l’aperçu. Revoyez le lot.".into()) }
    }
    pub fn said(&self) -> String {
        if self.signals { told(self.ids.len(), self.dropped, self.unknown) } else { format!("{} dans le lot, avec ou sans signal.", quantity(self.ids.len(), "poste")) }
    }
    pub fn render(&self, h: &mut String, sites: &Sites, rank: &[&str], places: &Places, scope: &str) {
        let used = rank.iter().filter(|c| { let s = &sites[**c]; if self.signals { s.attention > 0 } else { !s.hosts.is_empty() } }).collect::<Vec<_>>();
        let _ = write!(h, r#"<section class="card geo-batch"><div class="between"><h3>Lot sur {} · aperçu</h3><div class="ws-row geo-layers" role="group" aria-label="Postes à garder dans le lot">"#, quantity(used.len(), "site"));
        for (key, title, on) in [("signals", "Avec signal seul", self.signals), ("all", "Tous les postes", !self.signals)] {
            let _ = write!(h, r#"<button type="button" class="link" data-op="batch" data-terrain="lots" data-key="{key}" aria-pressed="{on}">{title}</button>"#);
        }
        let _ = write!(h, r#"</div></div><p><strong>{}</strong> {}</p><div class="ws-scroll"><table aria-label="Lot par site"><thead><tr><th>Site</th><th>Postes du filtre</th><th>Avec signal</th><th>Dans le lot</th></tr></thead><tbody>"#, escape(&self.said()), escape(scope));
        for &&c in &used {
            let s = &sites[c];
            let _ = write!(h, "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", escape(&description(c, places)), s.hosts.len(), s.attention, if self.signals { s.attention } else { s.hosts.len() });
        }
        h.push_str(r#"</tbody></table></div><div class="actions">"#);
        btn(h, "batchGo", "", "Préparer ce lot", "gradient");
        btn(h, "open", "", "Annuler", "outline");
        h.push_str("</div><small>Le lot remplace la sélection en cours. Rien n’est envoyé aux postes.</small></section>");
    }
}
