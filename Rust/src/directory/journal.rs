//! Historique d'annuaire local au profil Windows. Le contrôleur construit
//! chaque entrée à partir de la fiche ou du plan déjà validé côté natif.
use super::*;
use ring::digest::{digest, SHA256};

const UNAVAILABLE: &str = "Relevés locaux d’annuaire inaccessibles. Vérifiez le profil Windows.";
const FULL: &str = "Journal du profil Windows saturé. Dans Relevés et interventions, vérifiez les reçus en attente ou retirez d’anciens relevés avec leur compte d’origine.";
const SNAPSHOTS_FULL: &str = "Plafond partagé du profil Windows atteint (30 relevés ou 85 000 octets). Retirez d’anciens relevés avec leur compte d’origine dans Relevés et interventions.";
const EXPIRED: &str = "Relevé absent ou expiré. Rouvrez les relevés locaux.";
const MAX_BYTES: usize = 119_000;
const LIMIT: usize = 100;
const SNAPSHOT_BYTES: usize = 85_000;
const SNAPSHOT_LIMIT: usize = 30;
const LIFE: i64 = 30 * 86400;

enum Access {
    Read,
    Remove,
    SaveSnapshot,
    Receipt,
}

fn scope_key(domain: &str, scope: &str, account: Option<&str>) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    let text = json!([
        domain.to_lowercase(),
        scope.to_lowercase(),
        account.map(str::to_lowercase)
    ]);
    URL_SAFE_NO_PAD.encode(digest(&SHA256, text.to_string().as_bytes()))
}

// Le pilote distingue un refus certain d’une réponse perdue après envoi.
// Un échec du contexte Windows au retour reste indéterminé.
#[cfg(any(windows, test))]
pub(super) fn classify_change(result: Data) -> Data {
    Ok(result.unwrap_or_else(|message| json!({"verified":false,"refused":true,"message":message})))
}

