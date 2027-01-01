//! Vues enregistrées de Postes : un nom, une recherche, une présentation de
//! tableau. Aucune ligne du relevé n’y entre. Elles partagent l’enregistrement
//! des filtres du tableau de bord, chacun gardant sa part.
//!
//! Une recherche peut citer un poste ou un compte. Ces vues restent donc dans
//! le profil Windows, même en mode portable, et ne partent dans aucun export.
use super::{storage, tables, valid, Data, Entry};
use serde_json::{json, Value};

const COUNT: usize = 20;
const TAKEN: usize = 100;
const NAME: usize = 60;
const QUERY: usize = 1000;
const INVALID: &str = "Vue de Postes invalide.";
const UNREADABLE: &str = "Vues enregistrées illisibles. Aucun changement enregistré.";
const FULL: &str = "Vingt vues au plus. Supprimez-en une avant d’en ajouter.";
/// Vues fournies avec l’application. La page en porte le libellé et la recherche.
const READY: &[&str] = &[
    "erreurs",
    "contact",
    "agent",
    "inventaire",
    "inventaire-ancien",
    "disque",
    "memoire",
    "age",
    "windowsupdate",
    "redemarrage",
    "ecarts",
    "support-depasse",
    "support-30j",
    "support-90j",
    "support-180j",
    "support-inconnu",
    "demarrage-15j",
    "demarrage-30j",
    "demarrage-60j",
];

fn name(v: &Value) -> Result<&str, String> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.trim() == *s && valid(s, NAME))
        .ok_or_else(|| INVALID.into())
}
fn same(v: &Value, name: &str) -> bool {
    v["name"]
        .as_str()
        .is_some_and(|n| n.to_lowercase() == name.to_lowercase())
}
fn view(v: &Value) -> Data {
    name(&v["name"])?;
    let known = v.as_object().is_some_and(|m| {
        m.keys()
            .all(|k| matches!(k.as_str(), "name" | "query" | "layout"))
    });
    let layout = v
        .get("layout")
        .is_none_or(|l| l.get("aside").is_none() && tables::layout(l));
    if !known || !layout || !v["query"].as_str().is_some_and(|q| valid(q, QUERY)) {
        return Err(INVALID.into());
    }
    Ok(v.clone())
}
fn list(v: &Value) -> Result<Vec<Value>, String> {
    let mut out: Vec<Value> = Vec::new();
    for item in v.as_array().ok_or(INVALID)? {
        let item = view(item)?;
        if out
            .iter()
            .any(|v| same(v, name(&item["name"]).unwrap_or("")))
        {
            return Err(INVALID.into());
        }
        out.push(item);
    }
    if out.len() > COUNT {
        return Err(FULL.into());
    }
    Ok(out)
}
/// Repère de la dernière vue employée : une vue fournie, ou une des siennes.
fn mark(v: &Value, views: &[Value]) -> Result<String, String> {
    let text = v.as_str().ok_or(INVALID)?;
    let good = match text.split_once(':') {
        None => text.is_empty(),
        Some(("livree", id)) => READY.contains(&id),
        Some(("perso", own)) => views.iter().any(|v| same(v, own)),
        Some(_) => false,
    };
    if good {
        Ok(text.into())
    } else {
        Err(INVALID.into())
    }
}
fn parse(stored: &Value) -> Result<(Vec<Value>, String), String> {
    let views = match stored.get("postes") {
        None => Vec::new(),
        Some(v) => list(v).map_err(|_| UNREADABLE)?,
    };
    let last = stored
        .get("last")
        .and_then(|v| mark(v, &views).ok())
        .unwrap_or_default();
    Ok((views, last))
}
fn open(text: Option<&str>) -> Data {
    match text.filter(|s| !s.is_empty()) {
        // Les filtres du modèle restent ceux du modèle : les écrire ici les figerait.
        None => Ok(json!({"views":crate::master::views(),"inherited":true})),
        Some(s) => serde_json::from_str::<Value>(s)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| UNREADABLE.into()),
    }
}

/// Filtres du tableau de bord déjà repris ici. Le fichier portable les contient encore :
/// une vue supprimée ne doit pas revenir au lancement suivant.
fn taken(stored: &Value) -> Vec<Value> {
    stored["taken"].as_array().cloned().unwrap_or_default()
}
fn reply(views: Vec<Value>, last: String, taken: Vec<Value>) -> Value {
    let mut out = json!({"list":views,"last":last});
    if !taken.is_empty() {
        out["taken"] = Value::Array(taken);
    }
    out
}

