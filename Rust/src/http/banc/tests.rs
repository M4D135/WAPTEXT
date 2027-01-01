//! Le serveur fictif tient-il le contrat que la console attend ? Chaque essai
//! passe par le client livré : connexion, cookies, refus et liste des chemins.
use super::{super::Client, pilote::ordre, *};
use crate::{clock, deploy, queries::Queries};
use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

fn essayer(compte: &str, plus: Value) -> Result<Client, String> {
    let mut tache = json!({"server":SERVEUR,"user":compte,"password":SESAME});
    tache.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone());
    Client::login(&tache, format!("wapt_server={SERVEUR}\n\0").as_bytes())
}
fn connecter(compte: &str) -> Client {
    essayer(compte, json!({})).unwrap_or_else(|e| panic!("{compte} : {e}"))
}
fn wapt(nom: &str, mut v: Value) -> Value {
    v["ordre"] = json!(nom);
    ordre(&v)
}
/// Une lecture de la console, après le relevé du parc qu’elle exige.
fn lire(c: &Client, tache: Value) -> Result<Value, String> {
    let mut q = Queries::default();
    q.run(&json!({"op":"hosts"}), |p| c.raw(p, None))?;
    q.run(&tache, |p| c.raw(p, None))
}
const PREMIER: &str = "00000000-0000-4000-8000-000000000001";

#[test]
fn la_connexion_controle_le_compte_et_renouvelle_le_cookie() {
    let banc = installer(8);
    for (compte, plus, attendu) in [
        ("inconnu", json!({}), "HTTP 401"),
        ("pilote", json!({"password":"autre"}), "HTTP 401"),
        ("code", json!({}), "code temporaire"),
        ("code", json!({"otp":"000000"}), "HTTP 401"),
    ] {
        let refus = essayer(compte, plus).err().expect("connexion refusée");
        assert!(refus.contains(attendu), "{compte} : {refus}");
    }
    let c = essayer("WXDEMO\\code", json!({"otp":"246810"}));
    // Le serveur répond le nom court : la console compare sans le domaine.
    let c = c.unwrap_or_else(|e| panic!("{e}"));
    assert!(c.writable && c.mtls && c.user == "code");
    let avant = c.cookie().clone();
    c.raw("/api/v3/ping?with_version=1", None).unwrap();
    assert_ne!(*c.cookie(), avant);
    assert_eq!(banc.etat().sessions(), 1);
    drop(c);
    let e = banc.etat();
    assert_eq!(e.sessions(), 0);
    assert!(e.demandes.last().unwrap().contains("logout"));
    assert!(e.journal.is_empty() && !e.demandes.iter().any(|d| d.contains(SESAME)));
}

#[test]
fn le_parc_lu_par_la_console_est_celui_du_serveur() {
    installer(60);
    let c = connecter("lecteur");
    let releve = lire(&c, json!({"op":"hosts"})).unwrap();
    let vus = releve["hosts"].as_array().unwrap();
    let compte = wapt("compter", json!({}));
    assert_eq!(compte["total"], vus.len());
    for etat in ["OK", "ERROR", "TO-UPGRADE"] {
        let n = vus.iter().filter(|h| h["status"] == etat).count();
        assert!(n > 0 && compte["statuts"][etat] == n, "{etat} : {n} · {compte}");
    }
    let relies = vus.iter().filter(|h| h["reachable"] == "OK").count();
    assert_eq!(compte["connectes"], relies);
    // Quatre fiches sans identité sûre, et les trois postes de l’annuaire fictif.
    let sans = |genre: &str| vus.iter().filter(|h| h["uuidIssue"] == genre).count();
    assert_eq!([sans("missing"), sans("invalid"), sans("shared")], [1, 1, 2]);
    for nom in ["P990001AA123001", "P990001AA123002", "P990001BB123001"] {
        assert!(vus.iter().any(|h| h["name"] == nom && h["fqdn"] == format!("{nom}.wxdemo.local")));
    }
    assert!(vus.iter().any(|h| h["inventory"] == "") && vus.iter().any(|h| h["site"] == ""));
    for (tache, champ) in [
        (json!({"op":"host","uuid":PREMIER}), "packages"),
        (json!({"op":"software","uuid":PREMIER}), "packages"),
        (json!({"op":"updates","uuid":PREMIER}), "packages"),
        (json!({"op":"tracking","uuid":PREMIER}), "packages"),
        (json!({"op":"catalog"}), "packages"),
    ] {
        let lu = lire(&c, tache.clone()).unwrap_or_else(|e| panic!("{tache} : {e}"));
        assert!(!lu[champ].as_array().unwrap().is_empty(), "{tache} : {lu}");
        assert_eq!(lu["warning"], "", "{tache}");
    }
    // Présent sur les 60 postes. Trois lignes d’identité partagée ou invalide sont écartées.
    let lu = lire(&c, json!({"op":"package","package":"demo-lecteur"})).unwrap();
    assert_eq!(lu["rows"].as_array().unwrap().len(), 57);
    assert!(lu["warning"].as_str().unwrap().starts_with("3 lignes ambiguës"), "{}", lu["warning"]);
    for op in ["inventory", "equipment", "agentUsers", "tasks", "server"] {
        let lu = lire(&c, json!({"op":op,"uuid":PREMIER}));
        assert!(lu.is_ok(), "{op} : {lu:?}");
    }
}

