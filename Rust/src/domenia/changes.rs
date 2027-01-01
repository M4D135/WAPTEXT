//! Tableau avant et après d’une écriture, montré avant l’accord. Il reprend la
//! demande que le contrôleur a validée. La page n’y ajoute et n’y devine rien.
use super::{field, relations::plain};
use crate::{
    directory::{account_edit as edits, group_lifecycle, recovery, split_dn},
    studio::escape as e,
};
use serde_json::{json, Value};
use std::fmt::Write as _;
use time::OffsetDateTime;

const UNREAD: &str = "Tableau avant et après incomplet. Confirmation refusée.";
/// Une valeur vide peut aussi être une valeur que le compte ne voit pas.
const NONE: &str = "Aucune valeur visible";
const NEW: &str = "–";

fn row(label: &str, before: &str, after: &str) -> Value {
    json!({"label":label,"before":before,"after":after})
}
/// Nom lisible d’abord, chemin complet ensuite.
fn place(dn: &str) -> String {
    let name = split_dn(dn).and_then(|(rdn, _)| plain(rdn.split_once('=')?.1));
    name.map_or_else(|| dn.to_owned(), |name| format!("{name}\n{dn}"))
}
fn parent(dn: &str) -> Result<String, String> {
    split_dn(dn).map(|(_, parent)| place(parent)).ok_or_else(|| UNREAD.into())
}

