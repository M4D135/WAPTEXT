//! Le journal ne fait partie ni des listes ni des comparaisons. Fermer ou
//! actualiser la fiche suffit pour oublier ce diagnostic ponctuel.
use super::*;
use crate::studio::escape as e;

const NEED_USER: &str = "Ouvrez et relisez une fiche utilisateur pour consulter ses verrouillages.";
const WINDOWS: [(u64, &str); 4] = [
    (1, "24 h"),
    (3, "3 jours"),
    (7, "7 jours"),
    (30, "30 jours"),
];

impl State {
    fn lockout_user(&self) -> Option<Value> {
        self.recovery_object()
            .filter(|o| o["kind"] == "user" && !field(o, "account").is_empty())
    }

    pub(super) fn lockouts(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        let days = if input == &json!({"op":"lockouts"}) {
            1
        } else {
            WINDOWS
                .iter()
                .find(|(d, _)| input == &json!({"op":"lockouts","key":d.to_string()}))
                .map(|pair| pair.0)
                .ok_or(NEED_USER)?
        };
        let user = self.lockout_user().ok_or(NEED_USER)?;
        let detail = self.detail.as_mut().ok_or(NEED_USER)?;
        let mut query = json!({"action":"DirectoryLockouts","id":user["id"],
            "dn":user["dn"],"account":user["account"]});
        if days != 1 {
            query["days"] = json!(days);
        }
        detail["recentLockouts"] = Value::Null;
        // Un refus remplace le relevé précédent. Il ne vaut jamais résultat vide.
        let mut result = match read(&query) {
            Ok(raw) => {
                if raw["id"] != user["id"]
                    || field(&raw, "source").is_empty()
                    || raw.get("days").is_some_and(|d| d.as_u64() != Some(days))
                    || raw.get("pdc").is_some_and(|v| !v.is_boolean())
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
        result["days"] = json!(days);
        detail["recentLockouts"] = result;
        Ok(())
    }

    pub(super) fn last_logons(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        let need = "Relisez la fiche utilisateur pour vérifier les dernières connexions.";
        if input != &json!({"op":"lastLogons"}) {
            return Err(need.into());
        }
        let user = self.lockout_user().ok_or(need)?;
        let detail = self.detail.as_mut().ok_or(need)?;
        detail["logonSources"] = Value::Null;
        let mut result = match read(&json!({"action":"DirectoryLockouts","id":user["id"],
            "dn":user["dn"],"account":user["account"],"logons":true}))
        {
            Ok(raw) => {
                if raw["id"] != user["id"]
                    || !raw["latest"].is_string()
                    || !raw["pdcKnown"].is_boolean()
                    || !raw["rows"].as_array().is_some_and(|rows| {
                        (1..=16).contains(&rows.len())
                            && rows.iter().all(|v| {
                                !field(v, "source").is_empty()
                                    && v["pdc"].is_boolean()
                                    && v["when"].is_string()
                                    && v["unavailable"].is_boolean()
                            })
                    })
                {
                    return Err(INVALID.into());
                }
                raw
            }
            Err(reason) => json!({"error":reason}),
        };
        result["readAt"] = json!(stamp());
        detail["logonSources"] = result;
        Ok(())
    }

    pub(super) fn render_lockouts(&self, row: &Value, out: &mut String) {
        if !self
            .lockout_user()
            .is_some_and(|user| user["id"] == row["id"])
        {
            return;
        }
        out.push_str(r#"<div class="ad-logons"><div class="actions"><button type="button" class="outline" data-op="lastLogons">Vérifier la dernière connexion</button><small>Contrôleurs du domaine identifiés par Windows · 16 au maximum</small></div>"#);
        logon_sources(out, &row["logonSources"]);
        out.push_str(r#"</div><div class="ad-lockouts">"#);
        self.lockout_results(row, out);
        out.push_str("</div>");
    }

    fn lockout_results(&self, row: &Value, out: &mut String) {
        let audit = &row["recentLockouts"];
        let days = audit["days"].as_u64().unwrap_or(1);
        let mut duration = "24 h";
        out.push_str(r#"<form class="actions"><label class="field"><span>Période des verrouillages</span><select name="key">"#);
        for (d, label) in WINDOWS {
            let selected = if d == days {
                duration = label;
                " selected"
            } else {
                ""
            };
            let _ = write!(out, r#"<option value="{d}"{selected}>{label}</option>"#);
        }
        out.push_str(r#"</select></label><button type="submit" class="outline" data-op="lockouts">Lire les verrouillages récents</button><small>Journal Sécurité · 4740 · 1 contrôleur</small></form>"#);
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
        if let Some(last) = audit["lastBad"].as_str() {
            let count = audit["badCount"]
                .as_u64()
                .map(|n| n.to_string())
                .unwrap_or_else(|| "inconnu".into());
            let _=write!(out,"<p>Dernier refus de mot de passe observé · {} · compteur courant de cette source · {count}</p><small>La proximité temporelle ne permet pas de déduire la cause du verrouillage. Le compteur est propre au contrôleur.</small>",e(last));
        }
        let source = match audit["pdc"].as_bool() {
            Some(true) => "Émulateur PDC",
            Some(false) => "PDC non identifié, repli sur le contrôleur de session",
            None => "Contrôleur",
        };
        let _ = write!(
            out,
            r#"<p role="status">{source} · {} · Lecture du {} · {duration} · "#,
            e(field(audit, "source")),
            e(field(audit, "readAt"))
        );
        if rows.is_empty() {
            out.push_str("Aucun verrouillage visible sur ce contrôleur pour cette période.</p>");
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
                r#"{count}</p><div class="ws-scroll"><table aria-label="Verrouillages récents"><thead><tr><th>Heure UTC</th><th>Poste appelant signalé</th><th>Échecs Kerberos dans les 5 min avant</th></tr></thead><tbody>"#
            );
            for item in rows {
                let caller = match field(item, "caller") {
                    "" => "Non communiqué",
                    name => name,
                };
                let _ = write!(
                    out,
                    "<tr><td>{}{}</td><td>{}</td><td>{}</td></tr>",
                    e(field(item, "when")),
                    item["nearby"]
                        .as_u64()
                        .map(|n| format!(" · refus {n} s avant"))
                        .unwrap_or_default(),
                    e(caller),
                    item["preauth"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "Inconnu".into())
                );
            }
            out.push_str("</tbody></table></div>");
        }
        if audit["failureUnavailable"] == true || audit["timedOut"] == true {
            out.push_str(
                "<p>Lecture complémentaire indisponible ou interrompue. Résultat partiel.</p>",
            );
        } else if audit["failureLimited"] == true {
            out.push_str("<p>Historique limité aux 100 derniers échecs Kerberos. Les nombres sont des minimums.</p>");
        }
        if !rows.is_empty() {
            out.push_str("<small>Les échecs de préauthentification Kerberos (4771) concernent le même compte et la même source, dans la période choisie. Ils ne prouvent pas la cause du verrouillage.</small>");
        }
        out.push_str("<small>Seuls les événements audités et conservés sur ce contrôleur sont visibles. Le poste signalé est un indice. L’état actuel figure sur la fiche.</small>");
    }
}

fn logon_sources(out: &mut String, view: &Value) {
    if let Some(reason) = view["error"].as_str() {
        let _ = write!(
            out,
            r#"<p class="ws-alert" role="status">Lecture impossible. {}</p>"#,
            e(reason)
        );
        return;
    }
    let Some(rows) = view["rows"].as_array() else {
        return;
    };
    let latest = match field(view, "latest") {
        "" => "Indéterminée",
        value => value,
    };
    let _ = write!(
        out,
        r#"<div role="status"><strong>Connexion la plus récente observée · {}</strong><p>Lecture du {} · Couverture limitée aux sources ci-dessous.</p><ul>"#,
        e(latest),
        e(field(view, "readAt"))
    );
    for (i, row) in rows.iter().enumerate() {
        let role = match (i, row["pdc"] == true) {
            (0, true) => "Session et PDC",
            (0, false) => "Session",
            (_, true) => "Émulateur PDC",
            _ => "Domaine",
        };
        let value = match field(row, "when") {
            "" if row["unavailable"] == true => "Lecture indisponible ou identité non confirmée",
            "" => "Date non communiquée",
            when => when,
        };
        let _ = write!(
            out,
            "<li>{role} · {} · {}</li>",
            e(field(row, "source")),
            e(value)
        );
    }
    out.push_str("</ul>");
    if view["pdcKnown"] != true {
        out.push_str("<p>PDC non identifié.</p>");
    }
    if view["locatorComplete"] != true || view["timedOut"] == true {
        out.push_str("<p>Liste des contrôleurs incomplète.</p>");
    }
    out.push_str("<small>Chaque contrôleur conserve sa propre date. Une connexion plus récente peut exister sur un autre contrôleur.</small></div>");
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
    fn lockout_period_selection_and_explicit_source_survive_redraw() {
        let mut s = state("user");
        for bad in ["0", "10", "31", "30 ", ""] {
            assert!(s
                .lockouts(&json!({"op":"lockouts","key":bad}), &mut no_read)
                .is_err());
        }
        for (days, label) in [
            (1, "24 h"),
            (3, "3 jours"),
            (7, "7 jours"),
            (30, "30 jours"),
        ] {
            let result=s.run(&json!({"op":"lockouts","key":days.to_string()}),&[],&[],&mut |req|{
                assert_eq!(req["days"].as_u64().unwrap_or(1),days);
                assert!(req.get("server").is_none());
                Ok(json!({"id":"user-1","source":"dc.example.test","pdc":false,"days":days,"limited":false,"rows":[]}))
            }).unwrap();
            let html = field(&result, "html");
            assert!(html.contains("repli sur le contrôleur de session"));
            assert!(html.contains(&format!(
                r#"<option value="{days}" selected>{label}</option>"#
            )));
        }
    }
    #[test]
    fn last_logons_use_a_checked_account_and_are_not_copied_to_comparisons() {
        let mut s = state("user");
        let op = json!({"op":"lastLogons"});
        assert!(s
            .run(
                &json!({"op":"lastLogons","server":"x"}),
                &[],
                &[],
                &mut no_read
            )
            .is_err());
        assert!(state("computer").run(&op, &[], &[], &mut no_read).is_err());
        let answer=s.run(&op,&[],&[],&mut |req|{
            assert_eq!(req["action"],"DirectoryLockouts");
            assert_eq!(req["logons"],true);
            assert_eq!(req["account"],"exemple");
            Ok(json!({"id":"user-1","pdcKnown":true,"latest":"16 h UTC","rows":[
                {"source":"dc-a.example.test","when":"16 h UTC","pdc":false,"unavailable":false},
                {"source":"dc-b.example.test","when":"","pdc":true,"unavailable":true}
            ]}))
        }).unwrap();
        let html = field(&answer, "html");
        assert!(
            html.contains("dc-a.example.test")
                && html.contains("dc-b.example.test")
                && html.contains("Lecture indisponible")
        );
        s.run(&json!({"op":"compareA"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(s.pair[0].as_ref().unwrap().get("logonSources").is_none());
        let denied = s.run(&op, &[], &[], &mut |_| Err("Refus".into())).unwrap();
        assert!(!field(&denied, "html").contains("dc-a.example.test"));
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
