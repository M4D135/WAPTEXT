//! Le contrôleur conserve le périmètre, la session et la validation des opérations.
//! La WebView ne choisit ni l'exécutable ni les chemins de sortie.
#[cfg(all(windows, not(test)))]
use crate::native;
#[cfg(any(windows, test))]
use crate::{acl, profile, transport, wads, Inventory};
/// Compte mémorisé des essais. Il vit avec le serveur fictif, jamais dans le profil
/// Windows. Sans ce serveur, y toucher est une erreur.
#[cfg(test)]
mod native {
    use crate::http::banc::courant;
    pub fn windows_user() -> String {
        "essai".into()
    }
    pub fn saved_user(server: &str) -> Option<String> {
        let banc = courant()?;
        let etat = banc.etat();
        let (s, user, _) = etat.memorise.as_ref()?;
        (s == server).then(|| user.clone())
    }
    pub fn password(server: &str, user: &str) -> Result<String, String> {
        let banc = courant().expect("Accès inattendu au mot de passe mémorisé");
        let etat = banc.etat();
        let garde = etat.memorise.as_ref().filter(|(s, u, _)| s == server && u == user);
        garde.map(|(_, _, secret)| secret.clone()).ok_or_else(|| "Aucun mot de passe mémorisé.".into())
    }
    pub fn remember(server: &str, user: &str, secret: &str) -> Result<(), String> {
        let banc = courant().expect("Écriture de profil inattendue");
        banc.etat().memorise = Some((server.into(), user.into(), secret.into()));
        Ok(())
    }
    pub fn forget() -> Result<(), String> {
        courant().expect("Effacement de profil inattendu").etat().memorise = None;
        Ok(())
    }
    pub fn pick(kind: &str) -> Result<std::path::PathBuf, String> {
        assert!(courant().is_some(), "Sélecteur natif inattendu");
        crate::directory::banc::fichiers::pick(kind)
    }
}
#[cfg(all(test, target_os = "linux"))]
#[path = "session_test.rs"]
mod session_test;
use crate::{deploy, string, waves};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

#[cfg(any(windows, test))]
mod campagnes;
mod campaign;
#[cfg(any(windows, test))]
mod conserve;
#[cfg(any(windows, test))]
pub(crate) mod direct;
#[cfg(any(windows, test))]
mod fiche;
#[cfg(any(windows, test))]
mod lecture;
#[cfg(all(test, not(windows)))]
mod opening_tests;
#[cfg(any(windows, test))]
mod perime;
pub(crate) mod receipts;
mod retour;
mod task_signature;
use crate::controller::Ecran;
use campaign::Campaign;
#[cfg(any(windows, test))]
pub(crate) use lecture::{Etape, Fiches, Lecture, Lue};
#[cfg(any(windows, test))]
pub(crate) use perime::PERIME;

// Réutiliser uniquement la projection de l'audit de connexion. Le relevé
// n’embarque ni les ACL brutes, ni les empreintes des certificats.
fn session_acl(rights: &Value) -> Value {
    const LIMIT: usize = 128;
    let audit = acl::audit(rights, "audit");
    let all = audit["rows"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let rows = all
        .iter()
        .take(LIMIT)
        .map(|row| {
            let scope = string(&row["scope"]);
            let scope = if scope.starts_with("Certificat ") {
                "Certificat"
            } else {
                scope
            };
            json!({"name":row["name"],"scope":scope,"status":row["status"],"level":row["level"]})
        })
        .collect::<Vec<_>>();
    let mut warning = string(&audit["warning"]).to_owned();
    if all.len() > LIMIT {
        warning.push_str(&format!(" Aperçu limité aux {LIMIT} premières entrées."));
    }
    json!({"summary":audit["summary"],"warning":warning,"rows":rows})
}

const CATALOG_CHANGED: &str = "Le paquet ou ses dépendances ont changé au dépôt depuis la préparation. Aucune demande envoyée. Préparez à nouveau l’envoi.";
fn selected(input: &Value, hosts: &[Value]) -> Result<Vec<Value>, String> {
    let ids = input["uuids"]
        .as_array()
        .filter(|x| !x.is_empty())
        .ok_or("Sélectionnez des postes.")?;
    let mut index = HashMap::new();
    for h in hosts {
        let id = string(&h["uuid"]).to_ascii_lowercase();
        if !id.is_empty() && !h["uuidIssue"].is_string() {
            index.entry(id).and_modify(|v| *v = None).or_insert(Some(h));
        }
    }
    let mut unique = HashSet::new();
    ids.iter()
        .map(|value| {
            let key = string(value).to_ascii_lowercase();
            if !unique.insert(key.clone()) {
                return Err("Poste répété dans la sélection.".into());
            }
            index
                .get(&key)
                .copied()
                .flatten()
                .cloned()
                .ok_or_else(|| "Poste absent ou ambigu. Actualisez le parc.".into())
        })
        .collect()
}
fn ticket() -> Result<String, String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 24];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Impossible de préparer le contrôle de l’envoi.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn catalogue(read: &Result<Vec<Value>, String>) -> Value {
    match read {
        Ok(packages) => json!({"packages":campaign::shown(packages)}),
        Err(e) => json!({"error":e}),
    }
}

/// Durée de validité d’un envoi préparé, affichée dans sa confirmation.
const CONFIRM: Duration = Duration::from_secs(180);
struct Pending {
    campaign: bool,
    /// Retour à la version d’avant, préparé après relecture de chaque poste.
    back: bool,
    plan: deploy::Plan,
    token: String,
    created: Instant,
    /// Ce que le dépôt disait du paquet à la préparation d’une installation directe.
    observed: Option<Vec<Value>>,
}
impl Pending {
    fn take(pending: &mut Option<Self>, request: &Value) -> Result<deploy::Plan, String> {
        let p = pending.take().ok_or("Préparez d’abord le déploiement.")?;
        if p.created.elapsed() > CONFIRM {
            return Err("Confirmation expirée. Préparez à nouveau la sélection.".into());
        }
        if request["token"] != p.token || request["answer"] != p.plan.question() {
            return Err("Confirmation incorrecte. Préparez à nouveau la sélection.".into());
        }
        Ok(p.plan)
    }
}
#[cfg(any(windows, test))]
#[derive(Default)]
pub struct Session {
    transport: Option<crate::http::Liaison>,
    queries: crate::queries::Queries,
    permissions: crate::permissions::Permissions,
    imaging: crate::imaging::Imaging,
    seal: Vec<u8>,
    pub(crate) server: String,
    user: String,
    windows_user: String,
    pub(crate) hosts: Fiches,
    pub(crate) revision: u64,
    /// Heure de lecture des fiches affichées.
    stamp: String,
    /// Ces fiches ne sont plus sûres. Rien ne s’écrit d’après elles.
    perime: Option<perime::Perime>,
    /// Le serveur a rendu tout le parc visible, sans limite apparente.
    complet: bool,
    /// Fin du délai demandé par le serveur WAPT.
    attente: Option<crate::clock::Instant>,
    rights: Value,
    /// Heure de la connexion qui a déclaré ces droits, en UTC.
    declared: String,
    /// Ces droits ont été relus depuis la connexion.
    reread: bool,
    inventory: Inventory,
    pending: Option<Pending>,
    campaign: Option<Campaign>,
    prepare: Option<lecture::Prepare>,
    /// Lectures du parc lancées, puis rang de la plus récente reçue.
    ordre: u64,
    recent: u64,
    purge: Option<direct::Purge>,
    /// Postes mis de côté pour la session : UUID en minuscules, nom et raison.
    aside: BTreeMap<String, (String, String)>,
    /// Contrôle avant l’envoi coupé dans les réglages.
    pub(crate) preflight_off: bool,
    /// Réveil, recherche Windows Update et retrait d’une fiche.
    fiche: fiche::Fiche,
    /// Reçus des envois directs coupés dans les réglages. Le contrôleur le
    /// réécrit avant chaque demande.
    pub(crate) sends_off: bool,
    /// Retour à la version d’avant coupé : aucune version n’est gardée ni proposée.
    pub(crate) back_off: bool,
    /// Écran gardé après une coupure, coupé dans les réglages.
    pub(crate) ecran_off: bool,
    /// Campagne gardée pour plus tard, coupée dans les réglages.
    pub(crate) campagne_off: bool,
}
#[cfg(any(windows, test))]
fn user() -> String {
    let name = native::windows_user();
    if name.is_empty() {
        std::env::var("USERNAME").unwrap_or_default()
    } else {
        name
    }
}
#[cfg(any(windows, test))]
pub fn init_info() -> Value {
    let mut status = profile::init().unwrap_or_else(|e| {
        let mut d = profile::discover().unwrap_or_else(|_| json!({}));
        d["source"] = json!(e);
        d
    });
    status["windowsUser"] = json!(user());
    status
}
/// Seul refus qui ferme la session. Un profil illisible un instant la laisse ouverte.
pub(crate) const PROFILE_CHANGED: &str =
    "Le profil ou le certificat HTTPS a changé. Reconnectez-vous.";
const NO_SERVER: &str =
    "Aucun serveur détecté. Ouvrez « Serveur et certificat » pour configurer WAPTEXT.";
