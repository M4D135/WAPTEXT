//! Comparer les constats au seul objet affiché. Les collisions restent hors
//! de sa chronologie. Aucun constat ne peut rouvrir ni modifier un objet AD.
use super::*;
use crate::directory::{group_lifecycle::guid, split_dn};

type Event = (i64, &'static str, String);
#[derive(Default)]
struct Evidence {
    facts: BTreeSet<Event>,
    alerts: BTreeSet<Event>,
    clipped: bool,
}
fn timestamp(v: &Value) -> i64 {
    v.as_i64()
        .filter(|n| *n > 0 && OffsetDateTime::from_unix_timestamp(*n).is_ok())
        .unwrap_or_default()
}
fn same(a: &Value, b: &Value, key: &str) -> bool {
    let l = field(a, key);
    let r = field(b, key);
    !l.is_empty()
        && (l.eq_ignore_ascii_case(r) || (!l.is_ascii() && l.to_lowercase() == r.to_lowercase()))
}
fn collision(target: &Value, row: &Value) -> Option<String> {
    if same(target, row, "id") {
        if !field(row, "kind").is_empty() && !same(target, row, "kind") {
            return Some("GUID identique, type incompatible".into());
        }
        return None;
    }
    let labels = [("dn", "Chemin"), ("account", "Compte"), ("dns", "DNS")]
        .into_iter()
        .filter_map(|(k, label)| same(target, row, k).then_some(label))
        .collect::<Vec<_>>();
    let other = field(row, "id");
    if labels.is_empty() || !guid(other) {
        return None;
    }
    Some(format!(
        "{} · autre GUID {other} · {}",
        labels.join(" / "),
        field(row, "name")
    ))
}
fn common_delta(row: &Value, target: &Value) -> String {
    let mut before = project(row);
    let mut after = project(target);
    if let Some(fields) = before.as_object_mut() {
        fields.retain(|k, _| after.get(k).is_some());
    }
    if let Some(fields) = after.as_object_mut() {
        fields.retain(|k, _| before.get(k).is_some());
    }
    audit::delta(&before, &after)
}
impl Evidence {
    fn push(&mut self, alert: bool, at: i64, source: &'static str, mut text: String) {
        let (entries, max) = if alert {
            (&mut self.alerts, 20)
        } else {
            (&mut self.facts, 50)
        };
        if text.chars().count() > 500 {
            text = text.chars().take(500).collect();
            text.push('…');
        }
        entries.insert((at, source, text));
        if entries.len() > max {
            entries.pop_first();
            self.clipped = true;
        }
    }
    fn observe(
        &mut self,
        target: &Value,
        row: &Value,
        at: i64,
        source: &'static str,
        partial: bool,
    ) {
        if let Some(issue) = collision(target, row) {
            self.push(true, at, source, issue);
        } else if same(target, row, "id") {
            let delta = common_delta(row, target);
            let mut text = if delta.is_empty() {
                "Même identité · aucun écart sur les champs communs".to_owned()
            } else {
                delta.trim_end().to_owned()
            };
            if partial || row["partial"] == true || !field(row, "warning").is_empty() {
                text.push_str("\nLecture partielle");
            }
            for (key, label) in [
                ("count", "Objets directs"),
                ("groups", "Groupes"),
                ("observations", "Postes rapprochés"),
            ] {
                if let Some(n) = row[key].as_u64() {
                    let _ = write!(text, "\n{label} · {n}");
                }
            }
            self.push(false, at, source, text);
        }
    }
    fn inspect(&mut self, target: &Value, doc: &Value) {
        for snap in list(doc, "snapshots").iter().take(3) {
            let mut dates = BTreeMap::new();
            let repeated = list(snap, "units")
                .iter()
                .take(64)
                .chain(list(snap, "rows").iter().take(2000))
                .filter(|item| same(target, item, "id"))
                .take(2)
                .count()
                > 1;
            if repeated {
                self.push(
                    true,
                    timestamp(&snap["at"]),
                    "Copie",
                    "GUID répété dans une même copie. Fiches écartées.".to_owned(),
                );
            }
            for u in list(snap, "units").iter().take(64) {
                if !u.is_object() {
                    continue;
                }
                let at = timestamp(&u["at"]);
                dates.insert(field(u, "dn").to_lowercase(), at);
                if repeated && same(target, u, "id") {
                    continue;
                }
                let mut unit = u.clone();
                unit["kind"] = json!("ou");
                self.observe(target, &unit, at, "Recensement", snap["partial"] == true);
            }
            for row in list(snap, "rows").iter().take(2000) {
                if repeated && same(target, row, "id") {
                    continue;
                }
                let at = split_dn(field(row, "dn"))
                    .and_then(|(_, parent)| dates.get(&parent.to_lowercase()).copied())
                    .unwrap_or_else(|| timestamp(&snap["at"]));
                self.observe(target, row, at, "Copie", snap["partial"] == true);
            }
        }
        for item in list(doc, "ticket").iter().take(50) {
            self.observe(target, item, timestamp(&item["at"]), "Assistance", false);
        }
        for run in list(doc, "runs").iter().take(20) {
            for (k, source) in [
                ("before", "Avant intervention"),
                ("after", "Après intervention"),
            ] {
                let item = &run[k];
                self.observe(target, item, timestamp(&item["at"]), source, false);
            }
        }
        for batch in list(doc, "links").iter().take(6) {
            let mut peers = BTreeMap::new();
            for pair in list(batch, "rows").iter().take(500) {
                for (own, other) in [("user", "pc"), ("pc", "user")] {
                    if let Some(issue) = collision(target, &pair[own]) {
                        self.push(true, timestamp(&batch["at"]), "Affectation", issue);
                    } else if same(target, &pair[own], "id") {
                        let linked = &pair[other];
                        let name = field(linked, "name");
                        if guid(field(linked, "id")) && !same(target, linked, "id") {
                            peers.insert(
                                field(linked, "id").to_ascii_lowercase(),
                                if name.is_empty() {
                                    field(linked, "account")
                                } else {
                                    name
                                },
                            );
                        }
                    }
                }
            }
            if !peers.is_empty() {
                let text = format!(
                    "{} lien(s) déclaré(s) · {}",
                    peers.len(),
                    peers.into_values().take(5).collect::<Vec<_>>().join(", ")
                );
                self.push(false, timestamp(&batch["at"]), "Affectation", text);
            }
        }
        for m in list(doc, "measurements").iter().take(500) {
            if m["family"] != "collect" || !same(target, m, "id") {
                continue;
            }
            let result = if m["partial"] == true {
                "Lecture partielle"
            } else if m["ok"] != true {
                "Lecture en échec"
            } else if m["changed"] == true {
                "Écart observé pendant la collecte"
            } else {
                "Lecture réussie"
            };
            let mut text = result.to_string();
            if let Some(ms) = m["ms"].as_u64() {
                let _ = write!(text, " · {ms} ms");
            }
            self.push(false, timestamp(&m["at"]), "Collecte", text);
        }
    }
    fn render(&self, out: &mut String) {
        out.push_str(r#"<p>Du plus récent au plus ancien. Les écarts comparent les champs connus au relevé affiché. Une absence ne prouve aucune suppression.</p>"#);
        for (events, title, class) in [
            (&self.alerts, "Identités à vérifier", "ws-alert"),
            (&self.facts, "Constats du même GUID", "stack"),
        ] {
            if events.is_empty() {
                continue;
            }
            let _ = write!(
                out,
                r#"<div class="{class}"><strong>{title} · {}</strong><div class="ws-scroll"><table><thead><tr><th>Date</th><th>Source</th><th>Observation</th></tr></thead><tbody>"#,
                events.len()
            );
            for (at, source, text) in events.iter().rev() {
                let when = if *at == 0 {
                    "Date inconnue".into()
                } else {
                    formats::at(&json!(at))
                };
                let _ = write!(
                    out,
                    "<tr><td>{when}</td><td>{source}</td><td><pre>{}</pre></td></tr>",
                    e(text)
                );
            }
            out.push_str("</tbody></table></div></div>");
        }
        if self.facts.is_empty() {
            out.push_str(
                "<small>Aucun constat du même GUID dans les données locales conservées.</small>",
            );
        }
        if self.clipped {
            out.push_str(
                "<small>Affichage limité aux 50 constats et 20 alertes les plus récents.</small>",
            );
        }
    }
}
impl State {
    fn timeline_target(&self) -> Option<Value> {
        if self.tab != "search" {
            return None;
        }
        if self.preview.is_some() {
            self.recovery_object()?;
            let row = self.detail.as_ref()?;
            if !guid(field(row, "id"))
                || !matches!(field(row, "kind"), "user" | "computer" | "group")
            {
                return None;
            }
            return Some(project(row));
        }
        let b = self.live_branch(self.branch).ok()?;
        if self.branch == 0 || b.container || !guid(&b.guid) || b.dn.is_empty() {
            return None;
        }
        Some(json!({"kind":"ou","id":b.guid,"name":b.name,"dn":b.dn}))
    }
    // input est le document privé lu par le moteur, jamais la requête de la page.
    pub(in crate::domenia) fn timeline(&mut self, input: &Value) -> Data {
        let target = self.timeline_target().ok_or(REREAD)?;
        let mut report = Evidence::default();
        report.inspect(&target, input);
        let mut html = String::new();
        // L’historique de session des fiches de même GUID existe déjà. Seules
        // les collisions de la session complètent les alertes des copies.
        let mut seen = BTreeSet::new();
        'readings: for reading in self.history.iter().rev() {
            for row in &reading.rows {
                if let Some(issue) = collision(&target, row) {
                    if seen.insert(issue.clone()) {
                        let _ = write!(
                            html,
                            r#"<p class="ws-alert">Session · {} · {}</p>"#,
                            formats::text(&reading.when),
                            e(&issue.chars().take(500).collect::<String>())
                        );
                        if seen.len() >= 10 {
                            break 'readings;
                        }
                    }
                }
            }
        }
        report.render(&mut html);
        if target["kind"] == "computer" {
            campaign::hardware::panel(&mut html, field(&target, "id"), list(input, "measurements"));
        }
        self.desk.timeline = Some(html);
        Ok(json!({}))
    }
    pub(in crate::domenia) fn timeline_panel(&self, out: &mut String) {
        if self.timeline_target().is_none() {
            return;
        }
        let label = if self.preview.is_some() {
            "Historique local de la fiche"
        } else {
            "Historique local de l’unité"
        };
        let _ = write!(
            out,
            r#"<section class="ad-timeline stack"><div><button class="outline" data-op="adTimeline">{label}</button></div>"#
        );
        if let Some(html) = &self.desk.timeline {
            out.push_str(html);
        }
        out.push_str("</section>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "12560000-ffff-4444-8555-666666666666";
    const OTHER: &str = "15150000-ffff-4444-8555-666666666666";
    const BASE: &str = "OU=Unite,DC=demo,DC=invalid";
    fn request(s: &mut State, doc: &Value) -> Data {
        s.run(
            &json!({"op":"adTimeline","id":OTHER,"dn":"invalide","key":"1"}),
            &[],
            &[],
            &mut |q| {
                assert_eq!(q, &json!({"action":"DirectoryDesk","op":"load"}));
                Ok(json!({"revision":4,"data":doc}))
            },
        )
    }
    #[test]
    fn only_opened_objects_are_inspected_on_demand_without_writes() {
        for kind in ["user", "group", "computer"] {
            let mut s = State::default();
            let subject = json!({"id":ID,"kind":kind,"name":"Objet","dn":format!("CN=Objet,{BASE}"),"account":"compte"});
            let mut get = |q: &Value| Ok(json!({"op":q["op"],"rows":[subject]}));
            s.run(&json!({"op":"list","kind":"all"}), &[], &[], &mut get)
                .unwrap();
            s.run(&json!({"op":"peek","key":"0"}), &[], &[], &mut get)
                .unwrap();
            assert!(request(&mut s, &json!({})).is_err());
            let panel = s.run(&json!({"op":"detail"}), &[], &[], &mut get).unwrap();
            assert!(field(&panel, "html").contains("adTimeline"));
            let doc = json!({"ticket":[{"id":ID.to_uppercase(),"kind":kind,"name":"<ancien>","at":1_700_000_000,"note":"HORS_CHAMP"},
                {"id":OTHER,"name":"<autre>","account":"COMPTE","at":1_700_000_001}],
                "measurements":[{"id":OTHER,"family":"collect","ms":123456,"at":1_700_000_002}],
                "runs":[{"before":{"id":ID,"groups":12,"at":1_700_000_003}}],
                "links":[{"at":1_700_000_002,"rows":[{"user":subject,"pc":{"id":OTHER,"name":"<lié>"}}]}]});
            let page = request(&mut s, &doc).unwrap();
            let html = field(&page, "html");
            for term in [
                "&lt;ancien&gt;",
                "&lt;autre&gt;",
                "autre GUID",
                "Avant intervention",
                "&lt;lié&gt;",
            ] {
                assert!(html.contains(term), "{term}");
            }
            for term in ["HORS_CHAMP", "<ancien>", "<autre>", "123456 ms"] {
                assert!(!html.contains(term));
            }
            assert!(s.desk.timeline.is_none());
            assert!(s.desk.rev.is_none());
            assert!(request(&mut s, &json!({})).unwrap()["html"]
                .as_str()
                .unwrap()
                .contains("Aucun constat du même GUID"));
            s.detail.as_mut().unwrap()["id"] = json!(OTHER);
            assert!(request(&mut s, &doc).is_err());
        }
    }
    #[test]
    fn ou_history_requires_a_selected_ou_and_separates_reused_paths() {
        let mut s = State::default();
        assert!(request(&mut s, &json!({})).is_err());
        s.branches.push(Branch {
            dn: BASE.into(),
            guid: ID.into(),
            name: "Unite".into(),
            live: true,
            ..Branch::default()
        });
        s.branch = 1;
        let doc = json!({"snapshots":[{"units":[{"id":ID,"dn":BASE,"count":23,"at":1700000000}]},
          {"units":[{"id":OTHER,"dn":BASE.to_lowercase(),"count":77,"at":1600000000}]}]});
        let page = request(&mut s, &doc).unwrap();
        let html = field(&page, "html");
        assert!(html.contains("Historique local de l’unité"));
        assert!(html.contains("Objets directs · 23"));
        assert!(!html.contains("Objets directs · 77"));
        assert!(html.contains("Chemin · autre GUID"));
        s.branches[1].live = false;
        assert!(request(&mut s, &doc).is_err());
    }
    #[test]
    fn newest_evidence_is_bounded_and_uses_actual_unit_dates() {
        let target = json!({"id":ID,"account":"a","dn":format!("CN=A,{BASE}")});
        let data = json!({"snapshots":[{"at":10,"units":[{"id":OTHER,"dn":BASE,"at":100}],
              "rows":[target,{"id":OTHER,"account":"a"}]}]});
        let mut report = Evidence::default();
        report.inspect(&target, &data);
        assert_eq!(report.facts.first().unwrap().0, 100);
        assert_eq!(report.alerts.len(), 1);
        let mut bad = Evidence::default();
        bad.inspect(&target, &json!({"snapshots":[{"rows":[target,target]}]}));
        assert!(bad.facts.is_empty());
        assert_eq!(bad.alerts.len(), 1);
        for at in (200..270).rev() {
            report.push(false, at, "Collecte", format!("fait-{at}"));
            report.push(true, at, "Assistance", format!("alerte-{at}"));
        }
        let mut out = String::new();
        report.render(&mut out);
        assert_eq!(report.alerts.len(), 20);
        assert_eq!(report.facts.len(), 50);
        assert!(out.find("fait-269").unwrap() < out.find("fait-220").unwrap());
        assert!(!out.contains("fait-219") && !out.contains("alerte-249"));
    }
}
