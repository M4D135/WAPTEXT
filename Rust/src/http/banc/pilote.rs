//! Ordres du banc pour le serveur WAPT fictif. Le pilote de l’annuaire les reçoit
//! sous la forme `{"op":"wapt","ordre":"…"}` et les confie à ce module. Un constat
//! se lit toujours sur le serveur, jamais dans la page.
use super::{client, courant, installer, parc, taches::Etape, Etat, Genre, Panne};
use serde_json::{json, Value};
use std::{collections::BTreeMap, mem::take, path::Path, time::Duration};

/// Parc de `n` postes et client WAPT posé dans le dossier de l’essai.
pub(crate) fn preparer(n: usize, dossier: &Path) {
    installer(n);
    client::poser(dossier);
}
/// Les tâches suivent l’horloge que le pilote vient d’avancer.
pub(crate) fn avancer() {
    if let Some(banc) = courant() {
        banc.etat().avancer();
    }
}

fn genre(v: &Value) -> Genre {
    let msg = || v["msg"].as_str().unwrap_or("Erreur fictive").to_owned();
    match v["genre"].as_str().unwrap_or("") {
        "code" => Genre::Code(
            v["code"].as_u64().expect("code HTTP") as u16,
            v["attente"].as_str().map(str::to_owned),
        ),
        "illisible" => Genre::Illisible,
        "coupee" => Genre::Coupee,
        "perdue" => Genre::Perdue,
        "refus" => Genre::Refus(msg()),
        "lente" => Genre::Lente(Duration::from_millis(v["ms"].as_u64().expect("durée"))),
        "expiree" => Genre::Expiree,
        autre => panic!("panne inconnue : {autre}"),
    }
}
/// Ce que le serveur sait d’un poste.
fn poste(e: &Etat, rang: usize) -> Value {
    let p = &e.postes[rang];
    let paquets = p.paquets.iter().map(|x| {
        json!({"nom":x["package"],"version":x["version"],"etat":x["install_status"],"audit":x["last_audit_status"]})
    });
    json!({"uuid":p.uuid(),"nom":p.nom(),"dns":p.fiche["computer_fqdn"],"statut":p.fiche["host_status"],
        "audit":p.fiche["audit_status"],"connecte":p.connecte,"file":p.file.json(),
        "paquets":paquets.collect::<Vec<_>>()})
}
/// Les nombres du parc, comptés ici et non par la console.
fn compter(e: &Etat) -> Value {
    let mut groupes = BTreeMap::<&str, BTreeMap<String, usize>>::new();
    for p in &e.postes {
        for champ in ["host_status", "audit_status", "wapt_version", "computer_ad_ou"] {
            let valeur = p.fiche[champ].as_str().unwrap_or("").to_owned();
            *groupes.entry(champ).or_default().entry(valeur).or_default() += 1;
        }
    }
    json!({"total":e.postes.len(),"connectes":e.postes.iter().filter(|p| p.connecte).count(),
        "statuts":groupes["host_status"],"audits":groupes["audit_status"],
        "agents":groupes["wapt_version"],"unites":groupes["computer_ad_ou"],
        "jamais":e.postes.iter().filter(|p| p.fiche["last_inventory_on"].is_null()).count()})
}

pub(crate) fn ordre(v: &Value) -> Value {
    let banc = courant().expect("serveur WAPT fictif absent");
    let e = &mut *banc.etat();
    let texte = |cle: &str| v[cle].as_str().unwrap_or("").to_owned();
    let rang = |e: &Etat| {
        let cle = texte("poste");
        e.poste(&cle).unwrap_or_else(|| panic!("poste absent du serveur : {cle}"))
    };
    match texte("ordre").as_str() {
        // Pannes et session.
        "panne" => e.pannes.push(Panne {
            route: texte("route"),
            reste: v["fois"].as_u64().unwrap_or(1) as u32,
            genre: genre(v),
        }),
        "sansPanne" => e.pannes.clear(),
        "expirer" => e.expirer(),
        "version" => e.version = texte("version"),
        "signataire" => e.signataire = texte("compte"),
        "droits" => e.accorder(&texte("compte"), &v["droits"]),
        // Changements faits ailleurs que dans la console.
        "modifier" => {
            let r = rang(e);
            let fiche = e.postes[r].fiche.as_object_mut().expect("fiche");
            fiche.extend(v["champs"].as_object().expect("champs").clone());
        }
        "liaison" => {
            let r = rang(e);
            e.postes[r].connecte = v["present"] == true;
        }
        "publier" => {
            let plus = v.get("champs").cloned().unwrap_or(json!({}));
            e.depot.push(parc::version(&texte("nom"), &texte("nom"), &texte("version"), plus));
        }
        "retirer" => {
            let (nom, version) = (texte("nom"), texte("version"));
            e.depot.retain(|p| p["package"] != nom.as_str() || p["version"] != version.as_str());
        }
        // Tâches des agents.
        "echec" => {
            let r = rang(e);
            e.postes[r].echecs.push(texte("paquet"));
        }
        // Résultat d’audit déposé par l’agent pour un paquet déjà installé.
        "audit" => {
            let (r, paquet, quand) = (rang(e), texte("paquet"), json!(parc::date(crate::clock::utc())));
            for p in e.postes[r].paquets.iter_mut().filter(|p| p["package"] == paquet) {
                p["last_audit_status"] = v["etat"].clone();
                p["last_audit_on"] = quand.clone();
            }
        }
        "taches" => {
            let etape = match texte("etape").as_str() {
                "demarrer" => Etape::Demarrer,
                "finir" => Etape::Finir,
                "echouer" => Etape::Echouer,
                "annuler" => Etape::Annuler,
                autre => panic!("étape inconnue : {autre}"),
            };
            // Sans poste nommé, l’ordre vaut pour toutes les files.
            let rangs = if v["poste"].is_null() { (0..e.postes.len()).collect() } else { vec![rang(e)] };
            let quand = crate::clock::utc();
            return json!(rangs.into_iter().filter(|r| e.etape(*r, etape, quand)).count());
        }
        // Constats.
        "poste" => return poste(e, rang(e)),
        "compter" => return compter(e),
        "journal" => return json!(take(&mut e.journal)),
        "demandes" => return json!(take(&mut e.demandes)),
        "inconnues" => return json!(take(&mut e.inconnues)),
        "sessions" => return json!(e.sessions()),
        autre => panic!("ordre WAPT inconnu : {autre}"),
    }
    Value::Null
}
