//! Pannes communes aux écritures. Chaque geste reçoit le même refus du
//! serveur, la même réponse perdue, le même verrou et la même intervention
//! concurrente. Une demande part au plus une fois.
use super::*;
use crate::directory::system;

pub(super) struct Geste {
    pub(super) operation: &'static str,
    /// Prépare le geste jusqu’à sa confirmation. Rend l’objet surveillé.
    pub(super) preparer: fn(&mut Console) -> String,
}

fn plan(c: &mut Console, dn: String, form: Value) -> String {
    c.fiche(&dn);
    c.voir(form);
    dn
}
fn ranger(c: &mut Console, dn: String, vers: &str, op: &str) -> String {
    c.fiche(&dn);
    let n = c.choix("destination", &sous(vers)).expect("destination");
    c.voir(json!({"op":op,"destination":n}));
    dn
}
fn lier(c: &mut Console, groupe: &str) -> String {
    let dn = application(groupe);
    c.fiche(&dn);
    c.voir(json!({"op":"groupLookup","targetKind":"user","lookup":"camille.exemple"}));
    dn
}
fn retirer(c: &mut Console, dn: String) -> String {
    if dn.starts_with("OU=") {
        c.brancher(&dn);
        c.voir(json!({"op":"adRetireUnit"}));
    } else {
        c.fiche(&dn);
        c.voir(json!({"op":"adRetireAccount"}));
    }
    c.voir(json!({"op":"adRetireLeaf","approved":"1","backup":"1","confirm":"SUPPRIMER"}));
    dn
}
fn camille() -> String {
    accueil("Camille Exemple")
}

pub(super) const GESTES: &[Geste] = &[
    Geste {
        operation: "accountDisable",
        preparer: |c| plan(c, camille(), json!({"op":"prepareAccountDisable"})),
    },
    Geste {
        operation: "accountEnable",
        preparer: |c| {
            let dn = sous("CN=Jetable Inactif,OU=Essais");
            c.fiche(&dn);
            dn
        },
    },
    Geste {
        operation: "accountUnlock",
        preparer: |c| {
            let depuis = annuaire::filetime(crate::clock::utc()).to_string();
            annuaire::avec(|a| a.poser(&camille(), "lockoutTime", &[&depuis]));
            c.fiche(&camille());
            camille()
        },
    },
    Geste {
        operation: "accountExpiry",
        preparer: |c| {
            plan(
                c,
                camille(),
                json!({"op":"prepareAccountExpiry","value":"2030-06-30"}),
            )
        },
    },
    Geste {
        operation: "accountForceChange",
        preparer: |c| plan(c, camille(), json!({"op":"prepareAccountForceChange"})),
    },
    Geste {
        operation: "accountEnforceExpiry",
        preparer: |c| {
            let dn = accueil("Dominique Essai");
            // Compte ordinaire dont seul le mot de passe n’expire jamais.
            annuaire::avec(|a| a.poser(&dn, "userAccountControl", &["66048"]));
            plan(c, dn, json!({"op":"prepareAccountEnforceExpiry"}))
        },
    },
    Geste {
        operation: "accountHarden",
        preparer: |c| {
            let dn = accueil("Dominique Essai");
            plan(c, dn, json!({"op":"prepareAccountHarden","required":"1"}))
        },
    },
    Geste {
        operation: "directoryEdit",
        preparer: |c| {
            let form = json!({"op":"prepareDirectoryEdit","field":"employeeID","value":"DEMO-002"});
            plan(c, camille(), form)
        },
    },
    Geste {
        operation: "userMove",
        preparer: |c| {
            ranger(
                c,
                camille(),
                "OU=Technique,OU=Utilisateurs",
                "prepareUserMove",
            )
        },
    },
    Geste {
        operation: "groupMove",
        preparer: |c| {
            let dn = application("GG Mobile");
            ranger(c, dn, "OU=Archives,OU=Groupes", "prepareGroupMove")
        },
    },
    Geste {
        operation: "accountCreate",
        preparer: |c| {
            let parent = sous("OU=Accueil,OU=Utilisateurs");
            c.brancher(&parent);
            c.voir(json!({"op":"prepareAccountCreate","given":"Zoé","surname":"Essai",
                "name":"","account":"zoe.essai","model":""}));
            parent
        },
    },
    Geste {
        operation: "groupCreate",
        preparer: |c| {
            let parent = sous("OU=Essais");
            c.brancher(&parent);
            c.voir(
                json!({"op":"prepareGroupCreate","name":"GG Nouveau","account":"GG_Nouveau",
                "description":"","category":"security","scope":"global"}),
            );
            parent
        },
    },
    Geste {
        operation: "groupDelete",
        preparer: |c| {
            let dn = sous("CN=GG Jetable,OU=Essais");
            plan(c, dn, json!({"op":"prepareGroupDelete"}))
        },
    },
    Geste {
        operation: "groupAdd",
        preparer: |c| lier(c, "GG Vide"),
    },
    Geste {
        operation: "groupRemove",
        preparer: |c| lier(c, "GG Mobile"),
    },
    Geste {
        operation: "ouCreate",
        preparer: |c| {
            let parent = sous("OU=Essais");
            c.brancher(&parent);
            c.voir(json!({"op":"prepareOuCreate","name":"Salle B","description":""}));
            parent
        },
    },
    Geste {
        operation: "leafDelete",
        preparer: |c| retirer(c, sous("CN=Jetable Inactif,OU=Essais")),
    },
    Geste {
        operation: "leafDelete",
        preparer: |c| retirer(c, sous("OU=Staging,OU=Postes")),
    },
    Geste {
        operation: "recycleRestore",
        preparer: |c| {
            corbeille();
            super::corbeille::lire(c);
            let key = super::corbeille::cle(c, "Jetable Inactif").expect("ligne");
            c.voir(json!({"op":"prepareRecycleRestore","key":key,"destination":""}));
            sous("OU=Essais")
        },
    },
];