#[test]
fn toute_route_appelee_par_la_console_est_servie() {
    // Les chemins se lisent dans tout le code livré, sans ses essais. Une route
    // ajoutée dans un nouveau fichier est donc vue sans rien inscrire ici.
    let mut dossiers = vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
    let mut chemins = BTreeSet::new();
    while let Some(dossier) = dossiers.pop() {
        for entree in fs::read_dir(dossier).unwrap() {
            let fichier = entree.unwrap().path();
            let nom = fichier.file_stem().unwrap().to_string_lossy().into_owned();
            if ["banc", "essai", "session_test"].contains(&nom.as_str()) || nom.ends_with("tests") {
                continue;
            }
            if fichier.is_dir() {
                dossiers.push(fichier);
                continue;
            }
            let source = fs::read_to_string(&fichier).unwrap_or_default();
            let livre = source.split("#[cfg(test)]\nmod tests").next().unwrap();
            for bout in livre.split("/api/v").skip(1) {
                let fin = bout.find(|c: char| !c.is_ascii_alphanumeric() && !"/_".contains(c)).unwrap();
                chemins.insert(format!("/api/v{}", &bout[..fin]));
            }
        }
    }
    // L’ouverture par Windows a ses propres essais (`sso_tests.rs`).
    for sso in ["login_kerberos", "get_temp_client_cert", "user_infos"] {
        chemins.remove(&format!("/api/v3/{sso}"));
    }
    assert!(chemins.len() > 15, "{chemins:?}");
    for chemin in chemins {
        assert!(ROUTES.iter().any(|r| r.chemin == chemin), "route sans réponse : {chemin}");
    }
    // Une route inconnue ne fait pas semblant, et se note.
    let banc = installer(4);
    let c = connecter("pilote");
    let r = c.exchange("/api/v3/route_absente", None).unwrap_or_else(|e| panic!("{}", e.text));
    assert_eq!(r["http_status"], 404);
    assert_eq!(banc.etat().inconnues, ["GET /api/v3/route_absente"]);
}

