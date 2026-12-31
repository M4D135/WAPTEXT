//! Dernière vue de la console, gardée pour la proposer au lancement suivant. Une recherche
//! peut nommer un poste : la vue reste donc dans le coffre du profil Windows, jamais dans
//! le fichier maître. Son format est fermé : un écran, ses filtres, son tri, sa position et
//! le menu. Une cible, des cases cochées, une saisie ou une confirmation n’y ont pas de place.
use crate::{
    clock,
    coffre::{Coffre, Usage},
    ops, releves, string,
};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;
/// Au-delà, la vue ne dit plus ce que le technicien faisait.
const JOURS: u8 = 30;
/// Une recherche peut coller une longue liste de noms.
const LIMITE: usize = 256 * 1024;
const INCONNUE: &str = "Vue non reconnue. Rien n’a été gardé.";

/// Vrai pour un objet qui n’a aucune clé hors de cette liste.
fn ferme(v: &Value, cles: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|o| o.keys().all(|k| cles.contains(&k.as_str())))
}
fn cle(v: &str) -> bool {
    (1..=40).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn tous(v: &Value, bon: impl Fn(&Value) -> bool) -> bool {
    v.is_null() || v.as_array().is_some_and(|l| l.iter().all(bon))
}
fn rang(v: &Value) -> bool {
    v.is_null() || v.as_u64().is_some_and(|n| n < 100_000_000)
}
fn reconnue(v: &Value) -> bool {
    ferme(v, &["page", "groups", "top", "list"])
        && cle(string(&v["page"]))
        && tous(&v["groups"], Value::is_string)
        && rang(&v["top"])
        && (v["list"].is_null() || liste(&v["list"]))
        && v.to_string().len() <= LIMITE
}
/// Recherche, filtres, tri et rang de la première ligne visible d’un tableau.
fn liste(v: &Value) -> bool {
    ferme(v, &["query", "fields", "columns", "sort", "row"])
        && v["query"].is_string()
        && v["fields"]
            .as_object()
            .is_some_and(|o| o.iter().all(|(k, v)| cle(k) && v.is_string()))
        && tous(&v["columns"], |c| {
            ferme(c, &["key", "join", "rules"])
                && cle(string(&c["key"]))
                && matches!(string(&c["join"]), "and" | "or")
                && !c["rules"].is_null()
                && tous(&c["rules"], |r| {
                    ferme(r, &["op", "value"]) && cle(string(&r["op"])) && r["value"].is_string()
                })
        })
        && (v["sort"].is_null() || tri(&v["sort"]))
        && rang(&v["row"])
}
fn tri(v: &Value) -> bool {
    ferme(v, &["key", "order"])
        && cle(string(&v["key"]))
        && matches!(v["order"].as_i64(), Some(1 | -1))
}

/// Heure à la minute, écrite comme celle d’un relevé.
fn maintenant() -> String {
    ops::stamp(clock::utc()) + ":00"
}
/// Garder cette vue à la place de la précédente. Le fichier change d’un seul coup : rien
/// n’attend ici l’autre fenêtre, qui écrit peut-être un relevé entier.
pub(crate) fn garder(serveur: &str, vue: &Value) -> Res<()> {
    if !reconnue(vue) {
        return Err(INCONNUE.into());
    }
    let contenu = json!({"server":serveur,"stamp":maintenant(),"view":vue});
    Coffre::profile()?
        .write(Usage::Reprise, "", &contenu)
        .map(drop)
}
pub(crate) fn oublier() -> Res<()> {
    Coffre::profile()?.erase(Usage::Reprise, "")
}
/// Vue à proposer au lancement, avec son heure. Vide quand il n’y a rien à reprendre. Une
/// vue d’un autre serveur reste où elle est : la prochaine la remplacera.
pub(crate) fn proposer(serveur: &str) -> Value {
    let lue = match Coffre::profile().and_then(|c| c.read(Usage::Reprise, "")) {
        Ok(Some(garde)) => garde.value,
        Ok(None) => return json!({}),
        Err(e) => return json!({"error":e}),
    };
    if !releves::valable(releves::heure(string(&lue["stamp"])), JOURS) {
        let _ = oublier();
        return json!({});
    }
    let meme = string(&lue["server"]).eq_ignore_ascii_case(serveur);
    if !meme || !reconnue(&lue["view"]) {
        return json!({});
    }
    json!({"view":lue["view"],"stamp":lue["stamp"],"server":lue["server"]})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        coffre::{
            essais::{abimer, bloquer},
            UNREADABLE,
        },
        controller::Controller,
        Launch,
    };
    use std::{path::Path, sync::atomic::AtomicU8, time::Duration};
    const SERVEUR: &str = "https://wapt.exemple.invalid";

    fn vue() -> Value {
        json!({"page":"Postes","groups":["Parc","Annuaire"],"top":12,"list":{
            "query":"PC-LAB|\"deux mots\"","fields":{"site":"Centre","status":"ERROR"},
            "columns":[{"key":"os","join":"and","rules":[{"op":"pattern","value":"*11*"},{"op":"filled","value":""}]},
                {"key":"ou","join":"or","rules":[{"op":"is","value":"OU=Est,DC=exemple"}]}],
            "sort":{"key":"contact","order":-1},"row":120}})
    }
    fn avec(chemin: &str, valeur: Value) -> Value {
        let mut v = vue();
        let (parent, nom) = chemin.rsplit_once('/').unwrap();
        v.pointer_mut(parent).unwrap()[nom] = valeur;
        v
    }

    #[test]
    fn la_vue_revient_telle_quelle_avec_son_heure() {
        assert_eq!(proposer(SERVEUR), json!({}));
        garder(SERVEUR, &json!({"page":"Terrain"})).unwrap();
        garder(SERVEUR, &vue()).unwrap();
        let p = proposer("HTTPS://WAPT.exemple.invalid");
        assert_eq!((&p["view"], &p["server"]), (&vue(), &json!(SERVEUR)));
        assert!(releves::heure(string(&p["stamp"])).is_some());
        oublier().unwrap();
        assert_eq!(proposer(SERVEUR), json!({}));
        oublier().unwrap();
    }

    #[test]
    fn rien_d_autre_qu_une_vue_ne_se_garde() {
        for faux in [
            Value::Null,
            json!({}),
            json!([1]),
            avec("/target", json!("PC-LAB-0001")),
            avec("/selected", json!(["PC-LAB-0001"])),
            avec("/list/checked", json!([3])),
            avec("/list/form", json!({"password":"x"})),
            avec("/list/sort/then", json!("name")),
            avec("/list/columns/0/uuid", json!("u-1")),
            avec("/page", json!("../profil")),
            avec("/page", json!("")),
            avec("/groups", json!([["Parc"]])),
            avec("/top", json!(-1)),
            avec("/list/row", json!("3")),
            avec("/list/query", json!(["a"])),
            avec("/list/query", json!("x".repeat(LIMITE))),
            avec("/list/fields", json!({"site":["Centre"]})),
            avec("/list/fields", json!({"site.code":"AA"})),
            avec("/list/fields", Value::Null),
            avec("/list/sort/order", json!(0)),
            avec("/list/words", json!(["x"])),
            avec("/list/columns", json!([{"key":"os","join":"and"}])),
            avec("/list/columns/0/join", json!("xor")),
        ] {
            assert_eq!(garder(SERVEUR, &faux).unwrap_err(), INCONNUE, "{faux}");
        }
        assert_eq!(proposer(SERVEUR), json!({}));
    }

    #[test]
    fn une_vue_ancienne_ou_d_un_autre_serveur_ne_se_propose_pas() {
        garder(SERVEUR, &vue()).unwrap();
        assert_eq!(proposer("https://autre.exemple.invalid"), json!({}));
        assert_eq!(proposer(""), json!({}));
        clock::avancer(Duration::from_secs(30 * 86_400));
        assert_eq!(proposer(SERVEUR)["view"], vue());
        clock::avancer(Duration::from_secs(86_400));
        assert_eq!(proposer(SERVEUR), json!({}));
        clock::remettre();
        // Elle est partie du PC, et ne revient pas avec l’horloge.
        assert_eq!(proposer(SERVEUR), json!({}));
        // Un contenu qui n’est pas une vue ne s’ouvre pas non plus.
        let coffre = Coffre::profile().unwrap();
        let faux =
            json!({"server":SERVEUR,"stamp":maintenant(),"view":{"page":"Postes","target":"PC-1"}});
        coffre.write(Usage::Reprise, "", &faux).unwrap();
        assert_eq!(proposer(SERVEUR), json!({}));
    }

    /// Du lancement à la coupure, avec un fichier maître fictif à côté du programme.
    #[test]
    fn la_vue_attend_le_lancement_suivant_et_part_avec_la_fonction() {
        let Some(dossier) = crate::master::dossier_portable(
            "reprise::tests::la_vue_attend_le_lancement_suivant_et_part_avec_la_fonction",
            r#"{"format":"WAPTEXT-Master-2","appearance":{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none"}}}"#,
        ) else {
            return;
        };
        crate::profile::save(SERVEUR, "").unwrap();
        fn dire(hote: &mut Controller, v: Value) -> Value {
            let (tx, _rx) = std::sync::mpsc::channel();
            serde_json::from_str(&hote.handle(v, &tx, &AtomicU8::new(0))).unwrap()
        }
        let ouvrir = || {
            let mut hote = Controller::new(Path::new("."), Launch::default());
            let r = dire(&mut hote, json!({"action":"Init"}));
            assert_eq!(r["ok"], true, "{r}");
            (hote, r["data"]["resume"].clone())
        };
        let retenir = || json!({"action":"LastView","view":vue()});
        let couper = |ids: Value| json!({"action":"SaveStyle","style":{"disabled":ids}});
        let (mut hote, offre) = ouvrir();
        assert_eq!(offre, json!({}));
        assert_eq!(dire(&mut hote, retenir())["ok"], true);
        let faux = json!({"action":"LastView","view":avec("/target", json!("PC-LAB-0001"))});
        assert_eq!(dire(&mut hote, faux)["error"], INCONNUE);
        let (mut hote, offre) = ouvrir();
        assert_eq!(
            (&offre["view"], &offre["server"]),
            (&vue(), &json!(SERVEUR))
        );
        // Une fenêtre en lecture seule retient aussi sa vue, qui n’écrit rien ailleurs.
        dire(&mut hote, json!({"action":"ReadOnly","on":true}));
        assert_eq!(dire(&mut hote, retenir())["ok"], true);
        let maitre = std::fs::read_to_string(dossier.join("WAPTEXT-Master.json")).unwrap();
        assert!(
            !maitre.contains("PC-LAB") && !maitre.contains("Centre"),
            "{maitre}"
        );
        // Coupée, la fonction ne propose et ne retient rien. La vue gardée est effacée.
        let r = dire(&mut hote, couper(json!(["resume"])));
        assert_eq!(r["ok"], true, "{r}");
        let refus = "Fonction désactivée dans la configuration.";
        assert_eq!(dire(&mut hote, retenir())["error"], refus);
        let (mut hote, offre) = ouvrir();
        assert_eq!(offre, json!({}));
        dire(&mut hote, couper(json!([])));
        assert_eq!(ouvrir().1, json!({}));
        // « Non merci » l’efface aussi.
        assert_eq!(dire(&mut hote, retenir())["ok"], true);
        let non = json!({"action":"LastView","forget":true});
        assert_eq!(dire(&mut hote, non)["ok"], true);
        assert_eq!(ouvrir().1, json!({}));
    }

    #[test]
    fn un_fichier_illisible_se_dit_puis_se_remplace() {
        abimer(Usage::Reprise, "");
        assert_eq!(proposer(SERVEUR), json!({"error":UNREADABLE}));
        garder(SERVEUR, &vue()).unwrap();
        assert_eq!(proposer(SERVEUR)["view"], vue());
        bloquer(true);
        assert!(garder(SERVEUR, &vue()).is_err());
        bloquer(false);
    }
}
