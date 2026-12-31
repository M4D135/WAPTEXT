//! Lectures d’un logiciel, d’un correctif ou d’une valeur d’audit sur tout le parc.
//! Un poste qui n’a jamais envoyé son inventaire n’y figure pas, sans autre signe.
use super::{lectures::texte, *};

const SANS_LIMITE: usize = 1000;

fn champs(l: &Value, noms: &[String]) -> Value {
    noms.iter().filter_map(|c| Some((c.clone(), l.get(c)?.clone()))).collect()
}
fn lus<'a>(e: &'a Etat, d: &'a Demande) -> impl Iterator<Item = &'a Poste> {
    e.postes.iter().filter(|p| d.acces.voit(p) && !p.fiche["status_hashes"].is_null())
}
/// Tous les noms connus du serveur, sans périmètre, triés et sans doublon.
pub(super) fn noms(e: &mut Etat, d: &Demande) -> Reponse {
    let cherche = d.champ("filter_string").unwrap_or_default().to_lowercase();
    let mut vus = BTreeMap::new();
    for l in e.postes.iter().flat_map(|p| &p.logiciels) {
        let (nom, cle) = (texte(&l["name"]), texte(&l["key"]));
        if [&nom, &cle].iter().any(|s| s.to_lowercase().contains(&cherche)) {
            vus.insert((nom, cle), ());
        }
    }
    let lignes = vus.into_keys().take(d.nombre("limit").unwrap_or(SANS_LIMITE)).map(|(nom, cle)| {
        json!({"key":cle,"original_name":nom,"normalized_name":null,"banned":null,"windows_update":null})
    });
    Reponse::ok(lignes.collect())
}
/// Une ligne par poste et par logiciel, au nom exact.
pub(super) fn installes(e: &mut Etat, d: &Demande) -> Reponse {
    let voulus = d.liste("normalizations_original_names");
    let mut lignes = vec![];
    for p in lus(e, d) {
        for l in p.logiciels.iter().filter(|l| voulus.iter().any(|n| l["name"] == **n)) {
            lignes.push(json!({"key":l["key"],"original_name":l["name"],"normalized_name":null,"banned":null,
                "windows_update":null,"name":l["name"],"version":l["version"],"uuid":p.uuid(),
                "computer_fqdn":p.fiche["computer_fqdn"],"host_status":p.fiche["host_status"],
                "reachable":if p.connecte{"OK"}else{"DISCONNECTED"}}));
        }
    }
    lignes.truncate(d.nombre("limit").unwrap_or(SANS_LIMITE));
    Reponse::ok(json!(lignes))
}
pub(super) fn correctifs(e: &mut Etat, d: &Demande) -> Reponse {
    let mut vus = BTreeMap::new();
    for l in e.postes.iter().flat_map(|p| &p.correctifs) {
        vus.entry(texte(&l["update_id"])).or_insert_with(|| champs(l, &d.liste("columns")));
    }
    Reponse::dire(vus.into_values().collect(), "Windows Updates")
}
pub(super) fn correctif(e: &mut Etat, d: &Demande) -> Reponse {
    let (voulus, colonnes) = (d.liste("wua_uuids"), d.liste("columns"));
    let lignes = lus(e, d).flat_map(|p| &p.correctifs);
    let lignes = lignes.filter(|l| voulus.iter().any(|u| l["update_id"] == **u));
    Reponse::ok(lignes.take(d.nombre("limit").unwrap_or(SANS_LIMITE)).map(|l| champs(l, &colonnes)).collect())
}
pub(super) fn audits(e: &mut Etat, d: &Demande) -> Reponse {
    let (uuids, cles, colonnes) = (d.liste("host_uuids"), d.liste("keys"), d.liste("columns"));
    let section = d.champ("section");
    let postes = e.postes.iter().filter(|p| d.acces.voit(p) && uuids.iter().any(|u| u == p.uuid()));
    let lignes = postes.flat_map(|p| p.audits.iter().map(move |a| (p, a))).filter(|(_, a)| {
        section.as_ref().is_none_or(|s| a["value_section"] == **s)
            && (cles.is_empty() || cles.iter().any(|c| a["value_key"] == **c))
    });
    let lignes = lignes.take(d.nombre("limit").unwrap_or(20_000)).map(|(p, a)| {
        let mut ligne = champs(a, &colonnes);
        ligne["host"] = json!(p.uuid());
        ligne
    });
    Reponse::ok(lignes.collect())
}
