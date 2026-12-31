//! Cinq services Windows relancés un par un. Leur nom est écrit dans le code, jamais reçu de la page.
//! L’aperçu rend l’état lu, l’envoi le relit et refuse s’il a changé.
use super::*;

const STATES: &str = "SELECT Name,State,StartMode FROM Win32_Service WHERE Name='Spooler' OR Name='wuauserv' OR Name='BITS' OR Name='UsoSvc' OR Name='W32Time'";
/// Windows Update : celui qui pilote les autres d’abord.
const UPDATE: [Service; 3] = [Service::Orchestrator, Service::Update, Service::Transfer];

/// Un service et les deux seules demandes que la console sait lui envoyer.
#[derive(Clone, Copy)]
pub(super) struct Who {
    name: &'static str,
    title: &'static str,
    start: Method<'static>,
    stop: Method<'static>,
}
pub(super) const WAPT_NAME: &str = "waptservice";
pub(super) const WAPT: Who = Who {
    name: WAPT_NAME,
    title: "WAPT",
    start: Method::Start,
    stop: Method::Stop,
};
fn who(s: Service) -> Who {
    Who {
        name: s.name(),
        title: s.title(),
        start: Method::StartService(s),
        stop: Method::StopService(s),
    }
}

pub(super) fn find(c: &dyn Cim, who: Who) -> Res<Option<Row>> {
    let name = who.name;
    let query = format!("SELECT Name,State,StartMode FROM Win32_Service WHERE Name='{name}'");
    let mut list = c.query(&query, 2)?;
    if list.len() > 1 || list.first().is_some_and(|s| !s.is("Name", name)) {
        return Err(format!("Service {} non identifiable.", who.title));
    }
    Ok(list.pop())
}

pub(super) fn change(c: &dyn Cim, who: Who, start: bool) -> Res<()> {
    let (expected, verb) = if start {
        ("Running", "Démarrage")
    } else {
        ("Stopped", "Arrêt")
    };
    let code = c.invoke(if start { who.start } else { who.stop })?;
    if code != 0 && !(start && code == 10 || !start && code == 6) {
        // Seuls ces trois codes prouvent que le service n’a pas changé d’état.
        // https://learn.microsoft.com/windows/win32/cimwin32prov/startservice-method-in-class-win32-service
        let reason = match code {
            2 => "Accès refusé.".to_owned(),
            3 => format!("Des services dépendent encore de {}.", who.name),
            14 => "Service désactivé.".to_owned(),
            _ => {
                return Err(format!(
                    "{verb} non confirmé par Windows (code {code}). Vérifiez l’état et les journaux du service."
                ))
            }
        };
        crate::effects::refused();
        return Err(format!(
            "Demande refusée par Windows (code {code}). {reason}"
        ));
    }
    let watch = Instant::now();
    for _ in 0..24 {
        if watch.elapsed() >= Duration::from_secs(24) {
            break;
        }
        if find(c, who)?.is_some_and(|s| s.is("State", expected)) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1))
    }
    Err(format!(
        "{verb} du service {} non confirmé. Vérifiez le poste.",
        who.title
    ))
}

/// Ne jamais interrompre un redémarrage entre l’arrêt et la reprise.
pub(super) fn restart(c: &dyn Cim, who: Who) -> Res<()> {
    change(c, who, false)?;
    // L’arrêt est acquis : un échec ensuite laisse le service dans un autre état.
    crate::effects::confirmed();
    change(c, who, true).map_err(|e| format!("Service arrêté, redémarrage non confirmé. {e}"))
}

