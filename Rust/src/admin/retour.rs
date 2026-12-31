//! Version vue sur chaque poste juste avant un envoi, gardée chiffrée sur ce PC. Elle seule permet
//! de proposer un retour. Rien n’est envoyé ici, et un échec de lecture n’empêche jamais un envoi.
use super::campaign::{field, holder};
use crate::coffre::{Coffre, Usage};
use crate::depot::{standing, Standing};
use crate::queries::identity;
use crate::{prefs, string};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

type Res<T> = Result<T, String>;
/// Trente jours, quarante envois et vingt mille postes : au-delà, le plus ancien sort.
const LIFE: i64 = 30 * 24 * 3600;
const SENDS: usize = 40;
const HOSTS: usize = 20_000;

fn owner(server: &str, user: &str) -> String {
    format!("{server}\n{user}")
}
fn now() -> i64 {
    crate::clock::utc().unix_timestamp()
}
fn open(coffre: &Coffre, who: &str) -> Res<Vec<Value>> {
    Ok(coffre.read(Usage::Retours, who)?.and_then(|k| k.value.as_array().cloned()).unwrap_or_default())
}
/// Ajoute un envoi. `step` est vide pour une installation ordinaire.
fn add(server: &str, user: &str, package: &str, step: &str, hosts: Map<String, Value>) -> Res<()> {
    if hosts.is_empty() || hosts.len() > HOSTS {
        return Ok(());
    }
    prefs::keeping(|| {
        let (coffre, who, now) = (Coffre::profile()?, owner(server, user), now());
        let mut book = open(&coffre, &who)?;
        book.push(json!({"package":package,"at":now,"step":step,"hosts":hosts}));
        book.retain(|s| s["at"].as_i64().is_some_and(|t| (0..=LIFE).contains(&(now - t))));
        let count = |b: &[Value]| b.iter().map(|s| s["hosts"].as_object().map_or(0, Map::len)).sum::<usize>();
        while book.len() > SENDS || count(&book) > HOSTS {
            book.remove(0);
        }
        coffre.write(Usage::Retours, &who, &json!(book)).map(|_| ())
    })
}
/// Version de chaque cible avant l’envoi : vide si le paquet est absent d’une liste complète,
/// `null` si WAPT ne permet pas de le savoir.
fn observed(rows: &[Value], targets: &[Value], package: &str) -> Map<String, Value> {
    let mut by: HashMap<String, Option<&Value>> = HashMap::new();
    let mut whole = true;
    for row in rows {
        let id = identity::key(holder(row, &["host_id", "host_uuid"]).unwrap_or(""));
        let same = field(row, &["package", "package_name"]).is_ok_and(|n| n.eq_ignore_ascii_case(package));
        if id.is_empty() || !same {
            whole = false;
            continue;
        }
        by.entry(id).and_modify(|r| *r = None).or_insert(Some(row));
    }
    targets.iter().map(|t| {
        let id = identity::key(string(&t["uuid"]));
        let version = match by.get(&id) {
            None if whole => json!(""),
            Some(Some(row)) if standing(string(&row["install_status"])) == Standing::Set => {
                field(row, &["version", "package_version"]).ok().filter(|v| !v.is_empty()).map_or(Value::Null, |v| json!(v))
            }
            _ => Value::Null,
        };
        (id, version)
    }).collect()
}
/// Avant une installation ordinaire. `rows` : postes du paquet, ou l’échec de cette lecture.
pub(super) fn before(server: &str, user: &str, preview: &Value, rows: Res<Vec<Value>>) {
    let (Ok(rows), Some(targets)) = (rows, preview["targets"].as_array()) else { return };
    let package = string(&preview["package"]);
    let seen = observed(&rows, targets, package);
    if seen.values().any(Value::is_string) {
        let _ = add(server, user, package, "", seen);
    }
}
/// Avant un pas de retour. Il ne remplace pas la version d’avant : il s’y ajoute.
pub(super) fn step(server: &str, user: &str, preview: &Value) -> Res<()> {
    let hosts = preview["targets"].as_array().into_iter().flatten().map(|t| (identity::key(string(&t["uuid"])), Value::Null)).collect();
    add(server, user, string(&preview["package"]), string(&preview["op"]), hosts)
}
/// Par poste : version d’avant le dernier envoi ordinaire, puis dernier pas de retour après lui.
pub(super) fn known(server: &str, user: &str, package: &str) -> Res<Value> {
    let book = open(&Coffre::profile()?, &owner(server, user))?;
    let mut out: Map<String, Value> = Map::new();
    let now = now();
    let mine = |s: &&Value| string(&s["package"]).eq_ignore_ascii_case(package) && s["at"].as_i64().is_some_and(|t| now - t <= LIFE);
    for send in book.iter().filter(mine) {
        let step = string(&send["step"]);
        for (uuid, version) in send["hosts"].as_object().into_iter().flatten() {
            if step.is_empty() {
                out.insert(uuid.clone(), json!({"version":version,"at":send["at"]}));
            } else if let Some(line) = out.get_mut(uuid) {
                line["step"] = json!(step);
                line["sentAt"] = send["at"].clone();
            }
        }
    }
    Ok(Value::Object(out))
}
/// UUID répétés refusés avant toute lecture.
pub(super) fn distinct(v: &Value) -> Res<Vec<Value>> {
    let list = v.as_array().filter(|l| !l.is_empty()).ok_or("Choisissez au moins un poste.")?;
    let mut seen = HashSet::new();
    if !list.iter().all(|u| seen.insert(identity::key(string(u)))) {
        return Err("Un poste est sélectionné plusieurs fois.".into());
    }
    Ok(list.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    const UID: &str = "00000000-0000-4000-8000-00000000000";
    fn plan(op: &str, n: &[usize]) -> Value {
        json!({"op":op,"package":"outil","targets":n.iter().map(|i| json!({"uuid":format!("{UID}{i}")})).collect::<Vec<_>>()})
    }
    fn row(i: usize, version: &str, status: &str) -> Value {
        json!({"host":format!("{UID}{i}"),"package":"outil","version":version,"install_status":status})
    }
    #[test]
    fn la_version_d_avant_est_gardee_et_survit_au_pas_de_retour() {
        crate::coffre::essais::coffre();
        let who = ("https://wapt.exemple.test", "pilote");
        before(who.0, who.1, &plan("install", &[1, 2, 3, 4]), Ok(vec![row(1, "1.0", "OK"), row(2, "1.0", "ERROR"), row(3, "", "OK")]));
        let k = known(who.0, who.1, "OUTIL").unwrap();
        let version = |k: &Value, i: usize| k[format!("{UID}{i}")]["version"].clone();
        assert_eq!([1, 2, 3, 4].map(|i| version(&k, i)), [json!("1.0"), Value::Null, Value::Null, json!("")]);
        step(who.0, who.1, &plan("remove", &[1])).unwrap();
        let k = known(who.0, who.1, "outil").unwrap();
        assert_eq!((version(&k, 1), &k[format!("{UID}1")]["step"]), (json!("1.0"), &json!("remove")));
        assert!(k[format!("{UID}4")]["step"].is_null());
        // Un autre compte ne voit rien. Un nouvel envoi remplace la version d’avant et son pas.
        assert_eq!(known(who.0, "autre", "outil").unwrap(), json!({}));
        before(who.0, who.1, &plan("install", &[1]), Ok(vec![row(1, "2.0", "OK")]));
        let k = known(who.0, who.1, "outil").unwrap();
        assert_eq!((version(&k, 1), &k[format!("{UID}1")]["step"]), (json!("2.0"), &Value::Null));
    }
    #[test]
    fn une_lecture_ratee_ou_douteuse_ne_dit_rien() {
        crate::coffre::essais::coffre();
        before("s", "u", &plan("install", &[1]), Err("panne".into()));
        // Une ligne sans poste rend la liste incomplète : l’absence n’est plus prouvée.
        before("s", "u", &plan("install", &[1]), Ok(vec![json!({"package":"outil","version":"1","install_status":"OK"})]));
        assert_eq!(known("s", "u", "outil").unwrap(), json!({}));
        assert!(distinct(&json!([format!("{UID}1"), format!("{UID}1")])).is_err() && distinct(&json!([])).is_err());
    }
}
