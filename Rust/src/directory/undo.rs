//! Action inverse d’une écriture vérifiée. La valeur d’avant est gardée au moment de
//! l’écriture, protégée par Windows, hors du reçu et des exports. Elle ne sert qu’à préparer
//! une demande ordinaire : rien ne part d’ici.
use super::*;
#[cfg(any(windows, test))]
use crate::coffre::{Coffre, Usage};

/// Durée des reçus eux-mêmes. Au-delà du nombre, les plus anciens partent d’abord.
#[cfg(any(windows, test))]
const LIFE: i64 = 30 * 86400;
#[cfg(any(windows, test))]
const LIMIT: usize = 200;
const LOST: &str = "État d’avant non gardé pour ce reçu. Aucune action inverse possible ici.";
const UNREAD: &str = "Les valeurs d’avant gardées sur ce PC sont illisibles. Aucune action inverse possible ici.";
const GONE: &str = "Un objet supprimé ne se recrée pas ici. Son identité et ses droits seraient perdus.";
const PASSWORD: &str = "L’ancien mot de passe n’est ni lu ni gardé.";
const WEAKER: &str = "Revenir en arrière affaiblirait la protection du compte.";

/// Opération inverse, ou la raison de son absence. Une opération inconnue n’a ni l’une ni l’autre.
pub(crate) fn inverse(op: &str) -> Option<std::result::Result<&'static str, &'static str>> {
    Some(match op {
        "accountEnable" => Ok("accountDisable"),
        "accountDisable" => Ok("accountEnable"),
        "accountExpiry" => Ok("accountExpiry"),
        "groupAdd" => Ok("groupRemove"),
        "groupRemove" => Ok("groupAdd"),
        "userMove" => Ok("userMove"),
        "groupMove" => Ok("groupMove"),
        "directoryEdit" => Ok("directoryEdit"),
        "Move" => Ok("Move"),
        "Rename" => Ok("Rename"),
        "accountHarden" | "accountEnforceExpiry" => Err(WEAKER),
        "accountUnlock" => Err("Un verrouillage ne se rétablit pas. Il vient des essais de mot de passe."),
        "accountForceChange" => Err("La date du mot de passe a été effacée par l’annuaire."),
        "passwordChange" | "passwordReset" => Err(PASSWORD),
        "ouCreate" => Err("Une unité créée depuis moins de deux heures s’annule depuis l’unité elle-même."),
        "accountCreate" => Err("Un compte créé par erreur reste désactivé. Il se retire depuis sa fiche."),
        "groupCreate" => Err("Un groupe vide se supprime depuis sa fiche."),
        "ouDelete" | "groupDelete" | "leafDelete" => Err(GONE),
        "recycleRestore" => Err("Un objet restauré ne retourne pas à la corbeille d’un clic. Sa suppression garde ses propres contrôles."),
        _ => return None,
    })
}
/// La demande à garder. Un champ technique n’est jamais conservé.
fn keeps(req: &Value) -> bool {
    matches!(inverse(field(req, "operation")), Some(Ok(_)))
        && account_edit::technical(field(req, "field")).is_none()
}
#[cfg(any(windows, test))]
fn load(owner: &str) -> Result<Vec<Value>> {
    let now = crate::clock::utc().unix_timestamp();
    let kept = Coffre::profile()?.read(Usage::Inverses, owner)?;
    let mut rows = match kept.map(|k| k.value) {
        None => vec![],
        Some(Value::Array(rows)) => rows,
        Some(_) => return Err(crate::coffre::UNREADABLE.into()),
    };
    rows.retain(|r| r["at"].as_i64().is_some_and(|at| at > now - LIFE));
    Ok(rows)
}
#[cfg(any(windows, test))]
fn keep(owner: &str, token: &str, request: &Value, origin: &Value) -> Result<()> {
    crate::prefs::keeping(|| {
        let mut rows = load(owner)?;
        let excess = (rows.len() + 1).saturating_sub(LIMIT);
        rows.drain(..excess);
        rows.push(json!({"token":token,"at":crate::clock::utc().unix_timestamp(),
            "request":request,"originId":origin}));
        Coffre::profile()?.write(Usage::Inverses, owner, &Value::Array(rows))?;
        Ok(())
    })
}
#[cfg(not(any(windows, test)))]
fn load(_: &str) -> Result<Vec<Value>> {
    Err(WINDOWS.into())
}
#[cfg(not(any(windows, test)))]
fn keep(_: &str, _: &str, _: &Value, _: &Value) -> Result<()> {
    Err(WINDOWS.into())
}
/// Pourquoi ce reçu n’a pas d’action inverse, d’après ce qui est gardé.
fn obstacle(receipt: &Value, kept: &[Value]) -> Option<&'static str> {
    match inverse(field(receipt, "operation")) {
        None => return Some(""),
        Some(Err(reason)) => return Some(reason),
        Some(Ok(_)) => (),
    }
    match field(receipt, "state") {
        "verified" => (),
        "refused" => return Some("Rien n’a été modifié. Il n’y a rien à défaire."),
        _ => return Some("Résultat non vérifié. Contrôlez d’abord la fiche."),
    }
    if receipt["attribute"].as_str().is_some_and(|a| account_edit::technical(a).is_some()) {
        return Some("La valeur d’avant d’un champ technique n’est jamais conservée.");
    }
    let Some(entry) = kept.iter().find(|k| k["token"] == receipt["token"]) else {
        return Some(LOST);
    };
    let request = &entry["request"];
    if request["operation"] != receipt["operation"] || request["object"]["id"] != receipt["id"] {
        return Some(LOST);
    }
    if request["destination"].is_object() {
        let from = split_dn(field(&request["object"], "dn")).map(|v| v.1).unwrap_or_default();
        if !group_lifecycle::guid(field(entry, "originId")) {
            return Some("L’unité d’origine n’a pas pu être identifiée au moment du déplacement.");
        }
        if receipt["operation"] == "Move" && unit_site(from).is_none() {
            return Some("L’unité d’origine n’est pas proposée par le rangement des postes.");
        }
        if from.eq_ignore_ascii_case(&active().scope) {
            return Some("L’objet venait de la racine gérée. La console n’y range aucun objet.");
        }
    }
    None
}

