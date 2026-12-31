//! WADS Enterprise 2.6.1.17765. Routes d'administration uniquement.
//! L'API de démarrage d'un poste consomme son attente, même à la lecture.
//! La sélection provient toujours de l'inventaire de cette session.
//! Ne jamais transmettre les enregistrements bruts, XML, scripts, clés ou Djoin.
use serde_json::{json, Value};
use std::collections::{hash_map::RandomState, HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CONFIG: &str = "/api/v3/get_deploy_config";
const ISO: &str = "/api/v3/get_iso_config";
const WINPE: &str = "/api/v3/check_winpe_exist";
const MAC: &str = "Il faut une seule adresse MAC de démarrage valide";
const NOT_SEEN: &str = "Image ISO non inspectée. Examinez le dossier qui la contient dans « Supports de déploiement », puis reprenez la préparation. Aucune modification envoyée.";
const SAVE: &str = "/api/v3/save_host_deploy";
/// Durée de validité d’une préparation, affichée dans sa confirmation.
const CONFIRM: Duration = Duration::from_secs(120);
const CHANGED:&str="Les cibles ou la configuration ont changé. Actualisez WADS et recommencez. Aucune modification envoyée.";
const REFUSED: &str =
    "Lecture WADS impossible. Vérifiez la session, les droits et l’activation du déploiement d’OS.";
const INVALID: &str =
    "Sélection absente, répétée ou hors inventaire. Vérifiez les UUID dans Postes.";
const BAD_CONFIG: &str =
    "Configuration WADS ou image ISO absente, ambiguë ou inaccessible. Actualisez la liste.";
type Api<'a> = dyn FnMut(&str, Option<Value>) -> Result<Value, String> + 'a;

#[derive(Default)]
pub struct Imaging {
    pending: Option<Plan>,
    last: Option<Value>,
    /// Images ISO reconnues dans le dernier dossier examiné sur ce PC.
    seen: Vec<String>,
    /// Nom et empreinte des images du serveur. L’empreinte ne sort jamais d’ici.
    media: Vec<(String, String)>,
    /// Contrôle de l’image coupé dans les réglages.
    pub(crate) unchecked: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct Config {
    id: i64,
    name: String,
    iso: String,
    hash: String,
    revision: u64,
}

#[derive(Clone, PartialEq, Eq)]
struct Target {
    uuid: String,
    name: String,
    mac: String,
    id: Option<i64>,
    waiting: bool,
    config: String,
    revision: u64,
}
impl Target {
    fn display(&self) -> Value {
        let state = if self.id.is_none() {
            "new"
        } else if self.waiting {
            "waiting"
        } else {
            "idle"
        };
        json!({"uuid":self.uuid,"name":self.name,"mac":self.mac,"config":self.config,"state":state})
    }
}
struct Plan {
    targets: Vec<Target>,
    config: Option<Config>,
    token: String,
    answer: String,
    created: Instant,
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && s.trim() == s
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn id(v: &Value) -> Option<i64> {
    v["id"].as_i64().filter(|n| *n > 0)
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        && !s.bytes().all(|b| matches!(b, b'0' | b'-'))
        && !s.bytes().all(|b| matches!(b, b'f' | b'-'))
}
fn name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 15
        && !s.eq_ignore_ascii_case("localhost")
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && s.bytes().any(|b| b.is_ascii_alphabetic())
}
fn norm_mac(s: &str) -> Option<String> {
    let s = s.to_ascii_lowercase();
    let raw = if s.len() == 12 {
        s
    } else {
        let (sep, n) = if s.len() == 14 {
            ('.', 4)
        } else if s.contains(':') {
            (':', 2)
        } else {
            ('-', 2)
        };
        if !s.split(sep).all(|c| c.len() == n) {
            return None;
        }
        s.replace(sep, "")
    };
    if raw.len() != 12
        || !raw.bytes().all(|b| b.is_ascii_hexdigit())
        || raw == "000000000000"
        || u8::from_str_radix(&raw[..2], 16).ok()? & 1 != 0
    {
        return None;
    }
    Some(
        (0..6)
            .map(|i| &raw[2 * i..2 * i + 2])
            .collect::<Vec<_>>()
            .join(":"),
    )
}

fn addresses(row: &Value) -> (HashSet<String>, bool) {
    let raw = &row["mac_addresses"];
    let mut set = HashSet::new();
    let mut bad = false;
    for value in raw
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(raw))
    {
        let Some(s) = value.as_str() else {
            bad = true;
            continue;
        };
        for token in s
            .split([',', ';', '|', ' ', '\r', '\n', '\t'])
            .filter(|v| !v.is_empty())
        {
            if let Some(m) = norm_mac(token) {
                set.insert(m);
            } else {
                bad = true;
            }
        }
    }
    (set, bad)
}

// Empreinte de changement en mémoire, sans conserver les valeurs sensibles.
fn revision(items: &[&Value]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for item in items {
        for key in [
            "id",
            "name",
            "hash",
            "updated_on",
            "created_on",
            "signature_date",
            "os_type",
            "disk_format",
            "driver_bundle",
            "install_wapt",
        ] {
            h.write(item[key].to_string().as_bytes());
            h.write_u8(0);
        }
    }
    h.finish()
}

fn rows(v: Value) -> Result<Vec<Value>, String> {
    match v {
        Value::Array(a) if a.iter().all(Value::is_object) => Ok(a),
        _ => Err("Réponse WADS incomplète. Relisez l’état dans WADS.".into()),
    }
}
fn records(api: &mut Api) -> Result<Vec<Value>, String> {
    // Le serveur applique par défaut une limite de 2 000, sans pagination offset.
    let mut limit = 10000usize;
    loop {
        let list = rows(
            api(&format!("/api/v3/get_host_deploy?limit={limit}"), None).map_err(|_| REFUSED)?,
        )?;
        if list.len() < limit {
            let mut ids = HashSet::new();
            if !list.iter().all(|v| id(v).is_some_and(|n| ids.insert(n))) {
                return Err("Identifiants de fiches WADS manquants ou répétés.".into());
            }
            return Ok(list);
        }
        if limit == i32::MAX as usize {
            return Err("Le serveur ne confirme pas la fin de la liste WADS.".into());
        }
        limit = (limit * 2).min(i32::MAX as usize);
    }
}
fn catalog(api: &mut Api) -> Result<(Vec<Config>, usize), String> {
    let configs = rows(api(CONFIG, None).map_err(|_| REFUSED)?)?;
    let images = rows(api(ISO, None).map_err(|_| REFUSED)?)?;
    let mut result = Vec::new();
    let mut names = HashMap::<String, usize>::new();
    let mut ids = HashSet::new();
    for c in &configs {
        if !ids.insert(id(c).ok_or(BAD_CONFIG)?) {
            return Err(BAD_CONFIG.into());
        }
        *names.entry(field(c, "name").to_lowercase()).or_default() += 1;
    }
    let mut media = HashMap::new();
    for iso in &images {
        media
            .entry(field(iso, "name").to_lowercase())
            .and_modify(|p| *p = None)
            .or_insert(Some(iso));
    }
    for c in &configs {
        let key = field(c, "name");
        let iso = field(c, "iso_config_name");
        let Some(Some(image)) = media.get(&iso.to_lowercase()) else {
            continue;
        };
        if !safe(key)
            || !safe(iso)
            || names[&key.to_lowercase()] != 1
            || field(image, "name") != iso
            || (image["file_exists"] != true && image["file_exists"] != "true")
            || (c.get("isoconfig_name").is_some() && c["isoconfig_name"] != iso)
        {
            continue;
        }
        result.push(Config {
            id: id(c).unwrap(),
            name: key.into(),
            iso: iso.into(),
            hash: field(image, "hash").into(),
            revision: revision(&[c, image]),
        });
    }
    result.sort_by_key(|c| c.name.to_lowercase());
    let skipped = configs.len() - result.len();
    Ok((result, skipped))
}

#[derive(Default)]
struct Index {
    ids: HashMap<String, Option<usize>>,
    names: HashMap<String, Option<usize>>,
    macs: HashMap<String, Option<usize>>,
}
fn add(map: &mut HashMap<String, Option<usize>>, key: &str, i: usize) {
    if !key.is_empty() {
        map.entry(key.to_ascii_lowercase())
            .and_modify(|n| {
                if *n != Some(i) {
                    *n = None
                }
            })
            .or_insert(Some(i));
    }
}
impl Index {
    fn build(data: &[Value], wads: bool) -> Self {
        let mut index = Self::default();
        for (i, h) in data.iter().enumerate() {
            add(&mut index.ids, field(h, "uuid").trim(), i);
            let name = field(h, if wads { "hostname" } else { "name" }).trim();
            add(&mut index.names, name.split('.').next().unwrap_or(""), i);
            if !wads {
                add(
                    &mut index.names,
                    field(h, "fqdn").split('.').next().unwrap_or(""),
                    i,
                )
            }
            for m in addresses(h).0 {
                add(&mut index.macs, &m, i);
            }
        }
        index
    }
    // Trois clés indépendantes doivent converger sur une fiche unique.
    // Une création n'est possible que si aucune des trois clés n'existe.
    fn locate(&self, key: &str, name: &str, mac: &str) -> Result<Option<usize>, &'static str> {
        let hit = [
            self.ids.get(key),
            self.names.get(&name.to_ascii_lowercase()),
            self.macs.get(mac),
        ];
        if hit == [None, None, None] {
            return Ok(None);
        }
        if let [Some(Some(a)), Some(Some(b)), Some(Some(c))] = hit {
            if a == b && b == c {
                return Ok(Some(*a));
            }
        }
        Err("Nom, UUID ou MAC en conflit")
    }
}
fn selected(input: &Value) -> Result<Vec<String>, String> {
    let list = input["uuids"].as_array().ok_or(INVALID)?;
    let mut seen = HashSet::new();
    list.iter()
        .map(|v| {
            let key = v.as_str().unwrap_or("").to_ascii_lowercase();
            if !uuid(&key) || !seen.insert(key.clone()) {
                return Err(INVALID.into());
            }
            Ok(key)
        })
        .collect()
}
fn target(
    key: &str,
    hosts: &[Value],
    inventory: &Index,
    list: &[Value],
    remote: &Index,
) -> Result<Target, &'static str> {
    let i = inventory
        .ids
        .get(key)
        .copied()
        .flatten()
        .ok_or("UUID absent ou répété dans WAPT")?;
    let h = &hosts[i];
    if h["uuidIssue"].is_string() {
        return Err("UUID absent ou répété dans WAPT");
    }
    let n = field(h, "name");
    let dns = field(h, "fqdn");
    if !name(n) || (!dns.is_empty() && !dns.split('.').next().unwrap_or("").eq_ignore_ascii_case(n))
    {
        return Err("Nom de poste ou nom DNS incohérent");
    }
    let (set, bad) = addresses(h);
    if bad || set.len() != 1 {
        return Err(MAC);
    }
    let mac = set.into_iter().next().unwrap();
    if inventory.locate(key, n, &mac)? != Some(i) {
        return Err("Poste ambigu dans WAPT");
    }
    let mut out = Target {
        uuid: key.into(),
        name: n.into(),
        mac,
        id: None,
        waiting: false,
        config: String::new(),
        revision: 0,
    };
    if let Some(j) = remote.locate(key, n, &out.mac)? {
        let r = &list[j];
        // Le moteur 2.6.1 recherche la MAC par sous-chaîne dans ce champ.
        if !field(r, "uuid").eq_ignore_ascii_case(key)
            || !field(r, "hostname").eq_ignore_ascii_case(n)
            || !field(r, "mac_addresses").eq_ignore_ascii_case(&out.mac)
        {
            return Err("Fiche WADS non univoque, vérifier le nom et les interfaces");
        }
        out.id = id(r);
        out.waiting = match r.get("waiting_to_deploy") {
            Some(Value::Bool(v)) => *v,
            Some(Value::Null) => false,
            _ => return Err("État d’attente WADS inconnu"),
        };
        let config = field(r, "deploy_config_name");
        if !config.is_empty() && !safe(config) {
            return Err("Nom de configuration incorrect");
        }
        out.config = config.into();
        out.revision = revision(&[r]);
        if !field(r, "signature").is_empty() {
            let Some(signed) = r["signed_attributes"].as_array() else {
                return Err("Fiche signée à contrôler dans WADS");
            };
            if signed
                .iter()
                .any(|s| s == "waiting_to_deploy" || s == "deploy_config_name")
            {
                return Err("La modification nécessite la signature de la fiche dans WADS");
            }
        }
    }
    Ok(out)
}

