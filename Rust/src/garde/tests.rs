//! Preuve par balayage. L’essai relit les sources du programme et en tire
//! toutes les opérations que ses aiguillages savent exécuter. Chacune doit
//! figurer parmi les lectures permises ou dans la table des refus ci-dessous.
//! Une opération ajoutée sans être classée fait donc échouer l’essai.
use super::*;
use serde_json::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) const REFUSED_ACTIONS: &[&str] = &[
    // Annuaire, postes et service.
    "Move",
    "Rename",
    "Restart",
    "StartService",
    "RestartService",
    "ChangeService",
    "SessionMessage",
    "CloseSession",
    "PlanRestart",
    "CancelRestart",
    "RefreshPolicies",
    "SeriesRestart",
    // L’Explorateur donnerait la main sur les fichiers du poste.
    "Share",
    "OpenCache",
    "OpenLogs",
    // L’outil de Windows donnerait la main sur le poste.
    "RemoteDesktop",
    "PurgeCache",
    // Paquets, signature et menu WAPT.
    "CreateHours",
    "BuildWapt",
    "SignWapt",
    "UploadWapt",
    "ApplyMenu",
    "RestoreMenu",
    // Carnet de comptes.
    "SaveAccount",
    "DeleteAccount",
];
pub(crate) const REFUSED_ADMIN: &[&str] = &[
    "SetupTLS",
    "WadsSave",
    "CampaignPrepare",
    // Ces deux gestes ouvrent la voie à un envoi.
    "CampaignDecide",
    "CampaignRetry",
    "Deploy",
    "DeployConfirm",
    "PermissionsPreview",
    "PermissionsApply",
    "ImagingPrepare",
    "ImagingConfirm",
    // Un reçu oublié permettrait de renvoyer la même demande.
    "SendsPurge",
    "SendsPurgeConfirm",
    "wake",
    "wuaScan",
    "removeHost",
    "cancelTask",
];
pub(crate) const REFUSED_STUDIO: &[(&str, &[&str])] = &[
    (
        "Annuaire",
        &[
            "accountEnable",
            "accountUnlock",
            "groupAdd",
            "groupRemove",
            "userMove",
            "groupMove",
            "accountHarden",
            "accountEnforceExpiry",
            "directoryEdit",
            "accountDisable",
            "accountExpiry",
            "accountForceChange",
            "ouCreate",
            "ouDelete",
            "leafDelete",
            "recycleRestore",
            "groupCreate",
            "accountCreate",
            "groupDelete",
            "passwordChange",
            "passwordReset",
            // Préparations. Elles n’ont de suite que l’écriture.
            "prepareRecycleRestore",
            "prepareUserMove",
            "prepareGroupMove",
            "prepareAccountHarden",
            "prepareAccountEnforceExpiry",
            "prepareDirectoryEdit",
            "prepareAccountDisable",
            "prepareAccountExpiry",
            "prepareAccountForceChange",
            "prepareOuCreate",
            "prepareOuDelete",
            "prepareGroupCreate",
            "prepareAccountCreate",
            "arrivalField",
            "arrivalGroups",
            "departureDisable",
            "departureGroups",
            "alignPrepare",
            "prepareGroupDelete",
            "groupLookup",
            "manageRelation",
            "undoRecord",
            "adPrepareDraft",
            "adDraftNext",
            "adRetireDisable",
            "adRetireUndo",
            "adRetireLeaf",
            // Séries, reprises et lots de liens.
            "adPlanEnable",
            "adPlanUnlock",
            "adPlanExpiry",
            "adPlanDisable",
            "adPlanForceChange",
            "adReviewNext",
            "adResumeSeries",
            "adCheckpointStart",
            "adCheckpointRecall",
            "adLinkQueue",
            "adLinkReview",
        ],
    ),
    ("Pack", &["applyPortable", "applyMaster"]),
    ("Entreprise", &["confirm"]),
    ("Lieux", &["applyPlaces"]),
    (
        "Operations",
        &["journalKeep", "journalErase", "journalApply"],
    ),
];
// Une partie de ces demandes passe. Leur condition a son propre essai.
const CONDITIONAL: &[&str] = &["Api", "Admin", "Studio", "RepairHost", "Console", "UseAccount"];

