//! Départ d’une personne : tout lire d’abord, désactiver, puis retirer chaque groupe
//! direct par la série existante. Aucune suppression, aucune suite automatique.
//! La page n’envoie que des verbes : la personne et ses liens restent ici.
use super::management::identity;
use super::wanted::{barred, sync, Wanted};
use super::*;
use crate::studio::escape as e;

const TODO: &str = "À retirer";
const DONE: &str = "Retiré et vérifié";
const GONE_LINK: &str = "Absent à la relecture";
const CHANGED: &str = "La situation a changé depuis le diagnostic. Rien n’est parti. Lisez le nouveau diagnostic avant de continuer.";

struct Seen {
    name: String,
    detail: String,
    note: &'static str,
}

pub(super) struct Departure {
    person: Value,
    when: String,
    /// `None` : état illisible, ou envoi dont le résultat reste à contrôler.
    enabled: Option<bool>,
    /// Heure d’une désactivation vérifiée pendant ce suivi.
    disabled: Option<String>,
    refusal: Option<String>,
    manager: String,
    primary: String,
    /// Ce qui interdit toute suite, puis ce qui manque sans changer la cible.
    blocks: Vec<String>,
    gaps: Vec<String>,
    groups: Vec<Wanted>,
    inherited: Vec<(String, String)>,
    team: Vec<String>,
    hosts: Vec<Seen>,
    declared: Vec<String>,
    /// Ce qui doit rester identique entre le diagnostic lu et l’action demandée.
    evidence: Value,
    log: Vec<(String, String)>,
}

impl Departure {
    fn id(&self) -> &str {
        field(&self.person, "id")
    }
    fn note(&mut self, text: impl Into<String>) {
        self.log.push((stamp(), text.into()));
    }
    fn open(&self) -> usize {
        self.groups.iter().filter(|g| g.open()).count()
    }
    /// Un résultat obtenu pendant ce suivi survit à un nouveau diagnostic.
    fn follow(&mut self, old: Self) {
        for was in old.groups {
            let now = self.groups.iter_mut().find(|g| g.dn.eq_ignore_ascii_case(&was.dn) && g.expected == was.expected);
            match (now, was.state.as_str()) {
                // Un retrait vérifié dont le lien se lit encore n’est ni fait ni à refaire.
                (Some(g), DONE | "À contrôler") => {
                    g.state = "À contrôler".into();
                    g.when = was.when;
                    g.id = was.id;
                }
                (Some(g), "Refusé" | "Ignoré") if g.open() => *g = was,
                (Some(_), _) => (),
                (None, DONE | GONE_LINK) => self.groups.push(was),
                (None, _) => {
                    let mut g = was;
                    g.settle(GONE_LINK);
                    self.groups.push(g);
                }
            }
        }
        if self.enabled == Some(false) {
            self.disabled = old.disabled;
        }
        self.log = old.log;
        self.note("Diagnostic relu");
    }
    fn state(&self) -> String {
        match (self.enabled, &self.disabled) {
            (Some(true), _) => "actif".into(),
            (Some(false), Some(when)) => format!("désactivé et relu le {}", crate::formats::plain(when)),
            (Some(false), None) => "déjà désactivé à la lecture".into(),
            (None, _) => "à contrôler".into(),
        }
    }
    fn missing(&self, word: &str) -> bool {
        self.gaps.iter().any(|g| g.starts_with(word))
    }
    fn count(n: usize, partial: bool) -> String {
        match (n, partial) {
            (0, true) => "–".into(),
            (n, true) => format!("{n}, liste incomplète"),
            (n, false) => n.to_string(),
        }
    }
    fn report(&self) -> String {
        let mut out = String::from("Départ d’une personne\r\n");
        let mut line = |label: &str, value: &str| {
            let _ = write!(out, "{label} : {value}\r\n");
        };
        line("Compte", &format!("{} ({})", field(&self.person, "name"), field(&self.person, "account")));
        line("Emplacement", field(&self.person, "dn"));
        line("Diagnostic lu le", &crate::formats::plain(&self.when));
        line("État du compte", &self.state());
        line("Responsable", &self.manager);
        line("Groupe principal", &self.primary);
        for (title, list) in [("Bloque la suite", &self.blocks), ("Lecture incomplète", &self.gaps)] {
            for text in list {
                line(title, text);
            }
        }
        let _ = write!(out, "\r\nGroupes directs : {}\r\n", Self::count(self.groups.len(), !self.blocks.is_empty()));
        wanted::report(&mut out, &self.groups);
        let _ = write!(out, "\r\nGroupes hérités : {}\r\n", Self::count(self.inherited.len(), self.missing("Groupes hérités")));
        for (name, via) in &self.inherited {
            let _ = write!(out, "   - {name}, par {via}\r\n");
        }
        let _ = write!(out, "\r\nPostes observés par WAPT : {}\r\n", Self::count(self.hosts.len(), self.missing("Postes utilisés")));
        for h in &self.hosts {
            let _ = write!(out, "   - {} : {}{}\r\n", h.name, h.detail, if h.note.is_empty() { String::new() } else { format!(" · {}", h.note) });
        }
        for (title, list, source) in [
            ("Postes déclarés à cette personne", &self.declared, "Postes déclarés"),
            ("Comptes dont elle est responsable", &self.team, "Équipe"),
        ] {
            let _ = write!(out, "\r\n{title} : {}\r\n", Self::count(list.len(), self.missing(source)));
            for name in list {
                let _ = write!(out, "   - {name}\r\n");
            }
        }
        out.push_str("\r\nLe compte n’est pas supprimé par ce suivi.\r\n\r\nSuivi\r\n");
        for (when, text) in &self.log {
            let _ = write!(out, "{} · {text}\r\n", crate::formats::plain(when));
        }
        out
    }
}