fn examine(keys: &[String], hosts: &[Value], list: &[Value]) -> Vec<Result<Target, &'static str>> {
    let w = Index::build(list, true);
    let inv = Index::build(hosts, false);
    keys.iter()
        .map(|key| target(key, hosts, &inv, list, &w))
        .collect()
}
fn resolve(keys: &[String], hosts: &[Value], list: &[Value]) -> Result<Vec<Target>, String> {
    if keys.is_empty() {
        return Err(INVALID.into());
    }
    examine(keys, hosts, list)
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            t.map_err(|reason| {
                format!(
                    "Poste n° {} · {reason}. Aucune modification envoyée.",
                    i + 1
                )
            })
        })
        .collect()
}
fn nonce() -> String {
    let h = RandomState::new().build_hasher();
    format!("{:016X}", h.finish())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Plan {
    fn payload(&self) -> Value {
        let mut changes = Vec::new();
        for (i, t) in self.targets.iter().enumerate() {
            let mut rec = match t.id {
                Some(id) => json!({"id":id}),
                None => {
                    json!({"id":-((i+1) as i64),"uuid":t.uuid,"hostname":t.name,"mac_addresses":t.mac})
                }
            };
            rec["waiting_to_deploy"] = json!(self.config.is_some());
            if let Some(c) = &self.config {
                rec["deploy_config_name"] = json!(c.name)
            }
            changes.push(rec)
        }
        Value::Array(changes)
    }
}
impl Imaging {
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }
    /// Un nouveau relevé oublie la demande, pas le dossier déjà examiné ni les images
    /// du serveur, encore affichées : un dossier examiné ensuite s’y compare.
    pub(crate) fn renew(&mut self) -> Self {
        Self { seen: std::mem::take(&mut self.seen), media: std::mem::take(&mut self.media), unchecked: self.unchecked, ..Self::default() }
    }
    /// Retenir les images d’un dossier examiné et dire à quelles images du serveur elles répondent.
    pub(crate) fn inspected(&mut self, data: &mut Value) {
        self.cancel();
        let files = data["files"].as_array().into_iter().flatten();
        self.seen = files.filter(|f| f["kind"] == "iso" && f["status"] == "OK").map(|f| field(f, "path").into()).collect();
        data["matches"] = self.media.iter().map(|(name, hash)| (name.clone(), json!(self.image(name, hash, "")))).collect();
    }
    // WADS range une image sous son empreinte. Un fichier d’origine porte plutôt son nom.
    fn image(&self, name: &str, hash: &str, chosen: &str) -> Option<&str> {
        let stem = |path: &str| path.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(s, _)| s.to_lowercase());
        let (name, hash) = (name.to_lowercase(), hash.to_lowercase());
        let same = |path: &str| stem(path).is_some_and(|s| !s.is_empty() && (s == name || format!("{s}.iso") == name || s == hash));
        self.seen.iter().map(String::as_str).find(|path| if chosen.is_empty() { same(path) } else { *path == chosen })
    }
    pub fn run(
        &mut self,
        v: &Value,
        hosts: &[Value],
        mut api: impl FnMut(&str, Option<Value>) -> Result<Value, String>,
    ) -> Result<Value, String> {
        let before = self.pending.take();
        match field(v, "op") {
            "ImagingDiscard" => Ok(json!({"message":"Préparation abandonnée."})),
            "ImagingList" => {
                let keys = selected(v)?;
                let list = records(&mut api)?;
                let total = list.len();
                let waiting = list
                    .iter()
                    .filter(|r| r["waiting_to_deploy"] == true)
                    .count();
                let targets: Vec<_> = examine(&keys, hosts, &list)
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| match t {
                        Ok(t) => t.display(),
                        Err(reason) => json!({"state":"blocked","detail":reason,"uuid":keys[i],"needsMac":reason == MAC}),
                    })
                    .collect();
                let (configs, warning) = match catalog(&mut api) {
                    Ok((c, n)) => (
                        c,
                        if n > 0 {
                            format!("{n} configuration(s) écartée(s). Vérifiez la disponibilité des ISO et les noms en double.")
                        } else {
                            String::new()
                        },
                    ),
                    Err(_) => (
                        vec![],
                        "Configurations indisponibles. L’annulation d’une attente reste possible."
                            .into(),
                    ),
                };
                self.media = configs.iter().map(|c| (c.iso.clone(), c.hash.clone())).collect();
                let winpe = api(WINPE, None).ok().and_then(|v| v.as_bool());
                Ok(
                    json!({"total":total,"waiting":waiting,"targets":targets,"warning":warning,"last":self.last,"winpe":winpe,"images":self.seen,
                    "configs":configs.iter().map(|c|json!({"id":c.id,"name":c.name,"iso":c.iso,"image":self.image(&c.iso,&c.hash,"")})).collect::<Vec<_>>()}),
                )
            }
            "ImagingPrepare" => {
                let keys = selected(v)?;
                let config = match field(v, "mode") {
                    "schedule" => {
                        let key = v["configId"]
                            .as_i64()
                            .filter(|k| *k > 0)
                            .ok_or(BAD_CONFIG)?;
                        Some(
                            catalog(&mut api)?
                                .0
                                .into_iter()
                                .find(|c| c.id == key)
                                .ok_or(BAD_CONFIG)?,
                        )
                    }
                    "cancel" => None,
                    _ => return Err("Action WADS inconnue.".into()),
                };
                let image = match &config {
                    Some(c) if !self.unchecked => {
                        Some(self.image(&c.iso, &c.hash, field(v, "image")).ok_or(NOT_SEEN)?.to_owned())
                    }
                    _ => None,
                };
                if let Some(h) = hosts.iter().find(|h| {
                    config.is_some() && crate::waves::aside(h).is_some() && keys.contains(&field(h, "uuid").to_ascii_lowercase())
                }) {
                    return Err(crate::waves::refusal(h));
                }
                let targets = resolve(&keys, hosts, &records(&mut api)?)?;
                for t in &targets {
                    if t.waiting == config.is_some() {
                        return Err(format!(
                            "{} · {}. Aucune modification envoyée.",
                            t.name,
                            if t.waiting {
                                "déjà en attente, annulez avant de changer de configuration"
                            } else {
                                "aucune attente à annuler"
                            }
                        ));
                    }
                }
                let token = nonce();
                let answer = format!(
                    "{} {} {}",
                    if config.is_some() {
                        "REINSTALLER"
                    } else {
                        "ANNULER"
                    },
                    targets.len(),
                    &token[..4]
                );
                let mut data = json!({"mode":v["mode"],"token":token,"answer":answer,"count":targets.len(),"image":image,
                    "config":config.as_ref().map(|c|c.name.as_str()),"iso":config.as_ref().map(|c|c.iso.as_str()),
                    "targets":targets.iter().map(Target::display).collect::<Vec<_>>()});
                let created = Instant::now();
                let missing = targets.iter().filter(|t| t.id.is_none()).count();
                let name = config.as_ref().map(|c| c.name.as_str());
                crate::effects::imaging(targets.len(), missing, name)
                    .join(&mut data, CONFIRM.saturating_sub(created.elapsed()));
                self.pending = Some(Plan {
                    targets,
                    config,
                    token,
                    answer,
                    created,
                });
                Ok(data)
            }
            "ImagingConfirm" => {
                let plan = before.ok_or("Aucune préparation WADS en attente.")?;
                let keys = selected(v)?;
                if plan.created.elapsed() >= CONFIRM {
                    return Err("Confirmation expirée. Recommencez la préparation WADS.".into());
                }
                if v["token"] != plan.token
                    || v["answer"] != plan.answer
                    || !keys.iter().eq(plan.targets.iter().map(|t| &t.uuid))
                {
                    return Err("Confirmation incorrecte ou sélection différente. Recommencez la préparation WADS.".into());
                }
                if let Some(c) = &plan.config {
                    if !catalog(&mut api)?.0.contains(c) {
                        return Err(CHANGED.into());
                    }
                }
                if resolve(&keys, hosts, &records(&mut api)?)? != plan.targets
                    || plan.created.elapsed() >= CONFIRM
                {
                    return Err(CHANGED.into());
                }
                // Une seule écriture par lot. Un incident réseau ne justifie jamais
                // de rejouer la demande, le serveur a pu la valider avant la coupure.
                let payload = plan.payload();
                crate::effects::sending();
                let ack = api(SAVE, Some(payload)).ok();
                let after = records(&mut api)
                    .ok()
                    .map(|list| examine(&keys, hosts, &list));
                let schedule = plan.config.is_some();
                let mut verified = 0;
                let mut rows = Vec::new();
                for (i, t) in plan.targets.iter().enumerate() {
                    let temp = t.id.unwrap_or(-((i + 1) as i64));
                    let returned = ack
                        .as_ref()
                        .and_then(|a| a.get(temp.to_string()))
                        .and_then(Value::as_i64)
                        .filter(|n| *n > 0);
                    let actual = after.as_ref().and_then(|v| v[i].as_ref().ok());
                    let confirmed = actual.is_some_and(|r| {
                        returned.is_some()
                            && r.id == returned
                            && t.id.is_none_or(|id| r.id == Some(id))
                            && r.waiting == schedule
                            && r.config
                                == plan
                                    .config
                                    .as_ref()
                                    .map(|c| &c.name)
                                    .unwrap_or(&t.config)
                                    .as_str()
                    });
                    if confirmed {
                        verified += 1
                    }
                    let mut row = t.display();
                    row["state"] = json!(if confirmed {
                        if schedule {
                            "waiting"
                        } else {
                            "idle"
                        }
                    } else {
                        "unknown"
                    });
                    row["config"] = json!(actual.map(|r| r.config.as_str()));
                    rows.push(row);
                }
                let total = rows.len();
                let ok = total == verified
                    && ack
                        .as_ref()
                        .and_then(Value::as_object)
                        .is_some_and(|d| d.len() == total);
                let message = if !ok {
                    "Réponse ou relecture ambiguë. Une partie ou la totalité du lot a pu être enregistrée, voire déjà prise en charge. Actualisez WADS avant toute nouvelle demande."
                } else if schedule {
                    "Attente confirmée. Démarrez ensuite les postes sur PXE ou WinPE pour lancer la réinstallation. Aucun redémarrage envoyé."
                } else {
                    "Attente annulée et vérifiée. Une installation déjà démarrée ne peut pas être interrompue ici."
                };
                let trace = json!({"time":now(),"mode":if schedule{"schedule"}else{"cancel"},"verified":verified,"total":total,"confirmed":ok,"message":message});
                self.last = Some(trace.clone());
                Ok(json!({"last":trace,"targets":rows,"message":message,"confirmed":ok}))
            }
            _ => Err("Commande WADS inconnue.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECRET: &str = "MASQUE-TEST";
    struct Fake {
        records: Vec<Value>,
        config: Value,
        media: Value,
        winpe: Option<bool>,
        posts: Vec<Value>,
        broken_ack: bool,
        broken_read: bool,
    }
    fn guid(i: usize) -> String {
        format!("00000000-0000-4000-8000-{i:012}")
    }
    fn host(i: usize) -> Value {
        json!({"uuid":guid(i),"name":format!("PC{i}"),"fqdn":format!("pc{i}.test.invalid"),"mac_addresses":format!("02:00:11:22:{:02x}:{:02x}",i/256,i%256)})
    }
    fn existing(i: usize) -> Value {
        json!({"id":i,"uuid":guid(i),"hostname":format!("PC{i}"),"mac_addresses":host(i)["mac_addresses"],
        "waiting_to_deploy":false,"deploy_config_name":null,"product_key":SECRET,"djoin":SECRET})
    }
    impl Default for Fake {
        fn default() -> Self {
            Self {
                records: vec![existing(1)],
                config: json!([{"id":7,"name":"Édition test","iso_config_name":"Win11","isoconfig_name":"Win11","xml_conf":SECRET,"script_postinstall":SECRET}]),
                media: json!([{"name":"Win11","file_exists":"true","hash":SECRET}]),
                winpe: None,
                posts: vec![],
                broken_ack: false,
                broken_read: false,
            }
        }
    }
    impl Fake {
        fn api(&mut self, uri: &str, body: Option<Value>) -> Result<Value, String> {
            assert_eq!(uri == SAVE, body.is_some());
            match uri {
                "/api/v3/get_host_deploy?limit=10000" => {
                    if self.broken_read && !self.posts.is_empty() {
                        Err(SECRET.into())
                    } else {
                        Ok(Value::Array(self.records.clone()))
                    }
                }
                CONFIG => Ok(self.config.clone()),
                ISO => Ok(self.media.clone()),
                WINPE => self.winpe.map(Value::Bool).ok_or(SECRET.into()),
                SAVE => {
                    let b = body.unwrap();
                    assert!(!b.to_string().contains(SECRET));
                    let mut reply = json!({});
                    for v in b.as_array().unwrap() {
                        let from = v["id"].as_i64().unwrap();
                        let value = if from < 0 {
                            let mut next = v.clone();
                            next["id"] = json!(self.records.len() + 1);
                            self.records.push(next);
                            self.records.last().unwrap()
                        } else {
                            let r = &mut self.records[from as usize - 1];
                            r.as_object_mut()
                                .unwrap()
                                .extend(v.as_object().unwrap().clone());
                            r
                        };
                        reply[from.to_string()] = value["id"].clone();
                    }
                    self.posts.push(b);
                    if self.broken_ack {
                        Err(SECRET.into())
                    } else {
                        Ok(reply)
                    }
                }
                _ => panic!("Route inattendue"),
            }
        }
        fn call(
            &mut self,
            engine: &mut Imaging,
            hosts: &[Value],
            v: Value,
        ) -> Result<Value, String> {
            let result = engine.run(&v, hosts, |url, b| self.api(url, b));
            assert!(!format!("{result:?}").contains(SECRET));
            result
        }
    }
    fn input(mode: &str, n: usize) -> Value {
        json!({"op":"ImagingPrepare","mode":mode,"uuids":(1..=n).map(guid).collect::<Vec<_>>(),"configId":7})
    }
    fn confirm(plan: &Value) -> Value {
        assert!(plan["effects"][0].is_string() && plan["untouched"][0].is_string());
        assert!(matches!(plan["expires"].as_u64(), Some(110..=120)), "{}", plan["expires"]);
        json!({"op":"ImagingConfirm","uuids":plan["targets"].as_array().unwrap().iter().map(|t|t["uuid"].clone()).collect::<Vec<_>>(),"answer":plan["answer"],"token":plan["token"]})
    }
    /// Un dossier examiné qui contient l’image de la configuration.
    fn engine() -> Imaging {
        let mut e = Imaging::default();
        e.inspected(&mut json!({"files":[{"path":"images/Win11.iso","kind":"iso","status":"OK"}]}));
        e
    }
    #[test]
    fn une_image_non_inspectee_bloque_la_preparation() {
        let (mut f, mut e, hosts) = (Fake::default(), Imaging::default(), [host(1)]);
        let list = json!({"op":"ImagingList","uuids":[guid(1)]});
        let read = f.call(&mut e, &hosts, list.clone()).unwrap();
        assert_eq!((&read["winpe"], &read["configs"][0]["image"]), (&Value::Null, &Value::Null));
        assert_eq!(f.call(&mut e, &hosts, input("schedule", 1)).unwrap_err(), NOT_SEEN);
        // Un en-tête refusé, un autre nom et un autre type ne valent pas une inspection.
        let mut seen = json!({"files":[{"path":"a/Win11.iso","kind":"iso","status":"ERROR"},{"path":"a/autre.iso","kind":"iso","status":"OK"},{"path":"a/Win11.wim","kind":"wim","status":"OK"}]});
        e.inspected(&mut seen);
        assert_eq!(seen["matches"], json!({"Win11":null}));
        let mut choice = input("schedule", 1);
        assert_eq!(f.call(&mut e, &hosts, choice.clone()).unwrap_err(), NOT_SEEN);
        // Le technicien désigne un fichier vu, jamais un chemin de son choix.
        choice["image"] = json!("a/Win11.iso");
        assert_eq!(f.call(&mut e, &hosts, choice.clone()).unwrap_err(), NOT_SEEN);
        choice["image"] = json!("a/autre.iso");
        assert_eq!(f.call(&mut e, &hosts, choice).unwrap()["image"], "a/autre.iso");
        // Nom de l’image ou empreinte sous laquelle WADS la range, casse comprise.
        for path in ["x/WIN11.ISO", "x/masque-test.iso"] {
            let mut seen = json!({"files":[{"path":path,"kind":"iso","status":"OK"}]});
            e.inspected(&mut seen);
            assert_eq!(seen["matches"]["Win11"], path);
            assert_eq!(f.call(&mut e, &hosts, input("schedule", 1)).unwrap()["image"], path);
        }
        // Une relecture du parc garde le dossier examiné, l’annulation n’en dépend pas.
        let mut e = e.renew();
        let mut again = json!({"files":[{"path":"y/win11.iso","kind":"iso","status":"OK"}]});
        e.inspected(&mut again);
        assert_eq!(again["matches"]["Win11"], "y/win11.iso");
        for (winpe, shown) in [(Some(true), json!(true)), (Some(false), json!(false))] {
            f.winpe = winpe;
            assert_eq!(f.call(&mut e, &hosts, list.clone()).unwrap()["winpe"], shown);
        }
        f.records[0]["waiting_to_deploy"] = json!(true);
        let mut e = Imaging::default();
        assert!(f.call(&mut e, &hosts, input("cancel", 1)).is_ok());
        // Contrôle coupé dans les réglages : la préparation ne dépend plus du dossier.
        f.records[0]["waiting_to_deploy"] = json!(false);
        e.unchecked = true;
        assert!(f.call(&mut e, &hosts, input("schedule", 1)).unwrap()["image"].is_null());
        // Une adresse MAC absente se distingue d’un conflit, un poste mis de côté se nomme.
        let mut bare = host(1);
        bare["mac_addresses"] = Value::Null;
        assert_eq!(f.call(&mut e, &[bare], list).unwrap()["targets"][0]["needsMac"], true);
        let mut kept = host(1);
        kept["aside"] = json!("Direction");
        assert!(f.call(&mut e, &[kept], input("schedule", 1)).unwrap_err().contains("PC1 est mis de côté"));
        assert!(f.posts.is_empty());
    }
    #[test]
    fn schedule_and_cancel_2000() {
        let mut f = Fake::default();
        let mut engine = engine();
        let hosts: Vec<_> = (1..=2000).map(host).collect();
        let browse = f
            .call(
                &mut engine,
                &hosts,
                json!({"op":"ImagingList","uuids":[guid(1),guid(2)]}),
            )
            .unwrap();
        assert_eq!(browse["configs"][0]["name"], "Édition test");
        assert_eq!(browse["targets"][1]["state"], "new");
        let p = f
            .call(&mut engine, &hosts, input("schedule", 2000))
            .unwrap();
        assert!(f.posts.is_empty());
        assert_eq!(
            p["effects"][1],
            "WAPTEXT crée les 1\u{202f}999 fiches WADS manquantes."
        );
        let reply = f.call(&mut engine, &hosts, confirm(&p)).unwrap();
        assert_eq!(reply["confirmed"], true);
        assert_eq!(reply["last"]["verified"], 2000);
        assert!(reply["message"].as_str().unwrap().contains("PXE"));
        assert_eq!(f.posts.len(), 1);
        assert_eq!(
            f.posts[0][0],
            json!({"id":1,"deploy_config_name":"Édition test","waiting_to_deploy":true})
        );
        assert_eq!(f.posts[0][1999]["id"], -2000);
        assert_eq!(f.records[0]["djoin"], SECRET);
        assert!(f.call(&mut engine, &hosts, confirm(&p)).is_err());
        assert!(f.call(&mut engine, &hosts, input("schedule", 1)).is_err());
        f.config = json!([]);
        let q = f.call(&mut engine, &hosts, input("cancel", 2000)).unwrap();
        let reply = f.call(&mut engine, &hosts, confirm(&q)).unwrap();
        assert_eq!(reply["confirmed"], true);
        assert_eq!(f.posts.len(), 2);
        assert_eq!(f.posts[1][0], json!({"id":1,"waiting_to_deploy":false}));
    }
    #[test]
    fn reject_conflicts_and_unavailable_media() {
        let mut e = engine();
        let mut f = Fake::default();
        let v = input("schedule", 1);
        for k in ["uuid", "name", "mac_addresses"] {
            let mut other = host(2);
            other[k] = host(1)[k].clone();
            assert!(f.call(&mut e, &[host(1), other], v.clone()).is_err())
        }
        for k in ["uuid", "hostname", "mac_addresses"] {
            let mut other = existing(2);
            other[k] = existing(1)[k].clone();
            f.records.push(other);
            assert!(f.call(&mut e, &[host(1)], v.clone()).is_err());
            f.records.pop();
        }
        let mut dual = host(1);
        dual["mac_addresses"] = json!([host(1)["mac_addresses"], host(2)["mac_addresses"]]);
        assert!(f.call(&mut e, &[dual], v.clone()).is_err());
        for selection in [
            json!([]),
            json!([guid(1), guid(1)]),
            json!([guid(8)]),
            json!(["*"]),
        ] {
            let mut bad = v.clone();
            bad["uuids"] = selection;
            assert!(f.call(&mut e, &[host(1)], bad).is_err())
        }
        f.media[0]["file_exists"] = json!("false");
        assert!(f.call(&mut e, &[host(1)], v).is_err());
        assert!(f.posts.is_empty())
    }
    #[test]
    fn stale_plans_or_tampered_answers_are_rejected() {
        for variant in 0..7 {
            let mut f = Fake::default();
            let mut e = engine();
            let p = f.call(&mut e, &[host(1)], input("schedule", 1)).unwrap();
            let mut reply = confirm(&p);
            match variant {
                0 => reply["answer"] = json!("oui"),
                1 => reply["token"] = json!("faux"),
                2 => reply["uuids"] = json!([guid(2)]),
                3 => f.records[0]["updated_on"] = json!("later"),
                4 => f.config[0]["name"] = json!("Autre"),
                5 => e.pending.as_mut().unwrap().created -= std::time::Duration::from_secs(121),
                _ => f.records[0]["waiting_to_deploy"] = json!(true),
            }
            let error = f.call(&mut e, &[host(1)], reply).unwrap_err();
            assert_eq!(error.starts_with("Confirmation expirée"), variant == 5, "{error}");
            assert!(f.call(&mut e, &[host(1)], confirm(&p)).is_err());
            assert!(f.posts.is_empty());
        }
    }
    #[test]
    fn masquer_annule_la_demande_wads() {
        let mut f = Fake::default();
        let mut e = engine();
        let p = f.call(&mut e, &[host(1)], input("schedule", 1)).unwrap();
        e.cancel();
        assert!(f.call(&mut e, &[host(1)], confirm(&p)).is_err());
        assert!(f.posts.is_empty());
    }
    #[test]
    fn no_retry_if_ack_or_reload_missing() {
        for read in [true, false] {
            let mut f = Fake {
                broken_ack: !read,
                broken_read: read,
                ..Default::default()
            };
            let mut e = engine();
            let p = f.call(&mut e, &[host(1)], input("schedule", 1)).unwrap();
            let reply = f.call(&mut e, &[host(1)], confirm(&p)).unwrap();
            assert_eq!(reply["confirmed"], false);
            assert_eq!(reply["targets"][0]["state"], "unknown");
            assert!(reply["message"].as_str().unwrap().contains("ambigu"));
            f.broken_read = false;
            let list = f
                .call(
                    &mut e,
                    &[host(1)],
                    json!({"op":"ImagingList","uuids":[guid(1)]}),
                )
                .unwrap();
            assert_eq!(list["last"], reply["last"]);
            assert_eq!(list["waiting"], 1);
            assert_eq!(f.posts.len(), 1)
        }
    }
    #[test]
    fn saturated_page_is_replaced() {
        let mut calls = 0;
        let result = records(&mut |url, body| {
            assert!(body.is_none());
            calls += 1;
            let n = if calls == 1 {
                assert!(url.ends_with("limit=10000"));
                10000
            } else {
                assert!(url.ends_with("limit=20000"));
                10001
            };
            Ok(Value::Array((1..=n).map(|id| json!({"id":id})).collect()))
        })
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(result.len(), 10001)
    }
}
