//! Essais du répartiteur. Un vrai fil de contrôleur reçoit les messages de la page.
//! Les lectures lentes sont simulées : chacune annonce son départ, puis attend la
//! main de l’essai. Ni réseau, ni annuaire, ni Windows.
use super::*;
use std::{
    collections::HashSet,
    path::Path,
    sync::{mpsc::channel, Condvar},
    thread::JoinHandle,
    time::Instant as Reel,
};

/// Garde-fou : un essai bloqué échoue au lieu d’attendre sans fin.
const GARDE: Duration = Duration::from_secs(30);

/// Lectures lentes. Chacune porte un nom, annonce son départ et attend.
#[derive(Default)]
struct Barriere {
    etat: Mutex<(Vec<String>, HashSet<String>)>,
    signal: Condvar,
}
impl Barriere {
    /// Côté lecture. Rend la main quand l’essai l’ouvre, ou sur un arrêt.
    fn passer(&self, nom: &str, stop: &dyn Fn() -> bool) {
        let limite = Reel::now() + GARDE;
        let mut e = self.etat.lock().unwrap();
        e.0.push(nom.to_owned());
        self.signal.notify_all();
        while !e.1.contains(nom) && !stop() && Reel::now() < limite {
            e = self.signal.wait_timeout(e, Duration::from_millis(5)).unwrap().0;
        }
    }
    fn ouvrir(&self, nom: &str) {
        self.etat.lock().unwrap().1.insert(nom.to_owned());
        self.signal.notify_all();
    }
    fn parties(&self) -> Vec<String> {
        self.etat.lock().unwrap().0.clone()
    }
    /// Côté essai. Attendre que cette lecture soit vraiment partie.
    fn attendre(&self, nom: &str) {
        let limite = Reel::now() + GARDE;
        let mut e = self.etat.lock().unwrap();
        while !e.0.iter().any(|n| n == nom) {
            assert!(Reel::now() < limite, "« {nom} » n’est pas partie : {:?}", e.0);
            e = self.signal.wait_timeout(e, Duration::from_millis(5)).unwrap().0;
        }
    }
}