fn source(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(path)
}
/// Un module et tout son dossier, sauf les fichiers d’essais.
fn module(path: &str) -> Vec<String> {
    fn folder(dir: &Path, out: &mut Vec<String>) {
        let Ok(list) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in list {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folder(&path, out)
            } else if path.extension().is_some_and(|e| e == "rs")
                && path.file_stem().is_none_or(|n| n != "tests")
            {
                out.push(std::fs::read_to_string(path).unwrap())
            }
        }
    }
    let mut out = vec![std::fs::read_to_string(source(path)).unwrap()];
    folder(&source(path.trim_end_matches(".rs")), &mut out);
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Text(String),
    Word(String),
    Sign(char),
}
use Token::*;

/// Découpage suffisant pour lire nos aiguillages. Commentaires, caractères
/// isolés et essais sont écartés.
fn tokens(source: &str) -> Vec<Token> {
    let s = source.chars().collect::<Vec<_>>();
    let at = |i: usize| s.get(i).copied().unwrap_or('\0');
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == '/' && at(i + 1) == '/' {
            while i < s.len() && s[i] != '\n' {
                i += 1
            }
            continue;
        }
        if c == '/' && at(i + 1) == '*' {
            i += 2;
            while i < s.len() && !(s[i] == '*' && at(i + 1) == '/') {
                i += 1
            }
            i += 2;
            continue;
        }
        if c == '\'' {
            // Un caractère se ferme, une durée de vie non.
            if at(i + 1) == '\\' {
                i += 3;
                while at(i) != '\'' {
                    i += 1
                }
                i += 1
            } else if at(i + 2) == '\'' {
                i += 3
            } else {
                i += 1
            }
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            let start = i;
            while at(i).is_alphanumeric() || at(i) == '_' {
                i += 1
            }
            let word = s[start..i].iter().collect::<String>();
            if matches!(word.as_str(), "r" | "br") && matches!(at(i), '#' | '"') {
                let mut hashes = 0;
                while at(i + hashes) == '#' {
                    hashes += 1
                }
                if at(i + hashes) == '"' {
                    i += hashes + 1;
                    let start = i;
                    while !(s[i] == '"' && (1..=hashes).all(|n| at(i + n) == '#')) {
                        i += 1
                    }
                    out.push(Text(s[start..i].iter().collect()));
                    i += hashes + 1;
                    continue;
                }
            }
            if word != "b" || at(i) != '"' {
                out.push(Word(word));
            }
            continue;
        }
        if c == '"' {
            i += 1;
            let mut text = String::new();
            while s[i] != '"' {
                if s[i] == '\\' {
                    i += 1
                }
                text.push(s[i]);
                i += 1
            }
            out.push(Text(text));
            i += 1;
            continue;
        }
        if !c.is_whitespace() {
            out.push(Sign(c))
        }
        i += 1
    }
    without_tests(out)
}
/// Position qui suit la fermeture du groupe ouvert en `i`.
fn after(t: &[Token], i: usize) -> usize {
    let mut depth = 0;
    for (n, token) in t.iter().enumerate().skip(i) {
        match token {
            Sign('(' | '[' | '{') => depth += 1,
            Sign(')' | ']' | '}') => depth -= 1,
            _ => (),
        }
        if depth == 0 {
            return n + 1;
        }
    }
    t.len()
}
fn without_tests(t: Vec<Token>) -> Vec<Token> {
    let marker = [
        Sign('#'),
        Sign('['),
        Word("cfg".into()),
        Sign('('),
        Word("test".into()),
        Sign(')'),
        Sign(']'),
    ];
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if !t[i..].starts_with(&marker) {
            out.push(t[i].clone());
            i += 1;
            continue;
        }
        i += marker.len();
        // L’élément marqué finit au premier point-virgule ou bloc de son niveau.
        while i < t.len() {
            match t[i] {
                Sign(';') => {
                    i += 1;
                    break;
                }
                Sign('{') => {
                    i = after(&t, i);
                    break;
                }
                Sign('(' | '[') => i = after(&t, i),
                _ => i += 1,
            }
        }
    }
    out
}
fn names_op(t: &[Token], op: &str) -> bool {
    t.iter()
        .any(|x| matches!(x, Word(s) | Text(s) if s == op))
}
/// Premier signe voulu au niveau courant, à partir de `i`.
fn find(t: &[Token], mut i: usize, sign: char) -> usize {
    while i < t.len() && t[i] != Sign(sign) {
        i = match t[i] {
            Sign('(' | '[' | '{') => after(t, i),
            _ => i + 1,
        }
    }
    i
}
/// Textes d’un motif, sans ceux de sa condition.
fn texts(t: &[Token], out: &mut BTreeSet<String>) {
    for x in t {
        match x {
            Word(s) if s == "if" => return,
            Text(s) => {
                out.insert(s.clone());
            }
            _ => (),
        }
    }
}
/// Motifs d’un `match` dont l’expression répond au filtre.
fn arms(t: &[Token], wanted: impl Fn(&[Token]) -> bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for i in (0..t.len()).filter(|&i| t[i] == Word("match".into())) {
        let open = find(t, i + 1, '{');
        if open >= t.len() || !wanted(&t[i + 1..open]) {
            continue;
        }
        let end = after(t, open) - 1;
        let mut k = open + 1;
        while k < end {
            let start = k;
            while k < end && !(t[k] == Sign('=') && t[k + 1] == Sign('>')) {
                k = if matches!(t[k], Sign('(' | '[' | '{')) {
                    after(t, k)
                } else {
                    k + 1
                }
            }
            texts(&t[start..k.min(end)], &mut out);
            k += 2;
            if k < end && t[k] == Sign('{') {
                k = after(t, k);
                if k < end && t[k] == Sign(',') {
                    k += 1
                }
            } else {
                k = find(t, k, ',').min(end) + 1
            }
        }
    }
    out
}
/// Tous les textes comparés à `op`, et ceux des boutons composés par Rust.
fn operations(source: &str) -> BTreeSet<String> {
    let t = tokens(source);
    let mut out = arms(&t, |expr| names_op(expr, "op"));
    for i in 0..t.len() {
        if t[i..].starts_with(&[Word("matches".into()), Sign('!'), Sign('(')]) {
            let end = after(&t, i + 2) - 1;
            let comma = find(&t, i + 3, ',').min(end);
            if names_op(&t[i + 3..comma], "op") {
                texts(&t[comma..end], &mut out)
            }
        }
        let Text(text) = &t[i] else { continue };
        for tail in text.split("data-op=\"").skip(1) {
            let name = tail.split('"').next().unwrap();
            if !name.contains(['{', '=']) {
                out.insert(name.into());
            }
        }
        if i < 3 || t[i - 1] != Sign('=') || !matches!(t[i - 2], Sign('=' | '!')) {
            continue;
        }
        // op == "x", v["op"] == "x", string(&v["op"]) == "x"
        let mut start = i - 3;
        if matches!(t[start], Sign(')' | ']')) {
            let mut depth = 0;
            loop {
                match t[start] {
                    Sign(')' | ']') => depth += 1,
                    Sign('(' | '[') => depth -= 1,
                    _ => (),
                }
                if depth == 0 || start == 0 {
                    break;
                }
                start -= 1
            }
        }
        if names_op(&t[start..i - 2], "op") {
            out.insert(text.clone());
        }
    }
    out
}
/// Corps d’une fonction, pour ne lire que son aiguillage.
fn function(t: &[Token], name: &str) -> Vec<Token> {
    let start = (0..t.len())
        .find(|&i| t[i..].starts_with(&[Word("fn".into()), Word(name.into())]))
        .unwrap_or_else(|| panic!("fonction {name} absente"));
    let open = find(t, start, '{');
    t[open..after(t, open)].to_vec()
}
fn read(path: &str) -> String {
    std::fs::read_to_string(source(path)).unwrap()
}

