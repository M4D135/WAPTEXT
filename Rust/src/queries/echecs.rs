//! Paquets en erreur dans tout le parc, puis cause de chaque échec. Lecture seule, à la demande.
//! WAPT rend d’abord les paquets et leurs postes, sans date ni journal (`packages_for_hosts`, lu dans
//! WAPT 2.7.0). La cause et la date viennent ensuite du journal gardé par le serveur, poste par poste.
//! Un poste non lu reste nommé : il ne vaut jamais « sans erreur ».
use super::*;

const STATES: &str = "/api/v3/packages_for_hosts";
/// Un chemin reste sous la limite du transport : 150 identifiants au plus.
const HOSTS_AT_ONCE: usize = 150;
const GROUPS: usize = 20_000;
const DENIED_HERE: &str = "Vérifiez les droits de lecture de votre compte.";

impl Queries {
    pub(super) fn fleet_errors(&self, reader: &mut Reader<'_>, task: &Value) -> Data {
        let uids = self.asked(task, HOSTS_AT_ONCE)?;
        let list = uids.iter().map(|u| encoded(u)).collect::<Vec<_>>().join(",");
        let known: HashSet<String> = uids.iter().map(|u| identity::key(u)).collect();
        let uri = format!("{STATES}?limit={GROUPS}&install_status=ERROR&host_uuids={list}");
        let (parc::Read { rows, cut }, source) = match parc::read(reader, &uri, GROUPS, DENIED_HERE) {
            // Serveur sans cette lecture : les paquets en erreur annoncés par l’agent à son dernier passage.
            Err(e) if e == parc::NO_ROUTE => {
                let uri = format!("{HOSTS}?limit={HOSTS_AT_ONCE}&no_default_columns=1&columns=uuid,last_update_status/errors&uuid={list}");
                (parc::read(reader, &uri, HOSTS_AT_ONCE + 1, DENIED_HERE)?, "agent")
            }
            read => (read?, "server"),
        };
        let mut stray = 0;
        let mut found: Vec<(String, String, Vec<String>)> = Vec::new();
        let mut add = |name: &str, version: &str, uuids: Vec<String>| {
            let version = if tracking::version(version) { version } else { "" };
            match found.iter_mut().find(|(n, v, _)| n == name && v == version) {
                Some((.., list)) => list.extend(uuids),
                None => found.push((name.into(), version.into(), uuids)),
            }
        };
        let mut silent = 0;
        for row in &rows {
            let own = |v: &Value| self.owner(&text(v)).filter(|u| known.contains(u));
            if source == "server" {
                let name = text(&row["package"]);
                // Le filtre est aussi vérifié ici : un serveur qui l’ignore ne crée pas de fausse erreur.
                if text(&row["install_status"]) != "ERROR" {
                    continue;
                }
                let all = row["host_uuids"].as_array().map(Vec::as_slice).unwrap_or_default();
                let uuids: Vec<_> = all.iter().filter_map(own).collect();
                stray += all.len() - uuids.len();
                if tracking::valid_name(&name) && !uuids.is_empty() {
                    add(&name, &text(&row["version"]), uuids)
                } else {
                    stray += uuids.len()
                }
            } else {
                let Some(uid) = own(&row["uuid"]) else { continue };
                let Some(list) = inventory_field(row, "last_update_status/errors").as_array() else {
                    silent += 1;
                    continue;
                };
                for one in list {
                    match inventory::requirement(one, false) {
                        Some(name) => {
                            let version = text(one);
                            let version = version.rsplit_once("(=").map_or("", |(_, v)| v.trim_end_matches(')').trim());
                            add(name, version, vec![uid.clone()])
                        }
                        None => stray += 1,
                    }
                }
            }
        }
        let list: Vec<_> = found
            .into_iter()
            .map(|(package, version, mut uuids)| {
                uuids.sort();
                uuids.dedup();
                json!({"package":package,"version":version,"uuids":uuids})
            })
            .collect();
        Ok(json!({"rows":list,"stray":stray,"silent":silent,"truncated":cut,"source":source}))
    }

