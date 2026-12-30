//! Les chemins sont relus à la demande et restent hors des relevés persistés.
mod batch;
mod primary;
use super::*;
use crate::directory::relation_in_scope;
use crate::studio::escape as e;
pub(super) use batch::LinkBatch;
pub(super) use primary::PrimaryObservations;

fn valid_paths(reply: &Value) -> bool {
    let (Some(direct), Some(paths)) = (reply["direct"].as_array(), reply["paths"].as_array())
    else {
        return false;
    };
    let valid = |dn: &Value| dn.as_str().is_some_and(relation_in_scope);
    let mut first = direct
        .iter()
        .filter_map(Value::as_str)
        .collect::<BTreeSet<_>>();
    if let Some(primary) = reply["primary"].as_str() {
        if !relation_in_scope(primary) || reply["key"] != "groups" {
            return false;
        }
        first.insert(primary);
    }
    let verified = &reply["verified"];
    (verified.is_null()
        || verified.as_array().is_some_and(|groups| {
            groups.iter().all(|v| {
                valid(&v["dn"]) && !field(v, "id").is_empty() && v["privileged"].is_boolean()
            })
        }))
        && (reply["primary"].is_null() || reply["primary"].is_string())
        && reply["partial"].is_boolean()
        && reply["limited"].is_boolean()
        && reply["cycles"].is_u64()
        && reply["reads"].is_u64()
        && direct.iter().all(valid)
        && paths.iter().all(|v| {
            v.as_array().is_some_and(|path| {
                (2..=6).contains(&path.len())
                    && path.iter().all(valid)
                    && path[0].as_str().is_some_and(|dn| first.contains(dn))
            })
        })
}

pub(super) fn read_paths(row: &Value, key: &str, query: &mut Read) -> Data {
    read_paths_to(row, key, None, query)
}

