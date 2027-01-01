//! Dossier de retrait en lecture seule. La conclusion ne vaut jamais un
//! aperçu d’écriture. Chaque opération garde sa propre confirmation native.
use super::*;
use crate::{directory, studio::escape as e};
use crate::clock::Instant;
use std::time::Duration;

const REASSESS: &str =
    "Dossier de retrait incomplet, expiré ou modifié. Relisez les dépendances avant de poursuivre.";

pub(super) struct Report {
    unit: bool,
    at: String,
    facts: Vec<(&'static str, String)>,
    steps: Vec<&'static str>,
    checked: Instant,
    // Écran masqué ou lecture seule. Les constats restent, la suite est à refaire.
    closed: bool,
    // Comparaison locale uniquement. Les liens ne figurent ni dans le
    // formulaire, ni dans le fichier de diagnostic.
    evidence: Value,
    ready: bool,
    removable: bool,
}

impl Report {
    fn new(unit: bool, name: &str, id: &str) -> Self {
        Self {
            unit,
            at: stamp(),
            facts: vec![("Objet", name.to_owned()), ("GUID relu", id.to_owned())],
            steps: vec![],
            checked: Instant::now(),
            closed: false,
            evidence: Value::Null,
            ready: false,
            removable: false,
        }
    }

    fn fact(&mut self, key: &'static str, value: impl ToString) {
        self.facts.push((key, value.to_string()));
    }

    fn current(&self) -> bool {
        self.ready && !self.closed && self.checked.elapsed() < Duration::from_secs(120)
    }

