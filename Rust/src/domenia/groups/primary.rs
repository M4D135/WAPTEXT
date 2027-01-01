//! Dernières observations volontaires, en mémoire de session uniquement.
//! L’index ne fournit aucune cible d’écriture et n’alimente aucun export.
use super::*;
use std::collections::VecDeque;
use crate::clock::Instant;
use std::time::Duration;

const CAPACITY: usize = 128;
const LIFETIME: Duration = Duration::from_secs(30 * 60);

struct Record {
    at: Instant,
    when: String,
    id: String,
    dn: String,
    computer: bool,
    primary: Option<(String, String)>,
}

#[derive(Default)]
pub(in crate::domenia) struct PrimaryObservations(VecDeque<Record>);

impl PrimaryObservations {
    // Une lecture interrompue ne doit pas présenter une ancienne observation
    // du même identifiant (déplacement) ou du même DN (recréation).
    pub(in crate::domenia) fn forget(&mut self, account: &Value) {
        let dn = field(account, "dn").to_lowercase();
        self.0.retain(|v| {
            v.at.elapsed() < LIFETIME
                && !v.id.eq_ignore_ascii_case(field(account, "id"))
                && v.dn.to_lowercase() != dn
        });
    }

    pub(in crate::domenia) fn record(&mut self, account: &Value, reply: &Value) {
        if !matches!(field(account, "kind"), "user" | "computer")
            || reply["key"] != "groups"
            || reply["id"] != account["id"]
            || reply["dn"] != account["dn"]
            || !relation_in_scope(field(account, "dn"))
            || field(account, "id").is_empty()
        {
            return;
        }
        self.forget(account);
        let name = field(reply, "primary");
        let primary = reply["verified"].as_array().and_then(|rows| {
            let mut candidates = rows
                .iter()
                .filter(|v| field(v, "dn").eq_ignore_ascii_case(name));
            let hit = candidates.next()?;
            let id = field(hit, "id");
            if candidates.next().is_some()
                || !relation_in_scope(name)
                || id.is_empty()
                || id.eq_ignore_ascii_case(field(account, "id"))
                || rows
                    .iter()
                    .filter(|v| field(v, "id").eq_ignore_ascii_case(id))
                    .count()
                    != 1
            {
                return None;
            }
            Some((id.to_owned(), name.to_owned()))
        });
        if self.0.len() >= CAPACITY {
            self.0.pop_front();
        }
        self.0.push_back(Record {
            at: Instant::now(),
            when: field(reply, "when").to_owned(),
            id: field(account, "id").to_owned(),
            dn: field(account, "dn").to_owned(),
            computer: account["kind"] == "computer",
            primary,
        })
    }

    pub(super) fn panel(&self, out: &mut String, group: &Value, filter: &str) {
        self.panel_at(out, group, filter, Instant::now());
    }

