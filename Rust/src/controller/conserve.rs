//! Relevé gardé sur ce PC, de la question posée à l’effacement. La page et le
//! répartiteur tournent dans le fil de l’essai, où vivent aussi le coffre et le
//! réglage fictifs. Le serveur est joué sur 127.0.0.1.
use super::{
    moteur::{Evenement, Moteur},
    *,
};
use crate::{
    admin::{Fiches, Session, PERIME},
    coffre::{
        essais::{abimer, bloquer},
        Usage, UNREADABLE,
    },
    http::{
        essai::{client, Reponse},
        recette::{reply, Recette},
    },
    releves::{self, Releve, Suite},
};
use std::{
    path::PathBuf,
    sync::{
        mpsc::{channel, Receiver},
        Arc, Mutex,
    },
};

const ALPHA: &str = "https://alpha.exemple.invalid";
const MAITRE: &str = r#"{"format":"WAPTEXT-Master-2"}"#;

fn isole(essai: &str) -> Option<PathBuf> {
    crate::master::dossier_portable(&format!("controller::conserve::{essai}"), MAITRE)
}
fn postes(n: usize) -> Value {
    let un = |i| json!({"uuid":format!("u-{i}"),"computer_name":format!("PC-{i}")});
    (1..=n).map(un).collect()
}
fn compte(nom: &str) -> String {
    let corps = json!({"success":true,"result":{"auth_result":{"user":nom,"auth_method":"passwd"},
        "version":"2.7.0.19718","edition":"enterprise"}});
    reply(
        200,
        "Set-Cookie: session=fictif; Secure\r\n",
        &corps.to_string(),
    )
}
fn parc(n: usize) -> String {
    reply(
        200,
        "",
        &json!({"success":true,"result":postes(n)}).to_string(),
    )
}
/// Le certificat du serveur fictif devient la seule autorité de ce processus.
fn servir(dir: &Path, reponses: Vec<String>) -> Recette {
    let serveur = Recette::new(reponses);
    std::fs::write(dir.join("recette.pem"), &serveur.pem).unwrap();
    std::env::set_var("SSL_CERT_FILE", dir.join("recette.pem"));
    crate::profile::save(&serveur.origin, "").unwrap();
    serveur
}
fn fiches(n: usize) -> Fiches {
    let une = |i| json!({"uuid":format!("u-{i}"),"name":format!("PC-{i}")});
    (1..=n).map(une).collect::<Vec<_>>().into()
}
/// Un relevé gardé auparavant, lu il y a ce nombre de jours.
fn garde(serveur: &str, compte: &str, jours: i64, hosts: Fiches) -> String {
    let d = crate::ops::local_time(crate::clock::utc()).date() - time::Duration::days(jours);
    let stamp = format!(
        "{:02}/{:02}/{} 00:00:01",
        d.day(),
        d.month() as u8,
        d.year()
    );
    let releve = Releve {
        server: serveur.into(),
        user: compte.into(),
        stamp: stamp.clone(),
        hosts,
    };
    assert_eq!(releves::garder(&releve).unwrap(), Suite::Garde);
    stamp
}

