//! Quatre demandes que le serveur WAPT traite pour une seule fiche : réveil, recherche Windows Update,
//! retrait d’une fiche disparue et annulation d’une tâche de l’agent. Une demande part une fois, sans reprise. La réponse du serveur ne
//! prouve que la transmission : l’état final se relit à part.
//!
//! Routes lues dans WAPT 2.6.1 et 2.7.0 : `trigger_wakeonlan`, `trigger_waptwua_scan`, `hosts_delete`.
//! L’annulation suit WAPT 2.7.0 des deux côtés : le serveur relaie `trigger_host_action` signé, l’agent
//! exécute `trigger_cancel_tasks` et compare ses numéros à la liste `id`. La route `trigger_cancel_task`
//! existe sur le serveur, mais cet agent ne l’écoute pas.
//! `admin/fiche.rs` les relie à la session.
use crate::deploy::valid_uuid;
use crate::queries::{identity, moment};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;
const NOTHING: &str = "Rien n’a été envoyé.";
/// En dessous, un poste éteint pour congés passerait pour disparu.
const LOST: i64 = 90;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Gesture {
    Wake,
    Scan,
    Remove,
    Cancel,
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Order {
    pub gesture: Gesture,
    pub uuid: String,
    pub name: String,
    pub preview: Value,
}
/// Ce que la réponse permet d’affirmer. `Unsure` interdit toute nouvelle demande sans relecture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Outcome {
    Sent,
    Refused,
    Unsure,
}

impl Gesture {
    pub(crate) fn read(op: &str) -> Option<Self> {
        match op {
            "wake" => Some(Self::Wake),
            "wuaScan" => Some(Self::Scan),
            "removeHost" => Some(Self::Remove),
            "cancelTask" => Some(Self::Cancel),
            _ => None,
        }
    }
    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Wake => "/api/v3/trigger_wakeonlan",
            Self::Scan => "/api/v3/trigger_waptwua_scan",
            Self::Remove => "/api/v3/hosts_delete",
            Self::Cancel => "/api/v3/trigger_host_action",
        }
    }
    fn body(self, uuid: &str) -> Value {
        match self {
            // Son corps nomme une tâche et porte une signature : voir `cancel` et `signed`.
            Self::Cancel => Value::Null,
            Self::Wake => json!({"uuids":[uuid]}),
            Self::Scan => json!({"uuid":[uuid]}),
            // Le paquet propre au poste reste au dépôt : il peut servir à une machine de remplacement.
            Self::Remove => json!({"uuids":[uuid],"delete_inventory":true,"delete_packages":false}),
        }
    }
}
/// La seule action d’agent que la console signe elle-même : une tâche, par son numéro.
/// `notify_server` fait dire au serveur s’il a transmis la demande.
pub(crate) fn cancel(uuid: &str, id: u64) -> Value {
    json!({"uuid":uuid,"action":"trigger_cancel_tasks","id":[id],"notify_server":true})
}
/// Champs ajoutés par la signature du client WAPT.
pub(crate) const SIGNED: [&str; 5] = ["signed_attributes", "signer", "signature_date", "signer_certificate", "signature"];
fn signed(body: &Value) -> bool {
    let one = body["id"].as_array().filter(|l| l.len() == 1).and_then(|l| l[0].as_u64());
    let (Some(uuid), Some(id), Some(all)) = (body["uuid"].as_str(), one, body.as_object()) else { return false };
    let plain = cancel(uuid, id);
    valid_uuid(uuid)
        && all.len() == 4 + SIGNED.len()
        && ["uuid", "action", "id", "notify_server"].iter().all(|k| body[k] == plain[k])
        && SIGNED.iter().all(|k| all.get(*k).is_some_and(|v| v.is_array() || v.as_str().is_some_and(|s| !s.is_empty())))
}
/// Dernier contrôle avant le réseau : une route connue, un corps exact, une seule fiche.
pub(crate) fn permitted(path: &str, body: &Value) -> bool {
    if path == Gesture::Cancel.path() {
        return signed(body);
    }
    [Gesture::Wake, Gesture::Scan, Gesture::Remove].into_iter().any(|g| {
        let list = body["uuids"].as_array().or_else(|| body["uuid"].as_array());
        g.path() == path
            && list.is_some_and(|l| l.len() == 1)
            && list.and_then(|l| l[0].as_str()).is_some_and(|u| valid_uuid(u) && *body == g.body(u))
    })
}