fn edit(owner: &str, access: Access, f: impl FnOnce(&mut Vec<Value>, i64) -> Data) -> Data {
    let now = crate::clock::utc().unix_timestamp();
    let apply = |book: &mut Vec<Value>| -> Data {
        if book.iter().any(|r| {
            r["owner"].as_str().is_none()
                || r["time"].as_i64().is_none()
                || r["token"].as_str().is_none()
        }) {
            return Err(UNAVAILABLE.into());
        }
        book.retain(|r| r["time"].as_i64().unwrap_or_default() > now - LIFE);
        let mut own = book
            .iter()
            .filter(|r| r["owner"] == owner)
            .cloned()
            .collect();
        let data = f(&mut own, now)?;
        if matches!(access, Access::Read) {
            return Ok(data);
        }
        book.retain(|r| r["owner"] != owner);
        book.extend(own);
        book.sort_by_key(|r| r["time"].as_i64());
        // D’anciens profils appliquaient la réserve séparément par compte.
        // Les consulter et les réduire doit rester possible en plusieurs fois.
        if matches!(access, Access::Remove) {
            return Ok(data);
        }
        // Le plafond porte sur le profil entier, sous le même verrou que
        // l’écriture. Seules les lignes du compte actif ont été passées à f.
        if matches!(access, Access::SaveSnapshot) {
            let saved = book
                .iter()
                .filter(|r| r["type"] != "action")
                .collect::<Vec<_>>();
            if saved.len() > SNAPSHOT_LIMIT || book_to_bytes(&saved) > SNAPSHOT_BYTES {
                return Err(SNAPSHOTS_FULL.into());
            }
        }
        while book.len() > LIMIT || book_to_bytes(book) > MAX_BYTES {
            let ready = |r: &Value| {
                (matches!(access, Access::Receipt) || r["owner"] == owner)
                    && r["type"] == "action"
                    && (r["state"] == "verified"
                        || r["state"] == "refused"
                        || r["confirmedAt"].is_i64())
            };
            // Une consultation LAPS part avant le reçu d’une modification. La plus récente reste.
            let old = book.len().saturating_sub(1);
            let Some(i) = book[..old]
                .iter()
                .position(|r| ready(r) && laps(r))
                .or_else(|| book.iter().position(ready))
            else {
                return Err(FULL.into());
            };
            book.remove(i);
        }
        Ok(data)
    };
    // Le motif précis vient d’ici. Un refus du registre ou de Windows garde le motif général.
    let mut own = None;
    crate::prefs::update_directory(|book| apply(book).inspect_err(|e| own = Some(e.clone())))
        .map_err(|_| own.unwrap_or_else(|| UNAVAILABLE.into()))
}
/// Contenu pour les données locales, tous comptes de ce profil réunis. `actions` choisit les
/// reçus, sinon les relevés. Un reçu sans issue connue reste : l’annulation et la reprise le lisent.
#[cfg(any(windows, test))]
pub(crate) fn stock(text: &str, actions: bool) -> Option<crate::local::Stock> {
    let mut book: Vec<Value> = serde_json::from_str(text).ok()?;
    if book.iter().any(|r| r["time"].as_i64().is_none()) {
        return None;
    }
    let limit = crate::clock::utc().unix_timestamp() - LIFE;
    book.retain(|r| r["time"].as_i64().unwrap_or_default() > limit);
    let mine = |r: &Value| (r["type"] == "action") == actions;
    let settled = |r: &Value| {
        !actions || r["state"] == "verified" || r["state"] == "refused" || r["confirmedAt"].is_i64()
    };
    let last = book.iter().filter(|r| mine(r)).filter_map(|r| r["time"].as_u64()).max();
    let count = book.iter().filter(|r| mine(r) && settled(r)).count();
    let held = book.iter().filter(|r| mine(r) && !settled(r)).count();
    book.retain(|r| !mine(r) || !settled(r));
    Some(crate::local::Stock { count, held, last, rest: serde_json::to_string(&book).ok()? })
}
fn laps(record: &Value) -> bool {
    matches!(field(record, "operation"), "lapsRead" | "lapsCopy")
}
/// Inscrit une consultation ou une copie, puis rend les derniers reçus de ce compte.
pub(super) fn laps_receipt(owner: &str, record: Value) -> Data {
    insert(owner, record)?;
    edit(owner, Access::Read, |rows, _| {
        Ok(rows
            .iter()
            .rev()
            .filter(|r| laps(r))
            .take(8)
            .map(|r| json!({"time":r["time"],"operation":r["operation"],"name":r["name"],"managed":r["managed"],"expiry":r["expiry"]}))
            .collect())
    })
}
fn book_to_bytes<T: serde::Serialize>(rows: &[T]) -> usize {
    serde_json::to_vec(rows).map_or(usize::MAX, |v| v.len())
}
fn insert(owner: &str, mut record: Value) -> Result<String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| UNAVAILABLE)?;
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let access = if record["type"] == "action" {
        Access::Receipt
    } else {
        Access::SaveSnapshot
    };
    edit(owner, access, |book, now| {
        // Même verrou que l’insertion. Deux fenêtres ne peuvent jamais
        // réserver en parallèle l’annulation de la même création.
        if record["type"] == "action" && record["operation"] == "ouDelete" {
            let proof = super::ou_undo::receipt(book, &record, now)?;
            if proof != record["proof"] {
                return Err(super::ou_undo::BLOCKED.into());
            }
            record.as_object_mut().ok_or(EXPIRED)?.remove("proof");
        }
        record["token"] = json!(token);
        record["owner"] = json!(owner);
        record["time"] = json!(now);
        book.push(record);
        Ok(Value::Null)
    })?;
    Ok(token)
}
pub(super) fn recent_ou(owner: &str, object: &Value) -> Data {
    edit(owner, Access::Read, |book, now| {
        super::ou_undo::receipt(book, object, now)
    })
}
fn finish(owner: &str, token: &str, state: &str, reply: Option<&Value>) -> Data {
    edit(owner, Access::Receipt, |rows, _| {
        let entry = rows
            .iter_mut()
            .find(|r| r["token"] == token && r["type"] == "action" && r["state"] == "pending")
            .ok_or(EXPIRED)?;
        if matches!(field(entry, "operation"), "accountCreate" | "groupCreate" | "ouCreate") && state == "verified" {
            let id = reply
                .and_then(|v| v["id"].as_str())
                .filter(|s| super::group_lifecycle::guid(s))
                .ok_or(EXPIRED)?;
            entry["id"] = json!(id);
            if entry["operation"] == "ouCreate" {
                entry["createdStamp"] = json!(reply.and_then(|v| v["createdStamp"].as_str()));
            }
        }
        entry["state"] = json!(state);
        Ok(Value::Null)
    })
}
fn snapshot(owner: &str, req: &Value) -> Data {
    match field(req, "op") {
        "save" => {
            let value = &req["item"];
            if !matches!(field(value, "type"), "search" | "card") {
                return Err(UNAVAILABLE.into());
            }
            insert(owner, value.clone())?;
        }
        "remove" => {
            edit(owner, Access::Remove, |rows, _| {
                let i = rows
                    .iter()
                    .position(|r| r["token"] == req["token"] && r["type"] != "action")
                    .ok_or(EXPIRED)?;
                rows.remove(i);
                Ok(Value::Null)
            })?;
        }
        "review" => {
            if !matches!(field(req, "outcome"), "seen" | "absent" | "unclear") {
                return Err(UNAVAILABLE.into());
            }
            edit(owner, Access::Receipt, |rows, now| {
                let r = rows
                    .iter_mut()
                    .find(|r| {
                        r["type"] == "action"
                            && r["token"] == req["token"]
                            && matches!(field(r, "state"), "unknown" | "partial" | "pending")
                            && r["state"] == req["expected"]
                            && r["confirmedAt"].is_null()
                            && r["reviewedAt"].is_null()
                    })
                    .ok_or(EXPIRED)?;
                r["reviewedAt"] = json!(now);
                r["reviewOutcome"] = req["outcome"].clone();
                Ok(Value::Null)
            })?;
        }
        "observed" => {
            edit(owner, Access::Receipt, |rows, now| {
                let r = rows
                    .iter_mut()
                    .find(|r| r["type"] == "action" && r["token"] == req["token"])
                    .ok_or(EXPIRED)?;
                r["confirmedAt"] = json!(now);
                Ok(Value::Null)
            })?;
        }
        "read" => (),
        _ => return Err(UNAVAILABLE.into()),
    }
    edit(owner, Access::Read, |rows, _| {
        Ok(Value::Array(
            rows.iter()
                .rev()
                .map(|r| {
                    let mut safe = r.clone();
                    if let Some(obj) = safe.as_object_mut() {
                        obj.remove("owner");
                    }
                    safe
                })
                .collect(),
        ))
    })
}
pub(super) fn guid_value(bytes: [u8; 16]) -> String {
    #[cfg(any(windows, test))]
    {
        browse::guid(bytes)
    }
    #[cfg(not(any(windows, test)))]
    {
        let _ = bytes;
        String::new()
    }
}

