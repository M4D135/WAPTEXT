//! Arrivée d’une personne : homonymes et unité relus, compte créé désactivé, mot de
//! passe dans la fenêtre Windows, groupes du modèle un par un, compte rendu.
//! La page n’envoie que le formulaire : unité, modèle et valeurs copiées restent ici.
use super::management::identity;
use super::wanted::{sync, Wanted};
use super::*;
use crate::clock::Instant;
use crate::{directory::arrival as native, studio::escape as e};
use std::time::Duration;

const NO_MODEL: &str = "Modèle introuvable ou résultat incomplet. Indiquez l’identifiant exact d’un compte du périmètre géré, ou laissez ce champ vide.";
const EXPIRED: &str = "Aperçu absent ou expiré. Vérifiez de nouveau avant de créer le compte.";
const TODO: &str = "À ajouter";
const FORM: [&str; 5] = ["given", "surname", "name", "account", "model"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Review,
    Created,
    Uncertain,
}

struct Field {
    key: &'static str,
    label: &'static str,
    value: String,
    kept: bool,
}

pub(super) struct Arrival {
    stage: Stage,
    request: Value,
    created: Instant,
    branch: usize,
    twins: Value,
    model: Option<String>,
    /// La liste des groupes du modèle a pu être lue en entier.
    whole: bool,
    fields: Vec<Field>,
    groups: Vec<Wanted>,
    id: String,
    /// Heure de la dernière saisie, puis si l’annuaire l’a confirmée.
    password: Option<(String, bool)>,
    log: Vec<(String, String)>,
}

impl Arrival {
    pub(super) fn dated(&self) -> (&Value, Instant) {
        (&self.request, self.created)
    }
    fn note(&mut self, text: impl Into<String>) {
        self.log.push((stamp(), text.into()));
    }
    fn object(&self) -> &Value {
        &self.request["object"]
    }
    fn count(&self, wanted: impl Fn(&Wanted) -> bool) -> usize {
        self.groups.iter().filter(|g| wanted(g)).count()
    }
    fn report(&self) -> String {
        let o = self.object();
        let mut out = String::from("Arrivée d’une personne\r\n");
        let mut line = |label: &str, value: &str| {
            let _ = write!(out, "{label} : {}\r\n", if value.is_empty() { "–" } else { value });
        };
        line("Compte", &format!("{} ({})", field(o, "name"), field(o, "account")));
        line("Nom de connexion", field(o, "upn"));
        line("Unité", field(o, "parent"));
        line("Homonymes vus avant création", &list_len(&self.twins).to_string());
        line("Modèle", self.model.as_deref().unwrap_or("Aucun"));
        out.push_str("\r\nValeurs copiées du modèle\r\n");
        for f in &self.fields {
            let value = match (f.value.is_empty(), f.kept) {
                (true, _) => "vide ou non lisible, non copiée",
                (_, false) => "non copiée",
                _ => f.value.as_str(),
            };
            let _ = write!(out, "- {} : {value}\r\n", f.label);
        }
        let password = self.password.as_ref().map(|(t, sure)| {
            format!("{} {}", if *sure { "défini le" } else { "résultat à contrôler, saisie du" }, formats(t))
        });
        let _ = write!(
            out,
            "\r\nProcédure\r\n1. Homonymes et unité : vérifiés\r\n2. Compte désactivé : {}\r\n3. Mot de passe : {}\r\n4. Groupes du modèle : {}\r\n",
            if self.stage == Stage::Created { "créé et relu" } else { "à contrôler dans l’unité" },
            password.as_deref().unwrap_or("à définir"),
            match (self.groups.len(), self.whole) {
                (0, true) => "aucun".into(),
                (0, false) => "liste non lue".into(),
                (n, whole) => format!("{n}{}", if whole { "" } else { ", liste incomplète" }),
            }
        );
        wanted::report(&mut out, &self.groups);
        out.push_str("5. Réactivation : à confirmer séparément depuis la fiche du compte\r\n\r\nSuivi\r\n");
        for (when, text) in &self.log {
            let _ = write!(out, "{} · {text}\r\n", formats(when));
        }
        out
    }
}
fn list_len(v: &Value) -> usize {
    v.as_array().map_or(0, Vec::len)
}
fn formats(when: &str) -> String {
    crate::formats::plain(when)
}