/// Une ligne au moins par écriture d’annuaire. Une opération inconnue ou une
/// valeur d’origine illisible interdit la confirmation.
pub(crate) fn account(request: &Value) -> Result<Vec<Value>, String> {
    let object = &request["object"];
    let (name, dn) = (field(object, "name"), field(object, "dn"));
    let (value, clear) = (field(request, "value"), request["clear"] == true);
    let before = field(&request["snapshot"], "before");
    let one = |label: &str, before: &str, after: &str| vec![row(label, before, after)];
    let rows = match field(request, "operation") {
        "accountEnable" => one("État du compte", "Désactivé", "Actif"),
        "accountDisable" => one("État du compte", "Actif", "Désactivé"),
        "accountUnlock" => {
            let since = recovery::locked_since(object).ok_or(UNREAD)?;
            one("Verrouillage", &format!("Verrouillé depuis le {since}"), "Levé")
        }
        op @ ("groupAdd" | "groupRemove") => {
            let label = format!("Membre direct de « {} »", field(&request["group"], "name"));
            if op == "groupAdd" {
                one(&label, "Non", "Oui")
            } else {
                one(&label, "Oui", "Non")
            }
        }
        "userMove" | "groupMove" => {
            let destination = place(field(&request["destination"], "dn"));
            let mut rows = one("Unité", &parent(dn)?, &destination);
            if !value.is_empty() {
                rows.push(row("Nom commun", name, value));
            }
            rows
        }
        "accountHarden" => edits::passages(value)?
            .iter()
            .map(|(title, from, to)| row(title, from, to))
            .collect(),
        "accountEnforceExpiry" => one("Mot de passe sans échéance", "Oui", "Non"),
        "accountExpiry" => {
            let next = if clear {
                "0".into()
            } else {
                edits::expiry(value, OffsetDateTime::now_utc())?
            };
            one(
                "Expiration du compte",
                &edits::display_expiry(before)?,
                &edits::display_expiry(&next)?,
            )
        }
        "accountForceChange" => vec![
            row("Mot de passe à changer à la prochaine ouverture de session", "Non", "Oui"),
            row("Date du mot de passe actuel", &edits::display_expiry(before)?, "Effacée"),
        ],
        "directoryEdit" => {
            let label = edits::label(field(request, "field")).ok_or(UNREAD)?;
            // Un responsable est un lien : son nom d’abord, son chemin ensuite.
            let link = field(&request["snapshot"], "link");
            let shown = |text: &str| {
                if matches!(field(request, "field"), "manager" | "managedBy") {
                    place(text)
                } else {
                    text.to_owned()
                }
            };
            let old = if before.is_empty() { NONE.into() } else { shown(before) };
            let new = match (clear, link) {
                (true, _) => "Champ effacé".into(),
                (_, "") => value.to_owned(),
                (_, link) => shown(link),
            };
            one(label, &old, &new)
        }
        "ouCreate" => {
            let mut rows = one("Unité", "Absente", &place(&edits::unit_dn(name, dn)));
            if !value.is_empty() {
                rows.push(row("Description", NEW, value));
            }
            for (key, label, ..) in edits::address_fields() {
                let text = field(&request["address"], key);
                if !text.is_empty() {
                    rows.push(row(label, NEW, text));
                }
            }
            rows
        }
        "ouDelete" => one("Unité", &place(dn), "Supprimée"),
        "leafDelete" => match field(object, "kind") {
            "ou" => one("Unité", &place(dn), "Supprimée"),
            "computer" => one("Compte du poste", &place(dn), "Supprimé"),
            "user" => one("Compte utilisateur", &place(dn), "Supprimé"),
            _ => return Err(UNREAD.into()),
        },
        "recycleRestore" => {
            let dest = field(&request["destination"], "dn");
            let kind = field(object, "kind");
            let label = match kind {
                "ou" => "Unité",
                "group" => "Groupe",
                "computer" => "Compte du poste",
                _ => "Compte utilisateur",
            };
            one(label, "Dans la corbeille", &place(&crate::directory::recycle::path(kind, name, dest)))
        }
        "groupDelete" => one("Groupe", &place(dn), "Supprimé"),
        "groupCreate" => {
            let kind = object["groupType"].as_i64().and_then(|n| i32::try_from(n).ok());
            let kind = kind.and_then(group_lifecycle::group_label).ok_or(UNREAD)?;
            let mut rows = vec![row("Groupe", "Absent", &place(dn)), row("Type", NEW, &kind)];
            if !field(object, "description").is_empty() {
                rows.push(row("Description", NEW, field(object, "description")));
            }
            rows
        }
        "accountCreate" => {
            let mut rows = vec![
                row("Compte", "Absent", &place(dn)),
                row("Identifiant Windows", NEW, field(object, "account")),
                row("Nom de connexion", NEW, field(object, "upn")),
                row("État", NEW, "Désactivé, sans mot de passe ni groupe"),
            ];
            for (key, label, ..) in crate::directory::arrival::copied() {
                let value = field(&object["fields"], key);
                if !value.is_empty() {
                    let value = if key == "manager" { place(value) } else { value.into() };
                    rows.push(row(label, NEW, &value));
                }
            }
            rows
        }
        "passwordChange" | "passwordReset" => {
            one("Mot de passe", "Jamais lu", "Celui saisi dans la fenêtre Windows")
        }
        _ => return Err(UNREAD.into()),
    };
    let blank = |r: &Value| ["label", "before", "after"].iter().any(|k| field(r, k).is_empty());
    if rows.is_empty() || rows.iter().any(blank) {
        return Err(UNREAD.into());
    }
    Ok(rows)
}

/// Nom et unité d’un poste, d’après le plan calculé par l’annuaire.
pub(crate) fn machine(target: &str, plan: &Value) -> Result<Vec<Value>, String> {
    let next = field(plan, "NewName");
    let mut rows = vec![];
    if !next.is_empty() {
        rows.push(row("Nom du poste", target, next));
    }
    if next.is_empty() || plan["MoveAfterRename"] == true {
        let destination = place(field(plan, "TargetDN"));
        rows.push(row("Unité", &parent(field(plan, "CurrentDN"))?, &destination));
    }
    Ok(rows)
}

pub(super) fn table(rows: &[Value]) -> String {
    let mut out = String::from(
        r#"<div class="ws-scroll"><table class="wx-changes"><thead><tr><th scope="col">Élément</th><th scope="col">Avant</th><th scope="col">Après</th></tr></thead><tbody>"#,
    );
    for r in rows {
        let _ = write!(
            out,
            r#"<tr><th scope="row">{}</th><td>{}</td><td>{}</td></tr>"#,
            e(field(r, "label")),
            e(field(r, "before")),
            e(field(r, "after"))
        );
    }
    out + "</tbody></table></div>"
}