    /// Rend vrai si une suite pouvait encore être préparée depuis ce dossier.
    pub(super) fn armed(&self) -> bool {
        self.current() || self.removable
    }
    pub(super) fn disarm(&mut self) -> bool {
        let armed = self.armed();
        self.closed = true;
        self.removable = false;
        armed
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
        report.removable = !recent && !partial && units.is_empty() && objects.is_empty();
        report.ready = recent && !partial && units.is_empty() && objects.is_empty();
        report.evidence = json!({"id":b.guid, "dn":b.dn, "name":b.name,
            "parentId":self.branches[b.parent].guid,"branch":self.branch});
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
        if report.ready {
            report.fact(
                "Conclusion",
                "Annulation à instruire, sous réserve de vérification du reçu",
            );
            report.steps.push("Le contrôleur doit encore confirmer le reçu, le parent, le délai de deux heures et l’absence de modifications. L’annulation supprime définitivement cette unité.");
        } else {
            report.fact("Conclusion", "Annulation indisponible");
            report.steps.push("Si la création est récente, ouvrir les relevés locaux du même profil puis actualiser l’arbre. Pour une unité préexistante vide, vérifiez les délégations avant toute suppression.");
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
        if !field(row, "changed").is_empty() {
            report.fact("Dernière modification", field(row, "changed"));
        }
        report.fact(
            "Groupes directs visibles",
            row["groups"]
                .as_array()
                .map(|v| v.len().to_string())
                .unwrap_or_else(|| "Inconnu".into()),
        );
        let link = index.link(row);
        let links: BTreeSet<_> = link
            .indices
            .iter()
            .map(|&i| field(&index.hosts[i], "uuid"))
            .collect();
        report.evidence = json!({"id":row["id"],"dn":row["dn"],"kind":row["kind"],
            "account":row["account"],"name":row["name"],"flags":row["flags"],
            "manager":row["manager"],"groups":row["groups"],"links":links,
            "branch":self.branch});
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
        let partial = row["groupsPartial"] != false
            || !row["groups"].is_array()
            || !field(row, "localWarning").is_empty();
        if partial {
            report.steps.push(
                "Lecture partielle. Compléter le contrôle des dépendances avec le profil habilité.",
            );
        } else if uncertain(row, "groups") {
            // Liste vide au droit indéterminé. Le dossier l’annonce avant l’aperçu.
            report.steps.push("Aucun groupe visible, sans preuve que le compte connecté peut lire cette liste. La vérifier avec le profil habilité.");
        }
        if link.ambiguous || link.mismatch || index.hosts.is_empty() {
            report
                .steps
                .push("Vérifier le lien avec le parc avant de réaffecter un poste ou ses données.");
        }
        report.steps.push("Vérifier le groupe principal, les groupes imbriqués et les responsabilités. Prévoir la relève des services et des accès qui dépendent du compte.");
        report.removable = row["enabled"] == false
            && !partial
            && !link.ambiguous
            && !link.mismatch
            && row["groups"].as_array().is_some_and(Vec::is_empty)
            && row["flags"].as_u64().is_some_and(|n| n & 2 != 0);
        let closed = account_edit::obstacle("accountDisable", row);
        report.ready = closed.is_none()
            && !partial
            && row["delegation"]["enable"] == true
            && row["flags"].as_u64().is_some_and(|n| n & 2 == 0)
            && !link.ambiguous
            && !link.mismatch;
        report.fact(
            "Conclusion",
            if report.ready {
                "Désactivation à instruire après validation des dépendances"
            } else {
                "Désactivation indisponible dans ce dossier"
            },
        );
        match row["enabled"].as_bool() {
            Some(true) if report.ready => report.steps.push("Valider le retrait et la continuité des services avant de préparer la désactivation. Relire le compte après confirmation."),
            Some(true) => report.steps.push(closed.unwrap_or("Contrôler l’état du compte, la délégation et les dépendances avant de refaire le diagnostic.")),
            Some(false)=>report.steps.push("Compte déjà désactivé. Vérifier la date de retrait et le délai de conservation avant toute autre démarche."),
            None=>report.steps.push("État indéterminé. Suspendre le retrait et demander une relecture avec le profil habilité."),
        }
        report.steps.push("Conserver les preuves selon les règles de l’organisation. La suppression est réservée aux comptes désactivés sans groupe direct.");
        Ok(report)
    }

    fn prepare_retirement(&mut self, input: &Value, index: &Index, read: &mut Read) -> Data {
        self.edit_plan = None;
        self.membership = None;
        // Une seule tentative par dossier, y compris si la relecture échoue.
        let reviewed = self.retirement.take().ok_or(REASSESS)?;
        let unit = match input["op"].as_str() {
            Some("adRetireUndo") => true,
            Some("adRetireDisable") => false,
            _ => return Err(REASSESS.into()),
        };
        if self.tab != "search"
            || reviewed.unit != unit
            || !reviewed.current()
            || input.as_object().map(|m| m.len()) != Some(3)
            || input["approved"] != "1"
            || input["checked"] != "1"
        {
            return Err(REASSESS.into());
        }
        let (fresh, prepare, action) = if unit {
            (self.retirement_unit(read)?, "prepareOuDelete", "ouDelete")
        } else {
            (
                self.retirement_account(index, read)?,
                "prepareAccountDisable",
                "accountDisable",
            )
        };
        if !fresh.ready
            || reviewed.evidence != fresh.evidence
            || reviewed.facts != fresh.facts
            || !reviewed.current()
        {
            return Err(REASSESS.into());
        }
        // L'inspection native contrôle aussi les protections, le reçu d'OU
        // et la révision. Ne garder l'aperçu que si les deux lectures concordent.
        self.prepare_edit(&json!({"op":prepare}), read)?;
        let evidence = &reviewed.evidence;
        let matches = self.edit_request(action).is_ok_and(|plan| {
            plan["object"]["id"] == evidence["id"]
                && plan["object"]["dn"] == evidence["dn"]
                && if unit {
                    evidence["parentId"] == ""
                        || plan["snapshot"]["parentId"] == evidence["parentId"]
                } else {
                    plan["snapshot"]["before"] == evidence["flags"].to_string()
                }
        });
        if !matches || !reviewed.current() {
            self.edit_plan = None;
            return Err(REASSESS.into());
        }
        Ok(json!({}))
    }

    fn request_leaf(&mut self, input: &Value, index: &Index, read: &mut Read) -> Data {
        self.edit_plan = None;
        self.membership = None;
        let old = self.retirement.take().ok_or(REASSESS)?;
        if self.tab != "search"
            || !old.removable
            || old.checked.elapsed() >= Duration::from_secs(120)
            || input.as_object().map(|m| m.len()) != Some(4)
            || input["confirm"] != "SUPPRIMER"
            || input["approved"] != "1"
            || input["backup"] != "1"
        {
            return Err(REASSESS.into());
        }
        let fresh = if old.unit {
            self.retirement_unit(read)?
        } else {
            self.retirement_account(index, read)?
        };
        if !fresh.removable
            || old.evidence != fresh.evidence
            || old.facts != fresh.facts
            || old.checked.elapsed() >= Duration::from_secs(120)
        {
            return Err(REASSESS.into());
        }
        let o = old.evidence;
        let object = json!({"name":o["name"],"dn":o["dn"],"id":o["id"],
            "kind":if old.unit{"ou"}else{field(&o,"kind")},"account":field(&o,"account")});
        self.prepare_leaf(object, read)?;
        if !self.edit_request("leafDelete").is_ok_and(|plan| {
            (!old.unit || o["parentId"] == "" || plan["snapshot"]["parentId"] == o["parentId"])
                && old.checked.elapsed() < Duration::from_secs(120)
        }) {
            self.edit_plan = None;
            return Err(REASSESS.into());
        }
        Ok(json!({}))
    }

    pub(super) fn retirement_action(
        &mut self,
        input: &Value,
        index: &Index,
        read: &mut Read,
    ) -> Data {
        if input["op"] == "adRetireLeaf" {
            return self.request_leaf(input, index, read);
        }
        if matches!(field(input, "op"), "adRetireDisable" | "adRetireUndo") {
            return self.prepare_retirement(input, index, read);
        }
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
            let _ = write!(out, "<h4>Constats · {}</h4><dl>", crate::formats::text(&report.at));
            for (key, value) in &report.facts {
                // Un nom ou un compte peut contenir une date. Il reste écrit comme dans l’annuaire.
                let shown = if key.starts_with("Dernière ") { crate::formats::text(value) } else { e(value) };
                let _ = write!(out, "<div><dt>{key}</dt><dd>{shown}</dd></div>");
            }
            out.push_str("</dl><h4>Avant le retrait</h4><ol>");
            for step in &report.steps {
                let _ = write!(out, "<li>{step}</li>");
            }
            out.push_str(r#"</ol><button class="outline" data-op="adRetireExport">Exporter le diagnostic privé</button>"#);
            if report.removable && report.checked.elapsed() < Duration::from_secs(120) {
                out.push_str(r#"<details class="ad-leafDelete"><summary>Suppression définitive de cet objet</summary>
                <form class="stack"><p class="danger">Une seule fiche sera supprimée. Les accès associés seront perdus. Aucun retour arrière depuis la console.</p>
                <label><input type="checkbox" name="approved" value="1" required> Le retrait définitif est autorisé et les dépendances ont été traitées.</label>
                <label><input type="checkbox" name="backup" value="1" required> J’ai vérifié la sauvegarde et la durée de conservation.</label>
                <label class="field"><span>Saisissez SUPPRIMER pour préparer l’aperçu</span><input name="confirm" required pattern="SUPPRIMER" autocomplete="off"></label>
                <button class="outline" data-op="adRetireLeaf">Vérifier avant suppression</button></form></details>"#);
            }
            if report.current() {
                let (feature, op, label, check) = if unit {
                    (
                        "ouDelete",
                        "adRetireUndo",
                        "l’annulation de cette création",
                        "les dépendances, les protections et les liens de stratégie",
                    )
                } else {
                    (
                        "accountDisable",
                        "adRetireDisable",
                        "la désactivation",
                        "les groupes, les liens avec le parc et la relève des services",
                    )
                };
                let _ = write!(
                    out,
                    r#"<form class="stack ad-{feature}">
                <p>Ce dossier permet de préparer un aperçu pendant deux minutes. Une confirmation séparée reste obligatoire.</p>
                <label><input type="checkbox" name="approved" value="1" required> Le retrait de cet objet a été autorisé.</label>
                <label><input type="checkbox" name="checked" value="1" required> J’ai vérifié {check}.</label>
                <button class="outline" data-op="{op}">Relire et préparer {label}</button></form>"#
                );
            } else if report.ready {
                out.push_str("<p>Dossier expiré. Relisez les dépendances.</p>");
            }
        }
        out.push_str("</details>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUID: &str = "bbbbbbbb-1111-4333-8444-aaaaaaaaaaaa";
    const OTHER: &str = "aaaaaaaa-1111-4333-8444-bbbbbbbbbbbb";
    fn denied(_: &Value) -> Data {
        panic!("Aucune lecture attendue")
    }

    #[test]
    fn disabled_leaf_requires_typed_review_recheck_and_single_execution() {
        let mut s = State::default();
        let row = json!({"id":GUID,"dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),
         "kind":"user","account":"exemple","name":"Exemple","enabled":false,"groups":[],"groupsPartial":false,"flags":514});
        let mut lookup = |q: &Value| {
            assert_eq!(q["action"], "DirectoryBrowse");
            Ok(json!({"op":q["op"],"rows":[row]}))
        };
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
        ] {
            s.run(&form, &[], &[], &mut lookup).unwrap();
        }
        let review = json!({"op":"adRetireAccount"});
        let prep = json!({"op":"adRetireLeaf","confirm":"SUPPRIMER","approved":"1","backup":"1"});
        let op = json!({"op":"leafDelete"});
        for key in ["confirm", "approved", "backup", "target"] {
            let html = s.run(&review, &[], &[], &mut lookup).unwrap();
            assert!(field(&html, "html").contains("data-op=\"adRetireLeaf\""));
            let mut bad = prep.clone();
            bad[key] = json!("autre");
            assert!(s.run(&bad, &[], &[], &mut denied).is_err());
            assert!(s.recovery_request(&op).is_err() && s.retirement.is_none());
        }
        s.run(&review, &[], &[], &mut lookup).unwrap();
        s.run(&prep,&[],&[],&mut|q|{
            if q["action"]=="DirectoryBrowse" {return lookup(q)}
            assert_eq!(q["action"],"DirectoryEditInspect");
            Ok(json!({"id":GUID,"parentId":"cdcccccc-1111-4333-8444-aaaaaaaaaaaa","controller":"dddddddd-1111-4333-8444-aaaaaaaaaaaa","revision":4}))
        }).unwrap();
        let expected = s.recovery_request(&op).unwrap();
        assert_eq!(expected["object"]["id"], GUID);
        let mut sends = 0;
        let reply = s
            .run(&op, &[], &[], &mut |q| {
                assert_eq!(*q, expected);
                sends += 1;
                Ok(json!({"verified":true,"id":GUID,"message":"Suppression vérifiée."}))
            })
            .unwrap();
        assert_eq!(sends, 1);
        assert_eq!(reply["verified"], true);
        assert!(s.recovery_request(&op).is_err() && s.detail.is_none());
    }
    fn account_review() -> (State, Value) {
        let mut s = State::default();
        let scope = &crate::enterprise::active().scope;
        let row = json!({"id":GUID,"dn":format!("CN=Exemple,{scope}"),
            "kind":"user","account":"exemple","name":"Exemple","enabled":true,
            "groups":[format!("CN=Equipe,{scope}")],"groupsPartial":false,
            "delegation":{"enable":true},"flags":512});
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
            json!({"op":"adRetireAccount"}),
        ] {
            let result = s
                .run(&form, &[], &[], &mut |q| {
                    assert_eq!(q["action"], "DirectoryBrowse");
                    Ok(json!({"op":q["op"],"rows":[row]}))
                })
                .unwrap();
            if form["op"] == "adRetireAccount" {
                assert!(field(&result, "html").contains("data-op=\"adRetireDisable\""));
            }
        }
        let report = s
            .run(&json!({"op":"adRetireExport"}), &[], &[], &mut denied)
            .unwrap();
        assert!(field(&report, "export").contains("Conclusion"));
        assert!(!field(&report, "export").contains("CN=Equipe"));
        assert!(s.edit_plan.is_none());
        (s, row)
    }

    #[test]
    fn retirement_disable_binds_visible_dependencies_and_native_inspection() {
        let op = json!({"op":"adRetireDisable","approved":"1","checked":"1"});
        let confirm = json!({"op":"accountDisable"});
        for case in ["unchanged", "group", "partial", "right", "state"] {
            let (mut s, mut row) = account_review();
            match case {
                "group" => {
                    row["groups"][0] =
                        json!(format!("CN=Autre,{}", crate::enterprise::active().scope))
                }
                "partial" => row["groupsPartial"] = json!(true),
                "right" => row["delegation"]["enable"] = json!(false),
                _ => {}
            }
            let mut calls = 0;
            let result = s.run(&op, &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q["action"], "DirectoryBrowse");
                    assert_eq!(q["op"], "detail");
                    return Ok(json!({"op":"detail","rows":[row]}));
                }
                assert_eq!(q["action"], "DirectoryEditInspect");
                assert_eq!(q["operation"], "accountDisable");
                assert_eq!(q["object"]["id"], GUID);
                Ok(json!({"id":GUID,"stamp":format!("{OTHER}:15"),
                    "before":if case=="state" {"66048"} else {"512"},"link":"","linkedId":""}))
            });
            let ok = case == "unchanged";
            assert_eq!(calls, if ok || case == "state" { 2 } else { 1 });
            assert_eq!(result.is_ok(), ok);
            assert_eq!(s.recovery_request(&confirm).is_ok(), ok);
            assert!(s.retirement.is_none());
            assert!(s.run(&op, &[], &[], &mut denied).is_err());
            assert!(s.edit_plan.is_none());
        }
    }

