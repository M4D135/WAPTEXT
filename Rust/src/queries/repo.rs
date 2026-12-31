//! Dépôt complet, signataires approuvés et paquets posés sur les postes. Lecture seule, à la
//! demande. Une liste refusée ou coupée reste inconnue, jamais vide. Aucune confiance n’est ajoutée.
use super::*;
use crate::depot::{needs, print, standing, Depot, Now, Standing, Step};

/// Sans ces sections, WAPT ne rend que « base » et « wsus » : un groupe demandé par un paquet
/// passerait pour absent. Les paquets propres à un poste n’ont rien à faire ici.
pub(super) const WHOLE: &str = "/api/v3/packages?sections=base,wsus,group,restricted,selfservice,waptupgrade,config,profile,unit";
const TRUSTED: &str = "/api/v3/trusted_signers_certificates";
const HELD: &str = "/api/v3/packages_for_hosts";
/// Postes par lecture : l’adresse d’une demande reste sous 8 Kio.
const PART: usize = 100;
const ROWS: usize = 50_000;
/// Au plus vingt postes par préparation : chacun est relu.
pub(crate) const BACK: usize = 20;

fn depot(reader: &mut Reader<'_>) -> Result<Depot, String> {
    let data = reader.request(&format!("{WHOLE}&newest_only=0&limit=100000"))?;
    Depot::read(&table(data, None)?.rows)
}
/// Empreintes que le serveur approuve. `None` : non lues, et la raison est dite.
fn trusted(reader: &mut Reader<'_>) -> Result<Option<HashSet<String>>, String> {
    let (status, content) = reader.fetch(TRUSTED)?;
    let list = match decode(status, content) {
        Err(e) if e == EXPIRED => return Err(e),
        reply => reply.ok().and_then(|r| {
            let set = r.data["trusted"].as_array()?.iter();
            Some(set.flat_map(|c| ["fingerprint", "fingerprint_sha1"].map(|k| print(c[k].as_str().unwrap_or("")))).filter(|p| p.len() >= 40).collect::<HashSet<_>>())
        }),
    };
    let list = list.filter(|l| !l.is_empty());
    if list.is_none() {
        reader.warnings.push(if status == 403 { "Signataires approuvés non lus : ce compte n’a pas le droit de gérer les comptes (403)." } else { "Aucune liste de signataires approuvés lisible sur ce serveur." }.into());
    }
    Ok(list)
}

impl Queries {
    /// Tout le dépôt, jugé. Avec `uuids`, chaque version est comparée à ce que ces postes ont reçu.
    pub(super) fn repo(&self, reader: &mut Reader<'_>, task: &Value) -> Data {
        let depot = depot(reader)?;
        let approved = trusted(reader)?;
        let held = match task["uuids"].as_array() {
            Some(uuids) => self.held(reader, uuids)?,
            None => None,
        };
        Ok(depot.health(approved.as_ref(), held.as_deref()))
    }
    /// Versions posées, comptées par WAPT. `None` : lecture refusée ou coupée.
    fn held(&self, reader: &mut Reader<'_>, uuids: &[Value]) -> Result<Option<Vec<Value>>, String> {
        let mut seen = HashSet::new();
        let sure: Vec<&str> = uuids.iter().filter_map(Value::as_str).filter(|u| self.owner(u).is_some_and(|k| seen.insert(k))).collect();
        if sure.is_empty() {
            reader.warnings.push("Aucun poste identifié : les versions installées ne sont pas comparées.".into());
            return Ok(None);
        }
        if sure.len() < uuids.len() {
            reader.warnings.push(format!("Postes sans identité sûre, non comptés : {}.", grouped(uuids.len() - sure.len())));
        }
        let mut out = Vec::new();
        for part in sure.chunks(PART) {
            let list = part.iter().map(|u| encoded(u)).collect::<Vec<_>>().join(",");
            let (status, content) = reader.fetch(&format!("{HELD}?limit={ROWS}&host_uuids={list}"))?;
            let reply = match decode(status, content) {
                Err(e) if e == EXPIRED => return Err(e),
                Err(e) => {
                    reader.warnings.push(format!("Versions installées non lues. {e}"));
                    return Ok(None);
                }
                Ok(r) => r,
            };
            let rows = table(reply.data, None)?.rows;
            if reply.more || rows.len() >= ROWS || reply.total > rows.len() {
                reader.warnings.push("Versions installées non comparées : la réponse de WAPT est coupée.".into());
                return Ok(None);
            }
            for row in rows.iter().filter(|r| !matches!(r["section"].as_str(), Some("host" | "unit" | "profile"))) {
                // Ni postes ni nombre : cette version n’est pas à zéro, elle est inconnue.
                let Some(hosts) = row["host_uuids"].as_array().map(|l| l.len() as u64).or(row["count"].as_u64()) else {
                    reader.warnings.push("Versions installées non comparées : WAPT ne donne pas le nombre de postes.".into());
                    return Ok(None);
                };
                out.push(json!({"name":pick(row, &["package"]),"version":pick(row, &["version"]),"hosts":hosts}));
            }
        }
        Ok(Some(out))
    }

