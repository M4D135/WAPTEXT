//! Lecture d'une file depuis la projection WAPT. Les dépendances sont une
//! simulation isolée en mémoire, sans accès au signataire ou au dépôt.
mod control;
use crate::{ops, string};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

type Data = Result<Value, String>;
const INVALID: &str = "Demande de dépannage invalide.";
const STALE: &str = "Aperçu expiré ou modifié. Recommencez la simulation.";
const TARGET: &str = "Identité WAPT absente ou ambiguë. Actualisez le parc.";
const MAX_AGE: i64 = 300;

// Un état non daté, une heure sans fuseau et un tableau manquant restent inconnus.
// La présence d'un WebSocket n'est pas une preuve d'inactivité.
pub(crate) fn queue(w: &Value, now: OffsetDateTime) -> Value {
    let age = w["status_updated_on"]
        .as_str()
        .filter(|s| !s.ends_with("-00:00"))
        .and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok())
        .map(|stamp| now.unix_timestamp() - stamp.unix_timestamp());
    let counts = [
        "running_tasks_count",
        "pending_install_count",
        "pending_upgrade_count",
        "pending_remove_count",
    ]
    .map(|k| w[k].as_u64());
    let (state, message) = if counts[0].is_some_and(|n| n > 0) {
        ("busy","Tâche active au dernier relevé. Attendez la fin de l’intervention puis relisez la file.")
    } else if counts[1..].iter().any(|n| n.is_some_and(|x| x > 0)) {
        (
            "pending",
            "Opérations en attente. Contrôlez leur progression et relisez la file.",
        )
    } else if counts.contains(&None) || w["pending_install_complete"] != true {
        (
            "incomplete",
            "Liste des tâches ou des attentes incomplète. Contrôlez la file sur le poste.",
        )
    } else if !age.is_some_and(|n| (0..=MAX_AGE).contains(&n)) {
        ("stale","État de la file de plus de cinq minutes, date future ou fuseau absent. Relisez le relevé de l’agent.")
    } else {
        (
            "quiet",
            "Aucune tâche signalée au dernier relevé. Vérifiez aussi l’activité sur le poste.",
        )
    };
    json!({"state":state,"message":message,"ageSeconds":age})
}

// Vérification supplémentaire, après confirmation du redémarrage demandé
// depuis l'assistant. La fiche est relue par UUID via la session existante.
pub(crate) fn verify_activity(data: &Value, request: &Value) -> Result<(), String> {
    let host = &data["tree"]["host_info"];
    let name = string(&host["computer_name"]);
    let fqdn = string(&host["computer_fqdn"]);
    let (dns, _) = ops::resolve(name, fqdn, "");
    if data["error"].is_string() {
        return Err("Nouvelle lecture WAPT impossible. Redémarrage annulé.".into());
    }
    if data["uuid"] != request["uuid"]
        || name.is_empty()
        || fqdn.is_empty()
        || !dns.contains('.')
        || !dns.eq_ignore_ascii_case(string(&request["target"]))
    {
        return Err(TARGET.into());
    }
    if data["queue"]["state"] != "quiet" {
        return Err("Activité WAPT modifiée, incomplète ou inconnue. Relisez la file avant toute intervention.".into());
    }
    let report = queue(&data["tree"]["wapt"], OffsetDateTime::now_utc());
    if report["state"] != "quiet" {
        return Err(format!(
            "Redémarrage annulé. {}",
            string(&report["message"])
        ));
    }
    Ok(())
}

pub(crate) fn restart_request(v: &Value, hosts: &[Value], revision: u64) -> Data {
    if v["action"] != "RestartService"
        || v["repair"] != true
        || v["verified"] != true
        || v.as_object().map(|m| m.len()) != Some(6)
    {
        return Err(INVALID.into());
    }
    if revision == 0 || v["revision"].as_u64() != Some(revision) {
        return Err(TARGET.into());
    }
    let uuid = v["uuid"].as_str().ok_or(TARGET)?;
    let target = ops::validate(&ops::record_dns(
        uuid,
        v["target"].as_str().ok_or(TARGET)?,
        hosts,
    )?)?;
    Ok(
        json!({"action":"RestartService","target":target,"repair":true,
        "verified":true,"uuid":uuid,"revision":revision}),
    )
}