impl Directory {
    /// Détache la demande du reçu. Rien n’est gardé si la fonction est coupée.
    pub(super) fn undoable(&self, item: &mut Value) -> Option<Value> {
        let request = item.as_object_mut()?.remove("inverse")?;
        (!self.undo_off && keeps(&request)).then_some(request)
    }
    /// Phrase à ajouter au résultat quand l’état d’avant n’a pas pu être gardé.
    pub(super) fn keep_before(owner: &str, token: &str, request: &Value, reply: &Value) -> &'static str {
        match keep(owner, token, request, &reply["originId"]) {
            Ok(()) => "",
            Err(_) => " L’état d’avant n’a pas pu être gardé sur ce PC : aucune action inverse ne sera proposée.",
        }
    }
    /// Chaque reçu dit s’il a une action inverse, ou pourquoi il n’en a pas.
    pub(super) fn annotate(&self, owner: &str, rows: &mut Value) {
        let actions = rows.as_array_mut().into_iter().flatten().filter(|r| r["type"] == "action");
        if self.undo_off {
            return;
        }
        // Un fichier illisible n’est pas une valeur qui n’a jamais été gardée.
        let (kept, lost) = load(owner).map_or((vec![], UNREAD), |rows| (rows, LOST));
        for r in actions {
            let undo = match obstacle(r, &kept) {
                None => json!({"operation":inverse(field(r, "operation")).and_then(|v| v.ok())}),
                Some("") => continue,
                Some(LOST) => json!({"why":lost}),
                Some(reason) => json!({"why":reason}),
            };
            r["undo"] = undo;
        }
    }
    /// L’état d’avant d’un seul reçu, relu avec son reçu.
    pub(super) fn before(&self, owner: &str, receipt: &Value) -> Data {
        if self.undo_off {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        let kept = load(owner)?;
        if let Some(reason) = obstacle(receipt, &kept) {
            return Err(if reason.is_empty() { LOST } else { reason }.into());
        }
        let entry = kept.into_iter().find(|k| k["token"] == receipt["token"]);
        entry.ok_or_else(|| LOST.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TOKEN: &str = "jeton";

    #[test]
    fn chaque_operation_a_son_inverse_ou_sa_raison() {
        for op in crate::effects::ACCOUNT.into_iter().chain(["Move", "Rename"]) {
            match inverse(op).unwrap_or_else(|| panic!("{op} sans inverse ni raison")) {
                // L’inverse de l’inverse revient à la même opération.
                Ok(back) => assert_eq!(inverse(back), Some(Ok(op)), "{op}"),
                Err(reason) => assert!(reason.ends_with('.'), "{op}"),
            }
        }
        assert_eq!(inverse("operationInconnue"), None);
        for op in ["accountHarden", "accountEnforceExpiry", "passwordReset", "leafDelete"] {
            assert!(inverse(op).unwrap().is_err(), "{op}");
        }
    }

    fn demande(op: &str) -> Value {
        json!({"operation":op,"field":"","object":{"id":"a","dn":format!("CN=A,OU=B,{}", active().scope)}})
    }
    fn recu(op: &str, state: &str) -> Value {
        json!({"type":"action","operation":op,"id":"a","state":state,"token":TOKEN})
    }

    #[test]
    fn seul_un_recu_verifie_avec_son_etat_d_avant_se_defait() {
        let kept = [json!({"token":TOKEN,"at":0,"request":demande("groupAdd"),"originId":null})];
        assert_eq!(obstacle(&recu("groupAdd", "verified"), &kept), None);
        for state in ["pending", "partial", "unknown", "refused"] {
            assert!(obstacle(&recu("groupAdd", state), &kept).is_some(), "{state}");
        }
        assert_eq!(obstacle(&recu("groupAdd", "verified"), &[]), Some(LOST));
        // Un autre objet ou une autre opération ne valent pas ce reçu.
        assert_eq!(obstacle(&recu("groupRemove", "verified"), &kept), Some(LOST));
        let mut autre = recu("groupAdd", "verified");
        autre["id"] = json!("b");
        assert_eq!(obstacle(&autre, &kept), Some(LOST));
        // Un déplacement demande l’identité de l’unité de départ.
        let mut deplace = kept.clone();
        deplace[0]["request"] = demande("userMove");
        deplace[0]["request"]["destination"] = json!({"dn":"OU=C"});
        assert!(obstacle(&recu("userMove", "verified"), &deplace).is_some());
        deplace[0]["originId"] = json!("11111111-2222-4333-8444-555555555555");
        assert_eq!(obstacle(&recu("userMove", "verified"), &deplace), None);
    }

    #[test]
    fn deux_cents_etats_pendant_trente_jours_jamais_un_champ_technique() {
        crate::clock::remettre();
        assert!(keeps(&demande("directoryEdit")));
        let mut technique = demande("directoryEdit");
        technique["field"] = json!("employeeID");
        assert!(!keeps(&technique) && !keeps(&demande("passwordReset")));
        for n in 0..LIMIT + 3 {
            keep("A", &n.to_string(), &demande("groupAdd"), &Value::Null).unwrap();
        }
        let rows = load("A").unwrap();
        assert_eq!((rows.len(), &rows[0]["token"]), (LIMIT, &json!("3")));
        assert!(load("B").unwrap().is_empty());
        // Un fichier abîmé se dit illisible. Il ne passe pas pour une valeur jamais gardée.
        Coffre::profile().unwrap().write(Usage::Inverses, "C", &json!({"abîmé":1})).unwrap();
        for (owner, reason) in [("C", UNREAD), ("B", LOST)] {
            let mut rows = json!([recu("groupAdd", "verified")]);
            Directory::default().annotate(owner, &mut rows);
            assert_eq!(rows[0]["undo"]["why"], reason, "{owner}");
        }
        crate::clock::avancer(Duration::from_secs(LIFE as u64 + 1));
        assert!(load("A").unwrap().is_empty());
        crate::clock::remettre();
        // L’effacement général des données gardées l’emporte aussi.
        keep("A", TOKEN, &demande("groupAdd"), &Value::Null).unwrap();
        assert!(crate::releves::effacer().unwrap() >= 1);
        assert!(load("A").unwrap().is_empty());
    }
}
