//! Les filtres locaux comparent des composants de DN. Une lecture en ligne
//! exige en plus le GUID de l’unité, relu avant et après le relevé.
use super::*;
use crate::directory::{group_lifecycle::guid, split_dn};
use crate::domenia::selection::report::alert_flags;

#[derive(Default)]
pub(super) struct Preferences {
    disabled: bool,
    alerts_disabled: bool,
    archive: String,
}

impl Preferences {
    pub(super) fn remember(&mut self, doc: &Value) {
        self.archive = field(&doc["scopes"]["archive"], "dn").to_owned();
    }

    fn alerts(&self) -> bool {
        !self.disabled && !self.alerts_disabled
    }
}

fn below(mut dn: &str, base: &str) -> bool {
    for _ in 0..96 {
        let Some((_, parent)) = split_dn(dn) else {
            return false;
        };
        if parent.eq_ignore_ascii_case(base) {
            return true;
        }
        dn = parent;
    }
    false
}

fn unit(entry: &Value) -> Result<Branch, String> {
    let dn = field(entry, "dn");
    let id = field(entry, "id");
    if !guid(id) || !below(dn, &crate::enterprise::active().scope) {
        return Err("Unité hors du profil ou identité invalide. Choisissez de nouveau l’unité dans l’explorateur.".into());
    }
    Ok(Branch {
        name: field(entry, "name").to_owned(),
        dn: dn.to_owned(),
        guid: id.to_owned(),
        live: true,
        ..Default::default()
    })
}

impl Desk {
    pub(super) fn census_scope(&self, doc: &Value) -> Result<Option<Branch>, String> {
        let entry = &doc["scopes"]["census"];
        if self.scopes.disabled || entry.is_null() {
            Ok(None)
        } else {
            unit(entry).map(Some)
        }
    }

    pub(super) fn copy_contains(&self, row: &Value) -> bool {
        let base = field(&self.doc["scopes"]["copy"], "dn");
        !self.scopes.alerts() || base.is_empty() || below(field(row, "dn"), base)
    }

    pub(super) fn copy_scope_panel(&self, out: &mut String) {
        if !self.scopes.alerts() {
            return;
        }
        let entry = &self.doc["scopes"]["copy"];
        if entry.is_null() {
            out.push_str(r#"<small class="ad-summary ad-default">Pour cibler un relevé de comptes, choisissez une unité dans l’explorateur puis « Alertes hors connexion ».</small>"#);
            return;
        }
        let _ = write!(
            out,
            r#"<div class="ad-default ad-summary stack"><strong>Alertes hors connexion · unité et sous-unités</strong><code>{}</code><small>La copie peut ne couvrir qu’une partie de cette unité. Pour changer le périmètre, utilisez l’arbre. Sélectionnez sa racine pour retirer la préférence.</small>
            <div class="actions"><button class="outline" data-op="deskScopeRead">Relire les comptes de cette unité</button><small>Nouveau relevé des utilisateurs et postes, sans les filtres locaux. Classement après vérification.</small></div></div>"#,
            e(field(entry, "dn"))
        );
    }
}

impl State {
    pub(crate) fn set_scopes(&mut self, enabled: bool, alerts: bool) {
        self.desk.scopes.disabled = !enabled;
        self.desk.scopes.alerts_disabled = !alerts;
    }