#[derive(PartialEq)]
enum Operation {
    Read,
    Detach,
    Restore,
}
struct Request<'a> {
    op: Operation,
    uuid: &'a str,
    revision: u64,
    dns: String,
    term: &'a str,
    stamp: &'a str,
}
impl<'a> Request<'a> {
    fn parse(v: &'a Value, hosts: &[Value], revision: u64) -> Result<Self, String> {
        if v["action"] != "RepairHost"
            || v["mode"] != "simulation"
            || v.as_object().map(|m| m.len()) != Some(8)
        {
            return Err(INVALID.into());
        }
        let op = match v["op"].as_str() {
            Some("read") => Operation::Read,
            Some("detach") => Operation::Detach,
            Some("restore") => Operation::Restore,
            _ => return Err(INVALID.into()),
        };
        let term = v["term"].as_str().ok_or(INVALID)?;
        let stamp = v["stamp"].as_str().ok_or(INVALID)?;
        if term.len() > 512
            || stamp.len() > 64
            || (op == Operation::Read) != term.is_empty()
            || (op == Operation::Read) != stamp.is_empty()
        {
            return Err(INVALID.into());
        }
        if revision == 0 || v["revision"].as_u64() != Some(revision) {
            return Err(STALE.into());
        }
        let uuid = v["uuid"].as_str().ok_or(TARGET)?;
        let dns = ops::record_dns(uuid, v["target"].as_str().ok_or(TARGET)?, hosts)?;
        Ok(Self {
            op,
            uuid,
            revision,
            dns,
            term,
            stamp,
        })
    }
}

// Le paquet d'exercice est toujours fabriqué ici. Ni octets de contrôle,
// ni version, ni nom de paquet libre fournis par la WebView.
const EXAMPLE_ID: &str = "A0000000-0000-4000-8000-000000000001";
const EXAMPLE:&str="package: A0000000-0000-4000-8000-000000000001\nsection: host\nversion: 1.0-1\ndepends: demo-base, demo-outil (>= 1.2-3), demo-suite (= 2)\nconflicts: demo-ancien\n";

struct Plan {
    uuid: String,
    dns: String,
    revision: u64,
    created: Instant,
    stamp: String,
    original: Vec<String>,
    control: String,
    removed: Option<String>,
}
#[derive(Default)]
pub(crate) struct Simulation(Option<Plan>);

fn stamp() -> Result<String, String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 24];
    SystemRandom::new().fill(&mut bytes).map_err(|_| INVALID)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

