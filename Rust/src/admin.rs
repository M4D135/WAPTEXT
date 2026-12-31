//! Le contrôleur conserve le périmètre, la session et la validation des opérations.
//! La WebView ne choisit ni l'exécutable ni les chemins de sortie.
#[cfg(windows)]
use crate::native;
#[cfg(any(windows, test))]
use crate::{acl, profile, transport, wads, Inventory};
#[cfg(all(test, not(windows)))]
mod native {
    pub fn windows_user() -> String {
        "essai".into()
    }
    pub fn saved_user(_: &str) -> Option<String> {
        None
    }
    pub fn password(_: &str, _: &str) -> Result<String, String> {
        panic!("Accès inattendu au mot de passe mémorisé")
    }
    pub fn remember(_: &str, _: &str, _: &str) -> Result<(), String> {
        panic!("Écriture de profil inattendue")
    }
    pub fn forget() -> Result<(), String> {
        panic!("Effacement de profil inattendu")
    }
    pub fn pick(_: &str) -> Result<std::path::PathBuf, String> {
        panic!("Sélecteur natif inattendu")
    }
}
#[cfg(all(test, target_os = "linux"))]
#[path = "session_test.rs"]
mod session_test;
use crate::{deploy, string};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

mod campaign;
#[cfg(any(windows, test))]
mod lecture;
mod receipts;
mod task_signature;
use crate::controller::Ecran;
use campaign::Campaign;
#[cfg(any(windows, test))]
pub(crate) use lecture::{Etape, Fiches, Lecture, Lue};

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

