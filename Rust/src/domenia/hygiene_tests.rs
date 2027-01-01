use super::*;

const DAY: u64 = 90;
fn id(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}
fn dn(name: &str) -> String {
    format!("CN={name},OU=Essai,{}", crate::enterprise::active().scope)
}
fn compte(n: usize, name: &str, more: Value) -> Value {
    let mut row = json!({"id":id(n),"kind":"user","name":name,"account":name.to_lowercase(),"dn":dn(name),
        "enabled":true,"locked":false,"pwdNever":false,"pwdExpired":false,"accountExpiry":"never","pwdExpiry":"future","lastLogonDays":3});
    for (k, v) in more.as_object().unwrap() {
        row[k] = v.clone();
    }
    row
}
fn lue(more: Value) -> Value {
    let mut r = json!({"flags":512,"primary":"usual","primaryPrivileged":false,"manager":true,"spn":false,"admin":false,"constrained":false,"links":[],"groupsRead":true});
    for (k, v) in more.as_object().unwrap() {
        r[k] = v.clone();
    }
    json!({ "review": r })
}
fn retenus<'a>(view: &str, rows: &'a [Value]) -> (Vec<&'a str>, usize) {
    let found = search(find(view).unwrap(), rows, &[], DAY);
    (found.hits.iter().map(|h| field(h.row, "name")).collect(), found.unknown)
}

/// Une donnée absente n’entre jamais dans la liste et se compte à part.
#[test]
fn chaque_liste_ecarte_les_dates_inconnues() {
    let rows = [
        compte(1, "Ancien", json!({"lastLogonDays":400})),
        compte(2, "Limite", json!({"lastLogonDays":90})),
        compte(3, "Récent", json!({"lastLogonDays":89})),
        compte(4, "Sans date", json!({"lastLogonDays":null})),
        compte(5, "Parti", json!({"enabled":false,"lastLogonDays":200})),
        compte(6, "Parti sans date", json!({"enabled":false,"lastLogonDays":null})),
        compte(7, "Verrou", json!({"locked":true})),
        compte(8, "Verrou inconnu", json!({"locked":null})),
        compte(9, "Éternel", json!({"pwdNever":true,"pwdExpiry":"never"})),
        compte(10, "Bientôt", json!({"accountExpiry":"soon"})),
        compte(11, "Échu", json!({"pwdExpiry":"expired","pwdExpired":true})),
        compte(12, "Sans échéance lue", json!({"accountExpiry":null})),
        json!({"id":id(13),"kind":"group","name":"GG","dn":dn("GG")}),
    ];
    assert_eq!(retenus("inactive", &rows), (vec!["Ancien", "Limite"], 1));
    assert_eq!(retenus("retire", &rows), (vec!["Parti"], 1));
    assert_eq!(retenus("disabled", &rows), (vec!["Parti", "Parti sans date"], 0));
    assert_eq!(retenus("locked", &rows), (vec!["Verrou"], 1));
    assert_eq!(retenus("never", &rows).0, ["Éternel"]);
    let (mut names, unknown) = retenus("expiring", &rows);
    names.sort_unstable();
    assert_eq!((names, unknown), (vec!["Bientôt", "Échu"], 1));
    // Une ancienne copie ne dit que l’échéance.
    let copie = compte(1, "Copie", json!({"pwdNever":null,"pwdExpiry":"never"}));
    assert!(matches!(verdict("never", &copie, DAY), Yes(_)));
    let muette = compte(1, "Muette", json!({"pwdNever":null,"pwdExpiry":""}));
    assert!(matches!(verdict("never", &muette, DAY), Unknown));
}