/// Joue une panne sur chaque geste préparé dans un domaine neuf. L’état annoncé
/// à la page est ajouté au résultat, vide quand la réussite est vérifiée.
fn chaque(panne: impl Fn(&str), juger: impl Fn(&str, &Value, bool, usize)) {
    for geste in GESTES {
        let mut c = Console::ouvrir();
        let dn = (geste.preparer)(&mut c);
        panne(&dn);
        ecritures();
        let avant = photographie();
        let mut r = c
            .confirmer(geste.operation)
            .unwrap_or_else(|e| json!({"verified":false,"refus":e}));
        r["effet"] = json!(c.effet);
        let recues = ecritures();
        // « Rien envoyé » ne s’affirme que si l’annuaire n’a rien reçu.
        assert_eq!(c.effet == "none", recues.is_empty(), "{}", geste.operation);
        juger(geste.operation, &r, photographie() == avant, recues.len());
    }
}

#[test]
fn sans_panne_chaque_geste_aboutit_en_un_seul_envoi() {
    chaque(
        |_| (),
        |op, r, intact, envois| {
            assert_eq!(r["verified"], true, "{op}");
            assert_eq!(r["effet"], "", "{op}");
            assert!(!intact, "{op}");
            assert_eq!(envois, 1, "{op}");
        },
    );
}

#[test]
fn un_refus_du_serveur_ne_modifie_rien_et_n_est_pas_relance() {
    for code in [50, 53, 19] {
        chaque(
            |_| annuaire::avec(|a| a.pannes.push_back(Panne::Refus(code))),
            |op, r, intact, envois| {
                assert_eq!(r["verified"], false, "{op}");
                assert_eq!(r["effet"], "refused", "{op}");
                assert!(intact, "{op}");
                assert_eq!(envois, 1, "{op}");
            },
        );
    }
}

#[test]
fn une_reponse_perdue_n_est_ni_annoncee_reussie_ni_relancee() {
    chaque(
        |_| annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81))),
        |op, r, intact, envois| {
            assert_eq!(r["verified"], false, "{op}");
            assert_eq!(r["effet"], "uncertain", "{op}");
            assert!(!intact, "{op}");
            assert_eq!(envois, 1, "{op}");
        },
    );
}

#[test]
fn une_autre_fenetre_au_travail_retient_l_envoi() {
    chaque(
        |_| {
            ["Move", "Rename"]
                .iter()
                .for_each(|k| system::occuper(k, true))
        },
        |op, r, intact, envois| {
            assert_eq!(r["verified"], false, "{op}");
            assert!(intact, "{op}");
            assert_eq!(envois, 0, "{op}");
        },
    );
    ["Move", "Rename"]
        .iter()
        .for_each(|k| system::occuper(k, false));
}

#[test]
fn un_objet_deplace_entre_temps_n_est_pas_modifie_ailleurs() {
    chaque(
        |dn| annuaire::avec(|a| a.emmener(dn, &sous("OU=Annexe,OU=Postes"))),
        |op, r, intact, envois| {
            assert_eq!(r["verified"], false, "{op}");
            assert!(intact, "{op}");
            assert_eq!(envois, 0, "{op}");
        },
    );
}

