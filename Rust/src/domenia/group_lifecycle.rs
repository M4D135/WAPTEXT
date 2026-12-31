//! Deux étapes dans l’explorateur. La page ne désigne ni un DN ni un GUID.
//! L’aperçu ne survit ni à une navigation, ni à un autre compte.
use super::*;
use crate::{directory::group_lifecycle as groups, studio::escape as e};
use crate::clock::Instant;
use std::time::Duration;

const STALE_GROUP: &str =
    "Aperçu absent ou expiré. Vérifiez à nouveau le groupe dans l’explorateur.";

pub(super) struct Draft {
    request: Value,
    created: Instant,
    branch: usize,
}
impl Draft {
    pub(super) fn dated(&self) -> (&Value, Instant) {
        (&self.request, self.created)
    }
}

pub(super) fn parent(branch: &Branch) -> &str {
    if branch.dn.is_empty() {
        &crate::enterprise::active().scope
    } else {
        &branch.dn
    }
}

pub(super) fn creatable(b: &Branch) -> bool {
    let dn = parent(b);
    b.live && !b.container && dn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
}
fn related(row: &Value) -> bool {
    ["members", "groups"]
        .iter()
        .any(|k| row[*k].as_array().is_some_and(|a| !a.is_empty()))
}
fn description(row: &Value) -> String {
    row["groupType"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .and_then(groups::group_label)
        .unwrap_or_default()
}

impl State {
    pub(super) fn group_request(&self, op: &str) -> Data {
        let plan = self
            .group_plan
            .as_ref()
            .filter(|d| {
                self.tab == "search"
                    && d.branch == self.branch
                    && d.request["operation"] == op
                    && d.created.elapsed() < Duration::from_secs(120)
            })
            .ok_or(STALE_GROUP)?;
        let b = self.live_branch(self.branch)?;
        let o = &plan.request["object"];
        if op == "groupCreate" {
            if !creatable(b)
                || parent(b) != field(o, "parent")
                || !b.guid.is_empty() && !b.guid.eq_ignore_ascii_case(field(o, "parentId"))
            {
                return Err(STALE_GROUP.into());
            }
        } else {
            let row = self.recovery_object().ok_or(REREAD)?;
            if ["kind", "dn", "account", "id", "name"]
                .iter()
                .any(|k| row[*k] != o[*k])
            {
                return Err(STALE_GROUP.into());
            }
        }
        groups::question(&plan.request)?;
        Ok(plan.request.clone())
    }

    pub(super) fn prepare_group(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        self.group_plan = None;
        self.membership = None;
        if self.tab != "search" {
            return Err(STALE.into());
        }
        let b = self.live_branch(self.branch)?;
        let form = input.as_object().ok_or(STALE)?;
        let create = input["op"] == "prepareGroupCreate";
        let o = if create {
            if !creatable(b)
                || form.keys().any(|k| {
                    !matches!(
                        k.as_str(),
                        "op" | "name" | "account" | "description" | "category" | "scope"
                    )
                })
                || form.values().any(|v| !v.is_string())
            {
                return Err(STALE_GROUP.into());
            }
            let parent = parent(b);
            let name = field(input, "name");
            let account = field(input, "account");
            let description = field(input, "description");
            let group_type = groups::group_type(input)?;
            json!({"kind":"group","dn":format!("CN={name},{parent}"),"id":"","name":name,"account":account,
                "description":description,"parent":parent,"parentId":b.guid,"stamp":"","groupType":group_type})
        } else {
            if form.len() != 1
                || input["op"] != "prepareGroupDelete"
                || self.recovery_object().is_none()
            {
                return Err(REREAD.into());
            }
            let row = self
                .detail
                .as_ref()
                .filter(|row| row["kind"] == "group")
                .ok_or(REREAD)?;
            if related(row) {
                return Err("Ce groupe contient des membres ou appartient à un autre groupe. Suppression bloquée.".into());
            }
            let (_, parent) = crate::directory::split_dn(field(row, "dn")).ok_or(REREAD)?;
            json!({"kind":"group","dn":row["dn"],"id":row["id"],"name":row["name"],"account":row["account"],
                "description":"","parent":parent,"parentId":"","stamp":"","groupType":0})
        };
        let request = groups::preview(
            json!({"action":"DirectoryGroupInspect","object":o,
            "operation":if create{"groupCreate"}else{"groupDelete"}}),
            read,
        )?;
        self.group_plan = Some(Draft {
            request,
            created: Instant::now(),
            branch: self.branch,
        });
        Ok(())
    }

    pub(super) fn execute_group(&mut self, input: &Value, read: &mut Read) -> Data {
        let plan = self.recovery_request(input)?;
        self.group_plan = None;
        self.close();
        if let Ok(r) = self.current_mut() {
            r.past = true
        }
        let mut reply = intervention_receipt(read(&plan));
        let create = plan["operation"] == "groupCreate";
        let id = field(&reply, "id").to_owned();
        if reply["verified"] == true
            && (!groups::guid(&id) || (!create && plan["object"]["id"] != id))
        {
            reply = json!({"verified":false,"message":"Identité du groupe non vérifiable. Contrôlez l’unité avant toute nouvelle demande."});
        }
        let verified = reply["verified"] == true
            && !field(&reply, "message").is_empty()
            && reply["refused"] != true;
        let mut message = field(&reply, "message").to_owned();
        if message.is_empty() {
            message =
                "Résultat à vérifier dans l’annuaire. Aucune nouvelle tentative automatique.".into()
        }
        if verified && create {
            // Le GUID relu après création est l’unique identité de la nouvelle fiche.
            let req = json!({"action":"DirectoryBrowse","op":"identity","id":id,"kind":"group"});
            if self.search(req, read, false, None).is_ok() {
                self.preview = Some(0);
                if self.details(read).is_err() {
                    message.push_str(" Fiche détaillée indisponible. Actualisez après réplication.")
                }
            } else {
                message.push_str(" Actualisez l’unité après réplication pour ouvrir la fiche.");
            }
        } else if verified {
            // Un groupe supprimé ne doit pas rester sélectionnable comme objet actif.
            self.position = None;
            self.directory_form = Value::Null;
            message.push_str(" Le relevé antérieur reste consultable dans Historique.");
        }
        Ok(json!({"verified":verified,"message":message,"failed":reply["refused"]==true}))
    }

    pub(super) fn group_tools(&self, out: &mut String) {
        if let Some(draft) = &self.group_plan {
            let o = &draft.request["object"];
            let create = draft.request["operation"] == "groupCreate";
            let (title, action, button, note) = if create {
                (
                    "Créer un groupe vide",
                    "groupCreate",
                    "Créer le groupe…",
                    "La création ne donne aucun accès et n’ajoute aucun membre.",
                )
            } else {
                ("Supprimer ce groupe vide","groupDelete","Supprimer le groupe…","Seuls les liens visibles par le compte actif ont été contrôlés. Vérifiez les droits sur les partages et les applications. Même vide, un groupe peut porter des autorisations. Recréer son nom ne les rétablit pas.")
            };
            let _ = write!(
                out,
                r#"<section class="card ad-group-plan"><h2>{title}</h2><p><strong>{}</strong> · {} · {}</p><p class="mono">{}</p>"#,
                e(field(o, "name")),
                e(field(o, "account")),
                e(&description(o)),
                e(field(o, "dn"))
            );
            if !field(o, "description").is_empty() {
                let _ = write!(out, "<p>{}</p>", e(field(o, "description")));
            }
            let _ = write!(
                out,
                r#"<p class="{}">{note}</p><div class="actions"><button class="outline" data-op="cancelGroupPlan">Annuler</button><button class="{}" data-op="{action}">{button}</button></div></section>"#,
                if create { "note" } else { "ws-alert" },
                if create { "gradient" } else { "danger" }
            );
            return;
        }
        let Some(b) = self.branches.get(self.branch).filter(|b| creatable(b)) else {
            return;
        };
        let _ = write!(
            out,
            r#"<details class="ad-group-create"><summary>Créer un groupe dans cette unité</summary>
          <p class="mono">{}</p>
          <form>
          <label class="field"><span>Nom du groupe</span><input name="name" maxlength="64" autocomplete="off" required></label>
          <label class="field"><span>Identifiant Windows</span><input name="account" maxlength="64" autocomplete="off" required></label>
          <label class="field"><span>Portée</span><select name="scope"><option value="global">Globale</option><option value="local">Locale au domaine</option><option value="universal">Universelle</option></select></label>
          <label class="field"><span>Catégorie</span><select name="category"><option value="security">Sécurité</option><option value="distribution">Distribution</option></select></label>
          <label class="field"><span>Description facultative</span><input name="description" maxlength="256" autocomplete="off"></label>
          <div class="actions"><button class="outline" data-op="prepareGroupCreate">Vérifier avant création</button><small>La vérification ne crée aucun groupe.</small></div>
          </form></details>"#,
            e(parent(b))
        );
    }

    pub(super) fn group_delete_button(&self, out: &mut String, row: &Value) {
        if row["kind"] != "group" || self.group_plan.is_some() || self.recovery_object().is_none() {
            return;
        }
        let reason = if related(row) {
            "Le groupe a des membres ou appartient à un autre groupe."
        } else if !crate::directory::split_dn(field(row, "dn"))
            .is_some_and(|(_, dn)| dn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU=")))
        {
            "Une unité d’organisation gérée est requise."
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<div class="actions ad-group-delete"><button class="outline" data-op="prepareGroupDelete"{}>Vérifier avant suppression</button><small>{}</small></div>"#,
            if reason.is_empty() { "" } else { " disabled" },
            if reason.is_empty() {
                "Groupe vide uniquement. La vérification ne supprime rien."
            } else {
                reason
            }
        );
    }
}