    /// Fiche d’un paquet. `task["before"]` vient du coffre de ce PC, jamais de la page.
    pub(super) fn repo_card(&self, reader: &mut Reader<'_>, task: &Value) -> Data {
        let name = task["package"].as_str().unwrap_or("").trim();
        if !crate::deploy::valid_package(name) {
            return Err("Saisissez un seul nom de paquet WAPT.".into());
        }
        let depot = depot(reader)?;
        let approved = trusted(reader)?;
        let said = reader.warnings.len();
        let found = self.package(reader, name)?;
        let whole = reader.warnings.len() == said;
        let rows = found["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
        let mut out = depot.card(name, approved.as_ref(), rows, whole);
        if task["before"].is_object() {
            out["back"] = Value::Array(self.backs(&depot, name, &task["before"], rows, whole));
        }
        Ok(out)
    }
    /// Un poste par ligne : version d’avant, version actuelle, pas proposé et issue du dernier pas.
    fn backs(&self, depot: &Depot, name: &str, before: &Value, rows: &[Value], whole: bool) -> Vec<Value> {
        let mut at: HashMap<String, Option<&Value>> = HashMap::new();
        for row in rows {
            at.entry(identity::key(row["uuid"].as_str().unwrap_or(""))).and_modify(|r| *r = None).or_insert(Some(row));
        }
        let mut out: Vec<_> = before.as_object().into_iter().flatten().filter_map(|(uuid, seen)| {
            let host = self.by_id.get(uuid).and_then(Option::as_ref)?;
            let row = at.get(uuid);
            let version = row.copied().flatten().map_or("", |r| r["version"].as_str().unwrap_or(""));
            let now = match row {
                None if whole => Now::Absent,
                None => Now::Unknown("La liste des postes est incomplète."),
                Some(None) => Now::Unknown("Plusieurs lignes contradictoires pour ce poste."),
                Some(Some(r)) => match standing(r["status"].as_str().unwrap_or("")) {
                    Standing::Set if !version.is_empty() => Now::At(version),
                    Standing::Set => Now::Unknown("Version actuelle absente du relevé."),
                    Standing::Error => Now::Unknown("WAPT signale une erreur sur ce poste. Traitez-la d’abord."),
                    Standing::Moving => Now::Unknown("État du paquet inconnu ou en cours sur ce poste."),
                },
            };
            let old = seen["version"].as_str();
            let (step, text) = depot.back(name, old, &now);
            let outcome = match (seen["step"].as_str().unwrap_or(""), &now) {
                ("", _) => "",
                (_, Now::Unknown(_)) => "unknown",
                ("remove", Now::Absent) => "removed",
                // Après la désinstallation, un paquet d’unité peut avoir déjà remis la version d’avant.
                (_, Now::At(v)) if old.is_some_and(|o| o.eq_ignore_ascii_case(v)) => "restored",
                ("install", Now::Absent) => "absent",
                _ => "present",
            };
            Some(json!({"uuid":uuid,"name":host,"before":seen["version"],"at":seen["at"],"now":match now { Now::At(v) => json!(v), Now::Absent => json!(""), Now::Unknown(_) => Value::Null },
                "step":step.code(),"why":text,"sent":seen["step"],"sentAt":seen["sentAt"],"outcome":outcome}))
        }).collect();
        out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        out
    }
    /// Dernier contrôle avant l’aperçu d’un retour : tout est relu, poste par poste. Rend les lignes
    /// à confirmer, dans l’ordre demandé. Un seul doute refuse l’ensemble.
    pub(crate) fn check_back(&mut self, name: &str, step: Step, uuids: &[Value], before: &Value, mut get: impl FnMut(&str) -> Data) -> Result<Vec<Value>, String> {
        if self.expired {
            return Err(EXPIRED.into());
        }
        if !(1..=BACK).contains(&uuids.len()) {
            return Err(format!("Choisissez de 1 à {BACK} postes. Chacun est relu avant l’aperçu."));
        }
        let mut reader = Reader::new(&mut get);
        let result = (|| {
            let depot = depot(&mut reader)?;
            let found = self.package(&mut reader, name)?;
            let whole = reader.warnings.is_empty();
            let backs = self.backs(&depot, name, before, found["rows"].as_array().map(Vec::as_slice).unwrap_or_default(), whole);
            let mut lines = vec![];
            for uuid in uuids.iter().map(|u| u.as_str().unwrap_or("")) {
                let key = self.owner(uuid).ok_or("Poste hors périmètre ou UUID ambigu. Actualisez le parc.")?;
                let line = backs.iter().find(|b| b["uuid"] == key.as_str()).ok_or("Aucune version d’avant n’est gardée pour un de ces postes.")?;
                let host = line["name"].as_str().unwrap_or("");
                if line["step"] != step.code() {
                    return Err(format!("{host} : {} Relisez la fiche du paquet.", line["why"].as_str().unwrap_or("")));
                }
                let mut line = line.clone();
                if step == Step::Remove {
                    line["again"] = json!(self.alone(&mut reader, &depot, name, uuid, host)?);
                }
                lines.push(line);
            }
            Ok(lines)
        })();
        if result.as_ref().is_err_and(|e: &String| e == EXPIRED) {
            self.expired = true;
            self.by_id.clear();
        }
        result
    }
    /// L’agent retire aussi les paquets installés qui dépendent du paquet retiré. Aucun retour ne
    /// part dans ce cas. Vrai si le paquet du poste ou de son unité le redemandera ensuite.
    fn alone(&self, reader: &mut Reader<'_>, depot: &Depot, name: &str, uuid: &str, host: &str) -> Result<bool, String> {
        let data = reader.request(&format!("/api/v1/host_data?uuid={}&field=installed_packages", encoded(uuid)))?;
        let rows = table(data, Some("installed_packages"))?.rows;
        let named = |r: &Value| pick(r, &["package", "package_name", "name"]);
        if !rows.iter().any(|r| named(r).eq_ignore_ascii_case(name)) {
            return Err(format!("{host} : ses paquets installés n’ont pas pu être vérifiés."));
        }
        let mut again = false;
        for row in rows.iter().filter(|r| !named(r).eq_ignore_ascii_case(name)) {
            let (other, own) = (named(row), matches!(row["section"].as_str(), Some("host" | "unit" | "profile")));
            let list = if row["depends"].is_null() { depot.demands(&other, &pick(row, &["version"])) } else { needs(&row["depends"]) };
            match list {
                Some(list) if !list.iter().any(|d| d.eq_ignore_ascii_case(name)) => (),
                Some(_) if own => again = true,
                Some(_) => return Err(format!("{host} : {other} dépend de {name}. WAPT le retirerait aussi. Aucun retour préparé.")),
                None if own => again = true,
                None => return Err(format!("{host} : dépendances de {other} inconnues. Aucun retour préparé.")),
            }
        }
        Ok(again)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const UID: &str = "00000000-0000-4000-8000-00000000000";
    fn good(v: Value) -> Data {
        Ok(json!({"http_status":200,"content":{"success":true,"result":v}}))
    }
    fn parc(n: usize) -> Queries {
        let mut q = Queries::default();
        q.run(&json!({"op":"hosts"}), |_| good(json!((1..=n).map(|i| json!({"computer_name":format!("PC-{i}"),"uuid":format!("{UID}{i}")})).collect::<Vec<_>>()))).unwrap();
        q
    }
    /// Dépôt, signataires, poses et paquets d’un poste, avec le statut HTTP de chaque route.
    struct World {
        packages: Value,
        trusted: (u16, Value),
        held: (u16, Value),
        rows: Value,
        own: Value,
        seen: Vec<String>,
    }
    impl World {
        fn new(packages: Value, rows: Value) -> Self {
            Self { packages, trusted: (403, json!("")), held: (200, json!([])), rows, own: json!([]), seen: vec![] }
        }
        fn get(&mut self, uri: &str) -> Data {
            self.seen.push(uri.into());
            let with = |(status, v): &(u16, Value)| Ok(json!({"http_status":status,"content":{"success":true,"result":v}}));
            match uri.split('?').next().unwrap() {
                "/api/v3/packages" => good(self.packages.clone()),
                TRUSTED => with(&self.trusted),
                HELD => with(&self.held),
                "/api/v3/hosts_for_package" => good(self.rows.clone()),
                "/api/v1/host_data" => good(json!({"installed_packages":self.own})),
                _ => panic!("{uri}"),
            }
        }
    }
    fn at(i: usize, version: &str) -> Value {
        json!({"host":format!("{UID}{i}"),"host_computer_name":format!("PC-{i}"),"package":"outil","version":version,"install_status":"OK"})
    }
    #[test]
    fn le_controle_compte_les_poses_et_dit_ce_qui_manque() {
        let mut q = parc(3);
        let mut w = World::new(json!([{"package":"outil","version":"2","section":"base"},{"package":"outil","version":"1","section":"base"}]), json!([]));
        w.held.1 = json!([{"package":"outil","version":"1","section":"base","host_uuids":["a","b"],"count":2},{"package":"perdu","version":"1","section":"base","count":1},{"package":"P1","version":"1","section":"host","count":1}]);
        let ask = json!({"op":"depot","uuids":[format!("{UID}1"),format!("{UID}2"),"faux"]});
        let d = q.run(&ask, |u| w.get(u)).unwrap();
        assert_eq!(d["packages"][0]["versions"].as_array().unwrap().iter().map(|v| v["hosts"].clone()).collect::<Vec<_>>(), [json!(0), json!(2)]);
        assert_eq!(d["gone"], json!([{"name":"perdu","hosts":1}]));
        let warning = d["warning"].as_str().unwrap();
        assert!(warning.contains("403") && warning.contains("non comptés : 1"), "{warning}");
        assert!(w.seen[0].contains("newest_only=0") && w.seen[0].contains("group"));
        // Une réponse refusée ou sans nombre laisse les postes inconnus, jamais à zéro.
        w.held.1 = json!([{"package":"outil","version":"1","section":"base"}]);
        assert!(q.run(&ask, |u| w.get(u)).unwrap()["packages"][0]["versions"][1]["hosts"].is_null());
        w.held = (500, json!(""));
        let d = q.run(&ask, |u| w.get(u)).unwrap();
        assert!(d["packages"][0]["versions"][0]["hosts"].is_null() && d["gone"] == json!([]) && d["warning"].as_str().unwrap().contains("non lues"));
    }
    #[test]
    fn la_fiche_propose_le_retour_et_lit_son_issue() {
        let mut q = parc(4);
        let mut w = World::new(json!([{"package":"outil","version":"1"}]), json!([at(1, "2"), at(2, "1")]));
        let before = |step: &str| json!({"version":"1","at":1,"step":step,"sentAt":2});
        let task = json!({"op":"packageCard","package":"outil","before":{format!("{UID}1"):before("remove"),format!("{UID}2"):before("install"),format!("{UID}3"):before("remove"),format!("{UID}4"):{"version":null,"at":1},"ailleurs":before("")}});
        let d = q.run(&task, |u| w.get(u)).unwrap();
        let read = |k: &str| d["back"].as_array().unwrap().iter().map(|b| b[k].as_str().unwrap_or("?").to_owned()).collect::<Vec<_>>();
        assert_eq!(read("outcome"), ["present", "restored", "removed", ""]);
        assert_eq!(read("step"), ["remove", "none", "install", "refused"]);
        // La version d’avant est revenue seule après la désinstallation : ce n’est pas « toujours présent ».
        w.rows = json!([at(1, "1")]);
        assert_eq!(q.run(&task, |u| w.get(u)).unwrap()["back"][0]["outcome"], "restored");
        // Une ligne douteuse rend la liste incomplète : une absence ne prouve plus rien.
        w.rows = json!([at(1, "2"), {"host":"","package":"outil","version":"1"}]);
        let d = q.run(&task, |u| w.get(u)).unwrap();
        assert_eq!((&d["back"][2]["outcome"], &d["back"][2]["step"]), (&json!("unknown"), &json!("refused")));
    }
    #[test]
    fn aucun_retour_ne_part_en_cascade() {
        let mut q = parc(2);
        let mut w = World::new(json!([{"package":"outil","version":"1"}]), json!([at(1, "2")]));
        let before = json!({format!("{UID}1"):{"version":"1","at":1}});
        let uuids = [json!(format!("{UID}1"))];
        let mut check = |w: &mut World, uuids: &[Value], step| q.check_back("outil", step, uuids, &before, |u| w.get(u));
        w.own = json!([{"package":"outil","version":"2"},{"package":"suite","version":"1","section":"base","depends":["outil(>=1)"]}]);
        assert!(check(&mut w, &uuids, Step::Remove).unwrap_err().contains("suite dépend de outil"));
        w.own[1]["depends"] = Value::Null;
        assert!(check(&mut w, &uuids, Step::Remove).unwrap_err().contains("inconnues"));
        // Le paquet du poste le redemande : permis, et dit.
        w.own[1] = json!({"package":"uuid","version":"1","section":"host","depends":"outil,autre"});
        assert_eq!(check(&mut w, &uuids, Step::Remove).unwrap()[0]["again"], true);
        w.own = json!([{"package":"outil","version":"2"}]);
        assert_eq!(check(&mut w, &uuids, Step::Remove).unwrap()[0]["again"], false);
        w.own = json!([]);
        assert!(check(&mut w, &uuids, Step::Remove).unwrap_err().contains("pas pu être vérifiés"));
        assert!(check(&mut w, &uuids, Step::Install).unwrap_err().contains("PC-1"));
        assert!(check(&mut w, &[json!(format!("{UID}2"))], Step::Remove).unwrap_err().contains("Aucune version d’avant"));
        assert!(check(&mut w, &vec![uuids[0].clone(); 21], Step::Remove).is_err());
    }
}
