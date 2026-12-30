//! Complément du formulaire de recherche. Le type et l’option sous-unités
//! sont communs aux deux modes. Seul le bouton LDAP envoie ce filtre.
use super::*;
use crate::directory::{validate_ldap_filter, LDAP_ATTRIBUTES};
use crate::studio::escape as e;

const EXAMPLES: &[(&str, &str)] = &[
    (
        "Postes sous Windows 11",
        "(&(objectCategory=computer)(operatingSystem=Windows 11*))",
    ),
    (
        "Postes sans nom DNS",
        "(&(objectCategory=computer)(!(dNSHostName=*)))",
    ),
    (
        "Utilisateurs sans service",
        "(&(objectCategory=person)(objectClass=user)(!(department=*)))",
    ),
    (
        "Service ou bureau contenant « accueil »",
        "(|(department=*accueil*)(physicalDeliveryOfficeName=*accueil*))",
    ),
    (
        "Groupes dont le nom commence par GRP-",
        "(&(objectCategory=group)(cn=GRP-*))",
    ),
];

impl State {
    pub(super) fn ldap_search(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        let form = input.as_object().ok_or(STALE)?;
        if self.tab != "search"
            || !matches!(field(input, "op"), "ldapSearch" | "ldapPreview")
            || form.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "op" | "ldap" | "kind" | "query" | "match" | "recursive"
                )
            })
        {
            return Err(STALE.into());
        }
        let branch = self.live_branch(self.branch)?;
        let kind = input["kind"].as_str().ok_or(STALE)?;
        if !matches!(kind, "all" | "computer" | "user" | "group") {
            return Err("Choisissez le type d’objet à rechercher.".into());
        }
        let recursive = match form.get("recursive") {
            None => false,
            Some(value) if value == "1" => true,
            _ => return Err(STALE.into()),
        };
        let ldap = validate_ldap_filter(input["ldap"].as_str().ok_or(STALE)?)?;
        let req = json!({"action":"DirectoryBrowse","op":"list","base":branch.dn,
            "kind":kind,"recursive":recursive,"ldap":ldap});
        if input["op"] == "ldapPreview" {
            let describe = |r: &Value| {
                let level = if r["recursive"] == true {
                    "Sous-unités incluses"
                } else {
                    "Unité seule"
                };
                let kind = match field(r, "kind") {
                    "user" => "Utilisateurs",
                    "computer" => "Postes",
                    "group" => "Groupes",
                    _ => "Tous les objets",
                };
                let base = field(r, "base");
                let unit = if base.is_empty() {
                    crate::enterprise::active().scope.as_str()
                } else {
                    base
                };
                let filter = field(r, "ldap");
                let text = if filter.is_empty() {
                    format!("Recherche simple · {}", field(r, "query"))
                } else {
                    filter.to_string()
                };
                format!(
                    "{unit} · {kind} · {level}
{text}"
                )
            };
            let old = self
                .current()
                .map(|r| {
                    format!(
                        "Dernier résultat · {} ligne(s)
{}",
                        r.rows.len(),
                        describe(&r.request)
                    )
                })
                .unwrap_or_else(|| "Aucun résultat antérieur".into());
            self.ldap_comparison = Some(format!(
                "{old}

Lecture proposée
{}",
                describe(&req)
            ));
            self.directory_form = req;
            return Ok(());
        }
        self.search(req, read, false, None)
    }

    pub(super) fn ldap_panel(&self, out: &mut String) {
        let prior = field(&self.directory_form, "ldap");
        let open = if prior.is_empty() { "" } else { " open" };
        let disabled = if self.live_branch(self.branch).is_ok() {
            ""
        } else {
            " disabled"
        };
        let _ = write!(
            out,
            r#"<details class="ad-ldap"{open}><summary>Filtre LDAP avancé</summary>
            <div class="stack"><small>Lecture dans l’unité et le type choisis ci-dessus. Seul le filtre LDAP est appliqué.</small>
            <label class="field"><span>Exemples</span><select class="ad-ldap-examples"><option value="">Choisir un exemple</option>"#
        );
        let preview = self.ldap_comparison.as_ref().map(|text|format!(r#"<div class="ws-alert ad-ldap-preview"><strong>Aperçu validé · aucune lecture lancée</strong><pre>{}</pre></div>"#,e(text))).unwrap_or_default();
        for (label, expr) in EXAMPLES {
            let _ = write!(out, r#"<option value="{}">{}</option>"#, e(expr), e(label));
        }
        let _ = write!(
            out,
            r#"</select></label>
            <label class="field"><span>Expression LDAP</span>
            <textarea name="ldap" class="mono" rows="3" maxlength="1024" spellcheck="false" autocomplete="off" placeholder="(name=PC-*)">{}</textarea></label>
            <div class="actions"><button type="submit" class="outline" data-op="ldapPreview"{disabled}>Comparer avant lecture</button><button type="submit" class="soft" data-op="ldapSearch"{disabled}>Rechercher avec LDAP</button></div>
            {preview}<details><summary>Attributs et syntaxe</summary>
            <p class="mono">{}</p>
            <p>Égalité <code>(name=Exemple)</code> · Présence <code>(department=*)</code> · Texte <code>(cn=*atelier*)</code>. Combinez avec <code>&amp;</code> (et), <code>|</code> (ou) et <code>!</code> (sauf).</p>
            <p>Étoile littérale <code>\2a</code> · Parenthèses <code>\28</code> et <code>\29</code> · Barre inverse <code>\5c</code>. Préférez un préfixe pour limiter le coût.</p>
            <small>1 024 octets · 6 niveaux · 16 conditions · 128 caractères par valeur. Recherches partielles à partir de 2 caractères. Au plus 3 jokers par condition, 12 au total et 4 recherches à joker initial.</small></details>
            </div></details>"#,
            e(prior),
            e(&LDAP_ATTRIBUTES.join(" · "))
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn no_read(_: &Value) -> Data {
        panic!("Appel d’annuaire inattendu")
    }

    #[test]
    fn ldap_examples_validate_without_reading_or_executing() {
        let mut state = State::default();
        let reply = state
            .run(&json!({"op":"open"}), &[], &[], &mut no_read)
            .unwrap();
        let html = field(&reply, "html");
        assert!(html.contains("class=\"ad-ldap-examples\""));
        assert!(html.contains("data-op=\"ldapSearch\""));
        for (_, expr) in EXAMPLES {
            assert_eq!(validate_ldap_filter(expr).unwrap(), *expr);
            assert!(html.contains(&format!("value=\"{}\"", e(expr))));
        }
        let mut input = json!({"op":"ldapSearch","kind":"all","ldap":"(name=Test)"});
        for key in ["target", "base", "dn", "filter", "server", "id", "key"] {
            input[key] = json!("autre");
            assert!(state.run(&input, &[], &[], &mut no_read).is_err());
            input.as_object_mut().unwrap().remove(key);
        }
        input["ldap"] = json!("(member=*)");
        assert!(state.run(&input, &[], &[], &mut no_read).is_err());
        assert!(state.current().is_none());
    }

    #[test]
    fn ldap_reuses_branch_projection_refresh_history_and_saved_search() {
        let mut state = State::default();
        state
            .run(&json!({"op":"open"}), &[], &[], &mut no_read)
            .unwrap();
        let base = format!("OU=Exemple,{}", crate::enterprise::active().scope);
        state.branches.push(Branch {
            dn: base.clone(),
            name: "Exemple".into(),
            live: true,
            guid: "01010101-0101-0101-0101-010101010101".into(),
            ..Default::default()
        });
        state.branch = 1;
        let input = json!({"op":"ldapSearch","kind":"computer","recursive":"1",
            "query":"ignoré","match":"prefix","ldap":" (& (NAME=PC-*) (department=Essai & Démo)) "});
        let expected = json!({"action":"DirectoryBrowse","op":"list","base":base,
            "kind":"computer","recursive":true,"ldap":"(&(name=PC-*)(department=Essai & Démo))"});
        let mut mock = |request: &Value| {
            assert_eq!(request, &expected);
            Ok(json!({"op":"list","base":base,"rows":[]}))
        };
        let mut preview = input.clone();
        preview["op"] = json!("ldapPreview");
        let draft = state.run(&preview, &[], &[], &mut no_read).unwrap();
        let panel = field(&draft, "html");
        assert!(
            panel.contains("Aperçu validé")
                && panel.contains("Sous-unités incluses")
                && panel.contains("Essai &amp; Démo")
        );
        assert!(state.current().is_none());
        let reply = state.run(&input, &[], &[], &mut mock).unwrap();
        let html = field(&reply, "html");
        assert!(html.contains("class=\"ad-ldap\" open"));
        assert!(html.contains("Essai &amp; Démo"));
        state
            .run(&json!({"op":"refresh"}), &[], &[], &mut mock)
            .unwrap();
        state
            .run(
                &json!({"op":"historyItem","key":"0"}),
                &[],
                &[],
                &mut no_read,
            )
            .unwrap();
        assert_eq!(state.directory_form, expected);
        state
            .run(&json!({"op":"saveSearch"}), &[], &[], &mut |request| {
                assert_eq!(request["action"], "DirectoryRecords");
                assert_eq!(request["item"]["request"], expected);
                Ok(json!([]))
            })
            .unwrap();
        state.branches[1].live = false;
        assert!(state.run(&input, &[], &[], &mut no_read).is_err());
    }
}