fn text<'a>(host: &'a Value, key: &str) -> &'a str {
    host[key].as_str().unwrap_or("").trim()
}
fn macs(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |raw: &str| {
        for m in raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
            let m = m.trim().to_ascii_lowercase().replace('-', ":");
            let good = m.len() == 17 && m.split(':').count() == 6 && m.split(':').all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()));
            if good && m != "00:00:00:00:00:00" && m != "ff:ff:ff:ff:ff:ff" && !out.contains(&m) {
                out.push(m)
            }
        }
    };
    match v {
        Value::String(s) => add(s),
        Value::Array(l) => l.iter().filter_map(Value::as_str).for_each(&mut add),
        _ => (),
    }
    out
}
/// Adresses de réveil connues du serveur : `{diffusion: [mac, …]}`.
fn addresses(broadcast: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for m in broadcast.as_object().into_iter().flat_map(|o| o.values()).flat_map(macs) {
        if !out.contains(&m) {
            out.push(m)
        }
    }
    out
}
fn same(row: &Value, uuid: &str) -> bool {
    identity::key(text(row, "uuid")) == identity::key(uuid)
}
fn target<'a>(hosts: &'a [Value], uuid: &str) -> Res<&'a Value> {
    if !valid_uuid(uuid) {
        return Err(format!("Identifiant de poste absent ou invalide. {NOTHING}"));
    }
    let mut found = hosts.iter().filter(|h| same(h, uuid));
    match (found.next(), found.next()) {
        (Some(h), None) if text(h, "uuidIssue").is_empty() => Ok(h),
        (None, _) => Err(format!("Ce poste n’est plus dans le relevé. Actualisez le parc. {NOTHING}")),
        _ => Err(format!("Cet identifiant désigne plusieurs fiches. Vérifiez-les dans Postes. {NOTHING}")),
    }
}
fn days(host: &Value, now: i64) -> Option<i64> {
    // Un jour d’avance au plus : au-delà, la date ne prouve rien.
    moment(text(host, "contact")).filter(|t| *t <= now + 86_400).map(|t| ((now - t) / 86_400).max(0))
}

/// Où se trouve une tâche dans une file relue. L’agent renumérote ses tâches quand il redémarre :
/// le numéro, l’heure de création et le type doivent être les mêmes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    Waiting,
    Cancelled,
    Over,
    Gone,
}
pub(crate) fn place(queue: &Value, task: &Value) -> Place {
    let same = |t: &Value| task["id"].is_u64() && ["id", "created", "kind"].iter().all(|k| t[k] == task[k]);
    let within = |k: &str| queue[k].as_array().is_some_and(|l| l.iter().any(same));
    if within("cancelled") {
        Place::Cancelled
    } else if same(&queue["running"]) || within("pending") {
        Place::Waiting
    } else if within("done") || within("errors") {
        Place::Over
    } else {
        Place::Gone
    }
}

