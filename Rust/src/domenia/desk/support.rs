use super::*;

pub(super) struct Preset {
    pub(super) name: &'static str,
    pub(super) goal: &'static str,
    pub(super) steps: &'static [(&'static str, &'static str)],
}

pub(super) const PRESETS: &[Preset] = &[
    Preset {
        name: "Déblocage et réactivation de compte",
        goal: "Contrôler l’état du compte, vérifier verrouillages et stratégie, puis comparer avant et après intervention.",
        steps: &[
            ("Diagnostic", "Relire la fiche AD et épingler le constat avant"),
            ("Diagnostic", "Vérifier les verrouillages récents et la dernière connexion"),
            ("Diagnostic", "Contrôler l’échéance du compte et la stratégie de mot de passe"),
            ("Intervention", "Appliquer l’action déléguée avec confirmation individuelle"),
            ("Contrôle", "Relire la fiche AD et épingler le constat après"),
            ("Contrôle", "Vérifier l’écart avant/après et transmettre le compte rendu"),
        ],
    },
    Preset {
        name: "Revue d’appartenances et évolution d’accès",
        goal: "Vérifier les groupes directs et imbriqués, contrôler les privilèges et comparer l’évolution datée des accès.",
        steps: &[
            ("Diagnostic", "Relire la fiche AD et épingler le constat avant"),
            ("Diagnostic", "Vérifier les groupes directs, imbriqués et le groupe principal"),
            ("Diagnostic", "Contrôler les groupes à privilèges et les affectations déclarées"),
            ("Intervention", "Appliquer les ajouts ou retraits de groupes validés séparément"),
            ("Contrôle", "Relire la fiche AD et épingler le constat après"),
            ("Contrôle", "Contrôler les ajouts et retraits d’accès dans le bilan daté"),
        ],
    },
    Preset {
        name: "Affectation et contrôle de poste",
        goal: "Rapprocher la fiche AD du poste, les observations WAPT et l’affectation déclarée avant et après intervention.",
        steps: &[
            ("Diagnostic", "Relire la fiche du poste ou du compte et épingler le constat avant"),
            ("Diagnostic", "Rapprocher les observations WAPT et l’affectation locale déclarée"),
            ("Intervention", "Effectuer le réglage d’unité, de fiche ou d’affectation validé séparément"),
            ("Contrôle", "Relire la fiche dans l’annuaire et épingler le constat après"),
            ("Contrôle", "Vérifier la cohérence finale et archiver le compte rendu"),
        ],
    },
    Preset {
        name: "Départ d’une personne",
        goal: "Réunir le compte, ses groupes, son équipe et ses postes, désactiver le compte, puis retirer ses groupes un par un.",
        steps: &[
            ("Diagnostic", "Préparer le départ depuis la fiche et lire ce qui manque"),
            ("Diagnostic", "Prévoir la relève des postes et des comptes de l’équipe"),
            ("Intervention", "Désactiver le compte et relire sa fiche"),
            ("Intervention", "Retirer chaque groupe direct avec sa confirmation"),
            ("Contrôle", "Relire le diagnostic et exporter le compte rendu"),
        ],
    },
    Preset {
        name: "Arrivée d’une personne",
        goal: "Créer un compte désactivé, définir son mot de passe, ajouter ses groupes un par un, puis le réactiver le jour venu.",
        steps: &[
            ("Diagnostic", "Vérifier les homonymes, l’identifiant et l’unité du compte"),
            ("Diagnostic", "Choisir le compte modèle et relire chaque valeur reprise"),
            ("Intervention", "Créer le compte désactivé et relire sa fiche"),
            ("Intervention", "Saisir le mot de passe dans la fenêtre Windows"),
            ("Intervention", "Ajouter chaque groupe du modèle avec sa confirmation"),
            ("Contrôle", "Exporter le compte rendu et réactiver le compte à l’arrivée"),
        ],
    },
];

pub(super) struct ConstatDiff {
    pub(super) state_changes: Vec<String>,
    pub(super) groups_added: Vec<String>,
    pub(super) groups_removed: Vec<String>,
    pub(super) partial: bool,
}

fn single_line(input: &Value, key: &str, max: usize, required: bool) -> Result<String, String> {
    let s = field(input, key);
    if s.is_empty() {
        if required {
            return Err(format!(
                "Texte manquant ou invalide. Maximum {max} caractères."
            ));
        }
        return Ok(String::new());
    }
    if s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(format!(
            "Texte manquant ou invalide. Maximum {max} caractères."
        ));
    }
    Ok(s.into())
}

// Étapes textuelles uniquement : aucune commande, aucun champ exécutable.
// Format d’une ligne : phase;titre (diagnostic, intervention ou controle).
fn parse_steps(raw: &str) -> Data {
    let mut steps = Vec::new();
    for line in raw.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let Some((phase, title)) = line.split_once(';') else {
            return Err(
                "Format attendu sur chaque ligne · phase puis point-virgule et titre.".into(),
            );
        };
        let phase = match fold(phase.trim()).as_str() {
            "diagnostic" => "Diagnostic",
            "intervention" => "Intervention",
            "controle" => "Contrôle",
            _ => {
                return Err(
                    "Phase inconnue. Utilisez diagnostic, intervention ou controle.".into(),
                );
            }
        };
        let title = title.trim();
        if title.is_empty()
            || title.chars().count() > 128
            || title.contains(';')
            || title.chars().any(char::is_control)
        {
            return Err("Titre d’étape manquant ou invalide. Maximum 128 caractères.".into());
        }
        steps.push(json!({"phase":phase,"title":title}));
        if steps.len() > 12 {
            return Err("Douze étapes au maximum par modèle.".into());
        }
    }
    if steps.is_empty() {
        return Err("Ajoutez au moins une étape au format phase;titre.".into());
    }
    Ok(json!(steps))
}