/// Ce que la page peut proposer après une ouverture refusée. Une cause inconnue
/// n’ajoute rien : le message reste seul et aucune action n’est inventée.
#[cfg(any(windows, test))]
fn explain(reply: &mut Value, error: &str, sso: bool) {
    use crate::http::cause;
    let seen = cause::opening(error, sso);
    let why = match error {
        NO_SERVER => cause::Cause::of("missing"),
        PROFILE_CHANGED => cause::Cause::of("profile"),
        // Le profil et le fichier CA sont contrôlés sur ce poste, sans le serveur.
        _ => match profile::cause(error) {
            "" => seen,
            local => cause::Cause::of(local),
        },
    };
    decrire(reply, why);
}
/// Sites et rattachements d’après les réglages actuels. Un relevé gardé a pu être
/// écrit avec d’autres : ses anciennes corrections ne servent pas de départ.
#[cfg(any(windows, test))]
fn annoter(hosts: &mut [Value]) {
    for host in hosts.iter_mut() {
        if let Some(fields) = host.as_object_mut() {
            for key in ["siteBeforeLink", "originBeforeLink", "issueBeforeLink", "failing"] {
                fields.remove(key);
            }
        }
        crate::sites::annotate(host);
    }
    crate::studio::locations::enrich(hosts);
}
#[cfg(any(windows, test))]
fn decrire(reply: &mut Value, why: crate::http::cause::Cause) {
    if !why.code.is_empty() {
        reply["cause"] = json!(why.code);
    }
    if !why.issue.is_empty() {
        reply["issue"] = json!(why.issue);
    }
    if let Some(seconds) = why.wait {
        reply["retryAfter"] = json!(seconds);
    }
}
/// Session déjà ouverte sur le profil enregistré, sans serveur ni réseau.
#[cfg(all(test, not(windows)))]
impl Session {
    pub(crate) fn opened(server: &str, user: &str) -> Self {
        Self {
            seal: profile::snapshot().unwrap(),
            server: server.into(),
            user: user.into(),
            revision: 3,
            stamp: "30/12/2026 18:24:00".into(),
            ..Default::default()
        }
    }
    /// Relier la session au serveur fictif d’un essai.
    pub(crate) fn relier(mut self, client: crate::http::Client) -> Self {
        self.transport = Some(crate::http::Liaison::new(client));
        self
    }
}
#[cfg(any(windows, test))]
impl Session {
    /// Ce que `invalidate_deployment` abandonne, par type.
    pub(crate) fn waiting(&self) -> Vec<&'static str> {
        let ready = self.pending.as_ref().filter(|p| p.created.elapsed() <= CONFIRM);
        let mut out = vec![];
        if ready.is_some_and(|p| !p.campaign) {
            out.push("Déploiement à confirmer");
        }
        if ready.is_some_and(|p| p.campaign) || self.campaign.is_some() {
            out.push("Campagne préparée");
        }
        out
    }
    pub(crate) fn invalidate_deployment(&mut self) {
        self.pending = None;
        self.campaign = None;
    }
    /// Envoi, droits et WADS prêts à confirmer. La simulation du panier et
    /// l’avancement de la campagne restent lisibles.
    pub(crate) fn cancel_plans(&mut self) {
        self.pending = None;
        self.purge = None;
        self.permissions.cancel();
        self.imaging.cancel();
        self.fiche.cancel();
    }

    fn check(&self) -> Result<(), String> {
        if self.seal.is_empty() || profile::snapshot()? != self.seal {
            return Err(PROFILE_CHANGED.into());
        }
        Ok(())
    }
    pub fn identity(&self) -> Result<Value, String> {
        if self.user.is_empty() {
            return Err("Connectez-vous au serveur WAPT.".into());
        }
        self.check()?;
        Ok(json!({"server":self.server,"user":self.user}))
    }

    fn agent_target(&self, input: &Value) -> Result<usize, &'static str> {
        let id = string(&input["arg"]);
        let stale = "Poste absent ou ambigu. Actualisez le parc.";
        if self.revision == 0
            || input["revision"] != self.revision
            || id.is_empty()
            || id == "00000000-0000-0000-0000-000000000000"
        {
            return Err(stale);
        }
        let mut matches = self.hosts.iter().enumerate().filter(|(_, h)| {
            let key = string(&h["uuid"]).trim_matches(['{', '}']);
            key.eq_ignore_ascii_case(id)
        });
        let (index, host) = matches.next().ok_or(stale)?;
        if matches.next().is_some() || host["uuid"] != input["arg"] || host["uuidIssue"].is_string() {
            return Err(stale);
        }
        Ok(index)
    }

    fn remember_agent(&mut self, index: usize, data: &mut Value) -> Result<(), &'static str> {
        let invalid = "Relevé de l’agent incohérent. Actualisez le parc.";
        let h = self.hosts.get_mut(index).ok_or(invalid)?;
        let users = data["relationUsers"].as_array().ok_or(invalid)?;
        if data["uuid"] != h["uuid"]
            || users.len() > 1
            || users.iter().any(|u| u["source"] != "wmi")
        {
            return Err(invalid);
        }
        // Seule la projection Rust de ce relevé peut alimenter l'index en mémoire.
        // L'absence de compte dans un relevé valide remplace une observation ancienne.
        let observations = h["relationUsers"].as_array_mut().ok_or(invalid)?;
        observations.retain(|u| u["source"] != "wmi");
        observations.extend_from_slice(users);
        h["agentUsersRead"] = json!(true);
        data["revision"] = json!(self.revision);
        Ok(())
    }

    pub(crate) fn api(
        &mut self,
        input: Value,
        _root: &Path,
        stop: impl Fn() -> bool,
        progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        if input["op"] == "apply" {
            return self.appliquer(&input);
        }
        match self.preparer(input, &stop, progress)? {
            Etape::Faite(data) => Ok(data),
            Etape::Lire(lecture) => {
                let lue = lecture.lire(&stop);
                self.valider(lue, stop())
            }
        }
    }
    /// Contrôler la demande et ouvrir la session si besoin.
    fn preparer(
        &mut self,
        mut input: Value,
        stop: impl Fn() -> bool,
        mut progress: impl FnMut(Value),
    ) -> Result<Etape, String> {
        let op = string(&input["op"]).to_owned();
        let mut config = json!({});
        if op == "kept" {
            return self.ouvrir_conserve(&input).map(Etape::Faite);
        }
        if op == "probe" || (op == "connect" && self.server.is_empty()) {
            config = self.decouvrir()?;
        }
        if op == "probe" {
            // La fiche relue remplace l’origine et le certificat affichés au lancement.
            config["server"] = json!(self.server);
            config["savedUser"] = json!(native::saved_user(&self.server).unwrap_or_default());
            config["windowsUser"] = json!(self.windows_user);
            config["ssoSupported"] = json!(true);
            return Ok(Etape::Faite(config));
        }
        self.check()?;
        if op == "connect" {
            if self.transport.is_some() {
                return Err("Déconnectez-vous avant de changer de compte.".into());
            }
            if input["saved"] == true {
                if input["sso"] == true || input["server"] != self.server {
                    return Err("Profil incompatible avec la demande.".into());
                }
                input["password"] = json!(native::password(&self.server, string(&input["user"]))
                    .inspect_err(|_| crate::http::cause::mark("password"))?);
            }
        } else if op != "probe" {
            self.identity()?;
            if let Some(attente) = self.patienter() {
                return Ok(Etape::Faite(attente));
            }
        }
        if op == "notes" {
            // Le carnet est sur ce PC. Illisible, il ne ferme pas la session.
            let kept = crate::carnet::notes(&self.identity()?);
            return Ok(Etape::Faite(kept.unwrap_or_else(|e| json!({"error":e,"closed":false}))));
        }
        if op == "warranties" {
            let kept = crate::carnet::warranties(&self.identity()?);
            return Ok(Etape::Faite(kept.unwrap_or_else(|e| json!({"error":e,"closed":false}))));
        }
        if matches!(op.as_str(), "tracking" | "tasks")
            && input["revision"].as_u64() != Some(self.revision)
        {
            return Ok(Etape::Faite(
                json!({"error":"Le parc a changé. Rouvrez le suivi.","closed":false}),
            ));
        }
        let mut task = transport::task(&input, &self.server, &self.windows_user)?;
        // La version d’avant vient du coffre. Illisible, la fiche reste utile sans elle.
        if op == "packageCard" && !self.back_off {
            match retour::known(&self.server, &self.user, string(&task["package"])) {
                Ok(before) => task["before"] = before,
                Err(e) => task["backIssue"] = json!(e),
            }
        }
        if op == "roles" {
            // Seul un administrateur du serveur lit tous les comptes.
            task["mine"] = self.rights["roles"].clone();
            task["entire"] = json!(self.rights["user_acls"]["admin"] == true);
        }
        let agent_target = if op == "agentUsers" {
            match self.agent_target(&input) {
                Ok(index) => Some(index),
                Err(e) => return Ok(Etape::Faite(json!({"error":e,"closed":false}))),
            }
        } else {
            None
        };
        if stop() {
            return Err("Opération arrêtée.".into());
        }
        if op == "connect" {
            progress(
                json!({"status":if task["sso"]==true{"Authentification Kerberos…"}else{"Ouverture de la session WAPT…"},"canStop":true}),
            );
            let client = crate::http::Client::login(&task, &self.seal)?;
            self.changer_de_compte(&client.user);
            self.rights = client.rights.clone();
            self.declared = crate::clock::iso(crate::clock::utc());
            self.reread = false;
            self.transport = Some(crate::http::Liaison::new(client));
            self.check()?;
            progress(json!({"status":"Session ouverte. Lecture de l’inventaire…","canStop":true}));
        }
        let client = self
            .transport
            .as_ref()
            .ok_or("Connectez-vous au serveur WAPT.")?
            .partager();
        if matches!(op.as_str(), "connect" | "hosts") {
            self.ordre += 1;
        }
        Ok(Etape::Lire(Box::new(Lecture {
            op,
            input,
            task,
            agent: agent_target,
            revision: self.revision,
            ordre: self.ordre,
            seal: self.seal.clone(),
            queries: self.queries.clone(),
            client,
        })))
    }
}
#[cfg(any(windows, test))]
impl Lecture {
    /// Interroger le serveur, sans la session. Peut durer dans un autre fil.
    pub(crate) fn lire(mut self, stop: impl Fn() -> bool) -> Lue {
        let Self { op, input, task, seal, queries, client, .. } = &mut self;
        let mut problem = None;
        // Une ancienne réponse de ce fil n’explique pas cette lecture. La cause d’une
        // ouverture se lit plus tard, avec le mode de connexion.
        let opening = op == "connect";
        if !opening {
            crate::http::cause::forget();
        }
        let reply = queries.run(task, |path| {
            if stop() {
                return Err("Opération arrêtée.".into());
            }
            // Le lecteur a contrôlé l’UUID du relevé. La WebView ne fournit
            // ni URL, ni enveloppe signée, ni paramètres du certificat.
            let result = (|| {
                if *op == "tasks" && input["signed"] == true {
                    if !client.writable || !path.starts_with("/api/v3/host_tasks_status?") {
                        return Err("Lecture signée indisponible sur cette version.".into());
                    }
                    let claim = task_signature::claim(string(&task["uuid"]).trim(), &stop)?;
                    if stop() || profile::snapshot()? != *seal {
                        return Err("Suivi interrompu ou profil modifié.".into());
                    }
                    client.raw("/api/v3/host_tasks_status", Some(claim))
                } else {
                    client.raw(path, None)
                }
            })();
            result.map_err(|e| {
                problem = Some(e.clone());
                e
            })
        });
        let time =
            time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
        let stamp = format!(
            "{:02}/{:02}/{} {:02}:{:02}:{:02}",
            time.day(),
            time.month() as u8,
            time.year(),
            time.hour(),
            time.minute(),
            time.second()
        );
        let cause = if opening || reply.is_ok() {
            Default::default()
        } else {
            crate::http::cause::reading()
        };
        Lue { lecture: self, reply, problem, cause, stamp }
    }
}
#[cfg(any(windows, test))]
impl Session {
    /// Prendre en compte la réponse. Seule cette étape modifie la session.
    fn valider(&mut self, lue: Lue, arret: bool) -> Result<Value, String> {
        let Lue { lecture, reply, problem, cause, stamp } = lue;
        let Lecture { op, input, task, agent: agent_target, mut queries, client, .. } = lecture;
        if queries.expired() {
            self.queries = std::mem::take(&mut queries);
        }
        let mut data = match reply {
            _ if arret => return Err("Opération arrêtée.".into()),
            _ if client.closed() => {
                return Err(
                    problem.unwrap_or_else(|| "Session interrompue. Reconnectez-vous.".into())
                )
            }
            Ok(d) => d,
            Err(e) if op != "connect" && !self.queries.expired() => {
                return Ok(self.refuser(&op, lecture.ordre, problem.unwrap_or(e), cause))
            }
            Err(e) => return Err(problem.unwrap_or(e)),
        };
        // En tâche de fond, un autre relevé a pu être affiché entre-temps.
        let actuel = lecture.revision == self.revision;
        if !actuel && matches!(op.as_str(), "tracking" | "tasks" | "agentUsers" | "extended") {
            return Ok(
                json!({"error":"Le parc a changé pendant cette lecture. Relancez-la.","closed":false}),
            );
        }
        data["stamp"] = json!(&stamp);
        data["server"] = json!(self.server);
        data["user"] = json!(self.user);
        data["method"] = json!(client.method);
        data["mtls"] = json!(client.mtls);
        data["serverVersion"] = json!(client.version);
        data["writable"] = json!(client.writable);
        data["gestures"] = json!(client.gestures);
        self.check()?;
        if op == "connect" {
            if input["saved"] != true && input["sso"] != true {
                let save = if input["remember"] == true {
                    native::remember(
                        &self.server,
                        &self.user,
                        task["password"].as_str().unwrap_or(""),
                    )
                } else if native::saved_user(&self.server).is_some() {
                    native::forget()
                } else {
                    Ok(())
                };
                if save.is_err() {
                    for key in ["warning", "warningWithoutUuid"] {
                        if key == "warning" || data[key].is_string() {
                            data[key] = json!(format!("{} Préférence de connexion non enregistrée.", string(&data[key])).trim());
                        }
                    }
                }
            }
        }
        if data["user"] != self.user {
            return Err("La session WAPT a changé.".into());
        }
        if op == "inventory" && actuel {
            crate::queries::hardware::remember(&mut self.hosts, &data);
        }
        if op == "extended" {
            // Les fiches lues rejoignent le parc affiché, jamais un autre.
            crate::queries::extended::finish(&self.hosts, &mut data)?;
            crate::queries::extended::remember(&mut self.hosts, &data["extended"]["rows"]);
            data["revision"] = json!(self.revision);
        }
        if op == "packageCard" && task["backIssue"].is_string() {
            data["backIssue"] = task["backIssue"].clone();
        }
        if op == "tasks" {
            self.fiche.queued(&data, input["signed"] == true);
        }
        if op == "myRights" {
            self.relire(&mut data)
        }
        if op == "wakeInfo" && actuel {
            self.fiche.woke(&data);
        }
        if let Some(index) = agent_target {
            if let Err(e) = self.remember_agent(index, &mut data) {
                return Ok(json!({"error":e,"closed":false}));
            }
        }
        if op == "connect" || op == "hosts" {
            self.installer(&mut data)?;
            self.queries = queries;
            self.recent = self.recent.max(lecture.ordre);
            self.complet = data["partial"] != true;
            self.rajeunir(lecture.ordre);
            self.completer(&mut data);
        }
        Ok(data)
    }
    /// Poser un relevé, lu sur le serveur ou gardé sur ce PC, à la place de l’ancien.
    fn installer(&mut self, data: &mut Value) -> Result<(), String> {
        self.invalidate_deployment();
        self.imaging = self.imaging.renew();
        self.permissions = Default::default();
        if let Some(hosts) = data["hosts"].as_array_mut() {
            annoter(hosts);
        }
        self.hosts = data["hosts"]
            .as_array()
            .ok_or("Inventaire WAPT incomplet.")?
            .clone()
            .into();
        self.mark_aside();
        // Ce relevé remplace celui qui attendait peut-être d’être affiché.
        self.prepare = None;
        // Deux sessions ayant les mêmes postes ne partagent jamais leurs références.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.revision = NEXT.fetch_add(1, Ordering::Relaxed);
        data["revision"] = json!(self.revision);
        self.stamp = string(&data["stamp"]).to_owned();
        Ok(())
    }
    /// Ce que la page affiche avec le relevé, une fois son état connu.
    fn completer(&mut self, data: &mut Value) {
        self.marquer(data);
        self.inventory.process(data);
        self.droits(data);
        match crate::prefs::supervision(&json!({"server": self.server, "user": self.user})) {
            Ok(boards) => data["supervision"] = boards,
            // Sans cette phrase, la page montrerait le tableau de départ comme si rien n’existait.
            Err(why) => data["supervisionIssue"] = json!(why),
        }
        data["sends"] = self.sends();
        data["keptCampaign"] = self.campagne_gardee();
    }
    fn droits(&self, data: &mut Value) {
        data["sessionAcl"] = session_acl(&self.rights);
        data["sessionCan"] = acl::able(&self.rights, &self.declared);
        data["sessionCan"]["reread"] = json!(self.reread);
    }
    /// Les droits relus remplacent ceux de la connexion, avec leur date. Une lecture refusée,
    /// absente ou illisible n’y touche pas. La réponse du serveur ne va jamais à la page.
    fn relire(&mut self, data: &mut Value) {
        let acls = data.as_object_mut().and_then(|d| d.remove("acls"));
        if let (true, Some(acls)) = (data["state"] == "ok", acls) {
            self.rights["user_acls"] = acls;
            self.declared = crate::clock::iso(crate::clock::utc());
            self.reread = true;
        }
        self.droits(data)
    }
    /// Envois directs sans résultat confirmé, pour ce compte et ce serveur.
    fn sends(&self) -> Value {
        if self.sends_off {
            return Value::Null;
        }
        direct::view(&self.server, &self.user, &self.hosts)
    }
    /// Un reçu sans relecture conforme bloque le même paquet sur les mêmes postes.
    fn check_sends(&self, preview: &Value) -> Result<Option<Value>, String> {
        if self.sends_off {
            return Ok(None);
        }
        direct::conflict(&self.server, &self.user, preview)
    }
    /// Reçu, envoi, puis bilan. Rien n’est émis si le reçu ne peut pas s’écrire.
    fn send_direct(
        &self,
        plan: deploy::Plan,
        exe: &Path,
        config: &Path,
        stop: impl Fn() -> bool,
        mut progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        if self.sends_off {
            return plan.execute(exe, config, stop, progress);
        }
        let track = direct::reserve(&self.server, &self.user, &plan.preview())?;
        let result = plan.execute(exe, config, || track.broken() || stop(), |p| {
            if p["phase"] == "dispatch" {
                track.advance(p["done"].as_u64());
            }
            progress(p);
        });
        match result {
            // execute ne renvoie Err que pendant les contrôles avant dispatch.
            Err(e) => {
                track.cancel();
                Err(e)
            }
            Ok(mut data) => {
                track.finish(&mut data);
                data["sends"] = self.sends();
                Ok(data)
            }
        }
    }
    fn read_sends(
        &mut self,
        stop: &dyn Fn() -> bool,
        progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        let client = self
            .transport
            .as_mut()
            .ok_or("Connectez-vous au serveur WAPT.")?;
        let get = |uri: &str| client.raw(uri, None).map_err(|e| (e, client.closed()));
        let owner = (self.server.as_str(), self.user.as_str());
        direct::reread(owner, &self.hosts, &mut self.queries, get, stop, progress)
    }
    pub(crate) fn wads_off(&mut self, off: bool) {
        self.imaging.unchecked = off;
    }
    /// La marque suit l’UUID : elle passe d’un relevé au suivant et disparaît avec la session.
    fn mark_aside(&mut self) {
        if self.aside.is_empty() && !self.hosts.iter().any(|h| h.get("aside").is_some()) {
            return;
        }
        for h in self.hosts.iter_mut() {
            let kept = self.aside.get(&string(&h["uuid"]).to_ascii_lowercase()).filter(|_| !h["uuidIssue"].is_string());
            match (kept, h.as_object_mut()) {
                (Some((_, why)), Some(fields)) => drop(fields.insert("aside".into(), json!(why))),
                (None, Some(fields)) => drop(fields.remove("aside")),
                _ => (),
            }
        }
    }
    /// Fonction coupée : plus rien ne pourrait rendre ces postes depuis l’écran.
    pub(crate) fn drop_aside(&mut self) {
        self.aside.clear();
        self.mark_aside();
    }
    /// Le relevé gardé sur ce PC n’emporte pas une décision de la session.
    fn sans_mise_de_cote(&self) -> Fiches {
        let mut hosts = self.hosts.clone();
        if !self.aside.is_empty() {
            for h in hosts.iter_mut() {
                h.as_object_mut().map(|fields| fields.remove("aside"));
            }
        }
        hosts
    }
    /// Écarter des postes des lots, ou les rendre avec une raison vide. Rien ne part au serveur.
    pub(crate) fn set_aside(&mut self, v: &Value) -> Result<Value, String> {
        let why = string(&v["reason"]).trim();
        if why.chars().count() > 120 || why.chars().any(char::is_control) {
            return Err("Écrivez une raison de 120 caractères au plus, sur une ligne.".into());
        }
        if why.is_empty() {
            // Un poste absent du nouveau relevé se rend aussi.
            for id in v["uuids"].as_array().into_iter().flatten() {
                self.aside.remove(&string(id).to_ascii_lowercase());
            }
        } else {
            for h in selected(v, &self.hosts)? {
                self.aside.insert(string(&h["uuid"]).to_ascii_lowercase(), (string(&h["name"]).into(), why.into()));
            }
        }
        // Une demande déjà préparée peut viser ce poste.
        self.pending = None;
        self.imaging.cancel();
        self.mark_aside();
        Ok(json!({"aside":self.aside.iter().map(|(id, (name, why))| json!({"uuid":id,"name":name,"reason":why})).collect::<Vec<_>>()}))
    }
    /// Relire le catalogue et juger ces paquets, dépendances comprises.
    fn observe(&mut self, names: &[String], stop: &dyn Fn() -> bool) -> Result<Vec<Value>, String> {
        let client = self.transport.as_ref().ok_or("Connectez-vous au serveur WAPT.")?;
        let rows = self.queries.campaign_rows(None, |uri| {
            if stop() {
                return Err("Lecture interrompue.".into());
            }
            client.raw(uri, None)
        })?;
        campaign::project(names, &rows)
    }
    /// Client de ce PC, certificat de signature et paquets. Un point illisible n’efface pas les autres.
    fn preflight(&mut self, v: &Value, stop: &dyn Fn() -> bool) -> Value {
        let mut out = profile::exe()
            .and_then(|exe| deploy::capabilities(&exe))
            .unwrap_or_else(|e| json!({"available":false,"reason":e}));
        out["certificate"] = match profile::check_personal("") {
            Ok(_) => json!({"valid":true}),
            Err(e) => json!({"valid":false,"reason":e}),
        };
        if v["packages"].as_array().is_some_and(|p| !p.is_empty()) {
            let read = self.identity().and_then(|_| campaign::basket(v)).and_then(|names| self.observe(&names, stop));
            out["catalog"] = catalogue(&read);
        }
        out
    }
    // L'aperçu vient du plan Rust validé, jamais des données du formulaire.
    fn check_direct(&self, preview: &Value) -> Result<(), String> {
        if preview["op"] != "install" {
            return Ok(());
        }
        let name = string(&preview["package"]);
        if self.campaign.as_ref().is_some_and(|c| c.contains(name)) {
            return Err(
                "Paquet du panier actif. Utilisez l’étape de campagne ou fermez sa simulation."
                    .into(),
            );
        }
        let keys = preview["targets"]
            .as_array()
            .ok_or("Cibles manquantes.")?
            .iter()
            .map(|h| receipts::key(&self.server, &self.user, string(&h["uuid"]), name));
        if receipts::unresolved(keys)? {
            return Err("Demande de campagne non vérifiée sur au moins un poste. Reprenez le panier et relisez les états WAPT avant tout nouvel envoi.".into());
        }
        Ok(())
    }