#[test]
fn les_relais_de_reveil_sont_ceux_qui_repondent() {
    installer(60);
    let relais = |compte: &str| {
        let r = connecter(compte).exchange("/api/v3/connected_wol_relays", None);
        r.unwrap_or_else(|e| panic!("{}", e.text))
    };
    let r = relais("technicien");
    let postes = r["content"]["result"].as_array().unwrap();
    // Le poste 30 est relais lui aussi, mais éteint.
    let uuids = postes.iter().map(|p| p["uuid"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(uuids, ["00000000-0000-4000-8000-000000000010", "00000000-0000-4000-8000-000000000050"]);
    assert!(postes.iter().all(|p| p["host_info"]["computer_name"].is_string() && p.as_object().unwrap().len() == 3));
    assert_eq!(relais("lecteur")["http_status"], 403);
}

#[test]
fn les_colonnes_les_filtres_et_les_limites_suivent_le_serveur() {
    installer(60);
    let c = connecter("pilote");
    let postes = |suite: &str| {
        let r = c.raw(&format!("/api/v1/hosts?{suite}"), None).unwrap();
        r["content"]["result"].as_array().unwrap().clone()
    };
    let ligne = &postes("limit=1&no_default_columns=1&columns=computer_name,absente,host_info/cpu_name,main_ip")[0];
    let cles = ligne.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>();
    assert_eq!(cles, ["computer_name", "host_info/cpu_name", "main_ip", "uuid"]);
    assert!(postes("limit=1")[0]["description"].is_string());
    let dates = postes("limit=100&columns=last_seen_on");
    let dates = dates.iter().map(|p| p["last_seen_on"].as_str().unwrap()).collect::<Vec<_>>();
    assert!(dates.is_sorted_by(|a, b| a >= b));
    let compte = wapt("compter", json!({}));
    let erreurs = compte["statuts"]["ERROR"].as_u64().unwrap() as usize;
    let retards = compte["statuts"]["TO-UPGRADE"].as_u64().unwrap() as usize;
    for (suite, attendu) in [
        ("limit=7", 7),
        ("has_errors=1", erreurs),
        ("need_upgrade=1", erreurs + retards),
        ("filter=computer_name:P990001AA", 15),
        ("filter=computer_name:not%20P990001AA", 45),
        ("filter=installed_packages:demo-bureau", 12),
        ("ad_site=SITE-BB||SITE-CC", 30 - 60 / 13 / 2),
        ("uuid=00000000-0000-4000-8000-000000000001,00000000-0000-4000-8000-000000000002", 2),
        ("uuid=absent", 0),
    ] {
        let n = postes(suite).len();
        assert!(n.abs_diff(attendu) <= usize::from(suite.starts_with("ad_site")), "{suite} : {n}");
    }
    let paquets = |suite: &str| {
        let r = c.raw(&format!("/api/v3/packages{suite}"), None).unwrap();
        r["content"]["result"].as_array().unwrap().clone()
    };
    let archiveur = |l: &[Value]| {
        let siens = l.iter().filter(|p| p["package"] == "demo-archiveur");
        siens.map(|p| p["version"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    // 24.10 vient après 24.9 et 24.0 : l’ordre n’est pas celui des lettres.
    assert_eq!(archiveur(&paquets("?limit=10000")), ["24.10-1"]);
    assert_eq!(archiveur(&paquets("?newest_only=0")).len(), 3);
    assert!(paquets("").iter().all(|p| p["section"] != "group"));
    assert_eq!(paquets("?sections=group").len(), 1);
    let refus = c.raw("/api/v1/host_data?uuid=absent&field=installed_packages", None).unwrap();
    assert!(refus["content"]["success"] == false && refus["content"]["result"].is_null());
}

#[test]
fn les_lectures_de_tout_le_parc_suivent_le_serveur() {
    let banc = installer(60);
    banc.etat().postes[9].fiche["wapt_status"]["pending_reboot_reasons"] = json!(["Windows Update"]);
    let c = connecter("pilote");
    let tout = lire(&c, json!({"op":"fleetRead"})).unwrap();
    // Quatre fiches sans identité sûre et deux postes jamais inventoriés manquent.
    assert_eq!(tout["software"].as_array().unwrap().len(), 54);
    assert!(!tout["software"].as_array().unwrap().contains(&json!("00000000-0000-4000-8000-000000000023")));
    let redemarrer = tout["reboot"].as_object().unwrap();
    assert_eq!(redemarrer["00000000-0000-4000-8000-000000000010"], true);
    assert_eq!(redemarrer[PREMIER], false);
    assert!(!redemarrer.contains_key("00000000-0000-4000-8000-000000000008"), "agent ancien : inconnu");
    let trouve = lire(&c, json!({"op":"fleetSoftware","name":"archiveur"})).unwrap();
    let anciens = trouve["rows"].as_array().unwrap().iter().filter(|r| r["version"] == "24.0").count();
    assert_eq!((trouve["names"].as_u64(), anciens), (Some(1), 14), "{trouve}");
    let absent = lire(&c, json!({"op":"fleetSoftware","name":"introuvable"})).unwrap();
    assert_eq!((absent["names"].as_u64(), absent["rows"].as_array().unwrap().len()), (Some(0), 0));
    let connus = lire(&c, json!({"op":"fleetUpdates"})).unwrap();
    assert_eq!(connus["updates"].as_array().unwrap().len(), 2);
    let pose = lire(&c, json!({"op":"fleetUpdate","kb":"5099001"})).unwrap();
    let manque = pose["rows"].as_array().unwrap().iter().filter(|r| r["status"] == "PENDING").count();
    assert_eq!(manque, 11, "{pose}");
    let audit = json!({"op":"fleetAudit","preset":"secureBoot","uuids":[PREMIER,"00000000-0000-4000-8000-000000000023"]});
    let valeurs = lire(&c, audit).unwrap();
    assert_eq!((&valeurs["rows"][0]["read"], &valeurs["rows"][1]["read"]), (&json!(true), &json!(false)));
    // Un compte de site ne compte que ses postes. Un compte sans lecture reçoit un refus.
    let nord = lire(&connecter("nord"), json!({"op":"fleetSoftware","name":"archiveur"})).unwrap();
    assert!(nord["rows"].as_array().unwrap().len() < trouve["rows"].as_array().unwrap().len());
    let refus = connecter("inscription").raw("/api/v3/windows_updates?columns=update_id", None).unwrap();
    assert_eq!(refus["http_status"], 403);
    let e = banc.etat();
    assert!(e.journal.is_empty() && e.inconnues.is_empty());
}

#[test]
fn chaque_compte_ne_voit_et_ne_change_que_ce_qui_lui_revient() {
    let banc = installer(60);
    // Un compte sans droit de lecture : le refus est un 403, pas une liste vide.
    let c = connecter("inscription");
    assert_eq!(c.raw("/api/v1/hosts?limit=5", None).unwrap()["http_status"], 403);
    let c = connecter("nord");
    let vus = lire(&c, json!({"op":"hosts"})).unwrap();
    assert_eq!(vus["hosts"].as_array().unwrap().len(), 30);
    let hors = "/api/v1/host_data?uuid=00000000-0000-4000-8000-000000000003&field=installed_packages";
    assert_eq!(c.raw(hors, None).unwrap()["content"]["success"], false);
    // Un lecteur ne modifie pas les droits. La demande est partie et se voit.
    let c = connecter("lecteur");
    let r = c.raw("/api/v3/users_acls", Some(json!([{"id":2,"_update_status":3}]))).unwrap();
    assert_eq!(r["http_status"], 403);
    let e = banc.etat();
    assert_eq!((e.journal.len(), &e.journal[0]["refus"]), (1, &json!(true)));
    assert_eq!(e.droits.len(), e.comptes.len());
}

#[test]
fn une_panne_atteint_la_console_comme_sur_le_reseau() {
    let banc = installer(8);
    let c = connecter("pilote");
    let parc = "/api/v1/hosts?limit=5";
    for (panne, attendu) in [
        (json!({"genre":"code","code":503}), "HTTP 503"),
        (json!({"genre":"illisible"}), "invalide"),
        (json!({"genre":"coupee"}), "inaccessible"),
        (json!({"genre":"perdue"}), "Délai HTTP"),
    ] {
        let mut v = panne.clone();
        v["route"] = json!("hosts");
        wapt("panne", v);
        let refus = c.raw(parc, None).unwrap_err();
        assert!(refus.contains(attendu), "{panne} : {refus}");
        assert_eq!(c.raw(parc, None).unwrap()["http_status"], 200, "une seule fois");
    }
    wapt("panne", json!({"route":"hosts","genre":"code","code":429,"attente":"30"}));
    assert_eq!(c.raw(parc, None).unwrap()["http_status"], 429);
    assert_eq!(crate::http::cause::reading().wait, Some(30));
    // Une panne peut ne viser qu’une partie d’une fiche.
    wapt("panne", json!({"route":"host_data?field=wsusupdates","genre":"refus","fois":9}));
    let fiche = |champ: &str| {
        let r = c.raw(&format!("/api/v1/host_data?uuid={PREMIER}&field={champ}"), None).unwrap();
        r["content"]["success"] == true
    };
    assert!(fiche("installed_packages") && !fiche("wsusupdates") && !fiche("wsusupdates"));
    wapt("sansPanne", json!({}));
    assert!(fiche("wsusupdates"));
    wapt("expirer", json!({}));
    assert!(c.raw(parc, None).unwrap_err().contains("expirée") && c.closed());
    // Une session perdue ne se déconnecte pas une seconde fois.
    drop(c);
    assert!(!banc.etat().demandes.iter().any(|d| d.contains("logout")));
}

#[test]
fn wapt_2_7_garde_ses_differences() {
    let banc = installer(8);
    wapt("version", json!({"version":"2.7.0"}));
    let c = connecter("pilote");
    assert!(!c.writable && c.version == "2.7.0");
    for _ in 0..2 {
        let lu = lire(&c, json!({"op":"package","package":"demo-lecteur"})).unwrap();
        assert_eq!(lu["rows"].as_array().unwrap().len(), 8);
    }
    let vues = banc.etat().demandes.iter().filter(|d| d.contains("hosts_for_package")).cloned().collect::<Vec<_>>();
    let verbes = vues.iter().map(|d| d.split(' ').next().unwrap()).collect::<Vec<_>>();
    // Un seul essai en GET par session, puis toujours en POST.
    assert_eq!(verbes, ["GET", "POST", "POST"]);
    let droits = c.admin("/api/v3/users_acls", None).unwrap();
    assert!(droits[0]["name"] == "pilote" && droits[0]["username"].is_null());
}

/// Une demande préparée et envoyée par le code livré, avec le client fictif.
fn envoyer(op: &str, paquet: &str, uuids: &[&str]) -> Value {
    lancer(op, paquet, uuids, || false)
}
fn lancer(op: &str, paquet: &str, uuids: &[&str], arret: impl Fn() -> bool) -> Value {
    // Deux essais envoient en même temps. Chaque envoi a son propre client.
    static NUMERO: AtomicU32 = AtomicU32::new(0);
    let numero = NUMERO.fetch_add(1, Ordering::Relaxed);
    let dossier = std::env::temp_dir().canonicalize().unwrap();
    let dossier = dossier.join(format!("wx-banc-{}-{numero}", std::process::id()));
    client::poser(&dossier);
    let profil = dossier.join("waptconsole.ini");
    fs::write(&profil, "[global]\n").unwrap();
    let c = connecter("pilote");
    let postes = lire(&c, json!({"op":"hosts"})).unwrap();
    let plan = deploy::plan(
        &json!({"op":op,"package":paquet,"uuids":uuids}),
        postes["hosts"].as_array().unwrap(),
    );
    let exe = dossier.join("wapt").join("wapt-get.exe");
    let bilan = plan.unwrap().execute(&exe, &profil, arret, |_| ());
    fs::remove_dir_all(&dossier).unwrap();
    bilan.unwrap()
}
#[test]
fn une_demande_devient_une_tache_puis_change_le_poste() {
    let banc = installer(8);
    let (un, deux) = (PREMIER, "00000000-0000-4000-8000-000000000002");
    wapt("echec", json!({"poste":deux,"paquet":"demo-agenda"}));
    let bilan = envoyer("install", "demo-agenda", &[un, deux]);
    assert_eq!((&bilan["sent"], &bilan["unknown"]), (&json!(2), &json!(0)), "{bilan}");
    let etat = |cle: &str| wapt("poste", json!({"poste":cle}));
    let c = connecter("pilote");
    let file = || lire(&c, json!({"op":"tasks","uuid":un})).unwrap();
    assert_eq!((&file()["counts"]["pending"], &file()["running"]), (&json!(1), &Value::Null));
    assert_eq!(file()["pending"][0]["package"], "demo-agenda");
    // Le temps réel ne fait rien avancer. L’horloge de la console, si.
    clock::avancer(Duration::from_secs(30));
    pilote::avancer();
    // Dix secondes sur quarante, plus le temps que l’essai a pris jusqu’ici.
    let progres = file()["running"]["progress"].as_f64().unwrap();
    assert!(file()["counts"]["pending"] == 0 && (25.0..100.0).contains(&progres), "{progres}");
    clock::avancer(Duration::from_secs(60));
    pilote::avancer();
    assert_eq!((&file()["counts"]["done"], &file()["running"]), (&json!(1), &Value::Null));
    let pose = |v: &Value| v["paquets"].as_array().unwrap().iter().find(|p| p["nom"] == "demo-agenda").cloned();
    assert_eq!(pose(&etat(un)).unwrap(), json!({"nom":"demo-agenda","version":"3.4-1","etat":"OK","audit":null}));
    // L’échec prévu se voit partout : paquet, statut du poste et file.
    assert_eq!(pose(&etat(deux)).unwrap()["etat"], "ERROR");
    assert_eq!((&etat(deux)["statut"], &etat(un)["statut"]), (&json!("ERROR"), &json!("OK")));
    let journal = wapt("journal", json!({}));
    assert_eq!(journal.as_array().unwrap().len(), 2);
    assert_eq!(journal[0]["action"], "trigger_install_packages");
    envoyer("remove", "demo-agenda", &[un]);
    assert_eq!(wapt("taches", json!({"etape":"finir"})), 1);
    assert_eq!(pose(&etat(un)), None);
    // Une mise à niveau vide la liste des retards.
    let sept = "00000000-0000-4000-8000-000000000007";
    assert_eq!(etat(sept)["statut"], "TO-UPGRADE");
    envoyer("upgrade", "", &[sept]);
    wapt("taches", json!({"etape":"finir","poste":sept}));
    assert_eq!(etat(sept)["statut"], "OK");
    envoyer("update", "", &[sept]);
    assert_eq!(wapt("taches", json!({"etape":"annuler","poste":sept})), 1);
    assert_eq!(etat(sept)["file"]["cancelled"].as_array().unwrap().len(), 1);
    drop(c);
    assert!(banc.etat().inconnues.is_empty());
    clock::remettre();
}
#[test]
fn le_client_fictif_joue_les_refus_et_les_reponses_perdues() {
    installer(8);
    let bilan = |attendu: &str, envoyes: usize| {
        let b = envoyer("install", "demo-agenda", &[PREMIER]);
        assert_eq!(b[attendu], 1, "{attendu} : {b}");
        let journal = wapt("journal", json!({}));
        assert_eq!(journal.as_array().unwrap().len(), envoyes, "{attendu}");
    };
    // La demande est partie et la tâche existe, mais la console ne peut pas le savoir.
    wapt("panne", json!({"route":"trigger-action","genre":"perdue"}));
    bilan("unknown", 1);
    assert_eq!(wapt("taches", json!({"etape":"annuler"})), 1);
    wapt("panne", json!({"route":"trigger-action","genre":"illisible"}));
    bilan("unknown", 1);
    wapt("panne", json!({"route":"trigger-action","genre":"coupee"}));
    bilan("failed", 0);
    wapt("panne", json!({"route":"trigger-action","genre":"lente","ms":20}));
    bilan("sent", 1);
    // Arrêt demandé quand le serveur a déjà la première demande : elle reste à vérifier.
    wapt("panne", json!({"route":"trigger-action","genre":"lente","ms":20_000}));
    let deux = "00000000-0000-4000-8000-000000000002";
    let recue = || !courant().unwrap().etat().journal.is_empty();
    let b = lancer("install", "demo-agenda", &[PREMIER, deux], recue);
    assert_eq!((&b["unknown"], &b["skipped"], &b["cancelled"]), (&json!(1), &json!(1), &json!(true)));
    assert_eq!(wapt("journal", json!({})).as_array().unwrap().len(), 1);
    wapt("panne", json!({"route":"list-hosts","genre":"refus"}));
    bilan("failed", 0);
    wapt("signataire", json!({"compte":"lecteur"}));
    bilan("failed", 1);
    // Un poste sans liaison : le serveur accepte la demande et ne la transmet pas.
    wapt("signataire", json!({"compte":"technicien"}));
    wapt("liaison", json!({"poste":PREMIER,"present":false}));
    bilan("unknown", 1);
}

#[test]
fn les_droits_et_la_reinstallation_se_relisent_apres_ecriture() {
    let banc = installer(8);
    let c = connecter("pilote");
    let mut droits = crate::permissions::Permissions::default();
    let mut jouer = |v: Value| droits.run(&v, "pilote", |p, b| c.admin(p, b));
    jouer(json!({"op":"PermissionsList"})).unwrap();
    let apercu = jouer(json!({"op":"PermissionsPreview","id":2,"changes":{"run_report":true}})).unwrap();
    assert!(banc.etat().journal.is_empty());
    let fait = jouer(json!({"op":"PermissionsApply","token":apercu["token"],"answer":"lecteur"})).unwrap();
    assert!(fait["message"].as_str().unwrap().contains("vérifiés"), "{fait}");
    assert_eq!(banc.etat().droits[1]["acls"], json!({"run_report":true,"view":true}));
    // Le droit vaut dès la connexion suivante de ce compte.
    let rapports = connecter("lecteur").raw("/api/v3/reporting_list", None).unwrap();
    assert_eq!(rapports["content"]["success"], true);
    // Un autre administrateur passe entre l’aperçu et l’envoi : rien ne part.
    jouer(json!({"op":"PermissionsList"})).unwrap();
    let apercu = jouer(json!({"op":"PermissionsPreview","id":2,"changes":{"run_report":false}})).unwrap();
    wapt("droits", json!({"compte":"lecteur","droits":{"view":true,"edit_report":true}}));
    let refus = jouer(json!({"op":"PermissionsApply","token":apercu["token"],"answer":"lecteur"}));
    assert!(refus.unwrap_err().contains("Rechargez"));
    assert_eq!(banc.etat().journal.len(), 1);

    let postes = lire(&c, json!({"op":"hosts"})).unwrap();
    let postes = postes["hosts"].as_array().unwrap();
    let mut images = crate::imaging::Imaging::default();
    let cibles = json!([PREMIER, "00000000-0000-4000-8000-000000000002"]);
    let demande = json!({"op":"ImagingPrepare","mode":"schedule","uuids":cibles,"configId":1});
    // L’image du serveur doit avoir été examinée pendant la session.
    let refus = images.run(&demande, postes, |p, b| c.admin(p, b)).unwrap_err();
    assert!(refus.contains("Image ISO non inspectée"), "{refus}");
    images.inspected(&mut json!({"files":[{"path":"WADS/Win11-demo.iso","kind":"iso","status":"OK"}]}));
    let mut jouer = |v: Value| images.run(&v, postes, |p, b| c.admin(p, b));
    let liste = jouer(json!({"op":"ImagingList","uuids":cibles})).unwrap();
    // Le réglage dont l’image manque ne se propose pas.
    assert!(liste.to_string().contains("Windows 11 démo") && !liste.to_string().contains("Windows 10 démo"));
    let apercu = jouer(demande).unwrap();
    let fait = jouer(json!({"op":"ImagingConfirm","uuids":cibles,"token":apercu["token"],"answer":apercu["answer"]}));
    let fait = fait.unwrap();
    assert_eq!(fait["confirmed"], true, "{fait}");
    let e = banc.etat();
    assert!(e.images.postes.len() == 2 && e.images.postes.iter().all(|f| f["waiting_to_deploy"] == true));
}

#[test]
fn les_gestes_sur_une_fiche_agissent_une_fois() {
    let banc = installer(8);
    let c = connecter("pilote");
    // Ces trois routes ne sont pas encore ouvertes à la page : l’échange est direct.
    let envoi = |route: &str, corps: Value| {
        let r = c.exchange(&format!("/api/v3/{route}"), Some(corps)).unwrap_or_else(|e| panic!("{}", e.text));
        r["content"]["result"].clone()
    };
    let hors_ligne = "00000000-0000-4000-8000-000000000003";
    assert_eq!(envoi("trigger_wakeonlan", json!({"uuids":[hors_ligne]})), json!(["02:00:00:00:00:03"]));
    let r = envoi("trigger_waptwua_scan", json!({"uuid":[PREMIER, hors_ligne]}));
    assert_eq!((r["success"][0]["uuid"].as_str(), r["errors"][0]["uuid"].as_str()), (Some(PREMIER), Some(hors_ligne)));
    assert_eq!(envoi("trigger_host_action", json!({"uuid":PREMIER,"action":"trigger_cancel_tasks","id":[1],"signature":"fictive"})), json!([]));
    envoi("hosts_delete", json!({"uuids":[hors_ligne],"delete_inventory":true,"delete_packages":false}));
    let adresses = c.exchange(&format!("/api/v3/hosts_mac_broadcast?uuids={PREMIER}"), None);
    let adresses = adresses.unwrap_or_else(|e| panic!("{}", e.text));
    assert_eq!(adresses["content"]["result"], json!({"192.0.2.255":["02:00:00:00:00:01"]}));
    let e = banc.etat();
    assert_eq!((e.postes.len(), e.journal.len()), (7, 4));
}

#[test]
fn mes_droits_et_les_roles_se_lisent_sans_rien_modifier() {
    let banc = installer(4);
    let lire = |c: &Client, demande: Value| Queries::default().run(&demande, |p| c.raw(p, None)).unwrap();
    let c = connecter("lecteur");
    let miens = || lire(&c, json!({"op":"myRights"}));
    assert_eq!((&miens()["state"], &miens()["acls"]), (&json!("ok"), &json!({"view":true})));
    // Le droit change pendant la session, puis la consultation est retirée : 403, session gardée.
    wapt("droits", json!({"compte":"lecteur","droits":{"view":true,"run_report":true}}));
    assert_eq!(miens()["acls"]["run_report"], true);
    wapt("droits", json!({"compte":"lecteur","droits":{"register_host":true}}));
    assert_eq!(miens()["state"], "denied");
    assert!(!c.closed());

    let roles = |c: &Client| lire(c, json!({"op":"roles","mine":c.rights["roles"],"entire":true}));
    assert_eq!(roles(&connecter("pilote"))["state"], "old");
    banc.etat().version = "2.7.0".into();
    assert_eq!(connecter("technicien").rights["roles"], json!(["equipe-nord", "role-retire"]));
    assert_eq!(roles(&connecter("technicien"))["state"], "denied");
    let r = roles(&connecter("pilote"));
    let vus = r["rows"].as_array().unwrap().iter().map(|r| format!("{} {} {}", r["name"], r["level"], r["accounts"]));
    assert_eq!(vus.collect::<Vec<_>>().join(", ").replace('"', ""),
        "equipe-nord defined 2, equipe-parc defined 0, renfort-ete expired 0, role-retire undefined 1");
    // La liste des comptes de la 2.7 se lit, et rien ne s’y modifie.
    let c = connecter("pilote");
    let mut droits = crate::permissions::Permissions::default();
    let liste = droits.run(&json!({"op":"PermissionsList"}), "pilote", |p, b| c.admin(p, b)).unwrap();
    assert_eq!((liste["accounts"].as_array().unwrap().len(), &liste["roles"]), (6, &json!(true)));
    let e = banc.etat();
    assert!(e.journal.is_empty() && e.inconnues.is_empty());
}

#[test]
fn les_controles_du_serveur_ne_changent_rien() {
    let banc = installer(4);
    let c = connecter("pilote");
    let carte = |c: &Client, nom: &str| {
        Queries::default().run(&json!({"op":"serverCard","card":nom}), |p| c.raw(p, None)).unwrap()
    };
    for nom in ["clock", "licences", "cabs", "sync", "settings", "logons", "admins"] {
        assert_eq!(carte(&c, nom)["state"], "ok", "{nom}");
    }
    assert_eq!(carte(&c, "logons")["rows"][0]["count"], 2);
    assert!(!carte(&c, "licences").to_string().contains("FICTIF"));
    assert_eq!(carte(&c, "clock")["level"], "ok");
    banc.etat().version = "2.7.0".into();
    let mut recents = carte(&c, "admins");
    banc.etat().version = "2.6.1".into();
    // Le rôle qui porte l’administration est la seule différence.
    assert_eq!(recents["roles"].take(), 1);
    recents["roles"] = json!(0);
    assert_eq!(recents, carte(&c, "admins"));
    // Un compte de consultation garde ses cartes et n’en perd pas sa session.
    let c = connecter("lecteur");
    for (nom, etat) in [("licences", "denied"), ("logons", "denied"), ("admins", "denied"), ("sync", "ok"), ("cabs", "ok")] {
        assert_eq!(carte(&c, nom)["state"], etat, "{nom}");
    }
    assert!(!c.closed());
    let e = banc.etat();
    assert!(e.journal.is_empty() && e.inconnues.is_empty());
}