fn format_steps_preview(steps: &Value) -> String {
    steps
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|s| format!("- {} · {}", field(s, "phase"), field(s, "title")))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn procedure_plan(doc: &Value, name: String, goal: String, steps: Value) -> Data {
    let previous = list(doc, "procedures")
        .iter()
        .find(|t| field(t, "name") == name.as_str());
    if previous.is_some_and(|v| v["steps"] == steps && field(v, "goal") == goal.as_str()) {
        return Err("Cette version est déjà active.".into());
    }
    let version = previous
        .and_then(|t| t["v"].as_u64())
        .unwrap_or_default()
        .checked_add(1)
        .ok_or(INVALID)?;
    let count = steps.as_array().map(Vec::len).unwrap_or_default();
    let before_text = match previous {
        Some(prev) => {
            let mut text = format!(
                "v{} · {} étapes",
                prev["v"].as_u64().unwrap_or_default(),
                list(prev, "steps").len()
            );
            if !field(prev, "goal").is_empty() {
                let _ = write!(text, "\nObjectif · {}", field(prev, "goal"));
            }
            let _ = write!(text, "\n{}", format_steps_preview(&prev["steps"]));
            text
        }
        None => "–".into(),
    };
    let mut after_text = format!("v{version} · {count} étapes");
    if !goal.is_empty() {
        let _ = write!(after_text, "\nObjectif · {goal}");
    }
    let _ = write!(after_text, "\n{}", format_steps_preview(&steps));
    let mut preview = format!("{name} · v{version}\nAvant · {before_text}\nAprès · {after_text}");
    let versions = list(doc, "procedures");
    if versions.len() > 20 {
        return Err(INVALID.into());
    }
    if let Some(old) = versions.get(19) {
        let _ = write!(
            preview,
            "\nLimite de 20 versions, tous modèles confondus. Confirmer supprimera la version la plus ancienne · {} v{}.",
            field(old, "name"),
            value_label(&old["v"])
        );
    }
    Ok(json!({
        "item": {"name": name, "v": version, "goal": goal, "steps": steps, "at": now()},
        "preview": preview
    }))
}

pub(super) fn active_run_index(doc: &Value) -> Option<usize> {
    let id = doc["activeRun"].as_u64().filter(|n| *n > 0)?;
    let mut matches = list(doc, "runs")
        .iter()
        .enumerate()
        .filter(|(_, r)| r["id"] == id);
    let (pos, _) = matches.next()?;
    matches.next().is_none().then_some(pos)
}

fn open_run(doc: &mut Value, expected: Option<usize>) -> Result<&mut Value, String> {
    let i = active_run_index(doc).ok_or("Sélectionnez un suivi dans Espace local → Procédures.")?;
    if expected.is_some_and(|target| target != i) {
        return Err(STALE.into());
    }
    let run = &mut doc["runs"][i];
    if run["status"] != "En cours" {
        return Err("Le suivi sélectionné est terminé. Choisissez un suivi en cours ou démarrez une procédure.".into());
    }
    Ok(run)
}

pub(super) fn same_object(before: &Value, row: &Value) -> bool {
    crate::directory::group_lifecycle::guid(field(row, "id"))
        && field(before, "id").eq_ignore_ascii_case(field(row, "id"))
        && before["kind"] == row["kind"]
}

pub(super) fn run_label(run: &Value) -> String {
    let mut label = format!(
        "Suivi n°{} · {}",
        value_label(&run["id"]),
        field(run, "template")
    );
    if !field(run, "subject").is_empty() {
        let _ = write!(label, " · {}", field(run, "subject"));
    }
    label
}

fn start_run(doc: &mut Value, mut run: Value) -> Result<String, String> {
    let id = run["id"].as_u64().ok_or(INVALID)?;
    run["at"] = json!(now());
    let message = format!(
        "{} · créé et sélectionné. Cochez les étapes après vérification.",
        run_label(&run)
    );
    prepend(doc, "runs", run, 10)?;
    doc["activeRun"] = json!(id);
    doc["runSeq"] = json!(id);
    Ok(message)
}

pub(super) fn value_label(v: &Value) -> String {
    match v.as_bool() {
        Some(true) => "oui".into(),
        Some(false) => "non".into(),
        _ if v.is_u64() => v.to_string(),
        _ => match v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => s.to_owned(),
            None => "inconnu".into(),
        },
    }
}

pub(super) fn strings_joined(v: &Value) -> String {
    let items: Vec<&str> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .collect();
    if items.is_empty() {
        "aucune".into()
    } else {
        items.join(", ")
    }
}