fn all(c: &dyn Cim) -> Res<Vec<(Service, Option<Row>)>> {
    let mut rows = c.query(STATES, 6)?;
    let mut out = Vec::new();
    for service in Service::ALL {
        let mut found = Vec::new();
        while let Some(i) = rows.iter().position(|r| r.is("Name", service.name())) {
            found.push(rows.swap_remove(i));
        }
        if found.len() > 1 {
            return Err(format!("Service {} non identifiable.", service.title()));
        }
        out.push((service, found.pop()));
    }
    if rows.is_empty() {
        Ok(out)
    } else {
        Err("Réponse WMI absente ou ambiguë.".into())
    }
}
/// Demandes possibles dans cet état, ou la raison pour laquelle il n’y en a aucune.
fn steps(row: Option<&Row>) -> (&'static [&'static str], &'static str) {
    let Some(row) = row else {
        return (&[], "Service introuvable sur ce poste.");
    };
    if row.is("StartMode", "Disabled") {
        return (&[], "Service désactivé. Son mode de démarrage est conservé.");
    }
    match row.raw("State") {
        "Running" => (&["restart", "stop"], ""),
        "Stopped" => (&["start"], ""),
        _ => (&[], "Service en transition ou suspendu. Relisez dans un instant."),
    }
}
fn label(state: &str) -> &'static str {
    match state {
        "Running" => "En cours",
        "Stopped" => "Arrêté",
        "Start Pending" | "Continue Pending" => "Démarrage en cours",
        "Stop Pending" | "Pause Pending" => "Arrêt en cours",
        "Paused" => "Suspendu",
        _ => "Inconnu",
    }
}
fn shown(list: &[(Service, Option<Row>)]) -> Value {
    list.iter()
        .map(|(service, row)| {
            let raw = |key| row.as_ref().map_or("", |r| r.raw(key));
            let (allowed, why) = steps(row.as_ref());
            json!({"name":service.name(),"title":service.title(),"state":raw("State"),
                "stateLabel":label(raw("State")),
                "modeLabel":match raw("StartMode") {
                    "Auto" => "Automatique",
                    // Un service manuel arrêté au repos est normal.
                    "Manual" => "À la demande",
                    "Disabled" => "Désactivé",
                    _ => "Inconnu",
                },
                "steps":allowed,"why":why})
        })
        .collect()
}

pub(super) fn read(c: &dyn Cim) -> Res<Value> {
    Ok(json!({"services":shown(&all(c)?)}))
}

/// Service de la liste fermée, celui de WAPT compris.
pub(super) fn known(name: &str) -> Option<Who> {
    if name == WAPT_NAME { Some(WAPT) } else { Service::parse(name).map(who) }
}
impl Who {
    pub(super) fn title(&self) -> &'static str {
        self.title
    }
}
/// État d’un seul service, avec la raison quand il ne peut pas être relancé.
pub(super) fn state(c: &dyn Cim, who: Who) -> Res<Value> {
    let row = find(c, who)?;
    let (allowed, why) = steps(row.as_ref());
    let raw = row.as_ref().map_or("", |r| r.raw("State"));
    Ok(json!({"service":who.name,"value":raw,"text":label(raw),"ready":!allowed.is_empty(),"why":why}))
}
/// Relance un service dont l’état n’a pas bougé depuis l’aperçu, puis le relit. Arrêté, il est
/// seulement démarré.
pub(super) fn relaunch(c: &dyn Cim, who: Who, seen: &str) -> Res<Value> {
    let row = find(c, who)?;
    if seen.is_empty() || row.as_ref().map_or("", |r| r.raw("State")) != seen {
        return Err("L’état a changé depuis l’aperçu. Rien n’a été envoyé à ce poste.".into());
    }
    let (allowed, why) = steps(row.as_ref());
    let text = if allowed.is_empty() {
        return Err(format!("{why} Rien n’a été envoyé à ce poste."));
    } else if allowed.contains(&"restart") {
        restart(c, who)?;
        "Redémarrage confirmé"
    } else {
        change(c, who, true)?;
        "Démarrage confirmé"
    };
    Ok(json!({"service":who.name,"value":"Running","text":text}))
}

