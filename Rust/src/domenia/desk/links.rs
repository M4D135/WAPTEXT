//! Synchronisation volontaire des déclarations locales. Seuls les GUID du
//! dernier état sont autorisés. Aucune création d'objet à partir du fichier.
use super::*;
use crate::directory::group_lifecycle::guid;
use serde::{Deserialize, Serialize};

const FORMAT: &str = "waptext-ad-assignments";
const ERROR: &str = "Fichier d’affectations invalide. Vérifiez le format et les identifiants.";
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    user: String,
    computer: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    format: String,
    version: u8,
    pairs: Vec<Pair>,
}

impl Exchange {
    fn validate(&self) -> Result<(), String> {
        let mut computers = BTreeSet::new();
        if self.version != 1
            || self.format != FORMAT
            || self.pairs.is_empty()
            || self.pairs.len() > 500
            || self.pairs.iter().any(|p| {
                !guid(&p.computer)
                    || !guid(&p.user)
                    || p.computer.eq_ignore_ascii_case(&p.user)
                    || !computers.insert(p.computer.to_ascii_lowercase())
            })
        {
            return Err(ERROR.into());
        }
        Ok(())
    }
}
pub(super) fn export(doc: &Value) -> Result<String, String> {
    let rows = list(&doc["links"][0], "rows");
    if rows.is_empty() {
        return Err("Aucune affectation à transmettre.".into());
    }
    let payload = Exchange {
        format: FORMAT.into(),
        version: 1,
        pairs: rows
            .iter()
            .map(|r| Pair {
                user: field(&r["user"], "id").into(),
                computer: field(&r["pc"], "id").into(),
            })
            .collect(),
    };
    payload.validate()?;
    serde_json::to_string_pretty(&payload).map_err(|_| ERROR.into())
}
pub(super) fn preview(doc: &Value) -> Data {
    let raw = export(doc)?;
    let count = list(&doc["links"][0], "rows").len();
    Ok(
        json!({"body":raw,"preview":format!("Exporter {count} affectation(s) dans un fichier JSON privé non chiffré ?\nChaque lien contient les GUID du compte et du poste. Conservez ce fichier dans un dossier protégé, séparé du logiciel et du pack portable. Aucune observation ni fiche n’est exportée.")}),
    )
}
pub(super) fn prepare(doc: &Value, body: &str) -> Data {
    if body.len() > 128 * 1024 {
        return Err(ERROR.into());
    }
    let shared: Exchange = serde_json::from_str(body).map_err(|_| ERROR)?;
    shared.validate()?;
    let mut identities = BTreeMap::new();
    for snap in list(doc, "snapshots") {
        for r in list(snap, "rows") {
            let id = field(r, "id").to_ascii_lowercase();
            let previous = identities.entry(id).or_insert(r);
            if previous["kind"] != r["kind"] {
                return Err("Identité ambiguë dans les copies. Actualisez les deux fiches.".into());
            }
        }
    }
    let find = |id: &str, kind: &str| {
        identities.get(&id.to_ascii_lowercase()).copied().filter(|r|r["kind"]==kind).ok_or("Objet absent ou de type différent dans les copies. Relisez le compte et le poste avant de fusionner.")
    };
    let mut resolved = vec![];
    for pair in shared.pairs {
        resolved.push((find(&pair.user, "user")?, find(&pair.computer, "computer")?));
    }
    let mut plan = support::pairs_plan(doc, resolved, "review")?;
    plan["preview"]=json!(format!("Fusion des déclarations par GUID. Les affectations absentes du fichier restent inchangées.\n{}",field(&plan,"preview")));
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    const USER: &str = "11111111-2222-4333-8444-555555555555";
    const COMPUTER: &str = "22222222-2222-4333-8444-555555555555";
    const SECOND: &str = "33333333-2222-4333-8444-555555555555";
    #[test]
    fn only_guids_cross_the_boundary_and_conflicts_require_local_review() {
        let pc = json!({"id":COMPUTER,"kind":"computer","dns":"private.example.invalid"});
        let user = json!({"id":USER,"kind":"user","account":"private-user"});
        let sender = json!({"links":[{"rows":[{"pc":pc,"user":user}]}],"templates":[{"name":"private-template"}]});
        let body = export(&sender).unwrap();
        assert!(!body.contains("private"));
        assert!(prepare(&sender, &body).is_err());
        let target = json!({"snapshots":[{"rows":[pc,user,{"name":USER,"kind":"user","id":SECOND}]}],
            "links":[{"rows":[{"pc":pc,"user":{"kind":"user","id":SECOND}}]}]});
        let plan = prepare(&target, &body).unwrap();
        assert_eq!(plan["conflicts"][0]["old"]["user"]["id"], SECOND);
        assert_eq!(plan["conflicts"][0]["incoming"]["id"], USER);
        assert_eq!(plan["rows"][0]["user"]["account"], "private-user");
        for bad in [
            body.replace(USER, "private-user"),
            body.replace(USER, COMPUTER),
            body.replacen('{', "{\"owner\":1,", 1),
        ] {
            assert!(prepare(&target, &bad).is_err());
        }
        let mut duplicate: Value = serde_json::from_str(&body).unwrap();
        let row = duplicate["pairs"][0].clone();
        duplicate["pairs"].as_array_mut().unwrap().push(row);
        assert!(prepare(&target, &duplicate.to_string()).is_err());
    }
}