fn direct_groups(groups: &Value) -> (BTreeMap<String, String>, bool) {
    let mut group_map = BTreeMap::new();
    let mut partial = !groups.is_array();
    for g in groups.as_array().into_iter().flatten() {
        let dn = g.as_str().unwrap_or_default().trim();
        if dn.is_empty() || dn.chars().count() > 512 || dn.chars().any(char::is_control) {
            partial = true;
            continue;
        }
        let key = dn.to_lowercase();
        if group_map.len() >= 200 && !group_map.contains_key(&key) {
            partial = true;
            break;
        }
        group_map.entry(key).or_insert_with(|| dn.to_owned());
    }
    (group_map, partial)
}

fn capture_constat(row: &Value, doc: &Value, index: &Index) -> Value {
    let link = index.link(row);
    let mut point = project(row);
    let (group_map, incomplete) = direct_groups(&row["groups"]);
    let group_names: Vec<String> = group_map.into_values().collect();
    let partial = uncertain(row, "groups") || incomplete;
    point["groups"] = json!(group_names.len());
    point["groupNames"] = json!(group_names);
    point["partial"] = json!(partial);
    point["observations"] = json!(link.indices.len());
    let primary = field(&row["nested"], "primary");
    if !primary.is_empty()
        && primary.chars().count() <= 512
        && !primary.chars().any(char::is_control)
    {
        point["primaryGroup"] = json!(primary);
    }
    if let Some(verified) = row["nested"]["verified"].as_array() {
        let privileged = verified.iter().filter(|v| v["privileged"] == true).count();
        point["privileged"] = json!(privileged);
    }
    let id = field(row, "id");
    let kind = field(row, "kind");
    let mut assigned = Vec::new();
    if !id.is_empty() {
        for entry in list(&doc["links"][0], "rows") {
            if assigned.len() >= 10 {
                break;
            }
            if kind == "user" && field(&entry["user"], "id").eq_ignore_ascii_case(id) {
                assigned.push(format!(
                    "{} ({})",
                    field(&entry["pc"], "name"),
                    observation(entry, index)
                ));
            } else if kind == "computer" && field(&entry["pc"], "id").eq_ignore_ascii_case(id) {
                assigned.push(format!(
                    "{} ({})",
                    field(&entry["user"], "account"),
                    observation(entry, index)
                ));
            }
        }
    }
    point["assignments"] = json!(assigned);
    point["at"] = json!(now());
    point
}

pub(super) fn constat_diff(before: &Value, after: &Value) -> Option<ConstatDiff> {
    if !same_object(before, after) {
        return None;
    }
    let (left, left_partial) = direct_groups(&before["groupNames"]);
    let (right, right_partial) = direct_groups(&after["groupNames"]);
    let partial = left_partial
        || right_partial
        || before["partial"] != false
        || after["partial"] != false
        || before["groups"] != left.len() as u64
        || after["groups"] != right.len() as u64;
    let mut state_changes = Vec::new();
    for (k, label) in [
        ("dn", "Chemin AD"),
        ("name", "Nom"),
        ("account", "Compte"),
        ("enabled", "Actif"),
        ("locked", "Verrouillé"),
        ("pwdExpired", "Mot de passe expiré"),
        ("accountUntil", "Échéance du compte"),
        ("primaryGroup", "Groupe principal"),
        ("privileged", "Groupes à privilèges reconnus"),
        ("groups", "Groupes directs visibles"),
        ("observations", "Postes WAPT rapprochés"),
    ] {
        if before[k] != after[k] && !(partial && k == "groups") {
            state_changes.push(format!(
                "{label} · {} → {}",
                value_label(&before[k]),
                value_label(&after[k])
            ));
        }
    }
    let before_assign = strings_joined(&before["assignments"]);
    let after_assign = strings_joined(&after["assignments"]);
    if before_assign != after_assign {
        state_changes.push(format!(
            "Affectations déclarées · {before_assign} → {after_assign}"
        ));
    }
    if partial {
        return Some(ConstatDiff {
            state_changes,
            groups_added: Vec::new(),
            groups_removed: Vec::new(),
            partial,
        });
    }
    let groups_added = right
        .iter()
        .filter(|(k, _)| !left.contains_key(*k))
        .map(|(_, v)| v.clone())
        .collect();
    let groups_removed = left
        .iter()
        .filter(|(k, _)| !right.contains_key(*k))
        .map(|(_, v)| v.clone())
        .collect();
    Some(ConstatDiff {
        state_changes,
        groups_added,
        groups_removed,
        partial,
    })
}