    /// Cause, date et dernière ligne reconnue de chaque paquet en erreur. Vingt postes au plus.
    pub(super) fn fleet_causes(&self, reader: &mut Reader<'_>, task: &Value) -> Data {
        let (mut rows, mut failed, mut partial) = (Vec::new(), Vec::new(), Vec::new());
        for raw in self.asked(task, parc::LOT)? {
            let uid = identity::key(&raw);
            let warnings = reader.warnings.len();
            let data = match tracking::load(reader, &raw) {
                Ok(data) => data,
                // Sans session ni réseau, les postes suivants échoueraient aussi.
                Err(e) if e == EXPIRED || e == NETWORK => return Err(e),
                Err(_) => {
                    failed.push(uid);
                    continue;
                }
            };
            if reader.warnings.len() > warnings {
                reader.warnings.truncate(warnings);
                partial.push(uid.clone())
            }
            for p in data["packages"].as_array().into_iter().flatten().filter(|p| p["status"] == "ERROR") {
                let lines = p["installOutput"]["lines"].as_array();
                rows.push(json!({"uuid":uid,"package":p["name"],"version":p["version"],"date":p["date"],"audit":p["audit"],
                    "cause":p["cause"],"line":lines.and_then(|l| l.last())}))
            }
        }
        Ok(json!({"rows":rows,"failed":failed,"partial":partial}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
    const B: &str = "4C4C4544-0042-3010-8051-B4C04F4A3133";
    const C: &str = "4C4C4544-0042-3010-8051-B4C04F4A3134";
    fn ask(task: Value, answer: impl Fn(&str) -> (u16, Value)) -> (Data, Vec<String>) {
        let mut q = Queries::default();
        for (uuid, name) in [(A, Some("PC-A")), (B, Some("PC-B")), (C, None)] {
            q.by_id.insert(identity::key(uuid), name.map(str::to_owned));
        }
        let mut seen = vec![];
        let out = q.run(&task, |path| {
            seen.push(path.to_owned());
            let (code, body) = answer(path);
            Ok(json!({"http_status":code,"content":body}))
        });
        (out, seen)
    }
    fn good(rows: Value) -> (u16, Value) {
        (200, json!({"success":true,"result":rows}))
    }
    fn errors(uuids: &[&str]) -> Value {
        json!({"op":"fleetErrors","uuids":uuids})
    }

    #[test]
    fn les_erreurs_restent_rattachees_aux_postes_demandes() {
        let (out, seen) = ask(errors(&[A, B]), |_| {
            good(json!([
                {"package":"demo-agenda","version":"2.0-1","install_status":"ERROR","host_uuids":[A,C,"4C4C4544-0042-3010-8051-B4C04F4A3139"]},
                {"package":"demo-agenda","version":"2.0-1","install_status":"ERROR","last_audit_status":"OK","host_uuids":[B,A]},
                {"package":"demo-lecteur","version":"1-0","install_status":"OK","host_uuids":[A]},
                {"package":"nom interdit !","version":"1","install_status":"ERROR","host_uuids":[A]}
            ]))
        });
        let mut both = [identity::key(A), identity::key(B)];
        both.sort();
        let out = out.unwrap();
        assert_eq!(out["rows"], json!([{"package":"demo-agenda","version":"2.0-1","uuids":both}]));
        assert_eq!((&out["stray"], &out["source"], &out["truncated"]), (&json!(3), &json!("server"), &json!(false)));
        assert_eq!(seen, [format!("{STATES}?limit=20000&install_status=ERROR&host_uuids={A},{B}")]);
    }
    #[test]
    fn un_serveur_sans_cette_lecture_a_un_repli_annonce() {
        let (out, seen) = ask(errors(&[A, B]), |path| {
            if path.starts_with(STATES) {
                return (404, Value::Null);
            }
            good(json!([{"uuid":A,"last_update_status":{"errors":["demo-agenda (=2.0-1)","texte libre"]}},{"uuid":B,"last_update_status":{}}]))
        });
        let out = out.unwrap();
        assert_eq!(out["rows"], json!([{"package":"demo-agenda","version":"2.0-1","uuids":[identity::key(A)]}]));
        assert_eq!((&out["source"], &out["silent"], &out["stray"], seen.len()), (&json!("agent"), &json!(1), &json!(1), 2));
        // Un refus n’est pas une absence de route : aucun repli.
        let (out, seen) = ask(errors(&[A]), |_| (403, Value::Null));
        assert!(out.unwrap_err().contains("403") && seen.len() == 1);
    }
    #[test]
    fn seuls_des_postes_surs_du_releve_partent_au_serveur() {
        let many = vec![json!(A); HOSTS_AT_ONCE + 1];
        for uuids in [json!([]), json!(many), json!([A, A]), json!([C]), json!(["autre"]), Value::Null] {
            for op in ["fleetErrors", "fleetCauses"] {
                let (out, seen) = ask(json!({"op":op,"uuids":uuids}), |_| panic!("aucune lecture"));
                assert!(out.is_err() && seen.is_empty(), "{op} {uuids}");
            }
        }
        let long: Vec<_> = (0..HOSTS_AT_ONCE).map(|_| encoded(A)).collect();
        assert!(STATES.len() + long.join(",").len() + 60 < 8_192);
    }
    #[test]
    fn la_cause_sort_sans_le_journal_et_un_poste_non_lu_se_dit() {
        let (out, _) = ask(json!({"op":"fleetCauses","uuids":[A, B]}), |path| {
            if path.contains(B) {
                return (403, Value::Null);
            }
            good(json!([
                {"package":"demo-agenda","version":"2.0-1","install_status":"ERROR","install_date":"2026-12-30T10:00:00",
                    "install_output":"Installing demo-agenda 2.0-1\nC:\\Users\\prenom.nom PRIVE\nexit code: 1618"},
                {"package":"demo-lecteur","version":"1-0","install_status":"OK","install_output":"exit code: 1603"}
            ]))
        });
        let out = out.unwrap();
        assert_eq!(out["rows"].as_array().unwrap().len(), 1);
        let row = &out["rows"][0];
        assert_eq!((&row["package"], &row["cause"], &row["line"]), (&json!("demo-agenda"), &json!({"key":"busy","certain":true}), &json!("exit code: 1618")));
        assert!(string_date(&row["date"]) && !out.to_string().contains("PRIVE"));
        assert_eq!(out["failed"], json!([identity::key(B)]));
        let (out, seen) = ask(json!({"op":"fleetCauses","uuids":[A, B]}), |_| (401, Value::Null));
        assert!(out.unwrap_err() == EXPIRED && seen.len() == 1);
    }
    fn string_date(v: &Value) -> bool {
        v.as_str().is_some_and(|s| s.starts_with("2026-12-30"))
    }
}