    #[test]
    fn retirement_requires_two_current_checks_and_forbids_retargeting() {
        for op in [
            json!({"op":"adRetireDisable","approved":"1"}),
            json!({"op":"adRetireDisable","checked":"1"}),
            json!({"op":"adRetireDisable","approved":"1","checked":"1","id":OTHER}),
            json!({"op":"adRetireUndo","approved":"1","checked":"1"}),
        ] {
            let (mut s, _) = account_review();
            assert!(s.run(&op, &[], &[], &mut denied).is_err());
            assert!(s.retirement.is_none() && s.edit_plan.is_none());
        }
        let (mut s, _) = account_review();
        s.retirement.as_mut().unwrap().checked -= Duration::from_secs(121);
        assert!(s
            .run(
                &json!({"op":"adRetireDisable","approved":"1","checked":"1"}),
                &[],
                &[],
                &mut denied
            )
            .is_err());
        assert!(s.retirement.is_none() && s.edit_plan.is_none());
    }

    #[test]
    fn retirement_undo_recounts_the_children_and_matches_the_parent_receipt() {
        for case in ["unchanged", "added", "parent"] {
            let mut s = State::default();
            s.run(&json!({"op":"open"}), &[], &[], &mut denied).unwrap();
            let parent = format!("OU=Parent,{}", crate::enterprise::active().scope);
            let dn = format!("OU=Essai,{parent}");
            s.branches.push(Branch {
                dn: parent.clone(),
                name: "Parent".into(),
                guid: OTHER.into(),
                live: true,
                children: Some(vec![2]),
                ..Default::default()
            });
            s.branches.push(Branch {
                dn: dn.clone(),
                name: "Essai".into(),
                guid: GUID.into(),
                live: true,
                parent: 1,
                ..Default::default()
            });
            s.branches[0].children = Some(vec![1]);
            s.branch = 2;
            s.recent_ous.insert(GUID.to_owned(), Instant::now());
            let mut calls = 0;
            let mut read = |q: &Value| -> Data {
                calls += 1;
                if calls == 9 {
                    assert_eq!(q["action"], "DirectoryEditInspect");
                    assert_eq!(q["operation"], "ouDelete");
                    let id = if case == "parent" {
                        "cccccccc-1111-4333-8444-bbbbbbbbbbbb"
                    } else {
                        OTHER
                    };
                    return Ok(
                        json!({"id":GUID,"parentId":id,"stamp":format!("{OTHER}:15"),
                        "createdAt":OffsetDateTime::now_utc().unix_timestamp()}),
                    );
                }
                assert_eq!(q["action"], "DirectoryBrowse");
                let rows = if q["base"] == parent {
                    json!([{"id":GUID,"name":"Essai","dn":dn,"kind":"ou"}])
                } else if calls > 4 && case == "added" && q["op"] == "list" {
                    json!([{"id":OTHER,"dn":format!("CN=Exemple,{dn}"),"kind":"user"}])
                } else {
                    json!([])
                };
                Ok(json!({"op":q["op"],"base":q["base"],"rows":rows}))
            };
            let result = s
                .run(&json!({"op":"adRetireUnit"}), &[], &[], &mut read)
                .unwrap();
            assert!(field(&result, "html").contains("data-op=\"adRetireUndo\""));
            assert!(s.edit_plan.is_none());
            let op = json!({"op":"adRetireUndo","approved":"1","checked":"1"});
            let result = s.run(&op, &[], &[], &mut read);
            assert_eq!(calls, if case == "added" { 8 } else { 9 });
            assert_eq!(result.is_ok(), case == "unchanged");
            assert_eq!(
                s.recovery_request(&json!({"op":"ouDelete"})).is_ok(),
                case == "unchanged"
            );
            assert!(s.retirement.is_none());
        }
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

    #[test]
    fn un_nom_qui_contient_une_date_reste_celui_de_l_annuaire() {
        let mut s = State::default();
        let row = json!({"id":GUID,"dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),
            "kind":"user","account":"stage.2026-06-30","name":"Stage 2026-06-30","enabled":false,
            "groups":[],"groupsPartial":false,"flags":514,"changed":"30/12/2026 · 08:12 UTC"});
        let mut read = |q: &Value| -> Data { Ok(json!({"op":q["op"],"rows":[row]})) };
        let mut html = String::new();
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
            json!({"op":"detail"}),
            json!({"op":"adRetireAccount"}),
        ] {
            html = field(&s.run(&form, &[], &[], &mut read).unwrap(), "html").to_owned();
        }
        assert!(html.contains("<dt>Objet</dt><dd>Stage 2026-06-30</dd>"), "{html}");
        assert!(html.contains("<dt>Compte</dt><dd>stage.2026-06-30</dd>"));
        assert!(html.contains(r#"<dt>Dernière modification</dt><dd><time datetime="2026-12-30T08:12:00Z">"#));
    }
}