/// Services visés par une demande de la liste fermée. Windows Update en relance trois.
fn chosen(name: &str, step: &str) -> Res<Vec<Service>> {
    let list: Vec<Service> = if name == "WindowsUpdate" && step == "restart" {
        UPDATE.into()
    } else {
        Service::parse(name).into_iter().collect()
    };
    if list.is_empty() || !matches!(step, "start" | "stop" | "restart") {
        return Err("Service ou demande hors de la liste. Rien n’a été envoyé.".into());
    }
    Ok(list)
}
/// Question posée avant l’envoi. Elle reprend l’état lu, que l’envoi relira.
pub(super) fn order(v: &Value, name: &str, request: &mut Value) -> Res<(String, &'static str)> {
    let field = |key: &str| v[key].as_str().unwrap_or("");
    let (service, step) = (field("service"), field("step"));
    let list = chosen(service, step)?;
    let mut states = Vec::new();
    for s in &list {
        let state = v["seen"][s.name()].as_str().unwrap_or("");
        if label(state) == "Inconnu" {
            return Err("État du service non lu. Relisez les services de ce poste. Rien n’a été envoyé.".into());
        }
        request["seen"][s.name()] = json!(state);
        states.push((s.title(), label(state).to_lowercase()));
    }
    request["service"] = json!(service);
    request["step"] = json!(step);
    let [one] = &list[..] else {
        let read: Vec<_> = states.iter().map(|(title, state)| format!("{title} {state}")).collect();
        return Ok((
            format!("Relancer les trois services de Windows Update sur {name} ? État lu : {}.", read.join(", ")),
            "Relancer les trois services",
        ));
    };
    let (verb, label) = match step {
        "start" => ("Démarrer", "Démarrer le service"),
        "stop" => ("Arrêter", "Arrêter le service"),
        _ => ("Redémarrer", "Redémarrer le service"),
    };
    Ok((format!("{verb} le service {} ({}) sur {name} ? État lu : {}.", one.title(), one.name(), states[0].1), label))
}

