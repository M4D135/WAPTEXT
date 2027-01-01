//! Les favoris décrivent une lecture. Ils ne conservent ni résultats bruts,
//! ni cookie de pagination LDAP, ni autorisation de rejouer une écriture.
use super::*;
use crate::{formats, studio::escape as e};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::digest::{digest, SHA256};

fn signature(row: &Value) -> String {
    URL_SAFE_NO_PAD.encode(digest(&SHA256, Reading::stable(row).to_string().as_bytes()))
}

fn recorded_at(r: &Value) -> String {
    let Some(t) = r["time"]
        .as_i64()
        .and_then(|n| OffsetDateTime::from_unix_timestamp(n).ok())
    else {
        return String::new();
    };
    format!(
        "{:02}/{:02}/{} · {:02}:{:02}:{:02} UTC",
        t.day(),
        u8::from(t.month()),
        t.year(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

// Une unité se contrôle depuis son parent. Ne jamais rechercher une fiche
// déjà supprimée ni déduire d’une lecture vide que l’écriture a abouti.
fn receipt_guidance(record: &Value) -> Option<&'static str> {
    let op = field(record, "operation");
    if op.starts_with("laps") {
        return Some("Consultation tracée. Rien n’a été modifié dans l’annuaire.");
    }
    if matches!(op, "ouCreate" | "ouDelete") || matches!(op, "leafDelete" | "recycleRestore") && record["kind"] == "ou" {
        Some("Actualisez l’unité parente pour contrôler le résultat.")
    } else if matches!(op, "groupDelete" | "leafDelete") && record["state"] == "verified" {
        Some("Absence vérifiée après suppression. Une fiche recréée aura une autre identité.")
    } else {
        None
    }
}

pub(super) fn machine_matches(record: &Value, current: &Value) -> bool {
    let name = field(record, "name");
    let Some((rdn, parent)) = crate::directory::split_dn(field(current, "dn")) else {
        return false;
    };
    let destination = match field(record, "destination") {
        "" => crate::directory::split_dn(field(record, "dn"))
            .map(|v| v.1)
            .unwrap_or_default(),
        dn => dn,
    };
    !destination.is_empty()
        && parent.eq_ignore_ascii_case(destination)
        && field(current, "name").eq_ignore_ascii_case(name)
        && rdn.eq_ignore_ascii_case(&format!("CN={name}"))
        && field(current, "account").eq_ignore_ascii_case(&format!("{name}$"))
        && field(current, "dns")
            .eq_ignore_ascii_case(&format!("{name}.{}", crate::enterprise::active().domain))
}

impl Reading {
    fn workspace_entry(&self, branch: &Branch) -> Value {
        let mut item = json!({"type":"search","request":self.request,"baseId":branch.guid,"name":branch.name,
            "filter":self.filter.criteria(),"count":self.rows.len()});
        // Au-delà du plafond seule la définition de la recherche est conservée.
        if self.warning.is_empty() && self.rows.len() <= 800 {
            item["baseline"] = Value::Object(
                self.rows
                    .iter()
                    .map(|row| (field(row, "id").to_ascii_lowercase(), json!(signature(row))))
                    .collect(),
            );
        }
        item
    }
    fn restore_position(&mut self, entry: &Value) {
        self.filter = Filter::read(&entry["filter"]);
        if let Some(prior) = entry["baseline"]
            .as_object()
            .filter(|_| self.warning.is_empty())
        {
            self.changed.clear();
            let mut added = 0;
            for (i, r) in self.rows.iter().enumerate() {
                match prior.get(&field(r, "id").to_ascii_lowercase()) {
                    None => {
                        added += 1;
                        self.changed.insert(i);
                    }
                    Some(v) if *v != signature(r) => {
                        self.changed.insert(i);
                    }
                    _ => (),
                }
            }
            self.delta = format!(
                "Depuis le {} · Ajouts {} · Modifications {} · Absences dans cette recherche {}",
                recorded_at(entry),
                added,
                self.changed.len() - added,
                prior.len().saturating_sub(self.rows.len() - added)
            );
        }
    }
}

impl State {
    fn remember_card(&self) -> Data {
        let value = self
            .detail
            .as_ref()
            .filter(|_| self.recovery_object().is_some())
            .ok_or(STALE)?;
        // Liste positive : aucun membre, secret, journal 4740 ni donnée de session.
        // Un relevé incertain le reste une fois mémorisé.
        Ok(
            json!({"type":"card","id":value["id"],"kind":value["kind"],"dn":value["dn"],
            "name":value["name"],"groups":value["groups"],"groupsPartial":uncertain(value, "groups")}),
        )
    }
    pub(super) fn saved_branch(&mut self, entry: &Value, read: &mut Read) -> Result<usize, String> {
        let base = field(&entry["request"], "base");
        if base.is_empty() {
            return Ok(0);
        }
        let mut chain = Vec::new();
        let mut part = base;
        while !part.eq_ignore_ascii_case(&crate::enterprise::active().scope) {
            if chain.len() >= 96 {
                return Err(STALE.into());
            }
            chain.push(part);
            part = crate::directory::split_dn(part).ok_or(STALE)?.1;
        }
        let mut branch = 0;
        for dn in chain.into_iter().rev() {
            self.load_children(branch, read)?;
            branch = self
                .live_branch(branch)?
                .children
                .iter()
                .flatten()
                .copied()
                .find(|&i| self.branches[i].live && self.branches[i].dn.eq_ignore_ascii_case(dn))
                .ok_or(STALE)?;
        }
        if !self
            .live_branch(branch)?
            .guid
            .eq_ignore_ascii_case(field(entry, "baseId"))
        {
            return Err(
                "L’unité a changé d’identité. Reprenez la recherche depuis l’arbre.".into(),
            );
        }
        Ok(branch)
    }
    pub(super) fn object_history(&self, out: &mut String, object: &Value) {
        let id = field(object, "id");
        let matches = self
            .history
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(i, r)| {
                let (j, row) = r.rows.iter().enumerate().find(|(_, row)| {
                    field(row, "id").eq_ignore_ascii_case(id) && row["kind"] == object["kind"]
                })?;
                Some((i, j, r, row))
            })
            .collect::<Vec<_>>();
        let _ = write!(
            out,
            r#"<details class="ad-object-history"><summary>Historique de cette session · {}</summary><p>Recherches qui contiennent cette identité. Les résultats restent datés. Une absence dans une recherche ne prouve aucune suppression.</p><div class="ws-scroll"><table><thead><tr><th>Lecture</th><th>Objet</th><th>Compte</th><th>État</th><th>Évolution</th></tr></thead><tbody>"#,
            matches.len()
        );
        for (n, &(i, j, r, row)) in matches.iter().enumerate() {
            let change = if let Some((_, _, _, older)) = matches.get(n + 1) {
                let keys = [
                    ("name", "Nom"),
                    ("account", "Compte"),
                    ("dn", "Chemin"),
                    ("enabled", "Activation"),
                    ("locked", "Verrouillage"),
                    ("dns", "DNS"),
                    ("pwdExpired", "Mot de passe"),
                    ("accountUntil", "Échéance"),
                    ("changed", "Date AD"),
                ];
                let labels = keys
                    .iter()
                    .filter(|(k, _)| row[*k] != older[*k])
                    .map(|(_, title)| *title)
                    .collect::<Vec<_>>();
                if labels.is_empty() {
                    "Sans écart sur ces champs".to_string()
                } else {
                    labels.join(" · ")
                }
            } else {
                "Premier relevé disponible".to_string()
            };
            let _ = write!(
                out,
                r#"<tr><td><button class="link" data-op="archiveRow" data-key="{i}/{j}">{}</button></td><td>{}<br><small>{}</small></td><td>{}</td><td>{}</td><td>{}</td></tr>"#,
                formats::text(&r.when),
                e(field(row, "name")),
                e(field(row, "dn")),
                e(field(row, "account")),
                status(row),
                e(&change)
            );
        }
        out.push_str("</tbody></table></div></details>");
    }

    fn check_record(&mut self, r: &Value, query: &mut Read) -> Result<String, String> {
        if let Some(message) = receipt_guidance(r) {
            return Ok(message.into());
        }
        let name = field(r, "name");
        let kind = field(r, "kind");
        if name.is_empty() || !matches!(kind, "computer" | "user" | "group") {
            return Err(STALE.into());
        }
        if matches!(field(r, "operation"), "accountCreate" | "groupCreate")
            && !crate::directory::group_lifecycle::guid(field(r, "id"))
        {
            return Ok("Identité non confirmée. Recherchez le nom dans son unité et contrôlez le résultat avant toute autre intervention.".into());
        }
        if let Err(e) = self.identify(kind, &r["id"], query) {
            if matches!(field(r, "operation"), "groupDelete" | "leafDelete") {
                return Ok("Objet non retrouvé ou invisible. Une absence ne suffit pas à confirmer une suppression. Reçu inchangé.".into());
            }
            return Err(e);
        }
        if self.details(query).is_err() {
            return Ok(
                "Objet retrouvé, fiche indisponible. Reçu inchangé, aucune opération relancée."
                    .into(),
            );
        }
        let current = self.detail.as_ref().ok_or(STALE)?;
        let correct=match field(r,"operation"){
            "userMove"|"groupMove"=>return Ok("Fiche relue. Contrôlez l’unité actuelle et son identité dans l’arbre. Aucune commande relancée.".into()),
            "accountDisable"=>current["enabled"]==false,
            "accountForceChange"=>current["mustChange"]==true,
            "accountHarden"=>return Ok("Fiche relue. Contrôlez les options de sécurité du compte avant toute autre intervention.".into()),
            "accountEnforceExpiry"=>current["pwdNever"]==false,
            "accountExpiry"|"directoryEdit"=>return Ok("Fiche relue. Contrôlez le champ demandé. Sa valeur n’est pas conservée dans le reçu.".into()),
            "accountEnable"=>current["enabled"]==true,
            "accountUnlock"=>current["locked"]==false,
            "accountCreate"=>current["kind"]=="user" && current["dn"]==r["dn"],
            "groupCreate"=>current["kind"]=="group" && current["dn"]==r["dn"] && current["groupType"]==r["groupType"],
            "groupDelete"|"leafDelete"=>return Ok("L’identité initiale est encore visible. Contrôlez la réplication. Aucune suppression relancée.".into()),
            "passwordChange"|"passwordReset"=>return Ok("Fiche relue. La date de modification ne prouve pas quelle opération a abouti. Aucun mot de passe testé.".into()),
            "recycleRestore"=>field(r,"dn").eq_ignore_ascii_case(field(current,"dn")),
            "groupAdd"|"groupRemove"=>{
                let id=&r["group"]["id"];
                let req=json!({"action":"DirectoryBrowse","op":"identity","kind":"group","id":id});
                let member=query(&req).and_then(|v| rows(v,"list","")).and_then(|(groups,warning)|{
                    let group=groups.first().filter(|v|groups.len()==1 && warning.is_empty() && v["id"]==*id && v["kind"]=="group").ok_or(STALE)?;
                    management::membership_state(query,current,group)
                });
                let Ok((present,true))=member else{
                    return Ok("Compte relu. Groupe ou appartenance non vérifiable, reçu inchangé.".into());
                };
                present==(r["operation"]=="groupAdd")
            },
            "Move"|"Rename"=>machine_matches(r,current),
            _=>return Ok("Fiche relue. Utilisez Comparer pour examiner les groupes actuels et ceux du relevé.".into())
        };
        if correct {
            let updated =
                query(&json!({"action":"DirectoryRecords","op":"observed","token":r["token"]}));
            if updated.is_err() {
                return Ok(
                    "État attendu observé. Reçu local non actualisé. Aucune action relancée."
                        .into(),
                );
            }
        }
        Ok(if correct{"État attendu observé sur le même objet. Aucune commande relancée."}else{
            "Même objet retrouvé. État attendu non confirmé. Contrôlez la fiche avant toute intervention."
        }.into())
    }
    pub(super) fn workspace_action(
        &mut self,
        op: &str,
        input: &Value,
        read: &mut Read,
    ) -> Data {
        let mut req = json!({"action":"DirectoryRecords","op":"read"});
        let mut msg = "";
        match op {
            "records" => (),
            "saveCard" | "saveSearch" => {
                let item = if op == "saveCard" {
                    self.remember_card()?
                } else {
                    let r = self
                        .current()
                        .filter(|r| {
                            self.tab == "search"
                                && r.relation.is_none()
                                && r.request["op"] == "list"
                        })
                        .ok_or(STALE)?;
                    r.workspace_entry(self.live_branch(r.branch)?)
                };
                req["op"] = json!("save");
                req["item"] = item;
                msg = "Relevé protégé dans ce profil Windows."
            }
            "forgetRecord" => {
                let r = self
                    .records
                    .get(key(input)?)
                    .filter(|r| self.tab == "records" && r["type"] != "action")
                    .ok_or(STALE)?;
                req["op"] = json!("remove");
                req["token"] = r["token"].clone();
                msg = "Relevé local retiré."
            }
            _ => {
                let item = self
                    .records
                    .get(key(input)?)
                    .filter(|_| self.tab == "records")
                    .ok_or(STALE)?;
                // Ne pas se fier à une position d’écran après une autre fenêtre.
                let fresh = read(&req)?;
                let saved = fresh
                    .as_array()
                    .and_then(|v| v.iter().find(|r| r["token"] == item["token"] && r == &item))
                    .ok_or(STALE)?;
                match op {
                    "reviewRecord"
                        if saved["type"] == "action"
                            && input["checked"] == "on"
                            && matches!(field(input, "outcome"), "seen" | "absent" | "unclear")
                            && saved["confirmedAt"].is_null()
                            && saved["reviewedAt"].is_null()
                            && matches!(
                                field(saved, "state"),
                                "unknown" | "partial" | "pending"
                            ) =>
                    {
                        req["op"] = json!("review");
                        req["token"] = saved["token"].clone();
                        req["expected"] = saved["state"].clone();
                        req["outcome"] = input["outcome"].clone();
                        msg = "Visa local enregistré. L’état technique du reçu reste inchangé.";
                    }
                    "recordA" | "recordB" if saved["type"] == "card" => {
                        let mut card = saved.clone();
                        card["localDate"] = json!(recorded_at(saved));
                        self.pair[usize::from(op == "recordB")] = Some(card);
                        if self.pair.iter().all(Option::is_some) {
                            self.tab = "comparison"
                        }
                        return Ok(json!({"message":"Fiche mémorisée ajoutée à la comparaison."}));
                    }
                    "checkRecord" if matches!(field(saved, "type"), "card" | "action") => {
                        let message = self.check_record(saved, read)?;
                        return Ok(json!({"message":message}));
                    }
                    "undoRecord" if saved["undo"]["operation"].is_string() => {
                        return self.undo_record(&saved.clone(), read);
                    }
                    "reopenSearch" if saved["type"] == "search" => {
                        let branch = self.saved_branch(saved, read)?;
                        let previous = self.branch;
                        self.branch = branch;
                        if let Err(e) = self.search(saved["request"].clone(), read, false, None) {
                            self.branch = previous;
                            return Err(e);
                        }
                        self.reveal(branch);
                        self.current_mut()?.restore_position(saved);
                        return Ok(json!({"message":"Recherche actualisée et filtres restaurés."}));
                    }
                    _ => return Err(STALE.into()),
                }
            }
        }
        let result = read(&req)?;
        self.records = result
            .as_array()
            .filter(|v| v.len() <= 100)
            .ok_or(INVALID)?
            .clone();
        if op == "records" || op == "forgetRecord" {
            self.tab = "records"
        }
        Ok(json!({"message":msg}))
    }
    pub(super) fn records_panel(&self, out: &mut String) {
        out.push_str(r#"<section class="card"><div class="between"><h2>Relevés et interventions</h2><button class="outline" data-op="records">Actualiser les reçus</button></div><p>Profil Windows et compte d’annuaire actuels · Conservation locale protégée pendant 30 jours, hors des exports. Les vérifications ne relancent aucune écriture.</p>"#);
        if self.records.is_empty() {
            out.push_str("<p>Depuis une recherche, mémorisez les critères. Depuis une fiche, conservez les groupes directs pour les comparer ultérieurement.</p></section>");
            return;
        }
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Date</th><th>Objet</th><th>Relevé ou opération</th><th>Vérification</th></tr></thead><tbody>"#);
        for (i, r) in self.records.iter().enumerate() {
            let role = field(r, "type");
            let title = match (role, field(r, "operation")) {
                ("search", _) => "Recherche",
                ("card", _) => "Groupes directs",
                (_, "Move") => "Déplacement",
                (_, "lapsRead") => "Consultation LAPS",
                (_, "lapsCopy") => "Copie du mot de passe LAPS",
                (_, "Rename") => "Renommage",
                (_, "userMove") => "Déplacement de l’utilisateur",
                (_, "groupMove") => "Déplacement du groupe AD",
                (_, "accountHarden") => "Renforcement des options du compte",
                (_, "accountEnforceExpiry") => "Rétablissement de l’expiration du mot de passe",
                (_, "accountDisable") => "Désactivation",
                (_, "accountExpiry") => "Expiration du compte",
                (_, "accountForceChange") => "Changement obligatoire du mot de passe",
                (_, "directoryEdit") => "Correction de fiche",
                (_, "ouCreate") => "Création de l’unité",
                (_, "leafDelete") => "Retrait définitif non récursif",
                (_, "recycleRestore") => "Restauration depuis la corbeille",
                (_, "ouDelete") => "Annulation de création d’unité",
                (_, "accountEnable") => "Réactivation",
                (_, "accountUnlock") => "Déverrouillage",
                (_, "passwordChange") => "Changement du mot de passe",
                (_, "passwordReset") => "Réinitialisation du mot de passe",
                (_, "groupAdd") => "Ajout au groupe",
                (_, "accountCreate") => "Création du compte",
                (_, "groupCreate") => "Création du groupe",
                (_, "groupDelete") => "Suppression du groupe",
                (_, "groupRemove") => "Retrait du groupe",
                _ => continue,
            };
            let status = match role {
                "search" => format!(
                    "Objets · {} · {}",
                    r["count"],
                    if r["baseline"].is_object() {
                        "Comparaison au retour"
                    } else {
                        "Critères seuls"
                    }
                ),
                "card" => format!(
                    "Groupes visibles · {}{}",
                    r["groups"].as_array().map_or(0, Vec::len),
                    if uncertain(r, "groups") {
                        " · relevé incomplet"
                    } else {
                        ""
                    }
                ),
                _ if r["managed"].is_string() => format!(
                    "Compte géré · {} · Expiration · {}",
                    field(r, "managed"),
                    formats::plain(field(r, "expiry"))
                ),
                _ => match field(r, "state") {
                    "verified" => "Vérifié après écriture",
                    "refused" => "Opération refusée ou interrompue avant modification",
                    "partial" => "Nom confirmé, rangement à vérifier",
                    "unknown" => "Résultat à contrôler",
                    _ => "Interrompu ou en cours",
                }
                .to_owned(),
            };
            let path = if role == "search" {
                field(&r["request"], "base")
            } else {
                field(r, "dn")
            };
            let _ = write!(
                out,
                r#"<tr><td>{}</td><td><strong>{}</strong><br><small>{}</small></td><td>{title}<br><small>{}</small>"#,
                formats::at(&r["time"]),
                e(field(r, "name")),
                e(path),
                e(&status)
            );
            if !field(&r["group"], "dn").is_empty() {
                let _ = write!(out, "<br>Groupe · {}", e(field(&r["group"], "dn")));
            }
            if let Some(ldap) = r["request"]["ldap"].as_str() {
                let _ = write!(out, "<br>LDAP · {}", e(ldap));
            }
            if !field(r, "resumedFrom").is_empty() {
                out.push_str("<br>Reprise après renommage");
            }
            if r["confirmedAt"].is_i64() {
                let _ = write!(
                    out,
                    "<br>État retrouvé le {}",
                    formats::at(&r["confirmedAt"])
                );
            }
            if r["reviewedAt"].is_i64() {
                let label = match field(r, "reviewOutcome") {
                    "seen" => "état attendu constaté",
                    "absent" => "état attendu non constaté",
                    _ => "à approfondir",
                };
                let _ = write!(
                    out,
                    "<br>Visa manuel du {} · {label}",
                    formats::at(&r["reviewedAt"])
                );
            }
            if !field(r, "destination").is_empty() {
                let _ = write!(out, "<br>Destination · {}", e(field(r, "destination")));
            }
            out.push_str(r#"</td><td><div class="actions">"#);
            let button = |out: &mut String, op: &str, label: &str| {
                let ldap = if op == "reopenSearch" && r["request"]["ldap"].is_string() {
                    r#" data-ldap="1""#
                } else {
                    ""
                };
                let _ = write!(
                    out,
                    r#"<button class="outline" data-op="{op}" data-key="{i}"{ldap}>{label}</button>"#
                );
            };
            if role == "search" {
                button(out, "reopenSearch", "Relire et reprendre")
            } else {
                if let Some(message) = receipt_guidance(r) {
                    let _ = write!(out, "<small>{message}</small>");
                } else if matches!(field(r, "operation"), "accountCreate" | "groupCreate")
                    && field(r, "id").is_empty() {
                    out.push_str("<small>Aucune identité confirmée. Contrôlez l’unité.</small>");
                } else {
                    button(out, "checkRecord", "Vérifier la fiche");
                }
                self.undo_choice(out, i, r);
                if role == "action"
                    && r["confirmedAt"].is_null()
                    && r["reviewedAt"].is_null()
                    && matches!(field(r, "state"), "unknown" | "partial" | "pending")
                {
                    let _ = write!(
                        out,
                        r#"<details class="ad-receipt-review"><summary>Consigner un contrôle manuel</summary><form class="stack"><select aria-label="Conclusion" name="outcome"><option value="unclear">À approfondir</option><option value="seen">État attendu constaté</option><option value="absent">État attendu non constaté</option></select><label><input type="checkbox" name="checked" required> Contrôle effectué séparément. Ce visa unique conserve le résultat technique.</label><button class="outline" data-op="reviewRecord" data-key="{i}">Enregistrer le visa local</button></form></details>"#
                    );
                }
                if role == "action"
                    && r["operation"] == "Rename"
                    && r["state"] == "partial"
                    && r["confirmedAt"].is_null()
                    && !field(r, "destinationId").is_empty()
                {
                    let _ = write!(
                        out,
                        r#"<button class="outline" data-view="Ou" data-rename="{}" data-key="{}">Vérifier le déplacement restant</button>"#,
                        e(field(r, "name")),
                        e(field(r, "token"))
                    );
                } else if role == "card" {
                    button(out, "recordA", "Placer en A");
                    button(out, "recordB", "Placer en B")
                }
            }
            if role != "action" {
                let _ = write!(
                    out,
                    r#"<details><summary>Retirer</summary><p>Effacer ce relevé local ?</p><button class="danger" data-op="forgetRecord" data-key="{i}">Confirmer le retrait</button></details>"#
                );
            }
            out.push_str("</div></td></tr>");
        }
        out.push_str("</tbody></table></div></section>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(i: usize) -> Value {
        json!({"id":format!("x{i}"),"kind":"computer","name":format!("BOX-{i:03}"),"enabled":false,
          "dn":format!("CN=BOX-{i:03},OU=Test,DC=example,DC=test")})
    }
    fn answer(items: &[Value]) -> Value {
        json!({"op":"list","rows":items})
    }
    fn no_query(_: &Value) -> Data {
        panic!("lecture inattendue")
    }
    #[test]
    fn le_responsable_facultatif_ne_change_pas_la_signature_d_une_recherche() {
        let scope = &crate::enterprise::active().scope;
        let old = json!({"id":"x1","kind":"user","name":"Exemple","enabled":true,
            "dn":format!("CN=Exemple,OU=Test,{scope}")});
        let mut current = old.clone();
        current["copyManager"] = json!(format!("CN=Pilote,OU=Test,{scope}"));
        assert_eq!(signature(&old), signature(&current));
        current["enabled"] = json!(false);
        assert_ne!(signature(&old), signature(&current));
    }
    #[test]
    fn search_resume_filters_by_guid_and_does_not_invent_deltas() {
        let mut s = State::default();
        let data = (0..88).map(row).collect::<Vec<_>>();
        let mut records = crate::directory::Directory::default();
        let input = json!({"op":"list","kind":"all"});
        s.run(&input, &[], &[], &mut |_| Ok(answer(&data))).unwrap();
        s.run(
            &json!({"op":"filter","state":"disabled","sort":"name"}),
            &[],
            &[],
            &mut no_query,
        )
        .unwrap();
        s.run(&json!({"op":"saveSearch"}), &[], &[], &mut |q| {
            records.records(q)
        })
        .unwrap();
        let mut second = State::default();
        second
            .run(&json!({"op":"records"}), &[], &[], &mut |q| {
                records.records(q)
            })
            .unwrap();
        let mut changed = data.clone();
        changed[0]["enabled"] = json!(true);
        second
            .run(
                &json!({"op":"reopenSearch","key":"0"}),
                &[],
                &[],
                &mut |q| {
                    if q["action"] == "DirectoryRecords" {
                        return records.records(q);
                    }
                    assert_eq!(q["op"], "list");
                    Ok(answer(&changed))
                },
            )
            .unwrap();
        let r = second.current().unwrap();
        assert!(r.changed.contains(&0));
        assert_eq!(r.filtered(&Index::new(&[])).len(), 87);
        let mut large = r.workspace_entry(&second.branches[0]);
        large.as_object_mut().unwrap().remove("baseline");
        let current = second.current_mut().unwrap();
        current.delta.clear();
        current.restore_position(&large);
        assert!(current.delta.is_empty());
    }
    #[test]
    fn card_comparison_uses_only_groups_never_lockout_events_and_rejects_stale_entries() {
        let mut a = State::default();
        let mut user = row(1);
        user["groups"] = json!(["CN=Services,OU=Test,DC=example,DC=test"]);
        user["recentLockouts"] = json!({"caller":"PRIVATE_MARKER"});
        user["members"] = json!(["PRIVATE_MARKER"]);
        a.run(&json!({"op":"list","kind":"all"}), &[], &[], &mut |_| {
            Ok(answer(&[row(1)]))
        })
        .unwrap();
        a.run(&json!({"op":"peek","key":"0"}), &[], &[], &mut no_query)
            .unwrap();
        a.run(&json!({"op":"detail"}), &[], &[], &mut |_| {
            Ok(json!({"op":"detail","rows":[user]}))
        })
        .unwrap();
        let mut d = crate::directory::Directory::default();
        a.run(
            &json!({"op":"saveCard","groups":"PRIVATE_MARKER"}),
            &[],
            &[],
            &mut |q| {
                assert!(!q.to_string().contains("PRIVATE_MARKER"));
                d.records(q)
            },
        )
        .unwrap();
        let mut b = State::default();
        b.run(&json!({"op":"records"}), &[], &[], &mut |q| d.records(q))
            .unwrap();
        b.run(&json!({"op":"recordA","key":"0"}), &[], &[], &mut |q| {
            d.records(q)
        })
        .unwrap();
        assert_eq!(b.pair[0].as_ref().unwrap()["groups"], user["groups"]);
        assert!(b
            .run(&json!({"op":"recordB","key":"0"}), &[], &[], &mut |_| Ok(
                json!([])
            ))
            .is_err());
    }
    #[test]
    fn deletion_receipts_only_offer_meaningful_checks() {
        let mut s = State::default();
        let mut r = row(1);
        r["type"] = json!("action");
        r["operation"] = json!("leafDelete");
        for (kind, state, expected) in [
            ("ou", "unknown", "unité parente"),
            ("ou", "verified", "unité parente"),
            ("computer", "verified", "Absence vérifiée"),
            ("user", "verified", "Absence vérifiée"),
        ] {
            r["kind"] = json!(kind);
            r["state"] = json!(state);
            s.records = vec![r.clone()];
            let mut html = String::new();
            s.records_panel(&mut html);
            assert!(html.contains(expected) && !html.contains("checkRecord"));
            assert!(s.check_record(&r, &mut no_query).unwrap().contains(expected));
        }
        r["state"] = json!("unknown");
        s.records = vec![r.clone()];
        let mut html = String::new();
        s.records_panel(&mut html);
        assert!(html.contains("checkRecord") && html.contains("reviewRecord"));
        let message = s
            .check_record(&r, &mut |q| {
                assert_eq!(q["action"], "DirectoryBrowse");
                assert_eq!(q["op"], "identity");
                assert_eq!(q["id"], r["id"]);
                Ok(answer(&[]))
            })
            .unwrap();
        assert!(message.contains("Reçu inchangé"));
        assert_eq!(s.records, vec![r]);
    }
    #[test]
    fn group_move_receipt_does_not_assume_distribution() {
        let mut s = State::default();
        s.records = vec![json!({"type":"action","operation":"groupMove","kind":"group"})];
        let mut html = String::new();
        s.records_panel(&mut html);
        assert!(html.contains("Déplacement du groupe AD") && !html.contains("distribution"));
    }
    #[test]
    fn confirmed_identity_never_follows_a_reused_name_or_repeats_a_write() {
        let mut s = State::default();
        let mut r = row(1);
        r["type"] = json!("action");
        r["operation"] = json!("Move");
        r["token"] = json!("receipt");
        let mut current = r.clone();
        current["dns"] = json!(format!("BOX-001.{}", crate::enterprise::active().domain));
        current["account"] = json!("BOX-001$");
        assert!(machine_matches(&r, &current));
        current["dns"] = json!("old.example.test");
        assert!(!machine_matches(&r, &current));
        let input = json!({"op":"checkRecord","key":"0"});
        s.run(&json!({"op":"records"}), &[], &[], &mut |_| Ok(json!([r])))
            .unwrap();
        let mut queries = vec![];
        assert!(s
            .run(&input, &[], &[], &mut |q| {
                queries.push(field(q, "op").to_string());
                if q["action"] == "DirectoryRecords" {
                    return Ok(json!([r]));
                }
                assert_eq!(q["action"], "DirectoryBrowse");
                current["id"] = json!("other");
                Ok(answer(&[current.clone()]))
            })
            .is_err());
        assert_eq!(queries, ["read", "identity"]);
        assert!(s.current().is_none());
    }
}