const CHANGED: &str =
    "Le poste ou l’unité diffère du reçu. Relisez la fiche avant de préparer un rangement.";

fn partial_rename(owner: &str, token: &str, name: &str) -> Data {
    if token.is_empty() || name.is_empty() {
        return Err(EXPIRED.into());
    }
    edit(owner, Access::Read, |rows, _| {
        rows.iter()
            .find(|r| {
                r["token"] == token
                    && r["type"] == "action"
                    && r["operation"] == "Rename"
                    && r["kind"] == "computer"
                    && r["state"] == "partial"
                    && r["confirmedAt"].is_null()
                    && r["name"] == name
                    && !field(r, "destination").is_empty()
                    && !field(r, "destinationId").is_empty()
            })
            .cloned()
            .ok_or_else(|| EXPIRED.into())
    })
}

// L'ancien reçu ne vaut jamais plan. La relecture normale a contrôlé le
// compte machine. Exiger aussi les deux GUID, le nom DNS et l'unité d'origine.
fn remaining_move(plan: &Plan, receipt: &Value) -> Result<()> {
    let Change::Move(ou) = &plan.change else {
        return Err(CHANGED.into());
    };
    let (rdn, parent) = split_dn(&plan.machine.dn).ok_or(CHANGED)?;
    let (_, source) = split_dn(field(receipt, "dn")).ok_or(CHANGED)?;
    if plan.machine.guid == [0; 16]
        || ou.guid == [0; 16]
        || receipt["id"] != guid_value(plan.machine.guid)
        || receipt["destinationId"] != guid_value(ou.guid)
        || receipt["name"] != plan.target
        || !rdn.eq_ignore_ascii_case(&format!("CN={}", plan.target))
        || !ou.dn.eq_ignore_ascii_case(field(receipt, "destination"))
        || !parent.eq_ignore_ascii_case(source)
        || parent.eq_ignore_ascii_case(&ou.dn)
    {
        return Err(CHANGED.into());
    }
    plan.machine.check(&plan.target, true)
}
impl Directory {
    pub(crate) fn prepare_remaining_move(&mut self, req: &Value) -> Data {
        self.clear_plans();
        let name = target(field(req, "target"))?;
        let token = field(req, "resumeReceipt");
        let owner = self.journal_owner()?;
        let saved = partial_rename(&owner, token, &name)?;
        // Ni le DN ni les critères de recherche ne proviennent de la vue.
        let mut data =
            self.run(&json!({"action":"FindOU","target":name,"siteDN":saved["destination"]}))?;
        let mut pending = self.pending.take().ok_or(RECALC)?;
        remaining_move(&pending.plan, &saved)?;
        pending.resumed_from = Some(token.into());
        self.pending = Some(pending);
        data["Reason"]=json!("Nom et unités vérifiés sur le même poste. Seul le déplacement sera proposé, après confirmation.");
        Ok(data)
    }
    pub(super) fn journal_owner(&self) -> Result<String> {
        self.with_account(Scope::Directory, |c| {
            let context =
                json!([active().scope, active().parent, self.directory_profile()]).to_string();
            Ok(scope_key(
                &active().domain,
                &context,
                c.map(|v| v.user.as_str()),
            ))
        })
    }
    pub(crate) fn records(&mut self, req: &Value) -> Data {
        self.expire();
        let owner = self.journal_owner()?;
        if req["op"] == "undo" {
            let rows = snapshot(&owner, &json!({"op":"read"}))?;
            let receipt = rows.as_array().and_then(|r| r.iter().find(|r| r["token"] == req["token"]));
            return self.before(&owner, receipt.ok_or(EXPIRED)?);
        }
        let mut rows = snapshot(&owner, req)?;
        self.annotate(&owner, &mut rows);
        Ok(rows)
    }
    pub(crate) fn recorded_recovery(
        &mut self,
        req: &Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        let o = &req["object"];
        let mut item = json!({"type":"action","operation":req["operation"],"kind":o["kind"],
            "name":o["name"],"id":o["id"],"dn":o["dn"],"state":"pending","inverse":req});
        match field(req, "action") {
            "DirectoryEdit" => self.change_edit(req, item, stop),
            "DirectoryGroup" => self.change_group(req, stop),
            "DirectoryArrival" => {
                // Un compte créé ne s’annule pas : la demande n’a pas à rester dans le coffre.
                item["inverse"].take();
                self.create_account(req, item, stop)
            }
            "DirectoryMembership" => {
                super::membership::question(req)?;
                item["group"] = req["group"].clone();
                self.recorded(item, |directory| directory.membership(req, stop))
            }
            "DirectoryPassword" => self.password(req, item, stop),
            "DirectoryRecover" => self.recorded(item, |directory| directory.recover(req, stop)),
            _ => Err("Intervention inconnue.".into()),
        }
    }
    pub(crate) fn recorded_plan(&mut self, v: &Value) -> Data {
        let p = self
            .pending
            .as_ref()
            .filter(|p| p.armed.get())
            .ok_or(RECALC)?;
        let plan = &p.plan;
        let (op, target, ou) = match &plan.change {
            Change::Move(ou) => ("Move", plan.target.as_str(), Some(ou)),
            Change::Rename { name, .. } => ("Rename", name.as_str(), plan.move_after_rename()),
        };
        let owner = self.journal_owner()?;
        let previous = p.resumed_from.clone();
        if let Some(token) = previous.as_deref() {
            remaining_move(plan, &partial_rename(&owner, token, target)?)?;
        }
        // Un renommage suivi d’un déplacement a deux effets : son inverse n’est pas proposé.
        let inverse = (op == "Move" || ou.is_none()).then(|| json!({"operation":op,"object":{
            "kind":"computer","id":guid_value(plan.machine.guid),"dn":plan.machine.dn,"name":plan.target},
            "destination":ou.map(|o|json!({"dn":o.dn}))}));
        let item = json!({"type":"action","inverse":inverse,"operation":op,"name":target,"before":plan.target,
            "id":guid_value(plan.machine.guid),"kind":"computer","dn":plan.machine.dn,
            "destination":ou.map(|o|o.dn.as_str()),"destinationId":ou.map(|o|guid_value(o.guid)),
            "resumedFrom":previous,"state":"pending"});
        let mut result = self.recorded(item, |directory| directory.run(v))?;
        if let Some(token) = previous.filter(|_| result["Moved"] == true) {
            if snapshot(&owner, &json!({"op":"observed","token":token})).is_err() {
                result["message"] =
                    json!("Déplacement confirmé. Le reçu de renommage reste à vérifier.");
            }
        }
        Ok(result)
    }
    pub(super) fn recorded(&mut self, mut item: Value, act: impl FnOnce(&mut Self) -> Data) -> Data {
        use crate::effects::{left, Effect};
        let op = field(&item, "operation").to_owned();
        let owner = self.journal_owner()?;
        let before = self.undoable(&mut item);
        // Inscrire l'intention AVANT l'opération. Une interruption ne vaut
        // ni échec certain ni autorisation de rejouer une écriture.
        let token = match insert(&owner, item) {
            Ok(token) => token,
            Err(error) => {
                self.clear_plans();
                return Err(format!("Aucune opération envoyée. {error}"));
            }
        };
        let mut reply = act(self);
        let state = match &reply {
            Ok(data) if data["refused"] == true => "refused",
            Ok(data)
                if data["verified"] == true
                    || data["Moved"] == true
                    || (op == "Rename"
                        && data["Confirmed"] == true
                        && data["Partial"] == false) =>
            {
                "verified"
            }
            Ok(data) if op == "Rename" && data["Confirmed"] == true => "partial",
            // Un poste resté en place n’a pas de résultat à vérifier.
            Err(_) if matches!(left(), Effect::None | Effect::Refused) => "refused",
            _ => "unknown",
        };
        if finish(&owner, &token, state, reply.as_ref().ok()).is_err() {
            if let Ok(data) = reply.as_mut() {
                data["message"] = json!(format!(
                    "{} Le reçu local reste à vérifier. Ne rejouez pas l’ordre.",
                    field(data, "message")
                ));
            }
        } else if let (Some(request), "verified", Ok(data)) = (&before, state, reply.as_mut()) {
            let note = Self::keep_before(&owner, &token, request, data);
            if !note.is_empty() {
                data["message"] = json!(format!("{}{note}", field(data, "message")));
            }
        }
        reply
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fresh_plan_for_both_original_objects_can_resume_a_partial_rename() {
        let name = "UNIT-012";
        let machine = Machine {
            guid: [3; 16],
            dn: format!("CN={name},OU=Source,{PARENT}"),
            dns: format!("{name}.{DOMAIN}"),
        };
        let destination = Unit {
            guid: [4; 16],
            name: "Cible".into(),
            dn: format!("OU=Cible,{PARENT}"),
        };
        let plan = Plan {
            target: name.into(),
            machine,
            change: Change::Move(destination.clone()),
        };
        let receipt = json!({"name":name,"type":"action","operation":"Rename","kind":"computer","state":"partial",
            "dn":format!("CN=OLD,OU=Source,{PARENT}"), "destination":destination.dn,
            "id":guid_value(plan.machine.guid),"destinationId":guid_value(destination.guid)});
        let token = insert("A", receipt.clone()).unwrap();
        assert!(partial_rename("B", &token, name).is_err());
        assert!(partial_rename("A", &token, "OLD").is_err());
        remaining_move(&plan, &partial_rename("A", &token, name).unwrap()).unwrap();
        for (key, value) in [
            ("id", guid_value([6; 16])),
            ("destinationId", guid_value([7; 16])),
            ("destination", format!("OU=Autre,{PARENT}")),
            ("dn", format!("CN=OLD,OU=Autre,{PARENT}")),
            ("name", "OLD".to_string()),
        ] {
            let mut other = receipt.clone();
            other[key] = json!(value);
            assert!(remaining_move(&plan, &other).is_err());
        }
        let mut wrong = plan.clone();
        wrong.machine.dns.clear();
        assert!(remaining_move(&wrong, &receipt).is_err());
        wrong = plan.clone();
        wrong.change = Change::Rename {
            name: "AUTRE".into(),
            follow: None,
        };
        assert!(remaining_move(&wrong, &receipt).is_err());
        snapshot("A", &json!({"op":"observed","token":token})).unwrap();
        assert!(partial_rename("A", &token, name).is_err());
    }
    fn reset() {
        crate::prefs::memory::put(crate::prefs::Sealed::Directory, None);
    }

    #[test]
    fn undo_claim_is_atomic_scoped_and_unavailable_after_a_lost_reply() {
        reset();
        let id = "11111111-2222-4333-8444-555555555555";
        let parent = "22222222-2222-4333-8444-555555555555";
        let mut item = json!({"type":"action","kind":"ou","operation":"ouCreate","state":"pending",
            "dn":format!("OU=Exemple,OU=Test,{}",active().scope),"parentId":parent,"id":"","name":"Exemple"});
        let token = insert("A", item.clone()).unwrap();
        item["id"] = json!(id);
        assert!(recent_ou("A", &item).is_err());
        let reply = json!({"id":id,"createdStamp":format!("{parent}:100")});
        finish("A", &token, "verified", Some(&reply)).unwrap();
        assert!(recent_ou("B", &item).is_err());
        let proof = recent_ou("A", &item).unwrap();
        item["operation"] = json!("ouDelete");
        assert!(insert("A", item.clone()).is_err());
        item["proof"] = proof;
        assert!(insert("B", item.clone()).is_err());
        let prior = insert("A", item.clone()).unwrap();
        assert!(insert("A", item.clone()).is_err());
        finish("A", &prior, "unknown", None).unwrap();
        assert!(insert("A", item).is_err());
        let rows = snapshot("A", &json!({"op":"read"})).unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 2);
        assert!(rows[0].get("proof").is_none());
    }

