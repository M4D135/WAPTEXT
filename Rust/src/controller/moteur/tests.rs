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
                m.tourner(&demandes);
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
        assert!(!nom.starts_with("panique"), "panique voulue par l’essai");
        console.fleet = vec![json!({"essai":nom})];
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
    assert_eq!((&refus["action"], &refus["error"]), (&json!("Restart"), &json!("Opération annulée.")));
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
    assert_eq!(p.reponse(13)["error"], "Opération annulée.");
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

#[test]
fn un_arret_recu_pendant_une_question_vaut_un_refus() {
    let mut p = Page::ouvrir();
    p.dire(json!({"action":"Restart","target":"PC-1","rid":1}));
    let token = p.reponse(1)["data"]["token"].clone();
    p.dire(stop(1));
    p.dire(json!({"action":"Decision","token":token,"approved":true}));
    assert_eq!(p.reponse(1)["error"], "Opération annulée.");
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
