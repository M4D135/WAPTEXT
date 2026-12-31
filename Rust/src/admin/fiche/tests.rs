//! Serveur WAPT fictif : refus, réponse incertaine, relecture et copie avant retrait.
use super::*;
use crate::directory::banc::fichiers;
use crate::http::essai::{client, Reponse};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
const B: &str = "4C4C4544-0042-3010-8051-B4C04F4A3133";
const WAKE: &str = "/api/v3/trigger_wakeonlan";
const SCAN: &str = "/api/v3/trigger_waptwua_scan";
const REMOVE: &str = "/api/v3/hosts_delete";
const SERVEUR: &str = "https://alpha.exemple.invalid";
type Vus = Arc<Mutex<Vec<String>>>;

/// Une session s’appuie sur le profil Windows. Chaque essai se relance dans un profil jetable.
fn profil(essai: &str) -> bool {
    let nom = format!("admin::fiche::tests::{essai}");
    let isole = crate::master::dossier_portable(&nom, r#"{"format":"WAPTEXT-Master-2"}"#);
    isole.is_some() && crate::profile::save(SERVEUR, "").is_ok()
}

/// Deux postes, dont `PC-A` sans contact depuis un an. `reponse` reçoit chaque chemin après le relevé.
fn ouvrir(reponse: impl Fn(&str) -> Reponse + Send + Sync + 'static) -> (Session, Vus) {
    let (vus, pret) = (Vus::default(), Arc::new(Mutex::new(false)));
    let (journal, debut) = (vus.clone(), pret.clone());
    let client = client(move |chemin, _| {
        if !*debut.lock().unwrap() {
            let vieux = clock::utc() - Duration::from_secs(365 * 86_400);
            let fiche = |uuid: &str, name: &str, mac: &str| {
                json!({"uuid":uuid,"computer_name":name,"computer_fqdn":format!("{name}.wxdemo.local"),
                    "reachable":"OK","mac_addresses":[mac],"last_seen_on":vieux.date().to_string()+"T08:00:00"})
            };
            return Reponse::ok(json!([fiche(A, "PC-A", "02:00:00:00:00:01"), fiche(B, "PC-B", "02:00:00:00:00:02")]));
        }
        if chemin != "/api/v3/logout" {
            journal.lock().unwrap().push(chemin.split('?').next().unwrap().to_owned());
        }
        reponse(chemin)
    });
    let mut s = Session::opened(SERVEUR, "pilote").relier(client);
    let lien = s.transport.as_ref().unwrap().partager();
    let mut parc = s.queries.run(&json!({"op":"hosts"}), |p| lien.raw(p, None)).unwrap();
    s.hosts = parc["hosts"].as_array_mut().unwrap().split_off(0).into();
    *pret.lock().unwrap() = true;
    (s, vus)
}
fn demande(op: &str) -> Value {
    json!({"action":"Admin","op":op,"uuid":A,"revision":3})
}
fn reveil() -> Value {
    json!({"uuid":A,"broadcast":{"192.0.2.255":["02:00:00:00:00:01"]}})
}
/// Préparer puis envoyer, avec l’effet que la page recevra.
fn aller(s: &mut Session, op: &str) -> (Result<Value, String>, Option<&'static str>) {
    s.geste(&demande(op)).unwrap();
    let _suivi = crate::effects::watch();
    let r = s.envoyer(&demande(op), &|| false);
    let effet = crate::effects::outcome(&r);
    (r, effet.map(|e| e.key()))
}
fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wx-fiche-{}-{nom}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn un_reveil_demande_une_lecture_recente_des_adresses() {
    if !profil("un_reveil_demande_une_lecture_recente_des_adresses") {
        return;
    }
    let (mut s, vus) = ouvrir(|_| Reponse::ok(json!(["02:00:00:00:00:01"])));
    let refus = |s: &mut Session| s.geste(&demande("wake")).unwrap_err();
    assert!(refus(&mut s).contains("Lisez d’abord les adresses"));
    // Un refus du serveur ne laisse aucune adresse. Celles d’un autre poste non plus.
    s.fiche.woke(&json!({"uuid":A,"broadcastError":"403"}));
    assert!(refus(&mut s).contains("Lisez d’abord"));
    s.fiche.woke(&json!({"uuid":B,"broadcast":{"192.0.2.255":["02:00:00:00:00:01"]}}));
    assert!(refus(&mut s).contains("Lisez d’abord"));
    // La même adresse sur deux postes : le mauvais pourrait démarrer.
    s.fiche.woke(&json!({"uuid":A,"broadcast":{"192.0.2.255":["02:00:00:00:00:02"]}}));
    assert!(refus(&mut s).contains("aussi celle de PC-B"));
    s.fiche.woke(&reveil());
    clock::avancer(FRESH + Duration::from_secs(1));
    assert!(refus(&mut s).contains("Lisez d’abord"));
    s.fiche.woke(&reveil());
    let p = s.geste(&demande("wake")).unwrap();
    assert!(p["question"].as_str().unwrap().contains("PC-A.wxdemo.local"), "{p}");
    assert!(p.get("challenge").is_none() && vus.lock().unwrap().is_empty());
}

#[test]
fn une_demande_part_une_fois_et_son_ordre_ne_ressert_pas() {
    if !profil("une_demande_part_une_fois_et_son_ordre_ne_ressert_pas") {
        return;
    }
    let (mut s, vus) = ouvrir(|_| Reponse::ok(json!(["02:00:00:00:00:01"])));
    s.fiche.woke(&reveil());
    // Transmis par le serveur : le démarrage du poste reste à vérifier.
    let (r, effet) = aller(&mut s, "wake");
    let r = r.unwrap();
    assert_eq!((&r["sent"], &r["verified"], effet), (&json!(true), &json!(false), Some("uncertain")));
    assert!(s.envoyer(&demande("wake"), &|| false).unwrap_err().contains("Préparez d’abord"));
    assert_eq!(*vus.lock().unwrap(), [WAKE]);
}

#[test]
fn une_confirmation_perimee_annulee_ou_detournee_n_envoie_rien() {
    if !profil("une_confirmation_perimee_annulee_ou_detournee_n_envoie_rien") {
        return;
    }
    let (mut s, vus) = ouvrir(|_| Reponse::ok(json!({})));
    let preparer = |s: &mut Session| s.geste(&demande("wuaScan")).unwrap();
    let envoyer = |s: &mut Session, v: Value| s.envoyer(&v, &|| false).unwrap_err();
    preparer(&mut s);
    s.oublier_geste();
    assert!(envoyer(&mut s, demande("wuaScan")).contains("Préparez d’abord"));
    preparer(&mut s);
    s.cancel_plans();
    assert!(envoyer(&mut s, demande("wuaScan")).contains("Préparez d’abord"));
    for (cle, valeur) in [("op", json!("removeHost")), ("uuid", json!(B)), ("revision", json!(4))] {
        preparer(&mut s);
        let mut autre = demande("wuaScan");
        autre[cle] = valeur;
        assert!(envoyer(&mut s, autre).contains("Le parc a changé"), "{cle}");
    }
    preparer(&mut s);
    assert!(s.envoyer(&demande("wuaScan"), &|| true).unwrap_err().contains("arrêtée"));
    preparer(&mut s);
    clock::avancer(LIFE + Duration::from_secs(1));
    assert!(envoyer(&mut s, demande("wuaScan")).contains("expirée"));
    // Un parc relu depuis l’aperçu change la révision.
    let mut vieille = demande("wuaScan");
    vieille["revision"] = json!(2);
    assert!(s.geste(&vieille).unwrap_err().contains("Le parc a changé"));
    assert!(vus.lock().unwrap().is_empty());
}

#[test]
fn un_refus_et_un_doute_ne_se_confondent_pas() {
    if !profil("un_refus_et_un_doute_ne_se_confondent_pas") {
        return;
    }
    for (code, corps, effet, mots) in [
        (403, json!({}), "refused", "(403)"),
        (404, json!({}), "refused", "(404)"),
        (429, json!({}), "refused", "(429)"),
        (500, json!({}), "uncertain", "Relisez le poste"),
        (200, json!({"success":[],"errors":[{"uuid":A}]}), "uncertain", "n’a pas confirmé"),
        (200, json!(null), "uncertain", "n’a pas confirmé"),
    ] {
        let reponse = corps.clone();
        let (mut s, vus) = ouvrir(move |_| Reponse::code(code, reponse.clone()));
        let (r, vu) = aller(&mut s, "wuaScan");
        let e = r.unwrap_err();
        assert!(e.contains(mots), "{code} {e}");
        assert_eq!(vu, Some(effet), "{code} {corps}");
        assert_eq!(*vus.lock().unwrap(), [SCAN], "{code}");
    }
    // Accepté par l’agent : transmis, jamais présenté comme un résultat.
    let (mut s, _) = ouvrir(|_| Reponse::ok(json!({"success":[{"uuid":A}],"errors":[]})));
    let (r, effet) = aller(&mut s, "wuaScan");
    assert!(r.unwrap()["message"].as_str().unwrap().contains("Relisez les correctifs"));
    assert_eq!(effet, Some("uncertain"));
}

#[test]
fn un_serveur_non_reconnu_ne_recoit_aucune_demande() {
    if !profil("un_serveur_non_reconnu_ne_recoit_aucune_demande") {
        return;
    }
    let (mut s, vus) = ouvrir(|_| Reponse::ok(json!({})));
    let mut ferme = client(|_, _| Reponse::ok(json!([])));
    ferme.gestures = false;
    s.transport = Some(crate::http::Liaison::new(ferme));
    assert_eq!(s.geste(&demande("wuaScan")).unwrap_err(), crate::http::GESTURES);
    s.transport = None;
    assert_eq!(s.geste(&demande("wuaScan")).unwrap_err(), CLOSED);
    assert!(vus.lock().unwrap().is_empty());
}

/// Fiche complète, retrait accepté, puis relecture au choix de l’essai.
fn parc(relecture: &'static str) -> impl Fn(&str) -> Reponse + Send + Sync + 'static {
    let retire = Mutex::new(false);
    move |chemin| {
        let mut retire = retire.lock().unwrap();
        if chemin == REMOVE {
            *retire = true;
            return Reponse::ok(json!([]));
        }
        if *retire {
            return match relecture {
                "partie" => Reponse::ok(json!([])),
                "encore" => Reponse::ok(json!([{"uuid":A,"computer_name":"PC-A"}])),
                "autre" => Reponse::ok(json!([{"uuid":B,"computer_name":"PC-B"}])),
                _ => Reponse::code(503, json!([])),
            };
        }
        Reponse::ok(if chemin.starts_with("/api/v1/hosts?") {
            json!([{"uuid":A,"computer_name":"PC-A","os_name":"Windows 11"}])
        } else {
            json!([])
        })
    }
}

#[test]
fn un_retrait_attend_la_copie_puis_la_relecture() {
    if !profil("un_retrait_attend_la_copie_puis_la_relecture") {
        return;
    }
    let d = dossier("copie");
    for (relecture, verifie, mots) in [
        ("partie", true, "retirée, relecture faite"),
        ("encore", false, "toujours sur le serveur"),
        ("autre", false, "une autre fiche"),
        ("muette", false, "Relecture impossible"),
    ] {
        let (mut s, vus) = ouvrir(parc(relecture));
        assert!(s.geste(&demande("removeHost")).unwrap_err().contains("copie de cette fiche"));
        let fichier = d.join(format!("{relecture}.json"));
        fichiers::choisir(Some(fichier.clone()));
        let recu = s.copier(&demande("HostCopy"), &|| false).unwrap();
        assert!(recu["message"].as_str().unwrap().contains("PC-A") && recu["warning"].is_null());
        let copie: Value = serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
        assert_eq!((&copie["format"], &copie["host"]["name"]), (&json!("WAPTEXT-Fiche"), &json!("PC-A")));
        for cle in ["packages", "inventory", "software", "updates"] {
            assert!(!copie[cle].is_null(), "{cle}");
        }
        // Une copie d’hier ne vaut pas pour aujourd’hui.
        clock::avancer(FRESH + Duration::from_secs(1));
        assert!(s.geste(&demande("removeHost")).is_err());
        clock::remettre();
        let p = s.geste(&demande("removeHost")).unwrap();
        assert!(p["challenge"] == "PC-A" && !p["question"].as_str().unwrap().contains("incomplète"));
        vus.lock().unwrap().clear();
        let (r, effet) = aller(&mut s, "removeHost");
        let r = r.unwrap();
        assert!(r["message"].as_str().unwrap().contains(mots), "{r}");
        assert_eq!((&r["verified"], effet), (&json!(verifie), (!verifie).then_some("uncertain")), "{relecture}");
        assert_eq!(*vus.lock().unwrap(), [REMOVE, "/api/v1/hosts"], "{relecture}");
        // Même sans certitude, un second retrait demande une nouvelle copie.
        assert!(s.geste(&demande("removeHost")).unwrap_err().contains("copie de cette fiche"));
    }
    std::fs::remove_dir_all(d).unwrap();
}

/// Le serveur annonce plus de lignes qu’il n’en rend. La copie est gardée, mais elle le dit partout.
#[test]
fn une_copie_partielle_le_dit_jusqu_a_la_confirmation() {
    if !profil("une_copie_partielle_le_dit_jusqu_a_la_confirmation") {
        return;
    }
    let d = dossier("incomplete");
    for (champ, part) in [("installed_packages", "paquets"), ("wsusupdates", "correctifs"), ("installed_softwares", "logiciels")] {
        let (mut s, _) = ouvrir(move |chemin| {
            Reponse::ok(if chemin.contains(champ) {
                json!({"total":3,"rows":[{"name":"Démo","version":"1.0"}]})
            } else if chemin.starts_with("/api/v1/hosts?") {
                json!([{"uuid":A,"computer_name":"PC-A"}])
            } else {
                json!([])
            })
        });
        let fichier = d.join(format!("{champ}.json"));
        fichiers::choisir(Some(fichier.clone()));
        let recu = s.copier(&demande("HostCopy"), &|| false).unwrap();
        assert!(recu["warning"].as_str().unwrap().starts_with(&format!("Copie incomplète ({part}). ")), "{recu}");
        let copie: Value = serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
        assert!(copie["warnings"].as_object().unwrap().len() == 1 && copie["warnings"][part].is_string(), "{champ}");
        let p = s.geste(&demande("removeHost")).unwrap();
        assert!(p["question"].as_str().unwrap().ends_with("La copie enregistrée est incomplète."), "{p}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn une_partie_non_lue_interdit_la_copie_et_le_retrait() {
    if !profil("une_partie_non_lue_interdit_la_copie_et_le_retrait") {
        return;
    }
    let d = dossier("partielle");
    for manque in ["installed_packages", "wsusupdates", "installed_softwares", "columns="] {
        let (mut s, vus) = ouvrir(move |chemin| {
            let code = if chemin.contains(manque) { 403 } else { 200 };
            Reponse::code(code, json!([{"uuid":A,"computer_name":"PC-A"}]))
        });
        let fichier = d.join(format!("{}.json", manque.trim_end_matches('=')));
        fichiers::choisir(Some(fichier.clone()));
        let e = s.copier(&demande("HostCopy"), &|| false).unwrap_err();
        assert!(e.starts_with("Copie impossible") && e.ends_with("Aucun fichier écrit."), "{manque} {e}");
        assert!(!fichier.exists() && s.geste(&demande("removeHost")).is_err(), "{manque}");
        assert!(!vus.lock().unwrap().iter().any(|c| c == REMOVE));
    }
    // Sélecteur fermé ou arrêt demandé : rien d’écrit, rien de possible.
    let (mut s, _) = ouvrir(parc("partie"));
    fichiers::choisir(None);
    assert!(s.copier(&demande("HostCopy"), &|| false).is_err());
    assert!(s.copier(&demande("HostCopy"), &|| true).unwrap_err().contains("arrêtée"));
    assert!(s.geste(&demande("removeHost")).is_err());
    std::fs::remove_dir_all(d).unwrap();
}

const FILE: &str = "/api/v3/host_tasks_status";
const ACTION: &str = "/api/v3/trigger_host_action";
fn tache(id: u64) -> Value {
    json!({"id":id,"classname":"WaptPackageInstall","package":"demo-agenda","create_date":"2026-01-02T03:04:05+00:00"})
}
/// Agent fictif : la tâche 7 est en cours jusqu’à l’ordre, puis dans la liste choisie par l’essai.
fn agent(apres: &'static str, reponse: (u16, &'static str)) -> impl Fn(&str) -> Reponse + Send + Sync + 'static {
    let recu = Mutex::new(false);
    move |chemin| {
        let mut recu = recu.lock().unwrap();
        if chemin == ACTION {
            *recu = true;
            return match reponse {
                (200, msg) => {
                    let mut r = Reponse::ok(json!([]));
                    r.corps["msg"] = json!(msg);
                    r
                }
                (code, _) => Reponse::code(code, json!({})),
            };
        }
        let mut file = json!({"running":tache(7),"pending":[tache(8)],"done":[],"errors":[],"cancelled":[]});
        if *recu && apres != "running" {
            file["running"] = Value::Null;
            if apres != "" {
                file[apres] = json!([tache(7)]);
            }
        }
        Reponse::ok(file)
    }
}
/// Session dont la page vient de lire la file.
fn file_lue(apres: &'static str, reponse: (u16, &'static str)) -> (Session, Vus) {
    super::task_signature::FICTIF.set(true);
    let (mut s, vus) = ouvrir(agent(apres, reponse));
    let lue = s.file(A, false, &|| false).unwrap();
    s.fiche.queued(&lue, false);
    vus.lock().unwrap().clear();
    (s, vus)
}
fn annulation(task: u64) -> Value {
    json!({"action":"Admin","op":"cancelTask","uuid":A,"revision":3,"task":task,"created":"2026-01-02T03:04:05+00:00"})
}
fn partir(s: &mut Session) -> (Result<Value, String>, Option<&'static str>) {
    s.geste(&annulation(7)).unwrap();
    let _suivi = crate::effects::watch();
    let r = s.envoyer(&annulation(7), &|| false);
    let effet = crate::effects::outcome(&r);
    (r, effet.map(|e| e.key()))
}

#[test]
fn une_annulation_part_une_fois_puis_la_file_fait_foi() {
    if !profil("une_annulation_part_une_fois_puis_la_file_fait_foi") {
        return;
    }
    for (apres, verifie, mots, lectures) in [
        ("cancelled", true, "annulée sur PC-A", 2),
        ("running", false, "encore dans la file", 4),
        ("done", false, "déjà terminée", 2),
        ("", false, "sans trace d’annulation", 2),
    ] {
        let (mut s, vus) = file_lue(apres, (200, "Actions launched: 1 "));
        let (r, _) = partir(&mut s);
        let r = r.unwrap();
        assert!(r["verified"] == verifie && r["message"].as_str().unwrap().contains(mots), "{apres} {r}");
        let vus = vus.lock().unwrap().clone();
        assert_eq!((vus[0].as_str(), vus[1].as_str(), vus.len()), (FILE, ACTION, lectures + 1), "{apres}");
        assert_eq!(vus.iter().filter(|p| *p == ACTION).count(), 1);
        // Même après une nouvelle lecture, la même tâche ne reçoit pas une seconde demande.
        let lue = s.file(A, false, &|| false).unwrap();
        s.fiche.queued(&lue, false);
        assert!(s.geste(&annulation(7)).unwrap_err().contains(if apres == "running" { "déjà partie" } else { "Relisez" }), "{apres}");
        assert!(s.geste(&annulation(8)).is_ok());
    }
}
#[test]
fn une_annulation_refusee_se_reprend_et_une_incertaine_non() {
    if !profil("une_annulation_refusee_se_reprend_et_une_incertaine_non") {
        return;
    }
    for (reponse, effet, reprise) in [((403, ""), "refused", true), ((200, ""), "uncertain", false), ((500, ""), "uncertain", false)] {
        let (mut s, vus) = file_lue("running", reponse);
        let (r, vu) = partir(&mut s);
        assert!(r.is_err() && vu == Some(effet), "{reponse:?} {r:?} {vu:?}");
        assert_eq!(s.geste(&annulation(7)).is_ok(), reprise, "{reponse:?}");
        assert_eq!(vus.lock().unwrap().iter().filter(|p| *p == ACTION).count(), 1);
    }
}
#[test]
fn une_annulation_demande_une_file_recente_et_une_tache_encore_presente() {
    if !profil("une_annulation_demande_une_file_recente_et_une_tache_encore_presente") {
        return;
    }
    let (mut s, vus) = file_lue("cancelled", (200, "Actions launched: 1 "));
    for task in [json!(9), json!("7"), Value::Null] {
        let mut v = annulation(7);
        v["task"] = task;
        assert!(s.geste(&v).unwrap_err().contains("Relisez d’abord la file"));
    }
    clock::avancer(LIFE + Duration::from_secs(1));
    assert!(s.geste(&annulation(7)).unwrap_err().contains("Relisez d’abord la file"));
    let lue = s.file(A, false, &|| false).unwrap();
    s.fiche.queued(&lue, false);
    // Sans certificat utilisable, et tâche disparue entre l’accord et l’envoi : rien ne part.
    super::task_signature::FICTIF.set(false);
    #[cfg(not(windows))]
    {
        s.geste(&annulation(7)).unwrap();
        assert!(s.envoyer(&annulation(7), &|| false).unwrap_err().contains("signature de votre certificat"));
    }
    s.geste(&annulation(7)).unwrap();
    let mut autre = lue.clone();
    autre["running"]["created"] = json!("2026-01-02T03:04:06+00:00");
    s.fiche.queued(&autre, false);
    // La page montre encore l’ancienne tâche 7 : une autre porte maintenant ce numéro.
    assert!(s.geste(&annulation(7)).unwrap_err().contains("Relisez d’abord la file"));
    let mut nouvelle = annulation(7);
    nouvelle["created"] = autre["running"]["created"].clone();
    s.geste(&nouvelle).unwrap();
    assert!(s.envoyer(&nouvelle, &|| false).unwrap_err().contains("n’est plus en cours"));
    assert!(!vus.lock().unwrap().iter().any(|p| p == ACTION));
}