// Une affectation déclarée est indépendante du dernier utilisateur observé.
// Les deux extrémités proviennent des copies AD. Un nom ambigu exige un GUID.
pub(super) fn resolve<'a>(doc: &'a Value, kind: &str, key: &str) -> Result<&'a Value, String> {
    let mut ids = BTreeMap::new();
    for s in list(doc, "snapshots") {
        for r in list(s, "rows") {
            if r["kind"] == kind {
                ids.entry(field(r, "id")).or_insert(r);
            }
        }
    }
    let mut hits = ids.into_values().filter(|r| {
        ["id", "account", "name", "dns"]
            .iter()
            .any(|k| !key.is_empty() && field(r, k).eq_ignore_ascii_case(key))
    });
    let row = hits
        .next()
        .ok_or("Objet inconnu dans les copies. Indexez les deux fiches avant de les associer.")?;
    if hits.next().is_some() {
        return Err("Nom ambigu. Indiquez le GUID de la fiche hors connexion.".into());
    }
    Ok(row)
}
fn association_plan(doc: &Value, lines: &str, mode: &str) -> Data {
    if !matches!(mode, "review" | "keep" | "replace") {
        return Err(STALE.into());
    }
    let mut resolved = Vec::new();
    for line in lines.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let Some((person, pc)) = line.split_once(';') else {
            return Err("Format attendu sur chaque ligne · identifiant utilisateur puis point-virgule et poste.".into());
        };
        let person = resolve(doc, "user", person.trim())?;
        let pc = resolve(doc, "computer", pc.trim())?;
        if resolved.len() >= 100 {
            return Err("Maximum 100 postes par saisie.".into());
        }
        resolved.push((person, pc));
    }
    pairs_plan(doc, resolved, mode)
}
pub(super) fn pairs_plan<'a>(
    doc: &'a Value,
    pairs: Vec<(&'a Value, &'a Value)>,
    mode: &str,
) -> Data {
    let mut conflicts = Vec::new();
    let mut proposed = BTreeMap::new();
    let mut preview = String::new();
    for (person, pc) in pairs {
        let id = field(pc, "id");
        if proposed.contains_key(id) {
            return Err("Un poste ne peut figurer deux fois.".into());
        }
        let existing = list(&doc["links"][0], "rows")
            .iter()
            .find(|r| r["pc"]["id"] == id);
        let old = existing
            .map(|r| field(&r["user"], "account"))
            .unwrap_or("–");
        if let Some(pair) = existing.filter(|r| r["user"]["id"] != person["id"]) {
            if mode == "review" {
                conflicts.push(json!({"old":pair,"incoming":person}));
                proposed.insert(id, json!({"pc":pc,"user":person}));
                continue;
            }
            let keep = mode == "keep";
            let _ = writeln!(
                preview,
                "Conflit · {} est déjà affecté à {} · {}.",
                field(pc, "name"),
                old,
                if keep {
                    "déclaration conservée"
                } else {
                    "remplacement proposé"
                }
            );
            if keep {
                proposed.insert(id, pair.clone());
                continue;
            }
        }
        let _ = writeln!(
            preview,
            "{} · {} → {} ({})",
            field(pc, "name"),
            old,
            field(person, "account"),
            field(person, "dn")
        );
        proposed.insert(id, json!({"user":person,"pc":pc}));
    }
    if proposed.is_empty() {
        return Err(STALE.into());
    }
    for r in list(&doc["links"][0], "rows") {
        proposed
            .entry(field(&r["pc"], "id"))
            .or_insert_with(|| r.clone());
    }
    if proposed.len() > 500 {
        return Err("Maximum 500 affectations dans ce profil.".into());
    }
    if !conflicts.is_empty() {
        let _ = writeln!(
            preview,
            "{} conflits à arbitrer. Les liens actuels sont conservés par défaut.",
            conflicts.len()
        );
    }
    Ok(
        json!({"rows":proposed.into_values().collect::<Vec<_>>(),"preview":preview,"conflicts":conflicts}),
    )
}