struct Pending {
    campaign: bool,
    plan: deploy::Plan,
    token: String,
    created: Instant,
}
impl Pending {
    fn take(pending: &mut Option<Self>, request: &Value) -> Result<deploy::Plan, String> {
        let p = pending.take().ok_or("Préparez d’abord le déploiement.")?;
        if p.created.elapsed() > Duration::from_secs(180)
            || request["token"] != p.token
            || request["answer"] != p.plan.question()
        {
            return Err(
                "Confirmation incorrecte ou expirée. Préparez à nouveau la sélection.".into(),
            );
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
    server: String,
    user: String,
    windows_user: String,
    pub(crate) hosts: Fiches,
    pub(crate) revision: u64,
    rights: Value,
    inventory: Inventory,
    pending: Option<Pending>,
    campaign: Option<Campaign>,
    prepare: Option<lecture::Prepare>,
    /// Lectures du parc lancées, puis rang de la plus récente reçue.
    ordre: u64,
    recent: u64,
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
/// Session déjà ouverte sur le profil enregistré, sans serveur ni réseau.
#[cfg(all(test, not(windows)))]
impl Session {
    pub(crate) fn opened(server: &str, user: &str) -> Self {
        Self {
            seal: profile::snapshot().unwrap(),
            server: server.into(),
            user: user.into(),
            revision: 3,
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
    pub(crate) fn invalidate_deployment(&mut self) {
        self.pending = None;
        self.campaign = None;
    }
    /// Envoi, droits et WADS prêts à confirmer. La simulation du panier et
    /// l’avancement de la campagne restent lisibles.
    pub(crate) fn cancel_plans(&mut self) {
        self.pending = None;
        self.permissions.cancel();
        self.imaging.cancel();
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
        if op == "probe" || (op == "connect" && self.server.is_empty()) {
            *self = Self::default();
            config = profile::init()?;
            self.server = string(&config["server"]).trim_end_matches('/').to_owned();
            if self.server.is_empty() {
                return Err("Aucun serveur détecté. Ouvrez « Serveur et certificat » pour configurer WAPTEXT.".into());
            }
            self.windows_user = user();
            self.seal = profile::snapshot()?;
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
            if !self.user.is_empty() {
                return Err("Déconnectez-vous avant de changer de compte.".into());
            }
            if input["saved"] == true {
                if input["sso"] == true || input["server"] != self.server {
                    return Err("Profil incompatible avec la demande.".into());
                }
                input["password"] = json!(native::password(&self.server, string(&input["user"]))?);
            }
        } else if op != "probe" {
            self.identity()?;
        }
        if matches!(op.as_str(), "tracking" | "tasks")
            && input["revision"].as_u64() != Some(self.revision)
        {
            return Ok(Etape::Faite(
                json!({"error":"Le parc a changé. Rouvrez le suivi.","closed":false}),
            ));
        }
        let task = transport::task(&input, &self.server, &self.windows_user)?;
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
            self.user = client.user.clone();
            self.rights = client.rights.clone();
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
        Lue { lecture: self, reply, problem, stamp }
    }
}
#[cfg(any(windows, test))]
impl Session {
    /// Prendre en compte la réponse. Seule cette étape modifie la session.
    fn valider(&mut self, lue: Lue, arret: bool) -> Result<Value, String> {
        let Lue { lecture, reply, problem, stamp } = lue;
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
                return Ok(json!({"error":problem.unwrap_or(e),"closed":false}))
            }
            Err(e) => return Err(problem.unwrap_or(e)),
        };
        // En tâche de fond, un autre relevé a pu être affiché entre-temps.
        let actuel = lecture.revision == self.revision;
        if !actuel && matches!(op.as_str(), "tracking" | "tasks" | "agentUsers") {
            return Ok(
                json!({"error":"Le parc a changé pendant cette lecture. Relancez-la.","closed":false}),
            );
        }
        data["stamp"] = json!(stamp);
        data["server"] = json!(self.server);
        data["user"] = json!(self.user);
        data["method"] = json!(client.method);
        data["mtls"] = json!(client.mtls);
        data["serverVersion"] = json!(client.version);
        data["writable"] = json!(client.writable);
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
        if let Some(index) = agent_target {
            if let Err(e) = self.remember_agent(index, &mut data) {
                return Ok(json!({"error":e,"closed":false}));
            }
        }
        if op == "connect" || op == "hosts" {
            self.invalidate_deployment();
            self.imaging = Default::default();
            self.permissions = Default::default();
            if let Some(hosts) = data["hosts"].as_array_mut() {
                for host in hosts.iter_mut() {
                    crate::sites::annotate(host);
                }
                crate::studio::locations::enrich(hosts);
            }
            self.hosts = data["hosts"]
                .as_array()
                .ok_or("Inventaire WAPT incomplet.")?
                .clone()
                .into();
            // Ce relevé remplace celui qui attendait peut-être d’être affiché.
            self.queries = queries;
            self.prepare = None;
            self.recent = self.recent.max(lecture.ordre);
            // Deux sessions ayant les mêmes postes ne partagent jamais leurs références.
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.revision = NEXT.fetch_add(1, Ordering::Relaxed);
            data["revision"] = json!(self.revision);
            self.inventory.process(&mut data);
            data["sessionAcl"] = session_acl(&self.rights);
            data["supervision"] =
                crate::prefs::supervision(&json!({"server": self.server, "user": self.user}));
        }
        Ok(data)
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

    fn preview(&mut self, plan: deploy::Plan, campaign: bool) -> Result<Value, String> {
        let token = ticket()?;
        let mut p = plan.preview();
        if !campaign {
            self.check_direct(&p)?;
        }
        p["token"] = json!(token);
        p["server"] = json!(self.server);
        self.pending = Some(Pending {
            campaign,
            plan,
            token,
            created: Instant::now(),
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
            let c = Campaign::create(v, &self.hosts, self.revision, ticket()?, || read(None))?;
            let preview = c.preview();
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
            return c.inspect(&self.hosts, &rows, &keys);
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
            "CheckPersonal" => return profile::check_personal(string(&v["personal"])),
            "Certificate" | "PersonalCertificate" | "SetupTLS" | "DiscoverTLS" => {
                if !self.user.is_empty() {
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
            "Capabilities" => return deploy::capabilities(&profile::exe()?),
            "WadsInspect" => return wads::inspect(&native::pick("folder")?),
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
            "Acl" => Ok(acl::audit(&self.rights, string(&v["profile"]))),
            "WadsPrepare" => wads::prepare(&selected(v, &self.hosts)?),
            "WadsSave" => {
                let group = selected(v, &self.hosts)?;
                wads::save_new(&native::pick("save")?, &group)
            }
            "CampaignPreview" | "CampaignRead" | "CampaignPrepare" => self.campaign(v, &stop),
            "Deploy" => {
                self.pending = None;
                let plan = deploy::plan(
                    &json!({"op":v["operation"],"package":v["package"],"uuids":v["uuids"]}),
                    &self.hosts,
                )?;
                self.preview(plan, false)
            }
            "DeployConfirm" => {
                let campaign = self.pending.as_ref().is_some_and(|p| p.campaign);
                let created = self.pending.as_ref().map(|p| p.created);
                let plan = Pending::take(&mut self.pending, v)?;
                if campaign {
                    let checked = self.campaign(v, &stop)?;
                    if created.is_none_or(|t| t.elapsed() > Duration::from_secs(180))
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
                    return plan.execute(&exe, &config, stop, progress);
                }
                let c = self.campaign.as_mut().ok_or("Campagne absente.")?;
                let keys = c.keys(&self.hosts, &self.server, &self.user);
                let stamp = receipts::reserve(&keys, c.states())?;
                let mut result = match plan.execute(&exe, &config, stop, progress) {
                    Ok(r) => r,
                    // execute ne renvoie Err que pendant les contrôles avant dispatch.
                    Err(e) => {
                        receipts::release(&keys, c.states(), stamp, true)?;
                        return Err(e);
                    }
                };
                c.record(&self.hosts, &result);
                if receipts::release(&keys, c.states(), stamp, false).is_err() {
                    result["message"] = json!(
                        "Reçu incomplet. Contrôlez les demandes dans WAPT avant de reprendre."
                    );
                }
                result["step"] = c.view();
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
            "reports" => "report",
            "tracking" | "tasks" | "agentUsers" => "host",
            "CampaignPreview" | "CampaignRead" | "CampaignPrepare" | "Deploy" | "DeployConfirm" => {
                "deployment"
            }
            op @ ("hosts" | "package" | "server" | "catalog" | "host" | "inventory"
            | "equipment" | "updates" | "software" | "report") => op,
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
        let inventory =
            v["action"] == "Api" && matches!(string(&v["op"]), "connect" | "hosts" | "apply");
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
        let closed = self.transport.as_ref().is_some_and(|c| c.closed())
            || result.as_ref().is_err_and(|e| e == PROFILE_CHANGED);
        if closed {
            *self = Default::default()
        }
        match result {
            Ok(mut data) => {
                if inventory && !closed && data["hosts"].is_array() && data["error"].is_null() {
                    if let Some(local) = metrics() {
                        data["supervisionBridge"] = local;
                    }
                }
                json!({"ok":true,"action":action,"data":data,"closed":closed}).to_string()
            }
            Err(e) => {
                if action == "Api" {
                    *self = Self::default()
                }
                json!({"ok":false,"action":action,"error":e,"closed":closed}).to_string()
            }
        }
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
        let stamp = receipts::reserve(&keys, c.states()).unwrap();
        let result = plan.execute(&exe, &ini, || false, |_| {}).unwrap();
        c.record(&hosts, &result);
        receipts::release(&keys, c.states(), stamp, false).unwrap();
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
    #[test]
    fn confirmation_used_once() {
        let id = "11111111-2222-4333-a111-123456789012";
        let make = || Pending {
            campaign: false,
            plan: deploy::plan(
                &json!({"op":"audit","uuids":[id]}),
                &[json!({"uuid":id,"name":"pc-test","fqdn":"pc-test.exemple.invalid"})],
            )
            .unwrap(),
            created: Instant::now(),
            token: "TEST".into(),
        };
        let mut p = Some(make());
        let v = json!({"token":"TEST","answer":p.as_ref().unwrap().plan.question()});
        assert!(Pending::take(&mut p, &v).is_ok());
        assert!(Pending::take(&mut p, &v).is_err());
        let mut expired = make();
        expired.created -= Duration::from_secs(181);
        assert!(Pending::take(&mut Some(expired), &v).is_err());
        assert!(Pending::take(&mut Some(make()), &json!({"token":"TEST","answer":"oui"})).is_err());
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
