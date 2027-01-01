//! Pilote des recettes d’interface. `Tests/pilote-natif.js` lance cet essai dans
//! un processus à part et relie sa page à ces deux flux. Un message de la page
//! suit les fonctions de la fenêtre livrée. Un ordre du banc prépare ou relit
//! l’annuaire et le serveur WAPT fictifs, sans passer par la console.
use super::{
    annuaire::{self, Annuaire, Panne},
    domaine, fichiers, wldap,
};
use crate::{
    controller::{Arrets, Controller, Evenement, Moteur},
    http::banc as wapt,
    Launch, END,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    sync::{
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
        "ajouter" => {
            domaine::ajouter_dans(a, dn, texte(v, "nom"), texte(v, "classe"), texte(v, "compte"));
        }
        "peupler" => {
            let parent = a.trouver(dn).expect("unité");
            a.peupler(parent, v["nombre"].as_u64().expect("nombre") as u32);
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
fn ordre(v: &Value, moteur: &mut Moteur<'static>) -> Value {
    match texte(v, "op") {
        "strategies" => {
            super::domaine::strategies();
            return Value::Null;
        }
        "corbeille" => {
            super::domaine::corbeille();
            return Value::Null;
        }
        "secrets" => {
            super::domaine::secrets();
            return Value::Null;
        }
        "wapt" => return wapt::pilote::ordre(v),
        // Un serveur lent : les lectures demandées ensuite restent en vol.
        "retenir" => {
            moteur.retenir();
            return Value::Null;
        }
        "reprendre" => {
            moteur.reprendre();
            return Value::Null;
        }
        _ => (),
    }
    let console = moteur.console();
    match texte(v, "op") {
        "rouvrir" => *console = ouvrir(),
        // La fenêtre contrôle ses échéances toutes les demi-secondes.
        "patienter" => {
            for _ in 0..v["minutes"].as_u64().expect("minutes") {
                crate::clock::avancer(Duration::from_secs(60));
                wapt::pilote::avancer();
                console.expire();
            }
        }
        // Fenêtre fermée : le temps passe sans aucun contrôle.
        "avancer" => {
            crate::clock::avancer(Duration::from_secs(60 * v["minutes"].as_u64().unwrap()));
            wapt::pilote::avancer();
        }
        // Ancienneté en minutes, puis poste appelant. Sans poste, un échec Kerberos.
        "verrouiller" => {
            let rows = v["evenements"].as_array().expect("événements").iter();
            let rows = rows.map(|e| (e[0].as_i64().expect("minutes"), e[1].as_str()));
            domaine::verrouiller(texte(v, "dn"), &rows.collect::<Vec<_>>());
        }
        // Gestes gardés par un contrôleur : événement, puis ancienneté en minutes.
        "auditer" => {
            let sid = domaine::identifiant(texte(v, "dn"));
            for geste in v["gestes"].as_array().expect("gestes") {
                let (id, minutes) = (geste[0].as_u64().expect("événement"), geste[1].as_i64().expect("minutes"));
                domaine::auditer(v["controleur"].as_u64().unwrap_or(0) as usize, id, minutes, &[("TargetSid", &sid)]);
            }
        }
        // Le relevé que la page affiche, avec le même numéro.
        "parc" => {
            let postes = v["postes"].as_array().expect("postes").clone();
            moteur.parc(postes, v["revision"].as_u64().expect("numéro"));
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
        page: std::env::var("WX_PAGE").unwrap_or_else(|_| "Annuaire".into()),
        ..Launch::default()
    };
    Controller::new(Path::new("."), args)
}

#[test]
#[ignore = "lancé par Tests/pilote-natif.js"]
fn piloter() {
    // Nom du poste fictif, dans ce seul processus.
    std::env::set_var("COMPUTERNAME", "LAB");
    wapt::isoler();
    let arrets = Arc::new(Arrets::default());
    let (entree, file) = channel::<String>();
    let (vue, sorties) = channel::<String>();
    let banc = vue.clone();
    let registre = arrets.clone();
    std::thread::spawn(move || {
        for ligne in std::io::stdin().lock().lines() {
            let ligne = ligne.expect("message UTF-8");
            let arret = ligne.strip_prefix("@vue ").is_some_and(|m| crate::stops(m, &registre));
            let _ = entree.send(if arret { "@arret".into() } else { ligne });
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
    // Le serveur WAPT fictif et son client demandent un dossier portable d’essai.
    if let Some(n) = std::env::var("WX_PARC").ok().and_then(|n| n.parse().ok()) {
        let dossier = std::env::var_os("WX_TEST_PORTABLE").expect("dossier de l’essai");
        wapt::pilote::preparer(n, Path::new(&dossier));
    }
    // Les lectures restent dans ce fil, où vit l’annuaire fictif.
    let (mut moteur, fins) = Moteur::en_ligne(ouvrir(), arrets, vue);
    loop {
        let ligne = match file.recv_timeout(Duration::from_millis(500)) {
            Ok(ligne) => ligne,
            Err(RecvTimeoutError::Timeout) => {
                moteur.console().expire();
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(raw) = ligne.strip_prefix("@vue ") {
            assert_ne!(raw, END);
            moteur.traiter(Evenement::Message(raw.to_owned()));
        } else if ligne == "@arret" {
            moteur.traiter(Evenement::Reveil);
        } else if let Some(raw) = ligne.strip_prefix("@banc ") {
            let demande = serde_json::from_str(raw).expect("ordre du banc");
            let reponse = ordre(&demande, &mut moteur);
            banc.send(format!("@banc {reponse}")).expect("banc");
        }
        while let Ok(fin) = fins.try_recv() {
            moteur.traiter(fin);
        }
        assert_eq!(wldap::fuites(), 0, "ressource WinLDAP non libérée");
    }
    drop((moteur, banc));
    ecrivain.join().expect("sortie");
}