// Les deux options et les identités sont issues de la préparation native.
// Le formulaire ne fournit qu’un choix par rang, lié à la révision du bureau.
fn resolve_conflicts(plan: &mut Value, input: &Value) -> Result<(), String> {
    let choices = plan["conflicts"].take();
    let Some(choices) = choices.as_array() else {
        return Ok(());
    };
    if choices.is_empty() {
        return Ok(());
    }
    if input.as_object().map(|m| m.len()) != Some(choices.len() + 1) {
        return Err(STALE.into());
    }
    let rows = plan["rows"].as_array_mut().ok_or(STALE)?;
    for (n, item) in choices.iter().enumerate() {
        let old = &item["old"];
        let row = rows
            .iter_mut()
            .find(|r| r["pc"]["id"] == old["pc"]["id"] && r["user"]["id"] == item["incoming"]["id"])
            .ok_or(STALE)?;
        match field(input, &format!("choice{n}")) {
            "keep" => *row = old.clone(),
            "replace" => (),
            _ => return Err(STALE.into()),
        }
    }
    Ok(())
}
pub(super) fn observation(item: &Value, index: &Index) -> String {
    let link = index.link(&item["pc"]);
    let [i] = link.indices.as_slice() else {
        return "Poste non rapproché".into();
    };
    if link.ambiguous || link.mismatch {
        return "Identité du poste à vérifier".into();
    }
    let logins = index.evidence[*i]
        .rows
        .iter()
        .filter_map(|o| o.login.as_deref())
        .collect::<BTreeSet<_>>();
    let Some(login) = account(field(&item["user"], "account")) else {
        return "Compte à vérifier".into();
    };
    if logins.is_empty() {
        "Aucune observation".into()
    } else if logins.len() == 1 && logins.contains(login.as_str()) {
        "Compte observé".into()
    } else if logins.contains(login.as_str()) {
        "Plusieurs comptes observés".into()
    } else {
        "Autre compte observé".into()
    }
}
impl State {
    pub(super) fn support_action(
        &self,
        doc: &mut Value,
        input: &Value,
        prior: Pending,
        index: &Index,
    ) -> Result<(bool, String, Pending), String> {
        let op = field(input, "op");
        let mut pending = None;
        let mut message = String::new();
        match op {
            "deskAssign" | "deskImport" => {
                let lines = if op == "deskImport" {
                    limited(input, "pairs", 16000)?
                } else {
                    let user = limited(input, "person", 128)?;
                    let pc = limited(input, "pc", 128)?;
                    if user.contains([';', '\n', '\r']) || pc.contains([';', '\n', '\r']) {
                        return Err(STALE.into());
                    }
                    format!("{user};{pc}")
                };
                pending = Some((
                    "deskImportApply",
                    association_plan(
                        doc,
                        &lines,
                        if op == "deskImport" {
                            input
                                .get("conflicts")
                                .map(|_| field(input, "conflicts"))
                                .unwrap_or("review")
                        } else {
                            "replace"
                        },
                    )?,
                ));
            }
            "deskUnassign" => {
                let mut entries = list(&doc["links"][0], "rows").to_vec();
                let n = key(input)?;
                let pair = entries.get(n).ok_or(STALE)?;
                let preview=format!("Retirer l’affectation locale de {} à {} ?\n{}\nL’annuaire et les observations ne changent pas.",field(&pair["pc"],"name"),field(&pair["user"],"account"),field(&pair["pc"],"dn"));
                entries.remove(n);
                pending = Some(("deskImportApply", json!({"rows":entries,"preview":preview})));
            }
            "deskUndo" => {
                let previous = list(doc, "links")
                    .get(key(input)?)
                    .filter(|_| key(input) != Ok(0))
                    .ok_or(STALE)?;
                let preview = format!(
                    "Rétablir les {} affectations du {} ? Cette version reste réversible.",
                    list(previous, "rows").len(),
                    formats::at_plain(&previous["at"])
                );
                pending = Some((
                    "deskImportApply",
                    json!({"rows":previous["rows"],"preview":preview}),
                ))
            }
            "deskImportApply" => {
                let mut item = consume(prior, op)?;
                resolve_conflicts(&mut item, input)?;
                if list(doc, "links").is_empty() {
                    prepend(doc, "links", json!({"rows":[],"at":now()}), 6)?
                }
                prepend(
                    doc,
                    "links",
                    json!({"at":now(),"rows":item["rows"].take()}),
                    6,
                )?;
                message="Affectations locales enregistrées. Les observations WAPT sont conservées séparément.".into()
            }
            "deskPin" => {
                let row = self
                    .detail
                    .as_ref()
                    .filter(|_| self.recovery_object().is_some() && self.tab == "search")
                    .ok_or(STALE)?;
                let link = index.link(row);
                let mut point = project(row);
                let (groups, partial) = direct_groups(&row["groups"]);
                point["groups"] = json!(groups.len());
                point["partial"] = json!(uncertain(row, "groups") || partial);
                point["observations"] = json!(link.indices.len());
                point["at"] = json!(now());
                if list(doc, "ticket").len() >= 50 {
                    return Err("Dossier plein. Copiez le compte rendu avant de vider le dossier dans Entretien.".into());
                }
                prepend(doc, "ticket", point, 50)?;
                message = "Constat ajouté au dossier local.".into()
            }
            "deskNote" => {
                if list(doc, "ticket").len() >= 50 {
                    return Err("Dossier plein. Copiez le compte rendu avant de le vider.".into());
                }
                let text = limited(input, "note", 800)?;
                let phase = match field(input, "phase") {
                    "diagnostic" => "Diagnostic",
                    "intervention" => "Intervention",
                    "controle" => "Contrôle",
                    _ => return Err(STALE.into()),
                };
                prepend(
                    doc,
                    "ticket",
                    json!({"at":now(),"phase":phase,"note":text}),
                    50,
                )?;
                message = "Note enregistrée dans le profil Windows.".into()
            }
            "deskProcedureTemplate" => {
                let name = single_line(input, "title", 64, true)?;
                let goal = single_line(input, "goal", 160, false)?;
                let steps = parse_steps(&limited(input, "steps", 4000)?)?;
                pending = Some((
                    "deskProcedureApply",
                    procedure_plan(doc, name, goal, steps)?,
                ));
            }
            "deskProcedureRestore" => {
                let t = list(doc, "procedures").get(key(input)?).ok_or(STALE)?;
                let name = field(t, "name").to_owned();
                let goal = field(t, "goal").to_owned();
                let steps = t["steps"].clone();
                if name.is_empty() || list(t, "steps").is_empty() {
                    return Err(STALE.into());
                }
                pending = Some((
                    "deskProcedureApply",
                    procedure_plan(doc, name, goal, steps)?,
                ));
            }
            "deskProcedureApply" => {
                let mut item = consume(prior, op)?;
                if item["newRun"].is_object() {
                    let runs = doc["runs"].as_array_mut().ok_or(STALE)?;
                    let old = runs
                        .iter()
                        .position(|run| run["id"] == item["discard"] && run["status"] == "Terminée")
                        .ok_or(STALE)?;
                    runs.remove(old);
                    message = start_run(doc, item["newRun"].take())?;
                } else if let Some(key @ ("before" | "after")) = item["replace"].as_str() {
                    let run = open_run(doc, None)?;
                    if item["runId"] != run["id"] {
                        return Err(STALE.into());
                    }
                    run[key] = item["point"].clone();
                    message = format!("{} · constat remplacé.", run_label(run));
                } else if item["item"].is_object() {
                    prepend(doc, "procedures", item["item"].take(), 20)?;
                    message = "Modèle de procédure enregistré. Aucune étape n’a été lancée.".into();
                } else {
                    return Err(STALE.into());
                }
            }
            "deskProcedureUse" => {
                let subject = single_line(input, "subject", 64, false)?;
                let (template_name, version, goal, template_steps): (
                    String,
                    u64,
                    String,
                    Vec<Value>,
                ) = if !field(input, "preset").is_empty() {
                    let idx = field(input, "preset")
                        .parse::<usize>()
                        .map_err(|_| STALE.to_string())?;
                    let preset = PRESETS.get(idx).ok_or(STALE)?;
                    let steps = preset
                        .steps
                        .iter()
                        .map(|(phase, title)| {
                            json!({"phase":phase,"title":title,"done":false,"at":null})
                        })
                        .collect();
                    (preset.name.to_owned(), 0, preset.goal.to_owned(), steps)
                } else {
                    let template = list(doc, "procedures")
                        .get(key(input)?)
                        .ok_or(STALE)?
                        .clone();
                    let steps: Vec<Value> = list(&template, "steps")
                        .iter()
                        .map(|s| {
                            json!({"phase":field(s,"phase"),"title":field(s,"title"),"done":false,"at":null})
                        })
                        .collect();
                    (
                        field(&template, "name").to_owned(),
                        template["v"].as_u64().unwrap_or_default(),
                        field(&template, "goal").to_owned(),
                        steps,
                    )
                };
                if template_steps.is_empty() {
                    return Err(STALE.into());
                }
                let runs = list(doc, "runs");
                if runs.len() > 10 {
                    return Err(INVALID.into());
                }
                let next_id = runs
                    .iter()
                    .filter_map(|run| run["id"].as_u64())
                    .fold(doc["runSeq"].as_u64().unwrap_or_default(), u64::max)
                    .checked_add(1)
                    .ok_or(INVALID)?;
                let new_run = json!({
                        "id": next_id,
                        "template": template_name,
                        "v": version,
                        "goal": goal,
                        "subject": subject,
                        "status": "En cours",
                        "finishedAt": null,
                        "steps": template_steps,
                        "before": null,
                        "after": null,
                        "notes": []
                });
                if runs.len() == 10 {
                    let old = runs.iter().rfind(|r| r["status"] == "Terminée").ok_or(
                        "Dix suivis en cours. Terminez un suivi avant d’en démarrer un autre.",
                    )?;
                    let preview = format!(
                        "Dix suivis enregistrés. Pour ouvrir « {} », le suivi clôturé « {} » et son compte rendu seront supprimés. Annulez pour en copier le bilan avant de continuer.",
                        run_label(&new_run), run_label(old)
                    );
                    pending = Some((
                        "deskProcedureApply",
                        json!({"preview":preview,"newRun":new_run,"discard":old["id"]}),
                    ));
                } else {
                    message = start_run(doc, new_run)?;
                }
            }
            "deskProcedureFocus" => {
                let idx = key(input)?;
                let id = list(doc, "runs")
                    .get(idx)
                    .and_then(|r| r["id"].as_u64())
                    .ok_or(STALE)?;
                doc["activeRun"] = json!(id);
                message = "Suivi de procédure sélectionné.".into();
            }
            "deskProcedureStep" => {
                // Clé unique : run * 16 + étape (12 étapes maximum par modèle).
                let encoded = key(input)?;
                let ri = encoded / 16;
                let si = encoded % 16;
                if si >= 12 {
                    return Err(STALE.into());
                }
                let run = open_run(doc, Some(ri))?;
                let steps = run["steps"].as_array_mut().ok_or(STALE)?;
                let step = steps.get_mut(si).ok_or(STALE)?;
                let was_done = step["done"].as_bool().unwrap_or(false);
                step["done"] = json!(!was_done);
                step["at"] = if was_done { json!(null) } else { json!(now()) };
                message = if was_done {
                    "Étape rouverte.".into()
                } else {
                    "Étape marquée faite.".into()
                };
            }
            "deskProcedureNote" => {
                let expected = if field(input, "key").is_empty() {
                    None
                } else {
                    Some(key(input)?)
                };
                let text = limited(input, "note", 800)?;
                let phase = match field(input, "phase") {
                    "diagnostic" => "Diagnostic",
                    "intervention" => "Intervention",
                    "controle" => "Contrôle",
                    _ => return Err(STALE.into()),
                };
                let run = open_run(doc, expected)?;
                if run["notes"].is_null() {
                    run["notes"] = json!([]);
                }
                let notes = run["notes"].as_array_mut().ok_or(INVALID)?;
                if notes.len() >= 20 {
                    return Err("Maximum 20 notes pour ce suivi.".into());
                }
                notes.push(json!({"at":now(),"phase":phase,"note":text}));
                message = "Note ajoutée au suivi de procédure.".into();
            }
            "deskProcedureBefore" | "deskProcedureAfter" => {
                let row = self
                    .detail
                    .as_ref()
                    .filter(|_| self.recovery_object().is_some() && self.tab == "search")
                    .ok_or(STALE)?;
                if self.desk.doc != *doc {
                    return Err("Le dossier a changé. Vérifiez le suivi sélectionné dans Espace local → Procédures avant de relire la fiche.".into());
                }
                let point = capture_constat(row, doc, index);
                let run = open_run(doc, None)?;
                let (key, label) = if op == "deskProcedureBefore" {
                    if !run["after"].is_null() {
                        return Err("Un constat après est déjà enregistré sur ce suivi. Démarrez un nouveau suivi pour un autre constat initial.".into());
                    }
                    ("before", "avant")
                } else {
                    if run["before"].is_null() {
                        return Err("Enregistrez d’abord un constat avant sur la fiche relue avant le constat après.".into());
                    }
                    ("after", "après")
                };
                if !crate::directory::group_lifecycle::guid(field(&point, "id"))
                    || (!run["before"].is_null() && !same_object(&run["before"], &point))
                {
                    return Err(
                        "Les constats du suivi doivent porter sur la même identité (GUID).".into(),
                    );
                }
                if !run[key].is_null() {
                    let preview = format!(
                        "{} · remplacer le constat {label} du {} par la nouvelle lecture de « {} » ? L’ancien constat sera supprimé.",
                        run_label(run), formats::at_plain(&run[key]["at"]), field(&point, "name")
                    );
                    pending = Some((
                        "deskProcedureApply",
                        json!({"preview":preview,"runId":run["id"],"replace":key,"point":point}),
                    ));
                } else {
                    run[key] = point;
                    message = format!("{} · constat {label} enregistré.", run_label(run));
                }
            }
            "deskProcedureFinish" => {
                let run = open_run(doc, Some(key(input)?))?;
                let steps = list(run, "steps");
                if steps.is_empty() || steps.iter().any(|s| s["done"] != true) {
                    return Err("Toutes les étapes doivent être faites avant de terminer.".into());
                }
                run["status"] = json!("Terminée");
                run["finishedAt"] = json!(now());
                message =
                    "Procédure terminée. Le suivi et son compte rendu restent dans le dossier."
                        .into();
            }
            _ => return Err(STALE.into()),
        }
        Ok((pending.is_none(), message, pending))
    }
}
pub(super) fn report(doc: &Value) -> String {
    let mut text = String::new();
    let mut seen = BTreeMap::new();
    for item in list(doc, "ticket").iter().rev() {
        let _ = write!(text, "{} · ", date(&item["at"]));
        if item["note"].is_string() {
            let _ = writeln!(text, "{} · {}", field(item, "phase"), field(item, "note"));
        } else {
            let _ = writeln!(text, "{} · {}", field(item, "name"), field(item, "dn"));
            let old: Option<&Value> = seen.insert(field(item, "id"), item);
            for (key, label) in [
                ("enabled", "Actif"),
                ("locked", "Verrouillé"),
                ("pwdExpired", "Mot de passe expiré"),
                ("groups", "Groupes visibles"),
                ("partial", "Liste partielle"),
                ("observations", "Postes rapprochés"),
            ] {
                let status = |v: &Value| match v.as_bool() {
                    Some(true) => "oui".into(),
                    Some(false) => "non".into(),
                    _ if v.is_u64() => v.to_string(),
                    _ => "inconnu".into(),
                };
                let diff = old
                    .filter(|prior| prior[key] != item[key])
                    .map(|prior| format!("{} → ", status(&prior[key])))
                    .unwrap_or_default();
                if item[key].is_boolean() || item[key].is_number() || !diff.is_empty() {
                    let _ = writeln!(text, "  {label} · {diff}{}", status(&item[key]));
                }
            }
        }
    }
    let procedures = procedure_report(doc);
    if !procedures.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        let _ = writeln!(text, "Procédures guidées");
        text.push_str(&procedures);
    }
    text
}

