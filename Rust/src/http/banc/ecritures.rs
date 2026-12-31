//! Écritures reçues par le serveur. Chacune est déjà au journal quand sa fonction
//! commence : un essai prouve ainsi ce qui est parti, même si la réponse se perd.
use super::*;

/// Modifier les droits. `_update_status` vaut 1 pour une modification, 2 pour un
/// ajout et 3 pour un retrait. La réponse donne le nombre de lignes par numéro.
pub(super) fn droits(e: &mut Etat, d: &Demande) -> Reponse {
    let Some(lignes) = d.corps.as_array() else {
        return Reponse::exception("exception", "No data supplied");
    };
    let mut bilan = json!({});
    for ligne in lignes {
        let mut ligne = ligne.clone();
        let sens = ligne.as_object_mut().and_then(|l| l.remove("_update_status"));
        let id = ligne["id"].clone();
        let rang = e.droits.iter().position(|r| r["id"] == id);
        let fait = match (sens.and_then(|s| s.as_u64()), rang) {
            (Some(1), Some(r)) => {
                let (ancienne, nouvelle) = (e.droits[r].as_object_mut(), ligne.as_object());
                ancienne.expect("compte").extend(nouvelle.expect("ligne").clone());
                1
            }
            (Some(2), _) => {
                e.droits.push(ligne);
                1
            }
            (Some(3), Some(r)) => {
                e.droits.remove(r);
                1
            }
            (Some(1 | 3), None) => 0,
            _ => return Reponse::exception("keyerror", "'_update_status'"),
        };
        bilan[id.to_string()] = json!(fait);
    }
    // Les droits d’une session ouverte restent ceux de sa connexion.
    Reponse::ok(bilan)
}
/// Fiches de réinstallation. Un numéro négatif désigne une fiche à créer.
pub(super) fn images(e: &mut Etat, d: &Demande) -> Reponse {
    let Some(lignes) = d.corps.as_array() else {
        return Reponse::exception("exception", "No data supplied");
    };
    let mut bilan = json!({});
    for ligne in lignes {
        let Some(id) = ligne["id"].as_i64() else {
            return Reponse::exception("keyerror", "'id'");
        };
        if id < 0 {
            let mut fiche = lectures::fiche_image(e.images.postes.len() as i64 + 1);
            let nouvelle = fiche["id"].clone();
            fiche.as_object_mut().expect("fiche").extend(ligne.as_object().expect("ligne").clone());
            fiche["id"] = nouvelle.clone();
            e.images.postes.push(fiche);
            bilan[id.to_string()] = nouvelle;
        } else if let Some(fiche) = e.images.postes.iter_mut().find(|f| f["id"] == id) {
            fiche.as_object_mut().expect("fiche").extend(ligne.as_object().expect("ligne").clone());
            bilan[id.to_string()] = json!(id);
        }
    }
    Reponse::ok(bilan)
}
/// Postes visés que ce compte peut atteindre.
fn vises(e: &Etat, d: &Demande, champ: &str) -> Vec<(String, Option<usize>)> {
    let atteint = |u: &str| e.postes.iter().position(|p| p.uuid() == u && d.acces.voit(p));
    d.liste(champ).into_iter().map(|u| (u.clone(), atteint(&u))).collect()
}
/// Réveil par le serveur. La réponse liste les adresses, pas les postes démarrés.
pub(super) fn reveil(e: &mut Etat, d: &Demande) -> Reponse {
    let vises = vises(e, d, "uuids");
    let macs = vises.iter().filter_map(|(_, r)| e.postes[(*r)?].fiche["mac_addresses"].as_array());
    let macs = macs.flatten().cloned().collect::<Vec<_>>();
    let msg = format!("Wakeonlan packets sent to {} machines", vises.len());
    Reponse::dire(json!(macs), &msg)
}
/// Demande relayée à l’agent : un poste sans liaison revient dans les erreurs.
fn relayer(e: &mut Etat, d: &Demande, agir: impl Fn(&mut Etat, usize) -> Value) -> Reponse {
    let mut bilan = json!({"success":[],"errors":[]});
    for (uuid, rang) in vises(e, d, "uuid") {
        let (cle, ligne) = match rang.filter(|r| e.postes[*r].connecte) {
            Some(r) => ("success", json!({"uuid":uuid,"msg":"","result":agir(e, r)})),
            None => ("errors", json!({"uuid":uuid,"msg":format!("Host {uuid} is not registered or not connected wia websockets")})),
        };
        bilan[cle].as_array_mut().expect("bilan").push(ligne);
    }
    Reponse::ok(bilan)
}
pub(super) fn recherche(e: &mut Etat, d: &Demande) -> Reponse {
    relayer(e, d, |e, r| json!({"id":e.demander(r, "trigger_waptwua_scan", ""),"success":true}))
}
/// Action signée relayée à l’agent. Le serveur ne relit pas la réponse de l’agent : liste vide,
/// et le message seul dit s’il a transmis. L’agent annule les numéros reçus, sans autre réponse.
pub(super) fn action(e: &mut Etat, d: &Demande) -> Reponse {
    if d.corps["signature"].as_str().is_none_or(str::is_empty) {
        return Reponse::exception("ewaptbadsignature", "Action is not signed, not relayed");
    }
    let rang = vises(e, d, "uuid").into_iter().find_map(|(_, r)| r).filter(|r| e.postes[*r].connecte);
    if let (Some(r), "trigger_cancel_tasks") = (rang, d.corps["action"].as_str().unwrap_or("")) {
        for id in d.corps["id"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            e.annuler(r, id);
        }
    }
    Reponse::dire(json!([]), if rang.is_some() && d.corps["notify_server"] == true { "Actions launched: 1 " } else { "" })
}
pub(super) fn retrait(e: &mut Etat, d: &Demande) -> Reponse {
    if d.corps["uuids"].is_null() {
        return Reponse::exception("exception", "Uuids list not provided");
    }
    let vises = vises(e, d, "uuids").into_iter().filter(|(_, r)| r.is_some()).map(|(u, _)| u);
    let vises = vises.collect::<Vec<_>>();
    let mut bilan = json!({"files":[],"records":[]});
    if d.oui("delete_packages") {
        let lignes = vises.iter().map(|u| json!({"uuid":u})).collect::<Vec<_>>();
        bilan["records"] = json!(lignes);
    }
    if d.oui("delete_inventory") {
        e.postes.retain(|p| !vises.iter().any(|u| u == p.uuid()));
    }
    Reponse::dire(bilan, &format!("{} hosts removed from DB", vises.len()))
}
