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
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

fn selected(input: &Value, hosts: &[Value]) -> Result<Vec<Value>, String> {
    let ids = input["uuids"]
        .as_array()
        .filter(|x| !x.is_empty())
        .ok_or("Sélectionnez des postes.")?;
    let mut index = HashMap::new();
    for h in hosts {
        let id = string(&h["uuid"]).to_ascii_lowercase();
        if !id.is_empty() {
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
struct Pending {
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
    transport: Option<crate::http::Client>,
    queries: crate::queries::Queries,
    permissions: crate::permissions::Permissions,
    imaging: crate::imaging::Imaging,
    seal: Vec<u8>,
    server: String,
    user: String,
    windows_user: String,
    pub(crate) hosts: Vec<Value>,
    pub(crate) revision: u64,
    rights: Value,
    inventory: Inventory,
    pending: Option<Pending>,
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
#[cfg(any(windows, test))]
impl Session {
    fn check(&self) -> Result<(), String> {
        if self.seal.is_empty() || profile::snapshot()? != self.seal {
            return Err("Le profil ou le certificat HTTPS a changé. Reconnectez-vous.".into());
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
    fn api(
        &mut self,
        mut input: Value,
        _root: &Path,
        stop: impl Fn() -> bool,
        mut progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        let op = string(&input["op"]).to_owned();
        if op == "probe" || (op == "connect" && self.server.is_empty()) {
            *self = Self::default();
            let config = profile::init()?;
            self.server = string(&config["server"]).trim_end_matches('/').to_owned();
            if self.server.is_empty() {
                return Err("Aucun serveur détecté. Ouvrez « Serveur et certificat » pour configurer WAPTEXT.".into());
            }
            self.windows_user = user();
            self.seal = profile::snapshot()?;
        }
        if op == "probe" {
            return Ok(
                json!({"server":self.server,"savedUser":native::saved_user(&self.server).unwrap_or_default(),"windowsUser":self.windows_user,"ssoSupported":true}),
            );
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
        let task = transport::task(&input, &self.server, &self.windows_user)?;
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
            self.transport = Some(client);
            self.check()?;
            progress(json!({"status":"Session ouverte. Lecture de l’inventaire…","canStop":true}));
        }
        let client = self
            .transport
            .as_mut()
            .ok_or("Connectez-vous au serveur WAPT.")?;
        let mut problem = None;
        let reply = self.queries.run(&task, |path| {
            if stop() {
                return Err("Opération arrêtée.".into());
            }
            client.raw(path, None).map_err(|e| {
                problem = Some(e.clone());
                e
            })
        });
        let mut data = match reply {
            _ if stop() => return Err("Opération arrêtée.".into()),
            _ if client.closed => {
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
        let time =
            time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
        data["stamp"] = json!(format!(
            "{:02}/{:02}/{} {:02}:{:02}:{:02}",
            time.day(),
            time.month() as u8,
            time.year(),
            time.hour(),
            time.minute(),
            time.second()
        ));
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
                    data["warning"] = json!(format!(
                        "{} Préférence de connexion non enregistrée.",
                        string(&data["warning"])
                    ))
                }
            }
        }
        if data["user"] != self.user {
            return Err("La session WAPT a changé.".into());
        }
        if op == "connect" || op == "hosts" {
            self.pending = None;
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
                .clone();
            // Deux sessions ayant les mêmes postes ne partagent jamais leurs références.
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.revision = NEXT.fetch_add(1, Ordering::Relaxed);
            data["revision"] = json!(self.revision);
            self.inventory.process(&mut data);
        }
        Ok(data)
    }
    fn admin(
        &mut self,
        v: &Value,
        stop: impl Fn() -> bool,
        progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        let op = string(&v["op"]);
        match op {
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
                .as_mut()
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
            "Deploy" => {
                self.pending = None;
                let plan = deploy::plan(
                    &json!({"op":v["operation"],"package":v["package"],"uuids":v["uuids"]}),
                    &self.hosts,
                )?;
                let token = format!(
                    "{}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                );
                let mut p = plan.preview();
                p["token"] = json!(token);
                p["server"] = json!(self.server);
                self.pending = Some(Pending {
                    plan,
                    token,
                    created: Instant::now(),
                });
                Ok(p)
            }
            "DeployConfirm" => {
                let plan = Pending::take(&mut self.pending, v)?;
                plan.execute(&profile::exe()?, &profile::config()?, stop, progress)
            }
            _ => Err("Commande de pilotage inconnue.".into()),
        }
    }
    pub fn handle(
        &mut self,
        v: Value,
        root: &Path,
        gui: &Sender<String>,
        flag: &AtomicU8,
    ) -> String {
        let action = string(&v["action"]).to_owned();
        flag.store(1, Ordering::SeqCst);
        let stopped = || flag.load(Ordering::SeqCst) == 2;
        let progress = |p: Value| {
            let _ = gui.send(json!({"action":"Progress","data":p,"ok":true}).to_string());
        };
        let phase = match string(&v["op"]) {
            "probe" | "DiscoverTLS" => "discover",
            "connect" if v["sso"] == true => "kerberos",
            "connect" => "password",
            "PersonalCertificate" => "signature",
            "SetupTLS" => "profile",
            "Certificate" => "ca",
            "Deploy" | "DeployConfirm" => "deployment",
            op @ ("hosts" | "package" | "server" | "catalog" | "host" | "inventory"
            | "equipment" | "updates" | "software" | "report") => op,
            _ if action == "ApiLogout" => "logout",
            _ => "",
        }
        .to_owned();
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
        flag.store(0, Ordering::SeqCst);
        if !phase.is_empty() {
            let status = if stopped() {
                "stopped"
            } else if result.as_ref().is_ok_and(|d| d["error"].is_null()) {
                "ok"
            } else {
                "failed"
            };
            crate::diagnostics::event(&phase, status, start.elapsed().as_millis(), None);
        }
        let closed = self.transport.as_ref().is_some_and(|c| c.closed);
        if closed {
            *self = Default::default()
        }
        match result {
            Ok(data) => json!({"ok":true,"action":action,"data":data,"closed":closed}).to_string(),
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
    fn no_forged_ids() {
        let h = json!({"uuid":"abc","name":"PC1"});
        let v = json!({"uuids":["abc"],"hosts":[{"name":"PC2"}]});
        assert_eq!(selected(&v, &[h.clone()]).unwrap(), vec![h.clone()]);
        assert!(selected(&v, &[h.clone(), h.clone()]).is_err());
        assert!(selected(&v, &[]).is_err());
        assert!(selected(&json!({"uuids":["abc","ABC"]}), &[h]).is_err())
    }
    #[test]
    fn confirmation_used_once() {
        let id = "11111111-2222-4333-a111-123456789012";
        let make = || Pending {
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
}
