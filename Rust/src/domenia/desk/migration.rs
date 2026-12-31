//! Les lots importés restent isolés des copies et des cibles utilisées par l’annuaire.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const FORMAT: &str = "waptext-index";
const VERSION: u64 = 1;
const MAX_INPUT_CHARS: usize = 262_144;
const MAX_ROWS: usize = 2000;
const MAX_BATCHES: usize = 5;
const MAX_PROFILE_CHARS: usize = 64;
const MAX_SCOPE_CHARS: usize = 512;
const MAX_DN_CHARS: usize = 512;
const MAX_NAME_CHARS: usize = 256;
const MAX_ACCOUNT_CHARS: usize = 256;
const MAX_DNS_CHARS: usize = 256;
const MAX_EXAMPLES: usize = 10;

fn enabled(doc: &Value) -> bool {
    doc["migrationEnabled"] == true
}

fn sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower == "pwd"
        || lower == "samaccountname"
        || lower == "objectguid"
        || lower.contains("password")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("credential")
        || lower.contains("hash")
}

fn contains_sensitive_fields(v: &Value) -> bool {
    match v {
        Value::Object(fields) => fields
            .iter()
            .any(|(key, value)| sensitive_key(key) || contains_sensitive_fields(value)),
        Value::Array(values) => values.iter().any(contains_sensitive_fields),
        _ => false,
    }
}

fn text_field<'a>(value: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    let s = value[key].as_str().unwrap_or_default();
    if s.trim().is_empty()
        || s != s.trim()
        || s.chars().count() > max
        || s.chars().any(char::is_control)
    {
        return Err(format!(
            "Champ « {key} » manquant ou invalide. Maximum {max} caractères."
        ));
    }
    Ok(s)
}

fn validate_scope(scope: &str) -> Result<(), String> {
    if scope.is_empty()
        || scope.chars().count() > MAX_SCOPE_CHARS
        || scope.chars().any(char::is_control)
    {
        return Err(format!(
            "Portée AD manquante ou invalide. Maximum {MAX_SCOPE_CHARS} caractères."
        ));
    }
    let mut cursor = scope;
    let mut in_domain = false;
    loop {
        let (part, next) = crate::directory::split_dn(cursor).unwrap_or((cursor, ""));
        if part.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("DC=")) {
            let name = &part[3..];
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '-') {
                return Err("Composant de domaine invalide.".into());
            }
            in_domain = true;
        } else if in_domain
            || !part.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
            || !crate::directory::rdn_valid(part, false)
        {
            return Err("La portée accepte des unités OU suivies d’un domaine DC.".into());
        }
        if next.is_empty() {
            break;
        }
        cursor = next;
    }
    if !in_domain {
        return Err("La portée doit indiquer un domaine DC.".into());
    }
    Ok(())
}

fn in_declared_scope(mut dn: &str, scope: &str) -> bool {
    let mut object = true;
    while let Some((part, parent)) = crate::directory::split_dn(dn) {
        if !crate::directory::rdn_valid(part, object) {
            return false;
        }
        if parent.eq_ignore_ascii_case(scope) {
            return true;
        }
        dn = parent;
        object = false;
    }
    false
}

