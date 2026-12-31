//! Gestes sur un poste : ce qui est contrôlé avant la question, et la question elle-même.
//! La demande confirmée est reconstruite ici. Un champ inconnu envoyé par la page ne part jamais.
use super::*;
use crate::string;

/// Demande prête à confirmer.
#[derive(Debug)]
pub(crate) struct Order {
    pub(crate) request: Value,
    pub(crate) question: String,
    pub(crate) label: &'static str,
    /// Valeur à recopier : le nombre de postes d’une série.
    pub(crate) challenge: Option<String>,
}

/// Réglages de Fonctionnalités dont chacun suffit à refuser la demande. Un redémarrage déjà
/// annoncé reste annulable : couper la fonction laisserait un compte à rebours sans bouton.
pub(crate) fn features(v: &Value) -> &'static [&'static str] {
    match string(&v["action"]) {
        "Restart" => &["restart"],
        "StartService" => &["startService"],
        "RestartService" => &["restartService"],
        "Services" => &["services"],
        "ChangeService" => &["services", "serviceChange"],
        "PrintJobs" => &["printJobs"],
        "DropPrintJob" => &["printJobs", "printDrop"],
        "Sessions" => &["sessions"],
        "SessionMessage" | "CloseSession" => &["sessions", "sessionActions"],
        "PlanRestart" | "LastStart" => &["planRestart"],
        "Trust" => &["trust"],
        "Admins" => &["localAdmins"],
        "Policies" => &["appliedPolicies"],
        "RefreshPolicies" => &["appliedPolicies", "policyRefresh"],
        "Crashes" => &["history"],
        "SeriesStates" => &["series"],
        "SeriesSessions" => &["series", "sessions"],
        "SeriesRestart" if v["service"] == services::WAPT_NAME => &["series", "restartService"],
        "SeriesRestart" => &["series", "serviceChange"],
        _ => &[],
    }
}