    /// La version de chaque poste avant une installation. Un échec n’empêche jamais l’envoi.
    fn note_before(&mut self, preview: &Value, stop: &dyn Fn() -> bool) {
        if self.back_off || preview["op"] != "install" || stop() {
            return;
        }
        let Some(client) = self.transport.as_ref() else { return };
        let rows = self.queries.campaign_rows(Some(string(&preview["package"])), |uri| client.raw(uri, None));
        retour::before(&self.server, &self.user, preview, rows);
    }
    /// Retour préparé poste par poste. Tout est relu, puis le plan ordinaire prend la suite.
    fn go_back(&mut self, v: &Value, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        use crate::depot::Step;
        self.pending = None;
        let step = match string(&v["operation"]) {
            "remove" => Step::Remove,
            "install" => Step::Install,
            _ => return Err("Un retour désinstalle ou réinstalle. Rien d’autre.".into()),
        };
        let uuids = retour::distinct(&v["uuids"])?;
        let name = string(&v["package"]);
        let plan = deploy::plan(&json!({"op":v["operation"],"package":name,"uuids":uuids}), &self.hosts)?;
        if let Some(refusal) = self.check_sends(&plan.preview())? {
            return Ok(refusal);
        }
        let before = retour::known(&self.server, &self.user, name)?;
        let client = self.transport.as_ref().ok_or("Connectez-vous au serveur WAPT.")?;
        let lines = self.queries.check_back(name, step, &uuids, &before, |uri| {
            if stop() {
                return Err("Lecture interrompue.".into());
            }
            client.raw(uri, None)
        });
        if stop() {
            return Err("Lecture interrompue.".into());
        }
        let lines = lines?;
        let mut p = self.preview(plan, false)?;
        if let Some(pending) = self.pending.as_mut() {
            pending.back = true;
        }
        let left = self.pending.as_ref().map_or(CONFIRM, |p| CONFIRM.saturating_sub(p.created.elapsed()));
        crate::effects::rollback(&p, &lines)?.join(&mut p, left);
        p["lines"] = json!(lines);
        p["rollback"] = json!(true);
        Ok(p)
    }
    /// Comparer une archive au dépôt de cette session. `None` : dépôt non lu.
    pub(crate) fn published(&self, name: &str, version: &str) -> Option<Value> {
        let client = self.transport.as_ref()?;
        let rows = self.queries.clone().campaign_rows(None, |uri| client.raw(uri, None)).ok()?;
        let check = crate::depot::Depot::read(&rows).ok()?.publish(name, version);
        let text = format!("{} Dépôt comparé : {}.", crate::depot::compared(&check, name, version), self.server);
        Some(json!({"state":check["state"],"text":text}))
    }