fn project_row(row: &Value, scope: &str) -> Result<(Value, usize), String> {
    let fields = row
        .as_object()
        .ok_or("Chaque ligne doit être un objet structuré.")?;
    let id = text_field(row, "id", 36)?;
    if !crate::directory::group_lifecycle::guid(id) {
        return Err("GUID invalide ou manquant dans une ligne importée.".into());
    }
    if !matches!(text_field(row, "kind", 8)?, "user" | "computer" | "group") {
        return Err("Type invalide. Utilisez user, computer ou group.".into());
    }
    if !in_declared_scope(text_field(row, "dn", MAX_DN_CHARS)?, scope) {
        return Err("Chemin invalide ou hors de la portée déclarée.".into());
    }
    let _ = text_field(row, "name", MAX_NAME_CHARS)?;
    if row.get("account").is_some_and(|v| v != "") {
        let _ = text_field(row, "account", MAX_ACCOUNT_CHARS)?;
    }
    if row.get("dns").is_some_and(|v| v != "") {
        let _ = text_field(row, "dns", MAX_DNS_CHARS)?;
    }
    for key in ["enabled", "locked", "pwdExpired", "mustChange"] {
        if let Some(value) = row.get(key) {
            if !value.is_boolean() {
                return Err(format!(
                    "Champ « {key} » non booléen dans une ligne importée."
                ));
            }
        }
    }
    for key in [
        "changed",
        "lastLogon",
        "accountUntil",
        "pwdExpiry",
        "accountExpiry",
    ] {
        if let Some(value) = row.get(key) {
            if !value.is_u64()
                && !value
                    .as_str()
                    .is_some_and(|s| s.len() <= 64 && !s.chars().any(char::is_control))
            {
                return Err(format!(
                    "Date ou état « {key} » invalide dans une ligne importée."
                ));
            }
        }
    }
    let projected = project(row);
    let dropped = fields.len() - projected.as_object().ok_or(INVALID)?.len();
    Ok((projected, dropped))
}

struct Parsed {
    profile: String,
    scope: String,
    rows: Vec<Value>,
    dropped: usize,
}

fn parse_import(text: &str) -> Result<Parsed, String> {
    if text.trim().is_empty() || text.chars().count() > MAX_INPUT_CHARS {
        return Err(format!(
            "Document manquant ou trop volumineux. Maximum {MAX_INPUT_CHARS} caractères."
        ));
    }
    let root: Value = serde_json::from_str(text)
        .map_err(|_| "JSON invalide. Collez un document structuré complet.".to_string())?;
    if !root.is_object() {
        return Err("Le document racine doit être un objet JSON.".into());
    }
    if contains_sensitive_fields(&root) {
        return Err("Le document contient des champs sensibles ou non convertis. Retirez les secrets et convertissez objectGUID et samAccountName avant l’import.".into());
    }
    if field(&root, "format") != FORMAT {
        return Err(format!("Format attendu : {FORMAT}."));
    }
    if root["version"].as_u64() != Some(VERSION) {
        return Err(format!(
            "Version non compatible. La version attendue est {VERSION}."
        ));
    }
    let profile = text_field(&root, "profile", MAX_PROFILE_CHARS)?.to_owned();
    let scope = match root.get("scope") {
        Some(Value::String(value)) => value.clone(),
        Some(value) if value.is_object() => text_field(value, "base", MAX_SCOPE_CHARS)?.to_owned(),
        _ => return Err("Portée AD manquante. Déclarez scope.base.".into()),
    };
    validate_scope(&scope)?;
    let rows = root["rows"]
        .as_array()
        .ok_or("Le champ rows doit être un tableau.")?;
    if rows.is_empty() || rows.len() > MAX_ROWS {
        return Err(format!(
            "Nombre de lignes invalide. Choisissez entre 1 et {MAX_ROWS} lignes."
        ));
    }
    let mut seen = BTreeSet::new();
    let mut projected = Vec::with_capacity(rows.len());
    let mut dropped = 0usize;
    for (n, row) in rows.iter().enumerate() {
        let (value, count) =
            project_row(row, &scope).map_err(|why| format!("Ligne {} · {why}", n + 1))?;
        dropped += count;
        if !seen.insert(field(&value, "id").to_ascii_lowercase()) {
            return Err("GUID dupliqué dans le document importé.".into());
        }
        projected.push(value);
    }
    Ok(Parsed {
        profile,
        scope,
        rows: projected,
        dropped,
    })
}

#[derive(Default)]
struct Conflicts {
    new_guids: usize,
    existing_guids: usize,
    kind_mismatch: usize,
    dn_changed: usize,
    name_conflicts: usize,
    account_conflicts: usize,
    existing_examples: Vec<String>,
}