/// `known` : réponse de `hosts_mac_broadcast` pour un réveil, tâche relue pour une annulation.
/// `now` : secondes depuis 1970.
pub(crate) fn prepare(gesture: Gesture, uuid: &str, hosts: &[Value], known: &Value, now: i64) -> Res<Order> {
    let host = target(hosts, uuid)?;
    let (id, name, fqdn) = (text(host, "uuid"), text(host, "name"), text(host, "fqdn"));
    let shown = if name.is_empty() { fqdn } else { name };
    if shown.is_empty() {
        return Err(format!("Ce poste n’a pas de nom dans WAPT. {NOTHING}"));
    }
    let mut preview = json!({"uuid":id,"name":shown,"fqdn":fqdn,"contact":days(host, now)});
    match gesture {
        Gesture::Wake => {
            let list = addresses(known);
            if list.is_empty() {
                return Err(format!("Le serveur ne connaît aucune adresse de réveil pour {shown}. {NOTHING}"));
            }
            // Une station d’accueil prête la même adresse à plusieurs postes : le réveil viserait un autre.
            for other in hosts.iter().filter(|h| !same(h, id)) {
                if macs(&other["mac_addresses"]).iter().any(|m| list.contains(m)) {
                    let whose = ["name", "fqdn", "uuid"].map(|k| text(other, k)).into_iter().find(|t| !t.is_empty()).unwrap_or("une fiche sans nom");
                    return Err(format!("Cette adresse de réveil est aussi celle de {whose}. {NOTHING}"));
                }
            }
            preview["macs"] = json!(list);
        }
        Gesture::Cancel => {
            if !known["id"].is_u64() || text(known, "created").is_empty() {
                return Err(format!("Cette tâche n’a pas de numéro et de date sûrs. {NOTHING}"));
            }
            preview["task"] = known.clone();
        }
        Gesture::Scan => {
            if host["reachable"].as_bool() == Some(false) || matches!(text(host, "reachable").to_lowercase().as_str(), "false" | "disconnected" | "offline" | "unreachable") {
                return Err(format!("{shown} est hors ligne. L’agent ne recevrait pas la demande. {NOTHING}"));
            }
        }
        Gesture::Remove => match days(host, now) {
            Some(n) if n >= LOST => (),
            Some(n) => {
                let last = match n {
                    0 => "moins d’un jour".into(),
                    1 => "1 jour".into(),
                    n => format!("{n} jours"),
                };
                return Err(format!("{shown} a contacté WAPT il y a {last}. Une fiche se retire après {LOST} jours sans contact. {NOTHING}"));
            }
            None => return Err(format!("Dernier contact inconnu pour {shown}. Une fiche ne se retire que sur une date sûre. {NOTHING}")),
        },
    }
    Ok(Order { gesture, uuid: id.into(), name: shown.into(), preview })
}
impl Order {
    pub(crate) fn body(&self) -> Value {
        self.gesture.body(&self.uuid)
    }
    /// Question et libellé de la confirmation. Ils nomment la fiche telle que WAPT la connaît.
    pub(crate) fn question(&self) -> (String, &'static str) {
        let (name, p) = (&self.name, &self.preview);
        let dns = match text(p, "fqdn") {
            "" => "Nom DNS inconnu.".to_owned(),
            fqdn => format!("Nom DNS : {fqdn}."),
        };
        match self.gesture {
            Gesture::Cancel => {
                let t = &p["task"];
                let package = match text(t, "package") {
                    "" => "Paquet non communiqué par l’agent.".to_owned(),
                    name => format!("Paquet : {name}."),
                };
                (format!("Annuler la tâche n° {} de {name} ? Type : {}. {package} {dns}", t["id"], text(t, "kind")), "Annuler la tâche")
            }
            Gesture::Wake => {
                let list: Vec<_> = p["macs"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let label = if list.len() > 1 { "Adresses" } else { "Adresse" };
                (format!("Réveiller {name} ? {dns} {label} de réveil : {}.", list.join(", ")), "Envoyer le réveil")
            }
            Gesture::Scan => (format!("Demander à {name} de chercher les correctifs Windows ? {dns}"), "Demander la recherche"),
            Gesture::Remove => (
                format!("Retirer la fiche de {name} du serveur WAPT ? {dns} Identifiant : {}. Dernier contact il y a {} jours.", self.uuid, p["contact"]),
                "Retirer la fiche",
            ),
        }
    }
    /// `answer` : corps JSON complet du serveur. Une forme inattendue reste incertaine.
    pub(crate) fn outcome(&self, answer: &Value) -> (Outcome, String) {
        let (name, ok) = (&self.name, answer["success"].as_bool());
        let unsure = |what: &str| (Outcome::Unsure, format!("{what} Relisez le poste avant toute nouvelle demande."));
        match self.gesture {
            // Le serveur rend une liste vide dans tous les cas. Seul son message dit s’il a transmis.
            Gesture::Cancel => match (ok, text(answer, "msg")) {
                (Some(true), "Actions launched: 1") => (Outcome::Sent, format!("Annulation transmise à l’agent de {name}.")),
                (Some(false), msg) if !msg.to_lowercase().contains("errors:") => (Outcome::Refused, format!("Le serveur a refusé l’annulation pour {name}. Vérifiez vos droits et votre certificat.")),
                _ => unsure(&format!("Le serveur ne confirme pas la transmission à {name}. Le poste n’est peut-être plus relié.")),
            },
            Gesture::Wake => match (ok, answer["result"].as_array()) {
                (Some(true), Some(l)) if !l.is_empty() => (Outcome::Sent, format!("Réveil de {name} demandé une fois. Le serveur ne dit pas si le poste a démarré.")),
                (Some(true), Some(_)) => (Outcome::Refused, format!("Le serveur n’a trouvé aucune adresse à réveiller pour {name}.")),
                (Some(false), _) => (Outcome::Refused, format!("Le serveur a refusé le réveil de {name}.")),
                _ => unsure("Réponse du serveur non reconnue."),
            },
            Gesture::Scan => {
                let row = |k: &str| answer["result"][k].as_array().and_then(|l| l.iter().find(|r| same(r, &self.uuid)));
                match ok {
                    // Le serveur range ici toute réponse de l’agent, même quand l’agent refuse.
                    Some(true) if row("errors").is_none() && row("success").is_some_and(|r| r["result"]["success"] != false) => (Outcome::Sent, format!("Recherche Windows Update demandée à {name}. Relisez les correctifs dans quelques minutes.")),
                    // WAPT 2.7 répond par la même erreur à un agent déconnecté et à un délai dépassé.
                    _ => unsure(&format!("{name} n’a pas confirmé la demande.")),
                }
            }
            Gesture::Remove => match ok {
                Some(true) => (Outcome::Sent, format!("Retrait de {name} accepté. La fiche est relue.")),
                Some(false) => (Outcome::Refused, format!("Le serveur a refusé le retrait de {name}. Vérifiez votre droit de retirer un poste.")),
                None => unsure("Réponse du serveur non reconnue."),
            },
        }
    }
    /// Après un retrait : `rows` est la relecture de cette seule fiche. Une autre fiche ne prouve rien.
    pub(crate) fn gone(&self, rows: &[Value]) -> (bool, String) {
        if rows.iter().any(|h| same(h, &self.uuid)) {
            (false, format!("La fiche de {} est toujours sur le serveur. Votre compte n’a peut-être pas le droit de la retirer.", self.name))
        } else if rows.is_empty() {
            (true, format!("Fiche de {} retirée, relecture faite. Le poste peut réapparaître s’il s’enregistre de nouveau.", self.name))
        } else {
            (false, format!("La relecture a rendu une autre fiche que celle de {}. Vérifiez dans Postes.", self.name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
    const B: &str = "4C4C4544-0042-3010-8051-B4C04F4A3133";
    const NOW: i64 = 1_798_704_000;
    fn host(uuid: &str, name: &str, over: Value) -> Value {
        let mut h = json!({"uuid":uuid,"name":name,"fqdn":format!("{name}.wxdemo.local"),"reachable":true,"contact":"2026-01-01T08:00:00","mac_addresses":["02:00:00:00:00:01"]});
        h.as_object_mut().unwrap().extend(over.as_object().unwrap().clone());
        h
    }
    fn fleet() -> Vec<Value> {
        vec![host(A, "PC-A", json!({})), host(B, "PC-B", json!({"mac_addresses":"02-00-00-00-00-02"}))]
    }
    fn known(mac: &str) -> Value {
        json!({"192.0.2.255":[mac, mac.to_uppercase()],"255.255.255.255":["00:00:00:00:00:00", "x"]})
    }
    fn ask(g: Gesture, uuid: &str, hosts: &[Value]) -> Res<Order> {
        prepare(g, uuid, hosts, &known("02:00:00:00:00:01"), NOW)
    }
    const ALL: [Gesture; 3] = [Gesture::Wake, Gesture::Scan, Gesture::Remove];

    #[test]
    fn chaque_demande_vise_une_seule_fiche_sure() {
        for g in ALL {
            let order = ask(g, &A.to_lowercase(), &fleet()).unwrap();
            assert_eq!((order.uuid.as_str(), order.name.as_str()), (A, "PC-A"));
            assert!(permitted(g.path(), &order.body()), "{g:?}");
            for (uuid, hosts) in [("", fleet()), ("x", fleet()), ("4C4C4544-0042-3010-8051-B4C04F4A3139", fleet()), (A, vec![host(A, "PC-A", json!({})), host(A, "PC-C", json!({}))]), (A, vec![host(A, "PC-A", json!({"uuidIssue":"shared"}))]), (A, vec![host(A, "", json!({"fqdn":""}))])] {
                assert!(ask(g, uuid, &hosts).unwrap_err().ends_with(NOTHING), "{g:?} {uuid}");
            }
        }
        assert_eq!(["wake", "wuaScan", "removeHost", "trigger_upgrade", ""].map(Gesture::read), [Some(ALL[0]), Some(ALL[1]), Some(ALL[2]), None, None]);
    }
    #[test]
    fn le_reveil_refuse_une_adresse_absente_ou_partagee() {
        let order = ask(Gesture::Wake, A, &fleet()).unwrap();
        assert_eq!(order.preview["macs"], json!(["02:00:00:00:00:01"]));
        for none in [json!({}), json!(null), json!([]), json!({"192.0.2.255":["00:00:00:00:00:00"]})] {
            assert!(prepare(Gesture::Wake, A, &fleet(), &none, NOW).unwrap_err().contains("aucune adresse"));
        }
        let e = prepare(Gesture::Wake, A, &fleet(), &known("02:00:00:00:00:02"), NOW).unwrap_err();
        assert!(e.contains("aussi celle de PC-B"), "{e}");
        for (over, whose) in [(json!({"name":""}), "celle de PC-B.wxdemo.local. "), (json!({"name":"","fqdn":""}), B)] {
            assert!(ask(Gesture::Wake, A, &[host(A, "PC-A", json!({})), host(B, "PC-B", over)]).unwrap_err().contains(whose), "{whose}");
        }
    }
    #[test]
    fn une_fiche_ne_se_retire_que_sans_contact_depuis_longtemps() {
        assert!(ask(Gesture::Remove, A, &fleet()).unwrap().preview["contact"].as_i64().unwrap() > 300);
        for (contact, why) in [("2026-12-30T08:00:00", "jour"), ("2026-10-15T08:00:00", "jours. "), ("", "inconnu"), ("jamais", "inconnu"), ("2030-01-01T08:00:00", "inconnu")] {
            let e = ask(Gesture::Remove, A, &[host(A, "PC-A", json!({"contact":contact}))]).unwrap_err();
            assert!(e.contains(why) && !e.contains("(s)"), "{contact} {e}");
        }
        let order = ask(Gesture::Remove, A, &fleet()).unwrap();
        assert!(!order.gone(&fleet()).0 && !order.gone(&fleet()[1..]).0 && order.gone(&[]).0);
    }
    #[test]
    fn la_question_nomme_la_fiche_et_ce_qui_part() {
        let read = |g: Gesture| ask(g, A, &fleet()).unwrap().question().0;
        assert_eq!(read(Gesture::Wake), "Réveiller PC-A ? Nom DNS : PC-A.wxdemo.local. Adresse de réveil : 02:00:00:00:00:01.");
        let two = json!({"192.0.2.255":["02:00:00:00:00:01", "02:00:00:00:00:03"]});
        assert!(prepare(Gesture::Wake, A, &fleet(), &two, NOW).unwrap().question().0.ends_with("Adresses de réveil : 02:00:00:00:00:01, 02:00:00:00:00:03."));
        assert!(read(Gesture::Scan).starts_with("Demander à PC-A de chercher"));
        let remove = read(Gesture::Remove);
        assert!(remove.contains(A) && remove.contains("il y a 364 jours"), "{remove}");
        let nameless = ask(Gesture::Scan, A, &[host(A, "PC-A", json!({"fqdn":""}))]).unwrap();
        assert!(nameless.question().0.ends_with("Nom DNS inconnu."));
    }
    #[test]
    fn une_recherche_ne_part_pas_vers_un_poste_eteint() {
        for off in [json!(false), json!("DISCONNECTED")] {
            assert!(ask(Gesture::Scan, A, &[host(A, "PC-A", json!({"reachable":off}))]).unwrap_err().contains("hors ligne"));
        }
    }
    #[test]
    fn la_reponse_ne_promet_que_ce_qu_elle_prouve() {
        let read = |g: Gesture, v: Value| ask(g, A, &fleet()).unwrap().outcome(&v).0;
        use Outcome::*;
        for (v, want) in [
            (json!({"success":true,"result":["02:00:00:00:00:01"]}), Sent), (json!({"success":true,"result":[]}), Refused), (json!({"success":false}), Refused), (json!({"success":true}), Unsure), (json!({}), Unsure), (json!("ok"), Unsure),
        ] {
            assert_eq!(read(Gesture::Wake, v.clone()), want, "{v}");
        }
        for (v, want) in [
            (json!({"success":true,"result":{"success":[{"uuid":A.to_lowercase()}],"errors":[]}}), Sent),
            (json!({"success":true,"result":{"success":[{"uuid":A,"result":{"success":true}}],"errors":[]}}), Sent),
            (json!({"success":true,"result":{"success":[{"uuid":A,"result":{"success":false,"msg":"refus"}}],"errors":[]}}), Unsure),
            (json!({"success":true,"result":{"success":[{"uuid":B}],"errors":[]}}), Unsure),
            (json!({"success":true,"result":{"success":[{"uuid":A}],"errors":[{"uuid":A}]}}), Unsure),
            (json!({"success":false,"msg":"'computer_fqdn'"}), Unsure), (json!({}), Unsure),
        ] {
            assert_eq!(read(Gesture::Scan, v.clone()), want, "{v}");
        }
        for (v, want) in [(json!({"success":true}), Sent), (json!({"success":false}), Refused), (json!([]), Unsure)] {
            assert_eq!(read(Gesture::Remove, v.clone()), want, "{v}");
        }
    }
    #[test]
    fn le_reseau_refuse_tout_autre_corps() {
        let good = Gesture::Remove.body(A);
        assert!(permitted("/api/v3/hosts_delete", &good));
        let mut packages = good.clone();
        packages["delete_packages"] = json!(true);
        for (path, body) in [
            ("/api/v3/hosts_delete", json!({"uuids":[A, B],"delete_inventory":true,"delete_packages":false})), ("/api/v3/hosts_delete", json!({"uuids":[],"delete_inventory":true,"delete_packages":false})),
            ("/api/v3/hosts_delete", json!({"filter":"x"})), ("/api/v3/hosts_delete", packages), ("/api/v3/hosts_delete", json!({"uuids":["*"],"delete_inventory":true,"delete_packages":false})),
            ("/api/v3/hosts_delete?x=1", good.clone()), ("/api/v3/trigger_wakeonlan", good.clone()), ("/api/v3/trigger_host_action", Gesture::Wake.body(A)), ("/api/v3/trigger_wakeonlan", json!({"uuids":[A],"port":9})), ("/api/v3/trigger_wakeonlan", Value::Null),
        ] {
            assert!(!permitted(path, &body), "{path} {body}");
        }
    }
    #[test]
    fn une_annulation_ne_part_que_signee_et_pour_une_seule_tache() {
        let path = Gesture::Cancel.path();
        let mut good = cancel(A, 7);
        assert_eq!(good, json!({"uuid":A,"action":"trigger_cancel_tasks","id":[7],"notify_server":true}));
        assert!(!permitted(path, &good), "sans signature");
        for key in SIGNED {
            good[key] = json!(if key == "signed_attributes" { json!(["uuid"]) } else { json!("x") });
        }
        assert!(permitted(path, &good) && !permitted("/api/v3/trigger_cancel_task", &good));
        for (key, value) in [
            ("action", json!("trigger_cancel_all_tasks")), ("action", json!("trigger_host_reboot")), ("id", json!([7, 8])), ("id", json!([])),
            ("id", json!(["7"])), ("id", json!(7)), ("uuid", json!("*")), ("uuid", json!([A])), ("notify_server", json!(false)),
            ("signature", json!("")), ("signer", Value::Null), ("packages", json!(["demo"])),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(!permitted(path, &bad), "{key}");
        }
    }
    #[test]
    fn une_tache_se_reconnait_par_numero_date_et_type() {
        let task = json!({"id":7,"kind":"Installation","created":"2026-01-02T03:04:05"});
        let queue = |list: &str, t: &Value| {
            let mut q = json!({"running":null,"pending":[],"done":[],"errors":[],"cancelled":[]});
            q[list] = if list == "running" { t.clone() } else { json!([t]) };
            q
        };
        for (list, expected) in [("running", Place::Waiting), ("pending", Place::Waiting), ("cancelled", Place::Cancelled), ("done", Place::Over), ("errors", Place::Over)] {
            assert_eq!(place(&queue(list, &task), &task), expected, "{list}");
            // Un agent redémarré réemploie ses numéros.
            for (key, value) in [("id", json!(8)), ("kind", json!("Audit")), ("created", json!("2026-01-02T03:04:06"))] {
                let mut other = task.clone();
                other[key] = value;
                assert_eq!(place(&queue(list, &other), &task), Place::Gone, "{list} {key}");
            }
        }
        assert_eq!(place(&json!({"running":null}), &json!({})), Place::Gone);
    }
    #[test]
    fn la_reponse_du_serveur_ne_dit_que_la_transmission() {
        let task = json!({"id":7,"kind":"Installation","package":null,"created":"2026-01-02T03:04:05"});
        let order = prepare(Gesture::Cancel, A, &[host(A, "PC-A", json!({}))], &task, NOW).unwrap();
        let (question, label) = order.question();
        assert!(question.contains("n° 7 de PC-A") && question.contains("Type : Installation") && question.contains("Paquet non communiqué"), "{question}");
        assert_eq!(label, "Annuler la tâche");
        let answer = |ok: Value, msg: &str| order.outcome(&json!({"success":ok,"msg":msg,"result":[]})).0;
        assert_eq!(answer(json!(true), "Actions launched: 1 "), Outcome::Sent);
        assert_eq!(answer(json!(false), "Action is not signed, not relayed"), Outcome::Refused);
        for (ok, msg) in [(json!(true), ""), (json!(true), "Skipped: 1"), (json!(true), "Actions launched: 2"), (json!(false), "Server errors: 1"), (Value::Null, "Actions launched: 1")] {
            assert_eq!(answer(ok.clone(), msg), Outcome::Unsure, "{ok} {msg}");
        }
        assert!(prepare(Gesture::Cancel, A, &[host(A, "PC-A", json!({}))], &Value::Null, NOW).is_err());
    }
}