#[test]
fn une_delegation_retiree_apres_l_apercu_laisse_l_annuaire_intact() {
    chaque(
        |dn| {
            retirer_delegation(dn);
            retirer_delegation(crate::directory::split_dn(dn).expect("parent").1);
        },
        |op, r, intact, envois| {
            assert_eq!(r["verified"], false, "{op}");
            assert!(intact, "{op}");
            assert!(envois <= 1, "{op}");
        },
    );
}

#[test]
fn un_accord_refuse_ou_tardif_n_envoie_rien() {
    for geste in GESTES {
        for tardif in [false, true] {
            let op = geste.operation;
            let mut c = Console::ouvrir();
            (geste.preparer)(&mut c);
            ecritures();
            let avant = photographie();
            let question = c.demander(json!({"op":op})).unwrap();
            let saisie = crate::string(&question["challenge"]).to_owned();
            if tardif {
                c.patienter(Duration::from_secs(121));
            }
            assert!(
                c.repondre(&question, tardif, &saisie).is_err(),
                "{op} {tardif}"
            );
            assert_eq!(c.effet, "none", "{op} {tardif}");
            assert_eq!(photographie(), avant, "{op} {tardif}");
            assert!(ecritures().is_empty(), "{op} {tardif}");
            // Un aperçu périmé est à refaire. Les gestes sans aperçu reposent
            // leur question et relisent la fiche avant tout envoi.
            let direct =
                ["accountEnable", "accountUnlock", "groupAdd", "groupRemove"].contains(&op);
            assert!(!tardif || direct || c.confirmer(op).is_err(), "{op}");
        }
    }
}

#[test]
fn un_apercu_ne_passe_jamais_d_un_compte_a_l_autre() {
    for geste in GESTES {
        let op = geste.operation;
        let mut c = Console::ouvrir();
        (geste.preparer)(&mut c);
        ecritures();
        let avant = photographie();
        // Une question ouverte retient le changement de compte.
        let question = c.demander(json!({"op":op})).unwrap();
        let r = c.dire(json!({"action":"UseAccount","id":""}));
        assert_eq!(r["ok"], false, "{op}");
        assert_eq!(c.effet, "", "{op}");
        // Une seconde écriture attend elle aussi, sans rien envoyer.
        let r = c.dire(json!({"action":"Restart","target":POSTE,"follow":false}));
        assert_eq!((&r["ok"], &r["effect"]), (&json!(false), &json!("none")), "{op}");
        assert!(c.repondre(&question, false, "").is_err());
        // Un aperçu prêt se nomme par type, sans la cible, avant de changer de compte.
        let attente = c.dire(json!({"action":"UseAccount","id":"","preview":true}))["data"]["waiting"].take();
        if attente != json!([]) {
            assert!(attente.as_array().unwrap().iter().all(|t| !t.to_string().contains("PC")), "{attente}");
            for abandon in [json!(null), json!([]), json!(["Autre"])] {
                let r = c.dire(json!({"action":"UseAccount","id":"","abandon":abandon}));
                assert_eq!(r["ok"], false, "{op}");
                assert!(crate::string(&r["error"]).starts_with("Des aperçus sont en attente"), "{op}");
            }
            let encore = c.dire(json!({"action":"UseAccount","id":"","preview":true}));
            assert_eq!(encore["data"]["waiting"], attente, "la question n’abandonne rien");
        }
        c.compte(DELEGUE);
        assert!(c.demander(json!({"op":op})).is_err(), "{op}");
        assert_eq!(c.effet, "none", "{op}");
        assert_eq!(photographie(), avant, "{op}");
        assert!(ecritures().is_empty(), "{op}");
    }
}

#[test]
fn la_duree_affichee_ne_depasse_jamais_celle_de_l_apercu() {
    for geste in GESTES {
        let op = geste.operation;
        let mut c = Console::ouvrir();
        (geste.preparer)(&mut c);
        c.patienter(Duration::from_secs(50));
        let reste = c.demander(json!({"op":op})).unwrap()["expires"].as_u64();
        // Les gestes sans aperçu ne dépendent que de leur question.
        let direct = ["accountEnable", "accountUnlock", "groupAdd", "groupRemove"].contains(&op);
        let attendu = if direct { 110..=120 } else { 60..=70 };
        assert!(attendu.contains(&reste.unwrap()), "{op} : {reste:?}");
    }
}