    #[test]
    fn manual_review_never_certifies_an_uncertain_result_or_replays_it() {
        reset();
        let token = insert("A", json!({"state":"unknown","type":"action"})).unwrap();
        let mut req =
            json!({"op":"review","outcome":"free text","token":token,"expected":"unknown"});
        assert!(snapshot("A", &req).is_err());
        req["outcome"] = json!("seen");
        assert!(snapshot("B", &req).is_err());
        let rows = snapshot("A", &req).unwrap();
        assert_eq!(rows[0]["state"], "unknown");
        assert!(rows[0]["confirmedAt"].is_null());
        assert_eq!(rows[0]["reviewOutcome"], "seen");
        assert!(snapshot("A", &req).is_err());
    }
    #[test]
    fn snapshot_count_is_shared_but_read_and_delete_are_private() {
        reset();
        let read = json!({"op":"read"});
        let first = insert("a", json!({"type":"card"})).unwrap();
        for i in 1..SNAPSHOT_LIMIT {
            insert(if i % 2 == 0 { "a" } else { "b" }, json!({"type":"search"})).unwrap();
        }
        assert_eq!(snapshot("b", &read).unwrap().as_array().unwrap().len(), 15);
        assert_eq!(
            insert("c", json!({"type":"card"})).unwrap_err(),
            SNAPSHOTS_FULL
        );
        assert_eq!(snapshot("c", &read).unwrap(), json!([]));
        let remove = json!({"op":"remove","token":first});
        assert_eq!(snapshot("b", &remove).unwrap_err(), EXPIRED);
        let receipt = insert("c", json!({"type":"action","state":"pending"})).unwrap();
        finish("c", &receipt, "verified", None).unwrap();
        assert_eq!(snapshot("c", &read).unwrap()[0]["state"], "verified");
        snapshot("a", &remove).unwrap();
        insert("b", json!({"type":"card"})).unwrap();
        assert_eq!(snapshot("a", &read).unwrap().as_array().unwrap().len(), 14);
    }