    pub(in crate::domenia) fn scope_controls(&self, out: &mut String) {
        if self.desk.scopes.disabled || self.live_branch(self.branch).is_err() {
            return;
        }
        let target = &self.branches[self.branch];
        let title = if self.branch == 0 {
            "Retirer une préférence par écran"
        } else {
            "Préférences par écran"
        };
        let _ = write!(
            out,
            r#"<details class="ad-default"><summary>{title}</summary>"#
        );
        if self.branch == 0 {
            out.push_str("<p>La racine retire uniquement la préférence de l’écran choisi.</p>");
        } else {
            let _ = write!(out, "<code>{}</code><p>Utiliser cette unité et ses sous-unités sur l’écran choisi. Les autres écrans gardent leur portée. Pour retirer une préférence, revenez à la racine de l’arbre.</p>", e(&target.dn));
        }
        out.push_str(r#"<div class="actions">
            <button class="outline ad-summary" data-op="deskScopeArchive">Objets déjà lus</button>
            <button class="outline ad-summary" data-op="deskScopeCopy">Alertes hors connexion</button>
            <button class="outline ad-census" data-op="deskScopeCensus">Recensement</button></div></details>"#);
    }

    pub(in crate::domenia) fn archive_scope(
        &self,
        out: &mut String,
        rows: &mut Vec<(usize, usize)>,
    ) {
        let prefs = &self.desk.scopes;
        if prefs.alerts() && !prefs.archive.is_empty() {
            rows.retain(|&(i, j)| below(field(&self.history[i].rows[j], "dn"), &prefs.archive));
            let _ = write!(
                out,
                r#"<div class="ad-summary ad-default">Objets déjà lus dans l’unité et ses sous-unités · <code>{}</code><small>Filtre sur les chemins observés. Choisissez une autre unité depuis l’arbre ou sa racine pour retirer ce filtre.</small></div>"#,
                e(&prefs.archive)
            );
        }
    }

    pub(super) fn save_scope(&self, doc: &mut Value, op: &str) -> Result<String, String> {
        let key = match op {
            "deskScopeArchive" => "archive",
            "deskScopeCopy" => "copy",
            "deskScopeCensus" => "census",
            _ => return Err(STALE.into()),
        };
        if self.tab != "search"
            || self.desk.scopes.disabled
            || key != "census" && !self.desk.scopes.alerts()
        {
            return Err(STALE.into());
        }
        if key == "census" && !doc["census"].is_null() {
            return Err("Terminez le recensement en cours avant de changer son unité.".into());
        }
        let b = self.live_branch(self.branch)?;
        if self.branch == 0 {
            if let Some(prefs) = doc["scopes"].as_object_mut() {
                prefs.remove(key);
            }
            return Ok("Préférence retirée pour cet écran.".into());
        }
        let saved = json!({"dn":b.dn,"name":b.name,"id":b.guid});
        unit(&saved)?;
        if !doc["scopes"].is_null() && !doc["scopes"].is_object() {
            return Err(INVALID.into());
        }
        doc["scopes"][key] = saved;
        Ok("Unité enregistrée pour cet écran. Aucune lecture lancée.".into())
    }

    pub(super) fn preview_scope(&self, doc: &Value, read: &mut Read) -> Data {
        if self.desk.family != "index" || !self.desk.scopes.alerts() {
            return Err(STALE.into());
        }
        let b = unit(&doc["scopes"]["copy"])?;
        census::verify_unit(read, &b.dn, &b.guid)?;
        let start = now();
        let mut ids = BTreeSet::new();
        let mut objects = Vec::new();
        let mut affected = 0;
        for kind in ["user", "computer"] {
            let req = json!({"action":"DirectoryBrowse","op":"list","base":b.dn,"kind":kind,
                "query":"","prefix":false,"recursive":true});
            let (items, warning) = rows(read(&req)?, "list", &b.dn)?;
            if !warning.is_empty() || items.len() + objects.len() > 2000 {
                return Err("Lecture partielle ou plus de 2 000 comptes. Choisissez une unité plus précise. Copie conservée.".into());
            }
            for item in items {
                let id = field(&item, "id");
                if item["kind"] != kind
                    || !below(field(&item, "dn"), &b.dn)
                    || !guid(id)
                    || !ids.insert(id.to_ascii_lowercase())
                {
                    return Err(INVALID.into());
                }
                affected += usize::from(alert_flags(&item).contains(&true));
                objects.push(project_copy(&item));
            }
        }
        if objects.is_empty() {
            return Err("Aucun compte visible. La copie actuelle est conservée.".into());
        }
        census::verify_unit(read, &b.dn, &b.guid)?;
        let retention = if list(doc, "snapshots").len() >= 3 {
            " La troisième copie sera retirée."
        } else {
            ""
        };
        let preview = format!("Classer ce nouveau relevé local ?{retention}\n{}\n{} comptes visibles dont {affected} avec alerte. L’absence d’un objet ne prouve aucune suppression.", b.dn, objects.len());
        let item = json!({"at":start,"base":b.dn,"when":stamp(),"partial":false,
            "criteria":{"accounts":b.guid,"recursive":true},"rows":objects});
        Ok(json!({"preview":preview,"item":item}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: &str = "11111111-2222-4333-8444-555555555555";
    const OTHER: &str = "21111111-2222-4333-8444-555555555555";
    const USER: &str = "31111111-2222-4333-8444-555555555555";
    const PC: &str = "41111111-2222-4333-8444-555555555555";

    fn dn() -> String {
        format!("OU=Exemple,{}", crate::enterprise::active().scope)
    }

    fn state() -> State {
        State {
            tab: "search",
            branch: 1,
            branches: vec![
                Branch {
                    live: true,
                    ..Default::default()
                },
                Branch {
                    name: "Exemple".into(),
                    dn: dn(),
                    guid: UNIT.into(),
                    live: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    fn reply(q: &Value, id: &str) -> Data {
        assert_eq!(q["action"], "DirectoryBrowse");
        if q["op"] == "tree" {
            assert_eq!(q["base"], crate::enterprise::active().scope);
            return Ok(
                json!({"op":"tree","base":q["base"],"rows":[{"name":"Exemple","kind":"ou","id":id,"dn":dn()}]}),
            );
        }
        assert_eq!(q["op"], "list");
        assert_eq!(q["base"], dn());
        assert_eq!(q["recursive"], true);
        let user = q["kind"] == "user";
        let name = if user { "Personne" } else { "Poste" };
        Ok(json!({"op":"list","base":q["base"],"rows":[
            {"id":if user {USER} else {PC},"kind":q["kind"],"name":name,
                "dn":format!("CN={name},OU=Enfants,{}",dn()),"enabled":true,"mustChange":user}
        ]}))
    }

    #[test]
    fn independent_scopes_are_bound_to_the_tree_and_can_be_cleared_separately() {
        let mut s = state();
        let mut doc = json!({"base":{"baseId":OTHER}});
        for op in ["deskScopeArchive", "deskScopeCopy", "deskScopeCensus"] {
            s.save_scope(&mut doc, op).unwrap();
        }
        s.desk.doc = doc.clone();
        s.desk.scopes.remember(&doc);
        assert!(s
            .desk
            .copy_contains(&json!({"dn":format!("CN=A,OU=X,{}",dn())})));
        let outside = json!({"dn":format!("CN=A\\,{},OU=Autre",dn())});
        assert!(!s.desk.copy_contains(&outside));
        assert!(!below("CN=A\\,OU=X,DC=demo", "OU=X,DC=demo"));
        assert!(below("CN=A\\,B,OU=X,DC=demo", "ou=x,dc=demo"));
        s.branch = 0;
        s.save_scope(&mut doc, "deskScopeArchive").unwrap();
        assert!(doc["scopes"]["archive"].is_null());
        assert_eq!(doc["scopes"]["copy"]["id"], UNIT);
        assert_eq!(doc["base"]["baseId"], OTHER);
        assert_eq!(s.desk.census_scope(&doc).unwrap().unwrap().guid, UNIT);
        doc["census"] = json!({});
        assert!(s.save_scope(&mut doc, "deskScopeCensus").is_err());
        s.set_scopes(true, false);
        assert!(s.desk.copy_contains(&outside));
        assert!(s.save_scope(&mut doc, "deskScopeCopy").is_err());
        s.set_scopes(false, true);
        assert!(s.desk.census_scope(&doc).unwrap().is_none());
    }

    #[test]
    fn archive_pref_reopens_locally_and_moved_accounts_never_reappear_in_the_old_unit() {
        let mut s = State {
            allow_default: true,
            ..Default::default()
        };
        let mut doc = json!({});
        state().save_scope(&mut doc, "deskScopeArchive").unwrap();
        s.run(&json!({"op":"open"}), &[], &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryDesk");
            assert_eq!(q["op"], "load");
            Ok(json!({"revision":1,"data":doc}))
        })
        .unwrap();
        assert_eq!(s.branch, 0);
        for parent in [
            dn(),
            format!("OU=Autre,{}", crate::enterprise::active().scope),
        ] {
            s.run(&json!({"op":"list","kind":"all"}), &[], &[], &mut |q| {
                assert_eq!(q["op"],"list");
                Ok(json!({"op":"list","rows":[{"name":"Objet témoin","id":USER,"kind":"user","locked":true,"dn":format!("CN=A,{parent}")}]}))
            }).unwrap();
        }
        let archive = |s: &mut State| {
            s.run(&json!({"op":"archive"}), &[], &[], &mut |_| {
                panic!("Aucun appel distant")
            })
            .unwrap()
        };
        let result = archive(&mut s);
        assert!(field(&result, "html").contains("Verrouillés · 0"));
        assert!(!field(&result, "html").contains("Objet témoin"));
        s.set_scopes(false, true);
        let result = archive(&mut s);
        assert!(field(&result, "html").contains("Verrouillés · 1"));
        assert!(field(&result, "html").contains("Objet témoin"));
    }

    #[test]
    fn manual_snapshot_is_previewed_once_then_committed_only_to_the_private_desk() {
        let mut s = state();
        let mut document = json!({"revision":0,"data":{}});
        let mut requests = Vec::new();
        let mut run = |s: &mut State, op: &str| {
            s.run(&json!({"op":op,"base":"OU=Autre","id":OTHER}), &[], &[], &mut |q| {
                if q["action"] == "DirectoryDesk" {
                    if q["op"]=="save" {
                        assert_eq!(document["revision"], q["expected"]);
                        document=json!({"revision":q["expected"].as_u64().unwrap()+1,"data":q["data"]});
                    }
                    return Ok(document.clone());
                }
                requests.push(field(q,"op").to_owned());
                reply(q, UNIT)
            })
        };
        run(&mut s, "deskScopeCopy").unwrap();
        assert_eq!(s.desk.doc["scopes"]["copy"]["dn"], dn());
        s.branch = 0;
        let plan = run(&mut s, "deskScopeRead").unwrap();
        assert!(field(&plan, "html").contains("2 comptes visibles dont 1 avec alerte"));
        assert!(s.desk.doc["snapshots"].is_null());
        run(&mut s, "deskCancel").unwrap();
        assert!(run(&mut s, "deskScopeApply").is_err());
        run(&mut s, "deskScopeRead").unwrap();
        let result = run(&mut s, "deskScopeApply").unwrap();
        assert!(field(&result, "html").contains("Comptes à traiter · 1 sur 2"));
        assert!(run(&mut s, "deskScopeApply").is_err());
        assert_eq!(list(&s.desk.doc, "snapshots").len(), 1);
        assert_eq!(s.branch, 0);
        assert_eq!(
            requests,
            ["tree", "list", "list", "tree", "tree", "list", "list", "tree"]
        );
    }

    #[test]
    fn no_partial_out_of_scope_duplicate_or_replaced_unit_can_be_committed() {
        let mut s = state();
        let mut doc = json!({});
        s.save_scope(&mut doc, "deskScopeCopy").unwrap();
        s.desk.family = "index";
        for fault in ["before", "after", "partial", "duplicate", "outside"] {
            let mut reads = 0;
            let preview = s.preview_scope(&doc, &mut |q| {
                reads += 1;
                let mut result = reply(
                    q,
                    if fault == "before" || fault == "after" && reads == 4 {
                        OTHER
                    } else {
                        UNIT
                    },
                )?;
                if q["op"] == "list" {
                    match fault {
                        "partial" => result["partial"] = json!(true),
                        "duplicate" => result["rows"][0]["id"] = json!(USER),
                        "outside" => result["rows"][0]["dn"] = json!("CN=A,OU=Autre"),
                        _ => (),
                    }
                }
                Ok(result)
            });
            assert!(preview.is_err(), "{fault}");
            assert!(doc["snapshots"].is_null());
        }
    }
}
