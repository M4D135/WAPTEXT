//! Les chemins sont relus à la demande et restent hors des relevés persistés.
mod batch;
mod primary;
mod roster;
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

/// Chemin d’annuaire désigné par une ligne affichée : `i` pour un lien de la fiche, `direct/i` et
/// `n/i` pour un lien direct ou l’étape d’un chemin de la dernière lecture des liens imbriqués.
pub(super) fn named<'a>(detail: &'a Value, attribute: &str, key: &str) -> Option<&'a str> {
    let at = |list: &'a Value, i: &str| list.get(i.parse::<usize>().ok()?);
    let nested = &detail["nested"];
    match key.split_once('/') {
        None => at(&detail[attribute], key),
        Some(_) if nested["key"] != attribute => None,
        Some(("direct", i)) => at(&nested["direct"], i),
        Some((n, i)) => at(at(&nested["paths"], n)?, i),
    }?
    .as_str()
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
            || !(key == "groups"
                || (key == "members" || key.starts_with("primary")) && row["kind"] == "group")
            || !matches!(field(&row, "kind"), "user" | "computer" | "group")
            || !relation_in_scope(field(&row, "dn"))
        {
            return Err(STALE.into());
        }
        if key.starts_with("primary") {
            return self.primary_action(key, &row, query);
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
            out.push_str(r#"<button type="button" class="outline" data-op="nestedGroups" data-key="members">Lire les membres imbriqués</button><button type="button" class="outline" data-op="nestedGroups" data-key="primary">Lire les membres par groupe principal</button>"#);
        }
        out.push_str("</div>");
        if matches!(field(row, "kind"), "user" | "computer") {
            out.push_str(r#"<form class="actions ad-explain"><label class="field fill"><span>Appartenance à un groupe précis</span><input type="search" name="lookup" maxlength="128" placeholder="Nom exact du groupe ou guid:…" autocomplete="off"></label><button class="outline" data-op="explainGroup">Expliquer le lien</button></form>"#);
        } else if row["kind"] == "group" {
            out.push_str(r#"<form class="actions ad-explain"><label class="field"><span>Membre</span><select name="targetKind"><option value="user">Utilisateur</option><option value="computer">Poste</option></select></label><label class="field fill"><span>Vérifier aussi le groupe principal</span><input type="search" name="lookup" maxlength="128" placeholder="Compte exact ou guid:…" autocomplete="off"></label><button class="outline" data-op="explainGroup">Expliquer le lien</button></form>"#);
        }
        if row["kind"] == "group" && self.recovery_object().is_some() {
            roster::panel(out, row, &self.groups);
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
        let (title, find) = if members {
            ("Membres imbriqués", "findMember")
        } else {
            ("Groupes imbriqués", "findGroup")
        };
        // Sans rôle de membre, la ligne est un groupe. `key` la retrouve dans cette lecture.
        let mark = |dn: &str, key: String, member: Option<&str>| {
            let (on, kind) = member.map_or(("group", "group"), |kind| ("account", kind));
            let find = relations::target(dn).map(|_| json!([find, key]));
            render::linked(on, kind, dn, find, None)
        };
        let _ = write!(
            out,
            r#"<h3>{title} · {}</h3><p class="note" role="status">{} · Liens directs · {} · Lectures · {}. Un chemin par objet indirect depuis la fiche. Les droits effectifs ne sont pas calculés.</p>"#,
            paths.len(),
            crate::formats::text(field(result, "when")),
            direct.len(),
            result["reads"]
        );
        if !members {
            access::summary(out, row);
        } else {
            out.push_str("<small>Les liens par groupe principal font l’objet d’une lecture séparée. Utilisez « Expliquer le lien » pour vérifier un compte précis.</small>");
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
            for (i, dn) in direct.iter().enumerate() {
                let dn = dn.as_str().unwrap_or_default();
                let mark = mark(dn, format!("direct/{i}"), members.then_some("member"));
                let _ = write!(out, "<li{mark}>{}</li>", facts::step(dn));
            }
            out.push_str("</ul></div></details>");
        }
        if paths.is_empty() {
            out.push_str("<p>Aucun lien indirect observé dans cette lecture.</p>");
            return;
        }
        out.push_str(r#"<div class="ws-scroll">"#);
        for (n, path) in paths.iter().enumerate() {
            let Some((name, path)) = path.as_array().and_then(|path| {
                let name = path.last()?.as_str()?;
                Some((name, path))
            }) else {
                continue;
            };
            // Chaque étape contient la suivante : seule la dernière peut être un compte.
            let step = |i: usize, dn: &str| {
                let last = members && i + 1 == path.len();
                mark(dn, format!("{n}/{i}"), last.then_some("indirect"))
            };
            let _ = write!(
                out,
                "<details><summary{}>{} <small>{} · {} niveaux</small></summary><ol>",
                step(path.len() - 1, name),
                e(&relations::segment(name)),
                e(&facts::place(name)),
                path.len()
            );
            for (i, dn) in path.iter().enumerate() {
                let dn = dn.as_str().unwrap_or_default();
                let _ = write!(out, "<li{}>{}</li>", step(i, dn), facts::step(dn));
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
            assert!(html.contains("Groupe principal · </span><details class=\"ad-dn\"><summary>Principal <small>"));
            let main = json!({"on":"group","type":"group","name":"Principal","dn":dn("Principal"),"find":null,"drop":null});
            assert!(crate::studio::targets(html).contains(&main));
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
    fn clic_droit_sur_chaque_etape_d_un_chemin() {
        for (key, op, last, kind) in [
            ("groups", "findGroup", ["group", "group"], "group"),
            ("members", "findMember", ["account", "indirect"], "all"),
        ] {
            let mut s = loaded("group");
            let read = json!({"op":"nestedGroups","key":key});
            let view = s
                .run(&read, &[], &[], &mut |q| {
                    let mut reply = response(q);
                    reply["direct"] = json!([dn("Premier"), dn("Second")]);
                    Ok(reply)
                })
                .unwrap();
            let found = crate::studio::targets(field(&view, "html"))
                .into_iter()
                .filter(|o| o["find"][1].as_str().is_some_and(|k| k.contains('/')))
                .map(|o| json!([o["on"], o["type"], o["name"], o["find"], o["drop"]]))
                .collect::<Vec<_>>();
            let direct = if key == "groups" { last } else { ["account", "member"] };
            // La ligne repliée porte le bout du chemin, puis chaque étape porte le sien.
            assert_eq!(
                json!(found),
                json!([
                    [direct[0], direct[1], "Premier", [op, "direct/0"], null],
                    [direct[0], direct[1], "Second", [op, "direct/1"], null],
                    [last[0], last[1], "Nord & Sud", [op, "0/1"], null],
                    ["group", "group", "Premier", [op, "0/0"], null],
                    [last[0], last[1], "Nord & Sud", [op, "0/1"], null]
                ])
            );
            let other = if op == "findGroup" { "findMember" } else { "findGroup" };
            for (op, key) in [(op, "0/2"), (op, "1/0"), (op, "direct/2"), (op, "0/"), (op, "/0"), (op, "0/0/0"), (op, "paths/0"), (other, "0/1")] {
                assert!(s.run(&json!({"op":op,"key":key}), &[], &[], &mut no_read).is_err(), "{op} {key}");
            }
            let mut calls = 0;
            let view = s
                .run(&json!({"op":op,"key":"0/1"}), &[], &[], &mut |q| {
                    calls += 1;
                    let base = dn("x").split_once(',').unwrap().1.to_owned();
                    assert_eq!(q, &json!({"action":"DirectoryBrowse","op":"list","base":base,"kind":kind,"query":"Nord & Sud","prefix":false,"recursive":false}));
                    Ok(json!({"op":"list","base":q["base"],"rows":[{"id":"b2222222-2222-4222-8222-222222222222","dn":dn("Nord & Sud"),"name":"Nord & Sud","kind":"group"}]}))
                })
                .unwrap();
            assert_eq!(calls, 1);
            // La relation suivie est citée, sans dire si le lien est direct.
            assert!(field(&view, "html").contains("Relation · CN=Nord &amp; Sud"));
            assert_eq!(s.current_row(0).unwrap()["name"], "Nord & Sud");
        }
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

    fn primary_list(q: &Value) -> Value {
        let list = (0..91)
            .map(|i| {
                json!({
                    "kind":if i%2==0 {"computer"}else{"user"},
                    "dn":dn(&format!("Essai & Démo {i:03}")),
                    "id":format!("bb0000{i:02}-1111-1111-1111-111111111111"),
                })
            })
            .collect::<Vec<_>>();
        json!({"op":"nestedGroups","key":"primary","id":q["id"],"dn":q["dn"],
            "rows":list,"unknown":1,"limited":false})
    }

    #[test]
    fn primary_members_are_scoped_filtered_and_never_used_for_writes() {
        let command = |k: &str| json!({"op":"nestedGroups","key":k});
        let mut state = loaded("group");
        let view = state
            .run(&command("primary"), &[], &[], &mut |q| {
                assert_eq!(
                    q,
                    &json!({"action":"DirectoryBrowse","kind":"group","key":"primary",
                "op":"nestedGroups","dn":dn("Compte"),"id":"a1111111-1111-1111-1111-111111111111"})
                );
                Ok(primary_list(q))
            })
            .unwrap();
        let html = field(&view, "html");
        for label in [
            "Membres par groupe principal · 91",
            "Liens non vérifiables · 1",
        ] {
            assert!(html.contains(label), "{label}");
        }
        // La liste de départ reste affichée à côté de la fiche.
        let listed = |html: &str| {
            let sheets = feuille::sheets(html);
            let own = sheets.iter().find(|s| s["id"] == "ad-principal").unwrap();
            own["rows"].as_array().unwrap().clone()
        };
        assert_eq!(listed(html).len(), 91);
        assert!(listed(html)[39]["c"][0]["t"].as_str().unwrap().contains("Essai & Démo 039"));
        assert!(state.detail.as_ref().unwrap()["members"].is_null());
        assert!(state.membership.is_none());
        assert!(!state.current_row(0).unwrap().to_string().contains("Démo"));
        for k in [
            "primaryNext",
            "primaryOpen/91",
            "primaryOpen/-1",
            "primaryOpen/abc",
            "primaryOther",
        ] {
            assert!(state.run(&command(k), &[], &[], &mut no_read).is_err());
        }
        let filtered = state
            .run(
                &json!({"op":"groups","filter":"demo 090"}),
                &[],
                &[],
                &mut no_read,
            )
            .unwrap();
        let rows = listed(field(&filtered, "html"));
        assert_eq!((rows.len(), &rows[0]["k"]), (1, &json!("90")));
        assert!(state
            .run(&command("primaryOpen/40"), &[], &[], &mut no_read)
            .is_err());
        state
            .run(&command("primaryOpen/90"), &[], &[], &mut |q| {
                assert_eq!(
                    q,
                    &json!({"action":"DirectoryBrowse","op":"identity","kind":"computer",
                "id":"bb000090-1111-1111-1111-111111111111"})
                );
                Ok(json!({"op":"list","rows":[primary_list(q)["rows"][90]]}))
            })
            .unwrap();
        assert!(state.detail.is_none());
        assert!(state
            .run(&command("primaryNext"), &[], &[], &mut no_read)
            .is_err());
    }

    #[test]
    fn primary_members_fail_closed_on_stale_duplicate_or_out_of_scope_result() {
        let input = json!({"op":"nestedGroups","key":"primary"});
        for kind in ["user", "computer"] {
            assert!(loaded(kind).run(&input, &[], &[], &mut no_read).is_err());
        }
        let mut s = loaded("group");
        let injected = json!({"op":"nestedGroups","key":"primary","dn":dn("Autre")});
        assert!(s.run(&injected, &[], &[], &mut no_read).is_err());
        for case in 0..7 {
            s.run(&input, &[], &[], &mut |q| Ok(primary_list(q)))
                .unwrap();
            let reply = s.run(&input, &[], &[], &mut |q| {
                let mut v = primary_list(q);
                match case {
                    0 => v["id"] = json!("autre"),
                    1 => v["rows"][2]["id"] = v["rows"][0]["id"].clone(),
                    2 => v["rows"][1]["dn"] = json!("CN=Inconnu,DC=ailleurs,DC=invalid"),
                    3 => v["rows"][1]["dn"] = v["rows"][2]["dn"].clone(),
                    4 => v["rows"][1]["kind"] = json!("group"),
                    5 => v["rows"][1]["extra"] = json!("masqué"),
                    _ => return Err(STALE.into()),
                }
                Ok(v)
            });
            assert!(reply.is_err());
            assert!(s.detail.as_ref().unwrap()["primaryMembers"].is_null());
        }
    }

    #[test]
    fn protected_and_named_groups_are_never_labelled_as_sid_confirmed() {
        let mut state = loaded("user");
        let r = state
            .run(
                &json!({"op":"nestedGroups","key":"groups"}),
                &[],
                &[],
                &mut |q| {
                    let mut answer = with_primary(q);
                    answer["verified"][0]["adminMarker"] = json!(true);
                    answer["verified"][1]["sidRead"] = json!(false);
                    Ok(answer)
                },
            )
            .unwrap();
        let html = field(&r, "html");
        for expected in [
            "Groupes à privilèges reconnus par SID · 1",
            "Groupes sans SID vérifiable · 1",
            "Groupes à vérifier par protection ou par nom · 1",
            "adminCount = 1",
            "<strong>Principal</strong>",
        ] {
            assert!(html.contains(expected), "{expected}");
        }
        assert!(state.membership.is_none());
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