pub(super) fn handles(op: &str) -> bool {
    matches!(op, "prepareAccountCreate" | "accountCreate") || op.starts_with("arrival")
}

/// Fiche d’un utilisateur désigné par son identifiant exact.
pub(super) fn by_account(account: &str, missing: &str, read: &mut Read) -> Data {
    let (mut found, warning) = rows(
        read(&json!({"action":"DirectoryBrowse","op":"list","base":"","kind":"user","query":account,"prefix":false,"recursive":true}))?,
        "list",
        "",
    )?;
    found.retain(|r| field(r, "account").eq_ignore_ascii_case(account));
    if found.len() != 1 || !warning.is_empty() {
        return Err(missing.into());
    }
    let r = &found[0];
    let (mut card, _) = rows(
        read(&json!({"action":"DirectoryBrowse","op":"detail","kind":"user","id":r["id"],"dn":r["dn"]}))?,
        "detail",
        "",
    )?;
    if card.len() != 1 || identity(&card[0]) != identity(r) {
        return Err(REREAD.into());
    }
    Ok(card.remove(0))
}

impl State {
    pub(super) fn arrival_request(&self) -> Data {
        let a = self
            .arrival
            .as_ref()
            .filter(|a| {
                a.stage == Stage::Review
                    && self.tab == "search"
                    && a.branch == self.branch
                    && a.created.elapsed() < Duration::from_secs(120)
            })
            .ok_or(EXPIRED)?;
        let b = self.live_branch(self.branch)?;
        if !group_lifecycle::creatable(b) || group_lifecycle::parent(b) != field(a.object(), "parent") {
            return Err(EXPIRED.into());
        }
        native::question(&a.request)?;
        Ok(a.request.clone())
    }

    /// Un aperçu non confirmé ne suit pas une navigation. Le formulaire garde sa saisie.
    pub(super) fn arrival_unready(&mut self) -> bool {
        self.arrival.take_if(|a| a.stage == Stage::Review).is_some()
    }

    fn prepare_arrival(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        if self.arrival.as_ref().is_some_and(|a| a.stage != Stage::Review) {
            return Err("Terminez l’arrivée en cours avant d’en préparer une autre.".into());
        }
        self.arrival = None;
        let form = input.as_object().ok_or(STALE)?;
        if form.len() != FORM.len() + 1 || FORM.iter().any(|k| !input[*k].is_string()) {
            return Err(STALE.into());
        }
        let text = |k: &str| field(input, k).trim().to_string();
        self.arrival_form = json!(FORM.iter().map(|k| (*k, text(k))).collect::<BTreeMap<_, _>>());
        if self.tab != "search" {
            return Err(STALE.into());
        }
        let b = self.live_branch(self.branch)?;
        if !group_lifecycle::creatable(b) {
            return Err("Choisissez dans l’arbre l’unité qui recevra le compte.".into());
        }
        let (parent, parent_id) = (group_lifecycle::parent(b).to_string(), b.guid.clone());
        let (given, surname, account) = (text("given"), text("surname"), text("account"));
        let name = Some(text("name")).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{given} {surname}"));
        let model = match text("model") {
            m if m.is_empty() => None,
            m => {
                let login = relations::account(&m).filter(|_| m.chars().count() <= 64).ok_or(NO_MODEL)?;
                Some(by_account(&login, NO_MODEL, read)?)
            }
        };
        let card = model.as_ref().unwrap_or(&Value::Null);
        let fields: Vec<_> = model
            .iter()
            .flat_map(|_| native::copied())
            .map(|(key, label, _, max)| {
                let value = field(card, key).trim();
                // Une valeur que la création refuserait n’est pas coupée : elle n’est pas copiée.
                let value = if value.encode_utf16().count() <= max { value } else { "" };
                Field { key, label, value: value.into(), kept: !value.is_empty() }
            })
            .collect();
        let copied: serde_json::Map<_, _> =
            fields.iter().filter(|f| f.kept).map(|f| (f.key.to_string(), json!(f.value))).collect();
        let upn = format!("{account}@{}", native::suffix(field(card, "upn")));
        let (request, twins) = native::preview(
            json!({"action":"DirectoryArrivalInspect","operation":"accountCreate","object":{
                "kind":"user","id":"","name":name,"given":given,"surname":surname,"account":account,"upn":upn,
                "dn":format!("CN={name},{parent}"),"parent":parent,"parentId":parent_id,"twins":[],"fields":copied}}),
            read,
        )?;
        let groups = card["groups"].as_array().into_iter().flatten().filter_map(Value::as_str);
        self.arrival = Some(Arrival {
            stage: Stage::Review,
            request,
            created: Instant::now(),
            branch: self.branch,
            twins,
            whole: model.is_none() || card["groups"].is_array() && card["groupsPartial"] == false && card["groupsDoubt"].is_null(),
            groups: groups
                .map(|dn| Wanted::new(dn, TODO))
                .collect(),
            model: model.as_ref().map(|m| format!("{} ({})", field(m, "name"), field(m, "account"))),
            fields,
            id: String::new(),
            password: None,
            log: vec![(stamp(), "Homonymes, identifiant et unité vérifiés".into())],
        });
        Ok(())
    }

