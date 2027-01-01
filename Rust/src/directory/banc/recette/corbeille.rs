//! Corbeille : lecture bornée, puis restauration d’un seul objet vérifié.
use super::*;

const PERSONNE: &str = "Jetable Inactif";

pub(super) fn lire(c: &mut Console) {
    c.voir(json!({"op":"adRecycle"}));
    c.voir(json!({"op":"adRecycleRead","kind":"all","text":""}));
}
/// Identité portée par la commande de cette ligne, absente si l’objet ne se restaure pas.
pub(super) fn cle(c: &Console, nom: &str) -> Option<String> {
    let feuilles = crate::feuille::sheets(&c.page);
    let lignes = feuilles.iter().find(|f| f["id"] == "ad-corbeille")?["rows"].as_array()?;
    let commande = &lignes.iter().find(|l| l["c"][0] == nom)?["c"][1];
    (commande["o"] == "prepareRecycleRestore").then(|| crate::string(&commande["k"]).to_owned())
}
fn preparer(c: &mut Console, nom: &str, destination: &str) -> Result<Value, String> {
    let cle = cle(c, nom).unwrap_or_else(|| panic!("{nom} absent : {}", c.texte()));
    c.geste(json!({"op":"prepareRecycleRestore","key":cle,"destination":destination}))
}
fn vivant(dn: &str) -> bool {
    annuaire::avec(|a| a.trouver(dn).is_some())
}

#[test]
fn une_corbeille_eteinte_ou_illisible_ne_propose_rien() {
    let mut c = Console::ouvrir();
    lire(&mut c);
    assert!(c.texte().contains("n’indique pas de corbeille activée"), "{}", c.texte());
    assert!(!c.page.contains("prepareRecycleRestore"));
    corbeille();
    annuaire::avec(|a| a.corbeille_fermee = true);
    assert!(c.geste(json!({"op":"adRecycleRead","kind":"all","text":""})).is_err(), "un refus n’est pas une liste vide");
    assert!(ecritures().is_empty());
}

#[test]
fn la_liste_dit_l_ancienne_unite_et_ne_montre_que_le_perimetre() {
    let mut c = Console::ouvrir();
    corbeille();
    // Un objet supprimé ailleurs reste compté, sans son nom.
    annuaire::avec(|a| {
        let id = a.trouver("CN=GG Voisin,OU=Groupes voisins,OU=Administration,DC=wxdemo,DC=local").expect("voisin");
        a.jeter(id);
    });
    lire(&mut c);
    let page = c.texte();
    let lignes = c.lignes("ad-corbeille");
    for attendu in ["Jetable Inactif Restaurer… Utilisateur Désactivé jetable.inactif Essais ", "Jetable Actif Restaurer… Utilisateur Actif jetable.actif Unité pleine · Unité supprimée, était dans Essais "] {
        assert!(lignes.iter().any(|l| l.starts_with(attendu)), "{attendu} dans {lignes:?}");
    }
    assert!(page.contains("1 objet hors du périmètre") && !page.contains("GG Voisin"), "{page}");
    c.voir(json!({"op":"adRecycleRead","kind":"group","text":"jetable"}));
    assert!(cle(&c, "GG Jetable").is_some() && cle(&c, PERSONNE).is_none());
    assert!(ecritures().is_empty());
}

#[test]
fn un_compte_revient_avec_son_identite_et_ses_groupes() {
    let mut c = Console::ouvrir();
    let dn = sous("CN=Jetable Inactif,OU=Essais");
    let id = par_identite(&dn);
    corbeille();
    assert!(!vivant(&dn));
    lire(&mut c);
    preparer(&mut c, PERSONNE, "").unwrap();
    assert!(c.texte().contains("Le compte revient désactivé"), "{}", c.texte());
    let avant = photographie();
    // Annuler ne fait rien, une mauvaise saisie non plus.
    let question = c.demander(json!({"op":"recycleRestore"})).unwrap();
    assert_eq!(question["challenge"], PERSONNE);
    assert!(c.repondre(&question, true, "Autre").is_err());
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
    preparer(&mut c, PERSONNE, "").unwrap();
    let r = c.confirmer("recycleRestore").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!(par_identite(&dn), id);
    assert_eq!(constat(&dn, "memberOf").len(), 2);
    assert_eq!(ecritures().len(), 1);
    // La ligne part, la fiche s’ouvre, le reçu cite l’unité.
    assert!(cle(&c, PERSONNE).is_none() && cle(&c, "GG Jetable").is_some());
    let fiche = c.bouton("openObject", "Ouvrir la fiche de Jetable Inactif").expect("bouton");
    c.voir(json!({"op":"openObject","key":fiche}));
    assert!(c.texte().contains("jetable.inactif"));
    c.voir(json!({"op":"records"}));
    assert!(c.texte().contains("Restauration depuis la corbeille"));
}