    #[test]
    fn snapshot_bytes_are_shared_and_receipts_keep_their_reserve() {
        reset();
        let item = json!({"type":"search","data":"é".repeat(22_000)});
        insert("a", item.clone()).unwrap();
        assert_eq!(insert("b", item).unwrap_err(), SNAPSHOTS_FULL);
        assert_eq!(snapshot("b", &json!({"op":"read"})).unwrap(), json!([]));
        insert("b", json!({"type":"card","data":"x".repeat(40_000)})).unwrap();
        insert(
            "c",
            json!({"type":"action","state":"pending","data":"x".repeat(30_000)}),
        )
        .unwrap();
    }

    #[test]
    fn legacy_overflow_can_be_read_and_reduced_incrementally() {
        reset();
        let now = crate::clock::utc().unix_timestamp();
        let old = [("a", "one"), ("a", "two"), ("b", "three"), ("b", "four")].map(|(owner, token)| {
            json!({"owner":owner,"time":now,"token":token,"type":"card","data":"x".repeat(29_500)})
        });
        let text = serde_json::to_string(&old).unwrap();
        crate::prefs::memory::put(crate::prefs::Sealed::Directory, Some(Some(&text)));
        let read = json!({"op":"read"});
        let remove = |id| json!({"op":"remove","token":id});
        assert_eq!(snapshot("b", &read).unwrap().as_array().unwrap().len(), 2);
        assert_eq!(snapshot("b", &remove("one")).unwrap_err(), EXPIRED);
        assert_eq!(
            snapshot("a", &remove("one"))
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            insert("a", json!({"type":"card"})).unwrap_err(),
            SNAPSHOTS_FULL
        );
        snapshot("b", &remove("four")).unwrap();
        insert("a", json!({"type":"search"})).unwrap();
        assert_eq!(snapshot("b", &read).unwrap()[0]["token"], "three");
    }

