use super::*;
use std::path::{Path, PathBuf};

const CONTROLLER: &str = include_str!("../controller.rs");

/// Une demande plausible par écriture, avec ses variantes de texte.
fn requests() -> Vec<Value> {
    let edit = |op: &str, kind: &str, value: &str, clear: bool| {
        json!({"action":"DirectoryEdit","operation":op,"field":"","value":value,"clear":clear,
            "object":{"kind":kind,"name":"Exemple","account":"exemple"}})
    };
    let mut all = vec![
        edit("userMove", "user", "", false),
        edit("userMove", "user", "Exemple 2", false),
        edit("groupMove", "group", "", false),
        edit("accountHarden", "user", "required", false),
        edit("accountHarden", "user", "sensitive,required,preauth", false),
        edit("accountEnforceExpiry", "user", "", false),
        edit("accountDisable", "user", "", false),
        edit("accountExpiry", "user", "2030-06-30", false),
        edit("accountExpiry", "user", "", true),
        edit("accountForceChange", "user", "", false),
        edit("ouCreate", "ou", "", false),
        edit("ouDelete", "ou", "", false),
        edit("leafDelete", "ou", "", false),
        edit("leafDelete", "user", "", false),
        edit("leafDelete", "computer", "", false),
        edit("recycleRestore", "ou", "", false),
        edit("recycleRestore", "user", "", false),
        edit("recycleRestore", "group", "", false),
    ];
    for clear in [false, true] {
        for key in ["title", "extensionAttribute15"] {
            let mut request = edit("directoryEdit", "user", "Valeur", clear);
            request["field"] = json!(key);
            all.push(request);
        }
    }
    for (action, ops) in [
        ("DirectoryRecover", ["accountEnable", "accountUnlock"]),
        ("DirectoryMembership", ["groupAdd", "groupRemove"]),
        ("DirectoryGroup", ["groupCreate", "groupDelete"]),
        ("DirectoryArrival", ["accountCreate", "accountCreate"]),
        ("DirectoryPassword", ["passwordChange", "passwordReset"]),
    ] {
        for op in ops {
            all.push(json!({"action":action,"operation":op,"object":{"kind":"user"}}));
        }
    }
    all
}
fn hosts() -> Vec<(Value, bool)> {
    let mut all = vec![];
    for action in HOST {
        for option in [false, true] {
            let request =
                json!({"action":action,"target":"PC-1","follow":option,"repair":option,"force":option,"step":"restart"});
            all.push((request, option));
        }
    }
    for (service, step) in [("WindowsUpdate", "restart"), ("Spooler", "stop"), ("BITS", "start")] {
        all.push((json!({"action":"ChangeService","target":"PC-1","service":service,"step":step}), false));
    }
    all
}
const GESTURES: [&str; 4] = ["wake", "wuaScan", "removeHost", "cancelTask"];
const DEPLOY: [&str; 6] = [
    "install",
    "remove",
    "auditPackage",
    "audit",
    "update",
    "upgrade",
];
fn deployments() -> Vec<(Value, bool)> {
    let mut all = vec![];
    for op in DEPLOY {
        for count in [1, 2, 2844] {
            for campaign in [false, true] {
                all.push((
                    json!({"op":op,"package":"outil-demo","count":count}),
                    campaign,
                ));
            }
        }
    }
    all
}
fn every() -> Vec<(String, Notice)> {
    let mut all: Vec<_> = requests()
        .iter()
        .map(|r| (string(&r["operation"]).to_owned(), account(r).unwrap()))
        .collect();
    all.extend(
        hosts()
            .iter()
            .map(|(r, movement)| (string(&r["action"]).into(), host(r, *movement).unwrap())),
    );
    all.extend(
        deployments()
            .iter()
            .map(|(p, step)| (string(&p["op"]).into(), deployment(p, *step).unwrap())),
    );
    all.push(("PermissionsApply".into(), rights()));
    all.extend(GESTURES.map(|op| (op.into(), gesture(op).unwrap())));
    for count in [1, 3, 2844] {
        for (missing, config) in [(0, None), (0, Some("Socle 11")), (1, Some("Socle 11")), (count, Some("Socle 11"))] {
            all.push(("ImagingConfirm".into(), imaging(count, missing, config)));
        }
    }
    all
}

