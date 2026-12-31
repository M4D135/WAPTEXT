//! Un point agrégé par chargement et une seule projection du parc précédent.
//! Aucune écriture sur disque. Le propriétaire est déjà contrôlé par Inventory.
use crate::string;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: usize = 96;
const LABELS: [&str; 9] = [
    "Nom",
    "État WAPT",
    "Agent WAPT",
    "Joignabilité",
    "Audit",
    "Système",
    "Site AD",
    "Unité d’organisation",
    "Modèle",
];

#[derive(Default)]
pub(crate) struct Stats {
    history: VecDeque<Value>,
    previous: Snapshot,
}

#[derive(Default)]
struct Snapshot {
    // Une entrée ambiguë reste présente pour ne simuler ni apparition ni disparition.
    rows: BTreeMap<String, Option<Host>>,
    unidentified: HashSet<String>,
    // Ce qui empêche de prouver une apparition ou une sortie. La page a une phrase par cause.
    gap: Option<&'static str>,
}

struct Host {
    id: String,
    // Site métier, comme dans la page. Il dit encore où était un poste sorti du relevé.
    site: String,
    fields: [String; LABELS.len()],
}

pub(crate) fn field(v: &Value) -> &str {
    let s = string(v);
    if s.len() > 1024 || s.chars().any(char::is_control) || matches!(s, "-" | "–" | "—" | "?" | "N/A") {
        ""
    } else {
        s
    }
}

// Mêmes catégories que dashboard.js. Un état non renseigné n'est jamais hors ligne.
pub(crate) fn reach(v: &Value) -> &'static str {
    match v {
        Value::Bool(true) => "Joignable",
        Value::Bool(false) => "Hors ligne",
        Value::Number(n) if n.as_u64() == Some(1) => "Joignable",
        Value::Number(n) if n.as_u64() == Some(0) => "Hors ligne",
        _ => match field(v).to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "ok" | "reachable" | "connected" | "online" | "oui"
            | "joignable" | "en ligne" => "Joignable",
            "false" | "0" | "no" | "ko" | "disconnected" | "unreachable" | "offline" | "non"
            | "injoignable" | "hors ligne" => "Hors ligne",
            _ => "",
        },
    }
}

/// Mot affiché pour un poste en retard. Les filtres le comparent, ils ne le recopient pas.
pub(crate) const UPGRADE: &str = "À mettre à jour";