/// `seen` : état affiché dans l’aperçu, par nom de service.
pub(super) fn act(c: &dyn Cim, v: &Value, stop: Stop<'_>) -> Res<Value> {
    let (name, step) = (
        v["service"].as_str().unwrap_or(""),
        v["step"].as_str().unwrap_or(""),
    );
    let update = name == "WindowsUpdate";
    let targets = chosen(name, step)?;
    let list = all(c)?;
    let row = |s: Service| list.iter().find(|(x, _)| *x == s).and_then(|(_, r)| r.as_ref());
    for &service in &targets {
        let (title, now) = (service.title(), row(service));
        if v["seen"][service.name()].as_str() != Some(now.map_or("", |r| r.raw("State"))) {
            return Err(format!(
                "{title} : l’état a changé depuis l’aperçu. Relisez le poste. Rien n’a été envoyé."
            ));
        }
        let (allowed, why) = steps(now);
        // Dans la série Windows Update, un service arrêté au repos le reste.
        let resting = update && now.is_some_and(|r| r.is("State", "Stopped")) && why.is_empty();
        if !resting && !allowed.contains(&step) {
            return Err(format!(
                "{title} : {} Rien n’a été envoyé.",
                if why.is_empty() {
                    "cette demande ne correspond pas à son état."
                } else {
                    why
                }
            ));
        }
    }
    check(stop)?;
    let mut done = Vec::new();
    for (i, &service) in targets.iter().enumerate() {
        let title = service.title();
        if update && row(service).is_some_and(|r| r.is("State", "Stopped")) {
            done.push(format!("{title} : arrêté au repos, laissé tel quel."));
            continue;
        }
        match step {
            "restart" => restart(c, who(service)),
            "start" => change(c, who(service), true),
            _ => change(c, who(service), false),
        }
        .map_err(|e| {
            let rest = match targets.len() - i - 1 {
                0 => String::new(),
                1 => " Le service suivant n’a pas été touché.".into(),
                n => format!(" Les {n} services suivants n’ont pas été touchés."),
            };
            format!("{title} : {e}{rest}")
        })?;
        done.push(format!(
            "{title} : {} confirmé.",
            match step {
                "restart" => "redémarrage",
                "start" => "démarrage",
                _ => "arrêt",
            }
        ));
    }
    let mut out = json!({"message":done.join(" ")});
    // La demande a abouti. Une relecture refusée ensuite ne la transforme pas en échec.
    match all(c) {
        Ok(list) => out["services"] = shown(&list),
        Err(e) => out["warning"] = json!(format!("Relecture impossible. {e}")),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Poste d’essai : une demande change l’état, sauf pour les services « bloqués ».
    struct Fake {
        rows: RefCell<Vec<(&'static str, &'static str, &'static str)>>,
        sent: RefCell<Vec<String>>,
        code: u32,
    }
    impl Fake {
        fn new(rows: &[(&'static str, &'static str, &'static str)]) -> Self {
            Self {
                rows: RefCell::new(rows.into()),
                sent: RefCell::default(),
                code: 0,
            }
        }
        fn usual() -> Self {
            Self::new(&[
                ("Spooler", "Running", "Auto"),
                ("wuauserv", "Stopped", "Manual"),
                ("BITS", "Running", "Manual"),
                ("UsoSvc", "Running", "Auto"),
                ("W32Time", "Stopped", "Disabled"),
            ])
        }
        fn sent(&self) -> String {
            self.sent.borrow().join(" ")
        }
    }
    impl Cim for Fake {
        fn query(&self, q: &str, _: usize) -> Res<Vec<Row>> {
            let list = self.rows.borrow();
            let wanted = |n: &str| q.contains(&format!("Name='{n}'"));
            Ok(list
                .iter()
                .filter(|(n, ..)| wanted(n))
                .map(|(n, s, m)| row(&[("Name", n), ("State", s), ("StartMode", m)]))
                .collect())
        }
        fn invoke(&self, m: Method<'_>) -> Res<u32> {
            let (service, state, verb) = match m {
                Method::StartService(s) => (s, "Running", "+"),
                Method::StopService(s) => (s, "Stopped", "-"),
                _ => panic!("demande imprévue"),
            };
            self.sent.borrow_mut().push(format!("{verb}{}", service.name()));
            if self.code == 0 {
                let mut list = self.rows.borrow_mut();
                list.iter_mut().find(|r| r.0 == service.name()).unwrap().1 = state;
            }
            Ok(self.code)
        }
    }
    fn seen(c: &Fake) -> Value {
        c.rows.borrow().iter().map(|(n, s, _)| (n.to_string(), json!(s))).collect()
    }
    fn ask(c: &Fake, service: &str, step: &str) -> Res<Value> {
        act(c, &json!({"service":service,"step":step,"seen":seen(c)}), &|| false)
    }

    #[test]
    fn la_lecture_dit_ce_qui_est_possible_et_pourquoi() {
        let mut c = Fake::usual();
        let list = read(&c).unwrap()["services"].take();
        let line = |i: usize| (list[i]["name"].clone(), list[i]["steps"].clone(), list[i]["why"] == "");
        assert_eq!(line(0), (json!("Spooler"), json!(["restart", "stop"]), true));
        assert_eq!(line(1), (json!("wuauserv"), json!(["start"]), true));
        assert_eq!(line(4), (json!("W32Time"), json!([]), false));
        assert_eq!(list[1]["modeLabel"], "À la demande");
        c = Fake::new(&[("Spooler", "Stop Pending", "Auto")]);
        let list = read(&c).unwrap()["services"].take();
        assert_eq!((&list[0]["stateLabel"], &list[0]["steps"]), (&json!("Arrêt en cours"), &json!([])));
        assert_eq!((&list[1]["stateLabel"], &list[1]["steps"]), (&json!("Inconnu"), &json!([])));
        assert!(list[1]["why"].as_str().unwrap().contains("introuvable"));
        c = Fake::new(&[("BITS", "Running", "Auto"), ("BITS", "Stopped", "Auto")]);
        assert!(read(&c).unwrap_err().contains("non identifiable"));
    }
    #[test]
    fn une_demande_suit_l_etat_relu_et_se_verifie() {
        let c = Fake::usual();
        let out = ask(&c, "Spooler", "restart").unwrap();
        assert_eq!(c.sent(), "-Spooler +Spooler");
        assert_eq!(out["message"], "Impression : redémarrage confirmé.");
        assert_eq!(out["services"][0]["state"], "Running");
        ask(&c, "Spooler", "stop").unwrap();
        ask(&c, "Spooler", "start").unwrap();
        assert_eq!(c.sent(), "-Spooler +Spooler -Spooler +Spooler");
    }
    #[test]
    fn une_relance_en_serie_relit_l_etat_de_l_apercu() {
        let c = Fake::usual();
        let ask = |name: &str, seen: &str| relaunch(&c, known(name).unwrap(), seen);
        let seen = state(&c, known("Spooler").unwrap()).unwrap();
        assert_eq!((seen["value"].clone(), seen["text"].clone(), seen["ready"].clone(), seen["why"].clone()), (json!("Running"), json!("En cours"), json!(true), json!("")));
        for (name, wrong) in [("Spooler", "Stopped"), ("Spooler", ""), ("wuauserv", "Running"), ("W32Time", "Stopped")] {
            assert!(ask(name, wrong).unwrap_err().contains("Rien n’a été envoyé"), "{name} {wrong}");
        }
        assert_eq!(c.sent(), "");
        assert_eq!(ask("Spooler", "Running").unwrap()["text"], "Redémarrage confirmé");
        assert_eq!(c.sent(), "-Spooler +Spooler");
        // La salle dont le spouleur est tombé : un service arrêté se démarre, sans demande d’arrêt.
        let stopped = state(&c, known("wuauserv").unwrap()).unwrap();
        assert_eq!((&stopped["text"], &stopped["ready"], &stopped["why"]), (&json!("Arrêté"), &json!(true), &json!("")));
        let out = ask("wuauserv", "Stopped").unwrap();
        assert_eq!((&out["value"], &out["text"]), (&json!("Running"), &json!("Démarrage confirmé")));
        assert_eq!(c.sent(), "-Spooler +Spooler +wuauserv");
        let disabled = state(&c, known("W32Time").unwrap()).unwrap();
        assert!(disabled["ready"] == false && disabled["why"].as_str().unwrap().contains("désactivé"));
        assert!(state(&c, known("waptservice").unwrap()).unwrap()["why"].as_str().unwrap().contains("introuvable"));
        assert!(known("spooler").is_none() && known("").is_none());
    }
    #[test]
    fn rien_ne_part_quand_la_demande_ne_convient_pas() {
        let c = Fake::usual();
        for (service, step) in [
            ("Spooler", "start"), ("wuauserv", "stop"), ("wuauserv", "restart"), ("W32Time", "start"), ("waptservice", "restart"),
            ("spooler", "restart"), ("Spooler' OR Name='x", "restart"), ("Spooler", "delete"), ("WindowsUpdate", "stop"), ("", ""),
        ] {
            assert!(ask(&c, service, step).unwrap_err().contains("Rien n’a été envoyé"), "{service} {step}");
        }
        for seen in [json!({"Spooler":"Stopped"}), json!({}), json!(null)] {
            let v = json!({"service":"Spooler","step":"restart","seen":seen});
            assert!(act(&c, &v, &|| false).unwrap_err().contains("changé depuis l’aperçu"));
        }
        let v = json!({"service":"Spooler","step":"restart","seen":{"Spooler":"Running"}});
        assert_eq!(act(&c, &v, &|| true).unwrap_err(), STOPPED);
        assert_eq!(c.sent(), "");
    }
    #[test]
    fn windows_update_se_relance_en_serie_sans_reveiller_un_service_au_repos() {
        let c = Fake::usual();
        let out = ask(&c, "WindowsUpdate", "restart").unwrap();
        assert_eq!(c.sent(), "-UsoSvc +UsoSvc -BITS +BITS");
        assert!(out["message"].as_str().unwrap().contains("Windows Update : arrêté au repos"));
        // Un seul service désactivé bloque la série avant le premier envoi.
        let c = Fake::new(&[("UsoSvc", "Running", "Auto"), ("wuauserv", "Stopped", "Disabled"), ("BITS", "Running", "Auto")]);
        assert!(ask(&c, "WindowsUpdate", "restart").unwrap_err().contains("Windows Update : Service désactivé"));
        assert_eq!(c.sent(), "");
    }
    #[test]
    fn un_refus_arrete_la_serie_au_premier_echec() {
        let mut c = Fake::usual();
        c.code = 2;
        let e = ask(&c, "WindowsUpdate", "restart").unwrap_err();
        assert!(e.contains("Accès refusé") && e.ends_with("Les 2 services suivants n’ont pas été touchés."), "{e}");
        assert_eq!(c.sent(), "-UsoSvc");
        c.rows = RefCell::new(vec![("Spooler", "Running", "Auto"), ("UsoSvc", "Stopped", "Manual"), ("wuauserv", "Running", "Manual"), ("BITS", "Running", "Manual")]);
        let e = ask(&c, "WindowsUpdate", "restart").unwrap_err();
        assert!(e.ends_with("Le service suivant n’a pas été touché."), "{e}");
        let e = ask(&c, "BITS", "restart").unwrap_err();
        assert!(!e.contains("suivant"), "{e}");
        c.code = 3;
        assert!(ask(&c, "Spooler", "stop").unwrap_err().contains("dépendent encore de Spooler"));
    }
}
