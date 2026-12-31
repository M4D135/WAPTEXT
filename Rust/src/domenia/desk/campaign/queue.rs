//! La campagne de tête conserve la forme des anciennes copies. Ses autres
//! campagnes sont à plat, sous une seule clé, et suivent la même purge.
use super::*;
const MAX: usize = 6;
fn validate(c: &Value) -> Result<(), String> {
    let n = list(c, "rows").len();
    if !(1..=2000).contains(&n)
        || (!c["results"].is_null() && !c["results"].is_array())
        || list(c, "results").len() > n
    {
        return Err(INVALID.into());
    }
    Ok(())
}
fn split(c: &mut Value) -> Result<Vec<Value>, String> {
    validate(c)?;
    let queued = c.as_object_mut().ok_or(INVALID)?.remove("paused");
    match queued {
        None => Ok(Vec::new()),
        Some(Value::Array(entries)) if entries.len() < MAX => {
            for item in &entries {
                validate(item)?;
                if item.get("paused").is_some() {
                    return Err(INVALID.into());
                }
            }
            Ok(entries)
        }
        _ => Err(INVALID.into()),
    }
}
pub(in crate::domenia::desk) fn start(doc: &mut Value, mut next: Value) -> Result<String, String> {
    validate(&next)?;
    let current = &doc["campaign"];
    if current.is_null() {
        doc["campaign"] = next;
        return Ok("Cibles figées. Aucune lecture lancée.".into());
    }
    let mut previous = current.clone();
    let mut paused = split(&mut previous)?;
    if paused.len() + 1 >= MAX {
        return Err(format!("Les {MAX} campagnes sont occupées. Retirez une campagne dans Collecte avant d’en préparer une nouvelle."));
    }
    paused.insert(0, previous);
    next["paused"] = Value::Array(paused);
    doc["campaign"] = next;
    Ok(
        "Campagne précédente conservée. Les nouvelles cibles sont figées, sans lancer de lecture."
            .into(),
    )
}
fn title(c: &Value) -> String {
    let name = field(c, "title");
    if name.is_empty() {
        format!("Collecte du {}", formats::at_plain(&c["at"]))
    } else {
        name.into()
    }
}
fn heading(c: &Value) -> String {
    let name = field(c, "title");
    if name.is_empty() {
        format!("Collecte du {}", formats::at(&c["at"]))
    } else {
        e(name)
    }
}
fn base(c: &Value) -> &str {
    let name = field(c, "base");
    if name.is_empty() {
        "Racine du profil"
    } else {
        name
    }
}
pub(in crate::domenia::desk) fn action(
    doc: &mut Value,
    op: &str,
    input: &Value,
    prior: Pending,
    page: &mut usize,
) -> Result<(bool, String, Pending), String> {
    let current = &doc["campaign"];
    validate(current)?;
    if op == "deskCampaignPage" {
        *page = key(input)?.min(list(current, "rows").len().saturating_sub(1) / SIZE);
        return Ok((false, String::new(), None));
    }
    let mut active = current.clone();
    let mut paused = split(&mut active)?;
    let message = match op {
        "deskCampaignName" => {
            let name = limited(input, "title", 64)?;
            if name.chars().any(char::is_control)
                || paused.iter().any(|c| fold(&title(c)) == fold(&name))
            {
                return Err("Choisissez un titre distinct sur une seule ligne.".into());
            }
            active["title"] = json!(name);
            "Titre de campagne enregistré."
        }
        "deskCampaignSwitch" => {
            let n = key(input)?.checked_sub(1).ok_or(STALE)?;
            std::mem::swap(&mut active, paused.get_mut(n).ok_or(STALE)?);
            *page = list(&active, "results")
                .len()
                .min(list(&active, "rows").len() - 1)
                / SIZE;
            "Campagne reprise avec ses relevés enregistrés. Aucune lecture lancée."
        }
        "deskCampaignRemove" => {
            let n = key(input)?;
            let target = if n == 0 {
                &active
            } else {
                paused.get(n - 1).ok_or(STALE)?
            };
            let preview=format!("Retirer uniquement la campagne « {} » ?\n{}\n{} résultats sur {} cibles. Le retrait local est définitif. Les mesures d’entretien et les autres campagnes sont conservées.",title(target),base(target),list(target,"results").len(),list(target,"rows").len());
            return Ok((
                false,
                String::new(),
                Some(("deskCampaignRemoveApply", json!({"n":n,"preview":preview}))),
            ));
        }
        "deskCampaignRemoveApply" => {
            let plan = consume(prior, op)?;
            let n = plan["n"].as_u64().ok_or(STALE)? as usize;
            if n == 0 {
                *page = 0;
                if paused.is_empty() {
                    doc.as_object_mut().ok_or(STALE)?.remove("campaign");
                    return Ok((true, "Campagne retirée.".into(), None));
                }
                active = paused.remove(0);
            } else if n <= paused.len() {
                paused.remove(n - 1);
            } else {
                return Err(STALE.into());
            }
            "Campagne retirée. Aucune action dans l’annuaire."
        }
        _ => return Err(STALE.into()),
    };
    if !paused.is_empty() {
        active["paused"] = Value::Array(paused);
    }
    doc["campaign"] = active;
    Ok((true, message.into(), None))
}
pub(in crate::domenia::desk) fn names(s: &mut String, c: &Value) {
    let paused = list(c, "paused");
    let _ = write!(
        s,
        r#"<div class="between"><h3>{}</h3><span>{} / {MAX} campagnes locales</span></div><details><summary>Nommer ou retirer cette campagne</summary><form class="actions"><label class="field">Titre<input name="title" maxlength="64" required value="{}"></label><button class="soft" data-op="deskCampaignName">Enregistrer le titre</button></form>"#,
        heading(c),
        paused.len() + 1,
        e(field(c, "title"))
    );
    render::button(s, "deskCampaignRemove", 0, "Retirer cette campagne");
    s.push_str("</details>");
    if c["partial"] == true {
        s.push_str(r#"<p class="ws-alert">La recherche d’origine était partielle. Seules les cibles reçues sont incluses.</p>"#)
    }
    if paused.is_empty() {
        s.push_str(
            "<small>Préparer une autre collecte conserve celle-ci avec son avancement.</small>",
        );
        return;
    }
    s.push_str(r#"<details open><summary>Reprendre une autre campagne</summary><div class="ws-scroll"><table><thead><tr><th>Campagne</th><th>Périmètre</th><th>Relevés</th><th>À vérifier</th><th>Actions</th></tr></thead><tbody>"#);
    for (i, p) in paused.iter().enumerate() {
        let _ = write!(
            s,
            "<tr><td>{}</td><td>{}</td><td>{} / {}</td><td>{}</td><td>",
            heading(p),
            e(base(p)),
            list(p, "results").len(),
            list(p, "rows").len(),
            list(p, "results").iter().filter(|r| retry(r)).count()
        );
        render::button(s, "deskCampaignSwitch", i + 1, "Reprendre");
        render::button(s, "deskCampaignRemove", i + 1, "Retirer");
        s.push_str("</td></tr>");
    }
    s.push_str("</tbody></table></div></details>");
}
#[cfg(test)]
mod tests {
    use super::*;
    fn snap(n: usize) -> Value {
        json!({"title":format!("Zone {n}"),"rows":[{"id":n},{"id":n+50}],"results":[{"ok":true,"at":1}]})
    }
    #[test]
    fn switch_resumes_and_remove_requires_exact_native_plan() {
        let mut d = json!({"campaign":snap(1)});
        start(&mut d, snap(2)).unwrap();
        let mut page = 5;
        let arg = json!({"key":"1"});
        action(&mut d, "deskCampaignSwitch", &arg, None, &mut page).unwrap();
        assert_eq!(page, 0);
        assert_eq!(remaining(&d["campaign"]), 1);
        assert_eq!(d["campaign"]["rows"][0]["id"], 1);
        assert_eq!(d["campaign"]["paused"][0], snap(2));
        let (_, _, plan) = action(&mut d, "deskCampaignRemove", &arg, None, &mut page).unwrap();
        assert!(action(&mut d, "deskCampaignRemoveApply", &arg, None, &mut page).is_err());
        action(
            &mut d,
            "deskCampaignRemoveApply",
            &json!({"key":"0"}),
            plan,
            &mut page,
        )
        .unwrap();
        assert_eq!(d["campaign"], snap(1));
        assert!(action(&mut d, "deskCampaignSwitch", &arg, None, &mut page).is_err());
    }
    #[test]
    fn full_queue_does_not_evict_unfinished_campaigns() {
        let mut d = json!({});
        for i in 0..MAX {
            start(&mut d, snap(i)).unwrap();
        }
        let before = d.clone();
        assert!(start(&mut d, snap(MAX)).is_err());
        assert_eq!(d, before);
        let mut page = 0;
        assert!(action(
            &mut d,
            "deskCampaignName",
            &json!({"title":"ZONE 0"}),
            None,
            &mut page
        )
        .is_err());
        action(
            &mut d,
            "deskCampaignName",
            &json!({"title":"Postes"}),
            None,
            &mut page,
        )
        .unwrap();
        assert_eq!(d["campaign"]["title"], "Postes");
        for op in [
            "deskCampaignName",
            "deskCampaignRemove",
            "deskCampaignRemoveApply",
            "deskCampaignSwitch",
            "deskCampaignPage",
        ] {
            assert!(blocked(op, |k| k == "adCollect"));
            assert!(blocked(op, |k| k == "adDesk"));
        }
    }
}