    fn create_account(&mut self, input: &Value, read: &mut Read) -> Data {
        let request = self.recovery_request(input)?;
        self.close();
        if let Ok(b) = self.current_mut() {
            b.past = true;
        }
        let reply = intervention_receipt(read(&request));
        let id = field(&reply, "id").to_owned();
        let refused = reply["refused"] == true;
        let verified = !refused && reply["verified"] == true && crate::directory::group_lifecycle::guid(&id);
        let mut message = field(&reply, "message").to_owned();
        if message.is_empty() || !verified && reply["verified"] == true {
            message = "Résultat à vérifier. Cherchez le compte dans l’unité avant toute nouvelle demande.".into();
        }
        let a = self.arrival.as_mut().ok_or(EXPIRED)?;
        a.note(message.clone());
        if refused {
            // Rien n’a été créé : le formulaire revient avec sa saisie.
            self.arrival = None;
        } else if verified {
            a.stage = Stage::Created;
            a.id = id;
            self.arrival_form = Value::Null;
            if self.open_arrival(read).is_err() {
                message.push_str(" Fiche indisponible pour le moment. Ouvrez-la après réplication.");
            }
        } else {
            a.stage = Stage::Uncertain;
            self.arrival_form = Value::Null;
        }
        Ok(json!({"verified":verified,"message":message,"failed":refused}))
    }

    /// Le GUID relu après création est la seule identité du nouveau compte.
    fn open_arrival(&mut self, read: &mut Read) -> Result<(), String> {
        let id = self.arrival.as_ref().filter(|a| a.stage == Stage::Created).ok_or(STALE)?.id.clone();
        self.open_user(&id, read)
    }

    fn arrival_groups(&mut self, read: &mut Read) -> Result<(), String> {
        let id = self.arrival.as_ref().map(|a| a.id.clone()).unwrap_or_default();
        self.series_free(&id)?;
        self.open_arrival(read)?;
        // Même avant la première mise en file, une réactivation arrête ce parcours.
        if !self.arrival_reset() {
            return Err("Le compte n’est plus désactivé ou son état est inconnu. Relisez sa fiche.".into());
        }
        let mut a = self.arrival.take().ok_or(STALE)?;
        let result = self.queue_groups(&mut a.groups, "groupAdd", read);
        self.arrival = Some(a);
        result?;
        self.sync_arrival();
        Ok(())
    }

    /// Chaque ajout garde le résultat de la série, même après sa fermeture.
    pub(super) fn sync_arrival(&mut self) {
        if let Some(a) = self.arrival.as_mut().filter(|a| a.stage == Stage::Created) {
            sync(&mut a.groups, &self.link_batch, &a.id, "groupAdd");
        }
    }