pub(super) fn read_paths_to(
    row: &Value,
    key: &str,
    target: Option<&Value>,
    query: &mut Read,
) -> Data {
    let mut request = json!({
        "action":"DirectoryBrowse","op":"nestedGroups","key":key,
        "id":row["id"],"dn":row["dn"],"kind":row["kind"]
    });
    if let Some(target) = target {
        request["explain"] = json!({"dn":target["dn"],"id":target["id"]});
    }
    let mut reply = query(&request)?;
    if reply["op"] != "nestedGroups"
        || reply["key"] != key
        || reply["id"] != row["id"]
        || reply["dn"] != row["dn"]
        || !valid_paths(&reply)
    {
        return Err(INVALID.into());
    }
    reply["when"] = json!(stamp());
    Ok(reply)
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
        self.primary_observations.forget(&row);
        let reply = read_paths(&row, key, query)?;
        self.primary_observations.record(&row, &reply);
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
        if matches!(field(row, "kind"), "user" | "computer") {
            out.push_str(r#"<form class="actions ad-explain"><label class="field fill"><span>Appartenance à un groupe précis</span><input type="search" name="lookup" maxlength="128" placeholder="Nom exact du groupe ou guid:…" autocomplete="off"></label><button class="outline" data-op="explainGroup">Expliquer le lien</button></form>"#);
        } else if row["kind"] == "group" {
            out.push_str(r#"<form class="actions ad-explain"><label class="field"><span>Membre</span><select name="targetKind"><option value="user">Utilisateur</option><option value="computer">Poste</option></select></label><label class="field fill"><span>Vérifier aussi le groupe principal</span><input type="search" name="lookup" maxlength="128" placeholder="Compte exact ou guid:…" autocomplete="off"></label><button class="outline" data-op="explainGroup">Expliquer le lien</button></form>"#);
        }
        if row["kind"] == "group" && self.recovery_object().is_some() {
            self.primary_observations.panel(out, row, &self.groups);
        }
        let result = &row["nested"];
        if row["kind"] == "group" && result["explain"].is_object() {
            access::summary(out, row);
            return;
        }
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
            r#"<h3>{title} · {}</h3><p class="note" role="status">{} · Liens directs · {} · Lectures · {}. Un chemin par objet indirect depuis la fiche. Les droits effectifs ne sont pas calculés.</p>"#,
            paths.len(),
            e(field(result, "when")),
            direct.len(),
            result["reads"]
        );
        if !members {
            access::summary(out, row);
        } else {
            out.push_str("<small>Le groupe principal ne figure pas dans la liste des membres directs. Utilisez « Expliquer le lien » pour vérifier un compte précis.</small>");
        }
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

    fn with_primary(req: &Value) -> Value {
        let mut read = response(req);
        read["primary"] = json!(dn("Principal"));
        read["verified"] = json!([
            {"dn":dn("Principal"),"id":"33333333-1111-1111-1111-111111111111","privileged":false},
            {"dn":dn("Premier"),"id":"44444444-1111-1111-1111-111111111111","privileged":false},
            {"dn":dn("Nord & Sud"),"id":"55555555-1111-1111-1111-111111111111","privileged":true}
        ]);
        read["partial"] = json!(false);
        read
    }

    #[test]
    fn explain_group_identifies_paths_and_distinguishes_changed_or_missing_identity() {
        let mut s = loaded("user");
        let op = json!({"op":"explainGroup","lookup":"Application"});
        for (index, expected) in [
            (0, "<strong>Principal</strong>"),
            (1, "<strong>Direct</strong>"),
            (2, "<strong>Indirect</strong>"),
            (3, "Indéterminé"),
            (4, "Aucun lien observé"),
            (5, "Indéterminé"),
        ] {
            let mut calls = 0;
            let reply = s
                .run(&op, &[], &[], &mut |req| {
                    calls += 1;
                    let mut read = with_primary(req);
                    if calls == 1 {
                        assert_eq!(req["op"], "list");
                        assert_eq!(req["query"], "Application");
                        assert_eq!(req["kind"], "group");
                        let mut group = read["verified"][index.min(2)].clone();
                        group["kind"] = json!("group");
                        if index >= 3 {
                            group["id"] = json!("66666666-1111-1111-1111-111111111111");
                        }
                        if index >= 4 {
                            group["dn"] = json!(dn("Autre"));
                        }
                        return Ok(json!({"op":"list","rows":[group]}));
                    }
                    assert_eq!(req["op"], "nestedGroups");
                    read["partial"] = json!(index == 5);
                    Ok(read)
                })
                .unwrap();
            let html = field(&reply, "html");
            let explanation = html
                .split_once("<h4>Appartenance")
                .unwrap()
                .1
                .split_once("</div>")
                .unwrap()
                .0;
            assert!(explanation.contains(expected), "{explanation}");
            assert!(html.contains("Groupe principal · CN=Principal"));
            assert!(html.contains("Groupes à privilèges reconnus"));
            assert_eq!(calls, 2);
            assert!(s.current_row(0).unwrap().get("nested").is_none());
            assert!(s.membership.is_none());
        }
        assert!(s
            .run(
                &json!({"op":"explainGroup","lookup":"Autre","dn":dn("Faux")}),
                &[],
                &[],
                &mut no_read
            )
            .is_err());
        let no_match = s.run(&op, &[], &[], &mut |_| Ok(json!({"op":"list","rows":[]})));
        assert!(no_match.unwrap_err().contains("indéterminée"));
        assert!(s.detail.as_ref().unwrap()["nested"].is_null());
    }

    #[test]
    fn inverse_check_finds_primary_members_and_never_arms_a_change() {
        let mut s = loaded("group");
        let target = s.current_row(0).unwrap().clone();
        for kind in ["user", "computer"] {
            let req = json!({"op":"explainGroup","targetKind":kind,"lookup":"Essai"});
            for primary in [true, false] {
                let mut calls = 0;
                let reply = s
                    .run(&req, &[], &[], &mut |q| {
                        calls += 1;
                        assert_eq!(q["action"], "DirectoryBrowse");
                        assert_eq!(q["kind"], kind);
                        if calls == 1 {
                            assert_eq!(q["op"], "list");
                            assert_eq!(q["prefix"], false);
                            return Ok(json!({"op":"list","rows":[{"dn":dn("Essai"),"kind":kind,
                            "id":"a2222222-2222-4222-8222-222222222222"}]}));
                        }
                        assert_eq!(q["op"], "nestedGroups");
                        assert_eq!(q["explain"]["id"], target["id"]);
                        assert_eq!(q["explain"]["dn"], target["dn"]);
                        let mut reply = with_primary(q);
                        let index = if primary { 0 } else { 1 };
                        reply["verified"][index]["id"] = target["id"].clone();
                        reply["verified"][index]["dn"] = target["dn"].clone();
                        if primary {
                            reply["primary"] = target["dn"].clone();
                        } else {
                            reply["direct"][0] = target["dn"].clone();
                            reply["paths"] = json!([]);
                            reply["chainConfirmed"] = json!(true);
                        }
                        Ok(reply)
                    })
                    .unwrap();
                let html = field(&reply, "html");
                assert!(html.contains(if primary {
                    "<strong>Principal</strong>"
                } else {
                    "recherche transitive"
                }));
                assert_eq!(calls, 2);
                assert!(html.contains(if primary {
                    "Comptes ayant ce groupe principal · 1"
                } else {
                    "Comptes ayant ce groupe principal · 0"
                }));
                let filtered = s
                    .run(
                        &json!({"op":"groups","filter":"Essai"}),
                        &[],
                        &[],
                        &mut no_read,
                    )
                    .unwrap();
                assert_eq!(
                    field(&filtered, "html").contains("Après filtre · 1"),
                    primary
                );
                assert!(s.membership.is_none());
            }
        }
        for kind in ["group", "all"] {
            assert!(s
                .run(
                    &json!({"op":"explainGroup","lookup":"Essai","targetKind":kind}),
                    &[],
                    &[],
                    &mut no_read
                )
                .is_err());
        }
    }

    #[test]
    fn extended_comparison_requires_two_distinct_cards_and_rechecks_both_explicitly() {
        let mut s = loaded("computer");
        let compare = json!({"op":"compareNested"});
        assert!(s.run(&compare, &[], &[], &mut no_read).is_err());
        s.run(&json!({"op":"compareA"}), &[], &[], &mut no_read)
            .unwrap();
        s.run(&json!({"op":"compareB"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(s.run(&compare, &[], &[], &mut no_read).is_err());
        let b = s.pair[1].as_mut().unwrap();
        b["dn"] = json!(dn("Autre"));
        b["id"] = json!("bbbbbbbb-1111-1111-1111-111111111111");
        assert!(s
            .run(
                &json!({"op":"compareNested","key":"A"}),
                &[],
                &[],
                &mut no_read
            )
            .is_err());
        let mut calls = 0;
        let result = s
            .run(&compare, &[], &[], &mut |req| {
                assert_eq!(req["op"], "nestedGroups");
                assert_eq!(req["key"], "groups");
                let mut read = with_primary(req);
                calls += 1;
                if calls == 2 {
                    read["direct"] = json!([dn("Nord & Sud")]);
                    read["paths"] = json!([]);
                    read["partial"] = json!(true);
                    read["verified"].as_array_mut().unwrap().remove(1);
                }
                Ok(read)
            })
            .unwrap();
        assert_eq!(calls, 2);
        let html = field(&result, "html");
        for expected in [
            "Comparaison partielle",
            "Chemins différents · 1",
            "<details open><summary>Voir les parcours",
            "Parcours du compte A",
            "Parcours du compte B",
            "1 groupe commun en fin de parcours",
            "Un seul chemin court",
            "Indéterminé · 1",
            "<strong>Indirect</strong>",
            "<strong>Direct</strong>",
            "CN=Nord &amp; Sud",
            "Chemin · 2 niveaux",
        ] {
            assert!(html.contains(expected), "{expected}");
        }
        let interrupted = s.run(&compare, &[], &[], &mut |req| {
            if req["dn"] == dn("Autre") {
                Err("Lecture interrompue".into())
            } else {
                Ok(with_primary(req))
            }
        });
        assert!(interrupted.is_err());
        assert!(s.pair.iter().flatten().all(|v| v["nested"].is_null()));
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