#[test]
fn chaque_ecriture_a_ses_deux_listes() {
    let all = every();
    // Un envoi de paquet a un texte par action, au lieu d’un seul.
    let others = SERVER.iter().filter(|op| **op != "DeployConfirm");
    for op in ACCOUNT.iter().chain(&HOST).chain(&DEPLOY).chain(others) {
        assert!(all.iter().any(|(seen, _)| seen == op), "{op} sans essai");
    }
    for (op, text) in &all {
        for list in [&text.effects, &text.untouched] {
            assert!((1..=4).contains(&list.len()), "{op} · {list:?}");
            for line in list {
                let plain = !line.contains(['\'', '—', '_', '<', '"']) && !line.contains("  ");
                assert!(plain && line.ends_with('.'), "{op} · {line}");
                assert!(line.chars().count() <= 90, "{op} · {line}");
                assert!(line.starts_with(char::is_uppercase), "{op} · {line}");
            }
        }
        // Une même phrase ne peut pas être annoncée et exclue.
        assert!(
            text.effects.iter().all(|line| !text.untouched.contains(line)),
            "{op}"
        );
    }
}

#[test]
fn une_serie_dit_ce_qui_s_arrete_et_ce_qui_demarre() {
    let said = |seen: &[&str]| {
        let targets: Vec<_> = seen.iter().map(|s| json!({"name":"PC-1","seen":s})).collect();
        let lines = host(&json!({"action":"SeriesRestart","service":"Spooler","targets":targets}), false).unwrap().effects.join(" ");
        (lines.contains("seulement démarré"), lines.contains("peut s’interrompre"))
    };
    assert_eq!(said(&["Running", "Running"]), (false, true));
    assert_eq!(said(&["Stopped"]), (true, false));
    assert_eq!(said(&["Running", "Stopped"]), (true, true));
}

#[test]
fn une_ecriture_sans_texte_interdit_la_confirmation() {
    for request in [
        json!({"operation":"accountErase","object":{"kind":"user"}}),
        json!({"operation":"","object":{"kind":"user"}}),
        json!({"operation":"leafDelete","object":{"kind":"group"}}),
        json!({"operation":"directoryEdit","field":"unicodePwd","object":{"kind":"user"}}),
        json!({"operation":"accountHarden","value":"autre","object":{"kind":"user"}}),
        json!({"operation":"accountExpiry","value":"demain","clear":false,"object":{"kind":"user"}}),
    ] {
        assert!(account(&request).is_err(), "{request}");
    }
    assert!(host(&json!({"action":"Shutdown"}), false).is_err());
    assert!(gesture("trigger_upgrade").is_err() && gesture("").is_err());
    for plan in [
        json!({"op":"run","package":"","count":1}),
        json!({"op":"audit","package":"","count":0}),
        json!({"op":"audit","package":""}),
    ] {
        assert!(deployment(&plan, false).is_err(), "{plan}");
    }
}

