//! Du compte verrouillé au poste fautif. Le journal Sécurité est fictif, sa
//! lecture, ses comptes et le rapprochement avec WAPT sont ceux de la livraison.
use super::*;

const POSTE: &str = "P990001AA123001";
fn poste(uuid: &str, nom: &str, domaine: &str, session: &str) -> Value {
    let mut h =
        json!({"uuid":uuid,"name":nom,"fqdn":format!("{nom}.{domaine}"),"relationUsers":[]});
    if !session.is_empty() {
        h["relationUsers"] = json!([{"source":"connected","account":session,"stamp":"2026-12-30T08:15:00"}]);
    }
    h
}
fn ouvrir(evenements: &[(i64, Option<&str>)], postes: Vec<Value>) -> (Console, String) {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    verrouiller(&camille, evenements);
    c.parc(postes);
    c.fiche(&camille);
    (c, camille)
}
fn origine(c: &mut Console) -> String {
    c.voir(json!({"op":"lockouts"}));
    c.bloc("Verrouillages sur 24 h", 700)
}

#[test]
fn du_compte_verrouille_au_poste_puis_au_deverrouillage() {
    let parc = vec![
        poste("u-1", POSTE, "wxdemo.local", "WXDEMO\\camille.exemple"),
        poste("u-2", "P990001AA123002", "wxdemo.local", "camille.exemple"),
    ];
    let evenements = [
        (2, Some(POSTE)),
        (3, None),
        (4, None),
        (7, None),
        (8, None),
        (180, Some("P990001AA123002")),
        (3000, Some("P990001AA123002")),
    ];
    let (mut c, camille) = ouvrir(&evenements, parc);
    // Le verrouillage d’un autre compte sur le même contrôleur ne se mélange pas.
    verrouiller(
        &technique("Sacha Démo"),
        &[(1, Some("P990001BB123001")), (2, None)],
    );
    let bloc = origine(&mut c);
    assert!(bloc.starts_with("Verrouillages sur 24 h 2 "), "{bloc}");
    assert!(
        bloc.contains("Échecs Kerberos dans les 5 min avant 3 "),
        "{bloc}"
    );
    assert!(
        bloc.contains(&format!("Dernier poste appelant {POSTE}.wxdemo.local")),
        "{bloc}"
    );
    assert!(
        bloc.contains("Relevée par WAPT sur ce poste. Relevé du 30/12/2026 08:15."),
        "{bloc}"
    );
    assert!(
        bloc.contains("Relevée ailleurs · P990001AA123002.wxdemo.local"),
        "{bloc}"
    );
    assert!(
        !c.texte().contains("P990001BB123001"),
        "événement d’un autre compte"
    );
    assert!(c.page.contains(r#"data-host="0" data-view="Accueil""#));
    // Le bouton suit le diagnostic et garde sa propre confirmation.
    let (avant, apres) = c
        .page
        .split_once("data-op=\"accountUnlock\"")
        .expect("déverrouillage");
    assert!(avant.contains("Dernier poste appelant") && !apres.contains("accountUnlock"));
    // La dernière connexion par contrôleur se lit au même endroit, pas au bout de la fiche.
    let (suite, reste) = apres.split_once("data-op=\"lastLogons\"").expect("dernière connexion");
    assert_eq!(suite.matches("<button").count(), 1, "aucun autre geste entre les deux");
    // Seule la synthèse d’incident reprend ce bouton, à la fin du même volet.
    let (entre, synthese) = reste.split_once(r#"<details class="ad-incident">"#).expect("synthèse d’incident");
    let (_, fin) = synthese.split_once("</details>").unwrap();
    assert!(!entre.contains("lastLogons") && !fin.contains("lastLogons"));
    let question = c.demander(json!({"op":"accountUnlock"})).unwrap();
    assert!(crate::string(&question["question"]).contains("camille.exemple"));
    let _ = c.repondre(&question, false, "");
    assert!(ecritures().is_empty());
    c.voir(json!({"op":"detail"}));
    c.confirmer("accountUnlock").unwrap();
    assert_eq!(constat(&camille, "lockoutTime"), ["0"]);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_homonyme_se_dit_et_aucun_poste_ne_s_ouvre() {
    let evenements = [(5, Some(POSTE))];
    for (parc, attendu) in [
        (
            vec![
                poste("u-1", POSTE, "wxdemo.local", ""),
                poste("u-2", POSTE, "autre.local", ""),
            ],
            "2 postes répondent à ce nom dans le relevé.",
        ),
        // Le journal coupe les noms à quinze caractères.
        (
            vec![
                poste("u-1", POSTE, "wxdemo.local", ""),
                poste("u-2", &format!("{POSTE}BIS"), "wxdemo.local", ""),
            ],
            "2 postes répondent à ce nom dans le relevé.",
        ),
        (
            vec![
                poste("u-1", POSTE, "wxdemo.local", ""),
                poste("u-1", "AUTRE", "wxdemo.local", ""),
            ],
            "Identité à vérifier dans le relevé WAPT.",
        ),
        (
            vec![poste("u-2", "AUTRE", "wxdemo.local", "")],
            "Absent du relevé WAPT.",
        ),
        (vec![], "Chargez le parc WAPT pour retrouver ce poste."),
    ] {
        let (mut c, _) = ouvrir(&evenements, parc);
        let bloc = origine(&mut c);
        assert!(bloc.contains(attendu), "{attendu} : {bloc}");
        assert!(!c.page.contains("data-view=\"Accueil\""), "{attendu}");
    }
}

#[test]
fn une_donnee_absente_ou_refusee_ne_vaut_jamais_zero() {
    // Le dernier événement ne nomme aucun poste, le précédent si.
    let parc = vec![poste("u-1", POSTE, "wxdemo.local", "")];
    let (mut c, _) = ouvrir(&[(5, Some("-")), (60, Some(POSTE))], parc);
    let bloc = origine(&mut c);
    assert!(
        bloc.contains(&format!("Dernier poste appelant {POSTE}")),
        "{bloc}"
    );
    assert!(
        bloc.contains("Le verrouillage le plus récent ne nomme aucun poste."),
        "{bloc}"
    );
    assert!(
        bloc.contains("Aucune session n’est communiquée dans ce relevé WAPT."),
        "{bloc}"
    );
    assert!(bloc.contains("dans les 5 min avant 0 "), "{bloc}");
    // Un journal refusé ne laisse ni ancien résultat ni conclusion.
    annuaire::avec(|a| a.controleurs[0].journal = None);
    c.voir(json!({"op":"lockouts"}));
    let page = c.texte();
    assert!(
        page.contains("Lecture impossible. Émulateur PDC · srv-demo1.wxdemo.local"),
        "{page}"
    );
    assert!(!page.contains("Dernier poste appelant") && !page.contains("Aucun verrouillage"));
    assert!(
        c.page.contains("data-op=\"accountUnlock\""),
        "le compte reste verrouillé"
    );
}

#[test]
fn les_nombres_limites_sont_des_minimums() {
    let mut evenements = vec![(5, Some(POSTE))];
    evenements.extend((0..101).map(|_| (6, None)));
    let (mut c, _) = ouvrir(&evenements, vec![]);
    assert!(origine(&mut c).contains("dans les 5 min avant Au moins 100 "));
    let plein = (0..21).map(|n| (n, Some(POSTE))).collect::<Vec<_>>();
    let (mut c, _) = ouvrir(&plein, vec![]);
    assert!(origine(&mut c).starts_with("Verrouillages sur 24 h Au moins 20 "));
}

#[test]
fn chaque_controleur_garde_sa_derniere_connexion() {
    let (mut c, camille) = ouvrir(&[], vec![]);
    c.voir(json!({"op":"lockouts"}));
    assert!(c
        .texte()
        .contains("Aucun verrouillage visible sur ce contrôleur"));
    annuaire::avec(|a| {
        let hier = annuaire::filetime(crate::clock::utc() - time::Duration::days(1));
        a.poser(&camille, "lastLogon", &[&hier.to_string()]);
        a.controleurs[2].joignable = false;
    });
    c.voir(json!({"op":"lastLogons"}));
    let bloc = c.bloc("Connexion la plus récente observée", 500);
    assert!(
        bloc.contains("Session et PDC · srv-demo1.wxdemo.local"),
        "{bloc}"
    );
    assert!(bloc.contains("Domaine · srv-demo2.wxdemo.local"), "{bloc}");
    assert!(
        bloc.contains("srv-demo3.wxdemo.local · Lecture indisponible ou identité non confirmée"),
        "{bloc}"
    );
}