    fn preview(&mut self, plan: deploy::Plan, campaign: bool) -> Result<Value, String> {
        let token = ticket()?;
        let mut p = plan.preview();
        let targets: HashSet<_> = p["targets"].as_array().into_iter().flatten().map(|t| string(&t["uuid"]).to_ascii_lowercase()).collect();
        let kept = self.hosts.iter().find(|h| waves::aside(h).is_some() && targets.contains(&string(&h["uuid"]).to_ascii_lowercase()));
        if let Some(h) = kept {
            return Err(waves::refusal(h));
        }
        if !campaign {
            self.check_direct(&p)?;
        }
        if let Some(refusal) = self.check_sends(&p)? {
            return Err(string(&refusal["message"]).into());
        }
        p["token"] = json!(token);
        p["server"] = json!(self.server);
        let created = Instant::now();
        crate::effects::deployment(&p, campaign)?
            .join(&mut p, CONFIRM.saturating_sub(created.elapsed()));
        self.pending = Some(Pending {
            campaign,
            back: false,
            plan,
            token,
            created,
            observed: None,
        });
        Ok(p)
    }

    fn campaign(&mut self, v: &Value, stop: &dyn Fn() -> bool) -> Result<Value, String> {
        let op = string(&v["op"]);
        if op != "DeployConfirm" {
            self.pending = None;
        }
        if op == "CampaignPreview" {
            self.campaign = None;
        }
        let client = self
            .transport
            .as_ref()
            .ok_or("Connectez-vous au serveur WAPT.")?;
        let queries = &mut self.queries;
        let mut read = |package: Option<&str>| -> Result<Vec<Value>, String> {
            let rows = queries.campaign_rows(package, |uri| {
                if stop() {
                    return Err("Lecture interrompue.".into());
                }
                client.raw(uri, None)
            })?;
            if stop() {
                return Err("Lecture interrompue.".into());
            }
            Ok(rows)
        };
        if op == "CampaignPreview" {
            let mut c = Campaign::create(v, &self.hosts, self.revision, ticket()?, || read(None))?;
            let resume = match v["resume"] == true {
                true => Some(c.resume(&campagnes::relire(&self.server, &self.user)?, &self.hosts)),
                false => None,
            };
            let mut preview = c.preview();
            if let Some(resume) = resume {
                preview["resume"] = resume;
            }
            self.campaign = Some(c);
            return Ok(preview);
        }
        let c = self
            .campaign
            .as_mut()
            .ok_or("Refaites la simulation de campagne.")?;
        if op != "DeployConfirm" {
            c.check(v, self.revision)?;
        }
        if let Err(message) = c.validate_catalog(&read(None)?) {
            self.campaign = None;
            return Err(message);
        }
        let rows = read(Some(c.name()))?;
        if op == "CampaignRead" {
            let keys = c.keys(&self.hosts, &self.server, &self.user);
            let mut view = c.inspect(&self.hosts, &rows, &keys)?;
            // Une réponse perdue se lève par la file du poste, jamais par un nouvel envoi.
            let mut seen = 0;
            for (place, uuid) in c.doubts(&self.hosts) {
                let file = queries.run(&json!({"op":"tasks","uuid":uuid}), |uri| {
                    if stop() {
                        return Err("Lecture interrompue.".into());
                    }
                    client.raw(uri, None)
                });
                if file.is_ok_and(|f| campagnes::attendue(&f, c.name())) {
                    c.arrived(place);
                    seen += 1;
                }
            }
            if seen > 0 {
                view = c.view();
                view["queued"] = json!(seen);
            }
            return Ok(self.suivre_campagne(view));
        }
        let plan = c.prepare(&self.hosts, &rows)?;
        if op == "DeployConfirm" {
            // Le plan original reste le seul consommable. Refaire le calcul
            // ici sert uniquement à détecter une modification depuis l'aperçu.
            return Ok(plan.preview());
        }
        self.preview(plan, true)
    }

