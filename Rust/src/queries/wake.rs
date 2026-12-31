//! Réveil par le réseau, vu du serveur WAPT : adresses de diffusion qu’il utiliserait pour ce poste
//! et relais connectés. Deux lectures séparées : un refus de l’une n’efface pas l’autre, et une
//! liste vide reste distincte d’un refus. Routes lues dans WAPT 2.6.1 et 2.7.0.
use super::*;

const WAKE: &str = "/api/v3/hosts_mac_broadcast";
const RELAYS: &str = "/api/v3/connected_wol_relays";
const MANY: usize = 64;

/// `{diffusion: [mac, …]}`, borné. Une adresse ou une MAC d’une autre forme est ignorée.
fn broadcast(v: &Value) -> Option<Value> {
    let mut out = json!({});
    for (at, list) in v.as_object()?.iter().take(MANY) {
        let macs: Vec<&str> = list
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(Value::as_str)
            .filter(|m| m.len() == 17 && m.bytes().all(|b| b.is_ascii_hexdigit() || b":-".contains(&b)))
            .take(MANY)
            .collect();
        if at.parse::<std::net::Ipv4Addr>().is_ok() && !macs.is_empty() {
            out[at] = json!(macs);
        }
    }
    Some(out)
}
impl Queries {
    fn relay(&self, row: &Value) -> Option<Value> {
        let uid = text(&row["uuid"]);
        let known = self.by_id.get(&identity::key(&uid)).cloned().flatten();
        let name = known.unwrap_or_else(|| short(&pick(row, &["host_info.computer_name", "host_info.computer_fqdn"])).to_owned());
        if name.is_empty() || name.len() > 255 || name.chars().any(char::is_control) {
            // Un relais sans nom lisible compte encore : la liste vide voudrait dire « aucun relais ».
            return (!uid.is_empty()).then(|| json!("un relais sans nom"));
        }
        Some(json!(name))
    }
    pub(super) fn wake(&self, reader: &mut Reader<'_>, uid: &str) -> Data {
        let mut out = json!({"uuid":uid});
        let addresses = reader.request(&format!("{WAKE}?uuids={}", encoded(uid)));
        let relays = reader.request(RELAYS);
        for (key, answer) in [
            ("broadcast", addresses.map(|v| broadcast(&v))),
            ("relays", relays.map(|v| Some(json!(v.as_array()?.iter().filter_map(|r| self.relay(r)).take(MANY).collect::<Vec<_>>())))),
        ] {
            match answer {
                // La session est perdue pour tout le monde.
                Err(e) if e == EXPIRED => return Err(e),
                Err(e) => out[format!("{key}Error")] = json!(e),
                Ok(None) => out[format!("{key}Error")] = json!(INVALID),
                Ok(Some(v)) => out[key] = v,
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
    const B: &str = "4C4C4544-0042-3010-8051-B4C04F4A3133";
    fn read(uid: &str, answer: impl Fn(&str) -> (u16, Value)) -> (Data, Vec<String>, bool) {
        let mut q = Queries::default();
        for (uuid, name) in [(A, "PC-A"), (B, "PC-B")] {
            q.by_id.insert(identity::key(uuid), Some(name.into()));
        }
        let mut seen = vec![];
        let out = q.run(&json!({"op":"wakeInfo","uuid":uid}), |path| {
            seen.push(path.to_owned());
            let (code, body) = answer(path);
            Ok(json!({"http_status":code,"content":body}))
        });
        (out, seen, q.expired())
    }
    fn good(path: &str) -> (u16, Value) {
        let list = if path.starts_with(WAKE) {
            json!({"192.0.2.255":["02:00:00:00:00:01", "x", 4],"ailleurs":["02:00:00:00:00:02"],"198.51.100.255":[]})
        } else {
            json!([{"uuid":B,"host_info":{"computer_name":"AUTRE-NOM"}}, {"uuid":"inconnu","host_info":{"computer_fqdn":"PC-Z.wxdemo.local"}}, {"uuid":"","host_info":{}}, {"uuid":"autre","host_info":null}])
        };
        (200, json!({"success":true,"result":list}))
    }

    #[test]
    fn les_adresses_et_les_relais_se_lisent_chacun_pour_soi() {
        let (out, seen, _) = read(A, good);
        let out = out.unwrap();
        assert_eq!(seen, [format!("{WAKE}?uuids={A}"), RELAYS.to_owned()]);
        assert_eq!(out["broadcast"], json!({"192.0.2.255":["02:00:00:00:00:01"]}));
        assert_eq!(out["relays"], json!(["PC-B", "PC-Z", "un relais sans nom"]));
        assert!(out.get("broadcastError").is_none() && out.get("relaysError").is_none());
        // Un compte sans droit sur les relais lit encore les adresses. Vide et refusé restent deux réponses.
        for code in [403, 404] {
            let (out, ..) = read(A, |path| if path == RELAYS { (code, Value::Null) } else { (200, json!({"success":true,"result":{}})) });
            let out = out.unwrap();
            assert_eq!(out["broadcast"], json!({}));
            assert!(out.get("relays").is_none() && text(&out["relaysError"]).contains(&code.to_string()));
        }
        // Une forme inattendue n’est pas une liste vide.
        let (out, ..) = read(A, |_| (200, json!({"success":true,"result":"rien"})));
        assert!(out.as_ref().unwrap().get("broadcast").is_none() && out.unwrap()["relaysError"].is_string());
    }
    #[test]
    fn un_poste_inconnu_ou_une_session_perdue_arrete_tout() {
        for uid in ["", "x", "4C4C4544-0042-3010-8051-B4C04F4A3139"] {
            let (out, seen, _) = read(uid, good);
            assert!(out.is_err() && seen.is_empty(), "{uid}");
        }
        let (out, _, expired) = read(A, |_| (401, Value::Null));
        assert!(out.unwrap_err() == EXPIRED && expired);
    }
}
