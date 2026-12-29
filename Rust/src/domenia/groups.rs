//! Relations étendues de la seule fiche relue. Les chemins restent dans
//! le détail éphémère, hors de l’historique, des comparaisons et des lots.
use super::*;
use crate::directory::relation_in_scope;
use crate::studio::escape as e;

fn valid_paths(reply: &Value) -> bool {
    let (Some(direct), Some(paths)) = (reply["direct"].as_array(), reply["paths"].as_array())
    else {
        return false;
    };
    let valid = |dn: &Value| dn.as_str().is_some_and(relation_in_scope);
    let first = direct
        .iter()
        .filter_map(Value::as_str)
        .collect::<BTreeSet<_>>();
    reply["partial"].is_boolean()
        && reply["limited"].is_boolean()
        && reply["cycles"].is_u64()
        && reply["reads"].is_u64()
        && direct.iter().all(valid)
        && paths.iter().all(|v| {
            v.as_array().is_some_and(|path| {
                path.len() >= 2
                    && path.iter().all(valid)
                    && path[0].as_str().is_some_and(|dn| first.contains(dn))
            })
        })
}

impl State {
    pub(super) fn nested_groups(&mut self, input: &Value, query: &mut Read) -> Result<(), String> {
        let row = self.recovery_object().ok_or(STALE)?;
        let key = input["key"].as_str().ok_or(STALE)?;
        if input.as_object().map(|o| o.len()) != Some(2)
            || input["op"] != "nestedGroups"
            || !(key == "groups" || key == "members" && row["kind"] == "group")
            || !matches!(field(&row, "kind"), "user" | "computer" | "group")
            || !relation_in_scope(field(&row, "dn"))
        {
            return Err(STALE.into());
        }
        let detail = self.detail.as_mut().ok_or(STALE)?;
        detail["nested"] = Value::Null;
        let mut reply = query(&json!({
            "action":"DirectoryBrowse","op":"nestedGroups","key":key,
            "id":row["id"],"dn":row["dn"],"kind":row["kind"]
        }))?;
        if reply["op"] != "nestedGroups"
            || reply["key"] != key
            || reply["id"] != row["id"]
            || reply["dn"] != row["dn"]
            || !valid_paths(&reply)
        {
            return Err(INVALID.into());
        }
        reply["when"] = json!(stamp());
        detail["nested"] = reply;
        Ok(())
    }