    #[test]
    fn a_new_snapshot_cannot_evict_another_accounts_receipt() {
        reset();
        insert(
            "a",
            json!({"type":"action","state":"verified","data":"x".repeat(80_000)}),
        )
        .unwrap();
        assert_eq!(
            insert("b", json!({"type":"card","data":"x".repeat(40_000)})).unwrap_err(),
            FULL
        );
        assert_eq!(
            snapshot("a", &json!({"op":"read"})).unwrap()[0]["state"],
            "verified"
        );
    }

    #[test]
    fn isolated_records_retain_uncertain_receipts_and_delete_only_the_selected_snapshot() {
        reset();
        let a = scope_key("example.test", "ou=Nord", Some("Compte-1"));
        let b = scope_key("example.test", "ou=Nord", Some("Compte-2"));
        assert_ne!(a, b);
        assert_ne!(a, scope_key("example.test", "ou=Sud", Some("Compte-1")));
        let token = insert(&a, json!({"type":"action","state":"pending"})).unwrap();
        let other = insert(&a, json!({"type":"card"})).unwrap();
        let read = json!({"op":"read"});
        assert_eq!(snapshot(&b, &read).unwrap(), json!([]));
        assert!(finish(&b, &token, "verified", None).is_err());
        let items = snapshot(&a, &read).unwrap();
        assert_eq!(items[1]["state"], "pending");
        assert!(items[0].get("owner").is_none());
        assert!(snapshot(&a, &json!({"op":"remove","token":token})).is_err());
        finish(&a, &token, "partial", None).unwrap();
        assert!(finish(&a, &token, "verified", None).is_err());
        let rest = snapshot(&a, &json!({"op":"remove","token":other})).unwrap();
        assert_eq!(rest[0]["state"], "partial");
        assert!(insert(&a, json!({"type":"card","data":"x".repeat(MAX_BYTES)})).is_err());
        assert_eq!(snapshot(&a, &read).unwrap(), rest);
    }
}

#[test]
fn confirmed_rejection_is_distinct_from_an_ambiguous_network_result() {
    let denied = classify_change(Err("Refus".into())).unwrap();
    assert_eq!(denied["refused"], true);
    assert_eq!(denied["verified"], false);
    let unknown = json!({"verified":false,"message":"À vérifier"});
    assert_eq!(classify_change(Ok(unknown.clone())).unwrap(), unknown);
}
