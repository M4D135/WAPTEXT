//! Dossier de retrait en lecture seule. La conclusion ne vaut jamais un
//! aperçu d’écriture. Chaque opération garde sa propre confirmation native.
use super::*;
use crate::{directory, studio::escape as e};

pub(super) struct Report {
    unit: bool,
    at: String,
    facts: Vec<(&'static str, String)>,
    steps: Vec<&'static str>,
}

impl Report {
    fn new(unit: bool, name: &str, id: &str) -> Self {
        Self {
            unit,
            at: stamp(),
            facts: vec![("Objet", name.to_owned()), ("GUID relu", id.to_owned())],
            steps: vec![],
        }
    }

    fn fact(&mut self, key: &'static str, value: impl ToString) {
        self.facts.push((key, value.to_string()));
    }

    fn export(&self) -> String {
        let mut result = format!("Préparation de retrait · lecture seule\t{}\r\n", self.at);
        for (key, value) in &self.facts {
            let _ = write!(result, "{key}\t{}\r\n", cell(value));
        }
        for (i, step) in self.steps.iter().enumerate() {
            let _ = write!(result, "Étape {}\t{step}\r\n", i + 1);
        }
        result
    }
}

// Vérifier la branche sélectionnée par son identité au début et à la fin
// du comptage, sans étendre la portée aux descendants.
fn check_unit(b: &Branch, parent: &str, read: &mut Read) -> Result<(), String> {
    let (list, warning) = rows(
        read(&json!({"action":"DirectoryBrowse","op":"tree","base":parent}))?,
        "tree",
        parent,
    )?;
    if !warning.is_empty()
        || list
            .iter()
            .filter(|v| {
                v["kind"] == "ou" && v["id"] == b.guid && v["dn"] == b.dn && v["name"] == b.name
            })
            .count()
            != 1
    {
        return Err(
            "Unité absente, déplacée ou modifiée. Relisez son parent avant de poursuivre.".into(),
        );
    }
    Ok(())
}

impl State {
    fn retirement_unit(&self, read: &mut Read) -> Result<Report, String> {
        let b = self.live_branch(self.branch)?;
        if self.branch == 0
            || !group_lifecycle::creatable(b)
            || b.guid.is_empty()
            || !directory::branch_in_scope(&b.dn)
        {
            return Err(STALE.into());
        }
        let (_, parent) = directory::split_dn(&b.dn).ok_or(STALE)?;
        if !directory::branch_in_scope(parent)
            || !group_lifecycle::parent(self.live_branch(b.parent)?).eq_ignore_ascii_case(parent)
        {
            return Err(STALE.into());
        }
        check_unit(b, parent, read)?;
        let (units, unit_warning) = rows(
            read(&json!({"action":"DirectoryBrowse","op":"tree","base":b.dn}))?,
            "tree",
            &b.dn,
        )?;
        let (objects, object_warning) = rows(
            read(&json!({"action":"DirectoryBrowse","op":"list","base":b.dn,
            "kind":"all","query":"","prefix":false,"recursive":false}))?,
            "list",
            &b.dn,
        )?;
        check_unit(b, parent, read)?;
        if units.iter().chain(objects.iter()).any(|row| {
            !directory::split_dn(field(row, "dn"))
                .is_some_and(|(_, dn)| dn.eq_ignore_ascii_case(&b.dn))
        }) {
            return Err(INVALID.into());
        }
        let mut report = Report::new(true, &b.name, &b.guid);
        let partial = !unit_warning.is_empty() || !object_warning.is_empty();
        report.fact(
            "Lecture immédiate",
            if partial {
                "Partielle. Certains enfants peuvent manquer."
            } else {
                "Enfants visibles uniquement"
            },
        );
        report.fact("Unités et conteneurs", units.len());
        for (kind, label) in [
            ("user", "Utilisateurs"),
            ("computer", "Postes"),
            ("group", "Groupes"),
        ] {
            report.fact(
                label,
                objects.iter().filter(|row| row["kind"] == kind).count(),
            );
        }
        let recent = self.undo_target(b).is_some();
        report.fact(
            "Annulation locale",
            if recent {
                "Création récente à vérifier avec le reçu original"
            } else {
                "Aucune annulation proposée pour cette unité"
            },
        );
        if partial || !units.is_empty() || !objects.is_empty() {
            report.steps.push("Retrait bloqué. Inventorier les dépendances, faire valider chaque destination et relire le contenu après traitement.");
        } else {
            report.steps.push("Aucun enfant visible ne prouve que l’unité est vide. Contrôler aussi les objets masqués, les protections et les liens de stratégie.");
        }
        if recent && !partial && units.is_empty() && objects.is_empty() {
            report.steps.push("Pour une création à annuler, utiliser « Vérifier avant suppression ». Le contrôleur doit encore confirmer le reçu, le parent, le délai de deux heures et l’absence de modifications.");
        } else {
            report.steps.push("Si la création est récente, ouvrir les relevés locaux du même profil puis actualiser l’arbre. Une unité préexistante reste protégée de toute suppression dans cette console.");
        }
        Ok(report)
    }