#[test]
fn doublons_et_unites_se_lisent_sans_fausse_fusion() {
    let mut rows = vec![
        compte(1, "Camille Exemple", json!({})),
        compte(2, "camille exemple", json!({})),
        compte(3, "Sacha", json!({})),
        json!({"id":id(4),"kind":"computer","name":"P1","dns":"p1.exemple.test","dn":dn("P1")}),
        json!({"id":id(5),"kind":"computer","name":"P2","dns":"P1.exemple.test","dn":dn("P2")}),
        json!({"id":"","kind":"computer","name":"P3","dns":"p1.exemple.test","dn":dn("P3")}),
    ];
    assert_eq!(retenus("twins", &rows), (vec!["Camille Exemple", "camille exemple", "P1", "P2"], 1));
    // Une identité répétée reste visible, mais n’ouvre aucune autre liste. Les
    // trois postes n’ont pas d’état lu.
    rows.push(compte(3, "Sacha bis", json!({"enabled":false})));
    assert_eq!(retenus("disabled", &rows), (vec![], 4));
    let base = "OU=Essai,DC=exemple,DC=test";
    let unite = |name: &str, parent: &str, count: Value, at: Value, warning: &str| json!({"id":id(count.as_u64().unwrap_or(9) as usize + 50),"name":name,"dn":format!("OU={name},{parent}"),"count":count,"at":at,"warning":warning});
    let units = [
        json!({"name":"Essai","dn":base,"count":0,"at":1,"warning":""}),
        unite("Vide", base, json!(0), json!(1), ""),
        unite("Archives", base, json!(2), json!(1), ""),
        unite("Non lue", base, json!(null), json!(null), ""),
        unite("Partielle", base, json!(0), json!(1), "Lecture partielle"),
        unite("archives", &format!("OU=Vide 2,{base}"), json!(0), json!(1), ""),
    ];
    let vides = search(find("empty").unwrap(), &[], &units, DAY);
    assert_eq!(vides.hits.iter().map(|h| h.unit.unwrap()).collect::<Vec<_>>(), [5, 1]);
    assert_eq!(vides.unknown, 2);
    let memes = search(find("names").unwrap(), &[], &units, DAY);
    assert_eq!(memes.hits.iter().map(|h| h.unit.unwrap()).collect::<Vec<_>>(), [2, 5]);
}

/// SID connu, protection et nom ressemblant restent trois constats.
#[test]
fn les_groupes_se_distinguent_et_le_chemin_est_nomme() {
    let groups = [
        json!({"dn":dn("GG Relais"),"sidRead":true,"whole":true,"parents":[1,2,3,0]}),
        json!({"dn":dn("Pilotage"),"sidRead":true,"privileged":true,"whole":true,"parents":[]}),
        json!({"dn":dn("GG Ancien"),"sidRead":true,"adminMarker":true,"whole":true,"parents":[]}),
        json!({"dn":dn("Admins du domaine"),"sidRead":true,"whole":true,"parents":[]}),
        json!({"dn":dn("GG Coupé"),"sidRead":true,"whole":false,"parents":[]}),
    ];
    let mut rows = [
        compte(1, "Relais", lue(json!({"links":[0]}))),
        compte(2, "Direct", lue(json!({"links":[1]}))),
        compte(3, "Rien", lue(json!({}))),
        compte(4, "Coupé", lue(json!({"links":[4]}))),
        compte(5, "Hors champ", lue(json!({"links":[99]}))),
    ];
    mark(&mut rows, &groups);
    assert_eq!(rows[0]["review"]["sensitive"], json!([
        "Groupe à privilèges reconnu par SID · Pilotage, par GG Relais",
        "Protection actuelle ou passée (adminCount = 1) · GG Ancien, par GG Relais",
        "Nom usuel à vérifier · Admins du domaine, par GG Relais"]));
    assert_eq!(rows[1]["review"]["sensitive"], json!(["Groupe à privilèges reconnu par SID · Pilotage"]));
    assert_eq!(retenus("privileged", &rows), (vec!["Relais", "Direct"], 1));
}