fn write_constat_text(text: &mut String, title: &str, c: &Value) {
    if c.is_null() {
        let _ = writeln!(text, "{title} · non relevé");
        return;
    }
    let _ = writeln!(text, "{title} · {}", date(&c["at"]));
    let _ = writeln!(
        text,
        "  Objet · {} ({}) · {}",
        field(c, "name"),
        field(c, "account"),
        field(c, "dn")
    );
    let _ = writeln!(
        text,
        "  Actif · {} · Verrouillé · {} · Mot de passe expiré · {} · Groupes directs visibles · {} · Postes WAPT rapprochés · {}",
        value_label(&c["enabled"]),
        value_label(&c["locked"]),
        value_label(&c["pwdExpired"]),
        value_label(&c["groups"]),
        value_label(&c["observations"])
    );
    if !field(c, "primaryGroup").is_empty() {
        let _ = writeln!(text, "  Groupe principal · {}", field(c, "primaryGroup"));
    }
    if c["partial"] == true {
        let _ = writeln!(
            text,
            "  Attention · Liste de groupes partielle ou indisponible"
        );
    }
    let assigned = strings_joined(&c["assignments"]);
    if assigned != "aucune" {
        let _ = writeln!(text, "  Affectations déclarées · {assigned}");
    }
}

pub(super) fn run_report(run: &Value) -> String {
    let mut text = String::new();
    let steps = list(run, "steps");
    let done = steps.iter().filter(|s| s["done"] == true).count();
    let version = match run["v"].as_u64().unwrap_or_default() {
        0 => String::from("modèle inclus"),
        v => format!("v{v}"),
    };
    let _ = writeln!(
        text,
        "Procédure · {} · {version} · {} · {done}/{} étapes",
        field(run, "template"),
        field(run, "status"),
        steps.len()
    );
    if !field(run, "subject").is_empty() {
        let _ = writeln!(text, "Référence · {}", field(run, "subject"));
    }
    if !field(run, "goal").is_empty() {
        let _ = writeln!(text, "Objectif · {}", field(run, "goal"));
    }
    let _ = write!(text, "Début · {}", date(&run["at"]));
    if let Some(finished) = run["finishedAt"].as_i64() {
        let _ = write!(text, " · Fin · {}", date(&json!(finished)));
    }
    text.push('\n');
    for s in steps {
        let stamp = if s["done"] == true && s["at"].is_i64() {
            format!(" ({})", date(&s["at"]))
        } else {
            String::new()
        };
        let _ = writeln!(
            text,
            "  [{}] {} · {}{stamp}",
            if s["done"] == true { "x" } else { " " },
            field(s, "phase"),
            field(s, "title")
        );
    }
    write_constat_text(&mut text, "Constat avant", &run["before"]);
    write_constat_text(&mut text, "Constat après", &run["after"]);
    if let Some(diff) = constat_diff(&run["before"], &run["after"]) {
        let _ = writeln!(text, "Comparaison avant → après");
        if diff.state_changes.is_empty()
            && diff.groups_added.is_empty()
            && diff.groups_removed.is_empty()
        {
            if !diff.partial {
                let _ = writeln!(text, "  Aucun écart constaté sur les champs suivis.");
            }
        } else {
            for change in &diff.state_changes {
                let _ = writeln!(text, "  {change}");
            }
            if !diff.groups_added.is_empty() {
                let _ = writeln!(
                    text,
                    "  Groupes ajoutés · {}",
                    diff.groups_added.join(" ; ")
                );
            }
            if !diff.groups_removed.is_empty() {
                let _ = writeln!(
                    text,
                    "  Groupes retirés · {}",
                    diff.groups_removed.join(" ; ")
                );
            }
        }
        if diff.partial {
            let _ = writeln!(
                text,
                "  Liste de groupes partielle. Les appartenances directes ne sont pas comparées."
            );
        }
    }
    let notes = list(run, "notes");
    if !notes.is_empty() {
        let _ = writeln!(text, "Notes du suivi");
        for n in notes {
            let _ = writeln!(
                text,
                "  {} · {} · {}",
                date(&n["at"]),
                field(n, "phase"),
                field(n, "note")
            );
        }
    }
    text
}