#[test]
fn l_unite_perdue_demande_une_destination_et_rien_ne_suit() {
    let mut c = Console::ouvrir();
    corbeille();
    c.brancher(&sous("OU=Essais"));
    lire(&mut c);
    assert!(preparer(&mut c, "Jetable Actif", "").unwrap_err().contains("Choisissez une autre destination"));
    let essais = c.choix("destination", "Essais").expect("destination");
    // L’unité d’abord : elle revient vide.
    preparer(&mut c, "Unité pleine", "").unwrap();
    let r = c.confirmer("recycleRestore").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    let unite = sous("OU=Unité pleine,OU=Essais");
    assert!(vivant(&unite) && !vivant(&sous("CN=Jetable Actif,OU=Unité pleine,OU=Essais")));
    preparer(&mut c, "Jetable Actif", &essais).unwrap();
    let r = c.confirmer("recycleRestore").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert!(vivant(&sous("CN=Jetable Actif,OU=Essais")));
    assert_eq!(ecritures().len(), 2);
}

#[test]
fn une_restauration_ambigue_ou_perimee_n_envoie_rien() {
    let cible = sous("CN=Jetable Inactif,OU=Essais");
    // Le nom de connexion est repris ailleurs, le nom l’est dans la même unité.
    for (dossier, nom, compte) in [("OU=Groupes", "Remplaçant", "jetable.inactif"), ("OU=Essais", PERSONNE, "autre.compte")] {
        for tard in [false, true] {
            let mut c = Console::ouvrir();
            corbeille();
            lire(&mut c);
            let prendre = || {
                annuaire::avec(|a| {
                    let ou = a.trouver(&sous(dossier)).expect("unité");
                    let id = a.creer(ou, "CN", nom, "user");
                    let dn = a.dn(id).expect("chemin");
                    a.poser(&dn, "sAMAccountName", &[compte]);
                })
            };
            if tard {
                preparer(&mut c, PERSONNE, "").unwrap();
                prendre();
                let r = c.confirmer("recycleRestore").unwrap();
                assert_eq!((&r["verified"], &r["failed"]), (&json!(false), &json!(true)), "{r}");
            } else {
                prendre();
                assert!(preparer(&mut c, PERSONNE, "").is_err(), "{compte}");
            }
            assert!(ecritures().is_empty());
        }
    }
    // L’objet est revenu entre l’aperçu et la confirmation.
    let mut c = Console::ouvrir();
    corbeille();
    lire(&mut c);
    preparer(&mut c, PERSONNE, "").unwrap();
    annuaire::avec(|a| a.ramener(PERSONNE, &sous("OU=Essais")));
    assert!(vivant(&cible));
    let r = c.confirmer("recycleRestore").unwrap();
    assert_eq!((&r["verified"], &r["failed"]), (&json!(false), &json!(true)), "{r}");
    assert!(ecritures().is_empty());
    // L’aperçu expire, la confirmation aussi.
    let mut c = Console::ouvrir();
    corbeille();
    lire(&mut c);
    preparer(&mut c, PERSONNE, "").unwrap();
    c.patienter(Duration::from_secs(121));
    assert!(c.demander(json!({"op":"recycleRestore"})).is_err());
}

#[test]
fn un_objet_protege_ou_en_double_reste_sans_commande() {
    let mut c = Console::ouvrir();
    corbeille();
    annuaire::avec(|a| {
        for (compte, marque) in [("protege.fictif", "1"), ("double.fictif", "0"), ("double.fictif", "0")] {
            let ou = a.trouver(&sous("OU=Essais")).expect("unité");
            let id = a.creer(ou, "CN", compte, "user");
            let dn = a.dn(id).expect("chemin");
            a.poser(&dn, "sAMAccountName", &[compte]);
            a.poser(&dn, "adminCount", &[marque]);
            a.jeter(id);
        }
    });
    lire(&mut c);
    let page = c.texte();
    assert!(page.contains("Objet protégé par Active Directory") && page.contains("Plusieurs objets supprimés portent ce compte"), "{page}");
    // Une recherche qui ne montre qu’un des deux ne lève pas le doute.
    annuaire::avec(|a| {
        for nom in ["Premier Double", "Second Double"] {
            let ou = a.trouver(&sous("OU=Essais")).expect("unité");
            let id = a.creer(ou, "CN", nom, "user");
            let dn = a.dn(id).expect("chemin");
            a.poser(&dn, "sAMAccountName", &["cache.fictif"]);
            a.jeter(id);
        }
    });
    c.voir(json!({"op":"adRecycleRead","kind":"all","text":"Premier"}));
    let refus = preparer(&mut c, "Premier Double", "").unwrap_err();
    assert!(refus.contains("Plusieurs objets supprimés portent ce compte"), "{refus}");
    assert!(ecritures().is_empty());
    lire(&mut c);
    assert!(cle(&c, "protege.fictif").is_none() && cle(&c, "double.fictif").is_none() && cle(&c, PERSONNE).is_some());
}