/// La page et la fenêtre, vues du contrôleur.
struct Page {
    vers: Sender<Evenement>,
    recus: Receiver<String>,
    arrets: Arc<Arrets>,
    moteur: Option<JoinHandle<()>>,
    /// Messages reçus et pas encore examinés, dans l’ordre d’arrivée.
    lus: VecDeque<Value>,
    lentes: Arc<Barriere>,
    points: u64,
}
impl Page {
    fn ouvrir() -> Self {
        Self::avec(|_| ())
    }
    fn avec(preparer: impl FnOnce(&mut Moteur<'static>) + Send + 'static) -> Self {
        let (vers, demandes) = channel();
        let (vue, recus) = channel();
        let (arrets, lentes) = (Arc::new(Arrets::default()), Arc::new(Barriere::default()));
        let (registre, retour, essai) = (arrets.clone(), vers.clone(), lente(&lentes));
        let moteur = std::thread::Builder::new()
            .name(FIL.into())
            .spawn(move || {
                let console = Controller::new(Path::new("."), Launch::default());
                let mut m = Moteur::new(console, registre, vue, retour);
                m.console.started = true;
                // Ni sauvegarde automatique ni unité préférée : aucun fichier local lu.
                m.console.disabled = json!(["adMaintenance", "adDefault"]);
                m.essai = Some(essai);
                m.patience = Duration::from_millis(300);
                preparer(&mut m);
                m.repere = m.console.session.repere();
                let _ = m.tourner(&demandes);
            })
            .unwrap();
        Self { vers, recus, arrets, moteur: Some(moteur), lus: VecDeque::new(), lentes, points: 0 }
    }
    /// Comme la fenêtre : un arrêt passe par le registre, sans attendre son tour.
    fn dire(&self, v: Value) {
        let raw = v.to_string();
        let suite = if crate::stops(&raw, &self.arrets) {
            Evenement::Reveil
        } else {
            Evenement::Message(raw)
        };
        self.vers.send(suite).unwrap();
    }
    fn suivant(&mut self, voulu: &dyn Fn(&Value) -> bool) -> Value {
        if let Some(i) = self.lus.iter().position(voulu) {
            return self.lus.remove(i).unwrap();
        }
        loop {
            let texte = self.recus.recv_timeout(GARDE);
            let texte = texte.unwrap_or_else(|_| panic!("rien d’attendu parmi {:?}", self.lus));
            let v: Value = serde_json::from_str(&texte).expect("message JSON");
            if voulu(&v) {
                return v;
            }
            self.lus.push_back(v);
        }
    }
    /// Réponse finale à une demande.
    fn reponse(&mut self, rid: u64) -> Value {
        self.suivant(&|v| v["rid"] == rid && v["action"] != "Progress")
    }
    /// Raison annoncée quand une demande attend son tour.
    fn attente(&mut self, rid: u64) -> String {
        let p = self.suivant(&|v| v["rid"] == rid && v["data"]["waiting"] == true);
        assert_eq!((&p["action"], &p["ok"]), (&json!("Progress"), &json!(true)));
        string(&p["data"]["status"]).to_owned()
    }
    /// Tout ce qui précède ce repère a été traité par le contrôleur.
    fn point(&mut self) {
        self.points += 1;
        let rid = 1_000_000 + self.points;
        self.dire(json!({"action":"Repere","rid":rid}));
        assert_eq!(self.reponse(rid)["error"], "Action indisponible.");
    }
    /// Vrai si cette demande n’a encore reçu aucune réponse.
    fn muette(&mut self, rid: u64) -> bool {
        self.point();
        !self.lus.iter().any(|v| v["rid"] == rid && v["action"] != "Progress")
    }
    /// Attendre que le fil de cette lecture ait rendu son résultat au contrôleur.
    fn rendue(&self, rid: u64) {
        let limite = Reel::now() + GARDE;
        while self.arrets.table().travaux.iter().any(|(n, _)| *n == rid) {
            assert!(Reel::now() < limite, "lecture {rid} toujours en cours");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    /// Fermer la fenêtre et rendre la durée de la fermeture.
    fn fermer(mut self) -> Duration {
        let depart = Reel::now();
        assert!(!crate::stops(END, &self.arrets));
        self.vers.send(Evenement::Message(END.into())).unwrap();
        while self.recus.recv_timeout(GARDE).expect("fin attendue") != END {}
        self.moteur.take().unwrap().join().expect("contrôleur");
        depart.elapsed()
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        self.arrets.tout();
        let _ = self.vers.send(Evenement::Message(END.into()));
    }
}
/// Lecture d’annuaire ou de poste simulée. Le champ `essai` lui donne un nom. Une
/// lecture « sourde » ignore l’arrêt, une lecture « panique » s’interrompt.
fn lente(barriere: &Arc<Barriere>) -> Essai {
    let b = barriere.clone();
    Arc::new(move |console, v, stop, progress| {
        let nom = v["essai"].as_str()?;
        progress(json!({"status":format!("Lecture {nom}"),"canStop":true}));
        let sourde = nom.starts_with("sourde");
        b.passer(nom, &|| stop() && !sourde);
        progress(json!({"status":format!("Suite {nom}"),"canStop":true}));
        assert!(!nom.starts_with("panique"), "panique voulue par l’essai");
        console.fleet = vec![json!({"essai":nom})];
        if nom.starts_with("sessions") {
            console.seated = vec![("pc-1".into(), format!("Lues par {nom}."))];
        }
        Some(if stop() {
            Err("Lecture interrompue.".into())
        } else {
            Ok(json!({"nom":nom}))
        })
    })
}
fn studio(rid: u64, op: &str, revision: u64) -> Value {
    json!({"action":"Studio","module":"Annuaire","form":{"op":op},"revision":revision,
        "selected":[],"rid":rid})
}
/// Recherche d’annuaire lente.
fn chercher(rid: u64, nom: &str) -> Value {
    let mut v = studio(rid, "list", 0);
    v["essai"] = json!(nom);
    v
}
/// Contrôle de poste lent.
fn controler(rid: u64, nom: &str) -> Value {
    json!({"action":"Ping","target":"PC-1","essai":nom,"rid":rid})
}
fn stop(rid: u64) -> Value {
    json!({"action":"Stop","rid":rid})
}
/// La question a été refusée et rien n’est parti.
fn annulee(r: &Value) -> bool {
    r["ok"] == false && string(&r["error"]).starts_with("Opération annulée")
}

#[test]
fn une_ecriture_attend_le_retour_de_l_annuaire_et_garde_son_ordre() {
    let mut p = Page::ouvrir();
    p.dire(chercher(1, "recherche"));
    p.lentes.attendre("recherche");
    p.dire(studio(2, "accountEnable", 0));
    p.dire(json!({"action":"Restart","target":"PC-1","rid":3}));
    p.dire(studio(4, "open", 0));
    p.dire(controler(5, "poste"));
    assert_eq!(p.attente(2), "En attente de la fin de la lecture de l’annuaire.");
    assert_eq!(p.attente(3), "En attente de l’opération précédente.");
    // Une lecture d’annuaire arrivée après l’écriture ne lui prend pas la place.
    assert_eq!(p.attente(4), "En attente de la fin de la lecture de l’annuaire.");
    // Un contrôle de poste n’a besoin de rien de tout cela.
    p.lentes.attendre("poste");
    assert!(p.muette(2) && p.muette(3) && p.muette(4));
    p.lentes.ouvrir("poste");
    assert_eq!(p.reponse(5)["data"]["nom"], "poste");
    p.lentes.ouvrir("recherche");
    let mut ordre = vec![];
    for _ in 0..3 {
        ordre.push(p.suivant(&|v| v["action"] != "Progress"));
    }
    assert_eq!(ordre.iter().map(|r| r["rid"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(ordre[0]["data"]["nom"], "recherche");
    // L’écriture a relu l’écran rendu. Aucune fiche n’y est ouverte.
    assert!(string(&ordre[1]["error"]).contains("Relisez"), "{}", ordre[1]);
    assert_eq!(ordre[2]["action"], "Confirmation");
    // La lecture attendait derrière. La question ouverte la retient encore.
    assert_eq!(p.attente(4), "En attente de votre confirmation.");
    assert!(p.muette(4));
    p.dire(json!({"action":"Decision","token":ordre[2]["data"]["token"],"approved":false}));
    let refus = p.reponse(3);
    assert!(refus["action"] == "Restart" && annulee(&refus), "{refus}");
    assert_eq!(p.reponse(4)["ok"], true);
}

#[test]
fn chaque_message_reprend_le_numero_de_sa_demande() {
    let mut p = Page::ouvrir();
    let restart = json!({"action":"Restart","target":"PC-1","rid":11});
    p.dire(controler(7, "poste"));
    p.lentes.attendre("poste");
    p.lentes.ouvrir("poste");
    p.dire(json!({"action":"Convert","text":"PC-1","rid":8}));
    p.dire(json!({"action":"Inconnue","rid":9}));
    p.dire(json!({"action":"Laps","target":"","rid":10}));
    p.dire(restart.clone());
    let question = p.reponse(11);
    assert_eq!(question["action"], "Confirmation");
    // Une décision peut porter son propre numéro. Sinon, celui de la question.
    p.dire(json!({"action":"Decision","token":question["data"]["token"],"approved":false,"rid":12}));
    assert_eq!(p.reponse(12)["action"], "Restart");
    p.dire(json!({"action":"Restart","target":"PC-1","rid":13}));
    let token = p.reponse(13)["data"]["token"].clone();
    p.dire(json!({"action":"Decision","token":token,"approved":false}));
    assert!(annulee(&p.reponse(13)));
    for (rid, action) in [(7, "Ping"), (8, "Convert"), (9, "Inconnue"), (10, "Laps")] {
        let r = p.reponse(rid);
        assert_eq!(r["action"], action, "{r}");
    }
    let progres = p.suivant(&|v| v["action"] == "Progress" && v["data"]["status"] == "Lecture poste");
    assert_eq!(progres["rid"], 7);
    p.point();
    assert!(p.lus.iter().all(|v| v["rid"].is_u64()), "{:?}", p.lus);
    // Un numéro nul, négatif, décimal ou en texte vaut une absence de numéro.
    for rid in [json!(0), json!(-1), json!(1.5), json!("7"), json!(null)] {
        let mut v = restart.clone();
        v["rid"] = rid.clone();
        assert_eq!(numero(&v), None, "{rid}");
    }
}

#[test]
fn un_arret_ne_vise_que_sa_lecture() {
    let mut p = Page::ouvrir();
    p.dire(controler(1, "un"));
    p.dire(controler(2, "deux"));
    p.dire(chercher(3, "recherche"));
    p.dire(chercher(4, "suivante"));
    for nom in ["un", "deux", "recherche"] {
        p.lentes.attendre(nom);
    }
    p.attente(4);
    p.dire(stop(2));
    assert_eq!(p.reponse(2)["error"], "Lecture interrompue.");
    let suite = |p: &Page, nom: &str| {
        let texte = format!("Suite {nom}");
        p.lus.iter().any(|v| v["data"]["status"] == texte.as_str())
    };
    assert!(!suite(&p, "deux"), "une lecture arrêtée n’annonce plus rien");
    // La demande encore en attente ne part jamais.
    p.dire(stop(4));
    let r = p.reponse(4);
    assert_eq!((&r["error"], &r["stopped"]), (&json!("Opération arrêtée."), &json!(true)));
    // Sans numéro, l’arrêt vise l’opération exclusive. Il n’y en a pas. Un numéro
    // illisible ne vise personne.
    p.dire(json!({"action":"Stop"}));
    p.dire(json!({"action":"Stop","rid":"1"}));
    assert!(p.muette(1) && p.muette(3));
    p.lentes.ouvrir("un");
    p.lentes.ouvrir("recherche");
    assert_eq!(p.reponse(1)["data"]["nom"], "un");
    assert!(suite(&p, "un"));
    assert_eq!(p.reponse(3)["data"]["nom"], "recherche");
    assert!(!p.lentes.parties().contains(&"suivante".into()));
    // Un arrêt reçu avant la demande la retient aussi.
    p.dire(stop(5));
    p.dire(controler(5, "cinq"));
    assert_eq!(p.reponse(5)["stopped"], true);
}

#[test]
fn un_arret_vise_l_operation_exclusive_par_son_numero_ou_sans_numero() {
    let a = Arrets::default();
    let lu = || a.exclusif.load(SeqCst);
    // Au repos, un arrêt sans numéro ne retient rien pour la suite.
    a.demander(None);
    assert!(a.debut(Some(4)) && lu() == 0);
    let lecture = a.engager(5).unwrap();
    a.demander(Some(5));
    assert!(arretee(&lecture) && lu() == 0);
    a.demander(Some(4));
    assert_eq!(lu(), 2);
    a.fin();
    assert!(a.debut(None) && lu() == 0);
    a.demander(None);
    assert_eq!(lu(), 2);
    a.fin();
    // Un arrêt en avance ne sert qu’une fois, pour la demande visée.
    a.demander(Some(6));
    assert!(a.debut(Some(7)));
    a.fin();
    assert!(!a.debut(Some(6)));
    a.fin();
    assert!(a.debut(Some(6)));
    a.fin();
    // Après la fermeture, plus rien ne démarre.
    let lecture = a.engager(8).unwrap();
    a.tout();
    assert!(arretee(&lecture) && a.engager(9).is_none() && !a.debut(Some(10)));
}

/// Une écriture retirée de la file n’a rien envoyé. La réponse le dit.
#[test]
fn une_ecriture_arretee_avant_son_tour_dit_que_rien_n_est_parti() {
    let mut p = Page::ouvrir();
    p.dire(chercher(1, "recherche"));
    p.lentes.attendre("recherche");
    p.dire(studio(2, "accountUnlock", 0));
    p.dire(chercher(3, "suivante"));
    p.attente(2);
    p.attente(3);
    p.dire(stop(2));
    p.dire(stop(3));
    for (rid, texte, effet) in [(2, ARRET_AVANT, json!("none")), (3, ARRET, Value::Null)] {
        let r = p.reponse(rid);
        assert_eq!((&r["ok"], &r["stopped"], &r["error"]), (&json!(false), &json!(true), &json!(texte)));
        assert_eq!(r["effect"], effet, "{r}");
    }
    // Un arrêt arrivé avant sa demande donne la même réponse.
    p.dire(stop(4));
    p.dire(json!({"action":"Restart","target":"PC-1","rid":4}));
    assert_eq!(p.reponse(4)["error"], ARRET_AVANT);
    p.lentes.ouvrir("recherche");
    assert_eq!(p.reponse(1)["ok"], true);
}

#[test]
fn un_arret_recu_pendant_une_question_vaut_un_refus() {
    let mut p = Page::ouvrir();
    p.dire(json!({"action":"Restart","target":"PC-1","rid":1}));
    let token = p.reponse(1)["data"]["token"].clone();
    p.dire(stop(1));
    p.dire(json!({"action":"Decision","token":token,"approved":true}));
    assert!(annulee(&p.reponse(1)));
    // La console n’attend plus de réponse.
    p.dire(json!({"action":"Restart","target":"PC-1","rid":2}));
    assert_eq!(p.reponse(2)["action"], "Confirmation");
}

#[test]
fn une_panique_rend_l_annuaire_et_laisse_la_console_utilisable() {
    let mut p = Page::ouvrir();
    p.dire(studio(1, "archive", 0));
    assert_eq!(p.reponse(1)["ok"], true);
    p.dire(chercher(2, "panique annuaire"));
    p.lentes.attendre("panique annuaire");
    p.dire(studio(3, "accountUnlock", 0));
    p.dire(chercher(4, "suivante"));
    p.attente(3);
    p.attente(4);
    p.lentes.ouvrir("panique annuaire");
    let r = p.reponse(2);
    assert_eq!((&r["ok"], &r["error"]), (&json!(false), &json!(INTERNE_AD)));
    // L’écriture qui attendait passe sur un écran neuf, puis la lecture suivante.
    assert!(string(&p.reponse(3)["error"]).contains("Relisez"));
    p.lentes.ouvrir("suivante");
    assert_eq!(p.reponse(4)["data"]["nom"], "suivante");
    p.dire(controler(5, "panique poste"));
    p.lentes.ouvrir("panique poste");
    assert_eq!(p.reponse(5)["error"], INTERNE);
    p.dire(json!({"action":"Restart","target":"PC-1","rid":6}));
    assert_eq!(p.reponse(6)["action"], "Confirmation");
}

#[test]
fn l_ecran_annuaire_revient_tel_que_la_lecture_l_a_laisse() {
    let mut p = Page::ouvrir();
    let onglet = |r: Value| {
        let html = string(&r["data"]["html"]).to_owned();
        assert!(!html.is_empty(), "{r}");
        html
    };
    p.dire(studio(1, "open", 0));
    let recherche = onglet(p.reponse(1));
    p.dire(studio(2, "archive", 0));
    let archive = onglet(p.reponse(2));
    assert_ne!(recherche, archive);
    // Les deux demandes suivantes passent chacune par un nouveau fil.
    p.dire(chercher(3, "recherche"));
    p.lentes.ouvrir("recherche");
    assert_eq!(p.reponse(3)["ok"], true);
    p.dire(studio(4, "open", 0));
    assert_eq!(onglet(p.reponse(4)), archive);
}

#[test]
fn couper_les_lectures_en_tache_de_fond_rend_l_ancien_ordre() {
    let couper = |cles: Value| {
        Page::avec(move |m| {
            for cle in cles.as_array().unwrap() {
                m.console.disabled.as_array_mut().unwrap().push(cle.clone());
            }
        })
    };
    // Tout redevient exclusif : la vraie commande s’exécute, dans l’ordre. Sans poste
    // valable, le ping est refusé tout de suite. Sous Windows, il durerait jusqu’à l’arrêt.
    let mut p = couper(json!(["backgroundReads"]));
    p.dire(chercher(1, "recherche"));
    let mut sans_poste = controler(2, "poste");
    sans_poste["target"] = json!("?");
    p.dire(sans_poste);
    p.dire(studio(3, "open", 0));
    for rid in 1..=3 {
        assert_eq!(p.suivant(&|v| v["action"] != "Progress")["rid"], rid);
    }
    assert!(p.lentes.parties().is_empty());
    // Une seule lecture à la fois, sans bloquer le contrôleur pour autant.
    let mut p = couper(json!(["parallelReads"]));
    p.dire(controler(1, "un"));
    p.lentes.attendre("un");
    p.dire(chercher(2, "deux"));
    assert_eq!(p.attente(2), "En attente de la lecture précédente.");
    p.dire(json!({"action":"Restart","target":"PC-1","rid":3}));
    assert_eq!(p.reponse(3)["action"], "Confirmation");
    p.lentes.ouvrir("un");
    p.lentes.ouvrir("deux");
    assert_eq!(p.reponse(1)["ok"], true);
    // La lecture suivante attend maintenant la réponse à la question.
    assert_eq!(p.attente(2), "En attente de votre confirmation.");
    assert_eq!(p.lentes.parties(), ["un"]);
}

#[test]
fn une_fonction_coupee_reste_refusee_en_tache_de_fond() {
    let mut p = Page::avec(|m| {
        m.console.disabled.as_array_mut().unwrap().push(json!("ldapSearch"));
    });
    let mut v = studio(1, "ldapSearch", 0);
    v["essai"] = json!("recherche");
    p.dire(v);
    let r = p.reponse(1);
    assert_eq!((&r["ok"], &r["rid"]), (&json!(false), &json!(1)));
    assert!(string(&r["error"]).contains("désactivée"), "{r}");
    assert!(p.lentes.parties().is_empty());
}

/// Passer en lecture seule pendant qu’une écriture attend doit l’arrêter, pas la suivre.
#[test]
fn proteger_la_fenetre_passe_devant_l_ecriture_qui_attend() {
    for action in ["ReadOnly", "Mask"] {
        let (vue, recus) = channel();
        let console = Controller::new(Path::new("."), Launch::default());
        let (mut m, _fins) = Moteur::en_ligne(console, Default::default(), vue);
        m.console.started = true;
        m.console.disabled = json!(["adMaintenance", "adDefault"]);
        m.retenir();
        m.ranger(studio(1, "open", 0));
        m.ranger(studio(2, "accountEnable", 0));
        m.ranger(json!({"action":"Restart","target":"PC-1","rid":3}));
        m.ranger(json!({"action":action,"on":true,"rid":4}));
        let mut reponses = vec![];
        for texte in recus.try_iter() {
            let r: Value = serde_json::from_str(&texte).unwrap();
            if r["action"] != "Progress" {
                reponses.push(r["rid"].as_u64().unwrap());
            }
        }
        assert_eq!(reponses, [4], "{action}");
    }
}

/// Le refus central doit couvrir les deux chemins.
#[test]
fn la_lecture_seule_refuse_aussi_en_tache_de_fond() {
    let mut p = Page::ouvrir();
    p.dire(json!({"action":"ReadOnly","on":true,"rid":1}));
    assert_eq!(p.reponse(1)["ok"], true);
    let mut v = studio(2, "prepareUserMove", 0);
    v["essai"] = json!("préparation");
    p.dire(v);
    let r = p.reponse(2);
    assert!(r["ok"] == false && string(&r["error"]).contains("Lecture seule"), "{r}");
    assert!(p.lentes.parties().is_empty());
    p.dire(chercher(3, "recherche"));
    p.lentes.ouvrir("recherche");
    assert_eq!(p.reponse(3)["data"]["nom"], "recherche");
}

#[test]
fn sans_numero_une_demande_garde_le_chemin_immediat() {
    let mut p = Page::ouvrir();
    let mut v = studio(1, "open", 0);
    v.as_object_mut().unwrap().remove("rid");
    v["essai"] = json!("jamais partie");
    p.dire(v.clone());
    let r = p.suivant(&|v| v["action"] == "Studio");
    assert_eq!((&r["ok"], &r["rid"]), (&json!(true), &Value::Null));
    assert!(p.lentes.parties().is_empty());
    // Elle attend tout de même le retour d’un écran prêté.
    p.dire(chercher(2, "recherche"));
    p.lentes.attendre("recherche");
    p.dire(v);
    let attente = p.suivant(&|v| v["data"]["waiting"] == true);
    assert_eq!(attente["rid"], Value::Null);
    p.lentes.ouvrir("recherche");
    assert_eq!(p.suivant(&|v| v["action"] == "Studio")["rid"], 2);
    assert_eq!(p.suivant(&|v| v["action"] == "Studio")["rid"], Value::Null);
}

/// Une page qui ne numérote pas ses demandes lit mot pour mot la réponse du
/// contrôleur seul.
#[test]
fn sans_numero_la_reponse_est_celle_du_controleur_seul() {
    let mut p = Page::ouvrir();
    let mut seul = Controller::new(Path::new("."), Launch::default());
    seul.started = true;
    seul.disabled = json!(["adMaintenance", "adDefault"]);
    let (vue, _recus) = channel();
    for v in [
        json!({"action":"Console","line":"help"}),
        json!({"action":"Ping","target":"-n"}),
        json!({"action":"Api","op":"hosts"}),
        json!({"action":"Waves"}),
        json!({"action":"Inconnue"}),
        json!({"action":"Decision","token":"ancien","approved":true}),
    ] {
        p.dire(v.clone());
        let recue = p.suivant(&|r| r["action"] != "Progress");
        let texte = crate::answer(v.to_string(), &mut seul, &vue, &AtomicU8::new(0));
        let attendue: Value = serde_json::from_str(&texte.unwrap()).unwrap();
        assert_eq!(recue, attendue, "{v}");
    }
}

#[test]
fn une_demande_repetee_ne_part_qu_une_fois() {
    let mut p = Page::ouvrir();
    p.dire(controler(1, "poste"));
    p.dire(controler(1, "poste"));
    p.dire(chercher(2, "recherche"));
    p.dire(chercher(3, "suivante"));
    p.dire(chercher(3, "suivante"));
    p.lentes.attendre("poste");
    p.lentes.attendre("recherche");
    for nom in ["poste", "recherche", "suivante"] {
        p.lentes.ouvrir(nom);
    }
    for rid in 1..=3 {
        assert_eq!(p.reponse(rid)["ok"], true);
        assert!(p.muette(rid));
    }
    assert_eq!(p.lentes.parties().len(), 3);
}

#[test]
fn la_file_d_attente_est_bornee() {
    let mut p = Page::ouvrir();
    p.dire(chercher(1, "recherche"));
    p.lentes.attendre("recherche");
    for rid in 2..=FILE as u64 + 1 {
        p.dire(chercher(rid, "en attente"));
    }
    p.dire(chercher(100, "de trop"));
    assert_eq!(p.reponse(100)["error"], "Trop de demandes en attente. Patientez.");
    // Un arrêt libère une place.
    p.dire(stop(2));
    assert_eq!(p.reponse(2)["stopped"], true);
    p.dire(chercher(101, "en attente"));
    p.attente(101);
}

#[test]
fn un_fil_qui_ne_demarre_pas_rend_tout() {
    static REFUS: AtomicBool = AtomicBool::new(false);
    let mut p = Page::avec(|m| {
        m.lancer = |travail| {
            if REFUS.load(SeqCst) {
                return Err(std::io::Error::other("essai"));
            }
            dans_un_fil(travail)
        };
    });
    p.dire(studio(1, "archive", 0));
    let archive = p.reponse(1)["data"]["html"].clone();
    REFUS.store(true, SeqCst);
    p.dire(studio(2, "open", 0));
    p.dire(controler(3, "poste"));
    for rid in [2, 3] {
        assert_eq!(p.reponse(rid)["error"], "Lecture impossible à démarrer sur ce poste.");
    }
    // L’écran Annuaire n’est ni resté prêté, ni perdu.
    p.dire(studio(4, "accountEnable", 0));
    assert!(string(&p.reponse(4)["error"]).contains("Relisez"));
    REFUS.store(false, SeqCst);
    p.dire(studio(5, "open", 0));
    assert_eq!(p.reponse(5)["data"]["html"], archive);
    assert!(p.lentes.parties().is_empty());
}

#[test]
fn quatre_controles_de_postes_au_plus() {
    let mut p = Page::ouvrir();
    let noms = ["a", "b", "c", "d", "e"];
    for (nom, rid) in noms.iter().zip(1..) {
        p.dire(controler(rid, nom));
    }
    assert_eq!(p.attente(5), "En attente. Quatre contrôles de postes sont déjà en cours.");
    for nom in &noms[..4] {
        p.lentes.attendre(nom);
    }
    assert_eq!(p.lentes.parties().len(), 4);
    p.lentes.ouvrir("b");
    assert_eq!(p.reponse(2)["ok"], true);
    p.lentes.attendre("e");
    // La fin de l’attente est annoncée elle aussi.
    let suite = p.suivant(&|v| v["rid"] == 5 && v["data"]["waiting"] == false);
    assert_eq!(suite["data"]["status"], "Lecture en cours…");
}

#[test]
fn un_controle_rate_garde_le_releve_de_postes_precedent() {
    let mut p = Page::ouvrir();
    let flotte = |rid, nom: &str| json!({"action":"Fleet","text":"PC-1","essai":nom,"rid":rid});
    p.dire(flotte(1, "complet"));
    p.lentes.ouvrir("complet");
    assert_eq!(p.reponse(1)["ok"], true);
    p.dire(flotte(2, "interrompu"));
    p.lentes.attendre("interrompu");
    p.dire(stop(2));
    assert_eq!(p.reponse(2)["ok"], false);
    // Un contrôle qui n’est pas celui du parc ne remplace pas la liste à exporter.
    p.dire(controler(3, "poste"));
    p.lentes.ouvrir("poste");
    assert_eq!(p.reponse(3)["ok"], true);
    let vue = Arc::new(Mutex::new(Value::Null));
    let copie = vue.clone();
    let mut p2 = Page::avec(move |m| {
        // Même parcours, relu directement dans le contrôleur après chaque fin.
        let (retour, fins) = channel();
        m.retour = retour;
        m.lancer = |travail| {
            travail();
            Ok(())
        };
        for (rid, nom) in [(1, "complet"), (2, "panique")] {
            let v = json!({"action":"Fleet","text":"PC-1","essai":nom,"rid":rid});
            m.traiter(Evenement::Message(v.to_string()));
            m.traiter(fins.try_recv().unwrap());
        }
        *copie.lock().unwrap() = json!(m.console.fleet);
    });
    p2.lentes.ouvrir("complet");
    p2.lentes.ouvrir("panique");
    p2.point();
    assert_eq!(*vue.lock().unwrap(), json!([{"essai":"complet"}]));
}

/// La question d’un redémarrage cite ce qu’une lecture de fond a trouvé, pour ce compte seulement.
#[test]
fn les_sessions_lues_en_fond_reviennent_dans_la_question() {
    let mut p = Page::ouvrir();
    let demander = |p: &mut Page, rid: u64| {
        p.dire(json!({"action":"Restart","target":"PC-1","rid":rid}));
        let question = p.reponse(rid);
        p.dire(json!({"action":"Decision","token":question["data"]["token"],"approved":false}));
        assert!(annulee(&p.reponse(rid)));
        string(&question["data"]["question"]).to_owned()
    };
    assert!(demander(&mut p, 1).ends_with("Les sessions ouvertes n’ont pas été lues."));
    for (rid, nom) in [(2, "sessions A"), (4, "sessions B")] {
        p.dire(controler(rid, nom));
        p.lentes.ouvrir(nom);
        assert_eq!(p.reponse(rid)["ok"], true);
        assert!(demander(&mut p, rid + 1).ends_with(&format!("perdu. Lues par {nom}.")));
    }
    p.dire(json!({"action":"UseAccount","id":"","rid":6}));
    assert_eq!(p.reponse(6)["ok"], true);
    assert!(demander(&mut p, 7).ends_with("n’ont pas été lues."));
}

#[test]
fn changer_de_compte_jette_les_lectures_en_cours() {
    let mut p = Page::ouvrir();
    p.dire(chercher(1, "sourde"));
    p.dire(controler(2, "poste"));
    p.lentes.attendre("sourde");
    p.lentes.attendre("poste");
    p.dire(chercher(3, "jamais"));
    p.dire(json!({"action":"UseAccount","id":"","rid":4}));
    // Une demande arrivée après le changement attend, puis part avec le nouveau compte.
    p.dire(chercher(5, "neuve"));
    for rid in 1..=3 {
        let r = p.reponse(rid);
        assert_eq!((&r["error"], &r["dropped"]), (&json!(ABANDON), &json!(true)), "{r}");
        assert_eq!(r["ok"], false);
    }
    assert_eq!(p.attente(5), "En attente du changement de session ou de compte.");
    // La lecture qui ignore l’arrêt ne bloque le changement qu’un instant.
    let compte = p.reponse(4);
    assert_eq!((&compte["action"], &compte["ok"]), (&json!("UseAccount"), &json!(true)), "{compte}");
    p.lentes.attendre("neuve");
    p.lentes.ouvrir("sourde");
    p.lentes.ouvrir("neuve");
    assert_eq!(p.reponse(5)["data"]["nom"], "neuve");
    // Le résultat tardif n’a ni réponse, ni effet sur l’écran du nouveau compte.
    p.dire(studio(6, "open", 0));
    assert_eq!(p.reponse(6)["ok"], true);
    assert!((1..=3).all(|rid| p.muette(rid)));
    assert!(!p.lentes.parties().contains(&"jamais".into()));
}

/// Un numéro resservi ne reçoit pas le résultat demandé avec l’ancien compte.
#[test]
fn un_resultat_tardif_ne_prend_pas_la_place_du_suivant() {
    let mut p = Page::ouvrir();
    p.dire(chercher(1, "sourde"));
    p.lentes.attendre("sourde");
    p.dire(json!({"action":"UseAccount","id":"","rid":2}));
    assert_eq!(p.reponse(1)["dropped"], true);
    assert_eq!(p.reponse(2)["ok"], true);
    p.dire(chercher(1, "neuve"));
    p.lentes.attendre("neuve");
    p.lentes.ouvrir("sourde");
    // Laisser à l’ancien fil le temps de rendre son résultat.
    std::thread::sleep(Duration::from_millis(60));
    assert!(p.muette(1));
    p.lentes.ouvrir("neuve");
    assert_eq!(p.reponse(1)["data"]["nom"], "neuve");
}

#[test]
fn une_question_ouverte_empeche_de_changer_de_compte_sans_rien_arreter() {
    let mut p = Page::ouvrir();
    p.dire(controler(1, "poste"));
    p.lentes.attendre("poste");
    p.dire(json!({"action":"Restart","target":"PC-1","rid":2}));
    assert_eq!(p.reponse(2)["action"], "Confirmation");
    p.dire(json!({"action":"UseAccount","id":"","rid":3}));
    assert_eq!(p.reponse(3)["error"], CONFIRMATION);
    p.dire(chercher(4, "refusée"));
    assert_eq!(p.reponse(4)["error"], CONFIRMATION);
    // Le contrôle lancé avant la question se termine normalement.
    assert!(p.muette(1));
    p.lentes.ouvrir("poste");
    assert_eq!(p.reponse(1)["data"]["nom"], "poste");
}

#[test]
fn la_fermeture_attend_les_lectures_sans_se_bloquer() {
    // Une lecture docile finit aussitôt, bien avant la patience accordée.
    let p = Page::avec(|m| m.patience = Duration::from_secs(20));
    p.dire(controler(1, "docile"));
    p.lentes.attendre("docile");
    p.dire(chercher(2, "recherche"));
    p.lentes.attendre("recherche");
    p.dire(chercher(3, "en attente"));
    let lentes = p.lentes.clone();
    assert!(p.fermer() < Duration::from_secs(10));
    assert_eq!(lentes.parties().len(), 2);
    // Une lecture qui ne répond plus ne retient pas la fenêtre.
    let p = Page::ouvrir();
    p.dire(controler(1, "sourde"));
    p.lentes.attendre("sourde");
    let duree = p.fermer();
    assert!(duree >= Duration::from_millis(300) && duree < Duration::from_secs(10), "{duree:?}");
}

#[test]
fn seule_une_lecture_peut_echouer_sans_arreter_waptext() {
    assert!(!fatale(Some(LECTURE), true) && !fatale(Some(LECTURE), false));
    assert!(fatale(Some(FIL), false) && fatale(Some("main"), false));
    // Un fil auxiliaire peut appartenir à une écriture en cours.
    assert!(fatale(None, true) && !fatale(None, false));
    // Avec « abort », une panique de lecture fermerait WAPTEXT malgré le garde-fou.
    let cargo = include_str!("../../../Cargo.toml").replace(' ', "");
    assert!(cargo.contains("\npanic=\"unwind\"") && !cargo.contains("\npanic=\"abort\""));
}

#[test]
fn preter_l_annuaire_et_copier_le_parc_restent_rapides() {
    let mut console = Controller::new(Path::new("."), Launch::default());
    console.session.hosts = crate::terminal::demo().into();
    assert_eq!(console.session.hosts.len(), 2844);
    // Les autres programmes de la machine ne font qu’allonger une mesure. La plus
    // courte est la bonne, et une seule sous la limite suffit.
    let meilleur = |essai: &mut dyn FnMut()| {
        let mut court = Duration::MAX;
        for prise in 0..60 {
            let depart = Reel::now();
            essai();
            court = court.min(depart.elapsed());
            if prise >= 6 && court < Duration::from_millis(20) {
                break;
            }
        }
        court
    };
    let pret = meilleur(&mut || {
        let etat = console.studio.preter();
        let (compte, vue) = (console.directory.lecture(), console.session.apercu());
        // Aucun poste n’est copié tant que le relevé ne change pas.
        assert!(std::ptr::eq(vue.hosts.as_ptr(), console.session.hosts.as_ptr()));
        drop((compte, vue));
        console.studio.directory = etat;
    });
    let copie = meilleur(&mut || {
        let vue = console.session.apercu();
        console.session.hosts[0]["businessSite"] = json!("ZZ");
        assert!(!std::ptr::eq(vue.hosts.as_ptr(), console.session.hosts.as_ptr()));
    });
    println!("2 844 postes · prêt et retour {pret:?} · copie complète {copie:?}");
    assert!(pret + copie < Duration::from_millis(50), "{pret:?} et {copie:?}");
}

#[test]
fn la_lecture_du_parc_annonce_ses_lignes_et_se_tait_une_fois_arretee() {
    let (vue, page) = std::sync::mpsc::channel();
    let drapeau = Arc::new(AtomicU8::new(0));
    let mut dire = recus(Numerote { vue, rid: Some(7), drapeau: Some(drapeau.clone()) });
    for (n, texte) in [(1, "1 ligne reçue"), (1250, "1 250 lignes reçues")] {
        dire(n);
        let r: Value = serde_json::from_str(&page.recv().unwrap()).unwrap();
        assert_eq!((&r["action"], &r["rid"], &r["data"]["lines"]), (&json!("Progress"), &json!(7), &json!(n)));
        assert_eq!(r["data"]["status"], format!("Lecture des postes · {texte}"));
    }
    drapeau.store(2, SeqCst);
    dire(2844);
    assert!(page.try_recv().is_err());
}

/// Scénarios reliés à une session WAPT. Le serveur est fictif, le profil aussi :
/// chaque essai se rejoue seul dans son propre processus.
#[cfg(not(windows))]
mod wapt {
    use super::*;
    use crate::http::essai::{client, Reponse};
    use std::collections::HashMap;

    const SERVEUR: &str = "https://alpha.exemple.invalid";
    fn profil(essai: &str) -> bool {
        let nom = format!("controller::moteur::tests::wapt::{essai}");
        let isole = crate::master::dossier_portable(&nom, r#"{"format":"WAPTEXT-Master-2"}"#);
        isole.is_some() && crate::profile::save(SERVEUR, "").is_ok()
    }
    /// Échanges reçus par le serveur fictif et nombre de lectures simultanées.
    #[derive(Default)]
    struct Vu {
        rangs: HashMap<String, usize>,
        ensemble: usize,
        maximum: usize,
        sorties: usize,
    }
    /// Chaque échange porte le nom de sa route et son rang, puis attend la main.
    fn connectee(refus: &'static str) -> (Page, Arc<Mutex<Vu>>) {
        connectee_sans(refus, "")
    }
    fn connectee_sans(refus: &'static str, coupee: &'static str) -> (Page, Arc<Mutex<Vu>>) {
        let vu = Arc::new(Mutex::new(Vu::default()));
        let (compte, lentes) = (vu.clone(), Arc::new(Mutex::new(None::<Arc<Barriere>>)));
        let barriere = lentes.clone();
        let page = Page::avec(move |m| {
            let serveur = client(move |chemin, _| {
                let route = chemin.split('?').next().unwrap().rsplit('/').next().unwrap();
                if route == "logout" {
                    compte.lock().unwrap().sorties += 1;
                    return Reponse::ok(json!([]));
                }
                let nom = {
                    let mut c = compte.lock().unwrap();
                    c.ensemble += 1;
                    c.maximum = c.maximum.max(c.ensemble);
                    let rang = c.rangs.entry(route.to_owned()).or_default();
                    *rang += 1;
                    format!("{route} {rang}")
                };
                let b = barriere.lock().unwrap().clone().unwrap();
                b.passer(&nom, &|| false);
                compte.lock().unwrap().ensemble -= 1;
                if nom == refus {
                    return Reponse::code(401, json!([]));
                }
                Reponse::ok(match nom.as_str() {
                    "hosts 1" => json!([{"uuid":"u-1","computer_name":"PC-1"},
                        {"uuid":"u-2","computer_name":"PC-2"}]),
                    "hosts 2" => json!([{"uuid":"u-3","computer_name":"PC-3"}]),
                    _ => json!([]),
                })
            });
            m.console.session = Session::opened(SERVEUR, "pilote").relier(serveur);
            m.console.session.hosts = vec![json!({"uuid":"u-0","name":"PC-0"})].into();
            m.console.disabled = json!(["adMaintenance", "adDefault", coupee]);
            // Aucun de ces essais ne doit avoir à patienter.
            m.patience = Duration::from_secs(20);
        });
        *lentes.lock().unwrap() = Some(page.lentes.clone());
        (page, vu)
    }
    fn api(rid: u64, op: &str) -> Value {
        json!({"action":"Api","op":op,"rid":rid})
    }
    fn appliquer(rid: u64, staged: u64) -> Value {
        json!({"action":"Api","op":"apply","staged":staged,"rid":rid})
    }
    /// Un écran lié au relevé, pour savoir quelle révision est valable.
    fn analyse(rid: u64, revision: u64) -> Value {
        json!({"action":"Studio","module":"Analyse","form":{"op":"open"},"revision":revision,
            "selected":[0],"rid":rid})
    }

    #[test]
    fn une_recherche_d_annuaire_avance_pendant_la_lecture_du_parc() {
        if !profil("une_recherche_d_annuaire_avance_pendant_la_lecture_du_parc") {
            return;
        }
        let (mut p, vu) = connectee("");
        p.dire(api(1, "hosts"));
        p.lentes.attendre("hosts 1");
        p.dire(chercher(2, "recherche"));
        p.lentes.ouvrir("recherche");
        assert_eq!(p.reponse(2)["data"]["nom"], "recherche");
        // Une écriture aussi : elle ne touche ni au relevé, ni au client WAPT.
        p.dire(json!({"action":"Restart","target":"PC-1","rid":3}));
        let token = p.reponse(3)["data"]["token"].clone();
        p.dire(json!({"action":"Decision","token":token,"approved":false,"rid":4}));
        assert!(annulee(&p.reponse(4)));
        assert!(p.muette(1));
        p.lentes.ouvrir("hosts 1");
        let r = p.reponse(1);
        assert_eq!((&r["data"]["ready"], &r["data"]["count"]), (&json!(true), &json!(2)), "{r}");
        p.fermer();
        assert_eq!(vu.lock().unwrap().sorties, 1);
    }

    #[test]
    fn trois_lectures_wapt_ensemble_la_quatrieme_attend() {
        if !profil("trois_lectures_wapt_ensemble_la_quatrieme_attend") {
            return;
        }
        let (mut p, vu) = connectee("");
        for rid in 1..=5 {
            p.dire(api(rid, "catalog"));
        }
        for rang in 1..=3 {
            p.lentes.attendre(&format!("packages {rang}"));
        }
        let attente = "En attente. Trois lectures WAPT sont déjà en cours.";
        assert_eq!((p.attente(4), p.attente(5)), (attente.into(), attente.into()));
        assert_eq!((p.lentes.parties().len(), vu.lock().unwrap().maximum), (3, 3));
        // Un arrêt répond aussitôt et libère la place, même si le serveur tarde.
        p.dire(stop(1));
        let r = p.reponse(1);
        assert_eq!((&r["ok"], &r["closed"]), (&json!(true), &json!(false)), "{r}");
        assert_eq!((&r["data"]["error"], &r["data"]["stopped"]), (&json!(ARRET), &json!(true)));
        p.lentes.attendre("packages 4");
        assert!(p.muette(5));
        for rang in 1..=5 {
            p.lentes.ouvrir(&format!("packages {rang}"));
        }
        for rid in 2..=5 {
            let r = p.reponse(rid);
            assert_eq!(r["data"]["packages"], json!([]), "{r}");
        }
        // La lecture arrêtée finit sans seconde réponse, et la session reste ouverte.
        assert!(p.muette(1));
        p.dire(analyse(6, 3));
        assert_eq!(p.reponse(6)["ok"], true);
    }

    #[test]
    fn un_releve_pret_ne_change_rien_avant_d_etre_affiche() {
        if !profil("un_releve_pret_ne_change_rien_avant_d_etre_affiche") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(api(1, "hosts"));
        p.lentes.ouvrir("hosts 1");
        let pret = p.reponse(1);
        let mut champs = pret["data"].as_object().unwrap().keys().collect::<Vec<_>>();
        champs.sort();
        assert_eq!(champs, ["count", "ready", "stamp"]);
        p.dire(analyse(2, 3));
        assert_eq!(p.reponse(2)["ok"], true);
        p.dire(appliquer(3, 2));
        let r = p.reponse(3);
        assert_eq!((&r["ok"], &r["data"]["closed"]), (&json!(true), &json!(false)), "{r}");
        assert!(string(&r["data"]["error"]).contains("n’est plus disponible"));
        // Une question ouverte retient l’affichage. Le relevé reste prêt.
        p.dire(json!({"action":"Restart","target":"PC-1","rid":4}));
        let token = p.reponse(4)["data"]["token"].clone();
        p.dire(appliquer(5, 1));
        let r = p.reponse(5);
        assert_eq!((&r["ok"], &r["data"]["error"]), (&json!(true), &json!(CONFIRMATION)));
        // Une lecture WAPT sans effet sur le relevé passe pendant ce temps.
        p.dire(api(6, "catalog"));
        p.lentes.ouvrir("packages 1");
        assert_eq!(p.reponse(6)["data"]["packages"], json!([]));
        p.dire(json!({"action":"Decision","token":token,"approved":false,"rid":7}));
        p.reponse(7);
        p.dire(analyse(8, 3));
        assert_eq!(p.reponse(8)["ok"], true);
        p.dire(appliquer(9, 1));
        let r = p.reponse(9);
        let revision = r["data"]["revision"].as_u64().unwrap();
        assert_eq!(r["data"]["hosts"].as_array().unwrap().len(), 2);
        assert_eq!(r["data"]["stamp"], pret["data"]["stamp"]);
        assert_ne!(revision, 3);
        p.dire(analyse(10, 3));
        assert!(string(&p.reponse(10)["error"]).contains("Le relevé WAPT a changé"));
        p.dire(analyse(11, revision));
        assert_eq!(p.reponse(11)["ok"], true);
        // Le même relevé ne s’affiche pas deux fois.
        p.dire(appliquer(12, 1));
        assert!(string(&p.reponse(12)["data"]["error"]).contains("n’est plus disponible"));
    }

    /// Arrêter ne coupe pas l’échange en cours. Relancer sans fin en ouvrirait trop.
    #[test]
    fn les_lectures_arretees_ne_s_accumulent_pas() {
        if !profil("les_lectures_arretees_ne_s_accumulent_pas") {
            return;
        }
        let (mut p, vu) = connectee("");
        for rid in 1..=WAPT_AVEC_ARRETS as u64 {
            p.dire(api(rid, "catalog"));
            p.lentes.attendre(&format!("packages {rid}"));
            p.dire(stop(rid));
            assert_eq!(p.reponse(rid)["data"]["stopped"], true);
        }
        p.dire(api(20, "catalog"));
        assert_eq!(p.attente(20), "En attente du serveur WAPT après un arrêt.");
        assert_eq!(vu.lock().unwrap().maximum, WAPT_AVEC_ARRETS);
        p.lentes.ouvrir("packages 3");
        p.lentes.ouvrir("packages 7");
        assert_eq!(p.reponse(20)["data"]["packages"], json!([]));
    }

    #[test]
    fn un_releve_arrete_n_est_jamais_prepare() {
        if !profil("un_releve_arrete_n_est_jamais_prepare") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(api(1, "hosts"));
        p.lentes.attendre("hosts 1");
        p.dire(stop(1));
        assert_eq!(p.reponse(1)["data"]["stopped"], true);
        // Le serveur finit quand même par répondre.
        p.lentes.ouvrir("hosts 1");
        p.rendue(1);
        p.dire(appliquer(2, 1));
        assert!(string(&p.reponse(2)["data"]["error"]).contains("n’est plus disponible"));
        p.dire(api(3, "hosts"));
        p.lentes.ouvrir("hosts 2");
        assert_eq!(p.reponse(3)["data"]["ready"], true);
        p.dire(appliquer(4, 3));
        assert_eq!(p.reponse(4)["data"]["hosts"][0]["name"], "PC-3");
    }

    /// Le rang gardé pour un poste désignerait un autre poste après le changement.
    #[test]
    fn une_lecture_liee_a_l_ancien_releve_ne_touche_pas_le_nouveau() {
        if !profil("une_lecture_liee_a_l_ancien_releve_ne_touche_pas_le_nouveau") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(api(1, "hosts"));
        p.lentes.ouvrir("hosts 1");
        p.reponse(1);
        p.dire(appliquer(2, 1));
        let revision = p.reponse(2)["data"]["revision"].clone();
        let agent = |rid: u64, uuid: &str, revision: &Value| {
            json!({"action":"Api","op":"agentUsers","arg":uuid,"revision":revision,"rid":rid})
        };
        // Sans changement, le relevé de l’agent rejoint sa fiche.
        p.dire(agent(3, "u-1", &revision));
        p.lentes.ouvrir("host_data 1");
        let r = p.reponse(3);
        assert_eq!((&r["ok"], &r["data"]["error"]), (&json!(true), &Value::Null), "{r}");
        p.dire(agent(4, "u-1", &revision));
        p.lentes.attendre("host_data 2");
        p.dire(api(5, "hosts"));
        p.lentes.ouvrir("hosts 2");
        p.reponse(5);
        p.dire(appliquer(6, 5));
        let suivante = p.reponse(6)["data"]["revision"].clone();
        p.lentes.ouvrir("host_data 2");
        let r = p.reponse(4);
        assert_eq!((&r["ok"], &r["data"]["closed"]), (&json!(true), &json!(false)));
        let motif = "Le parc a changé pendant cette lecture. Relancez-la.";
        assert_eq!(r["data"]["error"], motif, "{r}");
        // La demande faite avec l’ancienne révision est refusée avant de partir.
        p.dire(agent(7, "u-3", &revision));
        assert!(p.reponse(7)["data"]["error"].is_string());
        p.dire(agent(8, "u-3", &suivante));
        p.lentes.ouvrir("host_data 3");
        assert_eq!(p.reponse(8)["data"]["error"], Value::Null);
    }

    /// Relevé étendu : une lecture de fond, rattachée au parc affiché, jamais à celui d’après.
    #[test]
    fn le_releve_etendu_ne_vaut_que_pour_le_parc_affiche() {
        if !profil("le_releve_etendu_ne_vaut_que_pour_le_parc_affiche") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(api(1, "hosts"));
        p.lentes.ouvrir("hosts 1");
        p.reponse(1);
        p.dire(appliquer(2, 1));
        let revision = p.reponse(2)["data"]["revision"].clone();
        p.dire(api(3, "extended"));
        p.lentes.ouvrir("hosts 2");
        let r = p.reponse(3);
        assert_eq!((&r["ok"], &r["data"]["error"]), (&json!(true), &Value::Null), "{r}");
        assert_eq!(r["data"]["revision"], revision);
        // Le serveur ne parle que de u-3 : les deux postes affichés restent inconnus.
        assert_eq!((&r["data"]["extended"]["matched"], &r["data"]["extended"]["missing"]), (&json!(0), &json!(2)));
        assert_eq!(r["data"]["rows"], Value::Null);
        p.dire(api(4, "extended"));
        p.lentes.attendre("hosts 3");
        p.dire(api(5, "hosts"));
        p.lentes.ouvrir("hosts 4");
        p.reponse(5);
        p.dire(appliquer(6, 5));
        p.reponse(6);
        p.lentes.ouvrir("hosts 3");
        let r = p.reponse(4);
        assert_eq!(r["data"]["error"], "Le parc a changé pendant cette lecture. Relancez-la.", "{r}");
        assert_eq!(r["data"]["closed"], false);
    }

    #[test]
    fn un_releve_ancien_ne_remplace_pas_le_plus_recent() {
        if !profil("un_releve_ancien_ne_remplace_pas_le_plus_recent") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(api(1, "hosts"));
        p.lentes.attendre("hosts 1");
        p.dire(api(2, "hosts"));
        p.lentes.attendre("hosts 2");
        p.lentes.ouvrir("hosts 2");
        assert_eq!(p.reponse(2)["data"]["count"], 1);
        p.lentes.ouvrir("hosts 1");
        let r = p.reponse(1);
        assert_eq!((&r["ok"], &r["data"]["closed"]), (&json!(true), &json!(false)));
        assert_eq!(r["data"]["error"], "Un relevé plus récent a déjà été lu.");
        p.dire(appliquer(3, 1));
        assert!(p.reponse(3)["data"]["error"].is_string());
        p.dire(appliquer(4, 2));
        assert_eq!(p.reponse(4)["data"]["hosts"][0]["name"], "PC-3");
    }

    #[test]
    fn un_nouveau_releve_ecarte_la_recherche_commencee_avant_lui() {
        if !profil("un_nouveau_releve_ecarte_la_recherche_commencee_avant_lui") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(chercher(1, "recherche"));
        p.lentes.attendre("recherche");
        p.dire(api(2, "hosts"));
        p.lentes.ouvrir("hosts 1");
        p.reponse(2);
        p.dire(appliquer(3, 2));
        let revision = p.reponse(3)["data"]["revision"].as_u64().unwrap();
        p.lentes.ouvrir("recherche");
        assert_eq!(p.reponse(1)["error"], RELEVE);
        // L’écran est revenu : il se rouvre sur le nouveau relevé.
        p.dire(studio(4, "open", revision));
        assert_eq!(p.reponse(4)["ok"], true);
    }

    #[test]
    fn un_resultat_apres_la_deconnexion_est_jete() {
        if !profil("un_resultat_apres_la_deconnexion_est_jete") {
            return;
        }
        let (mut p, vu) = connectee("");
        p.dire(api(1, "hosts"));
        p.dire(controler(2, "poste"));
        p.lentes.attendre("hosts 1");
        p.lentes.attendre("poste");
        let depart = Reel::now();
        p.dire(json!({"action":"ApiLogout","rid":3}));
        let r = p.reponse(1);
        assert_eq!((&r["ok"], &r["data"]["dropped"]), (&json!(true), &json!(true)), "{r}");
        assert_eq!(p.reponse(2)["dropped"], true);
        assert_eq!(p.reponse(3)["ok"], true);
        // Le serveur ne répond toujours pas. La déconnexion ne l’attend pas.
        assert!(depart.elapsed() < Duration::from_secs(10));
        // Le serveur répond après la déconnexion. Rien n’est préparé, rien n’est affiché.
        p.lentes.ouvrir("hosts 1");
        p.dire(appliquer(4, 1));
        assert!(p.reponse(4)["data"]["hosts"].is_null());
        // Une nouvelle lecture sans session est refusée sans joindre le serveur.
        p.dire(api(5, "hosts"));
        let r = p.reponse(5);
        assert_eq!((&r["ok"], &r["closed"]), (&json!(false), &json!(true)), "{r}");
        assert!(string(&r["error"]).contains("onnectez-vous"), "{r}");
        assert!(p.muette(1) && p.muette(2));
        assert_eq!(p.lentes.parties().len(), 2);
        p.fermer();
        assert_eq!(vu.lock().unwrap().sorties, 1);
    }

    /// Le relevé affiché reste, daté. L’annuaire ne passe pas par cette session et
    /// continue. Les lectures du serveur sont perdues, et plus rien ne part.
    #[test]
    fn un_refus_401_garde_le_releve_et_ecarte_les_autres_lectures_wapt() {
        if !profil("un_refus_401_garde_le_releve_et_ecarte_les_autres_lectures_wapt") {
            return;
        }
        let (mut p, vu) = connectee("packages 1");
        p.dire(api(1, "hosts"));
        p.lentes.attendre("hosts 1");
        p.dire(chercher(2, "recherche"));
        p.lentes.attendre("recherche");
        p.dire(chercher(4, "ensuite"));
        p.dire(api(5, "catalog"));
        p.lentes.ouvrir("packages 1");
        let r = p.reponse(5);
        assert_eq!((&r["ok"], &r["closed"]), (&json!(false), &json!(true)), "{r}");
        let etat = &r["stale"];
        assert_eq!((&etat["cause"], &etat["open"]), (&json!("session"), &json!(false)), "{r}");
        assert_eq!((&etat["stamp"], &etat["reason"]), (&json!("30/12/2026 18:24:00"), &r["error"]));
        assert_eq!(p.reponse(1)["data"]["dropped"], true);
        for (rid, nom) in [(2, "recherche"), (4, "ensuite")] {
            assert!(p.muette(rid));
            p.lentes.ouvrir(nom);
            assert_eq!(p.reponse(rid)["data"]["nom"], nom);
        }
        // Les écrans tirés du relevé restent lisibles, sous la même révision.
        p.dire(analyse(6, 3));
        assert_eq!(p.reponse(6)["ok"], true);
        p.dire(json!({"action":"Restart","target":"PC-0","rid":8}));
        let r = p.reponse(8);
        assert_eq!((&r["ok"], &r["effect"], &r["next"]), (&json!(false), &json!("none"), &json!("connect")), "{r}");
        assert_eq!(r["error"], crate::admin::PERIME);
        // Une lecture du serveur demande une connexion, sans effacer l’écran.
        p.dire(api(9, "catalog"));
        let r = p.reponse(9);
        assert_eq!((&r["closed"], &r["data"]["closed"]), (&json!(false), &json!(false)), "{r}");
        assert_eq!(r["data"]["error"], "Connectez-vous au serveur WAPT.");
        // Le relevé demandé avant l’expiration arrive trop tard.
        p.lentes.ouvrir("hosts 1");
        p.rendue(1);
        p.dire(appliquer(10, 1));
        assert!(p.reponse(10)["data"]["hosts"].is_null());
        // Fermer le relevé rend une console vide.
        p.dire(json!({"action":"ApiLogout","rid":11}));
        assert_eq!(p.reponse(11)["ok"], true);
        p.dire(analyse(12, 3));
        assert_eq!(p.reponse(12)["ok"], false);
        assert_eq!(p.lentes.parties().len(), 4);
        p.fermer();
        // Le serveur a déjà fermé cette session.
        assert_eq!(vu.lock().unwrap().sorties, 0);
    }

    /// Une relecture qui échoue marque le relevé. La suivante le remplace.
    #[test]
    fn une_relecture_interrompue_garde_le_releve_jusqu_a_la_suivante() {
        if !profil("une_relecture_interrompue_garde_le_releve_jusqu_a_la_suivante") {
            return;
        }
        let mut p = Page::avec(|m| {
            let mut rang = 0;
            let rang = Mutex::new(move || {
                rang += 1;
                rang
            });
            let serveur = client(move |_, _| {
                let premiere = rang.lock().unwrap()() == 1;
                assert!(!premiere, "panique voulue par l’essai");
                Reponse::ok(json!([{"uuid":"u-1","computer_name":"PC-1"}]))
            });
            m.console.session = Session::opened(SERVEUR, "pilote").relier(serveur);
        });
        p.dire(api(1, "hosts"));
        let r = p.reponse(1);
        assert_eq!((&r["ok"], &r["data"]["error"]), (&json!(true), &json!(INTERNE)), "{r}");
        assert_eq!((&r["closed"], &r["data"]["stale"]["open"]), (&json!(false), &json!(true)), "{r}");
        p.dire(json!({"action":"Restart","target":"PC-0","rid":2}));
        let r = p.reponse(2);
        assert_eq!((&r["error"], &r["next"]), (&json!(crate::admin::PERIME), &json!("reload")));
        p.dire(api(3, "hosts"));
        assert_eq!(p.reponse(3)["data"]["ready"], true);
        // Le relevé prêt ne change rien tant qu’il n’est pas affiché.
        p.dire(json!({"action":"Restart","target":"PC-0","rid":4}));
        assert_eq!(p.reponse(4)["error"], crate::admin::PERIME);
        p.dire(appliquer(5, 3));
        let r = p.reponse(5);
        assert_eq!((&r["data"]["hosts"][0]["name"], &r["data"]["stale"]), (&json!("PC-1"), &Value::Null), "{r}");
        p.dire(json!({"action":"Restart","target":"PC-1","rid":6}));
        assert_eq!(p.reponse(6)["action"], "Confirmation");
    }

    #[test]
    fn un_refus_401_efface_tout_quand_la_fonction_est_coupee() {
        if !profil("un_refus_401_efface_tout_quand_la_fonction_est_coupee") {
            return;
        }
        let (mut p, vu) = connectee_sans("packages 1", "keepScreen");
        p.dire(api(1, "hosts"));
        p.lentes.attendre("hosts 1");
        p.dire(chercher(2, "recherche"));
        p.lentes.attendre("recherche");
        p.dire(chercher(3, "jamais"));
        p.dire(api(4, "catalog"));
        p.lentes.ouvrir("packages 1");
        let r = p.reponse(4);
        assert_eq!((&r["ok"], &r["closed"]), (&json!(false), &json!(true)), "{r}");
        assert!(string(&r["error"]).contains("401") && r["stale"].is_null(), "{r}");
        for rid in [1, 2, 3] {
            let r = p.reponse(rid);
            assert!(r["dropped"] == true || r["data"]["dropped"] == true, "{r}");
        }
        // L’annuaire reste utilisable sans serveur WAPT.
        p.dire(studio(5, "open", 0));
        assert_eq!(p.reponse(5)["ok"], true);
        p.lentes.ouvrir("hosts 1");
        p.fermer();
        // Le serveur a déjà fermé cette session.
        assert_eq!(vu.lock().unwrap().sorties, 0);
    }

    #[test]
    fn une_panique_de_lecture_wapt_garde_la_session() {
        if !profil("une_panique_de_lecture_wapt_garde_la_session") {
            return;
        }
        let mut p = Page::avec(|m| {
            let serveur = client(|chemin, _| {
                assert!(!chemin.contains("packages"), "panique voulue par l’essai");
                Reponse::ok(json!([{"uuid":"u-1","computer_name":"PC-1"}]))
            });
            m.console.session = Session::opened(SERVEUR, "pilote").relier(serveur);
        });
        p.dire(api(1, "catalog"));
        let r = p.reponse(1);
        assert_eq!((&r["ok"], &r["data"]["closed"]), (&json!(true), &json!(false)), "{r}");
        assert_eq!(r["data"]["error"], INTERNE);
        p.dire(api(2, "hosts"));
        assert_eq!(p.reponse(2)["data"]["ready"], true);
    }

    #[test]
    fn sans_numero_le_parc_arrive_complet_comme_avant() {
        if !profil("sans_numero_le_parc_arrive_complet_comme_avant") {
            return;
        }
        let (mut p, _) = connectee("");
        p.dire(controler(1, "poste"));
        p.lentes.attendre("poste");
        p.dire(json!({"action":"Api","op":"hosts"}));
        p.lentes.ouvrir("hosts 1");
        let r = p.suivant(&|v| v["action"] == "Api");
        assert_eq!((&r["rid"], &r["data"]["ready"]), (&Value::Null, &Value::Null));
        assert_eq!(r["data"]["hosts"].as_array().unwrap().len(), 2);
        // L’arrêt sans numéro vise cette lecture exclusive, pas le contrôle de poste.
        p.dire(json!({"action":"Api","op":"catalog"}));
        p.lentes.attendre("packages 1");
        p.dire(json!({"action":"Stop"}));
        assert!(!arretee(&p.arrets.table().travaux[0].1));
        p.lentes.ouvrir("packages 1");
        let r = p.suivant(&|v| v["action"] == "Api");
        assert_eq!((&r["ok"], &r["error"]), (&json!(false), &json!(ARRET)));
    }

    /// Donne aussi la durée, sans la borner : elle suit la charge de la machine.
    #[test]
    fn un_releve_de_2844_postes_s_affiche_en_entier() {
        if !profil("un_releve_de_2844_postes_s_affiche_en_entier") {
            return;
        }
        let fiches: Vec<Value> = crate::terminal::demo()
            .iter()
            .map(|h| json!({"uuid":h["uuid"],"computer_name":h["name"],"computer_fqdn":h["fqdn"]}))
            .collect();
        let mut p = Page::avec(move |m| {
            let serveur = client(move |_, _| Reponse::ok(json!(fiches)));
            m.console.session = Session::opened(SERVEUR, "pilote").relier(serveur);
        });
        let mut durees = vec![];
        for rid in [1, 3, 5] {
            p.dire(api(rid, "hosts"));
            assert_eq!(p.reponse(rid)["data"]["count"], 2844);
            let depart = Reel::now();
            p.dire(appliquer(rid + 1, rid));
            assert_eq!(p.reponse(rid + 1)["data"]["hosts"].as_array().unwrap().len(), 2844);
            durees.push(depart.elapsed());
        }
        println!("2 844 postes · du relevé prêt à la réponse complète {:?}", durees.iter().min());
    }
}

#[test]
fn demonstration_attend_aussi_les_lectures_oubliees_et_les_enregistrements() {
    let (vue, messages) = channel();
    let mut c = Controller::new(Path::new("."), Launch::default());
    c.started = true;
    let (mut m, _fins) = Moteur::en_ligne(c, Arc::default(), vue);
    let entrer = json!({"action":"Demonstration","approved":true,"rid":3}).to_string();
    for cle in ["demonstration", "Postes", "Lots", "Annuaire"] {
        m.console.disabled = json!([cle]);
        assert!(m.recevoir(entrer.clone()));
        let refus: Value = serde_json::from_str(&messages.try_recv().unwrap()).unwrap();
        assert_eq!(refus["error"], OFF);
        assert!(m.exercice.is_none());
    }
    m.console.disabled = json!([]);
    assert!(m.recevoir(json!({"action":"Demonstration","approved":false}).to_string()));
    m.gardes = 1;
    assert!(m.recevoir(entrer.clone()));
    m.gardes = 0;
    m.console.pending = Some(Pending::new(&json!({"action":"Restart"})).unwrap());
    assert!(m.recevoir(entrer.clone()));
    m.console.pending = None;
    m.cours.push(Cours {
        rid: 4, action: "Api".into(), voie: Voie::Wapt,
        drapeau: Arc::new(AtomicU8::new(2)), depuis: Instant::now(),
        phase: String::new(), revision: 1, repondu: true,
    });
    assert!(m.recevoir(entrer.clone()));
    m.oublier();
    assert!(m.recevoir(entrer.clone()));
    assert!(m.exercice.is_none());
    m.finir(Fin { rid: 4, generation: 0, retour: Retour::Wapt(None) });
    assert!(!m.recevoir(entrer));
    assert!(m.exercice.is_some());
}
