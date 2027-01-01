//! Mémoire des tableaux de Supervision sur ce PC, chiffrée par compte. Les cinq dernières versions
//! enregistrées de chaque tableau, et la correspondance des versions anonymes déjà exportées.
//! Rien de tout cela ne rejoint le fichier maître, un export de configuration ou un autre poste.
use crate::coffre::{Coffre, Usage};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;
const KEEP: usize = 5;
const EXPORTS: usize = 10;

fn owner(identity: &Value) -> String {
    format!("{}\n{}", crate::string(&identity["server"]), crate::string(&identity["user"]))
}
fn load(coffre: &Coffre, owner: &str) -> Res<Value> {
    Ok(coffre.read(Usage::Tableaux, owner)?.map_or_else(|| json!({"versions":[],"letters":[]}), |k| k.value))
}
fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn boards(v: &Value) -> &[Value] {
    v["boards"].as_array().map_or(&[], Vec::as_slice)
}
/// La plus récente d’abord. Un tableau inchangé ne s’ajoute pas. Un tableau supprimé emporte ses
/// versions : son identifiant peut resservir.
fn push(kept: &[Value], previous: &Value, next: &Value, at: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for board in boards(next) {
        let mut own: Vec<Value> = kept.iter().filter(|v| v["board"]["id"] == board["id"]).cloned().collect();
        // Premier enregistrement suivi : l’état d’avant reste récupérable, sans date connue.
        let before = boards(previous).iter().find(|b| b["id"] == board["id"]);
        if let Some(before) = before.filter(|b| own.first().is_none_or(|v| v["board"] != **b)) {
            own.insert(0, json!({"at":null,"board":before}));
        }
        if own.first().is_none_or(|v| v["board"] != *board) {
            own.insert(0, json!({"at":at,"board":board}));
        }
        own.truncate(KEEP);
        out.extend(own);
    }
    out
}
/// Après un enregistrement réussi des tableaux.
pub(crate) fn record(identity: &Value, previous: &Value, next: &Value, at: &str) -> Res<()> {
    crate::prefs::keeping(|| {
        let (coffre, owner) = (Coffre::profile()?, owner(identity));
        let mut doc = load(&coffre, &owner)?;
        let kept = list(&doc["versions"]);
        let versions = push(&kept, previous, next, at);
        if versions == kept {
            return Ok(());
        }
        doc["versions"] = json!(versions);
        coffre.write(Usage::Tableaux, &owner, &doc).map(drop)
    })
}
/// Lettres d’une version anonyme : `[{letter, code, name}]`.
fn letters(v: &Value) -> Res<&Vec<Value>> {
    let short = |v: &Value| v.as_str().is_some_and(|s| s.chars().count() <= 200 && !s.chars().any(char::is_control));
    v.as_array()
        .filter(|a| {
            a.len() <= 2000
                && a.iter().all(|r| {
                    r.as_object().is_some_and(|o| o.len() == 3) && ["letter", "code", "name"].iter().all(|k| short(&r[k]))
                })
        })
        .ok_or_else(|| "Correspondance des sites invalide.".into())
}
/// Avant l’export : une correspondance qui ne peut pas être gardée arrête la version anonyme.
pub(crate) fn remember(identity: &Value, title: &str, map: &Value, at: &str) -> Res<()> {
    let map = letters(map)?;
    crate::prefs::keeping(|| {
        let (coffre, owner) = (Coffre::profile()?, owner(identity));
        let mut doc = load(&coffre, &owner)?;
        let mut kept = list(&doc["letters"]);
        kept.insert(0, json!({"at":at,"title":title,"map":map}));
        kept.truncate(EXPORTS);
        doc["letters"] = json!(kept);
        coffre.write(Usage::Tableaux, &owner, &doc).map(drop)
    })
}
pub(crate) fn read(identity: &Value, v: &Value) -> Res<Value> {
    let doc = crate::prefs::keeping(|| load(&Coffre::profile()?, &owner(identity)))?;
    match v["op"].as_str() {
        Some("versions") => Ok(json!({"versions":list(&doc["versions"])
            .into_iter().filter(|e| e["board"]["id"] == v["board"]).collect::<Vec<_>>()})),
        Some("letters") => Ok(json!({"letters":doc["letters"]})),
        _ => Err("Demande inconnue pour les tableaux.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn owner_of(user: &str) -> Value {
        json!({"server":"https://wapt.exemple.invalid","user":user})
    }
    fn doc(title: &str) -> Value {
        json!({"active":"b1","boards":[{"id":"b1","title":title,"widgets":[],"slides":[]}]})
    }
    fn titles(v: &Value) -> Vec<String> {
        list(&v["versions"]).iter().map(|e| crate::string(&e["board"]["title"]).to_owned()).collect()
    }

    #[test]
    fn cinq_versions_par_tableau_et_par_compte() {
        let (me, other) = (owner_of("atelier"), owner_of("autre"));
        let ask = json!({"op":"versions","board":"b1"});
        let mut before = doc("Départ");
        for i in 1..=6 {
            let next = doc(&format!("V{i}"));
            record(&me, &before, &next, &format!("0{i}/01/2027 08:00")).unwrap();
            before = next;
        }
        // Changer de tableau actif n’est pas une nouvelle version.
        record(&me, &before, &before, "09/01/2027 08:00").unwrap();
        let seen = read(&me, &ask).unwrap();
        assert_eq!(titles(&seen), ["V6", "V5", "V4", "V3", "V2"]);
        assert_eq!(seen["versions"][0]["at"], "06/01/2027 08:00");
        assert_eq!(read(&other, &ask).unwrap(), json!({"versions":[]}));
        // Un identifiant repris après une suppression ne ramène pas l’ancien tableau.
        let mut gone = doc("V6");
        gone["boards"][0]["id"] = json!("b2");
        record(&me, &before, &gone, "10/01/2027 08:00").unwrap();
        assert!(titles(&read(&me, &ask).unwrap()).is_empty());
        assert!(read(&me, &json!({"op":"write"})).is_err());
    }
    #[test]
    fn la_version_d_avant_la_mise_a_jour_reste_recuperable() {
        let me = owner_of("atelier");
        record(&me, &doc("Ancien"), &doc("Neuf"), "02/01/2027 08:00").unwrap();
        let seen = read(&me, &json!({"op":"versions","board":"b1"})).unwrap();
        assert_eq!(titles(&seen), ["Neuf", "Ancien"]);
        assert!(seen["versions"][1]["at"].is_null());
    }
    #[test]
    fn les_lettres_restent_et_un_champ_en_trop_est_refuse() {
        let me = owner_of("atelier");
        let map = json!([{"letter":"Site A","code":"VA","name":"Site fictif"}]);
        remember(&me, "Bilan", &map, "02/01/2027 08:00").unwrap();
        record(&me, &Value::Null, &doc("Neuf"), "02/01/2027 08:01").unwrap();
        assert_eq!(read(&me, &json!({"op":"letters"})).unwrap()["letters"][0]["map"], map);
        assert!(remember(&me, "Bilan", &json!([{"letter":"Site A","code":"VA","name":"x","host":"PC"}]), "").is_err());
        // Un fichier abîmé est une erreur, jamais une absence.
        crate::coffre::essais::abimer(Usage::Tableaux, &owner(&me));
        assert!(read(&me, &json!({"op":"letters"})).is_err());
        assert!(remember(&me, "Bilan", &map, "").is_err());
    }
}
