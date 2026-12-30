//! Scénario 6 · Privilèges.
use super::*;

#[test]
fn identifiant_protection_et_nom_sont_trois_indices_distincts() {
    let mut c = Console::ouvrir();
    c.fiche(&technique("Morgan Relais"));
    c.voir(json!({"op":"nestedGroups","key":"groups"}));
    let page = c.texte();
    let bloc = |titre: &str| {
        let i = page.find(titre).unwrap_or_else(|| panic!("{titre} absent"));
        page[i..].chars().take(420).collect::<String>()
    };
    let connus = bloc("Groupes à privilèges reconnus par SID · 1");
    assert!(connus.contains("CN=Pilotage du domaine"));
    let indices = bloc("Groupes à vérifier par protection ou par nom · 2");
    assert!(indices.contains("adminCount = 1") || indices.contains("Nom usuel"));
    assert!(page.contains("ne prouvent aucun droit effectif"));
}

#[test]
fn seuls_l_identifiant_et_la_marque_bloquent_une_ecriture() {
    for (nom, autorise) in [
        ("Pilotage du domaine", false),
        ("GG Ancien pilotage", false),
        ("Admins du domaine", true),
    ] {
        let mut c = Console::ouvrir();
        let groupe = archive(nom);
        c.fiche(&groupe);
        let r = c
            .geste(json!({"op":"groupLookup","targetKind":"user","lookup":"camille.exemple"}))
            .and_then(|_| c.confirmer("groupAdd"));
        let reussi = r.as_ref().is_ok_and(|r| r["verified"] == true);
        assert_eq!(reussi, autorise, "{nom} : {:?}", r.map(|r| r["message"].clone()));
        let present = constat(&groupe, "member").contains(&accueil("Camille Exemple"));
        assert_eq!(present, autorise, "{nom}");
        assert_eq!(ecritures().len(), usize::from(autorise));
    }
}
