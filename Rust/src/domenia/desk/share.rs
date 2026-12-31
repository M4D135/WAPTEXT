//! Transfert manuel. Aucun résultat, chemin de profil ou contexte de connexion.
use super::*;

const FORMAT: &str = "waptext-ad-filter-share";
const MAX_SIZE: usize = 4096;
const MAX_VERSION: u64 = 9999;

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    version: u8,
    name: String,
    v: u64,
    ldap: String,
}

impl Document {
    fn validate(mut self) -> Result<Self, String> {
        if self.format != FORMAT || self.version != 1 || !(1..=MAX_VERSION).contains(&self.v) {
            return Err("Format ou version de filtre incompatible.".into());
        }
        if self.name.trim().is_empty()
            || self.name != self.name.trim()
            || self.name.chars().count() > 64
            || self
                .name
                .chars()
                .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
        {
            return Err("Choisissez un titre de 1 à 64 caractères sans chemin.".into());
        }
        self.ldap = crate::directory::validate_ldap_filter(&self.ldap)?;
        if self.ldap.contains('/') || self.ldap.to_ascii_lowercase().contains("dc=") {
            return Err("Retirez les chemins du filtre avant de le partager.".into());
        }
        Ok(self)
    }
}

pub(super) fn export(template: &Value) -> Result<String, String> {
    let doc = Document {
        format: FORMAT.into(),
        version: 1,
        name: field(template, "name").into(),
        v: template["v"].as_u64().ok_or(STALE)?,
        ldap: field(template, "ldap").into(),
    }
    .validate()?;
    let text = serde_json::to_string(&doc).map_err(|_| INVALID)?;
    if text.len() > MAX_SIZE {
        return Err("Document de partage trop volumineux.".into());
    }
    Ok(text)
}

pub(super) fn prepare(doc: &Value, raw: &str) -> Data {
    if raw.len() > MAX_SIZE {
        return Err("Document de partage trop volumineux.".into());
    }
    let incoming = serde_json::from_str::<Document>(raw)
        .map_err(|_| "Document de partage invalide. Vérifiez le format et les champs.")?
        .validate()?;
    let versions = list(doc, "templates");
    let mut same = versions.iter().filter(|v| v["name"] == incoming.name);
    let active = same.clone().next();
    if active.is_some_and(|v| v["ldap"] == incoming.ldap)
        || same.any(|v| v["v"] == incoming.v && v["ldap"] == incoming.ldap)
    {
        return Err("Ce filtre est déjà présent. Ouvrez ses versions pour le restaurer.".into());
    }
    let current = active.and_then(|v| v["v"].as_u64()).unwrap_or_default();
    let effective = incoming.v.max(current.saturating_add(1));
    if effective > MAX_VERSION {
        return Err("La limite de versions est atteinte. Choisissez un autre titre.".into());
    }
    let mut preview = format!(
        "{} · v{}\nAvant · {}\nAprès · {}\nAucune recherche lancée.",
        incoming.name,
        effective,
        active.map(|v| field(v, "ldap")).unwrap_or("–"),
        incoming.ldap
    );
    if effective != incoming.v {
        let _ = write!(
            preview,
            "\nConflit de version. La v{} reçue deviendra la v{} locale.",
            incoming.v, effective
        );
    }
    if versions.len() >= 40 {
        preview.push_str("\nLa plus ancienne des 40 versions locales sera retirée.");
    }
    Ok(
        json!({"item":{"name":incoming.name,"v":effective,"ldap":incoming.ldap,"at":now()},"preview":preview}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Value {
        json!({"name":"Postes","ldap":"(objectCategory=computer)","v":2,"at":1,"results":["exclu"]})
    }
    #[test]
    fn versioned_document_contains_only_the_template_and_reports_conflicts() {
        let text = export(&sample()).unwrap();
        assert!(!text.contains("exclu"));
        let empty = prepare(&json!({}), &text).unwrap();
        assert_eq!(empty["item"]["v"], 2);
        let doc = json!({"templates":[{"name":"Postes","v":4,"ldap":"(name=*)"}]});
        let conflict = prepare(&doc, &text).unwrap();
        assert_eq!(conflict["item"]["v"], 5);
        assert!(field(&conflict, "preview").contains("Conflit de version"));
        assert!(prepare(&json!({"templates":[sample()]}), &text).is_err());
    }
    #[test]
    fn closed_schema_rejects_repeated_keys_and_unapproved_filters() {
        let raw = export(&sample()).unwrap();
        for other in [
            raw.replacen('{', r#"{"v":99,"#, 1),
            raw.replacen('{', r#"{"base":"OU=Test","#, 1),
            raw.replace("objectCategory", "unlisted"),
            raw.replace("computer", "https://example.invalid"),
            raw.replace("Postes", "../Test"),
            "x".repeat(4097),
        ] {
            assert!(prepare(&json!({}), &other).is_err());
        }
        for op in ["deskShareExport", "deskShareImport", "deskShareImportApply"] {
            for key in ["adShare", "adLibrary", "adDesk", "ldapSearch"] {
                assert!(blocked(op, |k| k == key));
            }
        }
    }
    #[test]
    fn preview_is_bound_to_the_local_revision_and_never_opens_ldap() {
        let mut state = State::default();
        let mut directory = crate::directory::Directory::default();
        let mut execute = |s: &mut State, req: Value| {
            s.run(&req, &[], &[], &mut |q| {
                assert_eq!(q["action"], "DirectoryDesk");
                directory.desk(q)
            })
        };
        let input = json!({"op":"deskShareImport","share":export(&sample()).unwrap()});
        let apply = json!({"op":"deskShareImportApply"});
        execute(&mut state, json!({"op":"deskLibrary"})).unwrap();
        execute(&mut state, input.clone()).unwrap();
        assert!(list(&state.desk.doc, "templates").is_empty());
        execute(&mut state, json!({"op":"deskCancel"})).unwrap();
        assert!(execute(&mut state, apply.clone()).is_err());
        execute(&mut state, input.clone()).unwrap();
        let mut other = State::default();
        execute(&mut other, json!({"op":"deskLibrary"})).unwrap();
        execute(&mut other, input).unwrap();
        execute(&mut state, apply.clone()).unwrap();
        assert!(execute(&mut other, apply.clone()).is_err());
        assert!(execute(&mut state, apply).is_err());
        let reply = execute(&mut state, json!({"op":"deskShareExport","key":"0"})).unwrap();
        assert!(field(&reply, "html").contains("waptext-ad-filter-share"));
    }
}
