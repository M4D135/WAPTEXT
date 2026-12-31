//! Les gestes sur un poste passent par la même porte : réglage, contrôle de la demande, question
//! écrite ici, puis exactement ce qui a été montré. Aucun poste n’est joint par ces essais.
use super::*;

const HOST: &str = "pc-lab-0001.wxdemo.local";

fn window() -> Controller<'static> {
    let mut host = Controller::new(Path::new("."), Launch::default());
    host.started = true;
    host
}
fn tell(host: &mut Controller, v: Value) -> Value {
    let (tx, _rx) = std::sync::mpsc::channel();
    serde_json::from_str(&host.handle(v, &tx, &AtomicU8::new(0))).unwrap()
}
fn ask(action: &str, more: Value) -> Value {
    let mut v = json!({"action":action,"target":HOST,"inconnu":"format c:"});
    for (k, x) in more.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}
/// Les huit envois, avec un morceau attendu de leur question.
fn writes() -> Vec<(Value, &'static str)> {
    let key = json!({"id":2,"user":"LABO\\demo1","logon":"133"});
    let job = json!({"printer":"Accueil","id":12,"submitted":"20261230102030.000000+000"});
    let two = json!([{"name":HOST,"seen":"Running"},{"name":"pc-lab-0002.wxdemo.local","seen":"Running"}]);
    vec![
        (ask("ChangeService", json!({"service":"Spooler","step":"restart","seen":{"Spooler":"Running"}})), "Impression"),
        (ask("DropPrintJob", json!({"key":job})), "Le document sera perdu."),
        (ask("SessionMessage", json!({"key":key,"text":"Bonjour"})), "« Bonjour »"),
        (ask("CloseSession", json!({"key":key})), "LABO\\demo1"),
        (ask("PlanRestart", json!({"delay":10})), "10 minutes"),
        (ask("CancelRestart", json!({})), "Annuler le redémarrage"),
        (ask("RefreshPolicies", json!({})), "stratégies"),
        (ask("SeriesRestart", json!({"service":"Spooler","targets":two})), "2 postes"),
    ]
}

#[test]
fn chaque_envoi_montre_sa_cible_et_n_envoie_que_ce_qui_est_montre() {
    let mut host = window();
    for (request, said) in writes() {
        let action = string(&request["action"]).to_owned();
        let shown = tell(&mut host, request.clone());
        let data = &shown["data"];
        assert_eq!((&shown["action"], &data["operation"]), (&json!("Confirmation"), &json!(action)), "{shown}");
        let question = string(&data["question"]);
        assert!(question.contains(HOST) && question.contains(said), "{question}");
        assert!(!string(&data["label"]).is_empty());
        for list in ["effects", "untouched"] {
            assert!(!data[list].as_array().unwrap().is_empty(), "{action} {list}");
        }
        assert_eq!(data["challenge"].is_string(), action == "SeriesRestart");
        let kept = &host.pending.as_ref().unwrap().request;
        assert!(kept["inconnu"].is_null() && !kept.to_string().contains("format c:"), "{kept}");
        assert_eq!(kept["action"], json!(action));
        // Refuser ne laisse rien : ni question, ni envoi.
        let no = tell(&mut host, json!({"action":"Decision","token":data["token"],"approved":false}));
        assert_eq!((&no["ok"], &no["effect"]), (&json!(false), &json!("none")), "{no}");
        assert!(host.pending.is_none());
        // Un jeton d’une autre question n’ouvre rien.
        tell(&mut host, request);
        let no = tell(&mut host, json!({"action":"Decision","token":"autre","approved":true}));
        assert_eq!((&no["ok"], &no["effect"]), (&json!(false), &json!("none")), "{no}");
        host.pending = None;
    }
}

#[test]
fn une_serie_exige_le_nombre_de_postes() {
    let mut host = window();
    let (request, _) = writes().pop().unwrap();
    for typed in [json!(null), json!(""), json!("1"), json!("20"), json!(2)] {
        let token = tell(&mut host, request.clone())["data"]["token"].clone();
        let mut decision = json!({"action":"Decision","token":token,"approved":true});
        decision["challenge"] = typed.clone();
        let no = tell(&mut host, decision);
        assert_eq!((&no["ok"], &no["effect"]), (&json!(false), &json!("none")), "{typed}");
        assert!(string(&no["error"]).starts_with("Valeur de confirmation incorrecte"), "{no}");
    }
}

#[test]
fn un_reglage_coupe_refuse_aussi_l_appel_direct() {
    let mut requests: Vec<_> = writes().into_iter().map(|(v, _)| v).collect();
    requests.extend(["Services", "PrintJobs", "Sessions", "Trust", "Admins", "Policies", "Crashes", "LastStart", "SeriesStates", "SeriesSessions", "Restart", "StartService", "RestartService"].map(|a| ask(a, json!({}))));
    for request in requests {
        let keys = ops::features(&request);
        // Un compte à rebours déjà lancé reste annulable.
        assert_eq!(keys.is_empty(), request["action"] == "CancelRestart");
        for key in keys {
            let mut host = window();
            host.disabled = json!([key]);
            let no = tell(&mut host, request.clone());
            assert_eq!(no["error"], "Fonction désactivée dans la configuration.", "{key} {request}");
            assert!(host.pending.is_none());
        }
    }
}

#[test]
fn un_redemarrage_rappelle_qui_serait_coupe() {
    let mut host = window();
    let question = |host: &mut Controller, action: &str, target: &str| {
        let mut v = ask(action, json!({"delay":10}));
        v["target"] = json!(target);
        let shown = tell(host, v);
        host.pending = None;
        string(&shown["data"]["question"]).to_owned()
    };
    let unread = "Les sessions ouvertes n’ont pas été lues.";
    for action in ["Restart", "PlanRestart"] {
        assert!(question(&mut host, action, HOST).ends_with(unread));
    }
    let read = |users: Value| json!({"at":"31/12/2026 10:00:00","sessions":users});
    host.seat("Sessions", &HOST.to_uppercase(), &read(json!([{"user":"LABO\\demo1","state":"Active"}])));
    for action in ["Restart", "PlanRestart"] {
        let said = question(&mut host, action, HOST);
        assert!(said.ends_with("Sessions lues le 31/12/2026 10:00:00, qui seront fermées : LABO\\demo1 (active)."), "{said}");
        // La lecture d’un poste ne parle pas d’un autre.
        assert!(question(&mut host, action, "pc-lab-0002.wxdemo.local").ends_with(unread));
    }
    // Une liste vide est lue. Elle ne vaut pas une lecture absente.
    host.seat("Sessions", HOST, &read(json!([])));
    assert!(question(&mut host, "Restart", HOST).ends_with("Aucune session ouverte à la lecture du 31/12/2026 10:00:00."));
    // Un détail refusé non plus.
    host.seat("Sessions", HOST, &json!({"detail":false,"at":"31/12/2026 10:05:00","sessions":[]}));
    assert!(question(&mut host, "PlanRestart", HOST).ends_with("mais le poste a refusé le détail des sessions."));
    // Fermer une session périme la liste. Lire un service, non.
    host.seat("Service", HOST, &json!({}));
    assert_eq!(host.seated.len(), 1);
    host.seat("CloseSession", HOST, &json!({"message":"Session fermée."}));
    assert!(question(&mut host, "Restart", HOST).ends_with(unread));
}
