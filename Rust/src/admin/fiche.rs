//! Gestes demandés au serveur WAPT pour une seule fiche. La session prépare l’ordre, l’envoie une fois
//! après la confirmation, puis relit ce qu’elle peut relire. Une copie de la fiche précède son retrait.
use super::*;
use crate::clock::{self, Instant};
use crate::effects;
use crate::gestures::{self, Gesture, Order, Outcome, Place};

/// Une lecture ou une copie plus ancienne ne prépare plus rien.
const FRESH: Duration = Duration::from_secs(600);
const LIFE: Duration = Duration::from_secs(120);
const STALE: &str = "Le parc a changé. Actualisez le relevé. Rien n’a été envoyé.";
const CLOSED: &str = "Connectez-vous au serveur WAPT.";

#[derive(Default)]
pub(super) struct Fiche {
    order: Option<(Order, Instant)>,
    wake: Option<(String, Value, Instant)>,
    copy: Option<Copied>,
    queue: Option<Queue>,
    /// Annulations déjà parties pendant cette session. La même ne repart pas.
    asked: Vec<(String, Value)>,
}
/// Dernière file lue, et le poste qui l’a rendue. `signed` : l’agent demande une lecture signée.
struct Queue {
    uuid: String,
    at: Instant,
    signed: bool,
    tasks: Value,
}
/// Dernière copie d’une fiche. `partial` : le serveur n’a pas tout rendu.
struct Copied {
    uuid: String,
    at: Instant,
    partial: bool,
}
impl Fiche {
    pub(super) fn cancel(&mut self) {
        self.order = None;
    }
    /// Garder les adresses de réveil lues pour une fiche. Une lecture refusée n’en laisse aucune.
    pub(super) fn woke(&mut self, data: &Value) {
        self.wake = data["broadcast"]
            .is_object()
            .then(|| (string(&data["uuid"]).into(), data["broadcast"].clone(), Instant::now()));
    }
    pub(super) fn queued(&mut self, data: &Value, signed: bool) {
        self.queue = Some(Queue { uuid: string(&data["uuid"]).into(), at: Instant::now(), signed, tasks: data.clone() });
    }
    /// La tâche en cours ou en attente que la page affiche. Un agent redémarré réemploie ses numéros :
    /// la date de création doit aussi correspondre.
    fn task(&self, uuid: &str, id: &Value, created: &Value) -> Result<Value, String> {
        const READ: &str = "Relisez d’abord la file de ce poste. Rien n’a été envoyé.";
        let queue = self.queue.as_ref().filter(|q| q.uuid.eq_ignore_ascii_case(uuid) && q.at.elapsed() <= LIFE).ok_or(READ)?;
        let pending = queue.tasks["pending"].as_array().into_iter().flatten();
        let found = std::iter::once(&queue.tasks["running"]).chain(pending).find(|t| id.is_u64() && t["id"] == *id && t["created"] == *created);
        let mut task = json!({"id":null});
        for key in ["id", "kind", "package", "created"] {
            task[key] = found.ok_or(READ)?[key].clone();
        }
        if self.asked.contains(&(uuid.to_lowercase(), task.clone())) {
            return Err("L’annulation de cette tâche est déjà partie une fois. Relisez la file. Rien n’a été renvoyé.".into());
        }
        Ok(task)
    }
    fn known(&self, uuid: &str) -> Result<&Value, String> {
        let read = self.wake.as_ref().filter(|(id, _, at)| id == uuid && at.elapsed() <= FRESH);
        read.map(|(_, list, _)| list)
            .ok_or_else(|| "Lisez d’abord les adresses de réveil de ce poste. Rien n’a été envoyé.".into())
    }
}
/// Réponse sans effet possible : le serveur n’a pas traité la demande.
fn turned_away(code: u64) -> Option<String> {
    Some(match code {
        403 => "Votre compte n’a pas le droit de faire cette demande (403). Rien n’a été fait.".into(),
        404 => "Ce serveur WAPT ne propose pas cette demande (404). Rien n’a été fait.".into(),
        429 => "Le serveur limite les demandes (429). Rien n’a été fait. Attendez avant de recommencer.".into(),
        _ => return None,
    })
}

