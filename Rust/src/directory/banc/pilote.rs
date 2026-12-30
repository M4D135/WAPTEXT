//! Pilote de la recette d’interface. `Tests/test-recette-ad.js` lance cet
//! essai dans un processus à part et relie sa page à ces deux flux. Un message
//! de la page suit les fonctions de la fenêtre livrée. Un ordre du banc prépare
//! ou relit l’annuaire fictif, sans passer par la console.
use super::{
    annuaire::{self, Annuaire, Panne},
    domaine, fichiers, wldap,
};
use crate::{controller::Controller, Launch, END};
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::AtomicU8,
        mpsc::{channel, RecvTimeoutError},
        Arc,
    },
    time::Duration,
};

fn texte<'a>(v: &'a Value, cle: &str) -> &'a str {
    v[cle].as_str().unwrap_or("")
}
/// Changement fait par un autre opérateur, directement dans l’annuaire.
fn changer(a: &mut Annuaire, v: &Value) {
    let dn = texte(v, "dn");
    match texte(v, "op") {
        "poser" => {
            let rows = v["valeurs"].as_array().expect("valeurs");
            let rows = rows.iter().map(|v| v.as_str().expect("texte")).collect::<Vec<_>>();
            a.poser(dn, texte(v, "attribut"), &rows);
        }
        "membre" => a.membre(dn, texte(v, "objet"), v["present"] == true),
        "creer" => {
            let parent = a.trouver(dn).expect("parent");
            a.creer(parent, "OU", texte(v, "nom"), "organizationalUnit");
        }
        "joignable" => {
            let nom = texte(v, "controleur");
            let c = a.controleurs.iter_mut().find(|c| c.nom == nom);
            c.expect("contrôleur").joignable = v["present"] == true;
        }
        autre => panic!("changement inconnu : {autre}"),
    }
}
/// Constats faits hors de la console.
fn constater(v: &Value) -> Value {
    annuaire::avec(|a| match texte(v, "op") {
        "constat" => json!(a.constat(texte(v, "dn"), texte(v, "attribut"))),
        "guid" => json!(a
            .trouver(texte(v, "dn"))
            .map(crate::directory::browse::guid)),
        "photo" => a.photographie(),
        "ecritures" => json!(std::mem::take(&mut a.ecritures)),
        "controleurs" => json!(a
            .controleurs
            .iter()
            .map(|c| json!({"nom":c.nom,"services":c.services,"voisins":c.voisins}))
            .collect::<Vec<_>>()),
        _ => Value::Null,
    })
}
fn ordre(v: &Value, console: &mut Controller<'static>) -> Value {
    match texte(v, "op") {
        "rouvrir" => *console = ouvrir(),
        // La fenêtre contrôle ses échéances toutes les demi-secondes.
        "patienter" => {
            for _ in 0..v["minutes"].as_u64().expect("minutes") {
                crate::clock::avancer(Duration::from_secs(60));
                console.expire();
            }
        }
        // Fenêtre fermée : le temps passe sans aucun contrôle.
        "avancer" => {
            crate::clock::avancer(Duration::from_secs(60 * v["minutes"].as_u64().unwrap()))
        }
        "fichier" => fichiers::choisir(v["chemin"].as_str().map(PathBuf::from)),
        "masquer" => domaine::masquer(texte(v, "dn"), texte(v, "attribut")),
        "refuserEcriture" => domaine::refuser_ecriture(texte(v, "dn"), texte(v, "attribut")),
        "retirerDelegation" => domaine::retirer_delegation(texte(v, "dn")),
        // Au moment précis de la prochaine écriture.
        "avantEcriture" => {
            let suite = v["suite"].clone();
            let panne = Panne::Avant(Box::new(move |a| changer(a, &suite)));
            annuaire::avec(|a| a.pannes.push_back(panne));
        }
        "reponsePerdue" => annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81))),
        "copies" => return json!(crate::directory::desk::copies_locales()),
        "constat" | "guid" | "photo" | "ecritures" | "controleurs" => return constater(v),
        _ => annuaire::avec(|a| changer(a, v)),
    }
    Value::Null
}
fn ouvrir() -> Controller<'static> {
    let args = Launch {
        page: "Annuaire".into(),
        ..Launch::default()
    };
    Controller::new(Path::new("."), args)
}

#[test]
#[ignore = "lancé par Tests/test-recette-ad.js"]
fn piloter() {
    // Nom du poste fictif, dans ce seul processus.
    std::env::set_var("COMPUTERNAME", "LAB");
    let actif = Arc::new(AtomicU8::new(0));
    let (entree, file) = channel::<String>();
    let (vue, sorties) = channel::<String>();
    let banc = vue.clone();
    let arret = actif.clone();
    std::thread::spawn(move || {
        for ligne in std::io::stdin().lock().lines() {
            let ligne = ligne.expect("message UTF-8");
            if !ligne.strip_prefix("@vue ").is_some_and(|m| crate::stops(m, &arret)) {
                let _ = entree.send(ligne);
            }
        }
    });
    let ecrivain = std::thread::spawn(move || {
        for message in sorties {
            let ligne = if message.starts_with("@banc ") {
                message
            } else {
                format!("@vue {message}")
            };
            let mut out = std::io::stdout().lock();
            writeln!(out, "\n{ligne}").and_then(|_| out.flush()).expect("sortie");
        }
    });
    domaine::installer();
    let mut console = ouvrir();
    loop {
        let ligne = match file.recv_timeout(Duration::from_millis(500)) {
            Ok(ligne) => ligne,
            Err(RecvTimeoutError::Timeout) => {
                console.expire();
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(raw) = ligne.strip_prefix("@vue ") {
            assert_ne!(raw, END);
            let reponse = crate::answer(raw.to_owned(), &mut console, &vue, &actif);
            assert_eq!(wldap::fuites(), 0, "ressource WinLDAP non libérée");
            vue.send(reponse.expect("réponse")).expect("vue");
        } else if let Some(raw) = ligne.strip_prefix("@banc ") {
            let demande = serde_json::from_str(raw).expect("ordre du banc");
            let reponse = ordre(&demande, &mut console);
            banc.send(format!("@banc {reponse}")).expect("banc");
        }
    }
    drop((console, vue, banc));
    ecrivain.join().expect("sortie");
}