    pub(super) fn nested_panel(&self, out: &mut String, row: &Value) {
        if self.detail.is_none() || !relation_in_scope(field(row, "dn")) {
            return;
        }
        out.push_str(r#"<div class="actions"><button type="button" class="outline" data-op="nestedGroups" data-key="groups">Lire les groupes imbriqués</button>"#);
        if row["kind"] == "group" {
            out.push_str(r#"<button type="button" class="outline" data-op="nestedGroups" data-key="members">Lire les membres imbriqués</button>"#);
        }
        out.push_str("</div>");
        let result = &row["nested"];
        let (Some(paths), Some(direct)) = (result["paths"].as_array(), result["direct"].as_array())
        else {
            return;
        };
        let members = result["key"] == "members";
        let title = if members {
            "Membres imbriqués"
        } else {
            "Groupes imbriqués"
        };
        let _ = write!(
            out,
            r#"<h3>{title} · {}</h3><p class="note" role="status">{} · Liens directs · {} · Lectures · {}. Un chemin par objet indirect depuis la fiche. Le groupe principal et les droits effectifs ne sont pas déduits.</p>"#,
            paths.len(),
            e(field(result, "when")),
            direct.len(),
            result["reads"]
        );
        if result["partial"] != false {
            let why = if result["limited"] == true {
                "Limite du parcours atteinte. Ouvrez un groupe intermédiaire pour poursuivre."
            } else {
                "Certains liens sont absents, hors périmètre ou illisibles."
            };
            let _ = write!(out, r#"<p class="ws-alert">Lecture partielle. {why}</p>"#);
        }
        if result["cycles"].as_u64().unwrap_or(0) > 0 {
            let _ = write!(
                out,
                "<p>Retours en boucle ignorés · {}</p>",
                result["cycles"]
            );
        }
        // Une relecture par tranches peut retrouver plus de liens que la
        // fiche rapide. Ne pas remplacer ses indices de navigation.
        let prior = row[if members { "members" } else { "groups" }].as_array();
        let names = |values: &[Value]| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_lowercase)
                .collect::<BTreeSet<_>>()
        };
        if names(direct) != names(prior.map(Vec::as_slice).unwrap_or_default()) {
            out.push_str(r#"<details><summary>Liens directs différents de la fiche · voir la relecture</summary><div class="ws-scroll"><ul>"#);
            for dn in direct.iter().filter_map(Value::as_str) {
                let _ = write!(out, r#"<li class="mono">{}</li>"#, e(dn));
            }
            out.push_str("</ul></div></details>");
        }
        if paths.is_empty() {
            out.push_str("<p>Aucun lien indirect observé dans cette lecture.</p>");
            return;
        }
        out.push_str(r#"<div class="ws-scroll">"#);
        for path in paths.iter().filter_map(Value::as_array) {
            let Some(name) = path.last().and_then(Value::as_str) else {
                continue;
            };
            let _ = write!(
                out,
                "<details><summary>{} · {} niveaux</summary><ol>",
                e(name),
                path.len()
            );
            for dn in path.iter().filter_map(Value::as_str) {
                let _ = write!(out, r#"<li class="mono">{}</li>"#, e(dn));
            }
            out.push_str("</ol></details>");
        }
        out.push_str("</div>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dn(label: &str) -> String {
        format!("CN={label},OU=Essai,{}", crate::enterprise::active().scope)
    }
    fn no_read(_: &Value) -> Data {
        panic!("Lecture non sollicitée")
    }
    fn loaded(kind: &str) -> State {
        let mut state = State::default();
        let row = json!({"dn":dn("Compte"),"kind":kind,"name":"Compte",
            "id":"a1111111-1111-1111-1111-111111111111",
            "groups":[dn("Premier")],"groupsPartial":false});
        state
            .run(&json!({"op":"list","kind":kind}), &[], &[], &mut |_| {
                Ok(json!({"op":"list","rows":[row]}))
            })
            .unwrap();
        let preview = state
            .run(&json!({"op":"peek","key":"0"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(!field(&preview, "html").contains("data-op=\"nestedGroups\""));
        let detail = state
            .run(&json!({"op":"detail"}), &[], &[], &mut |v| {
                assert_eq!(v["op"], "detail");
                Ok(json!({"op":"detail","rows":[row]}))
            })
            .unwrap();
        let html = field(&detail, "html");
        assert!(html.contains("Lire les groupes imbriqués"));
        assert_eq!(html.contains("Lire les membres imbriqués"), kind == "group");
        state
    }
    fn response(req: &Value) -> Value {
        json!({"op":"nestedGroups","key":req["key"],"id":req["id"],"dn":req["dn"],
            "direct":[dn("Premier")],"paths":[[dn("Premier"),dn("Nord & Sud")]],
            "partial":true,"limited":false,"reads":3,"cycles":1})
    }

    #[test]
    fn only_a_current_detail_can_read_and_display_nested_relationships() {
        for kind in ["computer", "user", "group"] {
            let mut s = loaded(kind);
            let key = if kind == "group" { "members" } else { "groups" };
            let op = json!({"op":"nestedGroups","key":key});
            let display = s.run(&op,&[],&[],&mut |req| {
                assert_eq!(req, &json!({"action":"DirectoryBrowse","op":"nestedGroups",
                    "key":key,"id":"a1111111-1111-1111-1111-111111111111","dn":dn("Compte"),"kind":kind}));
                Ok(response(req))
            }).unwrap();
            let html = field(&display, "html");
            assert!(html.contains("Nord &amp; Sud"));
            assert!(html.contains("Lecture partielle"));
            assert!(html.contains("Retours en boucle ignorés"));
            assert!(!s.current_row(0).unwrap().to_string().contains("Nord"));
            let row = s.current_row(0).unwrap().clone();
            let fresh = s
                .run(&json!({"op":"detail"}), &[], &[], &mut |_| {
                    Ok(json!({"op":"detail","rows":[row]}))
                })
                .unwrap();
            assert!(!field(&fresh, "html").contains("Nord"));
            s.run(&json!({"op":"close"}), &[], &[], &mut no_read)
                .unwrap();
            assert!(s.run(&op, &[], &[], &mut no_read).is_err());
        }
    }

    #[test]
    fn nested_read_refuses_client_target_or_mismatched_response() {
        let mut s = loaded("user");
        for bad in [
            json!({"op":"nestedGroups","key":"members"}),
            json!({"op":"nestedGroups","key":"groups","dn":dn("Autre")}),
            json!({"op":"nestedGroups","key":"groups","id":"autre"}),
            json!({"op":"nestedGroups","key":"other"}),
        ] {
            assert!(s.run(&bad, &[], &[], &mut no_read).is_err());
        }
        let op = json!({"op":"nestedGroups","key":"groups"});
        for bad in ["id", "key", "dn", "paths"] {
            assert!(s
                .run(&op, &[], &[], &mut |req| {
                    let mut answer = response(req);
                    answer[bad] = if bad == "paths" {
                        json!([[dn("Premier"), "CN=Externe,DC=ailleurs,DC=invalid"]])
                    } else {
                        json!("autre")
                    };
                    Ok(answer)
                })
                .is_err());
            assert!(s.detail.as_ref().unwrap()["nested"].is_null());
        }
        s.branches[0].live = false;
        assert!(s.run(&op, &[], &[], &mut no_read).is_err());
    }
}
