//! Une reprise ne transporte que des identités. Ni consigne d'écriture,
//! ni secret, ni formulaire, ni autorisation ne quittent la série active.
use super::*;

const SLOT: &str = "remainingAccounts";
const CHANGE: &str =
    "La liste de reprise a changé. Arrêtez la série et contrôlez les reçus avant de reprendre.";

fn identity(row: &Value) -> Result<Value, String> {
    let id = guid(row);
    if !crate::directory::group_lifecycle::guid(&id)
        || !matches!(field(row, "kind"), "user" | "computer")
        || ["name", "account", "dn"]
            .iter()
            .any(|k| field(row, k).is_empty())
    {
        return Err(STALE.into());
    }
    Ok(
        json!({"id":id,"kind":row["kind"],"dn":row["dn"],"name":row["name"],"account":row["account"]}),
    )
}
fn matched(list: &Reading, resume: &Value) -> Result<BTreeSet<String>, String> {
    let rows = resume["rows"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= LIMIT)
        .ok_or(STALE)?;
    if list.past || !list.warning.is_empty() {
        return Err("Actualisez le relevé et vérifiez qu’il est complet.".into());
    }
    let mut ids = BTreeSet::new();
    for target in rows {
        let id = guid(target);
        let mut found = list.rows.iter().filter(|row| guid(row) == id);
        if !ids.insert(id.clone())
            || found.next().and_then(|r| identity(r).ok()).as_ref() != Some(target)
            || found.next().is_some()
        {
            return Err("Compte absent, déplacé, renommé ou ambigu. Relisez le périmètre initial ou retirez la liste après vérification.".into());
        }
    }
    Ok(ids)
}
impl State {
    pub(crate) fn monitored(&self) -> bool {
        self.selection
            .series
            .as_ref()
            .is_some_and(|s| s.checkpoint.is_some())
    }
    pub(super) fn start_checkpoint(&mut self, query: &mut Read) -> Data {
        let series = self.selection.series.as_ref().ok_or(STALE)?;
        if series.checkpoint.is_some() || series.current().is_none() {
            return Err(STALE.into());
        }
        let (rev, mut doc) = desk::fetch(query)?;
        if !doc[SLOT].is_null() {
            return Err("Une liste de reprise existe déjà. Vérifiez-la depuis les résultats avant d’en conserver une autre.".into());
        }
        let rows: Vec<_> = series
            .items
            .iter()
            .filter(|(_, s)| s.active())
            .map(|(i, _)| identity(self.current_row(*i)?))
            .collect::<Result<_, String>>()?;
        let data =
            json!({"at":OffsetDateTime::now_utc().unix_timestamp_nanos().to_string(),"rows":rows});
        matched(self.current().ok_or(STALE)?, &data)?;
        doc[SLOT] = data.clone();
        desk::store(query, rev, &doc)?;
        self.selection.series.as_mut().ok_or(STALE)?.checkpoint = Some(data);
        Ok(json!({}))
    }
    // Retirer la cible avant tout envoi. En cas d'arrêt juste après cette
    // étape, il faut vérifier le reçu et la fiche, jamais rejouer la demande.
    pub(super) fn reserve_target(&mut self, i: usize, query: &mut Read) -> Result<(), String> {
        let Some(expected) = self
            .selection
            .series
            .as_ref()
            .and_then(|s| s.checkpoint.as_ref())
        else {
            return Ok(());
        };
        let (rev, mut doc) = desk::fetch(query)?;
        let target = identity(self.current_row(i)?)?;
        if &doc[SLOT] != expected || expected["rows"][0] != target {
            return Err(CHANGE.into());
        }
        let remaining = doc[SLOT]["rows"].as_array_mut().ok_or(STALE)?;
        remaining.remove(0);
        if remaining.is_empty() {
            doc[SLOT] = Value::Null;
        }
        desk::store(query, rev, &doc)?;
        self.selection.series.as_mut().ok_or(STALE)?.checkpoint = Some(doc[SLOT].take());
        Ok(())
    }
    pub(in crate::domenia) fn checkpoint_control(
        &mut self,
        input: &Value,
        query: &mut Read,
    ) -> Data {
        if self.tab != "search"
            || self.selection.in_series()
            || input.as_object().map(|o| o.len()) != Some(1)
        {
            return Err(STALE.into());
        }
        let op = field(input, "op");
        let (rev, mut doc) = desk::fetch(query)?;
        let stored = &doc[SLOT];
        if stored.is_null() {
            return Err("Aucune liste de comptes à reprendre dans ce profil.".into());
        }
        if op == "adCheckpointReview" {
            self.selection.saved = Some((rev, stored.clone()));
            return Ok(json!({}));
        }
        let (old, preview) = self.selection.saved.take().ok_or(STALE)?;
        if old != rev || preview != *stored {
            return Err(CHANGE.into());
        }
        let new_ids = match op {
            "adCheckpointRecall" => {
                let list = self.current().ok_or(STALE)?;
                self.live_branch(list.branch)?;
                Some(matched(list, stored)?)
            }
            "adCheckpointForget" => None,
            _ => return Err(STALE.into()),
        };
        doc[SLOT] = Value::Null;
        desk::store(query, rev, &doc)?;
        if let Some(ids) = new_ids {
            self.close();
            self.current_mut()?.filter = Filter::default();
            self.selection = Selection {
                ids,
                only: true,
                ..Selection::default()
            };
            Ok(
                json!({"message":"Sélection restaurée. Contrôlez vos reçus et choisissez l’intervention. Aucune opération relancée."}),
            )
        } else {
            Ok(
                json!({"message":"Liste de reprise retirée du profil actif. Les reçus sont conservés."}),
            )
        }
    }
    pub(in crate::domenia) fn checkpoint_panel(&self, out: &mut String, list: &Reading) {
        let Some((_, data)) = &self.selection.saved else {
            out.push_str(r#"<button class="outline ad-series ad-checkpoint" data-op="adCheckpointReview">Vérifier une reprise</button>"#);
            return;
        };
        out.push_str(r#"<section class="ad-series ad-checkpoint stack"><h3>Comptes restant à traiter</h3><p>Vérifiez les reçus de la dernière intervention. La reprise remplace la sélection et réinitialise les filtres locaux. La liste de reprise sera retirée. Aucune action n’est relancée.</p>"#);
        if let Some(rows) = data["rows"].as_array() {
            let _ = write!(
                out,
                "<details><summary>Vérifier les {} identités</summary><ul>",
                rows.len()
            );
            for r in rows.iter().take(LIMIT) {
                let _ = write!(
                    out,
                    "<li>{} · {}</li>",
                    e(field(r, "account")),
                    e(field(r, "dn"))
                );
            }
            out.push_str("</ul></details>");
        }
        match matched(list,data){
            Ok(_)=>out.push_str(r#"<button class="soft" data-op="adCheckpointRecall">Rétablir seulement la sélection</button>"#),
            Err(msg)=>{let _=write!(out,"<p>{}</p>",e(&msg));},
        }
        out.push_str(r#"<details><summary>Abandonner la reprise</summary><p>Les comptes restants ne seront plus proposés.</p><button class="danger" data-op="adCheckpointForget">Confirmer le retrait de cette liste</button></details></section>"#);
    }
}