    fn panel_at(&self, out: &mut String, group: &Value, filter: &str, now: Instant) {
        let mut matched = Vec::new();
        let (mut visible, mut unknown) = (0, 0);
        let terms = fold(filter);
        for row in
            self.0.iter().rev().filter(|v| {
                now.saturating_duration_since(v.at) < LIFETIME && relation_in_scope(&v.dn)
            })
        {
            visible += 1;
            let Some((id, dn)) = &row.primary else {
                unknown += 1;
                continue;
            };
            let same_id = id.eq_ignore_ascii_case(field(group, "id"));
            let same_dn = dn.eq_ignore_ascii_case(field(group, "dn"));
            if same_id && same_dn {
                matched.push(row);
            } else if same_id || same_dn {
                unknown += 1;
            }
        }
        let _ = write!(
            out,
            r#"<details class="ad-explain"><summary>Comptes ayant ce groupe principal · {}</summary><p>Comptes consultés · {visible} · Résultats indéterminés · {unknown}. Seules les {CAPACITY} dernières lectures de groupes de cette session datant de moins de 30 minutes sont prises en compte.</p>"#,
            matched.len()
        );
        if matched.is_empty() {
            out.push_str("<p>Aucun lien principal confirmé dans ces lectures. Utilisez « Expliquer le lien » pour vérifier un compte précis.</p>");
        } else {
            matched.retain(|v| fold(&v.dn).contains(&terms));
            let _ = write!(
                out,
                r#"<p>Après filtre · {}</p><div class="ws-scroll"><table aria-label="Comptes observés avec ce groupe principal"><thead><tr><th>Compte</th><th>Type</th><th>Lecture</th></tr></thead><tbody>"#,
                matched.len()
            );
            for row in matched {
                let kind = if row.computer { "Poste" } else { "Utilisateur" };
                let _ = write!(
                    out,
                    r#"<tr{}><td>{}</td><td>{kind}</td><td>{}</td></tr>"#,
                    super::render::linked(
                        "account",
                        if row.computer { "computer" } else { "user" },
                        &row.dn,
                        None,
                        None
                    ),
                    super::facts::named(&row.dn),
                    crate::formats::text(&row.when)
                );
            }
            out.push_str("</tbody></table></div>");
        }
        out.push_str("<small>Vérification par SID puis rapprochement par GUID et chemin. La liste est partielle et distincte des membres directs. Relisez le compte avant toute intervention.</small></details>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dn(s: &str) -> String {
        format!("CN={s},OU=Essai,{}", crate::enterprise::active().scope)
    }
    fn account(s: &str) -> Value {
        json!({"dn":dn(s),"id":s,"kind":"user"})
    }
    fn read(a: &Value) -> Value {
        json!({"key":"groups","id":a["id"],"dn":a["dn"],"primary":dn("Principal"),"verified":[{"dn":dn("Principal"),"id":"group"}],"when":"12 h"})
    }
    fn render(list: &PrimaryObservations, id: &str, filter: &str) -> String {
        let mut html = String::new();
        list.panel(&mut html, &json!({"id":id,"dn":dn("Principal")}), filter);
        html
    }

    #[test]
    fn primary_group_needs_one_matching_identity_and_does_not_follow_recreated_names() {
        let mut list = PrimaryObservations::default();
        let a = account("Nord & Sud");
        list.record(&a, &read(&a));
        let html = render(&list, "group", "Nord");
        assert!(
            html.contains("Nord &amp; Sud") && html.contains("12 h") && !html.contains("data-op")
        );
        let objects = crate::studio::targets(&html);
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0]["dn"], a["dn"]);
        assert_eq!(objects[0]["type"], "user");
        assert!(!render(&list, "group", "Autre").contains("Nord"));
        let changed = render(&list, "other", "");
        assert!(changed.contains("Résultats indéterminés · 1") && !changed.contains("Nord"));
        let mut bad = read(&a);
        bad["verified"] =
            json!([{"id":"group","dn":dn("Principal")},{"id":"group","dn":dn("Autre")}]);
        list.record(&a, &bad);
        assert!(render(&list, "group", "").contains("Comptes ayant ce groupe principal · 0"));
        list.forget(&a);
        assert!(list.0.is_empty());
    }

    #[test]
    fn only_recent_observations_are_shown_and_same_dn_is_replaced() {
        let mut list = PrimaryObservations::default();
        for n in 0..=CAPACITY {
            let a = account(&format!("Essai{n}"));
            list.record(&a, &read(&a));
        }
        assert_eq!(list.0.len(), CAPACITY);
        assert!(!render(&list, "group", "").contains("CN=Essai0,"));
        let mut replacement = account("Essai1");
        replacement["id"] = json!("new");
        list.forget(&replacement);
        assert_eq!(list.0.len(), CAPACITY - 1);
        // Une VM neuve peut avoir moins de 30 minutes de temps monotone.
        // Avancer l'instant de lecture pour vérifier les deux côtés du seuil.
        let expiry = list.0.back().unwrap().at + LIFETIME;
        let group = json!({"id":"group","dn":dn("Principal")});
        let mut html = String::new();
        list.panel_at(&mut html, &group, "", expiry - Duration::from_millis(1));
        assert!(html.contains("CN=Essai128,"));
        html.clear();
        list.panel_at(&mut html, &group, "", expiry);
        assert!(!html.contains("CN=Essai128,"));
    }
}
