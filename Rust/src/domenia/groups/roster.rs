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

struct Page<'a> {
    rows: Vec<(usize, &'a Value)>,
    index: usize,
    pages: usize,
}

fn page<'a>(scan: &'a Value, filter: &str) -> Option<Page<'a>> {
    let needle = fold(filter);
    let list = scan["rows"].as_array()?;
    let filtered: Vec<_> = list
        .iter()
        .enumerate()
        .filter(|(_, r)| needle.is_empty() || fold(field(r, "dn")).contains(&needle))
        .collect();
    let pages = filtered.len().div_ceil(SIZE).max(1);
    let index = if field(scan, "filter") == filter {
        (scan["page"].as_u64().unwrap_or(0) as usize).min(pages - 1)
    } else {
        0
    };
    Some(Page {
        rows: filtered,
        index,
        pages,
    })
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
        let visible = page(scan, &self.groups).ok_or(STALE)?;
        if let Some(raw) = key.strip_prefix("primaryOpen/") {
            let n = raw.parse::<usize>().map_err(|_| STALE)?;
            let (_, account) = visible
                .rows
                .iter()
                .skip(visible.index * SIZE)
                .take(SIZE)
                .find(|(i, _)| *i == n)
                .ok_or(STALE)?;
            let req = json!({"action":"DirectoryBrowse","op":"identity","id":account["id"],"kind":account["kind"]});
            let dn = field(account, "dn").to_owned();
            return self.search(req, read, false, Some(dn));
        }
        let next = match key {
            "primaryNext" if visible.index + 1 < visible.pages => visible.index + 1,
            "primaryPrev" if visible.index > 0 => visible.index - 1,
            _ => return Err(STALE.into()),
        };
        scan["page"] = json!(next);
        scan["filter"] = json!(self.groups);
        Ok(())
    }
}

pub(super) fn panel(out: &mut String, row: &Value, filter: &str) {
    let scan = &row[STORE];
    let Some(visible) = page(scan, filter) else {
        return;
    };
    let total = scan["rows"].as_array().map_or(0, Vec::len);
    let unknown = scan["unknown"].as_u64().unwrap_or(0);
    let _ = write!(
        out,
        r#"<section class="ad-explain"><div class="actions"><strong>Membres par groupe principal · {total}</strong><button type="button" class="link" data-op="nestedGroups" data-key="primaryClose">Fermer la liste</button></div><p role="status">{} · Comptes visibles dans le périmètre · {} après filtre. La recherche porte sur les utilisateurs et postes. Ce lien ne se retire pas comme un membre direct.</p>"#,
        crate::formats::text(field(scan, "when")),
        visible.rows.len()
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
    if visible.rows.is_empty() {
        out.push_str("<p>Aucun compte confirmé dans cette vue. Vérifiez le filtre et les droits de lecture.</p>");
    } else {
        out.push_str(r#"<div class="ws-scroll"><table aria-label="Membres par groupe principal"><thead><tr><th>Compte</th><th>Type</th></tr></thead><tbody>"#);
        for (i, item) in visible.rows.iter().skip(visible.index * SIZE).take(SIZE) {
            let kind = if item["kind"] == "user" {
                "Utilisateur"
            } else {
                "Poste"
            };
            let _ = write!(
                out,
                r#"<tr{}><td><button type="button" class="link mono" data-op="nestedGroups" data-key="primaryOpen/{i}">{}</button></td><td>{kind}</td></tr>"#,
                super::render::linked(
                    "account",
                    field(item, "kind"),
                    field(item, "dn"),
                    Some(json!(["nestedGroups", format!("primaryOpen/{i}")])),
                    None,
                ),
                e(field(item, "dn"))
            );
        }
        out.push_str("</tbody></table></div>");
        if visible.pages > 1 {
            let _ = write!(
                out,
                r#"<div class="actions"><button type="button" class="outline" data-op="nestedGroups" data-key="primaryPrev"{}>Précédente</button><span>Page {} sur {}</span><button type="button" class="outline" data-op="nestedGroups" data-key="primaryNext"{}>Suivante</button></div>"#,
                if visible.index == 0 { " disabled" } else { "" },
                visible.index + 1,
                visible.pages,
                if visible.index + 1 == visible.pages {
                    " disabled"
                } else {
                    ""
                }
            );
        }
    }
    out.push_str("</section>");
}