impl Session {
    fn plan(&self, gesture: Gesture, v: &Value) -> Result<Order, String> {
        self.identity()?;
        if self.revision == 0 || v["revision"].as_u64() != Some(self.revision) {
            return Err(STALE.into());
        }
        let uuid = string(&v["uuid"]);
        let known = match gesture {
            Gesture::Wake => self.fiche.known(uuid)?.clone(),
            Gesture::Cancel => self.fiche.task(uuid, &v["task"], &v["created"])?,
            _ => Value::Null,
        };
        gestures::prepare(gesture, uuid, &self.hosts, &known, clock::utc().unix_timestamp())
    }
    /// Préparer un geste pour la confirmation native. Rien n’est envoyé. Rend la question,
    /// le libellé du bouton et, pour un retrait, le nom à recopier.
    pub(crate) fn geste(&mut self, v: &Value) -> Result<Value, String> {
        self.fiche.order = None;
        let gesture = Gesture::read(string(&v["op"])).ok_or("Commande de pilotage inconnue.")?;
        let order = self.plan(gesture, v)?;
        if !self.transport.as_ref().ok_or(CLOSED)?.gestures {
            return Err(crate::http::GESTURES.into());
        }
        let (question, label) = order.question();
        let mut out = json!({"question":question,"label":label,"uuid":order.uuid});
        if gesture == Gesture::Remove {
            let copy = self.fiche.copy.as_ref().filter(|c| c.uuid == order.uuid && c.at.elapsed() <= FRESH);
            if copy.ok_or("Enregistrez d’abord la copie de cette fiche. Rien n’a été envoyé.")?.partial {
                out["question"] = json!(format!("{question} La copie enregistrée est incomplète."));
            }
            out["challenge"] = json!(order.name);
        }
        self.fiche.order = Some((order, Instant::now()));
        Ok(out)
    }
    /// Confirmation refusée, expirée ou annulée. L’ordre préparé ne sert plus.
    pub(crate) fn oublier_geste(&mut self) {
        self.fiche.cancel()
    }
    /// Envoyer une fois l’ordre confirmé. Il est consommé, quel que soit le résultat.
    pub(super) fn envoyer(&mut self, v: &Value, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        let (order, at) = self.fiche.order.take().ok_or("Préparez d’abord cette demande. Rien n’a été envoyé.")?;
        if at.elapsed() > LIFE {
            return Err("Confirmation expirée. Rien n’a été envoyé. Relancez la demande.".into());
        }
        if Gesture::read(string(&v["op"])) != Some(order.gesture)
            || v["uuid"] != order.uuid
            || v["revision"].as_u64() != Some(self.revision)
        {
            return Err(STALE.into());
        }
        self.check()?;
        if stop() {
            return Err("Opération arrêtée. Rien n’a été envoyé.".into());
        }
        if order.gesture == Gesture::Cancel {
            return self.annuler(order, stop);
        }
        let client = self.transport.as_ref().ok_or(CLOSED)?.partager();
        crate::effects::sending();
        let reply = client.raw(order.gesture.path(), Some(order.body())).map_err(|e| {
            format!("{e} La demande est peut-être partie. Relisez le poste avant de recommencer.")
        })?;
        let code = reply["http_status"].as_u64().unwrap_or(0);
        if let Some(refusal) = turned_away(code) {
            effects::refused();
            return Err(refusal);
        }
        let answer = if code == 200 { &reply["content"] } else { &Value::Null };
        let (outcome, message) = order.outcome(answer);
        match outcome {
            Outcome::Refused => {
                effects::refused();
                return Err(message);
            }
            Outcome::Unsure => return Err(message),
            Outcome::Sent if order.gesture != Gesture::Remove => {
                return Ok(json!({"message":message,"sent":true,"verified":false}))
            }
            Outcome::Sent => (),
        }
        // Le serveur répond « accepté » même s’il n’a rien retiré. Seule la relecture le dit.
        self.fiche.copy = None;
        let (gone, message) = match self.queries.present(&order.uuid, |path| client.raw(path, None)) {
            Ok(rows) => order.gone(&rows),
            Err(e) => (false, format!("{message} Relecture impossible. {e}")),
        };
        Ok(json!({"message":message,"sent":true,"verified":gone}))
    }
    /// La file de ce poste, lue comme la dernière fois.
    fn file(&mut self, uuid: &str, signed: bool, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        let client = self.transport.as_ref().ok_or(CLOSED)?.partager();
        self.queries.run(&json!({"op":"tasks","uuid":uuid}), |path| {
            if signed {
                client.raw("/api/v3/host_tasks_status", Some(task_signature::claim(uuid, &stop)?))
            } else {
                client.raw(path, None)
            }
        })
    }
    /// Annuler une tâche : la relire, signer, envoyer une fois, relire. Rien n’est rejoué ici.
    fn annuler(&mut self, order: Order, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        let task = &order.preview["task"];
        let (id, name) = (task["id"].as_u64().ok_or(STALE)?, &order.name);
        let signed = self.fiche.queue.as_ref().is_some_and(|q| q.signed);
        let before = self.file(&order.uuid, signed, stop).map_err(|e| format!("File non relue. {e} Rien n’a été envoyé."))?;
        if gestures::place(&before, task) != Place::Waiting {
            return Err(format!("La tâche n° {id} n’est plus en cours ni en attente. Rien n’a été envoyé."));
        }
        let claim = task_signature::cancel(&order.uuid, id, &stop)?;
        self.check()?;
        if stop() {
            return Err("Opération arrêtée. Rien n’a été envoyé.".into());
        }
        let client = self.transport.as_ref().ok_or(CLOSED)?.partager();
        let mark = (order.uuid.to_lowercase(), task.clone());
        self.fiche.asked.push(mark.clone());
        crate::effects::sending();
        let reply = client.raw(order.gesture.path(), Some(claim)).map_err(|e| {
            format!("{e} L’annulation est peut-être partie. Relisez la file. Elle ne sera pas renvoyée.")
        })?;
        let code = reply["http_status"].as_u64().unwrap_or(0);
        let (outcome, message) = match turned_away(code) {
            Some(refusal) => (Outcome::Refused, refusal),
            None => order.outcome(if code == 200 { &reply["content"] } else { &Value::Null }),
        };
        if outcome == Outcome::Refused {
            self.fiche.asked.retain(|m| *m != mark);
            effects::refused();
            return Err(message);
        }
        if outcome == Outcome::Unsure {
            return Err(message);
        }
        // L’agent traite l’ordre après la réponse du serveur. Trois relectures, puis le constat.
        let mut seen = Err(String::new());
        for turn in 0..3 {
            if turn > 0 {
                std::thread::sleep(if cfg!(test) { Duration::ZERO } else { Duration::from_secs(1) });
            }
            seen = self.file(&order.uuid, signed, stop).map(|queue| gestures::place(&queue, task));
            if stop() || !matches!(seen, Ok(Place::Waiting)) {
                break;
            }
        }
        let (done, message) = match seen {
            Ok(Place::Cancelled) => (true, format!("Tâche n° {id} annulée sur {name}. File relue.")),
            Ok(Place::Waiting) => (false, format!("{message} La tâche n° {id} est encore dans la file. L’agent peut refuser votre certificat ou répondre plus tard.")),
            Ok(Place::Over) => (false, format!("{message} La tâche n° {id} était déjà terminée.")),
            Ok(Place::Gone) => (false, format!("{message} La tâche n° {id} n’est plus dans la file, sans trace d’annulation.")),
            Err(e) => (false, format!("{message} Relecture impossible. {e}")),
        };
        Ok(json!({"message":message,"sent":true,"verified":done}))
    }
    /// Copie de la fiche et de ses inventaires, dans un fichier choisi par le technicien.
    /// Une partie non lue interdit la copie : elle manquerait après le retrait.
    pub(super) fn copier(&mut self, v: &Value, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        self.fiche.copy = None;
        let order = self.plan(Gesture::Remove, v)?;
        let client = self.transport.as_ref().ok_or(CLOSED)?.partager();
        let host = self.hosts.iter().find(|h| string(&h["uuid"]).trim() == order.uuid).ok_or(STALE)?;
        let mut copy = json!({"format":"WAPTEXT-Fiche","version":1,"stamp":crate::ops::stamp(clock::utc()),"host":host});
        let mut gaps: Vec<(&str, String)> = vec![];
        for (op, key, label) in [
            ("host", "packages", "paquets"),
            ("inventory", "inventory", "inventaire"),
            ("software", "software", "logiciels"),
            ("updates", "updates", "correctifs"),
        ] {
            if stop() {
                return Err("Copie arrêtée. Aucun fichier écrit.".into());
            }
            let read = self.queries.run(&json!({"op":op,"uuid":order.uuid}), |path| client.raw(path, None));
            let mut data = read.map_err(|e| format!("Copie impossible, {label} non lus. {e} Aucun fichier écrit."))?;
            // Une liste partielle garde son avertissement, dans le fichier et à l’écran.
            if !string(&data["warning"]).is_empty() {
                gaps.push((label, string(&data["warning"]).into()));
            }
            copy[key] = if op == "inventory" { data } else { data["packages"].take() };
        }
        copy["warnings"] = gaps.iter().map(|(label, why)| (label.to_string(), json!(why))).collect::<serde_json::Map<_, _>>().into();
        let body = serde_json::to_vec_pretty(&copy).map_err(|_| "Copie de la fiche illisible.")?;
        let mut receipt = crate::desktop::export_config("hostJson", &body)?;
        self.fiche.copy = Some(Copied { uuid: order.uuid, at: Instant::now(), partial: !gaps.is_empty() });
        receipt["message"] = json!(format!("Copie de la fiche de {} enregistrée et relue.", order.name));
        if !gaps.is_empty() {
            let (parts, why): (Vec<_>, Vec<_>) = gaps.into_iter().unzip();
            receipt["warning"] = json!(format!("Copie incomplète ({}). {}", parts.join(", "), why.join(" ")));
        }
        Ok(receipt)
    }
}

#[cfg(all(test, not(windows)))]
mod tests;
