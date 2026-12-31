//! Relevé périmé, vu du contrôleur. Toutes les écritures connues du programme sont
//! essayées : celles qui partent du relevé attendent une relecture, les autres non.
use super::*;
use crate::{
    admin::{Session, PERIME},
    garde::tests as liste,
    http::cause::Cause,
};

/// Fenêtre dont la session a expiré, ou dont la relecture a échoué.
fn fenetre(suspendue: bool) -> Controller<'static> {
    let serveur = "https://alpha.exemple.invalid";
    crate::profile::save(serveur, "").unwrap();
    let mut host = Controller::new(Path::new("."), Launch::default());
    host.started = true;
    host.session = Session::opened(serveur, "pilote");
    if suspendue {
        host.session.suspendre(Cause::of("session"), "Session WAPT expirée.");
    } else {
        let muet = crate::http::essai::client(|_, _| crate::http::essai::Reponse::ok(json!([])));
        host.session = Session::opened(serveur, "pilote").relier(muet);
        host.session.vieillir(Cause::of("timeout"), "Le serveur n’a pas répondu.", 1);
    }
    assert!(host.session.perime() && host.session.suspendue() == suspendue);
    host
}
fn isole(essai: &str) -> bool {
    let nom = format!("controller::perime::{essai}");
    crate::master::dossier_portable(&nom, r#"{"format":"WAPTEXT-Master-2"}"#).is_some()
}
fn dire(host: &mut Controller, v: Value) -> Value {
    let (gui, _suivi) = std::sync::mpsc::channel();
    let texte = crate::answer(v.to_string(), host, &gui, &AtomicU8::new(0)).unwrap();
    serde_json::from_str(&texte).unwrap()
}
fn studio(module: &str, op: &str) -> Value {
    json!({"action":"Studio","module":module,"form":{"op":op},"selected":[],"revision":3})
}

#[test]
fn aucune_ecriture_ne_part_d_un_releve_perime() {
    if !isole("aucune_ecriture_ne_part_d_un_releve_perime") {
        return;
    }
    // Rien de tout cela ne lit le relevé : l’annuaire relit chaque objet, le reste
    // concerne ce PC, le carnet de comptes ou un paquet choisi dans Windows.
    let autonome = |v: &Value| match string(&v["action"]) {
        "Studio" => ["Annuaire", "Pack", "Entreprise", "Lieux", "Operations"].contains(&string(&v["module"])),
        "Admin" => v["op"] == "SetupTLS",
        a => [
            "Share", "OpenCache", "OpenLogs", "CreateHours", "BuildWapt", "SignWapt", "UploadWapt",
            "ApplyMenu", "RestoreMenu", "SaveAccount", "DeleteAccount", "UseAccount",
        ]
        .contains(&a),
    };
    let familles = (effects::ACCOUNT.iter().map(|op| studio("Annuaire", op)))
        .chain(effects::HOST.iter().map(|a| json!({"action":a,"target":"PC-ESSAI"})))
        .chain(effects::SERVER.iter().map(|op| json!({"action":"Admin","op":op})));
    let ecritures = familles.chain(liste::refused_requests()).collect::<Vec<_>>();
    for (suspendue, suite) in [(true, "connect"), (false, "reload")] {
        let mut host = fenetre(suspendue);
        let mut refusees = 0;
        for v in &ecritures {
            if autonome(v) {
                assert!(host.guarded(string(&v["action"]), v).is_ok(), "{v}");
                continue;
            }
            let r = dire(&mut host, v.clone());
            assert_eq!((&r["ok"], &r["error"], &r["next"]), (&json!(false), &json!(PERIME), &json!(suite)), "{v}");
            assert_eq!(r["effect"] == "none", effects::writes(v), "{r}");
            assert!(host.pending.is_none());
            refusees += 1;
        }
        // Cinq gestes sur un poste et treize demandes au serveur, au moins une fois chacun.
        assert!(refusees >= 18, "{refusees}");
        assert!(host.session.perime());
    }
}

#[test]
fn les_preparations_attendent_et_les_lectures_passent() {
    if !isole("les_preparations_attendent_et_les_lectures_passent") {
        return;
    }
    let host = fenetre(true);
    let admis = |v: &Value| host.guarded(string(&v["action"]), v).is_ok();
    let mut preparations = vec![
        json!({"action":"Waves"}),
        json!({"action":"RepairHost","mode":"simulation","op":"detach"}),
        json!({"action":"Console","line":"waves.plan 5 50 sites"}),
        json!({"action":"Console","line":"hosts.count(); Waves.Plan(5,50,\"sites\")"}),
        json!({"action":"Admin","op":"WadsPrepare"}),
        json!({"action":"Admin","op":"CampaignPreview"}),
        json!({"action":"Admin","op":"CampaignRead"}),
        json!({"action":"Admin","op":"CampaignRestore"}),
        json!({"action":"Nouvelle"}),
        json!({"action":"Admin","op":"Nouvelle"}),
    ];
    for op in ["prepareHost", "addHost", "preview", "appendPreview", "plan", "series", "correct"] {
        preparations.push(studio("Interventions", op));
    }
    for v in &preparations {
        assert!(!admis(v), "{v}");
    }
    for v in liste::permitted_requests() {
        assert_eq!(admis(&v), !preparations.iter().any(|p| {
            ["action", "op", "module"].iter().all(|k| p[k] == v[k]) && p["form"]["op"] == v["form"]["op"]
        }), "{v}");
    }
    for line in ["hosts.count", "hosts.find status ERROR", "whoami", ""] {
        assert!(admis(&json!({"action":"Console","line":line})), "{line}");
    }
}

#[test]
fn une_question_ouverte_avant_la_coupure_n_envoie_rien() {
    if !isole("une_question_ouverte_avant_la_coupure_n_envoie_rien") {
        return;
    }
    for accord in [true, false] {
        let mut host = fenetre(true);
        host.session = Session::opened("https://alpha.exemple.invalid", "pilote");
        let r = dire(&mut host, json!({"action":"Restart","target":"PC-ESSAI"}));
        assert_eq!(r["action"], "Confirmation", "{r}");
        host.session.suspendre(Cause::of("session"), "Session WAPT expirée.");
        let r = dire(&mut host, json!({"action":"Decision","token":r["data"]["token"],"approved":accord}));
        assert_eq!((&r["ok"], &r["effect"]), (&json!(false), &json!("none")), "{r}");
        assert_eq!(r["error"] == PERIME, accord, "{r}");
        assert_eq!(r["decision"] == "cancelled", !accord, "{r}");
        assert!(host.pending.is_none());
    }
}
