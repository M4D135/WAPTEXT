//! Scénario 11 · Contrôleurs.
use super::*;

fn relever(c: &mut Console) -> String {
    c.voir(json!({"op":"adHealth"}));
    renouvele(c)
}
/// Numéro du relevé affiché. Une sélection ne sert qu’une fois.
fn renouvele(c: &Console) -> String {
    let (_, reste) = c.page.split_once("name=\"reading\" value=\"").expect("relevé");
    reste.split_once('"').unwrap().0.to_owned()
}
fn choisir(lecture: &str, sources: &[&str]) -> Value {
    let mut form = json!({"op":"adHealthLive","reading":lecture,"confirmed":"1"});
    for source in sources {
        form[*source] = json!("1");
    }
    form
}
/// État des contrôleurs tel que le banc l’a préparé.
fn etats() -> Value {
    annuaire::avec(|a| {
        json!(a
            .controleurs
            .iter()
            .map(|c| json!({"nom":c.nom,"services":c.services,"voisins":c.voisins}))
            .collect::<Vec<_>>())
    })
}

#[test]
fn deux_sources_correspondent_au_constat_independant() {
    let mut c = Console::ouvrir();
    let (avant, fiches) = (etats(), photographie());
    let lecture = relever(&mut c);
    c.voir(choisir(&lecture, &["dc1", "dc2"]));
    for i in [1, 2] {
        let source = &avant[i];
        let page = c.bloc(&format!("{} NTDS", crate::string(&source["nom"])), 900);
        let services = source["services"].as_array().unwrap();
        assert_eq!(services.len(), 6);
        for service in services {
            let ligne = format!(
                "{} {}",
                crate::string(&service[0]),
                crate::string(&service[1])
            );
            assert!(page.contains(&ligne), "{ligne} dans {page}");
        }
        match source["voisins"].as_array() {
            Some(liens) => {
                for lien in liens {
                    let ligne = format!(
                        "{} {} {} {} {}",
                        crate::string(&lien["partner"]),
                        crate::string(&lien["success"]),
                        crate::string(&lien["attempt"]),
                        lien["failures"],
                        lien["code"]
                    );
                    assert!(page.contains(&ligne), "{ligne} dans {page}");
                }
            }
            // Une lecture refusée reste inconnue, jamais « aucun partenaire ».
            None => assert!(page.contains("Réplication inconnue."), "{page}"),
        }
    }
    assert!(!c.texte().contains("srv-demo1.wxdemo.local NTDS"), "source non choisie");
    assert_eq!(etats(), avant, "aucun service ne change d’état");
    assert_eq!(photographie(), fiches);
    assert!(ecritures().is_empty());
}

#[test]
fn une_selection_expiree_ou_deja_utilisee_est_rejetee() {
    let mut c = Console::ouvrir();
    let lecture = relever(&mut c);
    c.patienter(Duration::from_secs(121));
    assert!(c.geste(choisir(&lecture, &["dc0"])).is_err());
    let lecture = relever(&mut c);
    assert!(c.geste(choisir(&lecture, &[])).is_err(), "aucune source");
    let lecture = relever(&mut c);
    c.voir(choisir(&lecture, &["dc0"]));
    assert!(c.geste(choisir(&lecture, &["dc0"])).is_err(), "déjà utilisée");
}

#[test]
fn une_source_devenue_injoignable_n_affiche_aucun_ancien_etat() {
    let mut c = Console::ouvrir();
    let lecture = relever(&mut c);
    c.voir(choisir(&lecture, &["dc0", "dc1"]));
    let etat = |i: u8| format!("srv-demo{i}.wxdemo.local NTDS En cours");
    assert!(c.texte().contains(&etat(1)) && c.texte().contains(&etat(2)));
    // La source tombe. Le contrôle est relancé depuis la même page.
    let lecture = renouvele(&c);
    annuaire::avec(|a| a.controleurs[1].joignable = false);
    c.voir(choisir(&lecture, &["dc0", "dc1"]));
    let page = c.texte();
    assert!(!page.contains(&etat(2)), "ancien état affiché : {page}");
    assert!(page.contains(&etat(1)), "source saine perdue : {page}");
    assert!(page.contains("srv-demo2.wxdemo.local Lecture indisponible · état inconnu"), "{page}");
    assert!(!c.page.contains(r#"name="dc2""#), "source muette encore proposée");
}

#[test]
fn une_source_retiree_du_domaine_n_est_pas_interrogee() {
    let mut c = Console::ouvrir();
    let lecture = relever(&mut c);
    annuaire::avec(|a| a.controleurs.truncate(2));
    let erreur = c.geste(choisir(&lecture, &["dc0", "dc2"])).unwrap_err();
    assert!(erreur.contains("n’est plus dans le relevé"), "{erreur}");
}

#[test]
fn un_constat_externe_est_rapproche_sans_designer_de_cible() {
    let mut c = Console::ouvrir();
    relever(&mut c);
    let partenaire = |serveur: &str| {
        json!([{"Server":serveur,"Partner":"CN=NTDS Settings,CN=SRV-DEMO1",
            "Partition":"DC=wxdemo,DC=local","LastReplicationResult":8453,
            "ConsecutiveReplicationFailures":3},
            {"MachineName":serveur,"Name":"DFSR","Status":"Stopped"}])
        .to_string()
    };
    let form = |corps: String| json!({"op":"adHealthCompare","date":"2026-12-30","evidence":corps});
    c.voir(form(partenaire("srv-demo2.wxdemo.local")));
    let page = c.bloc("Constat fourni du 30/12/2026", 700);
    assert!(page.contains("1 en échec sur 1 liens fournis"), "{page}");
    assert!(c.geste(form(partenaire("srv-inconnu.wxdemo.local"))).is_err());
}
