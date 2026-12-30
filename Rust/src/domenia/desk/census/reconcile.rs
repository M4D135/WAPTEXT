//! Les empreintes permettent de comparer deux relevés sans transporter les
//! fiches. Seuls les identifiants locaux servent à préparer les relectures.
use super::*;
use serde::{Deserialize, Serialize};
const BAD: &str = "Relevé de contrôle invalide ou incompatible. Utilisez deux recensements complets de la même branche.";
const ACTIVE: &str =
    "Une file de relecture existe déjà pour cette copie. Terminez-la ou arrêtez-la.";
const FORMAT: &str = "waptext-ad-index";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stamp {
    pub(super) unit: String,
    pub(super) content: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inventory {
    format: String,
    version: u8,
    pub(super) scope: String,
    pub(super) units: Vec<Stamp>,
}
fn digest(data: &[u8]) -> String {
    use ring::digest::{digest, SHA256};
    digest(&SHA256, data)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub(super) fn unit_key(unit: &Value) -> String {
    digest(
        json!([
            field(unit, "id").to_ascii_lowercase(),
            field(unit, "dn").to_lowercase()
        ])
        .to_string()
        .as_bytes(),
    )
}
pub(super) fn complete(snap: &Value) -> Result<Inventory, String> {
    let units = list(snap, "units");
    let rows = list(snap, "rows");
    let base = field(snap, "base");
    if snap["partial"] != false
        || base.is_empty()
        || units.is_empty()
        || units.len() > MAX_UNITS
        || !field(&units[0], "dn").eq_ignore_ascii_case(base)
        || !snap["rows"].is_array()
        || rows.len() > MAX_ITEMS
    {
        return Err(BAD.into());
    }
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    let mut groups = BTreeMap::new();
    for row in units.iter().chain(rows) {
        let id = field(row, "id");
        if !guid(id)
            || !ids.insert(id.to_ascii_lowercase())
            || !paths.insert(field(row, "dn").to_lowercase())
        {
            return Err(BAD.into());
        }
    }
    for unit in units {
        let dn = field(unit, "dn");
        if !within(dn, base) || !field(unit, "warning").is_empty() || unit["at"].as_i64().is_none()
        {
            return Err(BAD.into());
        }
        groups.insert(dn.to_lowercase(), Vec::new());
    }
    for row in units.iter().skip(1).chain(rows) {
        let parent = split_dn(field(row, "dn")).ok_or(BAD)?.1;
        if !groups.contains_key(&parent.to_lowercase()) {
            return Err(BAD.into());
        }
    }
    for row in rows {
        let parent = split_dn(field(row, "dn")).ok_or(BAD)?.1;
        let mut item = project(row);
        item.as_object_mut().ok_or(BAD)?.remove("lastLogonDays");
        groups
            .get_mut(&parent.to_lowercase())
            .ok_or(BAD)?
            .push(item.to_string());
    }
    let mut stamps = Vec::new();
    for unit in units {
        let mut objects = groups
            .remove(&field(unit, "dn").to_lowercase())
            .ok_or(BAD)?;
        if unit["count"].as_u64() != Some(objects.len() as u64) {
            return Err(BAD.into());
        }
        objects.sort_unstable();
        stamps.push(Stamp {
            unit: unit_key(unit),
            content: digest(objects.join("\n").as_bytes()),
        });
    }
    Ok(Inventory {
        format: FORMAT.into(),
        version: 1,
        scope: unit_key(&units[0]),
        units: stamps,
    })
}
fn export(snap: &Value) -> Result<String, String> {
    serde_json::to_string_pretty(&complete(snap)?).map_err(|_| BAD.into())
}
fn compare(snap: &Value, body: &str) -> Result<Vec<usize>, String> {
    if body.len() > 32 * 1024 {
        return Err(BAD.into());
    }
    let foreign: Inventory = serde_json::from_str(body).map_err(|_| BAD)?;
    let own = complete(snap)?;
    if foreign.format != FORMAT
        || foreign.version != 1
        || foreign.scope != own.scope
        || foreign.units.len() != own.units.len()
    {
        return Err(BAD.into());
    }
    let mut other = BTreeMap::new();
    for u in foreign.units {
        if u.content.len() != 64
            || !u
                .content
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            || other.insert(u.unit, u.content).is_some()
        {
            return Err(BAD.into());
        }
    }
    let mut diff = vec![];
    for (i, u) in own.units.iter().enumerate() {
        if other
            .get(&u.unit)
            .ok_or("Structure différente. Recensez de nouveau la branche avant de comparer.")?
            != &u.content
        {
            diff.push(i);
        }
    }
    Ok(diff)
}
pub(in crate::domenia::desk) fn due(doc: &Value) -> Vec<usize> {
    let ttl = limit(&doc["policy"], "hours", 24).clamp(1, 720) as i64 * 3600;
    let at = now();
    list(&doc["snapshots"][0], "units")
        .iter()
        .enumerate()
        .filter(|(_, u)| {
            !field(u, "warning").is_empty()
                || u["at"]
                    .as_i64()
                    .is_none_or(|t| t > at || at.saturating_sub(t) >= ttl)
        })
        .map(|(i, _)| i)
        .collect()
}
fn prepare(snap: &Value, indices: Vec<usize>) -> Data {
    if !snap["review"].is_null() {
        return Err(ACTIVE.into());
    }
    if indices.is_empty() {
        return Err("Aucune unité à relire.".into());
    }
    let mut preview=format!("Préparer la relecture de {} unité(s) ? Lancez puis confirmez les relectures individuellement ou par lot de huit au maximum. La file reste sur ce poste avec la copie. Aucune donnée externe ne remplacera les fiches.",indices.len());
    let mut pending = Vec::new();
    for i in indices {
        let u = list(snap, "units").get(i).ok_or(STALE)?;
        let _ = write!(preview, "\n{}", field(u, "dn"));
        pending.push(unit_key(u));
    }
    Ok(
        json!({"review":{"version":1,"scope":unit_key(&snap["units"][0]),"total":pending.len(),"pending":pending},"preview":preview}),
    )
}
pub(super) fn next(snap: &Value) -> Result<usize, String> {
    let review = &snap["review"];
    let pending = list(review, "pending");
    let units = list(snap, "units");
    if review["version"] != 1
        || review["scope"] != unit_key(&snap["units"][0])
        || pending.is_empty()
        || pending.len() > units.len()
        || units.len() > MAX_UNITS
    {
        return Err(STALE.into());
    }
    units
        .iter()
        .position(|u| pending[0] == unit_key(u))
        .ok_or_else(|| STALE.into())
}
pub(super) fn stage(plan: &mut Value) -> Result<(), String> {
    let item = &mut plan["item"];
    next(item)?;
    let queue = item["review"]["pending"].as_array_mut().ok_or(STALE)?;
    queue.remove(0);
    let remaining = queue.len();
    if remaining == 0 {
        item.as_object_mut().ok_or(STALE)?.remove("review");
    }
    if list(item, "units")
        .iter()
        .all(|u| u["at"].is_number() && field(u, "warning").is_empty())
    {
        item["partial"] = json!(false);
        if complete(item).is_err() {
            item["partial"] = json!(true);
        }
    }
    plan["preview"] = json!(format!(
        "{}\nAprès validation, {remaining} unité(s) resteront à relire.",
        field(plan, "preview")
    ));
    Ok(())
}
impl State {
    pub(in crate::domenia::desk) fn review_action(
        &mut self,
        doc: &mut Value,
        op: &str,
        input: &Value,
        prior: Pending,
    ) -> Result<(bool, String, Pending), String> {
        if self.desk.family != "index" || !doc["census"].is_null() {
            return Err(STALE.into());
        }
        let snap = &doc["snapshots"][0];
        let count = list(snap, "units").len();
        if !(1..=MAX_UNITS).contains(&count) {
            return Err(STALE.into());
        }
        let pending = match op {
            "deskCensusExport" if input["key"] == "localSurvey" => {
                let body = shared::export_local(doc)?;
                Some((
                    "deskCensusExportSave",
                    json!({"body":body,"localSurvey":true,"preview":format!("Créer un relevé privé à partir des {count} unité(s) de la copie locale seule ? Le relevé précédent est incompatible. Ses observations sont exclues de ce fichier et restent conservées sur ce poste. Protégez le fichier hors du dossier portable.")}),
                ))
            }
            "deskCensusExport" if input["key"] == "survey" => {
                let body = shared::export(doc)?;
                Some((
                    "deskCensusExportSave",
                    json!({"body":body,"survey":true,"preview":format!("Créer un nouveau relevé privé de {count} unité(s) ? Chaque unité fournit deux empreintes, une date et le nombre d’objets. Les observations reçues peuvent être retransmises. Protégez ce fichier, hors du dossier portable.")}),
                ))
            }
            "deskCensusOpen" if input["key"] == "survey" => {
                if !snap["review"].is_null() {
                    return Err(ACTIVE.into());
                }
                let mut source = distribution::Source::select(bundle::pick_path()?);
                let plan = shared::plan(doc, source.observe()?)?;
                self.desk.survey = Some(source);
                Some(("deskCensusPlanApply", plan))
            }
            "deskCensusExport" => {
                let body = export(snap)?;
                Some((
                    "deskCensusExportSave",
                    json!({"body":body,"preview":format!("Créer un fichier privé de contrôle pour {count} unité(s) ? Il contient des empreintes sans fiche ni identifiant lisible. Conservez-le dans un dossier protégé séparé du logiciel.")}),
                ))
            }
            "deskCensusPlan" | "deskCensusOpen" => {
                if !snap["review"].is_null() {
                    return Err(ACTIVE.into());
                }
                let rows = if op == "deskCensusOpen" {
                    let body = crate::desktop::import(&bundle::pick_path()?)?;
                    let diff = compare(snap, &body)?;
                    if diff.is_empty() {
                        return Ok((
                            false,
                            "Les deux relevés concordent. Aucune relecture préparée.".into(),
                            None,
                        ));
                    }
                    diff
                } else if input["key"] == "all" {
                    (0..count).collect()
                } else if input["key"] == "survey" {
                    shared::differences(doc)?
                } else if input["key"] == "due" {
                    due(doc)
                } else {
                    return Err(STALE.into());
                };
                Some(("deskCensusPlanApply", prepare(snap, rows)?))
            }
            "deskCensusPlanApply" => {
                if !snap["review"].is_null() {
                    return Err(ACTIVE.into());
                }
                let mut plan = consume(prior, op)?;
                if plan["survey"].is_object() {
                    let source = self.desk.survey.take().ok_or(STALE)?;
                    source.verify()?;
                    doc["survey"] = plan["survey"].take();
                    doc["surveyAt"] = json!(now());
                    return Ok((true,"Relevé fusionné. Les fiches locales sont inchangées. Préparez la relecture des écarts ou exportez ce relevé.".into(),None));
                }
                doc["snapshots"][0]["review"] = plan["review"].take();
                next(&doc["snapshots"][0])?;
                return Ok((
                    true,
                    "File enregistrée. Lancez la première relecture depuis Hors connexion.".into(),
                    None,
                ));
            }
            "deskCensusStop" if snap["review"].is_object() => Some((
                "deskCensusStopApply",
                json!({"preview":"Arrêter la file de relecture de cette copie ? Les unités déjà actualisées et les autres copies restent disponibles."}),
            )),
            "deskCensusStopApply" => {
                consume(prior, op)?;
                doc["snapshots"][0]
                    .as_object_mut()
                    .ok_or(STALE)?
                    .remove("review");
                return Ok((true, "File arrêtée. Aucune fiche supprimée.".into(), None));
            }
            _ => return Err(STALE.into()),
        };
        Ok((false, String::new(), pending))
    }
}
pub(in crate::domenia::desk) fn save(doc: &Value, prior: Pending) -> Data {
    let plan = consume(prior, "deskCensusExportSave")?;
    let body = if plan["localSurvey"] == true {
        shared::export_local(doc)?
    } else if plan["survey"] == true {
        shared::export(doc)?
    } else {
        export(&doc["snapshots"][0])?
    };
    if plan["body"] != body {
        return Err(STALE.into());
    }
    let receipt = crate::desktop::export_config("indexJson", body.as_bytes())?;
    Ok(json!({"exportReceipt":receipt}))
}
pub(super) fn render(s: &mut String, doc: &Value) {
    let snap = &doc["snapshots"][0];
    let units = list(snap, "units");
    if units.is_empty() {
        return;
    }
    s.push_str(r#"<section class="ad-census stack">"#);
    if snap["review"].is_object() {
        let review = &snap["review"];
        if let Ok(i) = next(snap) {
            let left = list(review, "pending").len();
            let _ = write!(
                s,
                r#"<div class="between"><strong>Relecture · {left} sur {} en attente</strong><button class="soft" data-op="deskCensusNext">Relire la prochaine unité</button></div><code>{}</code>"#,
                review["total"].as_u64().unwrap_or_default(),
                e(field(&units[i], "dn"))
            );
            if left > 1 {
                let _ = write!(
                    s,
                    r#"<div><button class="outline" data-op="deskCensusNext" data-key="batch">Relire {} unités ensemble</button><small> Un seul aperçu. La moindre lecture incomplète conserve le lot entier en attente.</small></div>"#,
                    left.min(WINDOW)
                );
            }
        } else {
            s.push_str(
                "<p>File incompatible avec cette copie. Préparez une nouvelle relecture.</p>",
            );
        }
        s.push_str(r#"<div><button class="outline" data-op="deskCensusStop">Arrêter la file</button></div>"#);
    } else {
        let stale = due(doc).len();
        let _ = write!(
            s,
            r#"<details{}><summary>Synchroniser la copie · {stale} unité(s) à relire sur {}</summary><div class="actions"><button class="soft" data-op="deskCensusPlan" data-key="all">Toutes les unités</button>"#,
            if snap["partial"] == false && shared::blocked(doc) {
                " open"
            } else {
                ""
            },
            units.len()
        );
        if stale > 0 {
            s.push_str(r#"<button class="outline" data-op="deskCensusPlan" data-key="due">Partielles ou périmées</button>"#);
        }
        s.push_str("</div>");
        if snap["partial"] == false {
            shared::render(s, doc);
            s.push_str(r#"<p>Comparez les empreintes des mêmes unités entre consoles. Le fichier privé ne fournit aucune fiche. Les écarts proposent une relecture avec votre compte.</p><div class="actions"><button class="outline" data-op="deskCensusExport">Préparer le fichier de contrôle</button><button class="outline" data-op="deskCensusOpen">Comparer un fichier</button></div>"#);
        }
        s.push_str("</details>");
    }
    s.push_str("</section>");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Value {
        let base = "OU=Exemple,DC=demo,DC=invalid";
        let sub = format!("OU=Annexe,{base}");
        let guid = |n: u8| format!("{n:08x}-3333-4444-8555-666666666666");
        let account = |n: u8, dn: &str| json!({"dn":format!("CN=Personne{n},{dn}"),"id":guid(n),"name":format!("Personne{n}"),"kind":"user","changed":"20260102","lastLogonDays":5});
        json!({"base":base,"partial":false,
          "units":[{"id":guid(1),"dn":base,"count":2,"at":now()},{"id":guid(2),"dn":sub,"count":1,"at":now()-7200}],
          "rows":[account(3,base),account(4,base),account(5,&sub)]})
    }
    #[test]
    fn merge_uses_the_newest_unit_observation_with_no_identity_or_clock_override() {
        let mut local = sample();
        let start = now() - 200;
        local["units"][0]["at"] = json!(start);
        local["units"][1]["at"] = json!(start - 20);
        let doc = json!({"snapshots":[local]});
        let mut remote = doc.clone();
        let snap = &mut remote["snapshots"][0];
        snap["units"][0]["at"] = json!(start - 50);
        snap["units"][1]["at"] = json!(start + 50);
        snap["rows"][0]["changed"] = json!("20260503");
        snap["rows"][2]["changed"] = json!("20260301");
        let body = shared::export(&remote).unwrap();
        for word in [
            "Exemple",
            "OU=",
            "Personne",
            "20260102",
            "00000003-3333-4444-8555-666666666666",
            "user",
        ] {
            assert!(!body.contains(word));
        }
        let mut plan = shared::plan(&doc, &body).unwrap();
        assert!(field(&plan, "preview").contains("1 observations"));
        let mut merged = doc.clone();
        merged["survey"] = plan["survey"].take();
        assert_eq!(shared::differences(&merged).unwrap(), vec![1]);
        let result = shared::export(&merged).unwrap();
        assert_eq!(
            shared::plan(&merged, &result).unwrap()["survey"],
            merged["survey"]
        );
        assert_eq!(merged["snapshots"], doc["snapshots"]);
        merged["snapshots"][0]["units"][1]["at"] = json!(start + 60);
        assert!(shared::differences(&merged).unwrap().is_empty());
        // L’égalité ne doit pas introduire silencieusement les données reçues.
        merged["snapshots"][0]["units"][1]["at"] = json!(start + 50);
        assert!(shared::differences(&merged).unwrap().is_empty());
        let mut data: Value = serde_json::from_str(&body).unwrap();
        data["units"][1]["at"] = json!(now() + 600);
        assert!(shared::plan(&doc, &data.to_string()).is_err());
        data["units"][1]["at"] = json!(start);
        data["units"][1]["name"] = json!("NOM");
        assert!(shared::plan(&doc, &data.to_string()).is_err());
        data["units"][1] = data["units"][0].clone();
        assert!(shared::plan(&doc, &data.to_string()).is_err());
        assert!(shared::plan(&doc, &"a".repeat(32769)).is_err());
    }
    #[test]
    fn incompatible_saved_survey_never_claims_convergence_or_exports_a_false_merge() {
        let fresh = json!({"snapshots":[sample()]});
        let local = shared::export(&fresh).unwrap();
        let mut previous: Value = serde_json::from_str(&local).unwrap();
        previous["units"][0]["at"] = json!(now() + 10);
        previous["units"][0]["content"] = json!("f".repeat(64));
        for reason in ["structure", "date", "format"] {
            let mut doc = fresh.clone();
            doc["surveyAt"] = json!(now());
            doc["survey"] = previous.clone();
            match reason {
                "structure" => doc["survey"]["units"][1]["unit"] = json!("e".repeat(64)),
                "date" => doc["survey"]["units"][1]["at"] = json!(now() + 600),
                _ => doc["survey"]["version"] = json!(0),
            }
            let mut html = String::new();
            render(&mut html, &doc);
            assert!(html.contains("Relevé précédent incompatible"));
            assert_eq!(html.matches("<details open>").count(), 2, "{reason}");
            assert!(html.contains("Préparer le relevé local seul"));
            assert!(!html.contains("Préparer le relevé fusionné"));
            assert!(!html.contains("0 unité(s) en écart"));
            assert!(shared::differences(&doc).is_err());
            assert!(shared::export(&doc).is_err());
            assert_eq!(shared::export_local(&doc).unwrap(), local);
            let plan = shared::plan(&doc, &local).unwrap();
            assert!(field(&plan, "preview").contains("remplacera le relevé précédent"));
            doc["survey"] = plan["survey"].clone();
            assert_eq!(shared::export(&doc).unwrap(), local);
            assert!(shared::export_local(&doc).is_err());
            assert!(shared::differences(&doc).unwrap().is_empty());
        }
    }
    #[test]
    fn shared_survey_never_trusts_foreign_units_or_incomplete_scopes() {
        let mut doc = json!({"snapshots":[sample()]});
        let text = shared::export(&doc).unwrap();
        let mut html = String::new();
        render(&mut html, &doc);
        assert!(html.contains("Fusionner les relevés"));
        doc["snapshots"][0]["units"][1]["id"] = json!("12121212-3333-4444-8555-666666666666");
        assert!(shared::plan(&doc, &text).is_err());
        doc["snapshots"][0]["partial"] = json!(true);
        assert!(shared::export(&doc).is_err());
    }
    #[test]
    fn foreign_scope_and_missing_or_duplicate_stamps_cannot_queue_a_read() {
        let doc = json!({"snapshots":[sample()]});
        let body = shared::export(&doc).unwrap();
        let data: Value = serde_json::from_str(&body).unwrap();
        let mut other = data.clone();
        other["scope"] = data["units"][1]["unit"].clone();
        assert!(shared::plan(&doc, &other.to_string()).is_err());
        other["scope"] = data["scope"].clone();
        other["units"][1] = data["units"][0].clone();
        assert!(shared::plan(&doc, &other.to_string()).is_err());
        other["units"].as_array_mut().unwrap().pop();
        assert!(shared::plan(&doc, &other.to_string()).is_err());
        let mut foreign = doc.clone();
        foreign["snapshots"][0]["units"][0]["id"] = json!("12121212-3333-4444-8555-666666666666");
        assert!(shared::plan(&foreign, &body).is_err());
        let mut invalid = data.clone();
        invalid["units"][1]["at"] = json!(0);
        assert!(shared::plan(&doc, &invalid.to_string()).is_err());
        invalid["units"][1]["at"] = json!(now() + 1210);
        assert!(shared::plan(&doc, &invalid.to_string()).is_err());
        invalid["units"][1]["at"] = json!(now());
        invalid["units"][1]["count"] = json!(2);
        assert!(shared::plan(&doc, &invalid.to_string()).is_err());
    }
    #[test]
    fn changed_shared_file_is_rejected_at_confirmation_before_any_local_change() {
        use std::{fs, io::Write};
        let mut doc = json!({"snapshots":[sample()]});
        let initial = doc.clone();
        let body = shared::export(&doc).unwrap();
        let path = std::env::temp_dir().join(format!(
            "waptext-sim-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut f = fs::File::create_new(&path).unwrap();
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = fs::remove_file(&self.0);
            }
        }
        let temporary = Temp(path.clone());
        f.write_all(body.as_bytes()).unwrap();
        drop(f);
        let mut source = distribution::Source::select(path);
        let plan = shared::plan(&doc, source.observe().unwrap()).unwrap();
        fs::write(&temporary.0, "{}").unwrap();
        let mut state = State::default();
        state.desk.family = "index";
        state.desk.survey = Some(source);
        let result = state.review_action(
            &mut doc,
            "deskCensusPlanApply",
            &json!({}),
            Some(("deskCensusPlanApply", plan)),
        );
        assert!(result.is_err());
        assert_eq!(doc, initial);
        assert!(state.desk.survey.is_none());
    }
    #[test]
    fn manifest_has_no_clear_identity_and_ignores_row_order_and_aging() {
        let local = sample();
        let body = export(&local).unwrap();
        for word in [
            "Exemple",
            "OU=",
            "Personne",
            "20260102",
            "00000003-3333-4444-8555-666666666666",
            "user",
        ] {
            assert!(!body.contains(word));
        }
        let mut other = local.clone();
        other["rows"][0]["lastLogonDays"] = json!(7);
        other["rows"][1]["extra"] = json!("exclu");
        other["rows"].as_array_mut().unwrap().reverse();
        assert!(compare(&other, &body).unwrap().is_empty());
        other["rows"][0]["changed"] = json!("20260503");
        assert_eq!(compare(&other, &body).unwrap(), vec![1]);
        let d = json!({"policy":{"hours":1},"snapshots":[local]});
        assert_eq!(due(&d), vec![1]);
    }
    #[test]
    fn reject_unknown_schema_replayed_unit_duplicate_partial_and_wrong_scope() {
        let snap = sample();
        let body = export(&snap).unwrap();
        let parsed: Value = serde_json::from_str(&body).unwrap();
        let mut changed = parsed.clone();
        changed["units"][1] = parsed["units"][0].clone();
        assert!(compare(&snap, &changed.to_string()).is_err());
        for (k, v) in [
            ("version", json!(2)),
            ("scope", json!("bad")),
            ("command", json!("noop")),
        ] {
            let mut bad = parsed.clone();
            bad[k] = v;
            assert!(compare(&snap, &bad.to_string()).is_err());
        }
        let mut bad = snap.clone();
        bad["partial"] = json!(true);
        assert!(export(&bad).is_err());
        bad = snap.clone();
        bad["units"][1]["id"] = json!("12121212-3333-4444-8555-666666666666");
        assert!(compare(&bad, &body).is_err());
        bad = snap.clone();
        bad["rows"][0]["dn"] = json!("CN=Objet,DC=ailleurs,DC=invalid");
        assert!(export(&bad).is_err());
        let plan = prepare(&snap, vec![1]).unwrap();
        bad = snap;
        bad["review"] = plan["review"].clone();
        assert_eq!(next(&bad).unwrap(), 1);
        bad["review"]["version"] = json!(2);
        assert!(next(&bad).is_err());
        bad["review"]["version"] = json!(1);
        bad["units"][0]["id"] = json!("12121212-3333-4444-8555-666666666666");
        assert!(next(&bad).is_err());
    }
}
