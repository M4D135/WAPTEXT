//! Préparation locale sur la fiche active. Une confirmation ne reçoit qu’un
//! verbe. Les deux identités viennent de lectures natives, jamais du HTML.
use super::*;
use crate::{directory, studio::escape as e};

pub(super) fn identity(row: &Value) -> Value {
    json!({"id":row["id"],"kind":row["kind"],"dn":row["dn"],"name":row["name"],"account":row["account"]})
}

pub(super) fn contains(row: &Value, key: &str, dn: &str) -> Option<bool> {
    let list = row[key].as_array()?;
    if list
        .iter()
        .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(dn)))
    {
        Some(true)
    } else {
        (!uncertain(row, key)).then_some(false)
    }
}

pub(super) fn direct_membership(
    read: &mut Read,
    member: &Value,
    group: &Value,
) -> Result<bool, String> {
    Ok(membership_state(read, member, group)?.0)
}
/// Lien observé, puis preuve. Une absence non prouvée ne clôt aucun reçu.
pub(super) fn membership_state(
    read: &mut Read,
    member: &Value,
    group: &Value,
) -> Result<(bool, bool), String> {
    let answer = read(
        &json!({"action":"DirectoryMembershipCheck","object":identity(member),"group":identity(group)}),
    )?;
    let present = answer["member"].as_bool().ok_or(REREAD)?;
    Ok((present, present || answer["proven"] != false))
}

impl State {
    // L'écriture du mot de passe est déjà vérifiée sur le contrôleur.
    // Ne proposer la suite que si la fiche relue concorde et reste verrouillée.
    pub(super) fn after_password(
        &mut self,
        req: &Value,
        receipt: &Value,
        message: &mut String,
    ) -> bool {
        let before = &req["object"];
        let Some(row) = self.detail.as_mut() else {
            return false;
        };
        let reset = req["operation"] == "passwordReset";
        let stamp = |value: &Value| field(value, "pwdStamp").parse::<u64>().ok();
        let matches_stamp = match receipt["mustChange"].as_bool() {
            Some(true) => reset && row["pwdStamp"] == "0",
            Some(false) => stamp(row)
                .zip(stamp(before))
                .is_some_and(|(new, old)| new > old),
            None => false,
        };
        if !(directory::password::eligible(row) || reset && directory::password::arriving(row))
            || ["id", "kind", "dn", "account", "name", "flags"]
                .iter()
                .any(|key| before[*key] != row[*key])
            || !matches_stamp
        {
            message.push_str(" La nouvelle fiche ne concorde pas encore. Actualisez après réplication avant toute autre intervention.");
            return false;
        }
        if reset && directory::recovery::eligible("accountUnlock", row) {
            row["localAfterReset"] = json!(true);
            message.push_str(" Le compte reste verrouillé. Vous pouvez confirmer son déverrouillage séparément depuis la fiche.");
        }
        true
    }

    pub(super) fn management_request(&self, op: &str) -> Data {
        let detail = self
            .detail
            .as_ref()
            .filter(|_| self.recovery_object().is_some())
            .ok_or(REREAD)?;
        let mut object = identity(detail);
        if matches!(op, "passwordChange" | "passwordReset") {
            // Les deux gestes exigent le même compte. Le motif de la fiche suffit.
            // Le compte de l’arrivée en cours reçoit son mot de passe avant d’être réactivé.
            let arriving = op == "passwordReset" && self.arriving(detail) && directory::password::arriving(detail);
            if let Some(cause) = account_edit::obstacle("passwordReset", detail).filter(|_| !arriving) {
                return Err(cause.into());
            }
            object["flags"] = detail["flags"].clone();
            object["pwdStamp"] = detail["pwdStamp"].clone();
            let req = json!({"action":"DirectoryPassword","operation":op,"object":object});
            directory::password::question(&req)?;
            return Ok(req);
        }
        let draft = self
            .membership
            .as_ref()
            .filter(|r| r["operation"] == op && (r["object"] == object || r["group"] == object))
            .ok_or(REREAD)?;
        directory::membership::question(draft)?;
        Ok(draft.clone())
    }