#[test]
fn un_privilege_se_signale_sans_verdict_et_un_manque_se_dit() {
    let faits = |more: Value, own: Value| {
        let mut row = compte(1, "Essai", lue(more));
        for (k, v) in own.as_object().unwrap() {
            row[k] = v.clone();
        }
        match verdict("privileged", &row, DAY) {
            Yes(facts) => facts,
            No => vec!["non".into()],
            Unknown => vec!["inconnu".into()],
        }
    };
    assert_eq!(faits(json!({}), json!({"pwdNever":true})), ["non"]);
    for (more, attendu) in [
        (json!({"flags":512|0x8_0000}), "Délégation Kerberos vers tous les services"),
        (json!({"flags":512|0x100_0000}), "Délégation avec changement de protocole"),
        (json!({"constrained":true}), "Délégation Kerberos vers des services choisis"),
        (json!({"flags":512|0x80}), "Mot de passe stocké de façon réversible"),
        (json!({"admin":true}), "Protection actuelle ou passée (adminCount = 1)"),
        (json!({"primary":"unusual"}), "Groupe principal inhabituel"),
        (json!({"primary":"unusual","primaryPrivileged":true}), "Groupe principal à privilèges reconnu par SID"),
    ] {
        assert_eq!(faits(more, json!({})), [attendu]);
    }
    // Chaque manque suffit à ne pas conclure à l’absence.
    for key in ["flags", "constrained", "admin", "primary", "groupsRead"] {
        assert_eq!(faits(json!({ key: null }), json!({})), ["inconnu"], "{key}");
    }
    let facts = faits(json!({"admin":true,"constrained":null}), json!({"pwdNever":true,"enabled":false}));
    assert_eq!(facts, ["Protection actuelle ou passée (adminCount = 1)", "Mot de passe sans expiration", "Non lu : délégation"]);
    let facts = faits(json!({"sensitive":["Groupe à privilèges reconnu par SID · X"]}), json!({"enabled":false}));
    assert_eq!(facts[1], "Compte désactivé, toujours membre");
}

#[test]
fn un_compte_de_service_porte_un_indice_prouve() {
    let indice = |name: &str, spn: Value| match verdict("service", &compte(1, name, lue(json!({ "spn": spn }))), DAY) {
        Yes(facts) => facts[0].split(' ').next().unwrap().to_owned(),
        No => "non".into(),
        Unknown => "non lu".into(),
    };
    assert_eq!(indice("Camille", json!(true)), "Probable");
    for name in ["svc-relais", "Relais service", "srv_copie", "SVCCopie"] {
        assert_eq!(indice(name, json!(false)), "À", "{name}");
        assert_eq!(indice(name, json!(null)), "Inconnu", "{name}");
    }
    assert_eq!(indice("Servane", json!(false)), "non");
    assert_eq!(indice("Servane", json!(null)), "non lu");
    assert_eq!(indice("krbtgt", json!(true)), "non");
}

/// Une copie effacée ou remplacée ne reste pas à l’écran, une copie limitée le dit.
#[test]
fn la_copie_se_relit_en_revenant_sur_l_onglet() {
    let mut s = State::default();
    let mut ouvrir = |copies: Value, key: Value| {
        let html = s.run(&json!({"op":"adHygiene","key":key}), &[], &[], &mut |q| {
            assert_eq!((field(q, "action"), field(q, "op")), ("DirectoryDesk", "load"), "aucune question à l’annuaire");
            Ok(json!({"revision":1,"data":{"snapshots":copies}}))
        });
        field(&html.unwrap(), "html").to_owned()
    };
    let copie = |name: &str, kind: &str| json!([{"at":1_700_000_000,"base":"","criteria":{"search":{"kind":kind,"query":"","recursive":true}},"rows":[compte(1, name, json!({"enabled":false}))]}]);
    assert!(!ouvrir(copie("Première", "all"), json!("de:copy")).contains("Lecture limitée"));
    ouvrir(copie("Première", "all"), json!("disabled"));
    let html = ouvrir(copie("Seconde", "user"), json!(""));
    assert!(html.contains("Seconde") && !html.contains("Première") && html.contains("Lecture limitée par un type d’objet"), "{html}");
    let html = ouvrir(json!([]), json!(""));
    assert!(html.contains("Aucune copie locale") && !html.contains("Seconde"), "{html}");
    assert!(ouvrir(Value::Null, json!("de:copy")).contains("Aucune copie locale"));
}

