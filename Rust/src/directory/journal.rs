//! Historique d'annuaire local au profil Windows. Le contrôleur construit
//! chaque entrée à partir de la fiche ou du plan déjà validé côté natif.
use super::*;
use ring::digest::{digest, SHA256};
use time::OffsetDateTime;

const UNAVAILABLE: &str = "Relevés locaux d’annuaire inaccessibles. Vérifiez le profil Windows.";
const FULL: &str =
    "Espace des relevés plein. Retirez d’anciens relevés dans Relevés et interventions.";
const EXPIRED: &str = "Relevé absent ou expiré. Rouvrez les relevés locaux.";
const MAX_BYTES: usize = 119_000;
const LIMIT: usize = 100;
const LIFE: i64 = 30 * 86400;

fn scope_key(domain: &str, scope: &str, account: Option<&str>) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    let text = json!([
        domain.to_lowercase(),
        scope.to_lowercase(),
        account.map(str::to_lowercase)
    ]);
    URL_SAFE_NO_PAD.encode(digest(&SHA256, text.to_string().as_bytes()))
}

fn edit(owner: &str, f: impl FnOnce(&mut Vec<Value>, i64) -> Data) -> Data {
    let now = OffsetDateTime::now_utc().unix_timestamp();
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
        book.retain(|r| r["owner"] != owner);
        book.extend(own);
        book.sort_by_key(|r| r["time"].as_i64());
        while book.len() > LIMIT || book_to_bytes(book) > MAX_BYTES {
            let Some(i) = book.iter().position(|r| {
                r["type"] == "action" && (r["state"] == "verified" || r["confirmedAt"].is_i64())
            }) else {
                return Err(FULL.into());
            };
            book.remove(i);
        }
        Ok(data)
    };
    #[cfg(all(windows, not(test)))]
    {
        crate::prefs::update_directory(apply).map_err(|msg| {
            if matches!(msg.as_str(), FULL | EXPIRED) {
                msg
            } else {
                UNAVAILABLE.into()
            }
        })
    }
    #[cfg(any(test, not(windows)))]
    {
        // Les tests ne doivent jamais ouvrir les relevés du technicien.
        thread_local! { static LOCAL: std::cell::RefCell<Vec<Value>>=const{std::cell::RefCell::new(Vec::new())}; }
        LOCAL.with(|cell| {
            let mut rows = cell.borrow().clone();
            let out = apply(&mut rows)?;
            *cell.borrow_mut() = rows;
            Ok(out)
        })
    }
}
fn book_to_bytes(rows: &[Value]) -> usize {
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
    edit(owner, |book, now| {
        record["token"] = json!(token);
        record["owner"] = json!(owner);
        record["time"] = json!(now);
        // Les relevés facultatifs laissent de la place aux reçus d'intervention.
        if record["type"] != "action" {
            let saved = book
                .iter()
                .filter(|r| r["type"] != "action")
                .collect::<Vec<_>>();
            if saved.len() >= 30
                || serde_json::to_vec(&saved).map_err(|_| FULL)?.len() + record.to_string().len()
                    > 85_000
            {
                return Err(FULL.into());
            }
        }
        book.push(record);
        Ok(Value::Null)
    })?;
    Ok(token)
}
fn finish(owner: &str, token: &str, state: &str) -> Data {
    edit(owner, |rows, _| {
        let entry = rows
            .iter_mut()
            .find(|r| r["token"] == token && r["type"] == "action" && r["state"] == "pending")
            .ok_or(EXPIRED)?;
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
            edit(owner, |rows, _| {
                let i = rows
                    .iter()
                    .position(|r| r["token"] == req["token"] && r["type"] != "action")
                    .ok_or(EXPIRED)?;
                rows.remove(i);
                Ok(Value::Null)
            })?;
        }
        "observed" => {
            edit(owner, |rows, now| {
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
    edit(owner, |rows, _| {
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
impl Directory {
    fn journal_owner(&self) -> Result<String> {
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
        snapshot(&self.journal_owner()?, req)
    }
    pub(crate) fn recorded_recovery(
        &mut self,
        req: &Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        let o = &req["object"];
        let item = json!({"type":"action","operation":req["operation"],"kind":o["kind"],
            "name":o["name"],"id":o["id"],"dn":o["dn"],"state":"pending"});
        self.recorded(item, |directory| directory.recover(req, stop))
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
        #[cfg(any(windows, test))]
        let id = browse::guid(plan.machine.guid);
        #[cfg(not(any(windows, test)))]
        let id = String::new();
        let item = json!({"type":"action","operation":op,"name":target,"before":plan.target,
            "id":id,"kind":"computer","dn":plan.machine.dn,"destination":ou.map(|o|o.dn.as_str()),"state":"pending"});
        self.recorded(item, |directory| directory.run(v))
    }
    fn recorded(&mut self, item: Value, act: impl FnOnce(&mut Self) -> Data) -> Data {
        let op = field(&item, "operation").to_owned();
        let owner = self.journal_owner()?;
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
            _ => "unknown",
        };
        if finish(&owner, &token, state).is_err() {
            if let Ok(data) = reply.as_mut() {
                data["message"] = json!(format!(
                    "{} Le reçu local reste à vérifier. Ne rejouez pas l’ordre.",
                    field(data, "message")
                ));
            }
        }
        reply
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_records_retain_uncertain_receipts_and_delete_only_the_selected_snapshot() {
        let a = scope_key("example.test", "ou=Nord", Some("Compte-1"));
        let b = scope_key("example.test", "ou=Nord", Some("Compte-2"));
        assert_ne!(a, b);
        assert_ne!(a, scope_key("example.test", "ou=Sud", Some("Compte-1")));
        let token = insert(&a, json!({"type":"action","state":"pending"})).unwrap();
        let other = insert(&a, json!({"type":"card"})).unwrap();
        let read = json!({"op":"read"});
        assert_eq!(snapshot(&b, &read).unwrap(), json!([]));
        assert!(finish(&b, &token, "verified").is_err());
        let items = snapshot(&a, &read).unwrap();
        assert_eq!(items[1]["state"], "pending");
        assert!(items[0].get("owner").is_none());
        assert!(snapshot(&a, &json!({"op":"remove","token":token})).is_err());
        finish(&a, &token, "partial").unwrap();
        assert!(finish(&a, &token, "verified").is_err());
        let rest = snapshot(&a, &json!({"op":"remove","token":other})).unwrap();
        assert_eq!(rest[0]["state"], "partial");
        assert!(insert(&a, json!({"type":"card","data":"x".repeat(MAX_BYTES)})).is_err());
        assert_eq!(snapshot(&a, &read).unwrap(), rest);
    }
}