impl Simulation {
    pub(crate) fn waiting(&self) -> bool {
        self.0.is_some()
    }
    pub fn run(&mut self, v: &Value, hosts: &[Value], revision: u64) -> Data {
        // Toute validation consomme l'aperçu précédent, succès ou échec.
        let prior = self.0.take();
        let r = Request::parse(v, hosts, revision)?;
        if r.op == Operation::Read {
            let original = control::dependencies(EXAMPLE, EXAMPLE_ID)?;
            let previews = original
                .iter()
                .map(|term| {
                    let detached = control::change(EXAMPLE, EXAMPLE_ID, term, false, &original)?;
                    let restored = control::change(&detached, EXAMPLE_ID, term, true, &original)?;
                    Ok(
                        json!({"term":term,"detached":control::dependencies(&detached,EXAMPLE_ID)?,
                    "restored":control::dependencies(&restored,EXAMPLE_ID)?}),
                    )
                })
                .collect::<Result<Vec<_>, String>>()?;
            let stamp = stamp()?;
            let result = json!({"state":"ready","mode":"simulation","dependencies":original,
                "previews":previews,"stamp":stamp});
            self.0 = Some(Plan {
                uuid: r.uuid.into(),
                dns: r.dns,
                revision: r.revision,
                created: Instant::now(),
                stamp,
                original,
                control: EXAMPLE.into(),
                removed: None,
            });
            return Ok(result);
        }
        let mut p = prior.ok_or(STALE)?;
        if p.created.elapsed() > Duration::from_secs(180)
            || r.stamp != p.stamp
            || r.uuid != p.uuid
            || r.dns != p.dns
            || r.revision != p.revision
        {
            return Err(STALE.into());
        }
        match (r.op, p.removed.as_deref()) {
            (Operation::Detach, None) => {
                p.control = control::change(&p.control, EXAMPLE_ID, r.term, false, &p.original)?;
                p.removed = Some(r.term.into());
                p.stamp = stamp()?;
                let result = json!({"state":"detached","mode":"simulation","stamp":p.stamp,"term":r.term,
                    "dependencies":control::dependencies(&p.control,EXAMPLE_ID)?});
                self.0 = Some(p);
                Ok(result)
            }
            (Operation::Restore, Some(term)) if term == r.term => {
                let restored = control::change(&p.control, EXAMPLE_ID, term, true, &p.original)?;
                let terms = control::dependencies(&restored, EXAMPLE_ID)?;
                if terms != p.original {
                    return Err(STALE.into());
                }
                Ok(json!({"state":"restored","mode":"simulation","term":term,"dependencies":terms}))
            }
            _ => Err(STALE.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn activity() -> Value {
        json!({"status_updated_on":"2026-12-01T10:00:00+01:00","running_tasks_count":0,
            "pending_install_count":0,"pending_install_complete":true,
            "pending_upgrade_count":0,"pending_remove_count":0})
    }
    fn host() -> Value {
        json!({"uuid":"abc","fqdn":"pc-test.wxdemo.local","name":"PC-TEST"})
    }
    fn read() -> Value {
        json!({"action":"RepairHost","mode":"simulation","op":"read","target":host()["fqdn"],
            "uuid":"abc","revision":7,"term":"","stamp":""})
    }
    #[test]
    fn queue_requires_all_counts_and_a_recent_unambiguous_time() {
        let now = OffsetDateTime::parse("2026-12-01T09:05:00Z", &Rfc3339).unwrap();
        let data = activity();
        assert_eq!(queue(&data, now)["state"], "quiet");
        for (k, v, state) in [
            ("running_tasks_count", json!(1), "busy"),
            ("running_tasks_count", json!("0"), "incomplete"),
            ("pending_install_complete", json!(false), "incomplete"),
            ("pending_remove_count", Value::Null, "incomplete"),
            ("pending_upgrade_count", json!(2), "pending"),
            ("status_updated_on", json!("2026-12-01T09:05:01Z"), "stale"),
            ("status_updated_on", json!("2026-12-01T09:04:59"), "stale"),
            ("status_updated_on", json!("2026-12-01T08:59:59Z"), "stale"),
            (
                "status_updated_on",
                json!("2026-12-01T09:04:59-00:00"),
                "stale",
            ),
        ] {
            let mut row = data.clone();
            row[k] = v;
            assert_eq!(queue(&row, now)["state"], state, "{k}");
        }
    }
    #[test]
    fn restart_rechecks_identity_and_queue_after_approval() {
        let mut r = json!({"action":"RestartService","target":host()["fqdn"],"uuid":"abc",
            "revision":7,"verified":true,"repair":true});
        let request = restart_request(&r, &[host()], 7).unwrap();
        assert!(restart_request(&r, &[host()], 8).is_err());
        assert!(restart_request(&r, &[host(), host()], 7).is_err());
        r["verified"] = json!(false);
        assert!(restart_request(&r, &[host()], 7).is_err());
        let mut data = json!({"uuid":"abc","queue":{"state":"quiet"},"tree":{"wapt":activity(),
            "host_info":{"computer_name":"PC-TEST","computer_fqdn":"pc-test.wxdemo.local."}}});
        // L'horloge de la recette ne dépend pas du fuseau de la machine.
        let now = OffsetDateTime::now_utc();
        data["tree"]["wapt"]["status_updated_on"] = json!(format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        ));
        verify_activity(&data, &request).unwrap();
        data["tree"]["wapt"]["running_tasks_count"] = json!(1);
        assert!(verify_activity(&data, &request).is_err());
        data["tree"]["wapt"]["running_tasks_count"] = json!(0);
        data["tree"]["host_info"]["computer_fqdn"] = json!("pc-other.wxdemo.local");
        assert!(verify_activity(&data, &request).is_err());
    }
    #[test]
    fn detach_and_restore_are_ordered_exclusive_simulations() {
        let mut demo = Simulation::default();
        let mut r = read();
        let ready = demo.run(&r, &[host()], 7).unwrap();
        r["op"] = json!("detach");
        r["term"] = ready["dependencies"][1].clone();
        r["stamp"] = ready["stamp"].clone();
        let detached = demo.run(&r, &[host()], 7).unwrap();
        assert_eq!(detached["state"], "detached");
        assert_eq!(detached["dependencies"], ready["previews"][1]["detached"]);
        assert_ne!(detached["stamp"], ready["stamp"]);
        r["op"] = json!("restore");
        r["stamp"] = detached["stamp"].clone();
        let restored = demo.run(&r, &[host()], 7).unwrap();
        assert_eq!(restored["dependencies"], ready["dependencies"]);
        assert_eq!(restored["state"], "restored");
        assert!(demo.run(&r, &[host()], 7).is_err());
    }
    #[test]
    fn no_replay_or_arbitrary_control() {
        let mut demo = Simulation::default();
        for (key, value) in [
            ("op", json!("upload")),
            ("mode", json!("production")),
            ("uuid", json!("other")),
            ("revision", json!(8)),
            ("target", json!("127.0.0.1")),
            ("term", json!("demo-outil")),
            ("control", json!("unexpected")),
            ("op", json!("restore")),
        ] {
            let mut r = read();
            let ready = demo.run(&r, &[host()], 7).unwrap();
            r["op"] = json!("detach");
            r["term"] = ready["dependencies"][1].clone();
            r["stamp"] = ready["stamp"].clone();
            let mut altered = r.clone();
            altered[key] = value;
            assert!(demo.run(&altered, &[host()], 7).is_err(), "{key}");
            assert!(demo.run(&r, &[host()], 7).is_err());
        }
        let mut r = read();
        let ready = demo.run(&r, &[host()], 7).unwrap();
        demo.0.as_mut().unwrap().created -= Duration::from_secs(181);
        r["op"] = json!("detach");
        r["term"] = ready["dependencies"][1].clone();
        r["stamp"] = ready["stamp"].clone();
        assert!(demo.run(&r, &[host()], 7).is_err());
        assert!(demo.run(&read(), &[host(), host()], 7).is_err());
    }
}