fn person(dn: &str) -> String {
    relations::target(dn).map_or_else(|| "–".into(), |(name, _)| name)
}

pub(super) fn handles(op: &str) -> bool {
    op.starts_with("departure")
}

impl State {
    /// Postes où WAPT a vu ce compte. Une observation ne prouve pas une affectation.
    fn seen_hosts(card: &Value, index: &Index, gaps: &mut Vec<String>) -> (Vec<Seen>, Vec<String>) {
        if index.hosts.is_empty() {
            gaps.push("Postes utilisés inconnus : le parc WAPT n’est pas chargé. Ouvrez Postes, puis relisez.".into());
            return Default::default();
        }
        let Some(login) = account(field(card, "account")).filter(|_| !index.people.is_empty()) else {
            gaps.push("Postes utilisés inconnus : le relevé WAPT ne permet pas de rapprocher ce compte.".into());
            return Default::default();
        };
        let (mut hosts, mut keys) = (Vec::new(), Vec::new());
        for &i in index.people.get(&login).into_iter().flatten() {
            let (host, proof) = (&index.hosts[i], &index.evidence[i]);
            let mut rows = proof.rows.iter().filter(|o| o.login.as_deref() == Some(&login)).peekable();
            let last = rows.peek().is_some_and(|o| o.source == relations::Source::Last);
            let detail: Vec<_> = rows
                .map(|o| match o.stamp {
                    "" => o.source.label().to_owned(),
                    at => format!("{} · {}", o.source.label(), crate::formats::plain(at)),
                })
                .collect();
            let note = if !index.eligible(i) {
                "Identité du poste à vérifier"
            } else if proof.conflict {
                "Comptes différents entre WAPT et WMI"
            } else if last {
                "Historique seulement"
            } else if proof.shared {
                "Poste partagé"
            } else {
                ""
            };
            keys.push(format!("{}/{}/{note}", field(host, "uuid"), field(host, "name")));
            hosts.push(Seen { name: field(host, "name").into(), detail: detail.join(", "), note });
        }
        keys.sort();
        (hosts, keys)
    }