/// Un poste rangé dans son unité, à déplacer vers celle d’un autre site.
const POSTE: &str = "P990001AA123001";
fn prevoir(c: &mut Console) {
    let r = c.dire(json!({"action":"FindOU","target":POSTE,"site":"BB"}));
    assert_eq!(r["ok"], true, "{r}");
}
fn deplacer(c: &mut Console) -> Value {
    let question = c.dire(json!({"action":"Move","target":POSTE}));
    assert_eq!(question["action"], "Confirmation", "{question}");
    c.dire(json!({"action":"Decision","token":question["data"]["token"],"approved":true}))
}
/// Reçus du suivi local, tels que l’écran les affiche.
fn recu(c: &mut Console) -> String {
    c.voir(json!({"op":"records"}));
    c.texte()
}
const REFUSE: &str = "Opération refusée ou interrompue avant modification";

#[test]
fn le_deplacement_d_un_poste_dit_ce_qui_est_parti() {
    let sites = "OU=SITES,OU=WINDOWS 11,OU=Postes";
    let depart = sous(&format!("CN={POSTE},OU=990_AA,{sites}"));
    let arrivee = sous(&format!("CN={POSTE},OU=990_BB,{sites}"));
    let la = |dn: &str| annuaire::avec(|a| a.trouver(dn)).is_some();
    for (panne, effet, envois, bouge, constat) in [
        (None, "", 1, true, "Vérifié après écriture"),
        (Some(Panne::Refus(50)), "refused", 1, false, REFUSE),
        (Some(Panne::Refus(53)), "refused", 1, false, REFUSE),
        (Some(Panne::ReponsePerdue(81)), "uncertain", 1, true, "Résultat à contrôler"),
        (Some(Panne::ReponsePerdue(3)), "uncertain", 1, true, "Résultat à contrôler"),
    ] {
        let mut c = Console::ouvrir();
        prevoir(&mut c);
        ecritures();
        let nom = format!("{effet} {envois}");
        annuaire::avec(|a| a.pannes.extend(panne));
        let r = deplacer(&mut c);
        assert_eq!(r["effect"].as_str().unwrap_or_default(), effet, "{r}");
        assert_eq!(r["ok"], effet.is_empty(), "{r}");
        assert_eq!(ecritures().len(), envois, "{nom}");
        assert_eq!((la(&depart), la(&arrivee)), (!bouge, bouge), "{nom}");
        let texte = recu(&mut c);
        assert!(texte.contains(constat), "{nom} : {texte}");
    }
    // Un verrou tenu par une autre fenêtre arrête la demande avant tout envoi.
    let mut c = Console::ouvrir();
    prevoir(&mut c);
    ecritures();
    system::occuper("Move", true);
    let r = deplacer(&mut c);
    system::occuper("Move", false);
    assert_eq!(r["effect"], "none", "{r}");
    assert!(ecritures().is_empty() && la(&depart));
    assert!(recu(&mut c).contains(REFUSE));
}

#[test]
fn un_profil_ne_se_supprime_qu_avec_un_apercu_encore_vrai() {
    let mut c = Console::ouvrir();
    c.compte(DELEGUE);
    let vu = |c: &mut Console, id: &serde_json::Value| c.dire(json!({"action":"DeleteAccount","id":id,"preview":true}))["data"].take();
    let comptes = |c: &mut Console| c.dire(json!({"action":"UseAccount","id":""}))["data"]["accounts"].take();
    let id = comptes(&mut c).as_array().unwrap().iter().find(|a| a["user"] == DELEGUE).unwrap()["id"].clone();
    let avant = comptes(&mut c);
    let premier = vu(&mut c, &id);
    assert_eq!(comptes(&mut c), avant, "l’aperçu ne supprime rien");
    for seal in [json!(null), json!(""), json!("autre")] {
        assert_eq!(c.dire(json!({"action":"DeleteAccount","id":id,"seal":seal}))["ok"], false);
    }
    // Un usage affecté après l’aperçu n’y figurait pas : rien ne part.
    assert_eq!(c.dire(json!({"action":"UseAccount","id":id,"scope":"laps"}))["ok"], true);
    let r = c.dire(json!({"action":"DeleteAccount","id":id,"seal":premier["seal"]}));
    assert!(crate::string(&r["error"]).starts_with("Les comptes ont changé depuis l’aperçu"), "{r}");
    let second = vu(&mut c, &id);
    assert!(second["usages"].as_array().unwrap().iter().any(|u| u["name"] == "Windows LAPS"), "{second}");
    let r = c.dire(json!({"action":"DeleteAccount","id":id,"seal":second["seal"]}));
    assert_eq!(r["ok"], true, "{r}");
    assert!(!r["data"]["accounts"].as_array().unwrap().iter().any(|a| a["id"] == id));
}
