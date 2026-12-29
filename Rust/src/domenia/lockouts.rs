//! Le journal ne fait partie ni des listes ni des comparaisons. Fermer ou
//! actualiser la fiche suffit pour oublier ce diagnostic ponctuel.
use super::*;
use crate::studio::escape as e;

const NEED_USER: &str = "Ouvrez et relisez une fiche utilisateur pour consulter ses verrouillages.";

impl State {
    fn lockout_user(&self) -> Option<Value> {
        self.recovery_object()
            .filter(|o| o["kind"] == "user" && !field(o, "account").is_empty())
    }

    pub(super) fn lockouts(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        if input != &json!({"op":"lockouts"}) {
            return Err(NEED_USER.into());
        }
        let user = self.lockout_user().ok_or(NEED_USER)?;
        let detail = self.detail.as_mut().ok_or(NEED_USER)?;
        let query = json!({"action":"DirectoryLockouts","id":user["id"],
            "dn":user["dn"],"account":user["account"]});
        // Un refus remplace le relevé précédent. Il ne vaut jamais résultat vide.
        let mut result = match read(&query) {
            Ok(raw) => {
                if raw["id"] != user["id"]
                    || field(&raw, "source").is_empty()
                    || !raw["limited"].is_boolean()
                    || !raw["rows"].as_array().is_some_and(|rows| {
                        rows.len() <= 20
                            && rows
                                .iter()
                                .all(|r| !field(r, "when").is_empty() && r["caller"].is_string())
                    })
                {
                    return Err(INVALID.into());
                }
                raw
            }
            Err(reason) => json!({"error":reason}),
        };
        result["readAt"] = json!(stamp());
        detail["recentLockouts"] = result;
        Ok(())
    }

    pub(super) fn render_lockouts(&self, row: &Value, out: &mut String) {
        if !self
            .lockout_user()
            .is_some_and(|user| user["id"] == row["id"])
        {
            return;
        }
        out.push_str(r#"<div class="actions"><button type="button" class="outline" data-op="lockouts">Lire les verrouillages récents</button><small>Journal Sécurité · 4740 · 24 h · 1 contrôleur</small></div>"#);
        let audit = &row["recentLockouts"];
        if audit.is_null() {
            return;
        }
        if let Some(reason) = audit["error"].as_str() {
            let _ = write!(
                out,
                r#"<p class="ws-alert" role="status">Lecture impossible. {}</p>"#,
                e(reason)
            );
            return;
        }
        let Some(rows) = audit["rows"].as_array() else {
            return;
        };
        let _ = write!(
            out,
            r#"<p role="status">{} · Lecture du {} · "#,
            e(field(audit, "source")),
            e(field(audit, "readAt"))
        );
        if rows.is_empty() {
            out.push_str("Aucun verrouillage visible sur ce contrôleur en 24 h.</p>");
        } else {
            let count = if audit["limited"] == true {
                "20 événements les plus récents".to_owned()
            } else if rows.len() == 1 {
                "1 événement".to_owned()
            } else {
                format!("{} événements", rows.len())
            };
            let _ = write!(
                out,
                r#"{count}</p><div class="ws-scroll"><table aria-label="Verrouillages récents"><thead><tr><th>Heure UTC</th><th>Poste appelant signalé</th></tr></thead><tbody>"#
            );
            for item in rows {
                let caller = match field(item, "caller") {
                    "" => "Non communiqué",
                    name => name,
                };
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td></tr>",
                    e(field(item, "when")),
                    e(caller)
                );
            }
            out.push_str("</tbody></table></div>");
        }
        out.push_str("<small>Seuls les événements audités et conservés sur ce contrôleur sont visibles. Le poste signalé est un indice. L’état actuel figure sur la fiche.</small>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn no_read(_: &Value) -> Data {
        panic!("Lecture non sollicitée")
    }
    fn user() -> Value {
        json!({"id":"user-1","dn":"CN=Exemple,OU=Test,DC=example,DC=test","account":"exemple","name":"Exemple","kind":"user"})
    }
    fn state(kind: &str) -> State {
        let mut row = user();
        row["kind"] = json!(kind);
        let mut state = State::default();
        state
            .run(&json!({"op":"list","kind":"all"}), &[], &[], &mut |_| {
                Ok(json!({"op":"list","rows":[row]}))
            })
            .unwrap();
        state
            .run(&json!({"op":"peek","key":"0"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(state
            .lockouts(&json!({"op":"lockouts"}), &mut no_read)
            .is_err());
        state
            .run(&json!({"op":"detail"}), &[], &[], &mut |query| {
                assert_eq!(query["action"], "DirectoryBrowse");
                Ok(json!({"op":"detail","rows":[row]}))
            })
            .unwrap();
        state
    }

    #[test]
    fn only_a_reread_user_can_request_a_fixed_audit() {
        let op = json!({"op":"lockouts"});
        for kind in ["computer", "group"] {
            assert!(state(kind).lockouts(&op, &mut no_read).is_err());
        }
        let mut s = state("user");
        assert!(s
            .lockouts(&json!({"op":"lockouts","sid":"other"}), &mut no_read)
            .is_err());
        assert!(s
            .lockouts(&op, &mut |_| Ok(
                json!({"id":"other","source":"dc.example.test","rows":[],"limited":false})
            ))
            .is_err());
        let mut count = 0;
        let result = s.run(&op, &[], &[], &mut |q| {
            count += 1;
            assert_eq!(q, &json!({"action":"DirectoryLockouts","id":"user-1","dn":user()["dn"],"account":"exemple"}));
            Ok(json!({"id":"user-1","source":"dc.example.test","limited":false,
                "rows":[{"when":"10:42 UTC","caller":"PC-1"},{"when":"10:41 UTC","caller":""}]}))
        }).unwrap();
        assert_eq!(count, 1);
        let html = field(&result, "html");
        assert!(html.contains("PC-1") && html.contains("Non communiqué"));
        s.run(&json!({"op":"compareA"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(!s.pair[0].as_ref().unwrap().to_string().contains("PC-1"));
        let failed = s
            .run(&op, &[], &[], &mut |_| Err("Accès refusé.".into()))
            .unwrap();
        let html = field(&failed, "html");
        assert!(
            html.contains("Accès refusé")
                && !html.contains("PC-1")
                && !html.contains("Aucun verrouillage")
        );
        let none = s
            .run(&op, &[], &[], &mut |_| {
                Ok(json!({"id":"user-1","source":"dc.example.test","limited":false,"rows":[]}))
            })
            .unwrap();
        assert!(field(&none, "html").contains("Aucun verrouillage visible sur ce contrôleur"));
        s.run(&json!({"op":"close"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(s.lockouts(&op, &mut no_read).is_err());
    }
}