#[test]
fn les_textes_suivent_les_choix_de_la_demande() {
    let lines = |op: &str, change: &dyn Fn(&mut Value)| {
        let mut request = requests()
            .into_iter()
            .find(|r| r["operation"] == op)
            .unwrap();
        change(&mut request);
        account(&request).unwrap()
    };
    let has = |list: &[String], part: &str| list.iter().any(|line| line.contains(part));
    let kept = lines("userMove", &|r| r["value"] = json!(""));
    assert!(!has(&kept.effects, "nom") && has(&kept.untouched, "Le nom n’est pas modifié"));
    let renamed = lines("userMove", &|r| r["value"] = json!("Autre"));
    assert!(has(&renamed.effects, "nom commun") && !has(&renamed.untouched, "Le nom n’est"));
    // Les libellés du catalogue, dans son ordre, et rien d’autre.
    let options = lines("accountHarden", &|r| r["value"] = json!("sensitive,required"));
    assert_eq!(
        options.effects,
        [
            "Interdire la délégation du compte.",
            "Exiger un mot de passe."
        ]
    );
    let date = lines("accountExpiry", &|r| {
        r["value"] = json!("2030-06-30");
        r["clear"] = json!(false);
    });
    assert!(has(&date.effects, "le 30/06/2030 (UTC)"));
    let field = lines("directoryEdit", &|r| r["field"] = json!("title"));
    assert!(has(&field.effects, "« Fonction »"));

    let machine = |action: &str, option: bool| {
        host(
            &json!({"action":action,"follow":option,"repair":option}),
            option,
        )
        .unwrap()
    };
    // Sans suivi, le retour du poste n’est pas annoncé.
    assert!(has(&machine("Restart", true).effects, "est suivi"));
    assert!(!has(&machine("Restart", false).effects, "suivi"));
    assert!(has(&machine("Restart", false).untouched, "n’est pas vérifié"));
    assert!(has(&machine("Rename", true).effects, "passe dans l’unité"));
    assert!(has(&machine("Rename", false).untouched, "ne change pas d’unité"));

    let plan = |count: u64, step| {
        deployment(
            &json!({"op":"install","package":"outil-demo","count":count}),
            step,
        )
        .unwrap()
    };
    assert_eq!(
        plan(2844, false).effects[0],
        "Le client WAPT demande l’installation du paquet outil-demo à 2\u{202f}844 postes."
    );
    assert!(plan(1, false).effects[0].ends_with("à 1 poste."));
    assert!(has(&plan(3, true).untouched, "L’étape suivante"));
    assert!(!has(&plan(3, false).untouched, "L’étape suivante"));

    let wads = |missing, config| imaging(3, missing, config);
    assert!(has(&wads(1, Some("Socle")).effects, "WAPTEXT crée la fiche WADS manquante."));
    assert!(has(&wads(2, Some("Socle")).effects, "WAPTEXT crée les 2 fiches WADS manquantes."));
    assert!(!has(&wads(0, Some("Socle")).effects, "manquante"));
    // Le risque pour les disques n’accompagne qu’une réinstallation demandée.
    assert!(has(&wads(0, Some("Socle")).effects, "effacer les disques"));
    assert!(!has(&wads(0, None).effects, "effacer") && has(&wads(0, None).untouched, "déjà démarrée"));
}

