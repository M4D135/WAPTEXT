//! Campagne d'installation de la session WAPT. Un pas = un paquet sur une
//! vague. Les observations et le curseur restent côté Rust. Aucun envoi ici.
use crate::{deploy, depot, string, waves};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const CHANGED: &str =
    "Le dépôt ou le périmètre a changé. Vérifiez le dernier envoi puis refaites la simulation.";
const WAIT: &str =
    "Relisez les états WAPT. Aucune reprise sans vérification de l’étape précédente.";
const BAD: &str = "Données de campagne ambiguës ou incomplètes. Aucune demande préparée.";

// Un seul champ parmi les variantes d'un contrat ou plusieurs qui concordent.
// Jamais de valeur par défaut provenant de la demande ou d'un autre poste.
pub(super) fn field<'a>(row: &'a Value, keys: &[&str]) -> Result<&'a str, String> {
    let mut seen = "";
    for &key in keys {
        if row[key].is_null() {
            continue;
        }
        let value = row[key].as_str().ok_or(BAD)?.trim();
        if value.len() > 512
            || value.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err(BAD.into());
        }
        if !value.is_empty() {
            if !seen.is_empty() && !value.eq_ignore_ascii_case(seen) {
                return Err(BAD.into());
            }
            seen = value;
        }
    }
    Ok(seen)
}

/// UUID du poste d’une ligne d’installation. WAPT 2.7 le nomme « host » quand la
/// demande choisit ses colonnes. Un nom à sa place ne désigne aucun poste.
pub(super) fn holder<'a>(row: &'a Value, keys: &[&str]) -> Result<&'a str, String> {
    Ok(match field(row, keys)? {
        "" => row["host"]
            .as_str()
            .filter(|id| deploy::valid_uuid(id))
            .unwrap_or(""),
        id => id,
    })
}

pub(super) fn basket(v: &Value) -> Result<Vec<String>, String> {
    let names = v["packages"].as_array().map(Vec::as_slice).unwrap_or_default();
    // Un nom qui n’est pas du texte est refusé comme un nom vide.
    deploy::basket(&names.iter().map(string).collect::<Vec<_>>())
}

// Ne jamais deviner la version qui sera retenue par trigger-action.
// Un nom absent, ambigu ou en conflit conserve sa place dans l'aperçu,
// mais empêche la préparation de l'ensemble de la campagne.
// Le dépôt juge aussi les dépendances : ce que l’agent ajoutera entre dans le
// verdict, donc une dépendance publiée ou retirée entre deux lectures se voit.
pub(super) fn project(names: &[String], rows: &[Value]) -> Result<Vec<Value>, String> {
    let verdicts = depot::Depot::read(rows)?.basket(names, None);
    let mut packages = Vec::new();
    for (name, verdict) in names.iter().zip(verdicts) {
        let mut variants = vec![];
        let mut conflict = false;
        for row in rows {
            let actual = field(row, &["package", "package_name"])?;
            let actual = if actual.is_empty() {
                field(row, &["name"])?
            } else {
                actual
            };
            if !actual.eq_ignore_ascii_case(name) {
                continue;
            }
            if variants.len() >= 128 {
                return Err("Plus de 128 variantes du même paquet.".into());
            }
            let conflicts = field(row, &["conflicts"])?;
            for term in conflicts
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let key = term.split([' ', '(']).next().unwrap_or("");
                if !deploy::valid_package(key) || names.iter().any(|s| s.eq_ignore_ascii_case(key))
                {
                    conflict = true;
                }
            }
            variants.push(json!({
                "name":actual,"version":field(row,&["version","package_version"])?,
                "architecture":field(row,&["architecture","arch"])?,
                "maturity":field(row,&["maturity"])?,
                "depends":field(row,&["depends"])?,"conflicts":conflicts,
                "id":field(row,&["package_uuid"])?,
                "checksum":field(row,&["md5sum"])?,
            }));
        }
        let told = verdict["reasons"].as_array().map(Vec::as_slice).unwrap_or_default();
        let stop = told.iter().find(|r| r["level"] == "blocked");
        let reason = match variants.as_slice() {
            [] => "Absent du catalogue",
            _ if conflict => "Conflit déclaré ou condition non reconnue",
            [v] if v["name"] != name.as_str() || string(&v["version"]).is_empty() => {
                "Nom ou version à vérifier"
            }
            [_] => stop.map_or("", |r| string(&r["text"])),
            _ => "Plusieurs variantes, choix de l’agent incertain",
        };
        packages.push(json!({"name":name,"variants":variants,"reason":reason,"level":verdict["level"],
            "notes":told.iter().map(|r| &r["text"]).collect::<Vec<_>>(),"adds":verdict["adds"]}));
    }
    Ok(packages)
}

