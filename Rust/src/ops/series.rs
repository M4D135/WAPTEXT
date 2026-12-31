//! Le même geste sur dix postes au plus, un par un. Une relance s’arrête au premier échec :
//! les postes suivants ne sont pas touchés, et chacun garde sa propre réponse.
use super::*;

pub(super) const MAX: usize = 10;
pub(super) const ACTIONS: [&str; 3] = ["SeriesStates", "SeriesRestart", "SeriesSessions"];

/// Noms contrôlés un à un avant le premier accès. `seen` : état affiché dans l’aperçu.
fn targets(action: &str, v: &Value, check: impl Fn(&str) -> Res<String>) -> Res<Vec<(String, String)>> {
    let list = v["targets"].as_array().map_or(&[][..], Vec::as_slice);
    if !(1..=MAX).contains(&list.len()) {
        return Err(format!("Choisissez de 1 à {MAX} postes. Rien n’a été envoyé."));
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for item in list {
        let raw = item["name"].as_str().unwrap_or("");
        let name = check(raw).map_err(|e| format!("{} : {e}", safe(raw)))?;
        if out.iter().any(|(n, _)| short(n).eq_ignore_ascii_case(short(&name))) {
            return Err(format!("{name} figure deux fois. Rien n’a été envoyé."));
        }
        out.push((name, item["seen"].as_str().unwrap_or("").to_owned()));
    }
    // Le nombre est recopié par la personne : c’est lui qui prouve qu’elle a lu la liste.
    if action == "SeriesRestart" && v["typed"].as_str().map(str::trim) != Some(&out.len().to_string()) {
        return Err(format!("Recopiez le nombre de postes ({}). Rien n’a été envoyé.", out.len()));
    }
    Ok(out)
}
/// Question posée avant l’envoi. Elle nomme chaque poste, et le nombre se recopie.
pub(super) fn order(v: &Value) -> Res<orders::Order> {
    let local = local_names();
    let list = targets("", v, |name| Ok(checked_target("SeriesRestart", name, &local)?.0))?;
    let service = v["service"].as_str().unwrap_or("");
    let who = services::known(service).ok_or("Service hors de la liste. Rien n’a été envoyé.")?;
    if let Some((name, _)) = list.iter().find(|(_, seen)| !matches!(seen.as_str(), "Running" | "Stopped")) {
        return Err(format!("{name} : service ni en marche ni arrêté à la dernière lecture. Relisez les postes. Rien n’a été envoyé."));
    }
    let count = list.len();
    let mut question = format!("Relancer le service {} sur {count} poste{} ?", who.title(), s(count));
    // Chaque poste est nommé avec ce qui l’attend : un service arrêté n’a rien à interrompre.
    for (state, what) in [("Running", "En marche, à redémarrer"), ("Stopped", "Arrêté, à démarrer")] {
        let names: Vec<_> = list.iter().filter(|(_, seen)| seen == state).map(|(name, _)| name.as_str()).collect();
        if !names.is_empty() {
            question.push_str(&format!(" {what} : {}.", names.join(", ")));
        }
    }
    Ok(orders::Order {
        question,
        label: "Relancer un par un",
        challenge: Some(count.to_string()),
        request: json!({"action":"SeriesRestart","service":service,"typed":count.to_string(),
            "targets":list.iter().map(|(name, seen)| json!({"name":name,"seen":seen})).collect::<Vec<_>>()}),
    })
}
fn s(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}
fn walk(
    list: &[(String, String)],
    halt: bool,
    stop: Stop<'_>,
    progress: Progress<'_>,
    mut each: impl FnMut(&str, &str) -> Res<Value>,
) -> Value {
    let total = list.len();
    let (mut rows, mut broken) = (Vec::<Value>::new(), None);
    for (i, (name, seen)) in list.iter().enumerate() {
        if broken.is_none() && stop() {
            broken = Some("Série interrompue avant ce poste.");
        }
        let mut row = match broken {
            Some(why) => json!({"state":"skipped","text":why}),
            None => {
                let now = json!({"status":format!("{name} : demande en cours…"),"stats":format!("{} / {total}", i + 1),"canStop":true,"lines":[],"rows":&rows});
                progress(now);
                let (answer, own) = crate::effects::apart(|| each(name, seen));
                match answer {
                    Ok(mut v) => {
                        v["state"] = json!("done");
                        v
                    }
                    Err(e) => {
                        if halt || e == STOPPED {
                            broken = Some("Série arrêtée avant ce poste, qui n’a pas été touché.");
                        }
                        let mut row = json!({"state":"failed","text":e});
                        // Une relance dit ce qui est parti vers ce poste. Une lecture n’envoie rien.
                        if halt {
                            row["effect"] = json!(own.key());
                        }
                        row
                    }
                }
            }
        };
        row["name"] = json!(name);
        row["at"] = json!(OffsetDateTime::now_utc().unix_timestamp() * 1000);
        rows.push(row);
    }
    let count = |state: &str| rows.iter().filter(|r| r["state"] == state).count();
    let (done, failed, skipped) = (count("done"), count("failed"), count("skipped"));
    let mut message = format!("{done} poste{0} sur {total} traité{0}", s(done));
    if failed > 0 {
        message.push_str(&format!(", {failed} en échec"));
    }
    if skipped > 0 {
        message.push_str(&format!(", {skipped} non touché{}", s(skipped)));
    }
    json!({"rows":rows,"done":done,"failed":failed,"skipped":skipped,"message":format!("{message}.")})
}

pub(super) fn run(action: &str, v: &Value, cred: Cred<'_>, stop: Stop<'_>, progress: Progress<'_>) -> Res<Value> {
    let local = local_names();
    let list = targets(action, v, |name| Ok(checked_target(action, name, &local)?.0))?;
    if action == "SeriesSessions" {
        return Ok(walk(&list, false, stop, progress, |name, _| direct("Sessions", &Value::Null, name, false, stop)));
    }
    let who = services::known(v["service"].as_str().unwrap_or("")).ok_or("Service hors de la liste. Rien n’a été envoyé.")?;
    let restart = action == "SeriesRestart";
    let mut out = walk(&list, restart, stop, progress, |name, seen| {
        with_session(name, cred, stop, false, |c| {
            identity(c, name)?;
            check(stop)?;
            if restart { services::relaunch(c, who, seen) } else { services::state(c, who) }
        })
    });
    // Un poste en échec ou non touché : la série dit ce qu’elle a laissé, d’après les envois comptés.
    out["incomplete"] = json!(restart && (out["failed"] != 0 || out["skipped"] != 0));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list(names: &[&str]) -> Value {
        json!({"targets":names.iter().map(|n| json!({"name":n,"seen":"Running"})).collect::<Vec<_>>(),"typed":names.len().to_string()})
    }
    fn ask(action: &str, v: &Value) -> Res<Vec<(String, String)>> {
        targets(action, v, |n| Ok(checked_in(action, n, &["PC-T".into()], "example.net", false)?.0))
    }
    #[test]
    fn la_liste_entiere_est_controlee_avant_le_premier_poste() {
        let ten: Vec<_> = (0..10).map(|i| format!("PC-{i:02}.example.net")).collect();
        let ten: Vec<_> = ten.iter().map(String::as_str).collect();
        assert_eq!(ask("SeriesRestart", &list(&ten)).unwrap().len(), 10);
        let eleven = [&ten[..], &["PC-99.example.net"]].concat();
        for bad in [list(&[]), list(&eleven), json!({}), list(&["PC-01", "pc-01.example.net"]), list(&["PC-01.example.org"]), list(&["PC-T"]), list(&["10.0.0.5"]), list(&["PC-01", ""])] {
            assert!(ask("SeriesRestart", &bad).is_err(), "{bad}");
        }
        for typed in [json!("2"), json!(""), json!(null), json!(1)] {
            let mut v = list(&["PC-01"]);
            v["typed"] = typed;
            assert!(ask("SeriesRestart", &v).unwrap_err().contains("Recopiez le nombre"));
            // Une simple lecture ne demande rien à recopier.
            assert!(ask("SeriesStates", &v).is_ok());
        }
    }
    #[test]
    fn une_relance_s_arrete_au_premier_echec_et_nomme_les_postes_intacts() {
        let names: Vec<_> = ["A", "B", "C", "D"].map(|n| (n.to_owned(), "Running".to_owned())).into();
        let mut asked = vec![];
        let mut told = vec![];
        let out = walk(&names, true, &|| false, &mut |v| told.push(v["stats"].as_str().unwrap().to_owned()), |n, seen| {
            assert_eq!(seen, "Running");
            asked.push(n.to_owned());
            if n == "B" { Err("Accès refusé.".into()) } else { Ok(json!({"text":"Relancé"})) }
        });
        assert_eq!(asked, ["A", "B"]);
        assert_eq!(told, ["1 / 4", "2 / 4"]);
        let states: Vec<_> = out["rows"].as_array().unwrap().iter().map(|r| (r["name"].as_str().unwrap(), r["state"].as_str().unwrap())).collect();
        assert_eq!(states, [("A", "done"), ("B", "failed"), ("C", "skipped"), ("D", "skipped")]);
        assert_eq!(out["message"], "1 poste sur 4 traité, 1 en échec, 2 non touchés.");
        assert_eq!(out["rows"][1]["text"], "Accès refusé.");
    }
    #[test]
    fn le_poste_en_echec_dit_ce_qui_est_parti() {
        use crate::effects::{confirmed, left, sending, watch, Effect};
        let names: Vec<_> = ["A", "B"].map(|n| (n.to_owned(), "Running".to_owned())).into();
        let _run = watch();
        // Le premier poste est relancé. Le second refuse avant tout envoi : son propre état est « rien ».
        let out = walk(&names, true, &|| false, &mut |_| {}, |n, _| {
            if n == "B" {
                return Err("L’état a changé.".into());
            }
            sending();
            confirmed();
            Ok(json!({}))
        });
        assert_eq!((out["rows"][0]["effect"].clone(), out["rows"][1]["effect"].clone()), (Value::Null, json!("none")));
        // La série, elle, a bien agi sur un poste.
        assert_eq!(left(), Effect::Partial);
    }
    #[test]
    fn une_lecture_continue_apres_un_refus_et_s_interrompt_sur_demande() {
        let names: Vec<_> = ["A", "B", "C"].map(|n| (n.to_owned(), String::new())).into();
        let out = walk(&names, false, &|| false, &mut |_| {}, |n, _| if n == "A" { Err("Refus.".into()) } else { Ok(json!({})) });
        assert!(out["rows"][0].get("effect").is_none());
        assert_eq!((out["done"].clone(), out["failed"].clone(), out["skipped"].clone()), (json!(2), json!(1), json!(0)));
        let seen = std::cell::Cell::new(0);
        let out = walk(&names, false, &|| seen.get() >= 1, &mut |_| {}, |_, _| {
            seen.set(seen.get() + 1);
            Ok(json!({}))
        });
        assert_eq!((out["done"].clone(), out["skipped"].clone()), (json!(1), json!(2)));
        // Un arrêt pendant un poste ne laisse pas partir le suivant.
        let out = walk(&names, false, &|| false, &mut |_| {}, |_, _| Err(STOPPED.into()));
        assert_eq!((out["failed"].clone(), out["skipped"].clone()), (json!(1), json!(2)));
    }
    #[test]
    fn un_service_hors_liste_ne_part_pas() {
        let v = json!({"action":"SeriesRestart","service":"Tout","typed":"1","targets":[{"name":"PC-01.site.wxdemo.local","seen":"Running"}]});
        assert!(super::super::run(&v, None, &|| false, &mut |_| {}).unwrap_err().contains("hors de la liste"));
    }
}
