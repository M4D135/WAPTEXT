//! Groupes d’une arrivée, d’un départ ou d’un alignement : chacun passe par la série de liens
//! existante, un par un, et garde ici son résultat après la fermeture de la série.
use super::groups::LinkBatch;
use super::management::identity;
use super::*;

pub(super) struct Wanted {
    pub dn: String,
    /// Identité au diagnostic, avant même la première sélection.
    pub expected: String,
    /// Identité effectivement mise dans la série.
    pub id: String,
    pub state: String,
    pub when: String,
}
impl Wanted {
    pub fn new(dn: &str, state: &str) -> Self {
        Self { dn: dn.into(), expected: String::new(), id: String::new(), state: state.into(), when: String::new() }
    }
    /// Un DN peut avoir été réattribué depuis la lecture du compte.
    pub fn seen(dn: &str, nested: &Value, state: &str) -> Self {
        let mut link = Self::new(dn, state);
        if let Some(row) = nested["verified"].as_array().into_iter().flatten().find(|r| field(r, "dn").eq_ignore_ascii_case(dn)) {
            link.expected = field(row, "id").into();
        }
        if link.expected.is_empty() && link.open() {
            link.state = "Identité du groupe non vérifiée, à contrôler".into();
        }
        link
    }
    /// Un refus ou un lien passé se reprend à la demande, jamais un résultat incertain.
    pub fn open(&self) -> bool {
        matches!(self.state.as_str(), "À ajouter" | "À retirer" | "Refusé" | "Ignoré")
    }
    pub fn uncertain(&self) -> bool {
        matches!(self.state.as_str(), "À contrôler" | "Non retrouvé, à contrôler" | "Identité du groupe non vérifiée, à contrôler")
    }
    pub fn name(&self) -> String {
        relations::target(&self.dn).map_or_else(|| self.dn.clone(), |(name, _)| name)
    }
    pub fn settle(&mut self, text: &str) {
        self.state = text.into();
        self.when = stamp();
    }
}

/// Pourquoi un groupe direct ne passe pas par la console. `nested` est la lecture
/// des groupes du compte qui le porte.
pub(super) fn barred(dn: &str, nested: &Value, verb: &str) -> Option<String> {
    let same = |other: &str| other.eq_ignore_ascii_case(dn);
    let known = nested["verified"].as_array().map(Vec::as_slice).unwrap_or_default();
    let above = |p: &Value| p[0].as_str().is_some_and(same);
    if relations::target(dn).is_none() {
        Some("Hors du périmètre géré, à demander à part".into())
    } else if known.iter().any(|g| same(field(g, "dn")) && (g["privileged"] != false || g["adminMarker"] == true)) {
        Some(format!("Groupe protégé, à {verb} hors de la console"))
    } else if nested["paths"].as_array().into_iter().flatten().any(above) {
        // La série refuse un groupe qui appartient à un autre : le dire dès la lecture.
        Some(format!("Appartient à un autre groupe, à {verb} hors de la console"))
    } else {
        None
    }
}

pub(super) fn report(out: &mut String, groups: &[Wanted]) {
    for g in groups {
        let when = if g.when.is_empty() { String::new() } else { format!(", {}", crate::formats::plain(&g.when)) };
        let _ = write!(out, "   - {} : {}{when}\r\n", g.name(), g.state);
    }
}

/// Reprend le résultat de la série ouverte, pour ce compte et ce sens seulement.
pub(super) fn sync<'a>(groups: impl IntoIterator<Item = &'a mut Wanted>, batch: &LinkBatch, object: &str, op: &str) {
    let todo = if op == "groupAdd" { "À ajouter" } else { "À retirer" };
    for g in groups.into_iter().filter(|g| !g.id.is_empty()) {
        let (state, when) = match batch.settled(op, object, &g.id) {
            Some(Some(done)) => done,
            // La série fermée avant ce lien le laisse à faire.
            _ if !g.open() || matches!(g.state.as_str(), "Refusé" | "Ignoré") => continue,
            _ => (todo, String::new()),
        };
        // « Vérifié » seul laisserait croire que le groupe est toujours là.
        g.state = if op == "groupRemove" && state == "Vérifié" { "Retiré et vérifié" } else { state }.into();
        g.when = when;
    }
}

impl State {
    /// Rouvre un utilisateur par son GUID, seule identité gardée par un suivi.
    pub(super) fn open_user(&mut self, id: &str, read: &mut Read) -> Result<(), String> {
        // La fiche déjà ouverte se relit sur place, sans s’ajouter au chemin de retour.
        if self.recovery_object().is_some_and(|r| r["id"] == id) && self.details(read).is_ok() {
            return Ok(());
        }
        self.search(json!({"action":"DirectoryBrowse","op":"identity","id":id,"kind":"user"}), read, false, None)?;
        self.preview = Some(0);
        self.details(read)
    }

    pub(super) fn series_free(&self, object: &str) -> Result<(), String> {
        if self.link_batch.busy(object) {
            return Err("Terminez et fermez d’abord la série de changements de groupes déjà ouverte.".into());
        }
        Ok(())
    }

    /// Relit chaque groupe encore ouvert, puis prépare un lien par groupe pour la
    /// fiche affichée. Rien ne part : la série relit et confirme chaque lien.
    pub(super) fn queue_groups(&mut self, groups: &mut [Wanted], op: &'static str, read: &mut Read) -> Result<(), String> {
        let origin = if op == "groupAdd" { "accountCreate" } else { "accountDeparture" };
        self.queue_links(groups.iter_mut().map(|g| (g, op)), origin, read)
    }

    /// Même préparation, chaque lien avec son sens : ajout ou retrait.
    pub(super) fn queue_links<'a>(&mut self, links: impl Iterator<Item = (&'a mut Wanted, &'static str)>, origin: &'static str, read: &mut Read) -> Result<(), String> {
        let card = self.detail.clone().ok_or(REREAD)?;
        let Some(enabled) = card["enabled"].as_bool() else {
            return Err("État du compte inconnu. Relisez sa fiche.".into());
        };
        // Seule une préparation entière remplace la série précédente.
        let mut batch = LinkBatch::default();
        for (g, op) in links.filter(|(g, _)| g.open()) {
            if batch.full() {
                break;
            }
            let Some((name, base)) = relations::target(&g.dn) else {
                g.settle("Hors du périmètre géré, à demander à part");
                continue;
            };
            let (mut found, _) = read(&json!({"action":"DirectoryBrowse","op":"list","base":base,"kind":"group","query":name,"prefix":false,"recursive":false}))
                .and_then(|r| rows(r, "list", base))?;
            found.retain(|r| field(r, "dn").eq_ignore_ascii_case(&g.dn));
            let [group] = found.as_slice() else {
                g.settle("Non retrouvé, à contrôler");
                continue;
            };
            let expected = if g.expected.is_empty() { &g.id } else { &g.expected };
            if !expected.is_empty() && !expected.eq_ignore_ascii_case(field(group, "id")) {
                return Err("L’identité d’un groupe a changé. Rien n’est parti. Relisez les groupes avant de continuer.".into());
            }
            let mut request = json!({"action":"DirectoryMembership","operation":op,"object":identity(&card),"group":identity(group)});
            if !enabled {
                request["disabled"] = json!(true);
            }
            if !crate::directory::arrival::offered(group) || crate::directory::membership::question(&request).is_err() {
                g.settle("Groupe protégé, jamais proposé");
                continue;
            }
            g.id = field(group, "id").into();
            batch.push_from(request, origin)?;
        }
        self.link_batch = batch;
        if self.link_batch.start() {
            self.close();
        }
        Ok(())
    }
}
