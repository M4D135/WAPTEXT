//! Résultat lié à la seule fiche du groupe, indépendant de la sélection
//! et de la liste des membres directs utilisée pour préparer un changement.
use super::*;
use crate::directory::group_lifecycle::guid;

const STORE: &str = "primaryMembers";

fn checked(mut reply: Value, row: &Value) -> Data {
    if reply["op"] != "nestedGroups"
        || reply["key"] != "primary"
        || reply["id"] != row["id"]
        || !field(&reply, "dn").eq_ignore_ascii_case(field(row, "dn"))
        || !reply["limited"].is_boolean()
    {
        return Err(INVALID.into());
    }
    let unknown = reply["unknown"].as_u64().ok_or(INVALID)?;
    let records = reply["rows"].as_array_mut().ok_or(INVALID)?;
    if unknown > 20_000 || records.len() > 20_000 - unknown as usize {
        return Err(INVALID.into());
    }
    let mut ids = BTreeSet::from([field(row, "id").to_ascii_lowercase()]);
    let mut names = BTreeSet::from([field(row, "dn").to_lowercase()]);
    let mut bytes = 0;
    for item in records.iter() {
        let (dn, id) = (field(item, "dn"), field(item, "id"));
        bytes += dn.len();
        if bytes > 4 * 1024 * 1024
            || !matches!(field(item, "kind"), "user" | "computer")
            || item.as_object().map(|m| m.len()) != Some(3)
            || !relation_in_scope(dn)
            || !guid(id)
            || !ids.insert(id.to_ascii_lowercase())
            || !names.insert(dn.to_lowercase())
        {
            return Err(INVALID.into());
        }
    }
    records.sort_by_cached_key(|r| fold(field(r, "dn")));
    reply["when"] = json!(stamp());
    Ok(reply)
}

fn listed<'a>(scan: &'a Value, filter: &str) -> Option<Vec<(usize, &'a Value)>> {
    let needle = fold(filter);
    let list = scan["rows"].as_array()?.iter().enumerate();
    Some(list.filter(|(_, r)| needle.is_empty() || fold(field(r, "dn")).contains(&needle)).collect())
}

impl State {
    pub(super) fn primary_action(
        &mut self,
        key: &str,
        row: &Value,
        read: &mut Read,
    ) -> Result<(), String> {
        let detail = self.detail.as_mut().ok_or(STALE)?;
        if key == "primary" {
            detail[STORE] = Value::Null;
            let response = read(
                &json!({"action":"DirectoryBrowse","op":"nestedGroups","key":"primary",
                "kind":"group","dn":row["dn"],"id":row["id"]}),
            )?;
            detail[STORE] = checked(response, row)?;
            return Ok(());
        }
        let scan = &mut detail[STORE];
        if scan["id"] != row["id"] || !field(scan, "dn").eq_ignore_ascii_case(field(row, "dn")) {
            return Err(STALE.into());
        }
        if key == "primaryClose" {
            *scan = Value::Null;
            return Ok(());
        }
        let n = key.strip_prefix("primaryOpen/").and_then(|n| n.parse::<usize>().ok()).ok_or(STALE)?;
        let rows = listed(scan, &self.groups).ok_or(STALE)?;
        let (_, account) = rows.iter().find(|(i, _)| *i == n).ok_or(STALE)?;
        let req = json!({"action":"DirectoryBrowse","op":"identity","id":account["id"],"kind":account["kind"]});
        let dn = field(account, "dn").to_owned();
        self.search(req, read, false, Some(dn))
    }
}

pub(super) fn panel(out: &mut String, row: &Value, filter: &str) {
    let scan = &row[STORE];
    let Some(rows) = listed(scan, filter) else {
        return;
    };
    let total = scan["rows"].as_array().map_or(0, Vec::len);
    let unknown = scan["unknown"].as_u64().unwrap_or(0);
    let _ = write!(
        out,
        r#"<section class="ad-explain"><div class="actions"><strong>Membres par groupe principal · {total}</strong><button type="button" class="link" data-op="nestedGroups" data-key="primaryClose">Fermer la liste</button></div><p role="status">{} · Comptes visibles dans le périmètre · {} après filtre. La recherche porte sur les utilisateurs et postes. Ce lien ne se retire pas comme un membre direct.</p>"#,
        crate::formats::text(field(scan, "when")),
        rows.len()
    );
    if scan["limited"] == true || unknown > 0 {
        let limit = if scan["limited"] == true {
            " Limite de 20 000 entrées ou de 4 Mio de chemins atteinte."
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<p class="ws-alert">Lecture partielle · Liens non vérifiables · {unknown}.{limit}</p>"#
        );
    }
    if rows.is_empty() {
        out.push_str("<p>Aucun compte confirmé dans cette vue. Vérifiez le filtre et les droits de lecture.</p>");
    } else {
        let titles = [("name", "Compte"), ("unit", "Unité"), ("kind", "Type")];
        let mut sheet = Sheet::new("ad-principal", "Membres par groupe principal", &titles).scope(field(row, "dn").into());
        for (i, item) in rows {
            let kind = if item["kind"] == "user" { "Utilisateur" } else { "Poste" };
            let (key, dn) = (format!("primaryOpen/{i}"), field(item, "dn"));
            let object = super::render::link_target("account", field(item, "kind"), dn, Some(json!(["nestedGroups", key])), None);
            let name = feuille::command("nestedGroups", &key, &relations::segment(dn), dn);
            sheet.row(i, object, false, vec![name, json!(facts::place(dn)), json!(kind)]);
        }
        sheet.write(out);
    }
    out.push_str("</section>");
}