/// Verdict montré à la page, sans identifiant de paquet ni empreinte.
pub(super) fn shown(packages: &[Value]) -> Value {
    let mut packages = packages.to_vec();
    for p in &mut packages {
        for v in p["variants"].as_array_mut().into_iter().flatten() {
            if let Some(fields) = v.as_object_mut() {
                fields.remove("id");
                fields.remove("checksum");
            }
        }
    }
    Value::Array(packages)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    Planned,
    Ready,
    Accepted,
    Failed,
    Unknown,
    Skipped,
    Blocked,
    Verified,
}

impl State {
    fn code(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Ready => "ready",
            Self::Accepted => "sent",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
            Self::Skipped => "skipped",
            Self::Blocked => "blocked",
            Self::Verified => "verified",
        }
    }
    pub(super) fn eligible(self) -> bool {
        matches!(self, Self::Ready | Self::Skipped)
    }
}

pub(super) struct Campaign {
    id: String,
    names: Vec<String>,
    packages: Vec<Value>,
    scope: Value,
    plan: Value,
    expires: Instant,
    wave: usize,
    package: usize,
    states: Vec<State>,
    inspected: bool,
    verified: usize,
}

impl Campaign {
    pub(super) fn create(
        input: &Value,
        hosts: &[Value],
        revision: u64,
        id: String,
        read: impl FnOnce() -> Result<Vec<Value>, String>,
    ) -> Result<Self, String> {
        let names = basket(input)?;
        let plan = waves::prepare(input, hosts, revision)?;
        let count = input["indices"].as_array().ok_or(BAD)?.len();
        deploy::pairs(count, names.len())?;
        let packages = project(&names, &read()?)?;
        let mut c = Self {
            id,
            names,
            packages,
            scope: input["indices"].clone(),
            plan,
            expires: Instant::now() + Duration::from_secs(8 * 3600),
            wave: 0,
            package: 0,
            states: vec![],
            inspected: false,
            verified: 0,
        };
        c.reset();
        Ok(c)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    pub(super) fn id(&self) -> &str {
        &self.id
    }

    fn indices(&self) -> &[Value] {
        self.plan["waves"][self.wave]["indices"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn reset(&mut self) {
        self.inspected = false;
        self.states = vec![State::Planned; self.indices().len()];
    }

    fn valid(&self) -> bool {
        !self.states.is_empty()
            && Instant::now() < self.expires
            && self.packages.iter().all(|p| p["reason"] == "")
    }

    fn can_prepare(&self) -> bool {
        self.valid()
            && self.inspected
            && self.states.iter().any(|s| s.eligible())
            && self
                .states
                .iter()
                .all(|s| s.eligible() || *s == State::Verified)
    }

    pub(super) fn view(&self) -> Value {
        let wave_count = self.plan["waves"].as_array().map_or(0, Vec::len);
        json!({"id":self.id,"wave":self.wave,"package":self.package,"verified":self.verified,
            "states":self.states.iter().map(|s| s.code()).collect::<Vec<_>>(),
            "complete":wave_count>0 && self.wave==wave_count,
            "canRead":self.valid(),"canPrepare":self.can_prepare()})
    }

    pub(super) fn preview(&self) -> Value {
        let mut data = self.plan.clone();
        let total: usize = data["waves"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|w| w["indices"].as_array().map_or(0, Vec::len))
            .sum();
        data["requests"] = json!(total * self.packages.len());
        data["packages"] = shown(&self.packages);
        data["expires"] = json!(self.expires.saturating_duration_since(Instant::now()).as_secs());
        data["step"] = self.view();
        data
    }

    pub(super) fn check(&self, req: &Value, revision: u64) -> Result<(), String> {
        if !self.valid()
            || req["id"] != self.id
            || req["wave"] != self.wave
            || req["package"] != self.package
            || req["revision"] != revision
            || self.plan["revision"] != revision
            || req["indices"] != self.scope
        {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub(super) fn validate_catalog(&self, rows: &[Value]) -> Result<(), String> {
        if project(&self.names, rows)? != self.packages {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    pub(super) fn name(&self) -> &str {
        &self.names[self.package]
    }

    // L'absence de ligne ne prouve ni échec ni réussite. Après émission, seul
    // un relevé positif pour ce couple UUID/paquet peut lever le blocage.
    fn observations(&self, hosts: &[Value], rows: &[Value]) -> Result<Vec<State>, String> {
        let mut by_id = HashMap::new();
        for row in rows {
            let uid = holder(row, &["host_id", "host_uuid"])?;
            if uid.is_empty() || field(row, &["package", "package_name"])? != self.name() {
                return Err(BAD.into());
            }
            by_id
                .entry(uid.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(row));
        }
        let version = string(&self.packages[self.package]["variants"][0]["version"]);
        self.indices()
            .iter()
            .zip(&self.states)
            .map(|(index, &previous)| {
                let host = &hosts[index.as_u64().ok_or(BAD)? as usize];
                let (uid, name, fqdn) = deploy::identity(host)?;
                let row = by_id.get(&uid.to_ascii_lowercase()).copied();
                let mut refused = false;
                let known = match row {
                    Some(None) => false,
                    None => true,
                    Some(Some(r)) => {
                        let pc = field(r, &["host_computer_name", "computer_name"])?;
                        let dns = field(r, &["host_computer_fqdn", "computer_fqdn"])?;
                        let consistent = (pc.is_empty()
                            || pc.eq_ignore_ascii_case(name)
                            || pc.eq_ignore_ascii_case(fqdn.split('.').next().unwrap_or("")))
                            && (dns.is_empty()
                                || dns.trim_end_matches('.').eq_ignore_ascii_case(fqdn));
                        if consistent
                            && r["install_status"] == "OK"
                            && field(r, &["install_status", "package_status", "status"])? == "OK"
                            && field(r, &["version", "package_version", "installed_version"])?
                                == version
                        {
                            return Ok(State::Verified);
                        }
                        refused = consistent && r["install_status"] == "ERROR";
                        false
                    }
                };
                Ok(match previous {
                    State::Accepted if refused => State::Failed,
                    State::Accepted | State::Failed | State::Unknown => previous,
                    State::Verified => State::Unknown,
                    State::Skipped if known => State::Skipped,
                    _ if known => State::Ready,
                    _ => State::Blocked,
                })
            })
            .collect()
    }

    pub(super) fn keys(&self, hosts: &[Value], server: &str, user: &str) -> Vec<String> {
        self.indices()
            .iter()
            .map(|index| {
                let uid = string(&hosts[index.as_u64().unwrap() as usize]["uuid"]);
                super::receipts::key(server, user, uid, self.name())
            })
            .collect()
    }
    pub(super) fn states(&self) -> &[State] {
        &self.states
    }

    pub(super) fn inspect(
        &mut self,
        hosts: &[Value],
        rows: &[Value],
        keys: &[String],
    ) -> Result<Value, String> {
        self.inspected = false;
        let mut states = self.observations(hosts, rows)?;
        super::receipts::review(keys, &mut states)?;
        self.states = states;
        self.inspected = true;
        if self.states.iter().all(|s| *s == State::Verified) {
            self.verified += self.states.len();
            self.package += 1;
            if self.package == self.names.len() {
                self.package = 0;
                self.wave += 1;
            }
            self.reset();
        }
        Ok(self.view())
    }

    pub(super) fn prepare(&self, hosts: &[Value], rows: &[Value]) -> Result<deploy::Plan, String> {
        if !self.can_prepare() || self.observations(hosts, rows)? != self.states {
            return Err(WAIT.into());
        }
        let ids = self
            .indices()
            .iter()
            .zip(&self.states)
            .filter(|(_, s)| s.eligible())
            .map(|(i, _)| &hosts[i.as_u64().unwrap() as usize]["uuid"])
            .collect::<Vec<_>>();
        deploy::plan(
            &json!({"op":"install","uuids":ids,"package":self.name()}),
            hosts,
        )
    }

    pub(super) fn record(&mut self, hosts: &[Value], result: &Value) {
        self.inspected = false;
        let mut rows = result["rows"].as_array().into_iter().flatten();
        let indices = &self.plan["waves"][self.wave]["indices"];
        for (i, state) in self.states.iter_mut().enumerate() {
            if !state.eligible() {
                continue;
            }
            let uid = &hosts[indices[i].as_u64().unwrap() as usize]["uuid"];
            let row = rows.next().filter(|r| r["uuid"] == *uid);
            *state = match row.map(|r| string(&r["status"])) {
                Some("sent") => State::Accepted,
                // Contrôle refusé avant toute commande d’envoi, donc non-envoi certain.
                Some("failed") if row.is_some_and(|r| r["emitted"] == false) => State::Skipped,
                Some("failed") => State::Failed,
                Some("skipped") => State::Skipped,
                _ => State::Unknown,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    impl Campaign {
        fn inspect_test(&mut self, hosts: &[Value], rows: &[Value]) -> Result<Value, String> {
            self.inspect(hosts, rows, &self.keys(hosts, "one", "reader"))
        }
    }
    fn hosts() -> Vec<Value> {
        (0..5)
            .map(|i| {
                json!({
                    "uuid":format!("A0000000-0000-4000-8000-{i:012}"),
                    "name":format!("PC-{i}"),"fqdn":format!("pc-{i}.example.invalid"),
                    "reachable":i!=4
                })
            })
            .collect()
    }
    fn request() -> Value {
        json!({"indices":[0,1,2,3,4],"revision":9,"pilot":3,"size":2,"online":true,"mode":"order",
            "packages":["outil-a","outil-b"],"wave":0,"package":0,"id":"test"})
    }
    fn catalog() -> Vec<Value> {
        vec![
            json!({"package":"outil-a","version":"2.1-1","architecture":"all","maturity":"DEV","ignored":"PRIVE-FICTIF"}),
            json!({"package":"outil-b","version":"3.1-1","architecture":"x64","depends":"outil-a"}),
        ]
    }
    fn proof(index: usize, package: usize) -> Value {
        let p = &catalog()[package];
        json!({"host_id":hosts()[index]["uuid"],"package":p["package"],"version":p["version"],"install_status":"OK"})
    }
    fn create() -> Campaign {
        Campaign::create(&request(), &hosts(), 9, "test".into(), || Ok(catalog())).unwrap()
    }

    /// Un paquet dont une dépendance manque au dépôt arrête la simulation, avec sa cause.
    #[test]
    fn la_simulation_refuse_un_paquet_bloque() {
        let read = |depends: &str| {
            let rows = vec![
                json!({"package":"outil-a","version":"2.1-1","architecture":"all","maturity":"PROD","depends":depends}),
                json!({"package":"outil-b","version":"3.1-1","architecture":"all","maturity":"PROD"}),
            ];
            let list = project(&["outil-a".into(), "outil-b".into()], &rows).unwrap();
            [0, 1].map(|i| string(&list[i]["reason"]).to_owned())
        };
        assert_eq!(read("outil-b"), ["", ""]);
        let [refused, other] = read("outil-absent");
        assert!(refused.contains("outil-absent"), "{refused}");
        assert_eq!(other, "");
    }
    #[test]
    fn preflight_rejects_unsafe_requests_before_read() {
        for names in [
            json!([]),
            json!(["outil", "OUTIL"]),
            json!(["x,y"]),
            json!(["-x"]),
            json!((0..13).map(|n| format!("p{n}")).collect::<Vec<_>>()),
        ] {
            let mut r = request();
            r["packages"] = names;
            assert!(Campaign::create(&r, &hosts(), 9, "test".into(), || panic!()).is_err());
        }
        let mut c = create();
        assert!(c.check(&request(), 9).is_ok());
        assert!(c.check(&request(), 8).is_err());
        for (k, v) in [
            ("id", json!("ancien")),
            ("package", json!(1)),
            ("wave", json!(1)),
            ("indices", json!([0, 2])),
        ] {
            let mut r = request();
            r[k] = v;
            assert!(c.check(&r, 9).is_err());
        }
        // Un agent de CI peut avoir démarré il y a moins de huit heures.
        c.expires = Instant::now();
        assert!(c.check(&request(), 9).is_err());
    }

    #[test]
    fn les_colonnes_de_wapt_2_7_verifient_aussi_une_etape() {
        let h = hosts();
        let ligne = |i: usize, host: &Value| {
            let mut row = proof(i, 0);
            row.as_object_mut().unwrap().remove("host_id");
            row["host"] = host.clone();
            row
        };
        let mut c = create();
        let vue = c.inspect_test(&h, &[ligne(0, &h[0]["uuid"])]).unwrap();
        assert_eq!(vue["states"][0], "verified");
        // Un nom à la place de l’UUID ne prouve rien : la relecture s’arrête.
        assert!(create().inspect_test(&h, &[ligne(0, &h[0]["name"])]).is_err());
    }

    #[test]
    fn catalog_conflicts_ambiguity_and_revision() {
        let c = create();
        let data = c.preview();
        assert_eq!(data["requests"], 8);
        assert_eq!(data["offline"], json!([4]));
        assert_eq!(data["packages"][1]["variants"][0]["depends"], "outil-a");
        assert!(!data.to_string().contains("PRIVE-FICTIF"));
        let mut revised = catalog();
        revised[0]["version"] = json!("2.1-2");
        assert!(c.validate_catalog(&revised).is_err());
        let mut duplicated = catalog();
        duplicated.push(catalog()[0].clone());
        let mut incompatible = catalog();
        incompatible[0]["conflicts"] = json!("autre, OUTIL-b (>= 1.0)");
        for rows in [vec![], duplicated, incompatible] {
            let rejected =
                Campaign::create(&request(), &hosts(), 9, "test".into(), || Ok(rows)).unwrap();
            assert!(!rejected.valid());
            assert!(rejected.check(&request(), 9).is_err());
        }
    }

    #[test]
    fn une_dependance_absente_bloque_et_son_changement_se_voit() {
        let with = |depends: &str, extra: Option<Value>| {
            let mut rows = catalog();
            rows[1]["depends"] = json!(depends);
            rows.extend(extra);
            rows
        };
        let create = |rows: Vec<Value>| Campaign::create(&request(), &hosts(), 9, "test".into(), || Ok(rows)).unwrap();
        let missing = create(with("outil-a,socle-absent", None));
        assert!(!missing.valid());
        assert_eq!(missing.preview()["packages"][1]["reason"], "Dépendance absente du dépôt : socle-absent.");
        // La version de ce que l’agent ajoutera fait partie de l’accord.
        let library = |version: &str| Some(json!({"package":"socle","version":version,"architecture":"all"}));
        let c = create(with("socle", library("1.0-1")));
        assert!(c.valid());
        assert_eq!(c.preview()["packages"][1]["adds"], json!([{"name":"socle","version":"1.0-1"}]));
        assert!(c.validate_catalog(&with("socle", library("1.0-1"))).is_ok());
        assert!(c.validate_catalog(&with("socle", library("1.1-1"))).is_err());
        assert!(c.preview()["expires"].as_u64().is_some_and(|s| (28_000..=28_800).contains(&s)));
    }

    #[test]
    fn un_poste_mis_de_cote_n_entre_dans_aucune_vague() {
        let mut h = hosts();
        h[1]["aside"] = json!("Direction");
        let c = Campaign::create(&request(), &h, 9, "test".into(), || Ok(catalog())).unwrap();
        let data = c.preview();
        assert_eq!(data["aside"], json!([1]));
        assert!(!data["waves"].to_string().contains("[0,1"));
        assert_eq!(data["requests"], 6);
    }

    #[test]
    fn no_repetition_after_timeout_or_partial_stop() {
        let mut c = create();
        let h = hosts();
        assert!(c.prepare(&h, &[]).is_err());
        c.inspect_test(&h, &[]).unwrap();
        assert_eq!(c.prepare(&h, &[]).unwrap().preview()["count"], 3);
        assert!(c.prepare(&h, &[proof(1, 0)]).is_err());
        c.record(
            &h,
            &json!({"rows":[{"uuid":h[0]["uuid"],"status":"sent"},
            {"uuid":h[1]["uuid"],"status":"unknown"},{"uuid":h[2]["uuid"],"status":"skipped"}]}),
        );
        assert_eq!(c.view()["states"], json!(["sent", "unknown", "skipped"]));
        assert!(c.prepare(&h, &[]).is_err());
        c.inspect_test(&h, &[proof(0, 0)]).unwrap();
        assert!(!c.can_prepare());
        let verified = [proof(0, 0), proof(1, 0)];
        c.inspect_test(&h, &verified).unwrap();
        let resume = c.prepare(&h, &verified).unwrap().preview();
        assert_eq!(resume["count"], 1);
        assert_eq!(resume["targets"][0]["uuid"], h[2]["uuid"]);
        c.inspect_test(&h, &[proof(0, 0), proof(1, 0), proof(2, 0)])
            .unwrap();
        assert_eq!((c.wave, c.package, c.verified), (0, 1, 3));
        assert!(c.check(&request(), 9).is_err());
        c.inspect_test(&h, &[proof(0, 1), proof(1, 1), proof(2, 1)])
            .unwrap();
        assert_eq!((c.wave, c.package, c.verified), (1, 0, 6));
        for n in 0..=1 {
            c.inspect_test(&h, &[proof(3, n)]).unwrap();
        }
        assert_eq!(c.view()["complete"], true);
        assert_eq!(c.verified, 8);
        assert!(!c.can_prepare());
    }

    #[test]
    fn reported_install_error_is_not_left_as_accepted() {
        let mut c = create();
        let h = hosts();
        c.inspect_test(&h, &[]).unwrap();
        c.record(
            &h,
            &json!({"rows":(0..3).map(|i| json!({"uuid":h[i]["uuid"],"status":"sent"})).collect::<Vec<_>>()}),
        );
        let mut refused = proof(1, 0);
        refused["install_status"] = json!("ERROR");
        let view = c.inspect_test(&h, &[proof(0, 0), refused]).unwrap();
        assert_eq!(view["states"], json!(["verified", "failed", "sent"]));
    }

    #[test]
    fn no_verification_from_ambiguous_evidence() {
        let h = hosts();
        let mut c = create();
        for (field, wrong) in [
            ("computer_fqdn", "pc-0.other.invalid"),
            ("install_status", "RUNNING"),
            ("version", "2.1-0"),
            ("computer_name", "PC-4"),
        ] {
            let mut row = proof(0, 0);
            row[field] = json!(wrong);
            c.inspect_test(&h, &[row]).unwrap();
            assert_eq!(c.states[0], State::Blocked);
            assert!(!c.can_prepare());
        }
        c.inspect_test(&h, &[proof(0, 0), proof(0, 0)]).unwrap();
        assert_eq!(c.states[0], State::Blocked);
        assert!(c.inspect_test(&h, &[proof(0, 1)]).is_err());
        assert!(c
            .inspect_test(&h, &[json!({"install_status":"OK","package":"outil-a"})])
            .is_err());
        assert!(!c.can_prepare());
    }
    #[test]
    fn partial_response_is_not_a_campaign_snapshot() {
        let mut q = crate::queries::Queries::default();
        assert!(q.campaign_rows(Some("a,b"), |_| panic!()).is_err());
        assert!(q.campaign_rows(Some("outil-a"),|path|{
            assert_eq!(path,"/api/v3/hosts_for_package?limit=10000&package=outil-a");
            Ok(json!({"http_status":200,"content":{"success":true,"total":3,"result":[proof(0,0)]}}))
        }).is_err());
    }
}