fn conflicts(doc: &Value, parsed: &Parsed) -> Conflicts {
    let mut by_id = BTreeMap::new();
    for snapshot in list(doc, "snapshots") {
        for row in list(snapshot, "rows") {
            let id = field(row, "id");
            if !id.is_empty() {
                by_id.entry(id.to_ascii_lowercase()).or_insert(row);
            }
        }
    }
    let mut aliases = BTreeMap::new();
    for row in by_id.values().copied().chain(parsed.rows.iter()) {
        for key in ["name", "account"] {
            let value = field(row, key).to_lowercase();
            if !value.is_empty() {
                aliases
                    .entry((key, value))
                    .or_insert_with(BTreeSet::new)
                    .insert(field(row, "id").to_ascii_lowercase());
            }
        }
    }
    let mut result = Conflicts::default();
    for row in &parsed.rows {
        let id = field(row, "id").to_ascii_lowercase();
        if let Some(previous) = by_id.get(&id) {
            result.existing_guids += 1;
            if result.existing_examples.len() < MAX_EXAMPLES {
                result.existing_examples.push(id);
            }
            if field(previous, "kind") != field(row, "kind") {
                result.kind_mismatch += 1;
            }
            if !field(previous, "dn").eq_ignore_ascii_case(field(row, "dn")) {
                result.dn_changed += 1;
            }
        } else {
            result.new_guids += 1;
        }
        let ambiguous = |key| {
            aliases
                .get(&(key, field(row, key).to_lowercase()))
                .is_some_and(|ids| ids.len() > 1)
        };
        result.name_conflicts += usize::from(ambiguous("name"));
        result.account_conflicts += usize::from(ambiguous("account"));
    }
    result
}

fn next_version(doc: &Value, profile: &str) -> u64 {
    list(doc, "migrations")
        .iter()
        .filter(|batch| field(batch, "profile").eq_ignore_ascii_case(profile))
        .filter_map(|batch| batch["v"].as_u64())
        .max()
        .unwrap_or_default()
        .saturating_add(1)
}

fn validate_profile_scope(doc: &Value, profile: &str, scope: &str) -> Result<(), String> {
    for batch in list(doc, "migrations") {
        if field(batch, "profile").eq_ignore_ascii_case(profile)
            && !field(batch, "scope").eq_ignore_ascii_case(scope)
        {
            return Err(
                "Ce profil est déjà utilisé avec une autre portée AD. Choisissez un profil distinct pour cette portée.".into(),
            );
        }
    }
    Ok(())
}

fn build_batch(doc: &Value, parsed: &Parsed, conflicts: &Conflicts) -> Value {
    json!({
        "format": FORMAT,
        "version": VERSION,
        "profile": parsed.profile,
        "scope": parsed.scope,
        "v": next_version(doc, &parsed.profile),
        "at": now(),
        "status": "inactif",
        "rows": parsed.rows,
        "counts": {
            "total": parsed.rows.len(),
            "new": conflicts.new_guids,
            "existing": conflicts.existing_guids,
            "kindMismatch": conflicts.kind_mismatch,
            "dnChanged": conflicts.dn_changed,
            "nameConflicts": conflicts.name_conflicts,
            "accountConflicts": conflicts.account_conflicts,
            "dropped": parsed.dropped
        }
    })
}

fn preview_text(parsed: &Parsed, conflicts: &Conflicts) -> String {
    let mut text = format!(
        "Profil « {} » · {} · Lignes · {}\nNouveaux GUID · {} · Déjà connus · {} · Champs ignorés · {}\nChangements de type · {} · Chemins modifiés · {}\nNoms ambigus · {} · Comptes ambigus · {}",
        parsed.profile, parsed.scope, parsed.rows.len(), conflicts.new_guids, conflicts.existing_guids,
        parsed.dropped, conflicts.kind_mismatch, conflicts.dn_changed, conflicts.name_conflicts, conflicts.account_conflicts);
    if !conflicts.existing_examples.is_empty() {
        let _ = write!(
            text,
            "\nGUID déjà connus · {}",
            conflicts.existing_examples.join(", ")
        );
    }
    text.push_str("\nAucune identité importée n’est rendue active. Les copies et les campagnes ne seront pas modifiées.");
    text
}