#[test]
fn l_ecran_ne_lit_que_sur_demande() {
    let mut s = State::default();
    let mut lectures = vec![];
    let mut run = |s: &mut State, form: Value| {
        s.run(&form, &[], &[], &mut |q| {
            lectures.push(q.clone());
            if q["action"] == "DirectoryBrowse" && q["op"] == "review" {
                return Ok(json!({"op":"review","base":q["base"],"unproven":1,"groups":[],"partial":false,"warning":"",
                    "rows":[compte(1, "svc <copie>", lue(json!({"spn":true})))]}));
            }
            Err("Lecture inattendue".into())
        })
    };
    let vue = run(&mut s, json!({"op":"adHygiene"})).unwrap();
    assert!(field(&vue, "html").contains("Aucun relevé"));
    assert!(run(&mut s, json!({"op":"adHygiene","key":"inconnue"})).is_err());
    assert!(run(&mut s, json!({"op":"adHygiene","key":"inactive","days":"1"})).is_err());
    let vue = run(&mut s, json!({"op":"adAccountReview","key":"service"})).unwrap();
    let html = field(&vue, "html");
    let liste = feuille::sheets(html).into_iter().find(|s| s["id"] == "ad-hygiene").unwrap();
    assert_eq!(liste["rows"][0]["c"][0], json!({"t":"svc <copie>","o":"openObject","k":format!("user:{}", id(1)),"h":dn("svc <copie>")}));
    assert_eq!(liste["rows"][0]["c"][1], "Probable · nom principal de service enregistré");
    assert!(!html.contains("svc <copie>") && html.contains("1 compte sans preuve"));
    // Changer de liste ne relit rien.
    run(&mut s, json!({"op":"adHygiene","key":"privileged"})).unwrap();
    assert_eq!(lectures.iter().filter(|q| q["action"] == "DirectoryBrowse").count(), 1);
}

/// Toute la liste est remise à la page. Un relevé du même endroit garde les filtres posés.
#[test]
fn une_longue_liste_se_lit_sans_pages() {
    let mut s = State::default();
    let mut ouvrir = |base: &str, nombre: usize| {
        let lignes = (1..=nombre).map(|n| compte(n, &format!("Parti {n:03}"), json!({"enabled":false,"account":format!("parti{n}")}))).collect::<Vec<_>>();
        let copie = json!([{"at":1_700_000_000,"base":base,"criteria":{"search":{"kind":"all","query":"","recursive":true}},"rows":lignes}]);
        let mut lire = |form: Value| s.run(&form, &[], &[], &mut |_| Ok(json!({"revision":1,"data":{"snapshots":copie}}))).unwrap();
        lire(json!({"op":"adHygiene","key":"de:copy"}));
        let html = lire(json!({"op":"adHygiene","key":"disabled"}));
        feuille::sheets(field(&html, "html")).into_iter().find(|s| s["id"] == "ad-hygiene").unwrap()
    };
    let premiere = ouvrir("OU=Un,DC=exemple,DC=test", 135);
    assert_eq!(premiere["rows"].as_array().unwrap().len(), 135);
    assert_eq!(premiere["rows"][134]["c"][0]["t"], "Parti 135");
    assert_eq!(premiere["scope"], ouvrir("OU=Un,DC=exemple,DC=test", 2)["scope"]);
    assert_ne!(premiere["scope"], ouvrir("OU=Deux,DC=exemple,DC=test", 2)["scope"]);
}