    fn retirement_account(&mut self, index: &Index, read: &mut Read) -> Result<Report, String> {
        let old = self
            .recovery_object()
            .filter(|row| {
                matches!(field(row, "kind"), "user" | "computer")
                    && directory::relation_in_scope(field(row, "dn"))
            })
            .ok_or(REREAD)?;
        self.details(read)?;
        let row = self.detail.as_ref().ok_or(REREAD)?;
        if ["id", "kind", "dn", "account", "name"]
            .iter()
            .any(|key| row[*key] != old[*key])
        {
            self.close();
            return Err(REREAD.into());
        }
        let mut report = Report::new(false, field(row, "name"), field(row, "id"));
        report.fact("Compte", field(row, "account"));
        report.fact("État", status(row));
        report.fact(
            "Groupes directs visibles",
            row["groups"]
                .as_array()
                .map(|v| v.len().to_string())
                .unwrap_or_else(|| "Inconnu".into()),
        );
        let link = index.link(row);
        report.fact(
            "Correspondances WAPT",
            if index.hosts.is_empty() {
                "Inventaire indisponible".to_string()
            } else {
                link.status(field(row, "kind"))
            },
        );
        if !field(row, "lastLogonApprox").is_empty() {
            report.fact(
                "Dernière connexion approximative",
                field(row, "lastLogonApprox"),
            );
        }
        if row["groupsPartial"] != false || !field(row, "localWarning").is_empty() {
            report.steps.push(
                "Lecture partielle. Compléter le contrôle des dépendances avec le profil habilité.",
            );
        }
        if link.ambiguous || link.mismatch || index.hosts.is_empty() {
            report
                .steps
                .push("Vérifier le lien avec le parc avant de réaffecter un poste ou ses données.");
        }
        report.steps.push("Vérifier le groupe principal, les groupes imbriqués et les responsabilités. Prévoir la relève des services et des accès qui dépendent du compte.");
        match row["enabled"].as_bool() {
            Some(true)=>report.steps.push("Si le retrait est autorisé, préparer la désactivation séparément sur la fiche. Relire le compte après confirmation."),
            Some(false)=>report.steps.push("Compte déjà désactivé. Vérifier la date de retrait et le délai de conservation avant toute autre démarche."),
            None=>report.steps.push("État indéterminé. Suspendre le retrait et demander une relecture avec le profil habilité."),
        }
        report.steps.push("Conserver les preuves selon les règles de l’organisation. Cette console ne supprime aucun compte.");
        Ok(report)
    }

    pub(super) fn retirement_action(
        &mut self,
        input: &Value,
        index: &Index,
        read: &mut Read,
    ) -> Data {
        if self.tab != "search" || input.as_object().map(|m| m.len()) != Some(1) {
            return Err(STALE.into());
        }
        if input["op"] == "adRetireExport" {
            return Ok(json!({"export":self.retirement.as_ref().ok_or(STALE)?.export()}));
        }
        self.membership = None;
        self.retirement = Some(match field(input, "op") {
            "adRetireUnit" => self.retirement_unit(read)?,
            "adRetireAccount" => self.retirement_account(index, read)?,
            _ => return Err(STALE.into()),
        });
        Ok(json!({}))
    }