/// Une demande de la liste, relue et réécrite. `None` : une autre demande, contrôlée ailleurs.
pub(crate) fn order(v: &Value) -> Res<Option<Order>> {
    let action = string(&v["action"]);
    if action == "SeriesRestart" {
        return series::order(v).map(Some);
    }
    if !matches!(action, "ChangeService" | "DropPrintJob" | "SessionMessage" | "CloseSession" | "PlanRestart" | "CancelRestart" | "RefreshPolicies") {
        return Ok(None);
    }
    let name = support_target(action, string(&v["target"]))?.0;
    let mut request = json!({"action":action,"target":name});
    let (question, label) = match action {
        "ChangeService" => services::order(v, &name, &mut request)?,
        "DropPrintJob" => (printing::order(v, &name, &mut request)?, "Supprimer ce travail"),
        "SessionMessage" => (sessions::order(v, &name, &mut request)?, "Envoyer le message"),
        "CloseSession" => (sessions::order(v, &name, &mut request)?, "Fermer cette session"),
        "PlanRestart" => (shutdown::order(v, &name, &mut request)?, "Prévenir et programmer"),
        "CancelRestart" => (format!("Annuler le redémarrage prévu sur {name} ?"), "Annuler le redémarrage"),
        _ => (format!("Demander à {name} de traiter ses stratégies maintenant ?"), "Demander le traitement"),
    };
    Ok(Some(Order { request, question, label, challenge: None }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const HOST: &str = "PC-01.site.wxdemo.local";
    fn ask(action: &str, more: Value) -> Res<Order> {
        let mut v = json!({"action":action,"target":HOST,"commande":"format c:","follow":true});
        for (k, x) in more.as_object().unwrap() {
            v[k] = x.clone();
        }
        order(&v).map(Option::unwrap)
    }

    #[test]
    fn la_demande_confirmee_ne_garde_que_les_champs_connus() {
        let seen = json!({"Spooler":"Running","autre":"x"});
        let o = ask("ChangeService", json!({"service":"Spooler","step":"restart","seen":seen})).unwrap();
        assert_eq!(o.request, json!({"action":"ChangeService","target":HOST,"service":"Spooler","step":"restart","seen":{"Spooler":"Running"}}));
        assert_eq!(o.question, "Redémarrer le service Impression (Spooler) sur PC-01.site.wxdemo.local ? État lu : en cours.");
        assert_eq!((o.label, o.challenge), ("Redémarrer le service", None));

        let key = json!({"printer":"Accueil","id":12,"submitted":"20261230102030.000000+000","chemin":"x"});
        let o = ask("DropPrintJob", json!({"key":key})).unwrap();
        assert_eq!(o.request["key"], json!({"printer":"Accueil","id":12,"submitted":"20261230102030.000000+000"}));
        assert!(o.question.starts_with("Supprimer le travail 12 de l’imprimante Accueil sur PC-01.site.wxdemo.local ? Envoyé le 30/12/2026"), "{}", o.question);
        assert!(o.question.ends_with("Le document sera perdu."));

        let key = json!({"id":3,"user":r"EXEMPLE\c.martin","logon":"133","x":1});
        let o = ask("CloseSession", json!({"key":key,"text":"ignoré"})).unwrap();
        assert_eq!(o.request, json!({"action":"CloseSession","target":HOST,"key":{"id":3,"user":r"EXEMPLE\c.martin","logon":"133"}}));
        assert!(o.question.contains(r"Fermer la session de EXEMPLE\c.martin sur PC-01"));
        let o = ask("SessionMessage", json!({"key":key,"text":" Bonjour\nà midi "})).unwrap();
        assert_eq!(o.request["text"], "Bonjour\r\nà midi");
        assert!(o.question.contains("« Bonjour à midi »"), "{}", o.question);

        let o = ask("PlanRestart", json!({"delay":15,"force":"oui","message":"libre"})).unwrap();
        assert_eq!(o.request, json!({"action":"PlanRestart","target":HOST,"delay":15,"force":false}));
        assert!(o.question.contains("dans 15 minutes") && o.question.contains("« Le service informatique"));
        for action in ["CancelRestart", "RefreshPolicies"] {
            let o = ask(action, json!({})).unwrap();
            assert_eq!(o.request, json!({"action":action,"target":HOST}));
            assert!(o.question.contains(HOST));
        }
    }
    #[test]
    fn une_demande_hors_liste_n_atteint_pas_la_confirmation() {
        let service = |service: &str, step: &str, state: &str| json!({"service":service,"step":step,"seen":{"Spooler":state}});
        let key = |k: Value| json!({"key":k,"text":"Bonjour"});
        for (action, more) in [
            ("ChangeService", service("Tout", "restart", "Running")),
            ("ChangeService", service("Spooler", "delete", "Running")),
            ("ChangeService", service("Spooler", "restart", "")),
            ("ChangeService", service("Spooler", "restart", "<b>")),
            ("ChangeService", service("WindowsUpdate", "stop", "Running")),
            ("ChangeService", service("waptservice", "restart", "Running")),
            ("DropPrintJob", key(json!(null))),
            ("DropPrintJob", key(json!({"printer":"","id":1,"submitted":""}))),
            ("DropPrintJob", key(json!({"printer":"A","id":-1,"submitted":""}))),
            ("DropPrintJob", key(json!({"printer":"A\n","id":1,"submitted":""}))),
            ("CloseSession", key(json!({"id":1,"user":r"EXEMPLE\","logon":"1"}))),
            ("CloseSession", key(json!({"id":1,"user":"a","logon":"demain"}))),
            ("CloseSession", key(json!({"id":"1","user":"a","logon":"1"}))),
            // Heure d’ouverture non fournie par le poste : rien ne distingue une session remplacée.
            ("CloseSession", key(json!({"id":1,"user":"a","logon":"0"}))),
            ("SessionMessage", key(json!({"id":1,"user":"a","logon":"-1"}))),
            ("SessionMessage", json!({"key":{"id":1,"user":"a","logon":"1"},"text":" "})),
            ("PlanRestart", json!({"delay":0})),
            ("PlanRestart", json!({"delay":7})),
        ] {
            assert!(ask(action, more.clone()).is_err(), "{action} {more}");
        }
        for target in ["", "10.0.0.5", "PC-01.ailleurs.example", "localhost"] {
            for action in ["CancelRestart", "RefreshPolicies"] {
                assert!(order(&json!({"action":action,"target":target})).is_err(), "{action} {target}");
            }
        }
        // Les autres demandes gardent leur propre contrôle.
        for action in ["Restart", "Move", "Sessions", "Fleet", ""] {
            assert!(order(&json!({"action":action,"target":HOST})).unwrap().is_none());
        }
    }
    #[test]
    fn une_serie_demande_le_nombre_de_postes() {
        let list = |seen: &str| json!({"action":"SeriesRestart","service":"Spooler","targets":[{"name":HOST,"seen":seen,"x":1},{"name":"PC-02","seen":"Running"}]});
        let o = order(&list("Running")).unwrap().unwrap();
        assert_eq!(o.challenge.as_deref(), Some("2"));
        assert_eq!(o.request, json!({"action":"SeriesRestart","service":"Spooler","typed":"2","targets":[{"name":HOST,"seen":"Running"},{"name":"PC-02","seen":"Running"}]}));
        assert!(o.question.contains("sur 2 postes") && o.question.contains("PC-01.site.wxdemo.local, PC-02"));
        assert!(o.question.ends_with("En marche, à redémarrer : PC-01.site.wxdemo.local, PC-02."), "{}", o.question);
        // Un service arrêté se démarre : la question ne le mélange pas avec ceux qui s’arrêteront.
        let o = order(&list("Stopped")).unwrap().unwrap();
        assert!(o.question.ends_with("En marche, à redémarrer : PC-02. Arrêté, à démarrer : PC-01.site.wxdemo.local."), "{}", o.question);
        // Un service non lu ou en transition ne part pas dans une série.
        for seen in ["", "Stop Pending", "Paused", "running"] {
            assert!(order(&list(seen)).unwrap_err().contains("Rien n’a été envoyé"), "{seen}");
        }
        let mut v = list("Running");
        v["service"] = json!("LanmanServer");
        assert!(order(&v).unwrap_err().contains("hors de la liste"));
        v["service"] = json!("waptservice");
        assert!(order(&v).unwrap().unwrap().question.contains("service WAPT"));
    }
    /// Toutes les demandes de la carte, dont l’annulation, seule à rester permise.
    fn every() -> impl Iterator<Item = &'static str> {
        let more = ["Services", "ChangeService", "PrintJobs", "DropPrintJob", "Policies", "RefreshPolicies", "Crashes", "LastStart"];
        DIRECT.into_iter().chain(series::ACTIONS).chain(more)
    }
    #[test]
    fn chaque_geste_a_son_interrupteur() {
        for action in every() {
            let free = action == "CancelRestart";
            assert_eq!(features(&json!({"action":action})).is_empty(), free, "{action}");
        }
        assert_eq!(features(&json!({"action":"SeriesRestart","service":"waptservice"})), ["series", "restartService"]);
    }
    /// Ce que la page sait couper, Rust le refuse aussi : chaque réglage retrouve ici ses demandes.
    #[test]
    fn la_page_et_rust_coupent_les_memes_gestes() {
        let mut seen = std::collections::BTreeSet::new();
        for line in include_str!("../../interface/features.js").lines().filter(|l| l.contains("'Poste Windows'") || l.contains("'Agent WAPT'")) {
            let row: Vec<_> = line.trim().trim_start_matches("['").trim_end_matches("'],").split("','").collect();
            for action in row.get(4).copied().unwrap_or("").split(' ') {
                let keys = features(&json!({"action":action}));
                assert!(keys.is_empty() || keys.contains(&row[1]), "{action} {}", row[1]);
                seen.insert(action);
            }
        }
        for action in every() {
            assert_eq!(seen.contains(action), action != "CancelRestart", "{action}");
        }
    }
}
