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
];

/// Joue une panne sur chaque geste préparé dans un domaine neuf.
fn chaque(panne: impl Fn(&str), juger: impl Fn(&str, &Value, bool, usize)) {
    for geste in GESTES {
        let mut c = Console::ouvrir();
        let dn = (geste.preparer)(&mut c);
        panne(&dn);
        ecritures();
        let avant = photographie();
        let r = c
            .confirmer(geste.operation)
            .unwrap_or_else(|e| json!({"verified":false,"refus":e}));
        let recues = ecritures();
        juger(geste.operation, &r, photographie() == avant, recues.len());
    }
}

#[test]
fn sans_panne_chaque_geste_aboutit_en_un_seul_envoi() {
    chaque(
        |_| (),
        |op, r, intact, envois| {
            assert_eq!(r["verified"], true, "{op}");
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
        assert!(c.repondre(&question, false, "").is_err());
        c.compte(DELEGUE);
        assert!(c.demander(json!({"op":op})).is_err(), "{op}");
        assert_eq!(photographie(), avant, "{op}");
        assert!(ecritures().is_empty(), "{op}");
    }
}