    pub(super) fn retirement_panel(&self, out: &mut String, unit: bool) {
        if self.tab != "search" || self.edit_plan.is_some() || self.group_plan.is_some() {
            return;
        }
        let (op, title) = if unit {
            if self.branch == 0
                || !self
                    .live_branch(self.branch)
                    .is_ok_and(group_lifecycle::creatable)
            {
                return;
            }
            ("adRetireUnit", "Étudier le retrait de cette unité")
        } else {
            if !self
                .recovery_object()
                .is_some_and(|v| matches!(field(&v, "kind"), "user" | "computer"))
            {
                return;
            }
            ("adRetireAccount", "Étudier le retrait de ce compte")
        };
        let report = self.retirement.as_ref().filter(|v| v.unit == unit);
        let _ = write!(
            out,
            r#"<details class="ad-retire"{}><summary>{title}</summary><p>Diagnostic en lecture seule. Aucune action automatique.</p><button class="outline" data-op="{op}">Relire et examiner les dépendances</button>"#,
            if report.is_some() { " open" } else { "" }
        );
        if let Some(report) = report {
            let _ = write!(out, "<h4>Constats · {}</h4><dl>", e(&report.at));
            for (key, value) in &report.facts {
                let _ = write!(out, "<div><dt>{key}</dt><dd>{}</dd></div>", e(value));
            }
            out.push_str("</dl><h4>Avant le retrait</h4><ol>");
            for step in &report.steps {
                let _ = write!(out, "<li>{step}</li>");
            }
            out.push_str(r#"</ol><button class="outline" data-op="adRetireExport">Exporter le diagnostic privé</button>"#);
        }
        out.push_str("</details>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUID: &str = "bbbbbbbb-1111-4333-8444-aaaaaaaaaaaa";
    fn denied(_: &Value) -> Data {
        panic!("Aucune lecture attendue")
    }

    #[test]
    fn unit_review_stays_one_level_and_cannot_arm_a_delete() {
        let base = &crate::enterprise::active().scope;
        let dn = format!("OU=Essai,{base}");
        let mut s = State::default();
        s.run(&json!({"op":"open"}), &[], &[], &mut denied).unwrap();
        s.branches.push(Branch {
            dn: dn.clone(),
            name: "Essai".to_owned(),
            guid: GUID.to_owned(),
            live: true,
            ..Default::default()
        });
        s.branch = 1;
        let op = json!({"op":"adRetireUnit"});
        assert!(s
            .run(&json!({"op":"adRetireUnit","dn":dn}), &[], &[], &mut denied)
            .is_err());
        let mut n = 0;
        let result = s
            .run(&op, &[], &[], &mut |q| {
                assert_eq!(q["action"], "DirectoryBrowse");
                n += 1;
                let records = if q["base"] == *base {
                    assert_eq!(q["op"], "tree");
                    json!([{"id":GUID,"name":"Essai","dn":dn,"kind":"ou"}])
                } else if q["op"] == "tree" {
                    assert_eq!(q["base"], dn);
                    json!([])
                } else {
                    assert_eq!(q["op"], "list");
                    assert_eq!(q["recursive"], false);
                    json!([{"id":"autre","kind":"computer","dn":format!("CN=Essai,{dn}")}])
                };
                Ok(json!({"op":q["op"],"base":q["base"],"rows":records}))
            })
            .unwrap();
        assert_eq!(n, 4);
        assert!(field(&result, "html").contains("Retrait bloqué"));
        assert!(s.recovery_request(&json!({"op":"ouDelete"})).is_err());
        let report = s
            .run(&json!({"op":"adRetireExport"}), &[], &[], &mut denied)
            .unwrap();
        assert!(field(&report, "export").contains("Postes\t1"));
        assert!(!field(&report, "export").contains("CN="));
        assert!(s
            .run(&op, &[], &[], &mut |q| Ok(
                json!({"op":"tree","base":q["base"],"rows":[]})
            ))
            .is_err());
        assert!(s
            .run(&json!({"op":"adRetireExport"}), &[], &[], &mut denied)
            .is_err());
    }

    #[test]
    fn account_review_rereads_one_identity_and_expires_on_navigation() {
        let mut s = State::default();
        let row = json!({"id":GUID,"dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),
            "kind":"user","account":"exemple","name":"Exemple","enabled":false,"groups":[],"groupsPartial":true});
        let mut read = |q: &Value| -> Data {
            assert_eq!(q["action"], "DirectoryBrowse");
            Ok(json!({"op":q["op"],"rows":[row]}))
        };
        let request = json!({"op":"adRetireAccount"});
        assert!(s.run(&request, &[], &[], &mut denied).is_err());
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
        ] {
            s.run(&form, &[], &[], &mut read).unwrap();
        }
        let result = s.run(&request, &[], &[], &mut read).unwrap();
        let html = field(&result, "html");
        assert!(html.contains("Compte déjà désactivé") && html.contains("Lecture partielle"));
        assert!(s.edit_plan.is_none());
        s.run(&json!({"op":"close"}), &[], &[], &mut denied)
            .unwrap();
        assert!(s.retirement.is_none());
    }
}