/// Mots entre guillemets d’un extrait de source.
fn words(text: &str) -> Vec<&str> {
    text.split('"').skip(1).step_by(2).collect()
}
#[test]
fn le_controleur_confirme_exactement_les_ecritures_decrites() {
    let list = |start: &str, end: &str| {
        let mut parts = CONTROLLER.split(start);
        let tail = parts.nth(1).expect("liste du contrôleur");
        assert!(parts.next().is_none(), "liste en double");
        let mut found = words(tail.split(end).next().unwrap());
        found.sort_unstable();
        found
    };
    let sorted = |list: &[&'static str]| {
        let mut list = list.to_vec();
        list.sort_unstable();
        list
    };
    assert_eq!(sorted(crate::voies::CONFIRMATIONS), sorted(&ACCOUNT));
    assert_eq!(CONTROLLER.matches("voies::CONFIRMATIONS.contains(").count(), 1);
    let mut host = HOST.to_vec();
    host.sort_unstable();
    let written = list(
        "        if !matches!(\n            action.as_str(),",
        "\n        ) {\n            return Ok(None);",
    );
    assert_eq!(written, host);
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        // Le banc fournit l’annuaire fictif, pas les écritures du programme.
        if path.is_dir() {
            if !path.ends_with("banc") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}
#[test]
fn chaque_envoi_est_compte_juste_avant_de_partir() {
    const PRIMITIVES: [(&str, usize); 15] = [
        ("ldap_add_sW(", 1),
        ("ldap_modify_sW(", 3),
        ("ldap_delete_sW(", 3),
        ("ldap_rename_ext_sW(", 2),
        ("NetRenameMachineInDomain(", 1),
        (".ExecMethod(", 1),
        ("WTSSendMessageW(Some(", 1),
        ("WTSLogoffSession(Some(", 1),
        ("InitiateSystemShutdownExW(&", 1),
        ("AbortSystemShutdownW(&", 1),
        ("run(&self.args(config, target, true))", 1),
        ("api(ENDPOINT, Some(", 1),
        ("api(SAVE, Some(", 1),
        ("let erased = fs::remove_file(", 1),
        ("client.raw(order.gesture.path(), Some(", 2),
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![];
    sources(&root, &mut files);
    let mut seen = [0; PRIMITIVES.len()];
    for path in files.iter().filter(|p| !p.ends_with("effects/tests.rs")) {
        let text = std::fs::read_to_string(path).unwrap();
        let lines: Vec<_> = text.lines().map(str::trim).collect();
        for (n, line) in lines.iter().enumerate() {
            let Some(i) = PRIMITIVES.iter().position(|(name, _)| line.contains(name)) else {
                continue;
            };
            if line.starts_with("//") {
                continue;
            }
            seen[i] += 1;
            assert!(
                lines[n.saturating_sub(3)..n].contains(&"crate::effects::sending();"),
                "{} ligne {} · envoi non compté",
                path.display(),
                n + 1
            );
        }
    }
    let expected = PRIMITIVES.map(|(_, count)| count);
    assert_eq!(seen, expected, "envoi ajouté ou déplacé");
}

#[test]
fn l_etat_suit_les_envois_et_garde_le_doute() {
    // Hors suivi, aucune absence d’envoi n’est affirmée.
    assert_eq!(left(), Effect::Uncertain);
    sending();
    assert_eq!(left(), Effect::Uncertain);
    {
        let _run = watch();
        assert_eq!(left(), Effect::None);
        sending();
        assert_eq!(left(), Effect::Uncertain);
        // Un second suivi ne remet jamais les comptes à zéro.
        {
            let _inner = watch();
            assert_eq!(left(), Effect::Uncertain);
        }
        assert_eq!(left(), Effect::Uncertain);
        refused();
        assert_eq!(left(), Effect::Refused);
        sending();
        confirmed();
        assert_eq!(left(), Effect::Partial);
        // La suite refusée laisse la première partie en place.
        sending();
        refused();
        assert_eq!(left(), Effect::Partial);
    }
    assert_eq!(left(), Effect::Uncertain);
    let _run = watch();
    assert_eq!(left(), Effect::None);
}

#[test]
fn le_resultat_ne_promet_que_ce_qui_est_etabli() {
    let read = |sent: bool, result: Result<Value>| {
        let _run = watch();
        if sent {
            sending();
        }
        outcome(&result)
    };
    let failed = || Err("Motif fictif.".to_owned());
    assert_eq!(read(false, failed()), Some(Effect::None));
    assert_eq!(read(true, failed()), Some(Effect::Uncertain));
    let refusal = || Ok(json!({"verified":false,"failed":true}));
    assert_eq!(read(false, refusal()), Some(Effect::None));
    assert_eq!(read(true, refusal()), Some(Effect::Refused));
    for sent in [false, true] {
        for doubt in [
            json!({"verified":false,"failed":false}),
            json!({"verified":false}),
            json!({"Confirmed":false,"Partial":true}),
        ] {
            assert_eq!(read(sent, Ok(doubt)), Some(Effect::Uncertain));
        }
        let half = json!({"Confirmed":true,"Partial":true});
        assert_eq!(read(sent, Ok(half)), Some(Effect::Partial));
        for done in [
            json!({"verified":true,"failed":false,"cancelled":false}),
            json!({"Confirmed":true,"Partial":false}),
            json!({"message":"Fait."}),
        ] {
            assert_eq!(read(sent, Ok(done)), None);
        }
    }
    assert_eq!(read(false, Ok(json!({"cancelled":true}))), Some(Effect::None));
}

#[test]
fn la_duree_annoncee_s_arrondit_vers_le_bas() {
    // La page se ferme avant le contrôleur. Une seconde entamée ne compte pas.
    let shown = |left| {
        let mut prompt = json!({"token":"fictif"});
        notice(["Effet."], ["Limite."]).join(&mut prompt, left);
        prompt
    };
    assert_eq!(
        shown(Duration::from_millis(119_999)),
        json!({"token":"fictif","effects":["Effet."],"untouched":["Limite."],"expires":119})
    );
    assert_eq!(shown(Duration::from_millis(999))["expires"], 0);
}

#[test]
fn seules_les_ecritures_sont_suivies() {
    let studio = |module: &str, op: &str| json!({"action":"Studio","module":module,"form":{"op":op}});
    for op in ACCOUNT {
        assert!(writes(&studio("Annuaire", op)), "{op}");
        assert!(!writes(&studio("Pack", op)), "{op}");
    }
    for action in HOST {
        assert!(writes(&json!({"action":action})), "{action}");
    }
    for op in SERVER {
        assert!(writes(&json!({"action":"Admin","op":op})), "{op}");
        assert!(!writes(&json!({"action":"Api","op":op})), "{op}");
    }
    for request in [
        studio("Annuaire", "detail"),
        studio("Annuaire", "prepareAccountDisable"),
        json!({"action":"Admin","op":"Deploy"}),
        json!({"action":"Admin","op":"HostCopy"}),
        json!({"action":"Api","op":"wakeInfo"}),
        json!({"action":"Api","op":"extended"}),
        json!({"action":"Api","op":"fleetSoftware"}),
        json!({"action":"Api","op":"fleetAudit"}),
        json!({"action":"Api","op":"fleetErrors"}),
        json!({"action":"Solutions","op":"set"}),
        json!({"action":"Api","op":"serverCard"}),
        json!({"action":"Api","op":"myRights"}),
        json!({"action":"Api","op":"roles"}),
        json!({"action":"Cache"}),
        json!({"action":"Api","op":"hosts"}),
        json!({"action":"SaveStyle"}),
        json!({"action":"LastView"}),
        json!({"action":"Ping"}),
    ] {
        assert!(!writes(&request), "{request}");
    }
}

#[test]
fn l_etat_s_ajoute_sans_changer_la_reponse() {
    let reply = json!({"action":"Move","ok":false,"error":"Motif."}).to_string();
    assert_eq!(stamp(reply.clone(), None), reply);
    let read = |effect| serde_json::from_str::<Value>(&stamp(reply.clone(), Some(effect))).unwrap();
    for (effect, key) in [
        (Effect::None, "none"),
        (Effect::Refused, "refused"),
        (Effect::Partial, "partial"),
        (Effect::Uncertain, "uncertain"),
    ] {
        assert_eq!(
            read(effect),
            json!({"action":"Move","ok":false,"error":"Motif.","effect":key})
        );
    }
}

#[test]
fn la_suite_utile_vient_des_messages_du_controleur() {
    for (reason, family) in [
        ("Fonction désactivée dans la configuration.", Some("feature")),
        ("Recherche LDAP désactivée dans la configuration.", Some("feature")),
        (crate::admin::PROFILE_CHANGED, Some("connect")),
        (crate::queries::EXPIRED, Some("connect")),
        ("Connectez-vous au serveur WAPT.", Some("connect")),
        ("Déconnectez-vous avant de changer de compte.", None),
        (crate::directory::RECALC, Some("plan")),
        (crate::directory::CREDENTIAL, Some("account")),
        (
            "Connexion Windows refusée (1326). Vérifiez le compte et l’accès au domaine.",
            Some("account"),
        ),
        ("Poste absent ou ambigu. Actualisez le parc.", Some("reload")),
        (crate::studio::STALE, Some("reload")),
        (crate::directory::field::STALE, Some("read")),
        ("Délai dépassé.", None),
        ("", None),
    ] {
        assert_eq!(next(reason), family, "{reason}");
    }
}

#[test]
fn la_page_connait_les_memes_ecritures_etats_et_suites() {
    const PAGE: &str = include_str!("../../interface/messages.js");
    let block = |start: &str, end: &str| {
        let rest = PAGE.split_once(start).expect(start).1;
        rest.split_once(end).expect(end).0
    };
    // Une écriture absente de la page y perdrait sa phrase et son état.
    let table = block("const writes={", "};");
    let mut named: Vec<_> = table.split(":'").collect();
    named.pop();
    let mut named: Vec<_> = named
        .iter()
        .filter_map(|part| part.rsplit(|c: char| !c.is_ascii_alphanumeric()).next())
        .collect();
    let mut known: Vec<_> = ACCOUNT.into_iter().chain(HOST).chain(SERVER).collect();
    named.sort_unstable();
    known.sort_unstable();
    assert_eq!(named, known);
    let states = block("const states={", "};");
    for effect in [Effect::None, Effect::Refused, Effect::Partial, Effect::Uncertain] {
        assert!(states.contains(&format!("{}:[", effect.key())), "{}", effect.key());
    }
    let steps = block("const steps={", "\n };");
    for family in ["feature", "connect", "plan", "account", "reload", "read"] {
        assert!(steps.contains(&format!("\n  {family}:")), "{family}");
    }
}