pub(super) fn preview(doc: &Value, input: &Value) -> Result<Value, String> {
    if !enabled(doc) {
        return Err("Activez l’import avant de préparer un lot.".into());
    }
    let text = limited(input, "payload", MAX_INPUT_CHARS)?;
    let parsed = parse_import(&text)?;
    validate_profile_scope(doc, &parsed.profile, &parsed.scope)?;
    let found = conflicts(doc, &parsed);
    let batch = build_batch(doc, &parsed, &found);
    let mut preview = preview_text(&parsed, &found);
    if let Some(last) = list(doc, "migrations").get(MAX_BATCHES - 1) {
        let _ = write!(
            preview,
            "\nLimite de {MAX_BATCHES} lots atteinte. Le dernier lot « {} » du {} sera retiré.",
            field(last, "profile"),
            formats::at_plain(&last["at"])
        );
    }
    Ok(json!({"batch": batch, "preview": preview}))
}

pub(super) fn toggle(doc: &mut Value) -> String {
    if enabled(doc) {
        doc["migrationEnabled"] = json!(false);
        "Assistant de migration désactivé. Les lots déjà importés restent inactifs et consultables."
            .into()
    } else {
        doc["migrationEnabled"] = json!(true);
        "Assistant de migration activé. La prévisualisation reste hors ligne.".into()
    }
}

pub(super) fn apply(doc: &mut Value, prior: Pending, op: &str) -> Result<String, String> {
    let mut item = consume(prior, op)?;
    if !enabled(doc) {
        return Err("Assistant désactivé. L’import confirmé a été refusé.".into());
    }
    let batch = item["batch"].take();
    if field(&batch, "status") != "inactif" || list(&batch, "rows").is_empty() {
        return Err(STALE.into());
    }
    validate_profile_scope(doc, field(&batch, "profile"), field(&batch, "scope"))?;
    prepend(doc, "migrations", batch, MAX_BATCHES)?;
    Ok(
        "Lot importé en zone inactive. Aucune identité n’est cible d’une collecte et aucune lecture AD n’a été lancée. Rétablir un lot précédent reste possible.".into(),
    )
}

pub(super) fn restore_preview(doc: &Value, input: &Value) -> Result<Value, String> {
    let n = key(input)?;
    let item = list(doc, "migrations")
        .get(n)
        .filter(|_| n > 0)
        .ok_or(STALE)?;
    Ok(json!({
        "n": n,
        "preview": format!(
            "Rétablir le lot du {} (profil « {} », portée « {} », {} lignes, v{}) en tête ? Le lot actuel reste conservé en deuxième position. Aucune identité n’est activée.",
            formats::at_plain(&item["at"]),
            field(item, "profile"),
            field(item, "scope"),
            list(item, "rows").len(),
            item["v"].as_u64().unwrap_or_default()
        )
    }))
}

pub(super) fn apply_restore(doc: &mut Value, prior: Pending, op: &str) -> Result<String, String> {
    let item = consume(prior, op)?;
    let n = item["n"].as_u64().ok_or(STALE)? as usize;
    let batches = doc["migrations"]
        .as_array_mut()
        .filter(|values| n > 0 && n < values.len())
        .ok_or(STALE)?;
    let selected = batches.remove(n);
    batches.insert(0, selected);
    Ok(
        "Lot rétabli en tête. L’état précédent reste conservé en deuxième position et peut être rétabli à son tour.".into(),
    )
}

