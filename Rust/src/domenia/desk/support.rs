use super::*;

// Une affectation déclarée est indépendante du dernier utilisateur observé.
// Les deux extrémités proviennent des copies AD. Un nom ambigu exige un GUID.
fn resolve<'a>(doc: &'a Value, kind: &str, key: &str) -> Result<&'a Value, String> {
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
fn association_plan(doc: &Value, lines: &str) -> Data {
    let mut proposed = BTreeMap::new();
    let mut preview = String::new();
    for line in lines.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let Some((person, pc)) = line.split_once(';') else {
            return Err("Format attendu sur chaque ligne · identifiant utilisateur puis point-virgule et poste.".into());
        };
        let person = resolve(doc, "user", person.trim())?;
        let pc = resolve(doc, "computer", pc.trim())?;
        let id = field(pc, "id");
        if proposed.contains_key(id) || proposed.len() >= 100 {
            return Err("Maximum 100 postes distincts. Un poste ne peut figurer deux fois.".into());
        }
        let old = list(&doc["links"][0], "rows")
            .iter()
            .find(|r| r["pc"]["id"] == id)
            .map(|r| field(&r["user"], "account"))
            .unwrap_or("—");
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
    Ok(json!({"rows":proposed.into_values().collect::<Vec<_>>(),"preview":preview}))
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
                pending = Some(("deskImportApply", association_plan(doc, &lines)?));
            }
            "deskUndo" => {
                let previous = list(doc, "links")
                    .get(key(input)?)
                    .filter(|_| key(input) != Ok(0))
                    .ok_or(STALE)?;
                let preview = format!(
                    "Rétablir les {} affectations du {} ? Cette version reste réversible.",
                    list(previous, "rows").len(),
                    date(&previous["at"])
                );
                pending = Some((
                    "deskImportApply",
                    json!({"rows":previous["rows"],"preview":preview}),
                ))
            }
            "deskImportApply" => {
                let mut item = consume(prior, op)?;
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
                point["groups"] = json!(list(row, "groups").len());
                point["partial"] = json!(row["groupsPartial"] == true);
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
    text
}