pub(super) fn procedure_report(doc: &Value) -> String {
    list(doc, "runs")
        .iter()
        .rev()
        .map(run_report)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod assignment_tests {
    use super::*;
    #[test]
    fn choose_each_conflict_without_accepting_a_target_from_the_page() {
        let a = json!({"id":"a","kind":"user","account":"ancien"});
        let b = json!({"id":"b","kind":"user","account":"nouveau"});
        let c = json!({"id":"c","kind":"computer","name":"Pc1"});
        let d = json!({"id":"d","kind":"computer","name":"Pc2"});
        let doc = json!({"snapshots":[{"rows":[a,b,c,d]}],"links":[{"rows":[{"pc":c,"user":a},{"pc":d,"user":a}]}]});
        let mut plan = association_plan(&doc, "nouveau;Pc2\nnouveau;Pc1", "review").unwrap();
        assert_eq!(list(&plan, "conflicts").len(), 2);
        for bad in [
            json!({"op":"deskImportApply","choice0":"replace"}),
            json!({"op":"deskImportApply","choice0":"replace","choice1":"keep","pc":"X"}),
            json!({"op":"deskImportApply","choice0":"replace","choice1":"other"}),
        ] {
            assert!(resolve_conflicts(&mut plan.clone(), &bad).is_err());
        }
        resolve_conflicts(
            &mut plan,
            &json!({"op":"deskImportApply","choice0":"keep","choice1":"replace"}),
        )
        .unwrap();
        assert_eq!(plan["rows"][0]["user"], b);
        assert_eq!(plan["rows"][1]["user"], a);
    }
    #[test]
    fn conflicts_can_be_kept_replaced_and_removed_with_confirmation() {
        let a = json!({"id":"a","kind":"user","account":"ancien"});
        let b = json!({"id":"b","kind":"user","account":"nouveau"});
        let c = json!({"id":"c","kind":"computer","name":"Poste"});
        let mut doc =
            json!({"snapshots":[{"rows":[a,b,c]}],"links":[{"rows":[{"pc":c,"user":a}]}]});
        let keep = association_plan(&doc, "nouveau;Poste", "keep").unwrap();
        assert_eq!(keep["rows"][0]["user"], a);
        assert!(field(&keep, "preview").contains("Conflit"));
        let replace = association_plan(&doc, "nouveau;Poste", "replace").unwrap();
        assert_eq!(replace["rows"][0]["user"], b);
        let state = State::default();
        let index = Index::new(&[]);
        let input = json!({"op":"deskUnassign","key":"0"});
        let (modified, _, pending) = state
            .support_action(&mut doc, &input, None, &index)
            .unwrap();
        assert!(!modified);
        assert_eq!(doc["links"][0]["rows"][0]["user"], a);
        state
            .support_action(&mut doc, &json!({"op":"deskImportApply"}), pending, &index)
            .unwrap();
        assert_eq!(doc["links"][0]["rows"], json!([]));
        assert_eq!(doc["links"][1]["rows"][0]["user"], a);
        assert!(state
            .support_action(&mut doc, &input, None, &index)
            .is_err());
    }
}