pub(super) fn render(s: &mut String, d: &Value) {
    s.push_str(r#"<h3>Migration hors ligne</h3><p>Comparer un index avec vos copies locales puis conserver le lot séparément. Les données importées ne peuvent servir ni de cibles ni de fiches actives.</p>"#);
    if enabled(d) {
        let _ = write!(
            s,
            r#"<form class="stack"><label class="field">Document waptext-index v1 à coller<textarea name="payload" rows="6" maxlength="{MAX_INPUT_CHARS}" required></textarea></label><div class="actions"><button class="soft" data-op="deskMigrationPreview">Vérifier et comparer</button></div></form><div class="actions"><button class="outline" data-op="deskMigrationToggle">Désactiver l’import</button></div>"#
        );
    } else {
        s.push_str(r#"<div class="actions"><button class="soft" data-op="deskMigrationToggle">Activer l’import</button></div>"#);
    }
    s.push_str(r#"<details><summary>Format attendu et exemple fictif</summary><p>Indiquez un profil, une portée AD et les lignes d’utilisateurs, d’ordinateurs ou de groupes. Chaque ligne doit indiquer son GUID, son type, son chemin et son nom. Convertissez objectGUID en id et samAccountName en account. N’incluez aucun secret. Limite de 262 144 caractères et 2 000 lignes par import.</p><pre>"#);
    s.push_str(
        r#"{
  "format":"waptext-index", "version":1, "profile":"Recette",
  "scope":{"base":"DC=example,DC=test"},
  "rows":[{"id":"22222222-2222-4222-8222-222222222222",
    "kind":"computer", "dn":"CN=PC1,DC=example,DC=test",
    "name":"PC1", "account":"PC1$", "enabled":true}]
}"#,
    );
    s.push_str("</pre></details>");
    let batches = list(d, "migrations");
    let _ = write!(
        s,
        "<h4>Lots inactifs · {} / {MAX_BATCHES}</h4>",
        batches.len()
    );
    for (i, batch) in batches.iter().enumerate() {
        let rows = list(batch, "rows");
        let _ = write!(
            s,
            r#"<div class="inset stack"><div class="between"><strong>{} · v{} · {} lignes</strong><small>{}</small></div><code>{}</code>"#,
            e(field(batch, "profile")),
            batch["v"].as_u64().unwrap_or_default(),
            rows.len(),
            formats::at(&batch["at"]),
            e(field(batch, "scope"))
        );
        let n = |k: &str| batch["counts"][k].as_u64().unwrap_or_default();
        let _ = write!(s, "<p>Lors de l’import, {} GUID connus, {} changements de type, {} chemins modifiés, {} noms et {} comptes ambigus.</p>",
            n("existing"), n("kindMismatch"), n("dnChanged"), n("nameConflicts"), n("accountConflicts"));
        let _ = write!(
            s,
            r#"<details><summary>Aperçu de {} lignes</summary><div class="ws-scroll"><table><thead><tr><th>Nom</th><th>Compte</th><th>Chemin</th></tr></thead><tbody>"#,
            rows.len().min(MAX_EXAMPLES)
        );
        for row in rows.iter().take(MAX_EXAMPLES) {
            let _ = write!(
                s,
                "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                e(field(row, "name")),
                e(field(row, "account")),
                e(field(row, "dn"))
            );
        }
        s.push_str("</tbody></table></div></details>");
        if i > 0 {
            let _ = write!(
                s,
                r#"<div class="actions"><button class="outline" data-op="deskMigrationRestore" data-key="{i}">Rétablir en tête</button></div>"#
            );
        }
        s.push_str("</div>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with_snapshot() -> Value {
        json!({
            "migrationEnabled": true,
            "snapshots": [{
                "rows": [{
                    "id": "11111111-1111-4111-8111-111111111111",
                    "kind": "user",
                    "dn": "CN=Alice,DC=example,DC=test",
                    "name": "Alice",
                    "account": "alice",
                    "dns": "",
                    "enabled": true,
                    "locked": false
                }]
            }]
        })
    }

    fn payload() -> &'static str {
        r#"{"format":"waptext-index","version":1,"profile":"Recette","scope":{"base":"DC=example,DC=test"},"rows":[{"id":"22222222-2222-4222-8222-222222222222","kind":"computer","dn":"CN=PC1,DC=example,DC=test","name":"PC1","account":"PC1","dns":"pc1.example.test","enabled":true,"locked":false,"extra":"x"}]}"#
    }

    #[test]
    fn parse_accepts_versioned_fictional_index_and_projects_strictly() {
        let parsed = parse_import(payload()).unwrap();
        assert_eq!(parsed.profile, "Recette");
        assert_eq!(parsed.scope, "DC=example,DC=test");
        assert_eq!(parsed.rows.len(), 1);
        assert!(parsed.rows[0]["extra"].is_null());
        assert_eq!(parsed.dropped, 1);
    }

    #[test]
    fn import_checks_each_dn_and_ignores_escaped_separators() {
        assert!(in_declared_scope(
            r"CN=A\,B,OU=Test,DC=example,DC=test",
            "DC=example,DC=test"
        ));
        assert!(!in_declared_scope(
            r"CN=PC\,DC=example,DC=test",
            "DC=example,DC=test"
        ));
        assert!(parse_import(&payload().replace("PC1,DC=example", "PC1,DC=outside")).is_err());
        assert!(
            parse_import(&payload().replace("DC=example,DC=test", "DC=example,OU=Sub")).is_err()
        );
        assert!(
            parse_import(&payload().replace("\"extra\":\"x\"", "\"extra\":{\"token\":true}"))
                .is_err()
        );
    }
    #[test]
    fn migration_desk_requires_an_explicit_preview_and_local_confirmation() {
        let mut s = State::default();
        let mut d = crate::directory::Directory::default();
        let mut run = |input: Value| {
            s.run(&input, &[], &[], &mut |q| {
                assert_eq!(q["action"], "DirectoryDesk");
                d.desk(q)
            })
        };
        let page = run(json!({"op":"deskMigration"})).unwrap();
        let example = field(&page, "html")
            .split_once("<pre>")
            .unwrap()
            .1
            .split_once("</pre>")
            .unwrap()
            .0;
        assert!(parse_import(example).is_ok());
        let preview = json!({"op":"deskMigrationPreview","payload":payload()});
        assert!(run(preview.clone()).is_err());
        run(json!({"op":"deskMigrationToggle"})).unwrap();
        run(preview.clone()).unwrap();
        run(json!({"op":"deskCancel"})).unwrap();
        assert!(run(json!({"op":"deskMigrationApply"})).is_err());
        run(preview).unwrap();
        run(json!({"op":"deskMigrationApply"})).unwrap();
        assert_eq!(list(&s.desk.doc, "migrations").len(), 1);
        assert!(s.desk.doc["snapshots"].is_null());
        assert!(s.desk.doc["campaign"].is_null());
    }

    #[test]
    fn accepts_the_projected_local_date_and_account_states() {
        let mut v: Value = serde_json::from_str(payload()).unwrap();
        let row = &mut v["rows"][0];
        row["changed"] = json!("2026-01-01T10:00:00Z");
        row["accountUntil"] = json!("");
        row["dns"] = json!("");
        row["pwdExpiry"] = json!("unknown");
        row["accountExpiry"] = json!("never");
        assert_eq!(
            parse_import(&v.to_string()).unwrap().rows[0],
            project(&v["rows"][0])
        );
    }

    #[test]
    fn parse_rejects_wrong_version_and_invalid_guid() {
        assert!(parse_import(&payload().replace("\"version\":1", "\"version\":2")).is_err());
        assert!(parse_import(
            &payload().replace("22222222-2222-4222-8222-222222222222", "non-guid")
        )
        .is_err());
    }

    #[test]
    fn parse_rejects_sensitive_fields_requiring_conversion() {
        assert!(
            parse_import(&payload().replace("\"extra\":\"x\"", "\"password\":\"secret\"")).is_err()
        );
        assert!(
            parse_import(&payload().replace("\"extra\":\"x\"", "\"samAccountName\":\"PC1\""))
                .is_err()
        );
    }

    #[test]
    fn parse_rejects_duplicate_guid_and_volume_over_limit() {
        let duplicate = r#"{"format":"waptext-index","version":1,"profile":"Recette","scope":{"base":"DC=example,DC=test"},"rows":[{"id":"22222222-2222-4222-8222-222222222222","kind":"computer","dn":"CN=PC1,DC=example,DC=test","name":"PC1"},{"id":"22222222-2222-4222-8222-222222222222","kind":"computer","dn":"CN=PC2,DC=example,DC=test","name":"PC2"}]}"#;
        assert!(parse_import(duplicate).is_err());
        let mut text = String::from(
            r#"{"format":"waptext-index","version":1,"profile":"Recette","scope":{"base":"DC=example,DC=test"},"rows":["#,
        );
        for i in 0..=MAX_ROWS {
            let separator = if i == MAX_ROWS { "" } else { "," };
            text.push_str(&format!(
                r#"{{"id":"{i:08}-0000-4000-8000-000000000000","kind":"computer","dn":"CN=PC{i},DC=example,DC=test","name":"PC{i}"}}{separator}"#
            ));
        }
        text.push_str("]}");
        assert!(parse_import(&text).is_err());
    }

    #[test]
    fn conflicts_count_existing_guid_kind_and_dn_changes() {
        let text = r#"{"format":"waptext-index","version":1,"profile":"Recette","scope":{"base":"DC=example,DC=test"},"rows":[{"id":"11111111-1111-4111-8111-111111111111","kind":"computer","dn":"CN=Autre,DC=example,DC=test","name":"Autre","account":"autre"}]}"#;
        let parsed = parse_import(text).unwrap();
        let found = conflicts(&doc_with_snapshot(), &parsed);
        assert_eq!(found.existing_guids, 1);
        assert_eq!(found.new_guids, 0);
        assert_eq!(found.kind_mismatch, 1);
        assert_eq!(found.dn_changed, 1);
    }

    #[test]
    fn preview_never_activates_imported_identities() {
        let preview = preview(&doc_with_snapshot(), &json!({"payload": payload()})).unwrap();
        assert_eq!(preview["batch"]["status"], "inactif");
        assert!(field(&preview, "preview").contains("n’est rendue active"));
        assert!(field(&preview, "preview").contains("Nouveaux GUID · 1"));
    }

    #[test]
    fn toggle_and_apply_store_only_inactive_batch() {
        let mut doc = doc_with_snapshot();
        doc["migrationEnabled"] = json!(false);
        assert!(toggle(&mut doc).contains("activé"));
        let preview = preview(&doc, &json!({"payload": payload()})).unwrap();
        let message = apply(
            &mut doc,
            Some(("deskMigrationApply", preview)),
            "deskMigrationApply",
        )
        .unwrap();
        assert!(message.contains("zone inactive"));
        assert_eq!(list(&doc, "migrations").len(), 1);
        assert_eq!(list(&doc, "migrations")[0]["status"], "inactif");
        assert_eq!(list(&doc, "snapshots").len(), 1);
        assert!(doc["campaign"].is_null());
    }

    #[test]
    fn profile_scope_mismatch_requires_distinct_profile() {
        let mut doc = doc_with_snapshot();
        doc["migrations"] = json!([{
            "profile": "Recette",
            "scope": "DC=autre,DC=test",
            "v": 1,
            "rows": []
        }]);
        let error = preview(&doc, &json!({"payload": payload()})).unwrap_err();
        assert!(error.contains("profil distinct"));
    }

    #[test]
    fn restore_moves_batch_to_head_without_deleting_previous() {
        let mut doc = json!({
            "migrations": [
                {"at": 2000, "profile": "Nouveau", "scope": "DC=example,DC=test", "v": 2, "rows": []},
                {"at": 1000, "profile": "Ancien", "scope": "DC=example,DC=test", "v": 1, "rows": []}
            ]
        });
        let preview = restore_preview(&doc, &json!({"key": "1"})).unwrap();
        apply_restore(
            &mut doc,
            Some(("deskMigrationRestoreApply", preview)),
            "deskMigrationRestoreApply",
        )
        .unwrap();
        assert_eq!(list(&doc, "migrations").len(), 2);
        assert_eq!(list(&doc, "migrations")[0]["at"], 1000);
        assert_eq!(list(&doc, "migrations")[1]["at"], 2000);
    }
}