/// Les filtres du tableau de bord changent. Le reste demeure : les vues de Postes, et ce
/// qu’une version plus récente a pu ranger à côté.
pub(super) fn beside(previous: Option<&str>, views: &Value) -> Value {
    let mut next = open(previous).unwrap_or_else(|_| json!({}));
    if let Some(fields) = next.as_object_mut() {
        fields.remove("inherited");
    }
    next["views"] = views.clone();
    next
}
/// Vrai quand rien n’a encore été choisi pour le tableau de bord.
pub(super) fn inherited(stored: &Value) -> bool {
    stored["inherited"] == true
}

/// Au démarrage. Un enregistrement illisible se dit : il ne vaut pas « aucune vue ».
pub(super) fn load() -> Value {
    let read = || {
        let stored = open(storage::read(Entry::Views)?.as_deref())?;
        parse(&stored).map(|(views, last)| reply(views, last, taken(&stored)))
    };
    match read() {
        Ok(views) => views,
        Err(_) => json!({"list":[],"last":"","unreadable":true}),
    }
}

/// Une demande dit ce qui change, jamais la liste entière : une seconde fenêtre
/// ne peut pas effacer ce que la première vient d’ajouter.
fn change(previous: Option<&str>, request: &Value) -> Result<(Value, String), String> {
    let mut stored = open(previous)?;
    let (mut views, mut last) = parse(&stored)?;
    let fields = request
        .as_object()
        .filter(|m| {
            !m.is_empty()
                && m.keys()
                    .all(|k| matches!(k.as_str(), "put" | "over" | "adopt" | "remove" | "last"))
        })
        .ok_or(INVALID)?;
    let mut message = String::new();
    let mut known = taken(&stored);
    let put = match fields.get("adopt") {
        // Une reprise n’a lieu qu’une fois, même si la vue est supprimée ensuite.
        Some(from) => {
            let mut fresh = list(from)?;
            fresh.retain(|v| !known.contains(v));
            known.extend(fresh.iter().cloned());
            fresh
        }
        None => fields.get("put").map_or(Ok(Vec::new()), list)?,
    };
    if !put.is_empty() {
        let added = put;
        for item in &added {
            let own = name(&item["name"])?;
            match views.iter().position(|v| same(v, own)) {
                Some(i) if request["over"] == true => views[i] = item.clone(),
                // Déjà là. Une demande sans colonnes ne retire pas celles qui sont gardées.
                Some(i)
                    if views[i]["query"] == item["query"]
                        && item
                            .get("layout")
                            .is_none_or(|l| views[i].get("layout") == Some(l)) => {}
                Some(_) => return Err(format!("Une vue de Postes s’appelle déjà « {own} ».")),
                None => views.push(item.clone()),
            }
        }
        if views.len() > COUNT {
            return Err(FULL.into());
        }
        message = match added.as_slice() {
            [one] => format!(
                "Vue « {} » enregistrée dans votre profil Windows.",
                name(&one["name"])?
            ),
            _ => format!(
                "{} vues enregistrées dans votre profil Windows.",
                added.len()
            ),
        };
    }
    if let Some(gone) = fields.get("remove") {
        let gone = name(gone)?;
        views.retain(|v| !same(v, gone));
        message = format!("Vue « {gone} » supprimée.");
    }
    if let Some(v) = fields.get("last") {
        last = mark(v, &views)?;
    }
    stored["postes"] = Value::Array(views);
    // Une vue supprimée ne peut plus être proposée au prochain lancement.
    let (views, last) = parse(&json!({"postes":stored["postes"],"last":last}))?;
    stored["last"] = json!(last);
    known.drain(..known.len().saturating_sub(TAKEN));
    if !known.is_empty() {
        stored["taken"] = json!(known);
    }
    let mut reply = json!({"hostViews":reply(views, last, known)});
    if !message.is_empty() {
        reply["message"] = json!(message);
    }
    Ok((reply, stored.to_string()))
}
pub(super) fn save(request: &Value) -> Data {
    // Un fichier portable refusé ne redirige rien vers le profil Windows.
    crate::master::portable_for_save()?;
    let _guard = storage::lock(Entry::Views)?;
    let (reply, text) = change(storage::read(Entry::Views)?.as_deref(), request)?;
    storage::write(Entry::Views, &text)?;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agence() -> Value {
        json!({"name":"Mon agence","query":"site:AA statut:erreur",
            "layout":{"order":["name","site"],"hidden":["os"],"sort":{"key":"contact","order":-1},"group":"","size":50}})
    }
    fn put(previous: Option<&str>, v: Value) -> Result<(Value, String), String> {
        change(previous, &json!({"put":[v]}))
    }

    #[test]
    fn une_vue_se_garde_se_remplace_et_se_supprime_sans_toucher_aux_filtres() {
        let filters = json!([{"title":"Tableau","query":"","site":"","scope":"all","days":30,"status":"","version":""}]);
        let before = json!({"views":filters}).to_string();
        let (reply, text) = put(Some(&before), agence()).unwrap();
        assert_eq!(reply["hostViews"], json!({"list":[agence()],"last":""}));
        assert!(reply["message"]
            .as_str()
            .unwrap()
            .contains("« Mon agence »"));
        assert_eq!(
            super::super::decode(Entry::Views, Some(text.clone())).unwrap(),
            filters.as_array().unwrap().clone()
        );
        // Même nom, autre recherche : refus, sauf remplacement demandé.
        let other = json!({"name":"mon AGENCE","query":"site:BB"});
        assert!(put(Some(&text), other.clone())
            .unwrap_err()
            .contains("s’appelle déjà"));
        let (reply, over) = change(Some(&text), &json!({"put":[other],"over":true})).unwrap();
        assert_eq!(reply["hostViews"]["list"], json!([other]));
        // Reprendre une vue identique ne crée ni doublon ni refus, et garde ses colonnes.
        let bare = json!({"name":"Mon agence","query":"site:AA statut:erreur"});
        let (reply, _) = put(Some(&text), bare).unwrap();
        assert_eq!(reply["hostViews"]["list"], json!([agence()]));
        // Les filtres du tableau de bord changent, la vue reste, et l’inverse.
        let kept = beside(Some(&text), &json!([])).to_string();
        let (reply, _) = change(Some(&kept), &json!({"last":"perso:Mon agence"})).unwrap();
        assert_eq!(
            reply["hostViews"],
            json!({"list":[agence()],"last":"perso:Mon agence"})
        );
        assert!(
            reply.get("message").is_none(),
            "Retenir la dernière vue ne s’annonce pas"
        );
        let (reply, gone) = change(Some(&over), &json!({"remove":"Mon Agence"})).unwrap();
        assert_eq!(reply["hostViews"]["list"], json!([]));
        assert_eq!(
            serde_json::from_str::<Value>(&gone).unwrap()["views"],
            filters
        );
    }
    #[test]
    fn ce_qu_une_version_plus_recente_range_a_cote_reste() {
        let old = json!({"views":[{"title":"A"}],"postes":[agence()],"last":"perso:Mon agence","taken":[],"futur":{"n":1}});
        let mut expected = old.clone();
        expected["views"] = json!([]);
        assert_eq!(beside(Some(&old.to_string()), &json!([])), expected);
        for unreadable in [None, Some(""), Some("["), Some("[1]")] {
            assert_eq!(beside(unreadable, &json!([])), json!({"views":[]}));
        }
        // Une vue enregistrée ici garde aussi ce qu’elle ne connaît pas.
        let (_, text) = change(Some(&old.to_string()), &json!({"remove":"Mon agence"})).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["futur"], old["futur"]);
    }
    #[test]
    fn la_derniere_vue_existe_encore_ou_ne_se_propose_pas() {
        let (_, text) = put(None, agence()).unwrap();
        for bad in [
            "perso:Absente",
            "livree:inconnue",
            "autre:erreurs",
            "erreurs",
        ] {
            assert_eq!(
                change(Some(&text), &json!({"last":bad})).unwrap_err(),
                INVALID,
                "{bad}"
            );
        }
        for id in READY {
            let (reply, _) = change(Some(&text), &json!({"last":format!("livree:{id}")})).unwrap();
            assert_eq!(reply["hostViews"]["last"], format!("livree:{id}"));
        }
        let (_, text) = change(Some(&text), &json!({"last":"perso:Mon agence"})).unwrap();
        let (reply, text) = change(Some(&text), &json!({"remove":"Mon agence"})).unwrap();
        assert_eq!(reply["hostViews"], json!({"list":[],"last":""}));
        let (reply, _) = change(Some(&text), &json!({"last":""})).unwrap();
        assert_eq!(reply["hostViews"]["last"], "");
    }
    #[test]
    fn un_filtre_du_tableau_de_bord_ne_se_reprend_qu_une_fois() {
        let filtre = json!({"name":"Hors ligne","query":"connexion:hors-ligne"});
        let adopt = |previous: &str| change(Some(previous), &json!({"adopt":[filtre]})).unwrap();
        let (reply, text) = adopt("");
        assert_eq!(reply["hostViews"]["list"], json!([filtre]));
        assert_eq!(reply["hostViews"]["taken"], json!([filtre]));
        assert!(reply["message"]
            .as_str()
            .unwrap()
            .contains("« Hors ligne »"));
        // Supprimée, elle ne revient pas : le fichier portable contient encore le filtre.
        let (_, text) = change(Some(&text), &json!({"remove":"Hors ligne"})).unwrap();
        let (reply, text) = adopt(&text);
        assert_eq!(reply["hostViews"]["list"], json!([]));
        assert!(
            reply.get("message").is_none(),
            "Rien de repris, rien à dire"
        );
        // Les filtres changent sans oublier la reprise. Une demande directe reste possible.
        let kept = beside(Some(&text), &json!([])).to_string();
        assert_eq!(adopt(&kept).0["hostViews"]["list"], json!([]));
        assert_eq!(
            put(Some(&kept), filtre.clone()).unwrap().0["hostViews"]["list"],
            json!([filtre])
        );
        // Le même nom avec une autre recherche est un autre filtre.
        let autre = json!({"name":"Hors ligne","query":"connexion:inconnu"});
        let (reply, _) = change(Some(&kept), &json!({"adopt":[autre]})).unwrap();
        assert_eq!(reply["hostViews"]["list"], json!([autre]));
    }
    #[test]
    fn le_modele_garde_ses_filtres_tant_que_personne_n_en_choisit() {
        let (_, text) = put(None, agence()).unwrap();
        let stored: Value = serde_json::from_str(&text).unwrap();
        assert!(inherited(&stored));
        // Une version antérieure lit toujours une liste de filtres.
        assert!(stored["views"].is_array());
        let chosen = beside(Some(&text), &json!([]));
        assert!(!inherited(&chosen));
        assert_eq!(chosen["postes"], json!([agence()]));
    }
    #[test]
    fn un_champ_d_une_version_plus_recente_reste_range() {
        let stored = json!({"views":[],"postes":[agence()],"plusTard":{"a":1}}).to_string();
        let kept = beside(Some(&stored), &json!([]));
        assert_eq!(kept["plusTard"], json!({"a":1}));
        assert_eq!(kept["postes"], json!([agence()]));
        let (_, text) = put(Some(&stored), json!({"name":"Autre","query":""})).unwrap();
        let text: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(text["plusTard"], json!({"a":1}));
    }
    #[test]
    fn rien_d_autre_que_la_recherche_et_les_colonnes_n_entre() {
        for bad in [
            json!(null),
            json!({}),
            json!({"name":"","query":""}),
            json!({"name":" Agence","query":""}),
            json!({"name":"a\nb","query":""}),
            json!({"name":"x".repeat(61),"query":""}),
            json!({"name":"Agence"}),
            json!({"name":"Agence","query":3}),
            json!({"name":"Agence","query":"x".repeat(1001)}),
            json!({"name":"Agence","query":"","rows":["PC01"]}),
            json!({"name":"Agence","query":"","layout":{"rows":["PC01"]}}),
            json!({"name":"Agence","query":"","layout":{"aside":{"width":300,"open":true}}}),
        ] {
            assert!(put(None, bad.clone()).is_err(), "{bad}");
        }
        for bad in [
            json!({}),
            json!([]),
            json!({"list":[]}),
            json!({"put":[agence()],"rows":[]}),
        ] {
            assert_eq!(change(None, &bad).unwrap_err(), INVALID, "{bad}");
        }
        assert!(change(None, &json!({"put":[agence(),agence()]})).is_err());
        let many = |n: usize| {
            (0..n)
                .map(|i| json!({"name":format!("Vue {i}"),"query":""}))
                .collect::<Vec<_>>()
        };
        let (_, text) = change(None, &json!({"put":many(20)})).unwrap();
        assert_eq!(put(Some(&text), agence()).unwrap_err(), FULL);
        assert_eq!(change(None, &json!({"put":many(21)})).unwrap_err(), FULL);
    }
    #[test]
    fn un_enregistrement_illisible_n_est_ni_vide_ni_ecrase() {
        for bad in ["{", "[]", "3", r#"{"views":[],"postes":[{"name":""}]}"#] {
            assert_eq!(put(Some(bad), agence()).unwrap_err(), UNREADABLE, "{bad}");
        }
        assert!(
            save(&json!({"put":[agence()]})).is_err(),
            "Hors de Windows, rien ne s’écrit"
        );
        assert_eq!(load(), json!({"list":[],"last":""}));
    }
}