    /// Tout lire pour la fiche ouverte. Une lecture refusée arrête tout : l’ancien
    /// diagnostic reste affiché avec sa date.
    fn diagnose(&mut self, index: &Index, read: &mut Read) -> Result<Departure, String> {
        let old = self.recovery_object().filter(|r| r["kind"] == "user").ok_or(REREAD)?;
        self.details(read)?;
        if self.detail.as_ref().is_none_or(|row| ["id", "kind", "dn", "account", "name"].iter().any(|k| row[*k] != old[*k])) {
            self.close();
            return Err(REREAD.into());
        }
        self.nested_groups(&json!({"op":"nestedGroups","key":"groups"}), read)?;
        self.related_action("adTeam", &json!({"op":"adTeam","extent":"all"}), read)?;
        let card = self.detail.as_ref().ok_or(REREAD)?;
        let (nested, team) = (&card["nested"], &card["team"]);
        let names = |v: &Value| -> BTreeSet<String> { v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_lowercase).collect() };
        let (mut blocks, mut gaps) = (Vec::new(), Vec::new());
        if uncertain(card, "groups") || !field(card, "localWarning").is_empty() {
            blocks.push("La liste des groupes directs est incomplète, ou rien ne prouve qu’elle est entière. Relisez avec un compte habilité.".to_owned());
        } else if names(&card["groups"]) != names(&nested["direct"]) {
            blocks.push("Les groupes ont changé pendant la lecture. Relisez le diagnostic.".to_owned());
        }
        if nested["limited"] == true {
            gaps.push("Groupes hérités : limite de lecture atteinte, d’autres peuvent exister.".into());
        } else if nested["partial"] != false {
            gaps.push("Groupes hérités : certains liens sont hors du périmètre géré ou illisibles.".into());
        }
        let primary = nested["primary"].as_str();
        if primary.is_none() {
            gaps.push("Groupe principal hors du périmètre géré ou non lisible.".into());
        }
        if team["limited"] != false || team["unknown"].as_u64() != Some(0) {
            gaps.push("Équipe : la liste des comptes dont cette personne est responsable est incomplète.".into());
        }
        let paths: Vec<Vec<&str>> = nested["paths"].as_array().into_iter().flatten().map(|p| p.as_array().into_iter().flatten().filter_map(Value::as_str).collect()).collect();
        let inherited = paths
            .iter()
            .filter_map(|p| Some((person(p.last()?), if Some(p[0]) == primary { "le groupe principal".into() } else { person(p[0]) })))
            .collect();
        let groups: Vec<_> = card["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|dn| Wanted::seen(dn, nested, barred(dn, nested, "retirer").as_deref().unwrap_or(TODO)))
            .collect();
        let team: Vec<_> = team["rows"].as_array().into_iter().flatten().map(|r| format!("{} ({})", field(r, "name"), field(r, "account"))).collect();
        let (hosts, keys) = Self::seen_hosts(card, index, &mut gaps);
        let enabled = card["enabled"].as_bool();
        let refusal = if enabled == Some(false) {
            None
        } else if let Some(cause) = account_edit::obstacle("accountDisable", card) {
            Some(cause.to_owned())
        } else {
            (card["delegation"]["enable"] != true).then(|| "Droit de désactiver non confirmé par l’annuaire pour le compte connecté.".into())
        };
        let person_card = identity(card);
        let manager = Some(field(card, "manager")).filter(|s| !s.is_empty()).map_or_else(|| "– (vide ou non lisible)".into(), person);
        let direct: BTreeSet<_> = groups.iter().map(|g| (g.dn.to_lowercase(), &g.expected)).collect();
        let mut evidence = json!({"person":person_card,"flags":card["flags"],"enabled":card["enabled"],"groups":direct,
            "paths":nested["paths"],"primary":nested["primary"],"manager":card["manager"],"team":team,"hosts":keys});
        let declared = if self.gaps.copies_off() {
            Err("l’espace local est coupé dans les réglages.".to_owned())
        } else {
            desk::fetch(read).map(|r| r.1)
        };
        let declared: Vec<String> = match declared {
            Ok(doc) => doc["links"][0]["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| field(&r["user"], "id").eq_ignore_ascii_case(field(&old, "id")))
                .map(|r| field(&r["pc"], "name").to_owned())
                .collect(),
            Err(reason) => {
                gaps.push(format!("Postes déclarés non lus : {reason}"));
                Vec::new()
            }
        };
        evidence["declared"] = json!(declared);
        evidence["missing"] = json!([blocks, gaps]);
        Ok(Departure {
            person: person_card,
            when: stamp(),
            enabled,
            disabled: None,
            refusal,
            manager,
            primary: primary.map_or_else(|| "–".into(), person),
            blocks,
            gaps,
            groups,
            inherited,
            team,
            hosts,
            declared,
            evidence,
            log: vec![(stamp(), "Diagnostic lu".into())],
        })
    }

    fn departure_read(&mut self, again: bool, index: &Index, read: &mut Read) -> Result<(), String> {
        let id = match (&self.departure, again) {
            (Some(d), true) => {
                let id = d.id().to_owned();
                self.open_user(&id, read)?;
                id
            }
            (None, true) => return Err(STALE.into()),
            (Some(d), false) if self.detail.as_ref().is_none_or(|r| r["id"] != d.person["id"]) => {
                return Err(format!("Un autre départ est en cours : {}. Fermez son suivi avant d’en ouvrir un autre.", field(&d.person, "name")));
            }
            _ => String::new(),
        };
        let mut fresh = self.diagnose(index, read)?;
        if again && fresh.id() != id {
            return Err(REREAD.into());
        }
        if let Some(old) = self.departure.take() {
            fresh.follow(old);
        }
        self.departure = Some(fresh);
        Ok(())
    }

    /// Le diagnostic doit être sans blocage, et ce qui manque avoir été lu.
    fn departure_ready(&self, input: &Value, enabled: bool) -> Result<String, String> {
        let d = self.departure.as_ref().filter(|d| d.enabled == Some(enabled)).ok_or(STALE)?;
        if let Some(reason) = d.blocks.first().or(d.refusal.as_ref()) {
            return Err(reason.clone());
        }
        if !d.gaps.is_empty() && input["checked"] != "1" {
            return Err("Cochez la case après avoir lu ce qui manque au diagnostic.".into());
        }
        Ok(d.id().to_owned())
    }

    fn departure_disable(&mut self, input: &Value, index: &Index, read: &mut Read) -> Data {
        self.departure_ready(input, true)?;
        let before = self.departure.as_ref().map(|d| d.evidence.clone());
        self.departure_read(true, index, read)?;
        if self.departure.as_ref().map(|d| &d.evidence) != before.as_ref() {
            return Ok(json!({"message":CHANGED,"verified":false}));
        }
        self.prepare_edit(&json!({"op":"prepareAccountDisable"}), read)?;
        self.edit_plan.as_mut().ok_or(STALE)?.departure = true;
        Ok(json!({}))
    }

    fn departure_groups(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        let id = self.departure_ready(input, false)?;
        self.series_free(&id)?;
        self.open_user(&id, read)?;
        let card = self.detail.as_ref().ok_or(REREAD)?;
        let mut d = self.departure.take().ok_or(STALE)?;
        let now: Vec<&str> = card["groups"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let known = |dn: &str| d.groups.iter().any(|g| g.dn.eq_ignore_ascii_case(dn));
        if card["enabled"] != false || identity(card) != d.person || uncertain(card, "groups")
            || !field(card, "localWarning").is_empty() || !now.iter().all(|dn| known(dn))
        {
            self.departure = Some(d);
            return Err("Le compte, son état ou ses groupes ont changé. Relisez le diagnostic avant de retirer un groupe.".into());
        }
        for g in d.groups.iter_mut().filter(|g| g.open() && !now.iter().any(|dn| dn.eq_ignore_ascii_case(&g.dn))) {
            g.settle(GONE_LINK);
        }
        let result = self.queue_groups(&mut d.groups, "groupRemove", read);
        self.departure = Some(d);
        self.sync_departure();
        result
    }

    pub(super) fn sync_departure(&mut self) {
        if let Some(d) = self.departure.as_mut() {
            let id = d.id().to_owned();
            sync(&mut d.groups, &self.link_batch, &id, "groupRemove");
        }
    }

    /// Suite d’une désactivation confirmée, demandée d’ici ou depuis la fiche.
    pub(super) fn departure_disabled(&mut self, object: &Value, verified: bool, refused: bool) {
        let Some(d) = self.departure.as_mut().filter(|d| d.person["id"] == object["id"]) else {
            return;
        };
        if refused {
            d.note("Désactivation refusée, rien n’a changé");
        } else if verified {
            d.enabled = Some(false);
            d.disabled = Some(stamp());
            d.refusal = None;
            d.note("Compte désactivé et relu");
        } else {
            d.enabled = None;
            d.note("Désactivation : résultat à contrôler");
        }
    }

    pub(super) fn departure_action(&mut self, op: &str, input: &Value, index: &Index, read: &mut Read) -> Data {
        let size = input.as_object().map_or(0, |o| o.len());
        let extra = match op {
            "departureRead" => "key",
            "departureDisable" | "departureGroups" => "checked",
            _ => "",
        };
        if size != 1 + usize::from(input.get(extra).is_some()) {
            return Err(STALE.into());
        }
        match op {
            "departureRead" => self.departure_read(input["key"] == "again", index, read)?,
            "departureDisable" => return self.departure_disable(input, index, read),
            "departureGroups" => self.departure_groups(input, read)?,
            "departureOpen" => {
                let id = self.departure.as_ref().ok_or(STALE)?.id().to_owned();
                self.open_user(&id, read)?;
            }
            "departureReport" => return Ok(json!({"export":self.departure.as_ref().ok_or(STALE)?.report()})),
            "departureClose" => self.departure = None,
            _ => return Err(STALE.into()),
        }
        Ok(json!({}))
    }

    /// Entrée depuis la fiche d’un utilisateur.
    pub(super) fn departure_button(&self, out: &mut String, row: &Value) {
        if row["kind"] == "user" {
            out.push_str(r#"<div class="actions ad-departure-start"><button class="outline" data-op="departureRead">Préparer un départ</button><small>Réunit le compte, ses groupes, son équipe et ses postes. Ne modifie rien.</small></div>"#);
        }
    }

    pub(super) fn departure_panel(&self, out: &mut String) {
        let Some(d) = &self.departure else { return };
        // Un aperçu à confirmer passe d’abord : le suivi se replie.
        if self.edit_plan.is_some() {
            let _ = write!(
                out,
                r#"<section class="card ad-departure" aria-label="Départ en cours"><p><strong>Départ en cours · {}</strong><br>Lisez l’aperçu ci-dessus, puis confirmez ou annulez.</p><div class="actions"><button class="outline" data-op="cancelEditPlan">Annuler et revenir au suivi</button></div></section>"#,
                e(field(&d.person, "name"))
            );
            return;
        }
        let _ = write!(
            out,
            r#"<section class="card ad-departure" aria-label="Départ en cours"><div class="between"><h2 tabindex="-1">Départ en cours · {}</h2><button class="outline" data-op="departureRead" data-key="again">Relire le diagnostic</button></div><p>{} · <small class="mono">{}</small> · Lu le {}</p>"#,
            e(field(&d.person, "name")),
            e(field(&d.person, "account")),
            e(&relations::unit(field(&d.person, "dn"))),
            crate::formats::text(&d.when)
        );
        for text in &d.blocks {
            let _ = write!(out, r#"<p class="ws-alert"><strong>Suite bloquée.</strong> {}</p>"#, e(text));
        }
        if !d.gaps.is_empty() {
            out.push_str(r#"<div class="ws-alert ad-departure-gaps"><strong>Ce qui manque au diagnostic</strong><ul>"#);
            for text in &d.gaps {
                let _ = write!(out, "<li>{}</li>", e(text));
            }
            out.push_str("</ul></div>");
        }
        d.facts(out);
        out.push_str(r#"<ol class="ad-steps">"#);
        d.disable_step(out);
        d.groups_step(out);
        out.push_str(r#"<li><strong>Relève</strong> · Reprenez à part les postes et les comptes de l’équipe. Rien n’est réaffecté d’ici.</li></ol><p class="note">Ce suivi ne supprime jamais le compte. Messagerie, partages de fichiers et licences ne sont pas lus par la console.</p><div class="actions"><button class="outline" data-op="departureOpen">Ouvrir la fiche du compte</button>"#);
        if !d.hosts.is_empty() {
            let _ = write!(
                out,
                r#"<button class="outline" data-op="observed" data-key="{}">Voir les observations des postes</button>"#,
                e(&account(field(&d.person, "account")).unwrap_or_default())
            );
        }
        out.push_str(r#"<button class="outline" data-op="departureReport">Exporter le compte rendu</button><button class="link" data-op="departureClose">Fermer et effacer le suivi</button></div></section>"#);
    }
}

impl Departure {
    fn facts(&self, out: &mut String) {
        let state = match self.enabled {
            Some(true) => "Actif",
            Some(false) => "Désactivé",
            None => "À contrôler",
        };
        out.push_str(r#"<dl class="ws-grid">"#);
        for (label, value) in [("État", state), ("Responsable", self.manager.as_str()), ("Groupe principal, jamais retiré", self.primary.as_str())] {
            let _ = write!(out, "<div><dt>{label}</dt><dd>{}</dd></div>", e(value));
        }
        out.push_str("</dl>");
        let list = |out: &mut String, title: &str, open: bool, partial: bool, rows: Vec<String>| {
            // Rien de lu n’est pas zéro.
            let count = Self::count(rows.len(), partial);
            if rows.is_empty() {
                let _ = write!(out, "<p>{title} · {count}</p>");
                return;
            }
            let _ = write!(out, "<details{}><summary>{title} · {count}</summary><ul>", if open { " open" } else { "" });
            for row in rows {
                let _ = write!(out, "<li>{row}</li>");
            }
            out.push_str("</ul></details>");
        };
        out.push_str(r#"<div class="ad-departure-lists">"#);
        // Un résultat ou un groupe à traiter ailleurs se voit sans clic.
        list(out, "Groupes directs", self.groups.iter().any(|g| g.state != TODO), !self.blocks.is_empty(), self.groups.iter().map(|g| format!("{} · {}", e(&g.name()), e(&g.state))).collect());
        list(out, "Groupes hérités", false, self.missing("Groupes hérités"), self.inherited.iter().map(|(name, via)| format!("{} · donné par {}", e(name), e(via))).collect());
        list(out, "Postes observés", false, self.missing("Postes utilisés"), self.hosts.iter().map(|h| {
            let note = if h.note.is_empty() { String::new() } else { format!(r#" <span class="tag">{}</span>"#, h.note) };
            format!("<strong>{}</strong> · {}{note}", e(&h.name), e(&h.detail))
        }).collect());
        list(out, "Postes déclarés", false, self.missing("Postes déclarés"), self.declared.iter().map(|s| e(s).to_string()).collect());
        list(out, "Comptes dont elle est responsable", false, self.missing("Équipe"), self.team.iter().map(|s| e(s).to_string()).collect());
        out.push_str("</div>");
    }

    fn form(&self, out: &mut String, class: &str, op: &str, label: &str) {
        let _ = write!(out, r#"<form class="actions {class}">"#);
        if !self.gaps.is_empty() {
            out.push_str(r#"<label><input type="checkbox" name="checked" value="1" required> J’ai lu ce qui manque et je l’ai vérifié autrement.</label>"#);
        }
        let _ = write!(out, r#"<button class="outline" data-op="{op}">{label}</button></form>"#);
    }

    fn disable_step(&self, out: &mut String) {
        out.push_str("<li><strong>Désactivation</strong> · ");
        match self.enabled {
            Some(false) => {
                let _ = match &self.disabled {
                    Some(when) => write!(out, "Compte désactivé et relu le {}", crate::formats::text(when)),
                    None => write!(out, "Déjà désactivé à la lecture"),
                };
            }
            None => out.push_str("État à contrôler. Relisez le diagnostic, sans relancer la désactivation."),
            Some(true) => match (&self.refusal, self.blocks.is_empty()) {
                (Some(reason), _) => {
                    let _ = write!(out, "Indisponible. {}", e(reason));
                }
                (None, false) => out.push_str("Bloquée tant que le diagnostic est incomplet."),
                (None, true) => {
                    out.push_str("À confirmer seule, après une relecture complète.");
                    self.form(out, "ad-accountDisable", "departureDisable", "Vérifier avant désactivation");
                }
            },
        }
        out.push_str("</li>");
    }

    fn groups_step(&self, out: &mut String) {
        out.push_str("<li><strong>Retrait des groupes directs</strong> · ");
        let left = self.groups.iter().filter(|g| g.state == TODO).count();
        let check = self.groups.iter().filter(|g| g.uncertain()).count();
        let apart = self.groups.iter().filter(|g| !g.open() && !g.uncertain() && !matches!(g.state.as_str(), DONE | GONE_LINK)).count();
        if !self.blocks.is_empty() {
            out.push_str("Bloqué tant que la liste n’est pas prouvée.");
        } else if self.groups.is_empty() {
            out.push_str("Aucun groupe direct.");
        } else {
            match (left, self.open()) {
                (0, 0) if check + apart > 0 => (),
                (0, 0) => out.push_str("Plus rien à retirer d’ici."),
                (0, n) => {
                    let _ = write!(out, "{n} {}.", if n == 1 { "refusé ou ignoré" } else { "refusés ou ignorés" });
                }
                (n, _) => {
                    let _ = write!(out, "{n} à retirer, un par un.");
                }
            }
            if check > 0 {
                let _ = write!(out, " {check} à contrôler dans l’annuaire. Ne relancez pas ces retraits.");
            }
            if apart > 0 {
                let _ = write!(out, " {apart} à traiter hors de ce suivi, voir la liste.");
            }
            if self.open() > 0 {
                if self.enabled == Some(false) {
                    self.form(out, "ad-link-batch ad-groupRemove", "departureGroups", if left == 0 { "Reprendre un par un" } else { "Retirer un par un" });
                } else {
                    out.push_str(" Disponible une fois le compte désactivé.");
                }
            }
        }
        out.push_str("</li>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn departure(groups: &[(&str, &str)]) -> Departure {
        Departure {
            person: json!({"id":"aaaa","kind":"user","dn":"CN=Zoé Essai","name":"Zoé Essai","account":"zoe.essai"}),
            when: "2026-12-31 10:00:00".into(),
            enabled: Some(true),
            disabled: None,
            refusal: None,
            manager: "–".into(),
            primary: "–".into(),
            blocks: vec![],
            gaps: vec![],
            groups: groups.iter().map(|(s, state)| Wanted::new(&format!("CN={s},{}", crate::enterprise::active().scope), state)).collect(),
            inherited: vec![],
            team: vec![],
            hosts: vec![],
            declared: vec![],
            evidence: Value::Null,
            log: vec![],
        }
    }

    #[test]
    fn un_retrait_incertain_ne_se_dit_pas_termine_et_ne_se_relance_pas() {
        let mut d = departure(&[("GG Un", "Non retrouvé, à contrôler"), ("GG Deux", "À contrôler")]);
        d.enabled = Some(false);
        let mut html = String::new();
        d.groups_step(&mut html);
        assert!(html.contains("2 à contrôler") && !html.contains("Plus rien") && !html.contains("hors de ce suivi") && !html.contains("departureGroups"), "{html}");
    }

    #[test]
    fn un_nouveau_diagnostic_garde_les_resultats_obtenus() {
        let mut old = departure(&[("GG Retiré", DONE), ("GG Revenu", DONE), ("GG Doute", "À contrôler"), ("GG Refus", "Refusé"), ("GG Parti", TODO)]);
        old.disabled = Some("2026-12-31 10:05:00".into());
        let mut new = departure(&[("GG Revenu", TODO), ("GG Doute", TODO), ("GG Refus", TODO), ("GG Neuf", TODO)]);
        new.enabled = Some(false);
        new.follow(old);
        let states: BTreeMap<_, _> = new.groups.iter().map(|g| (g.name(), g.state.as_str())).collect();
        for (name, state) in [("GG Retiré", DONE), ("GG Revenu", "À contrôler"), ("GG Doute", "À contrôler"), ("GG Refus", "Refusé"), ("GG Neuf", TODO), ("GG Parti", GONE_LINK)] {
            assert_eq!(states[name], state, "{name}");
        }
        // Seuls le refus et le nouveau lien se proposent encore.
        assert_eq!(new.open(), 2);
        assert!(new.report().contains("désactivé et relu le"));
        // Réactivé depuis : l’ancienne désactivation ne vaut plus.
        let mut back = departure(&[]);
        back.follow(new);
        assert!(back.disabled.is_none() && back.report().contains("État du compte : actif"));
    }

    #[test]
    fn un_ajout_au_meme_groupe_ne_vaut_pas_un_retrait() {
        let mut d = departure(&[("GG Un", TODO)]);
        d.groups[0].id = "g".into();
        for (op, state) in [("groupAdd", TODO), ("groupRemove", "Ignoré")] {
            let mut series = groups::LinkBatch::default();
            series.push(json!({"operation":op,"object":{"id":"aaaa"},"group":{"id":"g"}})).unwrap();
            series.skip_all();
            sync(&mut d.groups, &series, "aaaa", "groupRemove");
            assert_eq!(d.groups[0].state, state);
        }
    }

    #[test]
    fn la_desactivation_d_un_autre_compte_ne_compte_pas() {
        let mut s = State { departure: Some(departure(&[("GG Un", TODO)])), ..Default::default() };
        s.departure_disabled(&json!({"id":"bbbb"}), true, false);
        assert_eq!(s.departure.as_ref().unwrap().enabled, Some(true));
        s.departure_disabled(&json!({"id":"aaaa"}), false, true);
        assert_eq!(s.departure.as_ref().unwrap().enabled, Some(true));
        // Un résultat incertain ne vaut ni fait ni à refaire.
        s.departure_disabled(&json!({"id":"aaaa"}), false, false);
        let mut html = String::new();
        s.departure_panel(&mut html);
        assert!(html.contains("sans relancer") && !html.contains("departureDisable") && !html.contains("departureGroups"), "{html}");
        s.departure_disabled(&json!({"id":"aaaa"}), true, false);
        html.clear();
        s.departure_panel(&mut html);
        assert!(html.contains("Compte désactivé et relu le") && html.contains("departureGroups"));
    }

    #[test]
    fn une_liste_non_lue_ne_vaut_pas_zero() {
        let mut d = departure(&[]);
        d.gaps = vec!["Postes utilisés inconnus : essai.".into(), "Équipe : essai.".into()];
        d.blocks = vec!["Liste directe incomplète.".into()];
        let mut s = State { departure: Some(d), ..Default::default() };
        let mut html = String::new();
        s.departure_panel(&mut html);
        for part in ["Groupes directs · –", "Postes observés · –", "Comptes dont elle est responsable · –", "Postes déclarés · 0", "Suite bloquée."] {
            assert!(html.contains(part), "{part} : {html}");
        }
        assert!(!html.contains("departureDisable") && !html.contains("departureGroups"));
        assert_eq!(s.departure_ready(&json!({"checked":"1"}), true).unwrap_err(), "Liste directe incomplète.");
        let report = s.departure.as_ref().unwrap().report();
        for part in ["Groupes directs : –", "Postes observés par WAPT : –", "Comptes dont elle est responsable : –", "Postes déclarés à cette personne : 0"] {
            assert!(report.contains(part), "{part} : {report}");
        }
        s.departure.as_mut().unwrap().blocks.clear();
        assert!(s.departure_ready(&json!({}), true).unwrap_err().contains("Cochez"));
        assert!(s.departure_ready(&json!({"checked":"1"}), true).is_ok());
    }
}