    fn admin(
        &mut self,
        v: &Value,
        stop: impl Fn() -> bool,
        progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        let op = string(&v["op"]);
        match op {
            "CampaignClose" => {
                if self.campaign.as_ref().is_some_and(|c| v["id"] != c.id()) {
                    return Err("La simulation active a changé. Vérifiez le panier.".into());
                }
                self.invalidate_deployment();
                return Ok(json!({}));
            }
            "LogsRead" => return crate::diagnostics::read(),
            "LogsExport" => return crate::diagnostics::export(),
            "LogsFolder" => return crate::diagnostics::reveal(),
            // Ce que ce PC garde se consulte et s’efface sans session.
            "LocalState" => return crate::releves::etat(),
            "LocalKeep" => return self.regler_conservation(v),
            "LocalErase" => {
                let effaces = crate::releves::effacer()?;
                // La simulation ouverte continue, sans récrire ce qui vient d’être effacé.
                if let Some(c) = self.campaign.as_mut() {
                    c.kept = false;
                }
                let mut etat = crate::releves::etat()?;
                etat["erased"] = json!(effaces);
                return Ok(etat);
            }
            "LocalPreview" => return crate::local::preview(string(&v["part"])),
            "LocalClear" => return crate::local::clear(string(&v["part"]), string(&v["seal"])),
            "CheckPersonal" => return profile::check_personal(string(&v["personal"])),
            // Lecture publique d’une adresse. La session et le profil restent intacts.
            "TestServer" => {
                let (server, pem) =
                    profile::trust(string(&v["server"]), string(&v["certificate"]))?;
                return crate::http::reach(&server, &pem);
            }
            "Certificate" | "PersonalCertificate" | "SetupTLS" | "DiscoverTLS" => {
                if self.transport.is_some() {
                    return Err("Déconnectez-vous avant de modifier le profil.".into());
                }
                if op == "PersonalCertificate" {
                    let path = native::pick("personal")?;
                    return Ok(
                        json!({"personal":path,"personalRemote":path.to_str().is_some_and(profile::remote)}),
                    );
                }
                if op == "DiscoverTLS" {
                    return profile::discover();
                }
                if op == "Certificate" {
                    return Ok(json!({"certificate":native::pick("cert")?}));
                }
                *self = Self::default();
                let mut info = if let Some(personal) = v["personal"].as_str() {
                    profile::save_with_personal(
                        string(&v["server"]),
                        string(&v["certificate"]),
                        personal,
                    )?
                } else {
                    profile::save(string(&v["server"]), string(&v["certificate"]))?
                };
                info["windowsUser"] = json!(user());
                return Ok(info);
            }
            "Capabilities" if v["packages"].is_array() => return Ok(self.preflight(v, &stop)),
            "Capabilities" => return deploy::capabilities(&profile::exe()?),
            "WadsInspect" => {
                let mut data = wads::inspect(&native::pick("folder")?)?;
                self.imaging.inspected(&mut data);
                return Ok(data);
            }
            "AclFile" => {
                let file = native::pick("ini")?;
                let meta = file
                    .symlink_metadata()
                    .map_err(|_| "Fichier inaccessible.")?;
                if !meta.is_file()
                    || meta.len() > 1024 * 1024
                    || !file
                        .file_name()
                        .unwrap_or_default()
                        .eq_ignore_ascii_case("waptserver.ini")
                {
                    return Err(
                        "Sélectionnez un fichier local waptserver.ini de moins de 1 Mo.".into(),
                    );
                }
                let text = std::fs::read_to_string(file)
                    .map_err(|_| "Configuration illisible. Format UTF-8 requis.")?;
                return acl::review_ini(text.trim_start_matches('\u{feff}'));
            }
            _ => (),
        }
        self.identity()?;
        if op.starts_with("Permissions") || op.starts_with("Imaging") {
            let client = self
                .transport
                .as_ref()
                .ok_or("Connectez-vous au serveur WAPT.")?;
            if !client.writable
                && matches!(
                    op,
                    "PermissionsPreview" | "PermissionsApply" | "ImagingPrepare" | "ImagingConfirm"
                )
            {
                return Err("Écriture indisponible. WAPTEXT doit identifier WAPT Enterprise 2.6.1 (révision 17765 à 17901 si précisée).".into());
            }
            let seal = &self.seal;
            let call = |path: &str, data: Option<Value>| {
                if stop() {
                    return Err("Opération arrêtée.".into());
                }
                if data.is_some() && profile::snapshot()? != *seal {
                    return Err("Profil modifié depuis la connexion. Envoi annulé.".into());
                }
                client.admin(path, data)
            };
            return if op.starts_with("Imaging") {
                self.imaging.run(v, &self.hosts, call)
            } else {
                self.permissions.run(v, &self.user, call)
            };
        }
        match op {
            "wake" | "wuaScan" | "removeHost" | "cancelTask" => self.envoyer(v, &stop),
            "HostCopy" => self.copier(v, &stop),
            "SetAside" => self.set_aside(v),
            "Acl" => Ok(acl::audit(&self.rights, string(&v["profile"]))),
            "WadsPrepare" => wads::prepare(&selected(v, &self.hosts)?),
            "WadsSave" => {
                let group = selected(v, &self.hosts)?;
                wads::save_new(&native::pick("save")?, &group)
            }
            "CampaignPreview" | "CampaignRead" | "CampaignPrepare" => self.campaign(v, &stop),
            "CampaignKeep" | "CampaignRestore" | "CampaignForget" | "CampaignDecide" | "CampaignRetry" => {
                self.conduire(v)
            }
            "Deploy" if !v["rollback"].is_null() => self.go_back(v, &stop),
            "Deploy" => {
                self.pending = None;
                let plan = deploy::plan(
                    &json!({"op":v["operation"],"package":v["package"],"uuids":v["uuids"]}),
                    &self.hosts,
                )?;
                // La page propose de relire les états. Aucun plan n’est gardé.
                if let Some(refusal) = self.check_sends(&plan.preview())? {
                    return Ok(refusal);
                }
                let mut p = self.preview(plan, false)?;
                if p["op"] == "install" && !self.preflight_off {
                    let read = self.observe(&[string(&p["package"]).into()], &stop);
                    if stop() || self.queries.expired() {
                        self.pending = None;
                        return Err(read.err().unwrap_or_else(|| "Lecture interrompue.".into()));
                    }
                    // Non lu reste « inconnu » : l’agent peut suivre un autre dépôt que ce serveur.
                    p["catalog"] = catalogue(&read);
                    if let Some(pending) = &mut self.pending {
                        pending.observed = read.ok();
                    }
                }
                Ok(p)
            }
            "SendsRead" | "SendsPurge" | "SendsPurgeConfirm" if self.sends_off => {
                Err("Fonction désactivée dans la configuration.".into())
            }
            "SendsRead" => self.read_sends(&stop, progress),
            "SendsPurge" => {
                self.purge = None;
                let purge = direct::Purge::prepare(&self.server, &self.user, v, ticket()?)?;
                let view = purge.view();
                self.purge = Some(purge);
                Ok(view)
            }
            "SendsPurgeConfirm" => {
                self.purge
                    .take()
                    .ok_or("Choisissez d’abord les reçus à retirer.")?
                    .confirm(&self.server, &self.user, v)?;
                Ok(json!({"message":"Reçus retirés. Aucune demande envoyée.","sends":self.sends()}))
            }
            "DeployConfirm" => {
                let campaign = self.pending.as_ref().is_some_and(|p| p.campaign);
                let created = self.pending.as_ref().map(|p| p.created);
                let back = self.pending.as_ref().is_some_and(|p| p.back);
                let observed = self.pending.as_mut().and_then(|p| p.observed.take());
                let plan = Pending::take(&mut self.pending, v)?;
                if campaign {
                    let checked = self.campaign(v, &stop)?;
                    if created.is_none_or(|t| t.elapsed() > CONFIRM)
                        || plan.preview() != checked
                    {
                        return Err("Le plan de campagne a changé. Relisez les états.".into());
                    }
                    self.check()?;
                }
                let exe = profile::exe()?;
                let config = profile::config()?;
                if !campaign {
                    self.check_direct(&plan.preview())?;
                    if let Some(before) = observed {
                        let name = string(&plan.preview()["package"]).to_owned();
                        let now = self.observe(&[name], &stop).map_err(|e| format!("Catalogue non relu, aucune demande envoyée. {e}"))?;
                        if now != before {
                            return Err(CATALOG_CHANGED.into());
                        }
                    }
                    if back {
                        // Sans cette trace, la relecture ne saurait pas dire l’issue du pas.
                        retour::step(&self.server, &self.user, &plan.preview())?;
                    } else {
                        self.note_before(&plan.preview(), &stop);
                    }
                    return self.send_direct(plan, &exe, &config, stop, progress);
                }
                if let Some(refusal) = self.check_sends(&plan.preview())? {
                    return Err(string(&refusal["message"]).into());
                }
                self.note_before(&plan.preview(), &stop);
                let c = self.campaign.as_mut().ok_or("Campagne absente.")?;
                let keys = c.keys(&self.hosts, &self.server, &self.user);
                let stamp = receipts::reserve(&keys, &c.states())?;
                let mut result = match plan.execute(&exe, &config, stop, progress) {
                    Ok(r) => r,
                    // execute ne renvoie Err que pendant les contrôles avant dispatch.
                    Err(e) => {
                        receipts::release(&keys, &c.states(), stamp, true)?;
                        return Err(e);
                    }
                };
                c.record(&self.hosts, &result);
                if receipts::release(&keys, &c.states(), stamp, false).is_err() {
                    result["message"] = json!(
                        "Reçu incomplet. Contrôlez les demandes dans WAPT avant de reprendre."
                    );
                }
                let step = c.view();
                result["step"] = self.suivre_campagne(step);
                Ok(result)
            }
            _ => Err("Commande de pilotage inconnue.".into()),
        }
    }
    pub fn handle(
        &mut self,
        v: Value,
        root: &Path,
        gui: &dyn Ecran,
        flag: &AtomicU8,
    ) -> String {
        self.handle_with_metrics(v, root, gui, flag, || None)
    }
    /// Phase notée dans le diagnostic. Une chaîne vide ne note rien.
    pub(crate) fn phase(v: &Value) -> String {
        match string(&v["op"]) {
            "probe" | "DiscoverTLS" => "discover",
            "connect" if v["sso"] == true => "kerberos",
            "connect" => "password",
            "PersonalCertificate" => "signature",
            "SetupTLS" => "profile",
            "Certificate" => "ca",
            "TestServer" => "server_test",
            "reports" => "report",
            "tracking" | "tasks" | "agentUsers" | "wakeInfo" | "wake" | "wuaScan"
            | "removeHost" | "HostCopy" | "cancelTask" => "host",
            "fleetRead" | "fleetSoftware" | "fleetUpdates" | "fleetUpdate" | "fleetAudit" | "fleetErrors" | "fleetCauses" => "fleet",
            "serverCard" | "myRights" | "roles" => "server",
            "CampaignPreview" | "CampaignRead" | "CampaignPrepare" | "Deploy" | "DeployConfirm" => {
                "deployment"
            }
            "depot" => "catalog",
            "packageCard" => "package",
            op @ ("hosts" | "package" | "server" | "catalog" | "host" | "inventory"
            | "equipment" | "updates" | "software" | "report" | "extended") => op,
            _ if v["action"] == "ApiLogout" => "logout",
            _ => "",
        }
        .to_owned()
    }
    // Les agrégats locaux rejoignent uniquement une réponse d’inventaire réussie.
    // Le CLI garde son contrat et le chargement de WAPT reste indépendant de l’AD.
    pub(crate) fn handle_with_metrics(
        &mut self,
        v: Value,
        root: &Path,
        gui: &dyn Ecran,
        flag: &AtomicU8,
        metrics: impl FnOnce() -> Option<Value>,
    ) -> String {
        let inventory = v["action"] == "Api"
            && matches!(string(&v["op"]), "connect" | "hosts" | "apply" | "kept");
        let opening = v["action"] == "Api" && matches!(string(&v["op"]), "connect" | "probe");
        let sso = v["sso"] == true;
        let op = string(&v["op"]).to_owned();
        let listing = v["servers"] == true && matches!(op.as_str(), "probe" | "DiscoverTLS");
        // Même partage : le réglage décide si un relevé gardé peut être proposé.
        let offre = (v["kept"] == true && op == "connect")
            .then(|| (string(&v["server"]).to_owned(), string(&v["user"]).to_owned()));
        let (avait, ouverte) = (self.releve(), self.transport.is_some());
        crate::http::cause::forget();
        let action = string(&v["action"]).to_owned();
        // Un arrêt déjà demandé pour cette opération reste acquis.
        let _ = flag.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst);
        let stopped = || flag.load(Ordering::SeqCst) == 2;
        let progress = |p: Value| {
            let _ = gui.send(json!({"action":"Progress","data":p,"ok":true}).to_string());
        };
        let phase = Self::phase(&v);
        let start = Instant::now();
        if !phase.is_empty() {
            crate::diagnostics::event(&phase, "start", 0, None)
        }
        let watch = crate::effects::writes(&v).then(crate::effects::watch);
        let result = match action.as_str() {
            "Api" => self.api(v, root, stopped, progress),
            "ApiLogout" => {
                *self = Self::default();
                let r = if v["forget"] == true {
                    native::forget()
                } else {
                    Ok(())
                };
                r.map(|_| json!({"message":"Session WAPT fermée."}))
            }
            _ => self.admin(&v, stopped, progress),
        };
        // Un lot accepté porte l’état de chaque poste. Seul un échec de la demande
        // entière dit ici ce qui est parti. Un geste sur une fiche dit aussi son doute.
        let single = crate::gestures::Gesture::read(&op).is_some();
        let effect = watch.and_then(|_running| {
            if single {
                crate::effects::outcome(&result)
            } else {
                result.is_err().then(crate::effects::left)
            }
        });
        let interrupted = flag.swap(0, Ordering::SeqCst) == 2;
        if !phase.is_empty() {
            let status = if interrupted {
                "stopped"
            } else if result.as_ref().is_ok_and(|d| d["error"].is_null()) {
                "ok"
            } else {
                "failed"
            };
            crate::diagnostics::event(&phase, status, start.elapsed().as_millis(), None);
        }
        // Un profil modifié par une autre fenêtre ferme aussi la session. Sans cela,
        // chaque action échoue alors que la console s’affiche connectée.
        let change = result.as_ref().is_err_and(|e| e == PROFILE_CHANGED);
        let perdue = !change && self.rompue("");
        let motif = match &result {
            Ok(d) => string(&d["error"]),
            Err(e) => e,
        };
        if change {
            *self = Self::default();
        } else if perdue {
            let motif = if motif.is_empty() { crate::queries::EXPIRED } else { motif };
            self.suspendre(crate::http::cause::Cause::of("session"), motif);
        } else if action == "Api" && result.is_err() {
            self.retomber(ouverte, &op, motif, interrupted);
        }
        // Un relevé qui n’existe plus dans Rust ne reste pas affiché.
        let closed = change || perdue || avait && !self.releve() && action != "ApiLogout";
        let mut reply = match result {
            Ok(mut data) => {
                if inventory && !closed && data["hosts"].is_array() && data["error"].is_null() {
                    if let Some(local) = metrics() {
                        data["supervisionBridge"] = local;
                    }
                }
                let mut reply = json!({"ok":true,"action":action,"data":data,"closed":closed});
                if let Some(effect) = effect {
                    reply["effect"] = json!(effect.key());
                }
                reply
            }
            Err(e) => {
                let mut reply = json!({"ok":false,"action":action,"error":e,"closed":closed});
                if let Some(next) = crate::effects::next(&e) {
                    reply["next"] = json!(next);
                }
                if let Some(effect) = effect {
                    reply["effect"] = json!(effect.key());
                }
                if opening && !interrupted {
                    let sans_demande = crate::http::cause::unsent();
                    explain(&mut reply, &e, sso);
                    let garde = offre.and_then(|(server, user)| {
                        conserve::offrir(&server, &user, string(&reply["cause"]), sans_demande)
                    });
                    if let Some(garde) = garde {
                        reply["kept"] = garde;
                    }
                }
                reply
            }
        };
        // La page distingue ainsi une ouverture de toute autre lecture WAPT.
        if opening {
            reply["op"] = json!(op);
        }
        if opening || closed {
            self.marquer(&mut reply);
        }
        // Les réglages trouvés aident autant après un échec qu’après une réussite.
        if listing {
            reply["servers"] = profile::servers();
        }
        reply.to_string()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_acl_shows_only_recognized_rights_and_masks_scopes() {
        let hash = "abcd".repeat(10);
        let rights = json!({"user_acls":{
            "admin":false,"view":true,"edit_packages":["HORS-VUE"],
            "inconnu":"HORS-VUE",(hash):["run_reports","HORS-VUE"]
        }});
        let result = session_acl(&rights);
        let text = result.to_string();
        assert!(
            !text.contains("HORS-VUE") && !text.contains("abcd") && !text.contains("user_acls")
        );
        let rows = result["rows"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["status"] == "Non accordé"));
        assert!(rows.iter().any(|r| r["status"] == "Autorisé"));
        assert!(rows.iter().any(|r| r["status"] == "Restreint"));
        assert!(rows
            .iter()
            .any(|r| r["scope"] == "Certificat" && r["status"] == "Mentionné dans les ACL"));
        let absent = session_acl(&Value::Null);
        assert_eq!(absent["summary"], "Droits non déterminés");
        assert_eq!(absent["rows"], json!([]));
    }
    #[test]
    fn agent_observation_is_bound_to_one_revision_and_replaced_even_when_empty() {
        let host = json!({"uuid":"W1","user":"Ana","relationUsers":[
            {"account":"Ana","source":"connected"},{"account":"Béa","source":"last"},
            {"account":"Ancien","source":"wmi"}]});
        let other = json!({"uuid":"W2","relationUsers":[]});
        let mut session = Session {
            hosts: vec![host.clone(), other.clone()].into(),
            revision: 7,
            ..Session::default()
        };
        let input = json!({"revision":7,"arg":"W1"});
        for bad in [
            json!({"arg":"W1"}),
            json!({"revision":6,"arg":"W1"}),
            json!({"revision":7,"arg":"W3"}),
        ] {
            assert!(session.agent_target(&bad).is_err());
        }
        session.hosts.push(json!({"uuid":"{w1}"}));
        assert!(session.agent_target(&input).is_err());
        session.hosts.pop();
        let index = session.agent_target(&input).unwrap();
        for mut bad in [
            json!({"uuid":"W2","relationUsers":[]}),
            json!({"uuid":"W1","relationUsers":[{"source":"last"}]}),
        ] {
            assert!(session.remember_agent(index, &mut bad).is_err());
            assert_eq!(session.hosts[0], host);
        }
        let mut updated = json!({"uuid":"W1","relationUsers":[{"account":"Cam","source":"wmi"}]});
        session.remember_agent(index, &mut updated).unwrap();
        assert_eq!(updated["revision"], 7);
        assert_eq!(session.hosts[0]["relationUsers"][2]["account"], "Cam");
        session
            .remember_agent(index, &mut json!({"uuid":"W1","relationUsers":[]}))
            .unwrap();
        assert_eq!(
            session.hosts[0]["relationUsers"],
            json!([host["relationUsers"][0], host["relationUsers"][1]])
        );
        assert_eq!(session.hosts[0]["agentUsersRead"], true);
        assert_eq!(session.hosts[0]["user"], "Ana");
        assert_eq!(session.hosts[1], other);
        assert_eq!(session.revision, 7);
    }

    #[test]
    fn no_forged_ids() {
        let h = json!({"uuid":"abc","name":"PC1"});
        let v = json!({"uuids":["abc"],"hosts":[{"name":"PC2"}]});
        assert_eq!(selected(&v, &[h.clone()]).unwrap(), vec![h.clone()]);
        assert!(selected(&v, &[h.clone(), h.clone()]).is_err());
        assert!(selected(&v, &[]).is_err());
        assert!(selected(&json!({"uuids":["abc","ABC"]}), &[h]).is_err())
    }
    #[test]
    fn direct_install_cannot_bypass_an_active_or_interrupted_campaign() {
        let id = "11111111-2222-4333-a111-123456789012";
        let hosts = [json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.example.invalid"})];
        let mut s = Session::default();
        let request = json!({"revision":1,"indices":[0],"pilot":1,"size":50,"online":false,"mode":"order","packages":["outil"]});
        let c = Campaign::create(&request, &hosts, 1, "active".into(), || {
            Ok(vec![json!({"package":"outil","version":"1-1"})])
        })
        .unwrap();
        let plan = |package: &str| {
            deploy::plan(
                &json!({"op":"install","uuids":[id],"package":package}),
                &hosts,
            )
            .unwrap()
        };
        s.campaign = Some(c);
        assert!(s.preview(plan("OUTIL"), false).is_err());
        assert!(s.preview(plan("autre"), false).is_ok());
        let close = |s: &mut Session, id: &str| {
            s.admin(&json!({"op":"CampaignClose","id":id}), || false, |_| {})
        };
        assert!(close(&mut s, "ancien").is_err());
        assert!(s.campaign.is_some());
        assert!(close(&mut s, "active").is_ok());
        assert!(s.pending.is_none());
        let preview = s.preview(plan("outil"), false).unwrap();
        let keys = [receipts::key(&s.server, &s.user, id, "OUTIL")];
        receipts::reserve(&keys, &[campaign::State::Ready]).unwrap();
        assert!(s.check_direct(&preview).is_err());
        assert!(s.preview(plan("outil"), false).is_err());
        assert!(s.check_direct(&plan("autre").preview()).is_ok());
        receipts::review(&keys, &mut [campaign::State::Verified]).unwrap();
        assert!(s.check_direct(&preview).is_ok());
    }
    #[test]
    fn un_poste_mis_de_cote_ne_recoit_rien_pendant_la_session() {
        let id = |i: usize| format!("11111111-2222-4333-a111-12345678901{i}");
        let fleet = || (1..=3).map(|i| json!({"uuid":id(i),"name":format!("pc-{i}"),"fqdn":format!("pc-{i}.example.invalid"),"reachable":true})).collect::<Vec<_>>();
        let mut s = Session { hosts: fleet().into(), revision: 4, ..Default::default() };
        let plan = |s: &Session, i: usize| deploy::plan(&json!({"op":"audit","uuids":[id(i)]}), &s.hosts).unwrap();
        let shown = s.preview(plan(&s, 2), false).unwrap();
        for bad in ["x".repeat(121), "deux\nlignes".into()] {
            assert!(s.set_aside(&json!({"uuids":[id(2)],"reason":bad})).is_err());
        }
        assert!(s.set_aside(&json!({"uuids":["inconnu"],"reason":"Direction"})).is_err());
        let list = s.set_aside(&json!({"uuids":[id(2).to_uppercase()],"reason":" Direction "})).unwrap();
        assert_eq!(list["aside"], json!([{"uuid":id(2),"name":"pc-2","reason":"Direction"}]));
        // La demande déjà prête ne part plus, une nouvelle nomme le poste et la raison.
        assert!(Pending::take(&mut s.pending, &json!({"token":shown["token"],"answer":shown["question"]})).is_err());
        for campaign in [false, true] {
            let e = s.preview(plan(&s, 2), campaign).unwrap_err();
            assert!(e.contains("pc-2 est mis de côté pour la session : Direction."), "{e}");
        }
        assert!(s.preview(plan(&s, 1), false).is_ok());
        // Le relevé suivant garde la mise de côté, le relevé gardé sur ce PC l’ignore.
        s.installer(&mut json!({"hosts":fleet(),"stamp":"30/12/2026 18:24:00"})).unwrap();
        assert_eq!(s.hosts[1]["aside"], "Direction");
        assert!(s.sans_mise_de_cote().iter().all(|h| h.get("aside").is_none()));
        assert_eq!(s.set_aside(&json!({"uuids":[id(2)],"reason":""})).unwrap()["aside"], json!([]));
        assert!(s.hosts.iter().all(|h| h.get("aside").is_none()));
        assert!(s.preview(plan(&s, 2), false).is_ok());
        // Fonction coupée ou autre compte : plus aucune mise de côté.
        for end in [Session::drop_aside, |s: &mut Session| s.changer_de_compte("autre")] {
            s.installer(&mut json!({"hosts":fleet(),"stamp":"30/12/2026 18:24:00"})).unwrap();
            s.set_aside(&json!({"uuids":[id(1)],"reason":"Direction"})).unwrap();
            assert_eq!(s.hosts[0]["aside"], "Direction");
            end(&mut s);
            assert!(s.aside.is_empty() && s.hosts.iter().all(|h| h.get("aside").is_none()));
        }
    }
    #[test]
    fn masquer_annule_l_envoi_prepare_et_garde_la_campagne() {
        let id = "11111111-2222-4333-a111-123456789012";
        let hosts = [json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.example.invalid"})];
        let request = json!({"revision":1,"indices":[0],"pilot":1,"size":50,"online":false,"mode":"order","packages":["outil"]});
        let mut s = Session {
            campaign: Campaign::create(&request, &hosts, 1, "active".into(), || {
                Ok(vec![json!({"package":"outil","version":"1-1"})])
            })
            .ok(),
            ..Default::default()
        };
        let plan = deploy::plan(&json!({"op":"audit","uuids":[id]}), &hosts).unwrap();
        let shown = s.preview(plan, false).unwrap();
        s.cancel_plans();
        let answer = json!({"token":shown["token"],"answer":shown["question"]});
        assert!(Pending::take(&mut s.pending, &answer).is_err());
        assert!(s.campaign.is_some());
    }
    /// Une campagne de trois postes, un client WAPT fictif et ses réponses.
    /// Rend l’étape relue, la même étape reconstruite et l’accord d’un envoi direct.
    #[cfg(unix)]
    fn wave_after(name: &str, replies: &str) -> (Value, Value, bool, String) {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("waptext-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let exe = folder.join("wapt-get.exe");
        let ini = folder.join("waptconsole.ini");
        std::fs::write(&exe, format!("#!/bin/sh\necho \"$1\" >> trace.txt\ncase \"$1\" in\n--version) echo 2.6.1.17901;;\n--help) echo 'list-hosts trigger-action';;\n{replies}\nesac\n")).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(&ini, "[global]\n").unwrap();
        let hosts = (1..=3)
            .map(|i| {
                json!({"uuid":format!("11111111-2222-4333-a111-{i:012}"),
                "name":format!("pc-{i}"),"fqdn":format!("pc-{i}.example.invalid")})
            })
            .collect::<Vec<_>>();
        let request = json!({"revision":1,"indices":[0,1,2],"pilot":3,"size":50,"online":false,"mode":"order","packages":["outil"]});
        let create = || {
            Campaign::create(&request, &hosts, 1, "essai".into(), || {
                Ok(vec![json!({"package":"outil","version":"1-1"})])
            })
            .unwrap()
        };
        let s = Session {
            server: format!("https://{name}.example.invalid"),
            ..Default::default()
        };
        let mut c = create();
        let keys = c.keys(&hosts, &s.server, &s.user);
        c.inspect(&hosts, &[], &keys).unwrap();
        let plan = c.prepare(&hosts, &[]).unwrap();
        let direct = plan.preview();
        // Même enchaînement que DeployConfirm.
        let stamp = receipts::reserve(&keys, &c.states()).unwrap();
        let result = plan.execute(&exe, &ini, || false, |_| {}).unwrap();
        c.record(&hosts, &result);
        receipts::release(&keys, &c.states(), stamp, false).unwrap();
        let calls = std::fs::read_to_string(folder.join("trace.txt")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        // Relecture explicite : WAPT n'a aucune ligne pour ces postes.
        let view = c.inspect(&hosts, &[], &keys).unwrap();
        let next = create().inspect(&hosts, &[], &keys).unwrap();
        (view, next, s.check_direct(&direct).is_ok(), calls)
    }
    #[cfg(unix)]
    #[test]
    fn refusal_before_dispatch_never_locks_the_wave() {
        // Session wapt-get expirée : list-hosts répond un refus, rien n'est signé.
        let refused = "*) echo '{\"success\":false}'; exit 1;;";
        let (view, next, direct, calls) = wave_after("refus", refused);
        assert!(!calls.contains("trigger-action"), "Aucune demande partie");
        assert_eq!(view["canPrepare"], true);
        assert_eq!(next["canPrepare"], true);
        assert!(direct);
    }
    #[cfg(unix)]
    #[test]
    fn refusal_after_dispatch_keeps_the_wave_locked() {
        // Identité confirmée, puis réponse d'échec à une demande déjà partie.
        let identity = "list-hosts) echo '{\"success\":true,\"result\":[{\"uuid\":\"11111111-2222-4333-a111-000000000001\",\"computer_fqdn\":\"pc-1.example.invalid\"}]}';;\n*) echo '{\"success\":false}'; exit 1;;";
        let (view, next, direct, calls) = wave_after("echec", identity);
        assert_eq!(calls.matches("trigger-action").count(), 1);
        assert_eq!(view["states"], json!(["failed", "skipped", "skipped"]));
        assert_eq!(view["canPrepare"], false);
        assert_eq!(next["canPrepare"], false);
        assert!(!direct);
    }
    /// Un envoi direct de trois postes par un client WAPT fictif. `watch` reçoit
    /// l’étape, le reçu lisible à cet instant et les demandes déjà parties.
    #[cfg(unix)]
    fn direct_after(
        name: &str,
        replies: &str,
        stop: impl Fn() -> bool,
        mut watch: impl FnMut(&Value, &Value, usize),
    ) -> (Session, deploy::Plan, Result<Value, String>, usize) {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("waptext-direct-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (exe, ini) = (folder.join("wapt-get.exe"), folder.join("waptconsole.ini"));
        std::fs::write(&exe, format!("#!/bin/sh\necho \"$1\" >> trace.txt\nfor last; do :; done\ncase \"$1\" in\n{replies}\n--version) echo 2.6.1.17901;;\n--help) echo 'list-hosts trigger-action';;\nesac\n")).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(&ini, "[global]\n").unwrap();
        let hosts = (1..=3)
            .map(|i| json!({"uuid":format!("11111111-2222-4333-a111-{i:012}"),"name":format!("pc-{i}"),"fqdn":format!("pc-{i}.example.invalid")}))
            .collect::<Vec<_>>();
        let plan = || {
            let uuids = hosts.iter().map(|h| h["uuid"].clone()).collect::<Vec<_>>();
            deploy::plan(&json!({"op":"install","package":"outil","uuids":uuids}), &hosts).unwrap()
        };
        let s = Session {
            server: format!("https://{name}.example.invalid"),
            user: "pilote".into(),
            hosts: hosts.clone().into(),
            ..Default::default()
        };
        let calls = || {
            std::fs::read_to_string(folder.join("trace.txt"))
                .unwrap_or_default()
                .matches("trigger-action")
                .count()
        };
        let result = s.send_direct(plan(), &exe, &ini, stop, |p| {
            watch(&p, &direct::view(&s.server, &s.user, &s.hosts), calls())
        });
        let count = calls();
        std::fs::remove_dir_all(&folder).unwrap();
        let next = plan();
        (s, next, result, count)
    }
    #[cfg(unix)]
    const ACCEPTED: &str = "list-hosts) echo \"{\\\"success\\\":true,\\\"result\\\":[{\\\"uuid\\\":\\\"$last\\\",\\\"computer_fqdn\\\":\\\"pc-${last##*0}.example.invalid\\\"}]}\";;\ntrigger-action) echo '{\"success\":true}';;";
    #[cfg(unix)]
    #[test]
    fn a_direct_send_writes_its_receipt_before_each_dispatch() {
        let mut seen = vec![];
        let (mut s, plan, result, count) = direct_after("ordre", ACCEPTED, || false, |p, sends, calls| {
            if p["phase"] == "dispatch" {
                // Le poste est déjà dans le reçu, sa demande signée n’est pas partie.
                let held = crate::prefs::memory::text(crate::prefs::Sealed::Sends);
                let held: Value = serde_json::from_str(&held.flatten().unwrap()).unwrap();
                let reached = string(&held[0]["sent"]).len() / 12;
                seen.push((sends["items"][0]["live"] == true, reached, calls));
            }
        });
        let result = result.unwrap();
        assert_eq!((count, &result["sent"]), (3, &json!(3)), "{result}");
        assert_eq!(seen, [(true, 1, 0), (true, 2, 1), (true, 3, 2)]);
        assert_eq!(result["sends"]["items"][0]["left"], 3);
        // Le même envoi se refuse à la préparation, en direct comme au panier.
        for campaign in [false, true] {
            let e = s.preview(deploy::plan(&json!({"op":"install","package":"outil","uuids":[s.hosts[0]["uuid"]]}), &s.hosts).unwrap(), campaign).unwrap_err();
            assert!(e.contains("attend une relecture sur 1 poste : pc-1."), "{e}");
        }
        assert!(s.pending.is_none());
        // Fonction coupée : ni blocage ni reçu affiché.
        s.sends_off = true;
        assert!(s.sends().is_null());
        assert!(s.preview(plan, false).is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn a_stop_or_an_unwritable_receipt_ends_before_the_next_post() {
        use crate::prefs::{memory, Sealed};
        use std::cell::Cell;
        // Arrêt demandé entre l’écriture du reçu et la demande signée au poste 2.
        let halt = Cell::new(false);
        let (s, _, result, count) = direct_after("arret", ACCEPTED, || halt.get(), |p, _, _| {
            halt.set(p["phase"] == "dispatch" && p["done"] == 1);
        });
        let result = result.unwrap();
        assert_eq!((count, &result["sent"], &result["skipped"]), (1, &json!(1), &json!(2)));
        assert_eq!(s.sends()["items"][0]["names"], json!(["pc-1"]));
        // Le reçu ne s’écrit plus au moment du poste 2 : la demande ne part pas.
        let (s, _, result, count) = direct_after("refus-ecriture", ACCEPTED, || false, |p, _, _| {
            if p["phase"] == "verify" && p["done"] == 1 {
                memory::refuse(Sealed::Sends, memory::Refusal::Writes);
            }
        });
        memory::refuse(Sealed::Sends, memory::Refusal::None);
        let result = result.unwrap();
        assert_eq!((count, &result["sent"], &result["skipped"]), (1, &json!(1), &json!(2)));
        assert!(string(&result["message"]).starts_with("Reçu d’envoi impossible à écrire."));
        // La fin n’a pas pu s’écrire non plus : le poste 1 reste protégé.
        let item = &s.sends()["items"][0];
        assert_eq!((&item["left"], &item["interrupted"]), (&json!(1), &json!(true)));
        // Sans reçu du tout, le client WAPT n’est même pas interrogé.
        memory::refuse(Sealed::Sends, memory::Refusal::Writes);
        let (_, _, result, count) = direct_after("sans-recu", ACCEPTED, || false, |_, _, _| panic!("aucune étape"));
        memory::refuse(Sealed::Sends, memory::Refusal::None);
        assert!(result.unwrap_err().ends_with("Rien n’a été envoyé.") && count == 0);
    }
    #[cfg(unix)]
    #[test]
    fn a_refused_check_leaves_no_direct_receipt() {
        let refused = "list-hosts) echo '{\"success\":false}'; exit 1;;";
        let (s, _, result, count) = direct_after("controle", refused, || false, |_, _, _| ());
        assert_eq!((count, &result.unwrap()["failed"]), (0, &json!(1)));
        assert_eq!(s.sends()["items"], json!([]));
        // Client WAPT trop ancien : execute refuse avant le premier poste.
        let (s, _, result, count) = direct_after("version", "--version) echo 2.6.0.1;;", || false, |_, _, _| ());
        assert!(result.unwrap_err().contains("2.6.1.17567") && count == 0);
        assert_eq!(s.sends()["items"], json!([]));
        assert_eq!(crate::prefs::memory::text(crate::prefs::Sealed::Sends), None);
    }
    #[cfg(not(windows))]
    #[test]
    fn a_blocked_send_never_reaches_a_confirmation() {
        if crate::master::dossier_portable(
            "admin::tests::a_blocked_send_never_reaches_a_confirmation",
            r#"{"format":"WAPTEXT-Master-2","server":"https://alpha.exemple.invalid"}"#,
        )
        .is_none()
        {
            return;
        }
        profile::save("https://alpha.exemple.invalid", "").unwrap();
        let mut s = Session::opened("https://alpha.exemple.invalid", "pilote");
        let id = "11111111-2222-4333-a111-123456789012";
        s.hosts = vec![json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.example.invalid"})].into();
        let deploy = json!({"op":"Deploy","operation":"install","package":"outil","uuids":[id]});
        let ask = |s: &mut Session, v: &Value| s.admin(v, || false, |_| {});
        let plan = ask(&mut s, &deploy).unwrap();
        assert_eq!(plan["count"], 1);
        // Une autre fenêtre envoie le même paquet entre l’aperçu et l’accord.
        let track = direct::reserve(&s.server, &s.user, &plan).unwrap();
        track.advance(Some(0));
        drop(track);
        let confirm = json!({"op":"DeployConfirm","token":plan["token"],"answer":plan["question"]});
        let e = direct::reserve(&s.server, &s.user, &plan).err().unwrap();
        assert!(e.contains("attend une relecture"), "{e}");
        let blocked = ask(&mut s, &deploy).unwrap();
        assert_eq!((&blocked["blocked"], &blocked["count"]), (&json!(true), &json!(1)));
        assert!(blocked["token"].is_null() && blocked["question"].is_null());
        assert_eq!(ask(&mut s, &confirm).unwrap_err(), "Préparez d’abord le déploiement.");
        // Retrait à la main : relire d’abord, puis accord sur la question de Rust.
        let ids = json!({"op":"SendsPurge","ids":[s.sends()["items"][0]["id"]]});
        assert!(ask(&mut s, &ids).unwrap_err().contains("Relisez d’abord"));
        assert!(ask(&mut s, &json!({"op":"SendsPurgeConfirm"})).is_err());
        crate::clock::avancer(Duration::from_secs(8 * 24 * 3600));
        let accord = |s: &mut Session| {
            let purge = ask(s, &ids).unwrap();
            json!({"op":"SendsPurgeConfirm","token":purge["token"],"answer":purge["question"]})
        };
        // Masquer l’écran ou passer en lecture seule abandonne aussi ce retrait.
        let dropped = accord(&mut s);
        s.cancel_plans();
        assert_eq!(ask(&mut s, &dropped).unwrap_err(), "Choisissez d’abord les reçus à retirer.");
        let accord = accord(&mut s);
        s.sends_off = true;
        for request in [&ids, &accord, &json!({"op":"SendsRead"})] {
            assert_eq!(ask(&mut s, request).unwrap_err(), "Fonction désactivée dans la configuration.");
        }
        s.sends_off = false;
        let done = ask(&mut s, &accord).unwrap();
        assert_eq!(done["sends"]["items"], json!([]));
        assert!(ask(&mut s, &accord).is_err());
        assert_eq!(ask(&mut s, &deploy).unwrap()["count"], 1);
        crate::clock::remettre();
    }
    #[test]
    fn confirmation_used_once() {
        let id = "11111111-2222-4333-a111-123456789012";
        let make = || Pending {
            back: false,
            campaign: false,
            plan: deploy::plan(
                &json!({"op":"audit","uuids":[id]}),
                &[json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.exemple.invalid"})],
            )
            .unwrap(),
            observed: None,
            created: Instant::now(),
            token: "TEST".into(),
        };
        let mut p = Some(make());
        let v = json!({"token":"TEST","answer":p.as_ref().unwrap().plan.question()});
        assert!(Pending::take(&mut p, &v).is_ok());
        assert!(Pending::take(&mut p, &v).is_err());
        let mut expired = make();
        expired.created -= Duration::from_secs(181);
        let refusal = |p: Pending, v: &Value| Pending::take(&mut Some(p), v).err().unwrap();
        assert!(refusal(expired, &v).starts_with("Confirmation expirée."));
        assert!(refusal(make(), &json!({"token":"TEST","answer":"oui"}))
            .starts_with("Confirmation incorrecte."));
    }

    #[test]
    fn l_envoi_prepare_annonce_ses_effets_et_sa_duree() {
        let id = "11111111-2222-4333-a111-123456789012";
        let hosts = [json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.exemple.invalid"})];
        let mut s = Session::default();
        for campaign in [false, true] {
            let plan = deploy::plan(&json!({"op":"audit","uuids":[id]}), &hosts).unwrap();
            let bare = plan.preview();
            let p = s.preview(plan, campaign).unwrap();
            for list in ["effects", "untouched"] {
                assert!(p[list].as_array().is_some_and(|l| !l.is_empty()), "{list}");
            }
            // La fenêtre se ferme avant l’échéance du contrôleur.
            assert!((170..=180).contains(&p["expires"].as_u64().unwrap()));
            // Le plan comparé au moment de l’envoi ne porte aucun de ces textes.
            let kept = s.pending.as_ref().unwrap().plan.preview();
            assert_eq!(kept, bare);
            assert!(kept["effects"].is_null() && kept["expires"].is_null());
        }
    }

    #[test]
    fn un_envoi_refuse_avant_le_client_wapt_le_dit() {
        let (gui, _rx) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let mut s = Session::default();
        let mut ask = |v: Value| {
            serde_json::from_str::<Value>(&s.handle(v, Path::new("."), &gui, &flag)).unwrap()
        };
        for op in ["DeployConfirm", "PermissionsApply", "ImagingConfirm"] {
            let r = ask(json!({"action":"Admin","op":op,"token":"X","answer":"X"}));
            assert_eq!((&r["ok"], &r["effect"]), (&json!(false), &json!("none")), "{r}");
        }
        // Une lecture en échec n’a pas d’envoi à qualifier.
        let r = ask(json!({"action":"Api","op":"hosts"}));
        assert_eq!(r["ok"], false);
        assert!(r.get("effect").is_none(), "{r}");
        assert_eq!(r["next"], "connect", "{r}");
    }

    /// Une seconde fenêtre enregistre un autre serveur dans le même profil Windows.
    #[cfg(not(windows))]
    fn apres_un_changement_de_profil(test: &str, demandes: &[Value]) -> Option<Vec<Value>> {
        crate::master::dossier_portable(
            test,
            r#"{"format":"WAPTEXT-Master-2","server":"https://alpha.exemple.invalid"}"#,
        )?;
        profile::save("https://alpha.exemple.invalid", "").unwrap();
        let mut s = Session::opened("https://alpha.exemple.invalid", "pilote");
        let (gui, _rx) = std::sync::mpsc::channel();
        let flag = AtomicU8::new(0);
        let mut envoi = |v: &Value| {
            serde_json::from_str::<Value>(&s.handle(v.clone(), Path::new("."), &gui, &flag)).unwrap()
        };
        assert_eq!(envoi(&json!({"action":"Admin","op":"Acl"}))["ok"], true);
        profile::save("https://beta.exemple.invalid", "").unwrap();
        Some(demandes.iter().map(envoi).collect())
    }

    #[cfg(not(windows))]
    #[test]
    fn un_profil_change_ferme_la_session() {
        let Some(r) = apres_un_changement_de_profil(
            "admin::tests::un_profil_change_ferme_la_session",
            &[json!({"action":"Admin","op":"Acl"})],
        ) else {
            return;
        };
        assert_eq!(r[0]["closed"], true, "{}", r[0]);
    }

    #[cfg(not(windows))]
    #[test]
    fn la_detection_rend_l_origine_du_profil_relu() {
        let Some(r) = apres_un_changement_de_profil(
            "admin::tests::la_detection_rend_l_origine_du_profil_relu",
            &[json!({"action":"Api","op":"probe"})],
        ) else {
            return;
        };
        let fiche = &r[0]["data"];
        assert!(fiche["source"].is_string() && fiche["certificate"].is_string(), "{fiche}");
    }
}