    pub(super) fn lookup_member(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        self.membership = None;
        let current = self
            .detail
            .as_ref()
            .filter(|_| self.recovery_object().is_some())
            .ok_or(REREAD)?;
        let group_card = current["kind"] == "group";
        let relation = input["op"] == "manageRelation";
        let (kind, term, base, dn) = if relation {
            let dn = current[if group_card { "members" } else { "groups" }]
                .get(key(input)?)
                .and_then(Value::as_str)
                .ok_or(STALE)?;
            let (name, parent) = relations::target(dn).ok_or(STALE)?;
            (
                if group_card { "all" } else { "group" },
                name,
                parent,
                Some(dn),
            )
        } else {
            let kind = if group_card {
                field(input, "targetKind")
            } else {
                "group"
            };
            let term = field(input, "lookup");
            if group_card && !matches!(kind, "user" | "computer")
                || term.is_empty()
                || term.chars().count() > 128
            {
                return Err("Indiquez le nom exact ou le compte à rechercher.".into());
            }
            (kind, term.to_owned(), "", None)
        };
        let request = json!({"action":"DirectoryBrowse","op":"list","base":base,"kind":kind,
            "query":term,"prefix":false,"recursive":!relation});
        let (mut matches, warning) = rows(read(&request)?, "list", base)?;
        if let Some(dn) = dn {
            matches.retain(|v| field(v, "dn").eq_ignore_ascii_case(dn));
        }
        if matches.len() != 1 || !warning.is_empty() || kind != "all" && matches[0]["kind"] != kind
        {
            return Err("Aucun résultat unique et complet. Utilisez l’identifiant exact dans le périmètre géré.".into());
        }
        self.draft_link(&matches[0], relation, read)
    }
    /// Lien entre la fiche ouverte et cet objet, prêt à confirmer. Les deux sont relus.
    pub(super) fn draft_link(
        &mut self,
        candidate: &Value,
        relation: bool,
        read: &mut Read,
    ) -> Result<(), String> {
        self.membership = None;
        let current = self
            .detail
            .as_ref()
            .filter(|_| self.recovery_object().is_some())
            .ok_or(REREAD)?;
        let group_card = current["kind"] == "group";
        if group_card && !matches!(field(candidate, "kind"), "user" | "computer") {
            return Err(
                "Seuls les liens directs avec un utilisateur ou un poste peuvent être modifiés."
                    .into(),
            );
        }
        let req = json!({"action":"DirectoryBrowse","op":"detail","kind":candidate["kind"],"id":candidate["id"],"dn":candidate["dn"]});
        let (records, _) = rows(read(&req)?, "detail", "")?;
        if records.len() != 1 || identity(&records[0]) != identity(candidate) {
            return Err(REREAD.into());
        }
        let (member, group) = if group_card {
            (&records[0], current)
        } else {
            (current, &records[0])
        };
        let direct = contains(member, "groups", field(group, "dn"));
        let inverse = contains(group, "members", field(member, "dn"));
        if direct.is_some() && inverse.is_some() && direct != inverse {
            return Err(REREAD.into());
        }
        let (present, proven) = membership_state(read, member, group)?;
        let seen = direct.or(inverse);
        // Une absence non prouvée ne contredit pas un lien vu sur une fiche.
        if !proven && (relation || seen == Some(true)) {
            return Err("Le droit de lire les membres de ce groupe n’a pas pu être établi. Le lien affiché ne peut pas être vérifié. Relisez la fiche ou utilisez un compte habilité. Aucun changement.".into());
        }
        if seen.is_some_and(|v| v != present) || relation && !present {
            return Err(
                "Appartenance incohérente. Relisez les deux fiches avant toute intervention."
                    .into(),
            );
        }
        if member["enabled"] != true {
            return Err("Le compte doit être actif et son état vérifiable.".into());
        }
        let op = if present { "groupRemove" } else { "groupAdd" };
        let draft = json!({"action":"DirectoryMembership","operation":op,"object":identity(member),"group":identity(group)});
        directory::membership::question(&draft)?;
        self.membership = Some(draft);
        Ok(())
    }

    /// Lien relu, prêt à être confirmé.
    pub(super) fn link_ready(out: &mut String, r: &Value) {
        let (headline, label) = if r["operation"] == "groupAdd" {
            ("Aucune appartenance directe visible", "Ajouter au groupe…")
        } else {
            ("Appartenance directe", "Retirer du groupe…")
        };
        let _ = write!(out, "<strong>{headline}</strong>");
        for (key, label) in [("object", "Compte"), ("group", "Groupe")] {
            let v = &r[key];
            let _ = write!(
                out,
                "<div>{label} · <strong>{}</strong> ({})<br><small>{}</small></div>",
                e(field(v, "name")),
                e(field(v, "account")),
                e(field(v, "dn"))
            );
        }
        let _ = write!(
            out,
            r#"<div class="actions"><button class="outline" data-op="{}">{label}</button><button class="link" data-op="cancelGroup">Annuler</button></div>"#,
            e(field(r, "operation"))
        );
    }

    pub(super) fn password_actions(&self, out: &mut String, row: &Value) {
        if self.recovery_object().is_some()
            && account_edit::obstacle("passwordReset", row).is_none()
        {
            out.push_str(r#"<div class="actions"><button class="outline" data-op="passwordChange" title="Le mot de passe actuel sera demandé dans Windows">Changer le mot de passe…</button><button class="outline" data-op="passwordReset" title="Une délégation de réinitialisation est requise">Réinitialiser le mot de passe…</button></div>"#);
        }
    }

    pub(super) fn management_panel(&self, out: &mut String, row: &Value) {
        if self.recovery_object().is_none() {
            return;
        }
        let group = row["kind"] == "group";
        let title = if group {
            "Gérer les membres directs"
        } else {
            "Gérer les groupes directs"
        };
        // L’action inverse montre ce lien en tête de fiche, avec son bouton.
        let ready = self.membership.as_ref().filter(|_| !self.undoes());
        let open = if ready.is_some() {
            " open"
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<details class="ad-membership"{open}><summary>{title}</summary><div class="stack">"#
        );
        if let Some(r) = ready {
            Self::link_ready(out, r);
        } else {
            out.push_str(r#"<form class="actions">"#);
            if group {
                out.push_str(r#"<label class="field"><span>Membre</span><select name="targetKind"><option value="user">Utilisateur</option><option value="computer">Poste</option></select></label>"#)
            }
            let label = if group {
                "Nom ou compte exact"
            } else {
                "Nom exact du groupe"
            };
            let _ = write!(
                out,
                r#"<label class="field fill"><span>{label}</span><input type="search" name="lookup" maxlength="128" autocomplete="off"></label><button class="outline" data-op="groupLookup">Vérifier le lien</button></form><small>Recherche dans le périmètre géré. Les groupes protégés ou imbriqués sont exclus. Un changement peut modifier les accès.</small>"#
            );
        }
        out.push_str("</div></details>");
    }
}