    pub(super) fn arrival_password(&mut self, request: &Value, verified: bool) {
        let Some(a) = self.arrival.as_mut().filter(|a| a.stage == Stage::Created && request["object"]["id"] == a.id) else {
            return;
        };
        a.password = Some((stamp(), verified));
        a.note(if verified { "Mot de passe défini dans la fenêtre Windows" } else { "Mot de passe : résultat à contrôler" });
    }
    pub(crate) fn arrival_reset(&self) -> bool {
        self.detail.as_ref().is_some_and(|row| self.arriving(row))
    }

    /// La fiche ouverte est celle du compte tout juste créé, encore désactivé.
    pub(super) fn arriving(&self, row: &Value) -> bool {
        row["enabled"] == false
            && self.arrival.as_ref().is_some_and(|a| a.stage == Stage::Created && row["id"] == a.id)
    }

    pub(super) fn arrival_action(&mut self, op: &str, input: &Value, read: &mut Read) -> Data {
        match op {
            "prepareAccountCreate" => self.prepare_arrival(input, read)?,
            "accountCreate" => return self.create_account(input, read),
            "arrivalField" => {
                let i = key(input)?;
                let a = self.arrival.as_mut().filter(|a| a.stage == Stage::Review).ok_or(EXPIRED)?;
                let f = a.fields.get_mut(i).filter(|f| !f.value.is_empty()).ok_or(STALE)?;
                f.kept = !f.kept;
                let fields = a.request["object"]["fields"].as_object_mut().ok_or(STALE)?;
                if f.kept {
                    fields.insert(f.key.into(), json!(f.value));
                } else {
                    fields.remove(f.key);
                }
            }
            _ if input.as_object().map(|o| o.len()) != Some(1) => return Err(STALE.into()),
            "arrivalCancel" => {
                self.arrival_unready();
            }
            "arrivalOpen" => self.open_arrival(read)?,
            "arrivalGroups" => self.arrival_groups(read)?,
            "arrivalReport" => {
                let a = self.arrival.as_ref().filter(|a| a.stage != Stage::Review).ok_or(STALE)?;
                return Ok(json!({"export":a.report()}));
            }
            "arrivalClose" => {
                self.arrival = None;
                self.arrival_form = Value::Null;
            }
            _ => return Err(STALE.into()),
        }
        Ok(json!({}))
    }

