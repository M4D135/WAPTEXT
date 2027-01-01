//! Une lecture WAPT séparée de la session. La préparation et la validation
//! restent dans le contrôleur. Entre les deux, la lecture n’a qu’une copie de
//! ce qu’il lui faut : un autre fil peut l’attendre, et son échec ne change rien.
use super::*;
use crate::{http::Client, queries::Queries};
use std::sync::Arc;

/// Fiches du parc. Une lecture en garde une vue sans copier les postes. La
/// liste n’est copiée que si elle change pendant ce temps.
#[derive(Clone, Default)]
pub(crate) struct Fiches(Arc<Vec<Value>>);
impl From<Vec<Value>> for Fiches {
    fn from(hosts: Vec<Value>) -> Self {
        Self(Arc::new(hosts))
    }
}
impl std::ops::Deref for Fiches {
    type Target = Vec<Value>;
    fn deref(&self) -> &Vec<Value> {
        &self.0
    }
}
impl std::ops::DerefMut for Fiches {
    fn deref_mut(&mut self) -> &mut Vec<Value> {
        Arc::make_mut(&mut self.0)
    }
}

/// Suite donnée à une demande contrôlée.
pub(crate) enum Etape {
    Faite(Value),
    Lire(Box<Lecture>),
}
pub(crate) struct Lecture {
    pub(super) op: String,
    pub(super) input: Value,
    pub(super) task: Value,
    pub(super) agent: Option<usize>,
    /// Relevé affiché au moment de la demande.
    pub(super) revision: u64,
    /// Rang parmi les lectures du parc de cette session.
    pub(super) ordre: u64,
    pub(super) seal: Vec<u8>,
    pub(super) queries: Queries,
    pub(super) client: Arc<Client>,
}
/// Réponse du serveur, pas encore prise en compte par la session.
pub(crate) struct Lue {
    pub(super) lecture: Lecture,
    pub(super) reply: Result<Value, String>,
    pub(super) problem: Option<String>,
    pub(super) cause: crate::http::cause::Cause,
    pub(super) stamp: String,
}
/// Relevé complet, lu mais pas encore affiché.
pub(super) struct Prepare {
    rid: u64,
    lue: Lue,
}
const PERDU: &str = "Ce relevé n’est plus disponible. Actualisez le parc.";
const DEPASSE: &str = "Un relevé plus récent a déjà été lu.";

impl Session {
    /// Contrôles d’une lecture demandée en tâche de fond. Rien n’est lancé.
    pub(crate) fn demander(&mut self, v: Value) -> Result<Etape, String> {
        self.preparer(v, || false, |_| {})
    }
    /// Résultat d’une lecture en tâche de fond. Un relevé du parc attend l’accord
    /// de la page : jusque-là, l’ancienne révision reste la seule valable.
    pub(crate) fn recevoir(&mut self, rid: u64, lue: Lue) -> Result<Value, String> {
        if lue.lecture.op != "hosts" || lue.reply.is_err() || lue.lecture.client.closed() {
            return self.valider(lue, false);
        }
        self.check()?;
        if lue.lecture.ordre < self.recent {
            return Ok(json!({"error":DEPASSE,"closed":false}));
        }
        let count = lue
            .reply
            .as_ref()
            .ok()
            .and_then(|d| d["hosts"].as_array())
            .ok_or("Inventaire WAPT incomplet.")?
            .len();
        self.recent = lue.lecture.ordre;
        let ready = json!({"ready":true,"count":count,"stamp":lue.stamp});
        self.prepare = Some(Prepare { rid, lue });
        Ok(ready)
    }
    /// Afficher le relevé préparé. Un refus passager le garde pour plus tard.
    pub(super) fn appliquer(&mut self, input: &Value) -> Result<Value, String> {
        let Some(p) = self
            .prepare
            .take_if(|p| input["staged"].as_u64() == Some(p.rid))
        else {
            return Ok(json!({"error":PERDU,"closed":false}));
        };
        if let Err(e) = self.check() {
            if e != PROFILE_CHANGED {
                self.prepare = Some(p);
                return Ok(json!({"error":e,"closed":false}));
            }
        }
        self.valider(p.lue, false)
    }
    /// Copie en lecture pour un travail d’annuaire ou de poste. Elle ne porte ni
    /// le client WAPT, ni les plans, ni les confirmations de la session.
    pub(crate) fn apercu(&self) -> Self {
        Self {
            seal: self.seal.clone(),
            server: self.server.clone(),
            user: self.user.clone(),
            hosts: self.hosts.clone(),
            revision: self.revision,
            stamp: self.stamp.clone(),
            // Un relevé partiel, périmé ou rouvert depuis ce PC ne fait pas un résumé du jour.
            complet: self.a_garder().is_some(),
            ..Self::default()
        }
    }
    /// Vrai si le motif ferme la session. Les autres refus la laissent ouverte.
    pub(crate) fn rompue(&self, motif: &str) -> bool {
        motif == PROFILE_CHANGED
            || self.queries.expired()
            || self.transport.as_ref().is_some_and(|c| c.closed())
    }
    /// Repère de la session, et vrai si aucune n’est ouverte. Il change à chaque
    /// connexion : l’adresse d’un client ne resservira pas tant qu’une lecture le tient.
    pub(crate) fn repere(&self) -> (usize, bool) {
        let client = self.transport.as_ref().map_or(0, |c| &**c as *const Client as usize);
        (client, self.user.is_empty())
    }
}