struct Fenetre {
    moteur: Moteur<'static>,
    fins: Receiver<Evenement>,
    recus: Receiver<String>,
    numero: u64,
    /// Messages que la page n’a pas demandés.
    avis: Vec<Value>,
}
impl Fenetre {
    fn ouvrir(coupees: Value) -> Self {
        let (vue, recus) = channel();
        let mut hote = Controller::new(Path::new("."), Launch::default());
        hote.started = true;
        hote.disabled = coupees;
        let (moteur, fins) = Moteur::en_ligne(hote, Default::default(), vue);
        Self {
            moteur,
            fins,
            recus,
            numero: 0,
            avis: vec![],
        }
    }
    /// Une fenêtre déjà connectée. Le serveur rend ce que dit le réglage.
    fn connectee(serveur: Arc<Mutex<(u16, Value)>>) -> Self {
        crate::profile::save(ALPHA, "").unwrap();
        let mut f = Self::ouvrir(json!([]));
        f.moteur.console().session =
            Session::opened(ALPHA, "pilote").relier(client(move |_, _| {
                let (code, corps) = serveur.lock().unwrap().clone();
                Reponse {
                    corps,
                    ..Reponse::code(code, Value::Null)
                }
            }));
        f
    }
    fn envoyer(&mut self, mut v: Value) -> u64 {
        self.numero += 1;
        v["rid"] = json!(self.numero);
        assert!(self.moteur.traiter(Evenement::Message(v.to_string())));
        self.numero
    }
    /// Tout ce qui est arrivé depuis, une fois finis les travaux que rien ne retient.
    fn relever(&mut self) -> Vec<Value> {
        while let Ok(e) = self.fins.try_recv() {
            self.moteur.traiter(e);
        }
        let tous = self
            .recus
            .try_iter()
            .map(|t| serde_json::from_str::<Value>(&t).unwrap());
        let (avis, reponses) = tous.partition::<Vec<_>, _>(|v| v["action"] == "Kept");
        assert!(avis.iter().all(|v| v["rid"].is_null()));
        self.avis.extend(avis);
        reponses
    }
    fn dire(&mut self, v: Value) -> Value {
        let rid = self.envoyer(v);
        let mut recus = self.relever();
        recus.retain(|r| r["rid"] == rid && r["action"] != "Progress");
        assert_eq!(recus.len(), 1, "une réponse par demande : {recus:?}");
        recus.remove(0)
    }
    fn api(&mut self, op: &str) -> Value {
        self.dire(json!({"action":"Api","op":op}))
    }
    fn local(&mut self, op: &str) -> Value {
        self.dire(json!({"action":"Admin","op":op}))
    }
    fn regler(&mut self, jours: u8) -> Value {
        self.dire(json!({"action":"Admin","op":"LocalKeep","days":jours}))
    }
    fn connecter(&mut self, serveur: &str, compte: &str) -> Value {
        self.dire(json!({"action":"Api","op":"connect","server":serveur,"user":compte,"password":"essai-fictif"}))
    }
    fn rouvrir(&mut self, serveur: &str, compte: &str) -> Value {
        self.dire(json!({"action":"Api","op":"kept","server":serveur,"user":compte}))
    }
    /// Lire le parc puis l’afficher, comme la page.
    fn actualiser(&mut self) -> Value {
        let r = self.api("hosts");
        if r["data"]["ready"] != true {
            return r;
        }
        self.dire(json!({"action":"Api","op":"apply","staged":r["rid"]}))
    }
    fn avis(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.avis)
    }
}
fn lignes(etat: &Value) -> Vec<(String, u64)> {
    let entrees = etat["data"]["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("{etat}"))
        .iter();
    entrees
        .map(|e| {
            (
                string(&e["usage"]).to_owned(),
                e["hosts"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

#[test]
fn un_releve_garde_se_consulte_sans_serveur_puis_laisse_sa_place() {
    let Some(dir) = isole("un_releve_garde_se_consulte_sans_serveur_puis_laisse_sa_place") else {
        return;
    };
    let sortie = || reply(200, "", "{}");
    let serveur = servir(
        &dir,
        vec![
            compte("Pilote"),
            parc(2),
            sortie(),
            reply(503, "", ""),
            reply(401, "", "{}"),
            compte("Pilote"),
            parc(3),
            sortie(),
        ],
    );
    let origine = serveur.origin.clone();
    let mut f = Fenetre::ouvrir(json!([]));
    let r = f.connecter(&origine, "Pilote");
    assert_eq!(r["data"]["hosts"].as_array().map(Vec::len), Some(2), "{r}");
    let stamp = r["data"]["stamp"].clone();
    // Le parc s’affiche d’abord. Rien ne s’écrit avant l’accord du technicien.
    let question = json!({"action":"Kept","ok":true,"data":{"ask":true}});
    assert_eq!(f.avis(), [question]);
    let etat = f.local("LocalState");
    assert!(
        lignes(&etat).is_empty() && etat["data"]["days"].is_null(),
        "{etat}"
    );
    let r = f.regler(7);
    assert_eq!(
        (&r["data"]["kept"], &r["data"]["days"]),
        (&json!(true), &json!(7)),
        "{r}"
    );
    assert_eq!(lignes(&r), [("parc".into(), 2)]);
    // Ce choix ne part pas avec la configuration portable.
    assert_eq!(
        std::fs::read_to_string(dir.join("WAPTEXT-Master.json")).unwrap(),
        MAITRE
    );
    drop(f);

    let mut f = Fenetre::ouvrir(json!([]));
    let r = f.connecter(&origine, "pilote");
    assert_eq!(
        (&r["ok"], &r["cause"]),
        (&json!(false), &json!("server")),
        "{r}"
    );
    let offre = json!({"stamp":stamp,"count":2,"server":origine,"user":"Pilote"});
    assert_eq!(r["kept"], offre, "{r}");
    let r = f.rouvrir(&origine, "Pilote");
    let d = &r["data"];
    assert_eq!(
        (&r["ok"], &r["closed"], &d["stamp"]),
        (&json!(true), &json!(false), &stamp),
        "{r}"
    );
    assert_eq!(d["hosts"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        (&d["stale"]["cause"], &d["stale"]["open"]),
        (&json!("kept"), &json!(false))
    );
    // Ni droits, ni version, ni mode de connexion : rien ne vient du serveur.
    for champ in ["method", "mtls", "serverVersion", "writable"] {
        assert!(d[champ].is_null(), "{champ}");
    }
    assert_eq!(d["sessionAcl"]["summary"], "Droits non déterminés");
    // L’évolution de la session daterait de maintenant des chiffres d’un autre jour.
    assert_eq!(d["insights"]["history"], json!([]));
    for v in [
        json!({"action":"Restart","target":"PC-1"}),
        json!({"action":"Admin","op":"Deploy","operation":"install"}),
        json!({"action":"Waves"}),
    ] {
        let r = f.dire(v);
        assert_eq!(
            (&r["ok"], &r["error"], &r["next"]),
            (&json!(false), &json!(PERIME), &json!("connect")),
            "{r}"
        );
    }
    // Une lecture au serveur demande une connexion. Une recherche locale, non.
    let r = f.dire(json!({"action":"Api","op":"inventory","arg":"u-1"}));
    assert_eq!(r["data"]["error"], "Connectez-vous au serveur WAPT.", "{r}");
    let r = f.dire(json!({"action":"Console","line":"hosts.count"}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        f.rouvrir(&origine, "Pilote")["error"],
        "Un relevé est déjà affiché. Fermez-le d’abord."
    );

    // Une reconnexion refusée laisse le relevé affiché. Le serveur a répondu : rien à offrir.
    let r = f.connecter(&origine, "pilote");
    assert_eq!(
        (&r["ok"], &r["closed"], &r["kept"]),
        (&json!(false), &json!(false), &Value::Null),
        "{r}"
    );
    assert_eq!(r["stale"]["cause"], "kept");
    assert_eq!(f.moteur.console().session.hosts.len(), 2);
    // Réussie, elle le remplace et garde le nouveau sans rien redemander.
    let r = f.connecter(&origine, "pilote");
    assert_eq!(
        (
            r["data"]["hosts"].as_array().map(Vec::len),
            &r["data"]["stale"]
        ),
        (Some(3), &Value::Null),
        "{r}"
    );
    let evolution = &r["data"]["insights"];
    assert_eq!(evolution["history"].as_array().map(Vec::len), Some(1));
    assert_eq!((&evolution["history"][0]["total"], &evolution["initial"]), (&json!(3), &json!(true)));
    assert!(f.avis().is_empty());
    assert_eq!(lignes(&f.local("LocalState")), [("parc".into(), 3)]);
    drop(f);
    serveur.requests();

    // Plus personne au bout du fil.
    let mut f = Fenetre::ouvrir(json!([]));
    let r = f.connecter(&origine, "pilote");
    assert_eq!(
        (&r["cause"], &r["kept"]["count"]),
        (&json!("network"), &json!(3)),
        "{r}"
    );
    // Fermer le relevé, puis l’effacer.
    assert_eq!(f.rouvrir(&origine, "Pilote")["ok"], true);
    assert_eq!(
        f.dire(json!({"action":"ApiLogout","forget":false}))["ok"],
        true
    );
    assert!(f.moteur.console().session.hosts.is_empty());
    let r = f.local("LocalErase");
    assert_eq!(
        (&r["data"]["erased"], lignes(&r).len(), &r["data"]["days"]),
        (&json!(1), 0, &json!(7)),
        "{r}"
    );
    assert!(f.connecter(&origine, "pilote")["kept"].is_null());
    assert_eq!(
        f.rouvrir(&origine, "Pilote")["error"],
        "Aucun relevé gardé sur ce PC pour ce serveur et ce compte."
    );
}

#[test]
fn seul_un_serveur_muet_propose_le_releve_de_ce_compte() {
    let Some(dir) = isole("seul_un_serveur_muet_propose_le_releve_de_ce_compte") else {
        return;
    };
    releves::regler(7).unwrap();
    for (nom, cause, offerte, reponses) in [
        ("pilote", "server", true, vec![reply(500, "", "")]),
        (
            "pilote",
            "unreadable",
            true,
            vec![compte("Pilote"), reply(200, "", "pas du JSON")],
        ),
        (
            "pilote",
            "session",
            false,
            vec![reply(200, "", "pas du JSON")],
        ),
        ("pilote", "password", false, vec![reply(401, "", "{}")]),
        ("pilote", "denied", false, vec![reply(403, "", "")]),
        ("pilote", "address", false, vec![reply(404, "", "")]),
        ("pilote", "limited", false, vec![reply(429, "", "")]),
        ("autre", "server", false, vec![reply(503, "", "")]),
    ] {
        let serveur = servir(&dir, reponses);
        garde(&serveur.origin, "Pilote", 0, fiches(2));
        let r = Fenetre::ouvrir(json!([])).connecter(&serveur.origin, nom);
        assert_eq!(
            (&r["ok"], &r["cause"]),
            (&json!(false), &json!(cause)),
            "{r}"
        );
        assert_eq!(r["kept"].is_object(), offerte, "{nom} {r}");
        // Même demandé à la main, le relevé d’un autre compte ou serveur reste fermé.
        let mut f = Fenetre::ouvrir(json!([]));
        for (origine, compte) in [
            (serveur.origin.as_str(), "autre"),
            (ALPHA, "Pilote"),
            (serveur.origin.as_str(), ""),
        ] {
            assert_eq!(
                f.rouvrir(origine, compte)["ok"],
                false,
                "{origine} {compte}"
            );
        }
        assert!(f.moteur.console().session.hosts.is_empty());
        serveur.requests();
    }

    // Coupée, la fonction ne garde, ne propose et n’ouvre rien. Effacer reste possible.
    let serveur = servir(
        &dir,
        vec![
            reply(503, "", ""),
            compte("Pilote"),
            parc(1),
            reply(200, "", "{}"),
        ],
    );
    let origine = serveur.origin.clone();
    garde(&origine, "Pilote", 0, fiches(2));
    let mut f = Fenetre::ouvrir(json!(["keepFleet"]));
    assert!(f.connecter(&origine, "pilote")["kept"].is_null());
    let refus = "Fonction désactivée dans la configuration.";
    assert_eq!(f.rouvrir(&origine, "Pilote")["error"], refus);
    assert_eq!(f.regler(30)["error"], refus);
    assert_eq!(f.connecter(&origine, "pilote")["ok"], true);
    assert_eq!(f.dire(json!({"action":"KeptFleet"}))["error"], refus);
    assert!(f.avis().is_empty());
    let r = f.local("LocalState");
    // Les essais précédents ont chacun gardé leur serveur.
    assert_eq!(
        (lignes(&r), &r["data"]["entries"][0]["files"]),
        (vec![("parc".into(), 2)], &json!(9)),
        "{r}"
    );
    assert_eq!(f.local("LocalErase")["data"]["erased"], 9);
    assert_eq!(f.regler(0)["data"]["days"], 0);
    drop(f);
    serveur.requests();
}

#[test]
fn un_ticket_windows_refuse_avant_toute_demande_propose_aussi_le_releve() {
    let Some(dir) = isole("un_ticket_windows_refuse_avant_toute_demande_propose_aussi_le_releve")
    else {
        return;
    };
    releves::regler(7).unwrap();
    let serveur = servir(&dir, vec![]);
    let origine = serveur.origin.clone();
    let mut f = Fenetre::ouvrir(json!([]));
    // La page envoie le compte de la session Windows. Le ticket est refusé sur ce PC,
    // comme hors du réseau du domaine.
    let compte = f.api("probe")["data"]["windowsUser"].clone();
    let sso = json!({"action":"Api","op":"connect","server":origine,"user":compte,"sso":true});
    assert!(f.dire(sso.clone())["kept"].is_null());
    garde(&origine, string(&compte), 0, fiches(2));
    let r = f.dire(sso.clone());
    assert_eq!(
        (&r["ok"], &r["cause"], &r["kept"]["count"]),
        (&json!(false), &json!("kerberos"), &json!(2)),
        "{r}"
    );
    assert_eq!(f.rouvrir(&origine, string(&compte))["ok"], true);
    assert!(Fenetre::ouvrir(json!(["keepFleet"])).dire(sso)["kept"].is_null());
    drop(f);
    assert!(serveur.requests().is_empty());
}

#[test]
fn le_releve_de_la_veille_se_compare_a_celui_du_jour() {
    if isole("le_releve_de_la_veille_se_compare_a_celui_du_jour").is_none() {
        return;
    }
    let reglage = Arc::new(Mutex::new((
        200,
        json!({"success":true,"result":postes(3)}),
    )));
    let mut f = Fenetre::connectee(reglage);
    let veille = json!({"action":"KeptFleet"});
    let r = f.dire(veille.clone());
    assert_eq!(
        (&r["data"]["hosts"], &r["data"]["days"]),
        (&Value::Null, &Value::Null),
        "{r}"
    );
    f.actualiser();
    let fiches = f.moteur.console().session.hosts.clone();
    releves::regler(7).unwrap();
    let hier = garde(ALPHA, "pilote", 1, fiches.clone());
    f.actualiser();
    let etat = f.local("LocalState");
    assert_eq!(lignes(&etat), [("parc".into(), 3), ("veille".into(), 3)]);
    let r = f.dire(veille.clone());
    assert_eq!(
        (&r["data"]["stamp"], &r["data"]["count"]),
        (&json!(hier), &json!(3)),
        "{r}"
    );
    // Des fiches identiques le restent : mêmes champs, mêmes rattachements.
    assert_eq!(r["data"]["hosts"], json!(*fiches));
    // Une seconde lecture du jour ne remplace pas la veille.
    f.actualiser();
    assert_eq!(f.dire(veille.clone())["data"]["stamp"], json!(hier));
    abimer(Usage::Veille, &format!("{ALPHA}\npilote"));
    assert_eq!(f.dire(veille.clone())["error"], UNREADABLE);
    f.moteur.console().session = Session::default();
    assert_eq!(f.dire(veille)["ok"], false);
}

#[test]
fn seul_un_releve_complet_et_a_jour_est_garde() {
    if isole("seul_un_releve_complet_et_a_jour_est_garde").is_none() {
        return;
    }
    let reglage = Arc::new(Mutex::new((
        200,
        json!({"success":true,"result":postes(2)}),
    )));
    let mut f = Fenetre::connectee(reglage.clone());
    f.regler(7);
    f.actualiser();
    // Un poste mis de côté l’est pour la session : le relevé gardé n’en sait rien.
    let ecarte = json!({"uuids":["u-1"],"reason":"Direction"});
    f.moteur.console().session.set_aside(&ecarte).unwrap();
    f.actualiser();
    assert_eq!(lignes(&f.local("LocalState")), [("parc".into(), 2)]);
    {
        let s = &f.moteur.console().session;
        assert_eq!(s.hosts[0]["aside"], "Direction");
        assert!(s.a_garder().unwrap().hosts.iter().all(|h| h.get("aside").is_none()));
    }
    for (code, corps) in [
        (200, json!({"success":true,"result":postes(1),"total":5})),
        (
            200,
            json!({"success":true,"result":postes(1),"has_more":true}),
        ),
        (200, json!({"success":true,"result":[]})),
        (500, Value::Null),
    ] {
        *reglage.lock().unwrap() = (code, corps.clone());
        f.actualiser();
        assert_eq!(
            lignes(&f.local("LocalState")),
            [("parc".into(), 2)],
            "{code} {corps}"
        );
        // Choisir une durée ne garde pas davantage ce relevé-là.
        assert!(f.regler(30)["data"]["kept"].is_null(), "{code} {corps}");
    }
    assert!(f.avis().is_empty());
}

#[test]
fn rien_ne_se_repose_apres_un_effacement() {
    if isole("rien_ne_se_repose_apres_un_effacement").is_none() {
        return;
    }
    let reglage = Arc::new(Mutex::new((
        200,
        json!({"success":true,"result":postes(2)}),
    )));
    let mut f = Fenetre::connectee(reglage);
    f.regler(7);
    let pret = f.api("hosts")["rid"].clone();
    f.moteur.retenir();
    // Le parc s’affiche sans attendre l’écriture.
    assert_eq!(
        f.dire(json!({"action":"Api","op":"apply","staged":pret}))["ok"],
        true
    );
    for op in ["LocalErase", "LocalState"] {
        let rid = f.envoyer(json!({"action":"Admin","op":op}));
        let recus = f.relever();
        assert!(recus.iter().all(|r| r["action"] == "Progress"), "{recus:?}");
        let attente = recus.iter().find(|r| r["rid"] == rid);
        assert_eq!(
            attente.unwrap()["data"]["status"],
            "En attente de l’enregistrement du relevé sur ce PC."
        );
    }
    f.moteur.reprendre();
    let recus = f.relever();
    let finis = recus
        .iter()
        .filter(|r| r["action"] == "Admin")
        .collect::<Vec<_>>();
    assert_eq!(finis.len(), 2, "{recus:?}");
    assert_eq!(finis[0]["data"]["erased"], 1);
    assert!(finis.iter().all(|r| lignes(r).is_empty()));
}

#[test]
fn un_echec_d_enregistrement_se_dit_une_seule_fois() {
    if isole("un_echec_d_enregistrement_se_dit_une_seule_fois").is_none() {
        return;
    }
    let reglage = Arc::new(Mutex::new((
        200,
        json!({"success":true,"result":postes(2)}),
    )));
    let mut f = Fenetre::connectee(reglage);
    f.regler(7);
    for tour in 0..2 {
        bloquer(true);
        // Le parc s’affiche quand même.
        assert_eq!(
            f.actualiser()["data"]["hosts"].as_array().map(Vec::len),
            Some(2)
        );
        let avis = f.avis();
        assert_eq!(
            (avis.len(), &avis[0]["ok"]),
            (1, &json!(false)),
            "{tour} {avis:?}"
        );
        assert!(!string(&avis[0]["error"]).is_empty());
        f.actualiser();
        assert!(f.avis().is_empty());
        bloquer(false);
        f.actualiser();
        assert!(f.avis().is_empty());
        assert_eq!(lignes(&f.local("LocalState")), [("parc".into(), 2)]);
    }
}

#[test]
fn un_releve_illisible_se_dit_a_la_connexion_et_s_efface() {
    let Some(dir) = isole("un_releve_illisible_se_dit_a_la_connexion_et_s_efface") else {
        return;
    };
    let serveur = servir(&dir, vec![reply(503, "", "")]);
    let origine = serveur.origin.clone();
    releves::regler(7).unwrap();
    abimer(Usage::Parc, &format!("{origine}\nPilote"));
    let mut f = Fenetre::ouvrir(json!([]));
    assert_eq!(
        f.connecter(&origine, "pilote")["kept"],
        json!({"error":UNREADABLE})
    );
    let r = f.rouvrir(&origine, "pilote");
    assert_eq!(
        (&r["error"], &r["closed"]),
        (&json!(UNREADABLE), &json!(false)),
        "{r}"
    );
    assert_eq!(
        f.local("LocalState")["data"]["entries"][0]["problem"],
        "Illisible"
    );
    assert_eq!(f.local("LocalErase")["data"]["erased"], 1);
    serveur.requests();
}

#[test]
fn effacer_les_commandes_ne_les_laisse_pas_revenir() {
    if isole("effacer_les_commandes_ne_les_laisse_pas_revenir").is_none() {
        return;
    }
    let mut f = Fenetre::ouvrir(json!([]));
    let session = json!({"server":"","user":""});
    f.moteur.console().console.run("on", &session).unwrap();
    f.moteur.console().console.add("help", &session).unwrap();
    let vu = f.dire(json!({"action":"Admin","op":"LocalPreview","part":"console"}));
    assert_eq!(vu["ok"], true, "{vu}");
    let seal = vu["data"]["seal"].clone();
    let r = f.dire(json!({"action":"Admin","op":"LocalClear","part":"console","seal":seal}));
    assert_eq!(r["ok"], true, "{r}");
    // La séance en cours ne réécrit pas les lignes effacées.
    f.moteur.console().console.add("hosts.count", &session).unwrap();
    assert_eq!(f.local("LocalState")["data"]["entries"], json!([]));
    // Coupée dans les réglages, l’opération est refusée par Rust aussi.
    let mut f = Fenetre::ouvrir(json!(["localData"]));
    for op in ["LocalPreview", "LocalClear"] {
        assert_eq!(f.dire(json!({"action":"Admin","op":op,"part":"generateur"}))["ok"], false);
    }
}

#[test]
fn effacer_le_journal_ferme_la_copie_detachee() {
    use super::seconde::Ordre;

    if isole("effacer_le_journal_ferme_la_copie_detachee").is_none() {
        return;
    }
    let mut f = Fenetre::ouvrir(json!([]));
    let c = f.moteur.console();
    let lien = c.seconde.clone();
    let journal = &mut c.studio.book.journal;
    journal.suivre(true);
    journal.sample();
    journal.render();

    let detacher = || {
        let mut demande = json!({"action":"Detacher","kind":"journal"}).to_string();
        assert!(!lien.observer(&mut demande));
        serde_json::from_str::<Value>(&demande).unwrap()
    };
    let r = f.dire(detacher());
    assert_eq!(r["ok"], true, "{r}");
    assert!(matches!(lien.prendre(), Some(Ordre::Afficher(v)) if !v.lignes.is_empty()));

    let vu = f.dire(json!({"action":"Admin","op":"LocalPreview","part":"interventions"}));
    assert_eq!(vu["ok"], true, "{vu}");
    assert!(lien.prendre().is_none());
    let r = f.dire(json!({
        "action":"Admin", "op":"LocalClear", "part":"interventions", "seal":vu["data"]["seal"]
    }));
    assert_eq!(r["ok"], true, "{r}");
    assert!(matches!(lien.prendre(), Some(Ordre::Fermer)));

    // Même une nouvelle demande ne doit pas ressusciter les lignes effacées.
    assert_eq!(f.dire(detacher())["ok"], false);
    assert!(lien.prendre().is_none());
    f.moteur.console().studio.book.journal.render();
    let r = f.dire(detacher());
    assert_eq!(r["ok"], true, "{r}");
    assert!(matches!(lien.prendre(), Some(Ordre::Afficher(v)) if v.lignes.is_empty()));
}
