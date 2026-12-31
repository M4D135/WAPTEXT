//! Le journal ne fait partie ni des listes ni des comparaisons. Fermer ou
//! actualiser la fiche suffit pour oublier ce diagnostic ponctuel.
use super::relations::Origin;
use super::render::host;
use super::*;
use crate::studio::escape as e;

const NEED_USER: &str = "Ouvrez et relisez une fiche utilisateur pour consulter ses verrouillages.";
const WINDOWS: [(u64, &str); 4] = [
    (1, "24 h"),
    (3, "3 jours"),
    (7, "7 jours"),
    (30, "30 jours"),
];
/// Autres postes nommés quand le compte a plusieurs sessions relevées.
const SESSIONS: usize = 3;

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

    fn reads_user(&self, row: &Value) -> bool {
        self.lockout_user()
            .is_some_and(|user| user["id"] == row["id"])
    }
    pub(super) fn render_logons(&self, out: &mut String, row: &Value) {
        if !self.reads_user(row) {
            return;
        }
        out.push_str(r#"<div class="ad-logons"><div class="actions"><button type="button" class="outline" data-op="lastLogons">Vérifier la dernière connexion</button><small>Contrôleurs du domaine identifiés par Windows · 16 au maximum</small></div>"#);
        logon_sources(out, &row["logonSources"]);
        out.push_str("</div>");
    }
    pub(super) fn render_lockouts(&self, out: &mut String, index: &Index, row: &Value) {
        if !self.reads_user(row) {
            return;
        }
        out.push_str(r#"<div class="ad-lockouts">"#);
        lockout_results(out, index, row);
        out.push_str("</div>");
    }
}

/// Un nom du journal ouvre un poste seulement s’il en désigne un seul.
fn caller(out: &mut String, index: &Index, name: &str) {
    match index.origin(name) {
        Origin::Host(i) => host(out, index, i),
        _ => out.push_str(&e(name)),
    }
}
/// Ce que le dernier verrouillage permet de dire du poste fautif.
fn origin(out: &mut String, index: &Index, row: &Value, rows: &[Value]) {
    out.push_str("<div><dt>Dernier poste appelant</dt><dd>");
    let named = rows.iter().position(|r| !field(r, "caller").is_empty());
    let mut found = None;
    if let Some(at) = named {
        let name = field(&rows[at], "caller");
        let origin = index.origin(name);
        let note = match origin {
            Origin::Host(i) => {
                found = Some(i);
                String::new()
            }
            Origin::Doubtful(_) => "Identité à vérifier dans le relevé WAPT.".into(),
            Origin::Shared(n) => {
                format!("{n} postes répondent à ce nom dans le relevé. Aucun ne s’ouvre d’ici.")
            }
            Origin::Unknown if index.hosts.is_empty() => {
                "Chargez le parc WAPT pour retrouver ce poste.".into()
            }
            Origin::Unknown => "Absent du relevé WAPT.".into(),
        };
        caller(out, index, name);
        let _ = write!(out, "<p><small>{note}");
        if at > 0 {
            let _ = write!(
                out,
                " Signalé le {}. Le verrouillage le plus récent ne nomme aucun poste.",
                e(field(&rows[at], "when"))
            );
        }
        out.push_str("</small></p>");
    } else {
        out.push_str("Non communiqué");
    }
    out.push_str("</dd></div>");
    let Some(login) = account(field(row, "account")).filter(|_| !index.hosts.is_empty()) else {
        return;
    };
    out.push_str("<div><dt>Session de ce compte</dt><dd>");
    match index.sessions(&login) {
        None => out.push_str("Aucune session n’est communiquée dans ce relevé WAPT."),
        Some(seen) => {
            let here = seen.iter().find(|(i, _)| Some(*i) == found);
            match here {
                Some((_, "")) => out.push_str("Relevée par WAPT sur ce poste."),
                Some((_, stamp)) => {
                    let _ = write!(out, "Relevée par WAPT sur ce poste le {}.", e(stamp));
                }
                None if found.is_some() => out.push_str("Aucune relevée sur ce poste."),
                None if seen.is_empty() => out.push_str("Aucune relevée par WAPT."),
                None => (),
            }
            let others = seen.iter().filter(|(i, _)| Some(*i) != found).collect::<Vec<_>>();
            if !others.is_empty() {
                out.push_str("<p>Relevée ailleurs · ");
                for (n, (i, _)) in others.iter().take(SESSIONS).enumerate() {
                    if n > 0 {
                        out.push_str(" · ");
                    }
                    host(out, index, *i);
                }
                if others.len() > SESSIONS {
                    let _ = write!(out, " · et {} de plus", others.len() - SESSIONS);
                }
                out.push_str("</p>");
            }
        }
    }
    out.push_str("</dd></div>");
}
/// Le nombre d’événements, ce qui a précédé le dernier et le poste en cause.
fn synthesis(out: &mut String, index: &Index, row: &Value, rows: &[Value], duration: &str) {
    let audit = &row["recentLockouts"];
    let least = |partial: bool| if partial { "Au moins " } else { "" };
    let before = match rows[0]["preauth"].as_u64() {
        Some(n) => format!("{}{n}", least(audit["failureLimited"] == true)),
        None => "Inconnus".into(),
    };
    let _ = write!(
        out,
        r#"<dl class="ws-grid ad-origin"><div><dt>Verrouillages sur {duration}</dt><dd>{}{}</dd></div>
        <div><dt>Le plus récent</dt><dd>{}</dd></div>
        <div><dt>Échecs Kerberos dans les 5 min avant</dt><dd>{before}</dd></div>"#,
        least(audit["limited"] == true),
        rows.len(),
        e(field(&rows[0], "when"))
    );
    origin(out, index, row, rows);
    out.push_str("</dl>");
}

fn lockout_results(out: &mut String, index: &Index, row: &Value) {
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
    out.push_str(r#"<div role="status">"#);
    if !rows.is_empty() {
        synthesis(out, index, row, rows, duration);
    }
    let source = match audit["pdc"].as_bool() {
        Some(true) => "Émulateur PDC",
        Some(false) => "PDC non identifié, repli sur le contrôleur de session",
        None => "Contrôleur",
    };
    let _ = write!(
        out,
        "<p>{source} · {} · Lecture du {} · {duration}",
        e(field(audit, "source")),
        e(field(audit, "readAt"))
    );
    if rows.is_empty() {
        out.push_str(" · Aucun verrouillage visible sur ce contrôleur pour cette période.");
    }
    out.push_str("</p></div>");
    if audit["failureUnavailable"] == true || audit["timedOut"] == true {
        out.push_str(
            "<p>Lecture complémentaire indisponible ou interrompue. Résultat partiel.</p>",
        );
    } else if audit["failureLimited"] == true {
        out.push_str("<p>Historique limité aux 100 derniers échecs Kerberos. Les nombres sont des minimums.</p>");
    }
    if let Some(last) = audit["lastBad"].as_str() {
        let count = audit["badCount"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "inconnu".into());
        let _=write!(out,"<p>Dernier refus de mot de passe observé · {} · compteur courant de cette source · {count}</p><small>La proximité temporelle ne permet pas de déduire la cause du verrouillage. Le compteur est propre au contrôleur.</small>",e(last));
    }
    if !rows.is_empty() {
        let count = if audit["limited"] == true {
            "Les 20 événements les plus récents".to_owned()
        } else if rows.len() == 1 {
            "Détail de l’événement".to_owned()
        } else {
            format!("Détail des {} événements", rows.len())
        };
        let _ = write!(
            out,
            r#"<details><summary>{count}</summary><div class="ws-scroll"><table aria-label="Verrouillages récents"><thead><tr><th>Heure UTC</th><th>Poste appelant signalé</th><th>Échecs Kerberos dans les 5 min avant</th></tr></thead><tbody>"#
        );
        for item in rows {
            let _ = write!(
                out,
                "<tr><td>{}{}</td><td>",
                e(field(item, "when")),
                item["nearby"]
                    .as_u64()
                    .map(|n| format!(" · refus {n} s avant"))
                    .unwrap_or_default()
            );
            match field(item, "caller") {
                "" => out.push_str("Non communiqué"),
                name => caller(out, index, name),
            }
            let _ = write!(
                out,
                "</td><td>{}</td></tr>",
                item["preauth"]
                    .as_u64()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "Inconnu".into())
            );
        }
        out.push_str("</tbody></table></div><small>Les échecs de préauthentification Kerberos (4771) concernent le même compte et la même source, dans la période choisie. Ils ne prouvent pas la cause du verrouillage.</small></details>");
    }
    out.push_str("<small>Seuls les événements audités et conservés sur ce contrôleur sont visibles. Le poste signalé est un indice. L’état actuel figure sur la fiche.</small>");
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
    /// Le rapprochement relit le relevé au moment du dessin. Un autre compte
    /// connecté sur le poste ne passe jamais pour une session de celui-ci.
    #[test]
    fn la_session_affichee_est_celle_du_compte_et_vient_de_wapt() {
        let pc = |id: &str, name: &str, source: &str, user: &str| {
            json!({"uuid":id,"name":name,"fqdn":format!("{name}.example.test"),
                "relationUsers":[{"source":source,"account":user,"stamp":""}]})
        };
        let read = |hosts: &[Value]| {
            let mut s = state("user");
            let op = json!({"op":"lockouts"});
            let r = s.run(&op, hosts, &[], &mut |_| {
                Ok(json!({"id":"user-1","source":"dc.example.test","limited":false,"failureUnavailable":true,
                    "rows":[{"when":"10:42 UTC","caller":"PC-1"}]}))
            });
            field(&r.unwrap(), "html").to_owned()
        };
        let html = read(&[pc("u-1", "PC-1", "connected", "voisin")]);
        assert!(html.contains("Aucune relevée sur ce poste.") && html.contains(r#"data-host="0""#));
        assert!(html.contains("<dd>Inconnus</dd>"));
        let html = read(&[pc("u-1", "PC-1", "connected", "exemple")]);
        assert!(html.contains("Relevée par WAPT sur ce poste."));
        // L’historique et l’inventaire de l’agent ne prouvent pas une session.
        for source in ["last", "wmi"] {
            let hosts = [pc("u-1", "PC-1", source, "exemple"), pc("u-2", "PC-2", "connected", "a")];
            assert!(read(&hosts).contains("Aucune relevée sur ce poste."), "{source}");
        }
        let many = (1..=6)
            .map(|i| pc(&format!("u-{i}"), &format!("PC-{i}"), "connected", "exemple"))
            .collect::<Vec<_>>();
        let html = read(&many);
        assert!(html.contains("Relevée ailleurs · ") && html.contains(" · et 2 de plus"));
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