    /// Formulaire, dans l’unité choisie.
    pub(super) fn arrival_form(&self, out: &mut String) {
        let Some(b) = self.branches.get(self.branch).filter(|b| self.arrival.is_none() && group_lifecycle::creatable(b)) else {
            return;
        };
        let open = if self.arrival_form.is_object() { " open" } else { "" };
        let _ = write!(
            out,
            r#"<details class="ad-account-create"{open}><summary>Créer un compte dans cette unité</summary><p class="mono">{}</p><p>Le compte est créé désactivé. Le mot de passe et chaque groupe se confirment ensuite, un par un.</p><form>"#,
            e(group_lifecycle::parent(b))
        );
        for (key, label, max, required) in [
            ("given", "Prénom", 64, " required"),
            ("surname", "Nom", 64, " required"),
            ("name", "Nom affiché, facultatif", 64, " placeholder=\"Prénom Nom\""),
            ("account", "Identifiant Windows", 20, " required"),
            ("model", "Identifiant du compte modèle, facultatif", 64, ""),
        ] {
            let _ = write!(
                out,
                r#"<label class="field"><span>{label}</span><input name="{key}" maxlength="{max}" autocomplete="off" value="{}"{required}></label>"#,
                e(field(&self.arrival_form, key))
            );
        }
        out.push_str(r#"<div class="actions"><button class="outline" data-op="prepareAccountCreate">Vérifier avant création</button><small>La vérification cherche les homonymes et relit l’unité. Elle ne crée rien.</small></div></form></details>"#);
    }

    /// Aperçu avant création, puis suite du parcours.
    pub(super) fn arrival_panel(&self, out: &mut String) {
        let Some(a) = &self.arrival else { return };
        let o = a.object();
        let review = a.stage == Stage::Review;
        let _ = write!(
            out,
            r#"<section class="card ad-arrival{}"><h2>{}</h2><p><strong>{}</strong> · {} · {}</p><p class="mono">{}</p>"#,
            if review { " ad-arrival-plan" } else { "" },
            if review { "Vérifier avant de créer le compte" } else { "Arrivée en cours" },
            e(field(o, "name")),
            e(field(o, "account")),
            e(field(o, "upn")),
            e(field(o, "parent"))
        );
        if review {
            self.arrival_review(out, a);
        } else {
            self.arrival_steps(out, a);
        }
        out.push_str("</section>");
    }

    fn arrival_review(&self, out: &mut String, a: &Arrival) {
        let twins = a.twins.as_array().map(Vec::as_slice).unwrap_or_default();
        if twins.is_empty() {
            out.push_str(r#"<p class="note">Aucun homonyme visible dans le domaine. L’identifiant est libre et l’unité a été relue.</p>"#);
        } else {
            let _ = write!(
                out,
                r#"<div class="ws-alert"><p>{} dans l’annuaire. Vérifiez qu’il ne s’agit pas de la même personne.</p><ul>"#,
                if twins.len() == 1 { "Une personne porte déjà ce nom".into() } else { format!("{} personnes portent déjà ce nom", twins.len()) }
            );
            for t in twins {
                if t["outside"] == true {
                    out.push_str("<li>Un compte hors du périmètre géré</li>");
                    continue;
                }
                let state = match t["enabled"].as_bool() {
                    Some(true) => "actif",
                    Some(false) => "désactivé",
                    None => "état inconnu",
                };
                let _ = write!(
                    out,
                    r#"<li><strong>{}</strong> · {} · {state}<br><small class="mono">{}</small></li>"#,
                    e(field(t, "name")),
                    e(field(t, "account")),
                    e(field(t, "dn"))
                );
            }
            out.push_str("</ul></div>");
        }
        if let Some(model) = &a.model {
            let _ = write!(
                out,
                r#"<h3>Valeurs reprises de {}</h3><div class="ws-scroll"><table aria-label="Valeurs reprises du modèle"><thead><tr><th>Champ</th><th>Valeur du modèle</th><th>Nouveau compte</th><th>Choix</th></tr></thead><tbody>"#,
                e(model)
            );
            for (i, f) in a.fields.iter().enumerate() {
                let _ = write!(out, r#"<tr><th scope="row">{}</th>"#, f.label);
                if f.value.is_empty() {
                    let _ = write!(
                        out,
                        "<td>–</td><td>Vide{} ou non lisible, rien n’est copié</td><td></td></tr>",
                        if f.key == "manager" { ", hors du périmètre géré" } else { "" }
                    );
                    continue;
                }
                let shown = if f.key == "manager" { relations::target(&f.value).map(|t| t.0) } else { None };
                let _ = write!(
                    out,
                    r#"<td>{}</td><td>{}</td><td><button type="button" class="link" data-op="arrivalField" data-key="{i}" aria-label="{} : {}">{}</button></td></tr>"#,
                    e(shown.as_deref().unwrap_or(&f.value)),
                    if f.kept { "Copiée" } else { "Non copiée" },
                    if f.kept { "Ne pas copier" } else { "Copier" },
                    f.label,
                    if f.kept { "Ne pas copier" } else { "Copier" },
                );
            }
            out.push_str("</tbody></table></div>");
            let names: Vec<_> = a.groups.iter().map(|g| e(&g.name())).collect();
            let _ = write!(
                out,
                "<p>{}{}</p>",
                match names.len() {
                    0 if a.whole => "Ce modèle n’a aucun groupe direct.".into(),
                    0 => String::new(),
                    n => format!("Aucun groupe n’est copié à la création. {} du modèle à ajouter ensuite, un par un : {}.", if n == 1 { "Un groupe".into() } else { format!("{n} groupes") }, names.join(", ")),
                },
                if a.whole { "" } else { " La liste des groupes du modèle n’a pas pu être lue en entier." }
            );
        }
        out.push_str(r#"<p class="note">Le compte sera désactivé, sans mot de passe et sans groupe.</p><div class="actions"><button class="outline" data-op="arrivalCancel">Modifier la saisie</button><button class="gradient" data-op="accountCreate">Créer le compte désactivé…</button></div>"#);
    }

    fn arrival_steps(&self, out: &mut String, a: &Arrival) {
        if a.stage == Stage::Uncertain {
            out.push_str(r#"<p class="ws-alert">Résultat de la création à contrôler. Cherchez le compte dans l’unité et lisez le reçu. Ne relancez pas la création.</p>"#);
        } else {
            let shown = self.detail.as_ref().is_some_and(|d| d["id"] == a.id) && self.recovery_object().is_some();
            out.push_str(r#"<ol class="ad-steps"><li><strong>Homonymes et unité</strong> · Vérifiés</li><li><strong>Compte désactivé</strong> · Créé et relu</li><li><strong>Mot de passe</strong> · "#);
            if let Some((when, false)) = &a.password {
                let _ = write!(out, "Résultat à contrôler, saisie du {}. Lisez la date du mot de passe sur la fiche. ", crate::formats::text(when));
            }
            match &a.password {
                Some((when, true)) => {
                    let _ = write!(out, "Défini le {}", crate::formats::text(when));
                }
                done => {
                    let todo = if done.is_none() { "À définir. " } else { "" };
                    let text = if !shown {
                        "Ouvrez la fiche du compte pour le saisir."
                    } else if self.arriving(self.detail.as_ref().unwrap_or(&Value::Null)) {
                        r#"<button class="outline ad-can-reset" data-op="passwordReset">Saisir le mot de passe…</button>"#
                    } else {
                        "Le compte n’est plus désactivé : utilisez sa fiche."
                    };
                    let _ = write!(out, "{todo}{text}");
                }
            }
            out.push_str("</li><li><strong>Groupes du modèle</strong> · ");
            if a.model.is_none() {
                out.push_str("Aucun modèle choisi. Ajoutez les groupes depuis la fiche après réactivation.");
            } else if a.groups.is_empty() {
                out.push_str(if a.whole { "Aucun groupe direct" } else { "Liste non lue. Ouvrez la fiche du modèle." });
            } else {
                let (left, again) = (a.count(|g| g.state == TODO), a.count(Wanted::open));
                let check = a.count(Wanted::uncertain);
                let apart = a.count(|g| !g.open() && !g.uncertain() && g.state != "Vérifié");
                let (text, button) = match (left, again) {
                    (0, 0) if check + apart > 0 => (String::new(), ""),
                    (0, 0) => ("Série terminée".into(), ""),
                    (0, n) => (format!("{n} {}", if n == 1 { "refusé ou ignoré" } else { "refusés ou ignorés" }), "Reprendre un par un"),
                    (n, _) => (format!("{n} à ajouter"), "Ajouter un par un"),
                };
                out.push_str(&text);
                if !button.is_empty() {
                    let _ = write!(out, r#" <button class="outline ad-link-batch ad-groupAdd" data-op="arrivalGroups">{button}</button>"#);
                }
                if check > 0 {
                    let _ = write!(out, " {check} à contrôler dans l’annuaire. Ne relancez pas ces ajouts.");
                }
                if apart > 0 {
                    let _ = write!(out, " {apart} à traiter hors de ce suivi, voir la liste.");
                }
                if !a.whole {
                    out.push_str(r#"<p class="ws-alert">La liste des groupes du modèle est incomplète.</p>"#);
                }
                out.push_str("<ul>");
                for g in &a.groups {
                    let _ = write!(out, "<li>{} · {}</li>", e(&g.name()), e(&g.state));
                }
                out.push_str("</ul>");
            }
            out.push_str("</li><li><strong>Réactivation</strong> · À confirmer à part, depuis la fiche du compte</li></ol>");
        }
        out.push_str(r#"<div class="actions">"#);
        if a.stage == Stage::Created {
            out.push_str(r#"<button class="outline" data-op="arrivalOpen">Ouvrir la fiche du compte</button>"#);
        }
        out.push_str(r#"<button class="outline" data-op="arrivalReport">Exporter le compte rendu</button><button class="link" data-op="arrivalClose">Fermer et effacer le suivi</button></div>"#);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arrival(groups: &[&str], whole: bool) -> Arrival {
        Arrival {
            stage: Stage::Created,
            request: json!({"object":{"name":"Zoé Essai","account":"zoe.essai","upn":"zoe.essai@exemple.test","parent":"OU=Accueil"}}),
            created: Instant::now(),
            branch: 0,
            twins: json!([{"outside":true}]),
            model: Some("Camille Exemple (camille.exemple)".into()),
            whole,
            fields: vec![
                Field { key: "title", label: "Fonction", value: "Accueil".into(), kept: true },
                Field { key: "city", label: "Ville", value: String::new(), kept: false },
            ],
            groups: groups
                .iter()
                .map(|s| Wanted::new(&format!("CN={s},{}", crate::enterprise::active().scope), TODO))
                .collect(),
            id: "aaaa".into(),
            password: None,
            log: vec![],
        }
    }

    #[test]
    fn une_arrivee_incertaine_ne_se_dit_pas_terminee_et_ne_se_relance_pas() {
        for state in ["À contrôler", "Non retrouvé, à contrôler"] {
            let mut a = arrival(&["GG Un"], true);
            a.groups[0].settle(state);
            let s = State { arrival: Some(a), ..Default::default() };
            let mut html = String::new();
            s.arrival_panel(&mut html);
            assert!(html.contains("1 à contrôler") && !html.contains("Série terminée") && !html.contains("arrivalGroups"), "{html}");
        }
    }

    #[test]
    fn le_mot_de_passe_d_un_autre_compte_ne_compte_pas() {
        let mut s = State { arrival: Some(arrival(&[], true)), ..Default::default() };
        s.arrival_password(&json!({"object":{"id":"bbbb"}}), true);
        assert!(s.arrival.as_ref().unwrap().password.is_none());
        // Un résultat incertain se dit, il ne passe ni pour fait ni pour absent.
        s.arrival_password(&json!({"object":{"id":"aaaa"}}), false);
        let a = s.arrival.as_ref().unwrap();
        assert!(a.report().contains("3. Mot de passe : résultat à contrôler"));
        let mut html = String::new();
        s.arrival_panel(&mut html);
        assert!(html.contains("Résultat à contrôler, saisie du") && !html.contains("Défini le") && !html.contains("À définir"));
        s.arrival_password(&json!({"object":{"id":"aaaa"}}), true);
        assert!(s.arrival.as_ref().unwrap().report().contains("3. Mot de passe : défini le"));
        // Un compte réactivé entre-temps reprend le geste ordinaire.
        assert!(s.arriving(&json!({"id":"aaaa","enabled":false})));
        for row in [json!({"id":"aaaa","enabled":true}), json!({"id":"aaaa"}), json!({"id":"bbbb","enabled":false})] {
            assert!(!s.arriving(&row), "{row}");
        }
    }

    #[test]
    fn la_serie_d_un_autre_compte_n_est_pas_effacee() {
        let mut series = groups::LinkBatch::default();
        assert!(!series.busy("aaaa"));
        series.push(json!({"operation":"groupAdd","object":{"id":"bbbb"},"group":{"id":"g"}})).unwrap();
        series.skip_all();
        assert!(!series.busy("bbbb") && series.busy("aaaa"));
    }

    #[test]
    fn le_compte_rendu_dit_ce_qui_manque() {
        let text = arrival(&["GG Un", "GG Deux"], false).report();
        for part in ["zoe.essai", "Homonymes vus avant création : 1", "Fonction : Accueil", "Ville : vide ou non lisible, non copiée",
            "3. Mot de passe : à définir", "2, liste incomplète", "GG Un : À ajouter", "5. Réactivation : à confirmer"] {
            assert!(text.contains(part), "{part} : {text}");
        }
        assert!(arrival(&[], false).report().contains("Groupes du modèle : liste non lue"));
        // Un refus se reprend, un résultat incertain jamais.
        let mut a = arrival(&["GG Un", "GG Deux"], true);
        a.groups[0].state = "Refusé".into();
        a.groups[1].state = "À contrôler".into();
        assert_eq!(a.count(Wanted::open), 1);
    }
}
