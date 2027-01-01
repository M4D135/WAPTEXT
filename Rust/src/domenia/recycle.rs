//! Corbeille de l’annuaire. La liste se lit à la demande. La restauration passe par le
//! même aperçu et la même confirmation que les autres écritures, un objet à la fois.
use super::*;
use crate::{directory::recycle as native, feuille::{self, Sheet}, studio::escape as e};

const PICK: &str = "Choisissez l’unité de destination, puis l’objet à restaurer.";
const LOST: &str = "L’ancienne unité est supprimée, hors du périmètre ou non relue. Choisissez une autre destination.";

#[derive(Default)]
pub(super) struct Bin {
    kind: String,
    text: String,
    at: String,
    data: Option<Value>,
    /// Dernier objet revenu, pour ouvrir sa fiche.
    back: Option<Value>,
}

fn class(kind: &str) -> &'static str {
    match kind {
        "user" => "Utilisateur",
        "computer" => "Poste",
        "group" => "Groupe",
        _ => "Unité",
    }
}
/// Pourquoi une ligne ne se restaure pas ici.
fn refusal(row: &Value) -> Option<&'static str> {
    if row["guarded"] == true {
        Some("Objet protégé par Active Directory")
    } else if field(row, "name").is_empty() || field(row, "account").is_empty() && row["kind"] != "ou" {
        Some("Identité incomplète")
    } else if row["twins"].as_u64().is_some_and(|n| n > 1) {
        Some("Plusieurs objets supprimés portent ce compte")
    } else {
        None
    }
}
fn object(row: &Value) -> Value {
    let kind = field(row, "kind");
    json!({"id":row["id"],"kind":kind,"name":row["name"],"account":row["account"],
        "state":native::state(kind, row["enabled"].as_bool())})
}

impl State {
    fn deleted_row(&self, id: &str) -> Option<&Value> {
        let rows = self.recycle.data.as_ref()?["rows"].as_array()?;
        rows.iter().find(|r| r["id"] == id && refusal(r).is_none())
    }
    fn restore_place(&self, row: &Value, choice: &str) -> Result<Value, String> {
        if choice.is_empty() {
            return match (field(row, "parentId"), row["lost"].is_null()) {
                (id, true) if !id.is_empty() => Ok(json!({"id":id,"dn":row["parent"]})),
                _ => Err(LOST.into()),
            };
        }
        let b = self.live_branch(choice.parse().map_err(|_| PICK)?)?;
        if !group_lifecycle::creatable(b) || !crate::directory::group_lifecycle::guid(&b.guid) {
            return Err(PICK.into());
        }
        Ok(json!({"id":b.guid,"dn":b.dn}))
    }
    pub(super) fn recycle_action(&mut self, op: &str, input: &Value, read: &mut Read) -> Result<(), String> {
        let fields = input.as_object().map_or(0, |o| o.len());
        self.tab = "recycle";
        match op {
            "adRecycle" if fields == 1 => (),
            "adRecycleRead" if fields == 3 => {
                let (kind, text) = (field(input, "kind"), field(input, "text").trim());
                let data = read(&json!({"action":"DirectoryRecycle","kind":kind,"text":text}))?;
                if !matches!(field(&data, "state"), "on" | "off" | "unknown") || !data["rows"].is_array() {
                    return Err(INVALID.into());
                }
                self.recycle = Bin {
                    kind: kind.into(),
                    text: text.into(),
                    at: stamp(),
                    data: Some(data),
                    back: None,
                };
            }
            "prepareRecycleRestore" if fields == 3 => {
                let row = self.deleted_row(field(input, "key")).ok_or(PICK)?.clone();
                let place = self.restore_place(&row, field(input, "destination"))?;
                let request = crate::directory::account_edit::preview(
                    json!({"action":"DirectoryEditInspect","operation":"recycleRestore","object":object(&row),"destination":place,"snapshot":null}),
                    read,
                )?;
                self.edit_plan = Some(account_edit::Draft::single(request, self.branch));
            }
            _ => return Err(STALE.into()),
        }
        Ok(())
    }
    /// La ligne et la destination sont celles de l’aperçu, relues au moment de confirmer.
    pub(super) fn restorable(&self, request: &Value) -> bool {
        let (o, d) = (&request["object"], &request["destination"]);
        self.deleted_row(field(o, "id")).is_some_and(|row| {
            object(row) == *o
                && (self.restore_place(row, "").is_ok_and(|p| p == *d)
                    || self.branches.iter().any(|b| {
                        group_lifecycle::creatable(b) && d["id"] == b.guid && d["dn"] == b.dn
                    }))
        })
    }
    pub(super) fn execute_restore(&mut self, input: &Value, read: &mut Read) -> Data {
        let plan = self.recovery_request(input)?;
        self.edit_plan = None;
        let receipt = intervention_receipt(read(&plan));
        let failed = receipt["refused"] == true;
        let verified = !failed && receipt["verified"] == true && receipt["id"] == plan["object"]["id"];
        let mut message = field(&receipt, "message").to_owned();
        if message.is_empty() || !failed && !verified && receipt["verified"] == true {
            message = "Identité ou résultat non confirmé. Contrôlez l’annuaire sans relancer la demande.".into();
        }
        // Une liste lue avant l’envoi ne prouve plus rien. Seul un résultat vérifié la garde.
        if verified {
            if let Some(rows) = self.recycle.data.as_mut().and_then(|d| d["rows"].as_array_mut()) {
                rows.retain(|r| r["id"] != plan["object"]["id"]);
            }
            self.recycle.back = Some(plan["object"].clone());
            if plan["object"]["kind"] == "ou" {
                message.push_str(" Actualisez l’unité de destination dans l’arborescence.");
            }
        } else {
            self.recycle.data = None;
            message.push_str(" Relisez la corbeille.");
        }
        Ok(json!({"verified":verified,"message":message,"failed":failed}))
    }