/// Les mots de `formats.js`. Un code nouveau reste lisible derrière « Inconnu ».
pub(crate) fn state(v: &Value, audit: bool) -> String {
    let normalized = field(v)
        .to_lowercase()
        .replace(['è', 'ê', 'é', 'ë'], "e")
        .replace(['à', 'â', 'ä'], "a")
        .replace(['\u{301}', '\u{300}'], "");
    let text = normalized
        .split([' ', '_'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    match text.as_str() {
        "" | "unknown" | "inconnu" => String::new(),
        "ok" => "OK".into(),
        "warning" => "Avertissement".into(),
        "error" | "errors" | "failed" | "failure" | "erreur" | "echec" | "ko" | "critical" => {
            "Erreur".into()
        }
        "install-error" | "upgrade-error" if !audit => "Erreur".into(),
        "to-upgrade" | "upgrade-needed" | "to-update" | "updates-needed" | "upgrade"
        | "a-mettre-a-jour"
            if !audit =>
        {
            UPGRADE.into()
        }
        "up-to-date" if !audit => "OK".into(),
        "running" if !audit => "En cours".into(),
        "pending" if !audit => "En attente".into(),
        _ => format!("Inconnu ({})", text.to_uppercase()),
    }
}

impl Snapshot {
    fn read(data: &Value, hosts: &[Value]) -> (Self, Value) {
        let mut sample = Self::default();
        let warning = string(&data["warning"]);
        // Le lecteur WAPT signale une réponse tronquée, y compris si le serveur
        // plafonne silencieusement les lignes. Les UUID communs restent comparables.
        let partial = warning.contains("Réponse partielle")
            || warning.contains("lignes renvoyées.")
            || warning.contains("Périmètre réduit");
        if hosts.is_empty() || partial {
            sample.gap = Some("partial");
        }
        let (mut online, mut offline, mut error, mut upgrade, mut audit) = (0, 0, 0, 0, 0);
        for h in hosts {
            let status = state(&h["status"], false);
            let check = state(&h["audit"], true);
            let net = reach(&h["reachable"]);
            online += usize::from(net == "Joignable");
            offline += usize::from(net == "Hors ligne");
            error += usize::from(status == "Erreur");
            upgrade += usize::from(status == UPGRADE);
            audit += usize::from(check == "Erreur");

            let mut name = field(&h["name"]);
            if name.is_empty() {
                name = field(&h["fqdn"]).split('.').next().unwrap_or("");
            }
            let id = field(&h["uuid"]);
            let key = crate::queries::identity::key(id);
            if h["uuidIssue"].is_string() || crate::queries::identity::issue(id).is_some() {
                if !key.is_empty() {
                    sample.rows.insert(key, None);
                }
                if name.is_empty() {
                    sample.gap.get_or_insert("nameless");
                }
                sample.unidentified.insert(name.to_lowercase());
                continue;
            }
            let site = if h["businessSite"].is_null() { "site" } else { "businessSite" };
            sample
                .rows
                .entry(key)
                .and_modify(|previous| *previous = None)
                .or_insert_with(|| {
                    Some(Host {
                        id: id.into(),
                        site: field(&h[site]).into(),
                        fields: [
                            name.into(),
                            status,
                            field(&h["version"]).into(),
                            net.into(),
                            check,
                            field(&h["os"]).into(),
                            field(&h["site"]).into(),
                            field(&h["ou"]).into(),
                            field(&h["model"]).into(),
                        ],
                    })
                });
        }
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let mut point = json!({"time":time,"total":hosts.len(),"audit":audit});
        // Un champ absent de tout le relevé est inconnu, pas nul, comme dans dashboard.js.
        // Le point se passe alors de cette mesure, et la page dit qu’elle manque.
        let known = |seen: fn(&Value) -> bool| hosts.is_empty() || hosts.iter().any(seen);
        if known(|h| !reach(&h["reachable"]).is_empty()) {
            point["online"] = json!(online);
            point["offline"] = json!(offline);
        }
        if known(|h| !field(&h["status"]).is_empty()) {
            point["error"] = json!(error);
            point["upgrade"] = json!(upgrade);
        }
        // Une baisse de la courbe peut venir de la lecture, pas du parc.
        if partial {
            point["partial"] = json!(true);
        }
        (sample, point)
    }
    fn absent(&self, key: &str, name: &str) -> bool {
        self.gap.is_none()
            && !self.rows.contains_key(key)
            && !self.unidentified.contains(&name.to_lowercase())
    }
    fn changes(&self, before: &Self) -> Vec<Value> {
        let mut out = vec![];
        for (key, current) in &self.rows {
            let Some(current) = current else { continue };
            let name = &current.fields[0];
            if let Some(Some(old)) = before.rows.get(key) {
                let mut fields = vec![];
                for ((label, a), b) in LABELS.iter().zip(&old.fields).zip(&current.fields) {
                    if !a.is_empty()
                        && !b.is_empty()
                        && a != b
                        && a.to_lowercase() != b.to_lowercase()
                    {
                        fields.push(json!({"label":label,"before":a,"after":b}));
                    }
                }
                if !fields.is_empty() {
                    out.push(json!({"id":current.id,"name":name,"kind":"change","fields":fields}))
                }
            } else if before.absent(key, name) {
                out.push(json!({"id":current.id,"name":name,"kind":"new","fields":[]}))
            }
        }
        for (key, old) in &before.rows {
            let Some(old) = old else { continue };
            if self.absent(key, &old.fields[0]) {
                let mut gone = json!({"id":old.id,"name":old.fields[0],"kind":"missing","fields":[]});
                if !old.site.is_empty() {
                    gone["site"] = json!(old.site);
                }
                out.push(gone)
            }
        }
        out
    }
}

impl Stats {
    pub(crate) fn observe(&mut self, data: &mut Value) {
        let Some(hosts) = data["hosts"].as_array() else {
            return;
        };
        // Inventory calcule initial avec le couple serveur/compte de la session.
        // On évite de conserver une seconde copie de cette identité.
        let initial = self.history.is_empty()
            || data["delta"]["initial"] != false
            || string(&data["server"]).is_empty()
            || string(&data["user"]).is_empty();
        if initial {
            *self = Self::default();
        }
        let (sample, point) = Snapshot::read(data, hosts);
        let eligibility: Vec<_> = crate::selection::classify(hosts)
            .into_iter().map(|item| item.code()).collect();
        data["eligibility"] = json!(eligibility);
        let changes = if initial {
            vec![]
        } else {
            sample.changes(&self.previous)
        };
        // Dire « aucun changement » serait alors faux.
        let gap = sample.gap.or(self.previous.gap).filter(|_| !initial);
        self.previous = sample;
        if self.history.len() == LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(point);
        let mut result = json!({"initial":initial,"history":self.history});
        result["changes"] = Value::Array(changes);
        if let Some(gap) = gap {
            result["incomplete"] = json!(gap);
        }
        data["insights"] = result;
    }
}

#[cfg(test)]
mod tests {
    use super::{state, UPGRADE};
    use crate::Inventory;
    use serde_json::{json, Value};

    #[test]
    fn un_code_a_le_meme_mot_dans_la_page() {
        let page = include_str!("../interface/formats.js");
        let part = |from: &str, to: &str| {
            let rest = page.split_once(from).unwrap().1;
            rest.split_once(to).unwrap().0
        };
        let same = |code: &str, word: &str, audit| {
            let word = if word == "Inconnu" { "" } else { word };
            // Un tiret bas ou une minuscule ne change pas le sens.
            for code in [code.to_owned(), code.to_lowercase().replace('-', "_")] {
                assert_eq!(state(&json!(code), audit), word, "{code}");
            }
        };
        let mut seen = 0;
        for (domain, audit) in [("host:new Map([", false), ("audit:new Map([", true)] {
            for entry in part(domain, "])").split("['").skip(1) {
                let (code, rest) = entry.split_once('\'').unwrap();
                let word = rest.split_once("entry('").unwrap().1;
                same(code, word.split_once('\'').unwrap().0, audit);
                seen += 1;
            }
        }
        for code in part("const badCodes=[", "]").split('\'').skip(1).step_by(2) {
            same(code, "Erreur", false);
            same(code, "Erreur", true);
            seen += 1;
        }
        for code in part("const badHost=[", "]").split('\'').skip(1).step_by(2) {
            same(code, "Erreur", false);
            same(code, &format!("Inconnu ({code})"), true);
            seen += 1;
        }
        assert!(seen > 20, "{seen}");
        assert_eq!(state(&json!("À mettre à jour"), false), UPGRADE);
        assert_eq!(state(&json!("ETAT-NEUF"), false), "Inconnu (ETAT-NEUF)");
    }

    fn sample(inv: &mut Inventory, hosts: Value) -> Value {
        let mut data =
            json!({"server":"https://serveur.invalid","user":"compte-test","hosts":hosts});
        inv.process(&mut data);
        data["insights"].take()
    }

    #[test]
    fn metrics_and_identity() {
        let mut inv = Inventory::default();
        let data = sample(
            &mut inv,
            json!([
                {"uuid":"1","status":"échec","reachable":"oui","audit":"ERROR"},
                {"uuid":"2","status":"TO_UPGRADE","reachable":"false","audit":"WARNING"},
                {"uuid":"3","status":"À mettre à jour","reachable":true,"audit":"KO"},
                {"uuid":"4","status":"upgrade  error","reachable":0,"audit":"OK"},
                {"uuid":"5","status":"running","reachable":"aucune donnée","audit":"UPGRADE-ERROR"}
            ]),
        );
        assert_eq!(data["initial"], true);
        assert_eq!(data["changes"], json!([]));
        let p = &data["history"][0];
        assert!(p["time"].as_u64().unwrap() > 1_600_000_000_000);
        assert_eq!(
            p,
            &json!({"time":p["time"],"total":5,"online":2,"offline":2,"error":2,"upgrade":2,"audit":2})
        );
        for (u, s) in [
            ("autre", "https://serveur.invalid"),
            ("autre", "https://autre.invalid"),
            ("", ""),
            ("", ""),
        ] {
            let mut data = json!({"server":s,"user":u,"hosts":[{"uuid":"A","name":"PC"}]});
            inv.process(&mut data);
            assert_eq!(data["insights"]["initial"], true);
            assert_eq!(data["insights"]["history"].as_array().unwrap().len(), 1);
        }
    }

    #[test]
    fn significant_changes_only() {
        let mut inv = Inventory::default();
        let old = json!({"uuid":"a","name":"PC1","user":"INTERDIT","ip":"INTERDIT","contact":"INTERDIT","status":"error","reachable":"connected","version":"1","os":"Windows 10","audit":"OK","site":"Nord","ou":"OU=A","model":"X"});
        sample(&mut inv, json!([old,{"uuid":"b","name":"PC2"}]));
        let new = json!({"uuid":"A","name":"PC4","user":"INTERDIT2","password":"INTERDIT3","status":"OK","reachable":"0","version":"2","os":"Windows 11","audit":"ERROR","site":"Sud","ou":"OU=B","model":"Y"});
        let data = sample(&mut inv, json!([new,{"uuid":"c","name":"PC3"}]));
        let rendered = data.to_string();
        for secret in ["INTERDIT", "compte-test", "serveur.invalid"] {
            assert!(!rendered.contains(secret));
        }
        let rows = data["changes"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["id"], "A");
        assert_eq!(rows[0]["kind"], "change");
        assert_eq!(rows[0]["fields"].as_array().unwrap().len(), 9);
        assert_eq!(
            rows[0]["fields"][0],
            json!({"label":"Nom","before":"PC1","after":"PC4"})
        );
        assert_eq!(
            rows[1],
            json!({"id":"c","name":"PC3","kind":"new","fields":[]})
        );
        assert_eq!(
            rows[2],
            json!({"id":"b","name":"PC2","kind":"missing","fields":[]})
        );
        let data = sample(
            &mut inv,
            json!([{"uuid":"a","name":"pc4","reachable":"HORS LIGNE","status":"ok","audit":"ÉCHEC","site":"SUD","model":""},{"uuid":"c","name":"PC3","user":"autre"}]),
        );
        assert_eq!(data["changes"], json!([]));
    }

    #[test]
    fn un_poste_sorti_garde_son_site_metier() {
        for (row, site) in [
            (json!({"businessSite":"Nord","site":"Default"}), json!("Nord")),
            (json!({"site":"Est"}), json!("Est")),
            // Un site métier vide reste vide : la page ne se rabat pas non plus sur le site AD.
            (json!({"businessSite":"","site":"Est"}), Value::Null),
        ] {
            let mut inv = Inventory::default();
            let mut gone = json!({"uuid":"a","name":"PC1"});
            gone.as_object_mut().unwrap().append(&mut row.as_object().unwrap().clone());
            let stay = json!({"uuid":"b","name":"PC2","site":"Sud"});
            sample(&mut inv, json!([gone, stay]));
            let data = sample(&mut inv, json!([stay]));
            assert_eq!(data["changes"][0]["kind"], "missing");
            assert_eq!(data["changes"][0]["site"], site);
        }
    }

    #[test]
    fn ambiguous_or_partial_samples() {
        let mut inv = Inventory::default();
        let clear = json!([{"uuid":"1","name":"A","status":"OK"},{"uuid":"b","name":"B"}]);
        sample(&mut inv, clear.clone());
        let ambiguous =
            json!([{"uuid":"1","name":"A","status":"ERROR"},{"uuid":"1","name":"A"},{"name":"B"}]);
        for hosts in [ambiguous, clear.clone(), json!([]), clear.clone()] {
            assert_eq!(sample(&mut inv, hosts)["changes"], json!([]));
        }
        let mut partial = json!({"server":"https://serveur.invalid","user":"compte-test","hosts":[{"uuid":"1","name":"A"}],"warning":"Réponse partielle du serveur WAPT (1 ligne reçue)."});
        inv.process(&mut partial);
        assert_eq!(partial["insights"]["changes"], json!([]));
        let point = |d: &Value| d["history"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(point(&partial["insights"])["partial"], true);
        let complete = sample(&mut inv, clear);
        assert_eq!(complete["changes"], json!([]));
        assert!(point(&complete).get("partial").is_none());
    }

    #[test]
    fn une_lecture_incomplete_ne_passe_pas_pour_un_parc_stable() {
        let mut inv = Inventory::default();
        let all = json!([{"uuid":"1","name":"A"},{"uuid":"2","name":"B"}]);
        let one = json!([{"uuid":"1","name":"A"}]);
        let partial = "Réponse partielle du serveur WAPT (1 lignes reçues).";
        let mut read = |hosts: &Value, warning: &str| {
            let mut data = json!({"server":"https://serveur.invalid","user":"compte-test",
                "hosts":hosts,"warning":warning});
            inv.process(&mut data);
            data["insights"].take()
        };
        assert!(read(&all, partial).get("incomplete").is_none(), "rien à comparer");
        // Le relevé qui suit une lecture partielle ou vide n’est pas plus sûr qu’elle. Une fiche
        // sans nom ni UUID pourrait être n’importe quel poste : la cause annoncée est la bonne.
        let nameless = json!([{"uuid":"1","name":"A"},{"uuid":"2","name":"B"},{"uuid":"","name":""}]);
        for (hosts, warning, cause) in [
            (&all, "", json!("partial")),
            (&all, "", Value::Null),
            (&one, partial, json!("partial")),
            (&all, "", json!("partial")),
            (&all, "", Value::Null),
            (&json!([]), "", json!("partial")),
            (&all, "", json!("partial")),
            (&nameless, "", json!("nameless")),
            (&nameless, "", json!("nameless")),
            (&all, "", json!("nameless")),
            (&all, "", Value::Null),
        ] {
            let data = read(hosts, warning);
            assert_eq!(data["incomplete"], cause, "{hosts} {warning}");
            assert_eq!(data["changes"], json!([]));
        }
        assert_eq!(read(&one, "")["changes"][0]["kind"], "missing");
    }

    #[test]
    fn un_champ_absent_de_tout_le_releve_ne_vaut_pas_zero() {
        let mut inv = Inventory::default();
        let read = |inv: &mut Inventory, hosts: Value| {
            sample(inv, hosts)["history"].as_array().unwrap().last().unwrap().clone()
        };
        let point = read(
            &mut inv,
            json!([{"uuid":"1","name":"A","status":"-","reachable":"inconnu"},{"uuid":"2","name":"B"}]),
        );
        for key in ["online", "offline", "error", "upgrade"] {
            assert!(point.get(key).is_none(), "{key} · {point}");
        }
        // Un parc sans audit n’a en revanche aucun audit en erreur.
        assert_eq!((&point["total"], &point["audit"]), (&json!(2), &json!(0)));
        let point = read(
            &mut inv,
            json!([{"uuid":"1","name":"A","status":"OK","reachable":false},{"uuid":"2","name":"B"}]),
        );
        assert_eq!(
            [&point["online"], &point["offline"], &point["error"], &point["upgrade"]],
            [0, 1, 0, 0]
        );
    }

    #[test]
    fn rolling_window_and_session_reset() {
        let mut inv = Inventory::default();
        let mut data = Value::Null;
        for i in 0..103 {
            data = sample(
                &mut inv,
                json!([{"uuid":"A","status":if i==7{"error"}else{"ok"}}]),
            );
        }
        let history = data["history"].as_array().unwrap();
        assert_eq!(history.len(), 96);
        assert_eq!(history[0]["error"], 1);
        assert_eq!(history[95]["error"], 0);
        // ApiLogout remplace la Session entière, donc son Inventory.
        inv = Inventory::default();
        let data = sample(&mut inv, json!([{"uuid":"B"}]));
        assert_eq!(data["initial"], true);
        assert_eq!(data["changes"], json!([]));
        assert_eq!(data["history"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn webview_two_thousand_hosts_all_fields_changed() {
        let mut inv = Inventory::default();
        for n in 0..=1 {
            let rows=(0..2000).map(|id|json!({
                "uuid":format!("00000000-0000-4000-8000-{id:012}"),
                "name":format!("P990001A{n}{id:06}"),
                "status":if n==0{"OK"}else{"ERROR"},"version":format!("2.6.1.{n}"),
                "reachable":n,"audit":if n==0{"WARNING"}else{"OK"},
                "os":format!("Windows 1{n} Édition Professionnelle"),
                "site":format!("A{n}"),"ou":format!("OU=Site{n},OU=Postes,DC=test,DC=invalid"),
                "model":format!("Portable {n}")
            })).collect::<Vec<_>>();
            let mut data = json!({"hosts":rows,"server":"https://s.invalid","user":"demo"});
            inv.process(&mut data);
            if n == 1 {
                let wire = json!({"ok":true,"action":"Api","data":data}).to_string();
                let bytes = wire.encode_utf16().count() * 2;
                eprintln!("WebView2, exemple 2 000 changements complets, UTF-16 = {bytes} octets");
                assert!(bytes < 8 * 1024 * 1024);
                let parsed: Value = serde_json::from_str(&wire).unwrap();
                assert_eq!(
                    parsed["data"]["insights"]["changes"]
                        .as_array()
                        .unwrap()
                        .len(),
                    2000
                );
            }
        }
    }
}
