pub(crate) const COMMANDS: [(&str, &str); 3] = [
    ("inventory.count", "Nombre de postes du relevé visible"),
    (
        "inventory.summary",
        "Comptages par état WAPT, sans identité de poste",
    ),
    (
        "workspace.sections",
        "Identifiants des écrans ouverts au profil",
    ),
];
pub(crate) const PAGES: &[&str] = &[
    "Parc",
    "Supervision",
    "Postes",
    "Traiter",
    "Garanties",
    "Terrain",
    "Lots",
    "deploiement",
    "Operations",
    "wads",
    "Analyse",
    "Applications",
    "Requetes",
    "Console",
    "Accueil",
    "Remplacement",
    "Inventaire",
    "Ping",
    "Partage",
    "Reboot",
    "Service",
    "Cache",
    "Journaux",
    "Toolbox",
    "Annuaire",
    "Interventions",
    "Renommer",
    "Ou",
    "Laps",
    "Serveur",
    "Depot",
    "acl",
    "ClientWapt",
    "Pack",
    "Entreprise",
    "Lieux",
    "Reglages",
    "Compte",
    "Menu",
];

use serde_json::{json, Value};

/// Seules ces trois lectures sans argument sortent par le canal local.
/// L’appelant vérifie la provenance et la fraîcheur de son relevé.
pub(crate) fn allowed(off: &dyn Fn(&str) -> bool) -> bool {
    !["workspace", "Postes", "Console"].iter().any(|id| off(id))
}
pub(crate) fn read(name: &str, hosts: &[Value], off: &dyn Fn(&str) -> bool) -> Option<Value> {
    if !allowed(off) {
        return None;
    }
    match name {
        "inventory.count" => Some(json!(hosts.len())),
        "inventory.summary" => {
            let mut counts = [0usize; 4];
            for host in hosts {
                let i = match host["status"].as_str() {
                    Some("OK") => 0,
                    Some("TO-UPGRADE") => 1,
                    Some("ERROR") => 2,
                    _ => 3,
                };
                counts[i] += 1;
            }
            Some(
                json!({"total":hosts.len(),"ok":counts[0],"upgrade":counts[1],"error":counts[2],"other":counts[3]}),
            )
        }
        "workspace.sections" => Some(json!(PAGES
            .iter()
            .filter(|id| !off(id))
            .collect::<Vec<_>>())),
        _ => None,
    }
}

use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
static EVENTS: Mutex<VecDeque<Value>> = Mutex::new(VecDeque::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy)]
pub(crate) enum Origin {
    Gui,
    Cli,
    Relais,
}
pub(crate) fn journal() -> Value {
    let events = EVENTS.lock().unwrap_or_else(|e| e.into_inner());
    json!(&*events)
}
fn connu(name: &str) -> bool {
    COMMANDS.iter().any(|(key, _)| *key == name)
        || matches!(
            name,
            "workspace.open" | "workspace.focus" | "inventory.by_user" | "inventory.open"
        )
}
pub(crate) fn log(name: &str, origin: Origin, revision: u64, id: u64, status: &'static str) {
    let name = if connu(name) { name } else { "unknown" };
    let origin = match origin {
        Origin::Gui => "gui",
        Origin::Cli => "cli",
        Origin::Relais => "relais",
    };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut events = EVENTS.lock().unwrap_or_else(|e| e.into_inner());
    if events.len() >= 128 {
        events.pop_front();
    }
    events.push_back(json!({"ts":ts,"app":"WAPTEXT","revision":revision,"id":id,"name":name,"origin":origin,"status":status}));
}
pub(crate) fn denied(name: &str, revision: u64, id: u64) {
    log(name, Origin::Relais, revision, id, "denied")
}
pub(crate) fn invoke(
    name: &str,
    hosts: &[Value],
    off: &dyn Fn(&str) -> bool,
    origin: Origin,
    revision: u64,
    id: Option<u64>,
) -> Option<Value> {
    let id = id.unwrap_or_else(|| NEXT.fetch_add(1, Ordering::Relaxed));
    log(name, origin, revision, id, "started");
    let result = read(name, hosts, off);
    log(
        name,
        origin,
        revision,
        id,
        if result.is_some() { "ok" } else { "denied" },
    );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn le_journal_ne_contient_que_le_schema_et_les_noms_du_registre() {
        assert_eq!(
            invoke(
                "FRAGMENT-INCONNU",
                &[],
                &|_| false,
                Origin::Cli,
                1,
                Some(123)
            ),
            None
        );
        let events = journal();
        let rows = events.as_array().unwrap();
        assert!(!rows.is_empty() && rows.len() <= 128);
        for row in rows {
            assert_eq!(row.as_object().unwrap().len(), 7);
            assert!(row["name"] == "unknown" || connu(row["name"].as_str().unwrap()));
            assert!(!row.to_string().contains("FRAGMENT-INCONNU"));
        }
    }
}