/// Fichiers de chaque écran, et mots comparés à une opération sans en être une :
/// cases de Fonctionnalités, demandes internes à l’annuaire, opérateurs de
/// recherche, reçus d’autres écrans.
type Screen = (&'static str, &'static [&'static str], &'static [&'static str]);
const SCREENS: &[Screen] = &[
    (
        "Annuaire",
        &["domenia.rs"],
        &[
            "adAssignments",
            "adCensus",
            "adCollect",
            "adDefault",
            "adDesk",
            "adIndex",
            "adLibrary",
            "adMaintenance",
            "adMigration",
            "adProbes",
            "adProcedures",
            "adShare",
            "adSupervision",
            "adTicket",
            "identity",
            "ids",
            "related",
            "review",
            "save",
        ],
    ),
    ("Interventions", &["pesto_work.rs"], &[]),
    (
        "Analyse",
        &["studio/analysis.rs"],
        &[
            "after", "before", "contains", "end", "equal", "exclude", "missing", "older",
            "present", "start",
        ],
    ),
    ("Operations", &["studio/book.rs"], RECEIPTS),
    ("Reglages", &["settings.rs"], &[]),
    ("ClientWapt", &["profile/client.rs"], &[]),
    ("Pack", &["settings/pack.rs"], &[]),
    ("Entreprise", &["enterprise.rs"], &[]),
    ("Lieux", &["studio/locations.rs"], &[]),
    ("Terrain", &["studio/terrain.rs"], &[]),
];
// Le suivi et le journal nomment les demandes des autres écrans, ils ne les lancent pas.
const RECEIPTS: &[&str] = &[
    "",
    // Choix d’une campagne, tels que le journal les nomme.
    "go",
    "stop",
    "Admin",
    "ApiLogout",
    "ApplyMenu",
    "CampaignDecide",
    "CampaignPrepare",
    "Decision",
    "Deploy",
    "ImagingPrepare",
    "Move",
    "PermissionsPreview",
    "PurgeCache",
    "Rename",
    "Restart",
    "RestartService",
    "RestoreMenu",
    "SendsPurge",
    "StartService",
    "Studio",
    "UploadWapt",
    "ChangeService",
    "SessionMessage",
    "CloseSession",
    "PlanRestart",
    "CancelRestart",
    "RefreshPolicies",
    "SeriesRestart",
    "cancelTask",
    "removeHost",
    "wake",
    "wuaScan",
    "local",
    "remote",
    "DeployConfirm",
    "ImagingConfirm",
    "PermissionsApply",
    "accountDisable",
    "accountEnable",
    "accountEnforceExpiry",
    "accountExpiry",
    "accountCreate",
    "accountForceChange",
    "accountHarden",
    "accountUnlock",
    "directoryEdit",
    "groupAdd",
    "groupCreate",
    "groupDelete",
    "groupMove",
    "groupRemove",
    "leafDelete",
    "ouCreate",
    "ouDelete",
    "passwordChange",
    "passwordReset",
    "recycleRestore",
    "userMove",
];

/// Une seule réponse par opération, et aucune ligne périmée dans les listes.
fn classed(area: &str, found: &BTreeSet<String>, allowed: &[&str], refused: &[&str]) {
    let set = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let (yes, no) = (set(allowed), set(refused));
    assert_eq!(yes.len(), allowed.len(), "{area} · doublon dans les lectures");
    assert_eq!(no.len(), refused.len(), "{area} · doublon dans les refus");
    let both = yes.intersection(&no).collect::<Vec<_>>();
    assert!(both.is_empty(), "{area} · permises et refusées {both:?}");
    let known = &yes | &no;
    let new = found.difference(&known).collect::<Vec<_>>();
    assert!(new.is_empty(), "{area} · à classer dans garde.rs {new:?}");
    let old = known.difference(found).collect::<Vec<_>>();
    assert!(old.is_empty(), "{area} · introuvables dans le code {old:?}");
}
fn refused_studio(module: &str) -> &'static [&'static str] {
    REFUSED_STUDIO
        .iter()
        .find(|m| m.0 == module)
        .map_or(&[], |m| m.1)
}
fn studio(module: &str, op: &str) -> Value {
    json!({"action":"Studio","module":module,"form":{"op":op},"revision":0,"selected":[]})
}
/// Toutes les écritures connues, sous la forme envoyée par la page.
pub(crate) fn refused_requests() -> Vec<Value> {
    let mut out = REFUSED_ACTIONS
        .iter()
        .map(|a| json!({"action":a,"target":"PC-ESSAI"}))
        .collect::<Vec<_>>();
    out.extend(REFUSED_ADMIN.iter().map(|op| json!({"action":"Admin","op":op})));
    for (name, ops) in REFUSED_STUDIO {
        out.extend(ops.iter().map(|op| studio(name, op)))
    }
    out.push(json!({"action":"UseAccount","id":"1","makeDefault":true}));
    out.push(json!({"action":"UseAccount","id":"1","scope":"directory"}));
    out
}
/// Toutes les demandes permises, hors conditions particulières.
pub(crate) fn permitted_requests() -> Vec<Value> {
    let mut out = ACTIONS.iter().map(|a| json!({"action":a})).collect::<Vec<_>>();
    out.extend(API.iter().map(|op| json!({"action":"Api","op":op})));
    out.extend(ADMIN.iter().map(|op| json!({"action":"Admin","op":op})));
    for (name, ops) in STUDIO {
        out.extend(ops.iter().map(|op| studio(name, op)))
    }
    out
}

#[test]
fn chaque_action_du_routeur_est_classee() {
    let route = function(&tokens(&read("lib.rs")), "route");
    let actions = arms(&route, |expr| expr == [Word("op".into())]);
    assert!(actions.len() > 50, "lecture du routeur {actions:?}");
    let refused = [REFUSED_ACTIONS, CONDITIONAL].concat();
    classed("Routeur", &actions, ACTIONS, &refused);
    // « apply » est lue par la fenêtre depuis la file de lecture en tâche de fond.
    let mut api = arms(&route, |expr| names_op(expr, "op") && expr.len() > 1);
    api.insert("apply".into());
    classed("Lectures WAPT", &api, API, &[]);
}
#[test]
fn chaque_operation_d_administration_est_classee() {
    let mut found = ["admin.rs", "permissions.rs", "imaging.rs"]
        .into_iter()
        .flat_map(module)
        .flat_map(|s| operations(&s))
        .collect::<BTreeSet<_>>();
    // Lectures du serveur portées par la même session, classées avec le routeur.
    found.retain(|op| !API.contains(&op.as_str()));
    // Sens d’un déploiement, pas une demande de la page.
    for sense in ["install", "remove", "auditPackage", "upgrade"] {
        assert!(found.remove(sense), "{sense}");
    }
    classed("Admin", &found, ADMIN, REFUSED_ADMIN);
}
#[test]
fn chaque_operation_des_ecrans_est_classee() {
    let run = function(&tokens(&read("studio.rs")), "run");
    let modules = arms(&run, |expr| expr == [Word("module".into())]);
    let known = SCREENS.iter().map(|s| s.0.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(modules, known, "écran sans fichier déclaré dans cet essai");
    let listed = STUDIO.iter().map(|s| s.0.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(modules, listed, "écran absent de garde.rs");
    for (name, files, noise) in SCREENS {
        let mut found = files
            .iter()
            .flat_map(|f| module(f))
            .flat_map(|s| operations(&s))
            .collect::<BTreeSet<_>>();
        for word in *noise {
            assert!(found.remove(*word), "{name} · mot à retirer de l’essai {word}");
        }
        if *name == "Annuaire" {
            // Couples préparation et écriture de la table native.
            for (prepare, write) in crate::directory::account_edit::ACTIONS {
                found.extend([prepare.to_string(), write.to_string()])
            }
        }
        if *name == "Reglages" {
            // Son dossier contient l’écran Pack, classé à part.
            let pack = module("settings/pack.rs");
            let pack = pack.iter().flat_map(|s| operations(s)).collect::<BTreeSet<_>>();
            let own = operations(&read("settings.rs"));
            found.retain(|op| own.contains(op) || !pack.contains(op));
        }
        let allowed = STUDIO.iter().find(|m| m.0 == *name).unwrap().1;
        // Interventions s’ouvre aussi sans opération.
        found.extend(allowed.iter().filter(|op| op.is_empty()).map(|_| String::new()));
        classed(name, &found, allowed, refused_studio(name));
    }
}
#[test]
fn chaque_commande_de_la_console_est_classee() {
    let names = crate::commands::names();
    let found = names.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    classed("Console", &found, CONSOLE, &[]);
    for name in names {
        assert!(command(name) && command(&name.to_uppercase()));
    }
    // Une commande ajoutée sans être classée reste refusée, seule ou en suite.
    assert!(!reads("hosts.restart", true));
    let line = |s: &str| permitted(&json!({"action":"Console","line":s}));
    assert!(line("hosts.count status ERROR; report(24);") && line(""));
    // Fautes de frappe. L’interpréteur répond, sans rien exécuter.
    assert!(line("host.count") && line("hosts.count("));
}
#[test]
fn les_listes_repondent_a_l_appel_direct() {
    for v in refused_requests() {
        assert!(!permitted(&v), "écriture permise {v}");
    }
    for v in permitted_requests() {
        assert!(permitted(&v), "lecture refusée {v}");
        assert!(
            crate::studio::book::Book::default().begin(&v).is_none(),
            "intervention suivie mais permise {v}"
        );
    }
}
#[test]
fn les_demandes_conditionnelles_et_inconnues_restent_bornees() {
    for (allowed, v) in [
        (true, json!({"action":"UseAccount","id":""})),
        (true, json!({"action":"UseAccount","id":"1","makeDefault":false})),
        (false, json!({"action":"UseAccount","id":"1","makeDefault":true})),
        (false, json!({"action":"UseAccount","id":"1","makeDefault":"1"})),
        (false, json!({"action":"UseAccount","id":"1","scope":""})),
        (true, json!({"action":"RepairHost","mode":"simulation","op":"detach"})),
        (false, json!({"action":"RepairHost","mode":"apply","op":"detach"})),
        (false, json!({"action":"RepairHost","op":"detach"})),
        (true, studio("Lieux", "revealExport")),
        (false, studio("Ailleurs", "revealExport")),
        (false, studio("Ailleurs", "open")),
        // « apply » cherche dans Analyse et n’existe pas dans Lieux.
        // Fermer la question n’efface rien. Y répondre, si.
        (true, studio("Operations", "cancelJournal")),
        (false, studio("Operations", "journalApply")),
        (true, studio("Analyse", "apply")),
        (false, studio("Lieux", "apply")),
        // Rien n’est deviné à partir d’un préfixe ou d’un champ manquant.
        (false, studio("Annuaire", "deskNouveau")),
        (false, studio("Annuaire", "")),
        (false, json!({"action":"Studio","module":"Annuaire"})),
        (false, json!({"action":"Api"})),
        (false, json!({"action":"Api","op":["hosts"]})),
        (false, json!({"action":"Admin","op":"AclWrite"})),
        (false, json!({"action":"Nouvelle"})),
        (false, json!({"action":7})),
        (false, json!({})),
        (false, Value::Null),
    ] {
        assert_eq!(permitted(&v), allowed, "{v}");
    }
}
/// La page grise les mêmes demandes. Rust reste seul juge.
#[test]
fn la_page_connait_les_memes_refus() {
    let page = include_str!("../../interface/garde.js");
    let list = page.split("/*refus*/").nth(1).expect("liste de la page");
    let list: Value = serde_json::from_str(list).expect("liste JSON");
    let words = |v: &Value| {
        let rows = v.as_array().expect("liste");
        rows.iter().map(|s| s.as_str().unwrap().to_owned()).collect::<BTreeSet<_>>()
    };
    let known = |ops: &[&str]| ops.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(words(&list["actions"]), known(REFUSED_ACTIONS));
    assert_eq!(words(&list["Admin"]), known(REFUSED_ADMIN));
    let modules = list["Studio"].as_object().unwrap();
    assert_eq!(modules.len(), REFUSED_STUDIO.len());
    for (name, ops) in REFUSED_STUDIO {
        assert_eq!(words(&modules[*name]), known(ops), "{name}");
    }
    // Relevé périmé : les mêmes préparations attendent, avec le texte de Rust.
    let steps = page.split("/*preparations*/").nth(1).expect("préparations de la page");
    let steps: Value = serde_json::from_str(steps).expect("liste JSON");
    assert_eq!(words(&steps), known(PREPARATIONS_NOMS));
    assert!(page.contains(&format!("'{}'", crate::admin::PERIME)));
}
#[test]
fn la_lecture_des_sources_voit_les_formes_utilisees() {
    let source = r##"
        fn run(op: &str, v: &Value) -> bool {
            // match op { "commentaire" => () }
            let html = r#"<button data-op="bouton">" "</button>"#;
            let c = '"'; let l: &'static str = "libre";
            match op {
                "un" | "deux" if v["key"] == "condition" => match v["key"].as_str() { Some("autre") => true, _ => false },
                "trois" => { let x = "corps"; x == op }
                #[cfg(windows)]
                "quatre" => true,
                _ => matches!(v["op"].as_str(), Some("cinq" | "six")) || string(&v["op"]) == "sept" || v["form"]["op"] != "huit",
            }
        }
        #[cfg(test)]
        mod tests { fn t() { match op { "essai" => () } } }
        fn suite() { if op == "neuf" {} }
    "##;
    let found = operations(source).into_iter().collect::<Vec<_>>();
    let mut expected = [
        "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "bouton",
    ];
    expected.sort_unstable();
    assert_eq!(found, expected);
}