#[cfg(test)]
mod tests {
    use super::*;
    const DN: &str = "CN=Camille Exemple,OU=Achats\\, export,OU=Comptes,DC=exemple,DC=test";
    const THERE: &str = "OU=\u{c9}tudes,OU=Comptes,DC=exemple,DC=test";
    /// 30/12/2026 à 08 h 12 UTC.
    const AT: &str = "134430919200000000";

    fn edit(op: &str, value: &str, clear: bool, before: &str) -> Value {
        json!({"operation":op,"value":value,"clear":clear,"snapshot":{"before":before,"link":""},
            "object":{"kind":"user","name":"Camille Exemple","account":"c.exemple","dn":DN}})
    }
    fn lines(request: &Value) -> Vec<[String; 3]> {
        let text = |r: &Value| ["label", "before", "after"].map(|k| r[k].as_str().unwrap().to_owned());
        account(request).unwrap().iter().map(text).collect()
    }
    fn line(request: &Value) -> [String; 3] {
        let mut all = lines(request);
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }

    #[test]
    fn chaque_ecriture_d_annuaire_a_son_avant_et_son_apres() {
        for op in crate::effects::ACCOUNT {
            let mut request = edit(op, "", false, AT);
            request["group"] = json!({"name":"Accès compta"});
            request["destination"] = json!({"dn":THERE});
            request["object"]["groupType"] = json!(i32::MIN | 2);
            request["object"]["locked"] = json!(true);
            request["object"]["lockout"] = json!(AT);
            match op {
                "accountCreate" => request["object"]["upn"] = json!("c.exemple@exemple.test"),
                "accountHarden" => request["value"] = json!("required"),
                "accountExpiry" => request["value"] = json!("2090-06-30"),
                "directoryEdit" => {
                    request["field"] = json!("title");
                    request["value"] = json!("Acheteuse");
                }
                _ => (),
            }
            for [label, before, after] in lines(&request) {
                assert!(!label.is_empty() && !before.is_empty() && before != after, "{op} {label}");
            }
        }
        for op in ["", "operationInconnue", "Move"] {
            assert_eq!(account(&edit(op, "", false, AT)).unwrap_err(), UNREAD);
        }
    }
    #[test]
    fn une_valeur_d_origine_illisible_interdit_la_confirmation() {
        for op in ["accountExpiry", "accountForceChange"] {
            for before in ["", "hier", "-1"] {
                assert!(account(&edit(op, "", true, before)).is_err(), "{op} {before}");
            }
        }
        // Compte dit verrouillé sans date, champ inconnu, unité d’origine absente.
        assert!(account(&edit("accountUnlock", "", false, "")).is_err());
        let mut request = edit("directoryEdit", "x", false, "");
        assert!(account(&request).is_err());
        request["field"] = json!("title");
        assert!(account(&request).is_ok());
        let mut request = edit("userMove", "", false, "");
        request["object"]["dn"] = json!("illisible");
        assert!(account(&request).is_err());
        request = edit("groupCreate", "", false, "");
        request["object"]["groupType"] = json!(0);
        assert!(account(&request).is_err());
    }
    #[test]
    fn les_valeurs_viennent_de_la_demande_validee() {
        let mut request = edit("directoryEdit", "Acheteuse", false, "");
        request["field"] = json!("title");
        assert_eq!(line(&request)[1..], [NONE, "Acheteuse"]);
        request = edit("directoryEdit", "", true, "Acheteur");
        request["field"] = json!("title");
        assert_eq!(line(&request)[1..], ["Acheteur", "Champ effacé"]);
        // Un responsable se lit par son nom, et son chemin reste affiché.
        request = edit("directoryEdit", "m.relais", false, DN);
        request["field"] = json!("manager");
        request["snapshot"]["link"] = json!(format!("CN=Morgan Relais,{THERE}"));
        assert_eq!(line(&request)[1..], [format!("Camille Exemple\n{DN}"), format!("Morgan Relais\nCN=Morgan Relais,{THERE}")]);

        request = edit("userMove", "Camille Exemple 2", false, "");
        request["destination"] = json!({"dn":THERE});
        let [unit, name] = &lines(&request)[..] else { panic!() };
        assert!(unit[1].starts_with("Achats, export\nOU=Achats") && unit[2].starts_with("Études\nOU="));
        assert_eq!(name[1..], ["Camille Exemple", "Camille Exemple 2"]);

        assert_eq!(line(&edit("accountExpiry", "", true, AT))[1..], ["30/12/2026 à 08 h 12 UTC", "Sans échéance"]);
        assert_eq!(line(&edit("accountExpiry", "2090-06-30", false, "0"))[1..], ["Sans échéance", "01/07/2090 à 00 h 00 UTC"]);
        assert_eq!(lines(&edit("accountForceChange", "", false, AT))[1][1..], ["30/12/2026 à 08 h 12 UTC", "Effacée"]);
        let options = lines(&edit("accountHarden", "sensitive,required", false, "544"));
        assert_eq!(options, [["Compte sensible, non délégable", "Non", "Oui"], ["Mot de passe facultatif", "Oui", "Non"]].map(|r| r.map(String::from)));
    }
    #[test]
    fn une_creation_montre_tout_ce_qui_sera_ecrit() {
        let mut request = edit("ouCreate", "Équipe fictive", false, "");
        request["object"] = json!({"kind":"ou","name":"Achats, export","account":"","dn":THERE});
        request["address"] = json!({"city":"Ville","postal":"00000"});
        let rows = lines(&request);
        assert_eq!(rows[0][1..], ["Absente".to_owned(), format!("Achats, export\nOU=Achats\\, export,{THERE}")]);
        let rest: Vec<_> = rows[1..].iter().map(|r| r[2].as_str()).collect();
        assert!(rest.len() == 3 && ["Équipe fictive", "Ville", "00000"].iter().all(|v| rest.contains(v)), "{rest:?}");
        request = json!({"operation":"groupCreate","object":{"kind":"group","name":"G","dn":format!("CN=G,{THERE}"),
            "groupType":i32::MIN | 2,"description":"Accès"}});
        let rows = lines(&request);
        assert_eq!((rows.len(), rows[1][2].as_str(), rows[2][2].as_str()), (3, "Sécurité · portée globale", "Accès"));
    }
    #[test]
    fn un_poste_montre_son_nom_puis_son_unite() {
        let plan = |name: &str, follow| json!({"CurrentDN":format!("CN=PC-01,OU=A,{THERE}"),"TargetDN":format!("OU=B,{THERE}"),"NewName":name,"MoveAfterRename":follow});
        let labels = |plan: &Value| machine("PC-01", plan).unwrap().iter().map(|r| r["label"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        assert_eq!(labels(&plan("", false)), ["Unité"]);
        assert_eq!(labels(&plan("PC-02", false)), ["Nom du poste"]);
        assert_eq!(labels(&plan("PC-02", true)), ["Nom du poste", "Unité"]);
        let rows = machine("PC-01", &plan("PC-02", true)).unwrap();
        assert_eq!((&rows[0]["before"], &rows[0]["after"]), (&json!("PC-01"), &json!("PC-02")));
        assert!(rows[1]["before"].as_str().unwrap().starts_with("A\n") && rows[1]["after"].as_str().unwrap().starts_with("B\n"));
        assert!(machine("PC-01", &json!({"TargetDN":THERE})).is_err());
    }
    #[test]
    fn le_tableau_echappe_les_valeurs() {
        let html = table(&[row("<b>", "\"x\"", "a & b")]);
        assert!(html.contains("&lt;b&gt;") && html.contains("a &amp; b") && !html.contains("<b>"));
    }
}