    /// Résultat dit dans la barre du bas, la liste étant plus bas dans la page.
    pub(super) fn recycle_said(&self) -> String {
        let Some(data) = &self.recycle.data else {
            return String::new();
        };
        match (field(data, "state"), data["rows"].as_array().map_or(0, Vec::len)) {
            ("on", 0) => "Aucun objet supprimé visible pour ces critères.".into(),
            ("on", n) => plural(n, "objet supprimé affiché.", "objets supprimés affichés."),
            _ => "Corbeille non activée ou non vérifiable.".into(),
        }
    }
    pub(super) fn recycle_panel(&self, out: &mut String) {
        let bin = &self.recycle;
        out.push_str(r#"<section class="card stack ad-recycle"><h2>Corbeille de l’annuaire</h2><p>Objets supprimés encore restaurables dans le périmètre ouvert. La lecture ne modifie rien.</p><form data-op="adRecycleRead" class="actions">"#);
        render::select(
            out,
            "kind",
            "Type d’objet",
            if bin.kind.is_empty() { "all" } else { &bin.kind },
            &[("all", "Tous"), ("user", "Utilisateurs"), ("computer", "Postes"), ("group", "Groupes"), ("ou", "Unités")],
        );
        let _ = write!(
            out,
            r#"<label class="field grow"><span>Nom ou compte contenant</span><input name="text" maxlength="64" value="{}" autocomplete="off"></label><button class="gradient" data-op="adRecycleRead">Lire la corbeille</button></form>"#,
            e(&bin.text)
        );
        if let Some(back) = bin.back.as_ref().filter(|b| b["kind"] != "ou") {
            let _ = write!(
                out,
                r#"<div class="actions"><button class="outline" data-op="openObject" data-key="{}:{}" title="Ouvrir la fiche de {name}">Ouvrir la fiche de {name}</button></div>"#,
                field(back, "kind"),
                e(field(back, "id")),
                name = e(field(back, "name"))
            );
        }
        if self.edit_plan.as_ref().is_some_and(|d| d.restores()) {
            self.edit_tools(out);
        }
        match &bin.data {
            Some(data) => self.recycle_rows(out, data),
            None => out.push_str("<p>Aucune lecture en cours. La liste vient du contrôleur utilisé par la console.</p>"),
        }
        out.push_str("</section>");
    }
    fn recycle_rows(&self, out: &mut String, data: &Value) {
        let _ = write!(out, r#"<p role="status" tabindex="-1">Lu le {}</p>"#, crate::formats::text(&self.recycle.at));
        match field(data, "state") {
            "off" => return out.push_str(r#"<div class="ws-alert">L’annuaire n’indique pas de corbeille activée. Aucune restauration possible depuis la console.</div>"#),
            "unknown" => return out.push_str(r#"<div class="ws-alert">L’activation de la corbeille n’est pas lisible avec ce compte. La liste n’est pas affichée et aucune restauration n’est possible.</div>"#),
            _ => (),
        }
        if data["partial"] == true {
            out.push_str(r#"<div class="ws-alert">Liste partielle. Les suppressions les plus récentes sont affichées, 200 au plus. Précisez le type ou le nom.</div>"#);
        }
        if let Some(n) = data["outside"].as_u64().filter(|n| *n > 0) {
            let what = if n == 1 { "objet hors du périmètre ou d’origine inconnue, non affiché" } else { "objets hors du périmètre ou d’origine inconnue, non affichés" };
            let _ = write!(out, "<p>{n} {what}.</p>");
        }
        let rows = data["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
        if rows.is_empty() {
            return out.push_str("<p>Aucun objet supprimé visible pour ces critères. Un droit de lecture manquant donne le même résultat.</p>");
        }
        // La destination part avec la ligne choisie : la liste reste dans le même formulaire. Lui ne porte pas
        // l’opération : la liste se lit et se trie encore quand la restauration est coupée ou en lecture seule.
        out.push_str(r#"<form class="stack"><div class="stack ad-recycle-restore"><div class="actions"><label class="field grow"><span>Destination</span><select name="destination"><option value="">Ancienne unité de l’objet</option>"#);
        for (i, b) in self.branches.iter().enumerate().filter(|(_, b)| group_lifecycle::creatable(b)) {
            let _ = write!(out, r#"<option value="{i}" title="{}">{}</option>"#, e(&b.dn), e(&b.name));
        }
        out.push_str(r#"</select></label></div><small>Choisissez la destination, puis l’objet. Une seule restauration à la fois. Une unité absente de la liste se charge en l’ouvrant dans l’arborescence.</small></div>"#);
        let titles = [("name", "Objet"), ("restore", "Restauration"), ("kind", "Type"), ("was", "Avant suppression"), ("account", "Compte"), ("place", "Ancienne unité"), ("deleted", "Supprimé")];
        let mut sheet = Sheet::new("ad-corbeille", "Objets supprimés", &titles).scope(format!("{}/{}", self.recycle.kind, self.recycle.text)).wrap();
        for (n, r) in rows.iter().enumerate() {
            let name = field(r, "name");
            let restore = match refusal(r) {
                Some(why) => json!(why),
                None => feuille::command("prepareRecycleRestore", field(r, "id"), "Restaurer…", &format!("Préparer la restauration de {name}")),
            };
            let was = match r["enabled"].as_bool() {
                Some(true) => "Actif",
                Some(false) => "Désactivé",
                None => "",
            };
            // Le chemin d’un objet rangé dans cette unité donne celui de l’unité.
            let place = facts::place(&format!("CN=objet,{}", field(r, "parent")));
            let place = match r["lost"].as_str() {
                Some(lost) => format!("{lost} · Unité supprimée, était dans {place}"),
                None if r["parentId"].is_null() => format!("{place} · Identité non relue"),
                None => place,
            };
            let deleted = r["deleted"].as_str().map_or(Value::Null, feuille::date);
            sheet.row(n, Value::Null, false, vec![json!(name), restore, json!(class(field(r, "kind"))), json!(was), json!(field(r, "account")), feuille::hinted(&place, field(r, "parent")), deleted]);
        }
        sheet.write(out);
        out.push_str("</form>");
    }
}
